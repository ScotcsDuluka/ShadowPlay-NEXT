//! Cursor composition for one Desktop Duplication source. DXGI may already
//! contain a software cursor; only the separate DXGI pointer is controlled
//! here. Never redraw an invisible/embedded cursor or guess at its pixels.
use super::*;

const MAX_DIM: u32 = 1024;
const MAX_SHAPE_BYTES: u32 = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Color, Monochrome, MaskedColor }

#[derive(Debug)]
struct Shape {
    kind: Kind,
    width: u32,
    height: u32,
    pitch: usize,
    bytes: Vec<u8>,
}
impl Shape {
    fn parse(info: DXGI_OUTDUPL_POINTER_SHAPE_INFO, bytes: Vec<u8>) -> Result<Self> {
        let kind = match info.Type {
            x if x == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR.0 as u32 => Kind::Color,
            x if x == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0 as u32 => Kind::Monochrome,
            x if x == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 as u32 => Kind::MaskedColor,
            _ => return Err(Error::Format),
        };
        let width = info.Width;
        let height = if kind == Kind::Monochrome {
            if info.Height % 2 != 0 { return Err(Error::Format); }
            info.Height / 2
        } else { info.Height };
        if width == 0 || width > MAX_DIM || height == 0 || height > MAX_DIM {
            return Err(Error::Format);
        }
        let min_pitch = if kind == Kind::Monochrome { width.div_ceil(8) } else { width * 4 };
        if info.Pitch < min_pitch {
            return Err(Error::Format);
        }
        let required = info.Pitch.checked_mul(info.Height).ok_or(Error::Format)?;
        if required > MAX_SHAPE_BYTES || bytes.len() < required as usize || bytes.len() > MAX_SHAPE_BYTES as usize {
            return Err(Error::Format);
        }
        let pitch = info.Pitch as usize;
        if kind == Kind::MaskedColor {
            for row in bytes[..required as usize].chunks_exact(pitch) {
                if row[..(width as usize * 4)].chunks_exact(4).any(|p| p[3] != 0 && p[3] != 255) {
                    return Err(Error::Format);
                }
            }
        }
        Ok(Self { kind, width, height, pitch, bytes })
    }

    /// Draw the clipped rectangle, preserving desktop alpha. Input uses DXGI
    /// BGRA, or consecutive 1bpp AND/XOR masks for a monochrome pointer.
    fn blend(&self, region: Region, pixels: &mut [u8]) -> Result<()> {
        let width = region.width as usize;
        let height = region.height as usize;
        let sx = region.sx as usize;
        let sy = region.sy as usize;
        if sx + width > self.width as usize || sy + height > self.height as usize
            || pixels.len() != width * height * 4
        {
            return Err(Error::Format);
        }
        let mask_half = self.pitch * self.height as usize;
        for row in 0..height {
            let y = sy + row;
            for col in 0..width {
                let x = sx + col;
                let idx = (row * width + col) * 4;
                let dst = &mut pixels[idx..idx + 3];
                match self.kind {
                    Kind::Color => {
                        let at = y * self.pitch + x * 4;
                        let src = &self.bytes[at..at + 4];
                        let a = u32::from(src[3]);
                        for c in 0..3 {
                            dst[c] = ((u32::from(src[c]) * a + u32::from(dst[c]) * (255 - a) + 127) / 255) as u8;
                        }
                    }
                    Kind::MaskedColor => {
                        let at = y * self.pitch + x * 4;
                        let src = &self.bytes[at..at + 4];
                        for c in 0..3 {
                            dst[c] = if src[3] == 0 { src[c] } else { dst[c] ^ src[c] };
                        }
                    }
                    Kind::Monochrome => {
                        let at = y * self.pitch + x / 8;
                        let bit = 0x80 >> (x % 8);
                        let and = if self.bytes[at] & bit != 0 { 255 } else { 0 };
                        let xor = if self.bytes[mask_half + at] & bit != 0 { 255 } else { 0 };
                        for channel in dst {
                            *channel = (*channel & and) ^ xor;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    sx: u32,
    sy: u32,
}
fn clip(x: i32, y: i32, width: u32, height: u32, desktop: (u32, u32)) -> Option<Region> {
    // PointerPosition is the top-left, NOT the hot-spot (including negative
    // coordinates when clipped against the target edge).
    let (x, y) = (i64::from(x), i64::from(y));
    let left = x.max(0);
    let top = y.max(0);
    let right = (x + i64::from(width)).min(i64::from(desktop.0));
    let bottom = (y + i64::from(height)).min(i64::from(desktop.1));
    if right <= left || bottom <= top { return None; }
    Some(Region {
        x: left as u32, y: top as u32,
        width: (right - left) as u32, height: (bottom - top) as u32,
        sx: (left - x) as u32, sy: (top - y) as u32,
    })
}

/// Never synthesize a first frame (or a replacement source's first frame)
/// from a mouse event. Thereafter a separate pointer movement/hide/show is
/// a real DXGI presentation update; gate it with the same session cadence.
pub(super) fn event_qpc(last_present: i64, mouse_update: i64, after: i64,
                       have_desktop: bool, pointer_changed: bool) -> Option<u64> {
    let present = if last_present > after && last_present > 0 { last_present } else { 0 };
    let mouse = if pointer_changed && (have_desktop || present != 0) &&
                  mouse_update > after && mouse_update > 0 { mouse_update } else { 0 };
    let qpc = present.max(mouse);
    (qpc != 0).then_some(qpc as u64)
}

#[derive(Default)]
pub(super) struct Cursor {
    visible: bool,
    position: (i32, i32),
    shape: Option<Shape>,
    last_update: i64,
    stage: Option<(u32, u32, ID3D11Texture2D)>,
    pixels: Vec<u8>,
}
impl Cursor {
    #[cfg(feature="qsv")]
    pub(super) fn render_qsv(&mut self, encoder:*mut std::ffi::c_void, size:(u32,u32))->Result<()> {
        unsafe extern "C" {
            fn dl_qsv_pointer(e:*mut std::ffi::c_void,x:u32,y:u32,w:u32,h:u32,masked:u32,pixels:*const u8)->i32;
        }
        if !self.visible {return Ok(())}
        let s=self.shape.as_ref().ok_or(Error::Format)?;
        let Some(r)=clip(self.position.0,self.position.1,s.width,s.height,size) else{return Ok(())};
        let row=r.width as usize*4;
        self.pixels.resize(row*r.height as usize,0);
        for (i,dst) in self.pixels.chunks_exact_mut(row).enumerate(){
            let off=(r.sy as usize+i)*s.pitch;
            if s.kind!=Kind::Monochrome {
                let start=off+r.sx as usize*4;
                dst.copy_from_slice(&s.bytes[start..start+row]);
            } else {
                for (j,p) in dst.chunks_exact_mut(4).enumerate(){
                    let x=r.sx as usize+j;
                    let bit=0x80>>(x%8);
                    let a=off+x/8;
                    let xor=s.bytes[a+s.height as usize*s.pitch]&bit!=0;
                    p.fill(if xor {255}else{0});
                    p[3]=if s.bytes[a]&bit!=0 {255}else{0};
                }
            }
        }
        // Native copies the bounded BGRA / AND-XOR input before returning.
        let rc=unsafe{dl_qsv_pointer(encoder,r.x,r.y,r.width,r.height,u32::from(s.kind!=Kind::Color),self.pixels.as_ptr())};
        if rc!=0 {return Err(Error::Qsv(rc))}
        Ok(())
    }

    pub(super) fn reset(&mut self) {
        self.visible = false;
        self.position = (0, 0);
        self.shape = None;
        self.last_update = 0;
        // Reuse the staging texture on the same session's D3D11 device only.
    }

    /// Called while the exact duplication's frame is held, including frames
    /// that will be skipped by the cadence. Cache the last separate pointer.
    /// No Win32 cursor or desktop fallback is used.
    pub(super) fn observe(&mut self, dup: &IDXGIOutputDuplication,
                          info: &DXGI_OUTDUPL_FRAME_INFO) -> Result<bool> {
        let old_visible = self.visible;
        let old_position = self.position;
        let fresh = info.LastMouseUpdateTime > 0 && info.LastMouseUpdateTime > self.last_update;
        if fresh {
            self.last_update = info.LastMouseUpdateTime;
            self.visible = info.PointerPosition.Visible.as_bool();
            self.position = (info.PointerPosition.Position.x, info.PointerPosition.Position.y);
        }
        let shape_changed = info.PointerShapeBufferSize != 0;
        if shape_changed || (self.visible && self.shape.is_none()) {
            let mut size = if shape_changed { info.PointerShapeBufferSize } else { 64 * 1024 };
            for attempt in 0..2 {
                if size == 0 || size > MAX_SHAPE_BYTES { return Err(Error::Format); }
                let mut bytes = vec![0u8; size as usize];
                let mut used = 0;
                let mut shape_info = DXGI_OUTDUPL_POINTER_SHAPE_INFO::default();
                // SAFETY: the frame remains held; pointer/size belong to a bounded
                // initialized Vec, and DXGI writes within its provided length.
                match unsafe { dup.GetFramePointerShape(size, bytes.as_mut_ptr().cast(), &mut used, &mut shape_info) } {
                    Ok(()) => {
                        if used > size { return Err(Error::Format); }
                        bytes.truncate(used as usize);
                        self.shape = Some(Shape::parse(shape_info, bytes)?);
                        break;
                    }
                    Err(e) if e.code() == DXGI_ERROR_MORE_DATA && attempt == 0 && used > size => size = used,
                    Err(e) => return Err(e.into()),
                }
            }
        }
        Ok(fresh && (old_visible != self.visible ||
            (self.visible && (old_position != self.position || shape_changed))))
    }

    /// The session's GPU encoder surface has just been freshly copied from
    /// DXGI. Read back and rewrite only the bounded clipped cursor rectangle;
    /// no CPU full-frame copy and no pointer pixels persist into the next frame.
    pub(super) fn render(&mut self, device: &ID3D11Device, context: &ID3D11DeviceContext,
                         surface: &ID3D11Texture2D, size: (u32, u32)) -> Result<()> {
        if !self.visible { return Ok(()); }
        let shape = self.shape.as_ref().ok_or(Error::Format)?;
        let Some(region) = clip(self.position.0, self.position.1, shape.width, shape.height, size) else {
            return Ok(());
        };
        let (w, h) = (region.width, region.height);
        if self.stage.as_ref().is_none_or(|(a,b,_)| (*a,*b) != (w,h)) {
            let d = D3D11_TEXTURE2D_DESC {
                Width: w, Height: h, MipLevels: 1, ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut texture = None;
            // SAFETY: bounded valid texture desc and owned device.
            unsafe { device.CreateTexture2D(&d, None, Some(&mut texture))?; }
            self.stage = Some((w, h, texture.ok_or(Error::Format)?));
        }
        let staging = &self.stage.as_ref().ok_or(Error::Format)?.2;
        let rect = D3D11_BOX {
            left: region.x, top: region.y, front: 0,
            right: region.x + w, bottom: region.y + h, back: 1,
        };
        let row = w as usize * 4;
        self.pixels.resize(row * h as usize, 0);
        // SAFETY: rectangle is within surface and staging bounds. Map's
        // returned pitch defines each row; copy the initialized rectangle only.
        unsafe {
            context.CopySubresourceRegion(staging, 0, 0, 0, 0, surface, 0, Some(&rect));
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let valid = !map.pData.is_null() && map.RowPitch as usize >= row;
            if valid {
                for y in 0..h as usize {
                    std::ptr::copy_nonoverlapping(
                        map.pData.cast::<u8>().add(y * map.RowPitch as usize),
                        self.pixels.as_mut_ptr().add(y * row), row);
                }
            }
            context.Unmap(staging, 0);
            if !valid { return Err(Error::Format); }
        }
        shape.blend(region, &mut self.pixels)?;
        // SAFETY: source bytes exactly cover the rectangle; UpdateSubresource
        // consumes them synchronously. NVENC keeps using the same surface.
        unsafe {
            context.UpdateSubresource(surface, 0, Some(&rect), self.pixels.as_ptr().cast(),
                                      row as u32, 0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shape(kind: u32, width: u32, height: u32, pitch: u32, bytes: Vec<u8>) -> Result<Shape> {
        Shape::parse(DXGI_OUTDUPL_POINTER_SHAPE_INFO {
            Type: kind, Width: width, Height: height, Pitch: pitch,
            ..Default::default()
        }, bytes)
    }
    #[test]
    fn rgba_blend_and_negative_clip_ignore_hotspot() {
        let s = shape(2, 3, 1, 16, vec![
            0,0,0,0,  200,100,50,128,  9,8,7,255,  77,77,77,77
        ]).unwrap();
        let r = clip(-1, 1, 3, 1, (2, 2)).unwrap();
        assert_eq!(r, Region{x:0,y:1,width:2,height:1,sx:1,sy:0});
        let mut bg = vec![100,60,50,255, 10,10,10,42];
        s.blend(r, &mut bg).unwrap();
        assert_eq!(bg, vec![150,80,50,255, 9,8,7,42]);
        let mut bg = vec![10,20,30,40];
        s.blend(Region{x:0,y:0,width:1,height:1,sx:0,sy:0}, &mut bg).unwrap();
        assert_eq!(bg, vec![10,20,30,40]);
        assert!(clip(i32::MIN, 0, 10, 10,(1920,1080)).is_none());
        assert!(clip(i32::MAX, 0, 10, 10,(1920,1080)).is_none());
        assert_eq!(clip(1919,1079,10,10,(1920,1080)).unwrap().width,1);
    }
    #[test]
    fn masked_color_replaces_or_xors() {
        let s = shape(4,2,1,8,vec![10,20,30,0, 1,2,4,255]).unwrap();
        let mut bg = vec![100,100,100,255, 255,5,6,42];
        s.blend(clip(0,0,2,1,(2,1)).unwrap(),&mut bg).unwrap();
        assert_eq!(bg,vec![10,20,30,255,254,7,2,42]);
        assert!(shape(4,1,1,4,vec![0,0,0,127]).is_err());
    }
    #[test]
    fn bitpacked_monochrome_and_xor_four_cases() {
        // AND bits 0011, XOR bits 0101 -> black, white, unchanged, inverted.
        let s = shape(1,4,2,2,vec![0x30,0,0x50,0]).unwrap();
        let mut bg = [100,150,200,255].repeat(4);
        s.blend(clip(0,0,4,1,(4,1)).unwrap(),&mut bg).unwrap();
        assert_eq!(bg,vec![0,0,0,255,255,255,255,255,100,150,200,255,155,105,55,255]);
    }
    #[test]
    fn malformed_pointer_shapes_rejected_and_bounds_checked() {
        assert!(shape(1,4,3,1,vec![0;3]).is_err());
        assert!(shape(1,9,2,1,vec![0;2]).is_err());
        assert!(shape(2,4,4,8,vec![0;32]).is_err());
        assert!(shape(2,1,2,4,vec![0;7]).is_err());
        assert!(shape(2,MAX_DIM+1,1,4,vec![0;4]).is_err());
        assert!(shape(7,1,1,4,vec![0;4]).is_err());
        assert!(shape(2,1,2,u32::MAX,vec![0;4]).is_err());
    }
    #[test]
    fn pointer_events_require_real_frame_and_strictly_new_qpc() {
        assert_eq!(event_qpc(0,100,10,false,true),None);
        assert_eq!(event_qpc(100,101,10,false,true),Some(101));
        assert_eq!(event_qpc(0,101,100,true,true),Some(101));
        assert_eq!(event_qpc(0,101,101,true,true),None);
        assert_eq!(event_qpc(0,101,100,true,false),None);
        assert_eq!(event_qpc(100,99,10,true,true),Some(100));
        assert_eq!(event_qpc(-1,-3,0,true,true),None);
    }
    #[test]
    fn synthetic_d3d11_cursor_rect_keeps_other_pixels() -> Result<()> {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        let (mut device, mut context) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None::<&IDXGIAdapter>, D3D_DRIVER_TYPE_WARP, HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION,
                Some(&mut device), None, Some(&mut context),
            )?;
        }
        let device = device.ok_or(Error::Target)?;
        let context = context.ok_or(Error::Target)?;
        let d = D3D11_TEXTURE2D_DESC{
            Width:4, Height:4, MipLevels:1, ArraySize:1,
            Format:DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0}, ..Default::default()
        };
        let bg = [10u8,20,30,255].repeat(16);
        let init = D3D11_SUBRESOURCE_DATA{pSysMem:bg.as_ptr().cast(),SysMemPitch:16,SysMemSlicePitch:0};
        let mut surface = None;
        unsafe { device.CreateTexture2D(&d,Some(&init),Some(&mut surface))?; }
        let surface = surface.ok_or(Error::Format)?;
        let mut cursor = Cursor { visible:true,position:(3,3),
            shape:Some(shape(2,2,2,8,vec![9,8,7,255].repeat(4))?), ..Default::default() };
        cursor.render(&device,&context,&surface,(4,4))?;
        let d = D3D11_TEXTURE2D_DESC{Usage:D3D11_USAGE_STAGING,
            CPUAccessFlags:D3D11_CPU_ACCESS_READ.0 as u32, ..d};
        let mut readback = None;
        unsafe { device.CreateTexture2D(&d,None,Some(&mut readback))?; }
        let readback = readback.ok_or(Error::Format)?;
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        let mut actual = vec![0u8;64];
        unsafe {
            context.CopyResource(&readback,&surface);
            context.Map(&readback,0,D3D11_MAP_READ,0,Some(&mut map))?;
            let valid = !map.pData.is_null() && map.RowPitch >= 16;
            if valid {
                for y in 0..4 {
                    std::ptr::copy_nonoverlapping(
                        map.pData.cast::<u8>().add(y * map.RowPitch as usize),
                        actual.as_mut_ptr().add(y*16),16);
                }
            }
            context.Unmap(&readback,0);
            assert!(valid);
        }
        let mut expected = bg;
        expected[60..64].copy_from_slice(&[9,8,7,255]);
        assert_eq!(actual,expected);
        Ok(())
    }
}