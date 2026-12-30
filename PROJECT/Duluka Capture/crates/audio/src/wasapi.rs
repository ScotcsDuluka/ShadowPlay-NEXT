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
// Some render devices stop producing loopback packets when the last app
// pauses. Keep that endpoint clock active with silent shared buffers.
// Only real capture packets and their WASAPI timestamps enter the mux.
struct SilentRender {
    render: IAudioRenderClient,
    client: IAudioClient,
    size: u32,
}
impl SilentRender {
    fn open(device: &IMMDevice, format: &WAVEFORMATEX) -> Result<Self, Fault> {
        unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_INPROC_SERVER, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                1_000_000, 0, format, None)?;
            let lane = Self {render: client.GetService()?, size:client.GetBufferSize()?, client};
            lane.fill()?;
            lane.client.Start()?;
            Ok(lane)
        }
    }
    fn fill(&self) -> Result<(), Fault> {
        unsafe {
            let free = self.size.saturating_sub(self.client.GetCurrentPadding()?);
            if free >= self.size.div_ceil(4) && free > 0 {
                let _buffer = self.render.GetBuffer(free)?;
                self.render.ReleaseBuffer(free, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
            }
        }
        Ok(())
    }
}
impl Drop for SilentRender {
    fn drop(&mut self) { unsafe { let _ = self.client.Stop(); } }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureEndpoint {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}
fn endpoint_id(device:&IMMDevice)->Result<String,Fault>{
    unsafe {
        let ptr=device.GetId()?;
        let value=ptr.to_string();
        CoTaskMemFree(Some(ptr.0.cast()));
        let id=value.map_err(|_|Fault::WrongEndpoint)?;
        if id.is_empty()||id.len()>512||id.chars().any(char::is_control){
            return Err(Fault::WrongEndpoint)
        }
        Ok(id)
    }
}
fn friendly_name(device:&IMMDevice)->Result<String,Fault>{
    use windows::Win32::{Foundation::PROPERTYKEY,System::Com::StructuredStorage::{PropVariantClear,PropVariantToString}};
    // Standard PKEY_Device_FriendlyName: read-only MMDevice property store.
    const FRIENDLY:PROPERTYKEY=PROPERTYKEY{fmtid:windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),pid:14};
    unsafe{
        let store=device.OpenPropertyStore(STGM_READ)?;
        let mut value=store.GetValue(&FRIENDLY)?;
        let mut utf16=[0u16;513];
        let converted=PropVariantToString(&value,&mut utf16);
        let cleared=PropVariantClear(&mut value);
        converted?;
        cleared?;
        let n=utf16.iter().position(|c|*c==0).ok_or(Fault::Format)?;
        let name=String::from_utf16(&utf16[..n]).map_err(|_|Fault::Format)?;
        let name=name.chars().filter(|c|!c.is_control()).take(256).collect::<String>();
        if name.trim().is_empty(){return Err(Fault::Format)}
        Ok(name)
    }
}

pub struct Wasapi {
    keep_alive: Option<SilentRender>,
    capture: IAudioCaptureClient,
    client: IAudioClient,
    running: bool,
    channels: u16,
    // Last field so COM outlives both interfaces.
    _apartment: Apartment,
}
impl Wasapi {
    /// Metadata-only inventory. Never calls Activate, Initialize, Start, or
    /// changes any endpoint or Windows global microphone/volume setting.
    /// is_default is a hint for display only, never automatic opt-in.
    pub fn capture_endpoints() -> Result<Vec<CaptureEndpoint>,Fault> {
        unsafe {
            CoInitializeEx(None,COINIT_MULTITHREADED).ok()?;
            let _apartment=Apartment(PhantomData);
            let devices:IMMDeviceEnumerator=
                CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_INPROC_SERVER)?;
            let default=devices.GetDefaultAudioEndpoint(eCapture,eCommunications)
                .ok().and_then(|d|endpoint_id(&d).ok());
            let list=devices.EnumAudioEndpoints(eCapture,DEVICE_STATE_ACTIVE)?;
            let count=list.GetCount()?;
            if count>256{return Err(Fault::Format)}
            let mut out=Vec::new();
            for i in 0..count{
                let device=list.Item(i)?;
                if device.GetState()?!=DEVICE_STATE_ACTIVE || device.cast::<IMMEndpoint>()?.GetDataFlow()?!=eCapture {continue}
                let id=endpoint_id(&device)?;
                if out.iter().any(|d:&CaptureEndpoint|d.id==id){continue}
                let name=friendly_name(&device).unwrap_or_else(|_|id.clone());
                out.push(CaptureEndpoint{is_default:default.as_ref()==Some(&id),id,name});
            }
            out.sort_by(|a,b|b.is_default.cmp(&a.is_default).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id)));
            Ok(out)
        }
    }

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
            let keep_alive = if track == Track::System && std::env::var("DULUKA_DEV_MANUAL").as_deref()==Ok("system") {
                Some(SilentRender::open(&device,&format)?)
            } else {None};
            client.Start()?;
            Ok(Self {
                keep_alive,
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
            if let Some(lane)=self.keep_alive.as_ref(){lane.fill()?;}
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
            self.keep_alive.take();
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
