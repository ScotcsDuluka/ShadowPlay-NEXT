//! Direct3D surfaces and a synchronous hardware encoder. No desktop capture on discovery.
use duluka_session::{Binding, Engine};
use std::{ffi::c_void, ptr::null_mut};
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::Interface,
};

#[derive(Debug)]
pub enum Error {
    Windows(windows::core::Error),
    Session(duluka_session::Error),
    Nvenc(i32),
    #[cfg(feature="qsv")]
    Qsv(i32),
    Target,
    Format,
    Packet,
    Closed,
    Recovery(recovery::RecoveryError),
}
impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Self::Windows(e)
    }
}
impl From<duluka_session::Error> for Error {
    fn from(e: duluka_session::Error) -> Self {
        Self::Session(e)
    }
}
pub type Result<T> = std::result::Result<T, Error>;
unsafe extern "C" {
    fn dl_open_configured(abi: u32, texture: *mut c_void, luid: u64, fps:u32, bitrate_mbps:u32, out: *mut *mut c_void) -> i32;
    fn dl_encode(
        e: *mut c_void,
        pts: u64,
        dst: *mut u8,
        capacity: u32,
        len: *mut u32,
        stamp: *mut u64,
    ) -> i32;
    fn dl_close(e: *mut *mut c_void) -> i32;
    #[cfg(feature="qsv")]
    fn dl_qsv_open(texture:*mut c_void,luid:u64,fps:u32,mbps:u32,out:*mut *mut c_void)->i32;
    #[cfg(feature="qsv")]
    fn dl_qsv_packet(e:*mut c_void,op:u32,pts:u64,data:*mut *const u8,len:*mut u32,stamp:*mut u64)->i32;
    #[cfg(feature="qsv")]
    fn dl_qsv_close(e:*mut *mut c_void)->i32;
}
fn check(rc: i32) -> Result<()> {
    if rc == 0 {
        Ok(())
    } else {
        Err(Error::Nvenc(rc))
    }
}
struct Encoder(*mut c_void, #[cfg(feature="qsv")] bool);
impl Encoder {
    fn new(surface: &ID3D11Texture2D, luid: u64, fps:u32, bitrate_mbps:u32) -> Result<Self> {
        let mut ptr = null_mut();
        // SAFETY: C++ retains a COM reference and owns the returned opaque handle.
        #[cfg(feature="qsv")]
        if encoder_for_luid(luid)? == "qsv" {
            let rc = unsafe { dl_qsv_open(surface.as_raw(),luid,fps,bitrate_mbps,&mut ptr) };
            if rc != 0 || ptr.is_null() {return Err(Error::Qsv(rc));}
            return Ok(Self(ptr,true));
        }
        check(unsafe { dl_open_configured(1, surface.as_raw(), luid, fps, bitrate_mbps, &mut ptr) })?;
        if ptr.is_null() {
            return Err(Error::Closed);
        }
        Ok(Self(ptr, #[cfg(feature="qsv")] false))
    }
    fn close(&mut self) -> Result<()> {
        if !self.0.is_null() {
            #[cfg(feature="qsv")]
            if self.1 {
                let rc = unsafe { dl_qsv_close(&mut self.0) };
                return if rc == 0 {Ok(())} else {Err(Error::Qsv(rc))};
            }
            check(unsafe { dl_close(&mut self.0) })?
        }
        Ok(())
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

pub struct Packet {
    pub pts: u64,
    pub bytes: Vec<u8>,
}
pub struct Pipeline {
    encoder: Encoder,
    surface: ID3D11Texture2D,
    context: ID3D11DeviceContext,
    device: ID3D11Device,
    size: (u32, u32),
    fps: u32,
    last: Option<u64>,
}
fn adapters() -> Result<Vec<(u64, IDXGIAdapter1)>> {
    let mut list = vec![];
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        for i in 0.. {
            let a = match f.EnumAdapters1(i) {
                Ok(a) => a,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(e.into()),
            };
            let d = a.GetDesc1()?;
            if (d.VendorId == 0x10de || (cfg!(feature="qsv") && d.VendorId == 0x8086)) && d.Flags & 2 == 0 {
                let l = d.AdapterLuid;
                list.push((((l.HighPart as u64) << 32) | u64::from(l.LowPart), a));
            }
        }
    }
    Ok(list)
}
pub fn nvidia_luids() -> Result<Vec<u64>> {
    let mut ids = Vec::new();
    for (id, a) in adapters()? {
        if unsafe { a.GetDesc1()? }.VendorId == 0x10de { ids.push(id); }
    }
    Ok(ids)
}
pub fn encoder_for_luid(luid:u64) -> Result<&'static str> {
    let (_, a) = adapters()?.into_iter().find(|a| a.0 == luid).ok_or(Error::Target)?;
    match unsafe { a.GetDesc1()? }.VendorId {
        0x10de => Ok("nvenc"),
        #[cfg(feature="qsv")]
        0x8086 => Ok("qsv"),
        _ => Err(Error::Target),
    }
}
impl Pipeline {
    pub fn new(luid: u64, width: u32, height: u32) -> Result<Self> {
        Self::new_configured(luid,width,height,30,0)
    }
    pub fn new_configured(luid:u64,width:u32,height:u32,fps:u32,bitrate_mbps:u32)->Result<Self>{
        if !(30..=120).contains(&fps) || bitrate_mbps>120 {return Err(Error::Format)}
        if !(128..=4096).contains(&width)
            || !(128..=4096).contains(&height)
            || (width | height) & 1 != 0
        {
            return Err(Error::Format);
        }
        let (_, adapter) = adapters()?
            .into_iter()
            .find(|a| a.0 == luid)
            .ok_or(Error::Target)?;
        let (mut dev, mut ctx, mut surface) = (None, None, None);
        unsafe {
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                if adapter.GetDesc1()?.VendorId == 0x8086 {
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT
                } else { D3D11_CREATE_DEVICE_BGRA_SUPPORT },
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )?;
            let device = dev.ok_or(Error::Target)?;
            let context = ctx.ok_or(Error::Target)?;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            device.CreateTexture2D(&desc, None, Some(&mut surface))?;
            let surface = surface.ok_or(Error::Target)?;
            let encoder = Encoder::new(&surface, luid, fps, bitrate_mbps)?;
            Ok(Self {
                encoder,
                surface,
                context,
                device,
                size: (width, height),
                fps,
                last: None,
            })
        }
    }
    fn compose(&self, texture: &ID3D11Texture2D) -> Result<()> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut d);
            if (d.Width, d.Height) != self.size
                || d.Format != DXGI_FORMAT_B8G8R8A8_UNORM
                || d.ArraySize != 1
                || d.MipLevels != 1
                || d.SampleDesc.Count != 1
            {
                return Err(Error::Format);
            }
            self.context.CopyResource(&self.surface, texture);
        }
        Ok(())
    }
    #[cfg(feature="qsv")]
    fn qsv_packet(&mut self, op:u32, pts:u64) -> Result<Option<Packet>> {
        if self.encoder.0.is_null() { return Err(Error::Closed); }
        if op != 2 && self.last.is_some_and(|p| p>=pts) { return Err(Error::Packet); }
        let (mut data,mut len,mut stamp)=(std::ptr::null(),0,0);
        // Only a completed slot is borrowed, until the next native call.
        let rc=unsafe { dl_qsv_packet(self.encoder.0,op,pts,&mut data,&mut len,&mut stamp) };
        if rc!=0 {
            let _=self.encoder.close();
            return Err(Error::Qsv(rc));
        }
        if op!=2 {self.last=Some(pts);}
        if len==0 {return Ok(None);}
        if data.is_null() || len>8*1024*1024 {return Err(Error::Packet);}
        let bytes=unsafe {std::slice::from_raw_parts(data,len as usize)}.to_vec();
        Ok(Some(Packet{pts:stamp,bytes}))
    }
    fn submit(&mut self, pts:u64) -> Result<Option<Packet>> {
        #[cfg(feature="qsv")]
        if self.encoder.1 {return self.qsv_packet(1,pts);}
        self.encode(pts).map(Some)
    }
    /// Exercise delayed first output on a disposable, owned surface.
    pub fn preflight(&mut self) -> Result<()> {
        #[cfg(feature="qsv")]
        if self.encoder.1 {
            let packet = match self.submit_marker(0,85)? {
                Some(p) => p,
                None => self.drain_packet()?.ok_or(Error::Packet)?,
            };
            if packet.pts!=0 || packet.bytes.is_empty() || self.drain_packet()?.is_some() {
                return Err(Error::Packet);
            }
            return Ok(());
        }
        self.synthetic(0).map(|_| ())
    }
    /// End input and receive one owned packet per call, through confirmed EOF.
    pub fn drain_packet(&mut self) -> Result<Option<Packet>> {
        #[cfg(feature="qsv")]
        if self.encoder.1 {return self.qsv_packet(2,0);}
        Ok(None)
    }
    fn encode(&mut self, pts: u64) -> Result<Packet> {
        #[cfg(feature="qsv")]
        if self.encoder.1 {
            return self.qsv_packet(0,pts)?.filter(|p|p.pts==pts).ok_or(Error::Packet);
        }
        if self.encoder.0.is_null() {
            return Err(Error::Closed);
        }
        if self.last.is_some_and(|p| p >= pts) {
            return Err(Error::Packet);
        }
        let mut bytes = Vec::<u8>::with_capacity(8 * 1024 * 1024);
        let (mut len, mut stamp) = (0, 0);
        // SAFETY: synchronous call, no borrowed pointers survive it. Only initialized bytes are exposed.
        unsafe {
            let encode = dl_encode;
            let rc = encode(
                self.encoder.0,
                pts,
                bytes.as_mut_ptr(),
                bytes.capacity() as u32,
                &mut len,
                &mut stamp,
            );
            if rc != 0 {
                let _ = self.encoder.close();
                #[cfg(feature="qsv")]
                if self.encoder.1 {return Err(Error::Qsv(rc));}
                return Err(Error::Nvenc(rc));
            }
            if len == 0 || len as usize > bytes.capacity() || stamp != pts {
                return Err(Error::Packet);
            }
            bytes.set_len(len as usize);
        }
        self.last = Some(pts);
        Ok(Packet { pts, bytes })
    }
    pub fn close(&mut self) -> Result<()> {
        self.encoder.close()
    }
    pub fn synthetic(&mut self, frame: u32) -> Result<Packet> {
        let pts = duluka_session::ticks(frame.into(), self.fps.into())?;
        self.synthetic_at(frame, pts)
    }
    /// Draw the marker directly on an owned texture. No CPU upload and no duplication.
    #[cfg(feature="qsv")]
    pub fn submit_marker(&mut self, index:u32, frame:u32) -> Result<Option<Packet>> {
        use windows::Win32::Foundation::RECT;
        let pts = duluka_session::ticks(index.into(), self.fps.into())?;
        let (width,height) = self.size;
        unsafe {
            let context: ID3D11DeviceContext1 = self.context.cast()?;
            let mut rtv = None;
            self.device.CreateRenderTargetView(&self.surface,None,Some(&mut rtv))?;
            let rtv = rtv.ok_or(Error::Format)?;
            for i in 0..8 {
                let rect = RECT{left:(width*i/8) as i32,top:0,right:(width*(i+1)/8) as i32,bottom:height as i32};
                let c = if frame & (1<<i) != 0 {238.0/255.0} else {32.0/255.0};
                context.ClearView(&rtv,&[c,c,c,1.0],Some(&[rect]));
            }
        }
        self.submit(pts)
    }
    /// Owned synthetic texture with explicit PTS for variable-timeline validation.
    pub fn synthetic_at(&mut self, frame: u32, pts: u64) -> Result<Packet> {
        let (w, h) = self.size;
        let mut pixels = vec![0xff202020u32; (w * h) as usize];
        for row in pixels.chunks_exact_mut(w as usize) {
            for (x, p) in row.iter_mut().enumerate() {
                if frame & (1 << ((x * 8 / w as usize) % 8)) != 0 {
                    *p = 0xffeeeeee
                }
            }
        }
        // Exercise the same GPU-to-GPU composition path as a DXGI frame.
        let mut input = None;
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            self.surface.GetDesc(&mut desc);
            let data = D3D11_SUBRESOURCE_DATA {
                pSysMem: pixels.as_ptr().cast(),
                SysMemPitch: 4 * w,
                SysMemSlicePitch: 0,
            };
            self.device
                .CreateTexture2D(&desc, Some(&data), Some(&mut input))?;
        }
        self.compose(&input.ok_or(Error::Format)?)?;
        self.encode(pts)
    }
}
mod desktop;
pub mod recovery;
pub use desktop::*;

#[cfg(test)]
mod hardware_tests {
    use super::*;
    #[test]
    #[ignore = "Uses real NVIDIA hardware with synthetic frames only"]
    fn native_cleanup_and_reopen() -> Result<()> {
        let ids = nvidia_luids()?;
        assert!(!ids.is_empty());
        for luid in ids {
            let mut p = Pipeline::new(luid, 640, 360)?;
            assert!(matches!(
                Encoder::new(&p.surface, luid ^ 1, 30, 0),
                Err(Error::Nvenc(3) | Error::Target)
            ));
            p.synthetic(0)?;
            // Force a post-lock failure. The encoder must still unlock, unmap and close.
            let mut byte = 0;
            let mut len = 0;
            let mut stamp = 0;
            assert_eq!(
                unsafe { dl_encode(p.encoder.0, 333333, &mut byte, 1, &mut len, &mut stamp) },
                1000
            );
            assert_eq!(len, 0);
            p.close()?;
            p.close()?;
            assert!(matches!(p.encode(666667), Err(Error::Closed)));
            drop(p);
            let mut e = Engine::default();
            let b = e.start("synthetic", Pipeline::new(luid, 640, 360)?)?;
            let at = duluka_session::qpc()?;
            let first = e.real_frame(&b, 1, at)?;
            let pipe = e.resources(&b)?;
            pipe.synthetic(0)?;
            let id = pipe.encoder.0;
            let new_generation = e.switch_source(&b, 1, at + 1)?;
            assert_eq!(
                e.real_frame(&b, 1, at + 2),
                Err(duluka_session::Error::Generation)
            );
            let second = e.real_frame(&b, new_generation, at + 1_000_000)?;
            assert!(second > first);
            let pipe = e.resources(&b)?;
            assert_eq!(pipe.encoder.0, id);
            assert_eq!(pipe.encode(second)?.pts, second);
            e.stop(&b)?;
            e.resources(&b)?.close()?;
            e.drained(&b)?;
            assert_eq!(e.quiesced(&b)?, duluka_session::End::Unverified);
        }
        Ok(())
    }
}
