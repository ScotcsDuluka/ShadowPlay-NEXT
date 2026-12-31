//! Opt-in P13 test fixture only. Renders one generated nonmusical tone to the
//! exact user-cleared render endpoint. Never changes endpoint, volume or mute.
use crate::{Fault, RATE};
use std::{marker::PhantomData, rc::Rc};
use windows::{
    Win32::{Media::Audio::*, System::Com::*},
    core::{Interface, PCWSTR},
};
const AMPLITUDE: f64 = 1300.0;
fn sample(n: u64) -> i16 {
    let fade = (n as f64 / 960.0).min(1.0);
    (AMPLITUDE * fade * (std::f64::consts::TAU * 997.0 * n as f64 / f64::from(RATE)).sin()).round()
        as i16
}
struct Apartment(PhantomData<Rc<()>>);
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub struct ToneFixture {
    render: IAudioRenderClient,
    client: IAudioClient,
    size: u32,
    index: u64,
    running: bool,
    _apartment: Apartment,
}
impl ToneFixture {
    pub fn open(endpoint: &str) -> Result<Self, Fault> {
        if endpoint.is_empty() || endpoint.contains('\0') {
            return Err(Fault::WrongEndpoint);
        }
        let name: Vec<_> = endpoint.encode_utf16().chain(Some(0)).collect();
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let apartment = Apartment(PhantomData);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let device = devices.GetDevice(PCWSTR(name.as_ptr()))?;
            if device.cast::<IMMEndpoint>()?.GetDataFlow()? != eRender
                || device.GetState()? != DEVICE_STATE_ACTIVE
            {
                return Err(Fault::WrongEndpoint);
            }
            let client: IAudioClient = device.Activate(CLSCTX_INPROC_SERVER, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                1_000_000,
                0,
                &format,
                None,
            )?;
            let size = client.GetBufferSize()?;
            if size == 0 || size > RATE {
                return Err(Fault::Format);
            }
            let render = client.GetService::<IAudioRenderClient>()?;
            let mut tone = Self {
                render,
                client,
                size,
                index: 0,
                running: false,
                _apartment: apartment,
            };
            tone.pump()?;
            tone.client.Start()?;
            tone.running = true;
            Ok(tone)
        }
    }
    pub fn pump(&mut self) -> Result<(), Fault> {
        let padding = unsafe { self.client.GetCurrentPadding()? };
        let n = self.size.checked_sub(padding).ok_or(Fault::Format)?;
        if n == 0 {
            return Ok(());
        }
        if self.index + u64::from(n) > u64::from(RATE) * 5 {
            return Err(Fault::Stopped);
        }
        unsafe {
            let ptr = self.render.GetBuffer(n)?;
            if ptr.is_null() {
                let _ = self
                    .render
                    .ReleaseBuffer(n, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32);
                return Err(Fault::Format);
            }
            let data = std::slice::from_raw_parts_mut(ptr.cast::<i16>(), n as usize * 2);
            for pair in data.chunks_exact_mut(2) {
                let value = sample(self.index);
                pair[0] = value;
                pair[1] = value;
                self.index += 1;
            }
            self.render.ReleaseBuffer(n, 0)?;
        }
        Ok(())
    }
    pub fn stop(&mut self) -> Result<(), Fault> {
        if self.running {
            unsafe {
                self.client.Stop()?;
            }
            self.running = false;
        }
        Ok(())
    }
}
impl Drop for ToneFixture {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
#[test]
fn generated_tone_is_quiet_and_finite() {
    assert_eq!(sample(0), 0);
    let mut sum = 0f64;
    for n in 960..5760 {
        let s = sample(n);
        assert!(s.abs() <= 1300);
        sum += f64::from(s) * f64::from(s);
    }
    assert!((sum / 4800.0).sqrt() > 800.0);
}
