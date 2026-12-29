use crate::{Fault, Input, RATE, Source, channels};
use duluka_session::Track;
use std::{marker::PhantomData, rc::Rc};
use windows::{
    Win32::{Media::Audio::*, System::Com::*},
    core::{Interface, PCWSTR},
};

impl From<windows::core::Error> for Fault {
    fn from(e: windows::core::Error) -> Self {
        match e.code() {
            AUDCLNT_E_DEVICE_INVALIDATED
            | AUDCLNT_E_RESOURCES_INVALIDATED
            | AUDCLNT_E_SERVICE_NOT_RUNNING => Self::DeviceLost,
            code => Self::Windows(code.0),
        }
    }
}

// The capture client, GetBuffer/ReleaseBuffer and COM teardown stay on one thread.
struct Apartment(PhantomData<Rc<()>>);
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub struct Wasapi {
    capture: IAudioCaptureClient,
    client: IAudioClient,
    running: bool,
    channels: u16,
    // Last field so COM outlives both interfaces.
    _apartment: Apartment,
}
impl Wasapi {
    /// Metadata-only default render ID for a user-approved loopback fixture.
    pub fn default_render_id() -> Result<String, Fault> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let _apartment = Apartment(PhantomData);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let id = device.GetId()?;
            let value = id.to_string();
            CoTaskMemFree(Some(id.0.cast()));
            value.map_err(|_| Fault::WrongEndpoint)
        }
    }
    /// Metadata-only check. Never calls Activate, Initialize or Start.
    pub fn validate_endpoint(track: Track, id: &str) -> Result<(), Fault> {
        if id.is_empty() || id.contains('\0') {
            return Err(Fault::WrongEndpoint);
        }
        let name: Vec<_> = id.encode_utf16().chain(Some(0)).collect();
        let flow = if track == Track::System {
            eRender
        } else {
            eCapture
        };
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let _apartment = Apartment(PhantomData);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let device = devices.GetDevice(PCWSTR(name.as_ptr()))?;
            if device.cast::<IMMEndpoint>()?.GetDataFlow()? != flow {
                return Err(Fault::WrongEndpoint);
            }
            if device.GetState()? != DEVICE_STATE_ACTIVE {
                return Err(Fault::DeviceLost);
            }
        }
        Ok(())
    }
}
impl Source for Wasapi {
    fn open(track: Track, id: &str) -> Result<Self, Fault> {
        if id.is_empty() || id.contains('\0') {
            return Err(Fault::WrongEndpoint);
        }
        let name: Vec<_> = id.encode_utf16().chain(Some(0)).collect();
        let count = channels(track);
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: count,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * u32::from(count) * 2,
            nBlockAlign: count * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut flags =
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let flow = match track {
            Track::System => {
                flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
                eRender
            }
            Track::Mic => eCapture,
        };
        // SAFETY: initialized apartment, NUL-terminated endpoint ID and valid PCM format.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let apartment = Apartment(PhantomData);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let device = devices.GetDevice(PCWSTR(name.as_ptr())).map_err(|e| {
                if e.code().0 == 0x80070490u32 as i32 {
                    Fault::DeviceLost
                } else {
                    e.into()
                }
            })?;
            if device.cast::<IMMEndpoint>()?.GetDataFlow()? != flow {
                return Err(Fault::WrongEndpoint);
            }
            if device.GetState()? != DEVICE_STATE_ACTIVE {
                return Err(Fault::DeviceLost);
            }
            let client: IAudioClient = device.Activate(CLSCTX_INPROC_SERVER, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, &format, None)?;
            let capture = client.GetService::<IAudioCaptureClient>()?;
            client.Start()?;
            Ok(Self {
                capture,
                client,
                running: true,
                channels: count,
                _apartment: apartment,
            })
        }
    }
    fn read(&mut self) -> Result<Option<Input>, Fault> {
        if !self.running {
            return Err(Fault::Stopped);
        }
        let mut data = std::ptr::null_mut();
        let (mut frames, mut flags, mut position, mut stamp) = (0, 0, 0, 0);
        // SAFETY: PCM16 was negotiated during Initialize. Copy only before ReleaseBuffer.
        unsafe {
            if self.capture.GetNextPacketSize()? == 0 {
                return Ok(None);
            }
            self.capture.GetBuffer(
                &mut data,
                &mut frames,
                &mut flags,
                Some(&mut position),
                Some(&mut stamp),
            )?;
            if frames == 0 {
                return Ok(None);
            }
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            let samples = if frames > RATE || (!silent && data.is_null()) {
                Err(Fault::Format)
            } else if silent {
                Ok(None)
            } else {
                let mut v = vec![0i16; frames as usize * self.channels as usize];
                std::ptr::copy_nonoverlapping(data, v.as_mut_ptr().cast::<u8>(), v.len() * 2);
                Ok(Some(v))
            };
            self.capture.ReleaseBuffer(frames)?;
            Ok(Some(Input {
                position,
                frames,
                samples: samples?,
                stamp: (flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0).then_some(stamp),
                discontinuity: flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0,
            }))
        }
    }
    fn stop(&mut self) -> Result<(), Fault> {
        if self.running {
            unsafe { self.client.Stop()? };
            self.running = false
        }
        Ok(())
    }
}
impl Drop for Wasapi {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
