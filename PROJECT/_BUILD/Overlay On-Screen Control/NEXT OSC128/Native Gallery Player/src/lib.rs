// Owned Desktop Gallery renderer. The original OSC remains the UI owner.
use std::{cell::RefCell,io::{Read,Write},net::TcpStream,path::Path,time::{Duration,Instant}};
use windows::{core::{PCWSTR,Result,Error,HRESULT,w},Win32::{Foundation::{HWND,HINSTANCE,LPARAM,LRESULT,WPARAM,SIZE,RECT,POINT},Graphics::Gdi::*,Media::MediaFoundation::*,System::{LibraryLoader::GetModuleHandleW,Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED,StructuredStorage::{PROPVARIANT,PROPVARIANT_0,PROPVARIANT_0_0,PROPVARIANT_0_0_0,PropVariantClear,PropVariantToInt64}},Variant::VT_I8},UI::WindowsAndMessaging::*}};
const INVALID:i32=0x80070057u32 as i32;
fn err(msg:&str)->Error{Error::new(HRESULT(0x80004005u32 as i32),msg)}
fn pct(s:&str)->String{const H:&[u8]=b"0123456789ABCDEF";let mut out=String::new();for b in s.bytes(){if b.is_ascii_alphanumeric()||matches!(b,b'-'|b'.'|b'_'|b'~'){out.push(b as char)}else{out.push('%');out.push(H[(b>>4)as usize]as char);out.push(H[(b&15)as usize]as char)}}out}
fn validate(raw:&str)->Result<String>{
 if raw.is_empty()||raw.len()>32767||raw.contains('\0')||!Path::new(raw).is_absolute(){return Err(err("absolute Gallery media path required"))}
 let ext=Path::new(raw).extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
 if !matches!(ext.as_str(),"mp4"|"m4v"|"mov"|"wmv"|"avi"|"mkv"|"webm"){return Err(err("unsupported native media extension"))}
 // Reuse the existing authorized Gallery boundary. HEAD does not transfer or transcode media.
 let mut s=TcpStream::connect_timeout(&"127.0.0.1:59014".parse().unwrap(),Duration::from_secs(1)).map_err(|_|err("NEXT Helper unavailable"))?;
 s.set_read_timeout(Some(Duration::from_secs(2))).ok();s.set_write_timeout(Some(Duration::from_secs(1))).ok();
 write!(s,"HEAD /__crimson/gallery-media?file={} HTTP/1.1\r\nHost: 127.0.0.1:59014\r\nOrigin: http://127.0.0.1:59014\r\nReferer: http://127.0.0.1:59014/next-overlay/osc/index.html\r\nSec-Fetch-Site: same-origin\r\nConnection: close\r\n\r\n",pct(raw)).map_err(|_|err("Gallery validation request failed"))?;
 let mut bytes=Vec::new();let mut b=[0u8;4096];while bytes.len()<16384{let n=s.read(&mut b).map_err(|_|err("Gallery validation failed"))?;if n==0{break}bytes.extend_from_slice(&b[..n]);if bytes.windows(4).any(|v|v==b"\r\n\r\n"){break}}let head=std::str::from_utf8(&bytes).map_err(|_|err("invalid Gallery response"))?;
 let status=head.lines().next().unwrap_or("");if status.split_whitespace().nth(1)!=Some("200"){eprintln!("NEXT_GALLERY_HEAD_STATUS {}",status);return Err(err("file not permitted by selected Gallery"))}
 let actual=std::fs::canonicalize(raw).map_err(|_|err("media file unavailable"))?;if !actual.is_file(){return Err(err("not a media file"))}
 let path=actual.to_string_lossy();Ok(path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned())
}
struct Session{com_owned:bool}
impl Session{unsafe fn start()->Result<Self>{let h=CoInitializeEx(None,COINIT_APARTMENTTHREADED);let com_owned=h.is_ok();if !com_owned&&h.0!=0x80010106u32 as i32{return Err(Error::from_hresult(h))}if let Err(e)=MFStartup(MF_VERSION,MFSTARTUP_FULL){if com_owned{CoUninitialize()}return Err(e)}Ok(Self{com_owned})}}
impl Drop for Session{fn drop(&mut self){unsafe{let _=MFShutdown();if self.com_owned{CoUninitialize()}}}}
unsafe extern "system" fn video_proc(hwnd:HWND,msg:u32,wparam:WPARAM,lparam:LPARAM)->LRESULT{if msg==WM_NCHITTEST{return LRESULT(HTTRANSPARENT as isize)}if msg==WM_PAINT{let mut ps=PAINTSTRUCT::default();let _=BeginPaint(hwnd,&mut ps);PLAYER.with(|slot|{if let Ok(p)=slot.try_borrow(){if let Some(p)=p.as_ref(){if p.hwnd==hwnd{let _=p.inner.UpdateVideo();}}}});let _=EndPaint(hwnd,&ps);return LRESULT(0)}DefWindowProcW(hwnd,msg,wparam,lparam)}
struct Player{inner:IMFPMediaPlayer,hwnd:HWND,parent:HWND,_session:Session,started:Instant,first_ready:u64,duration:f64,width:u32,height:u32,muted:bool,volume:f32,autoplay:bool,preroll_started:bool,rect:(i32,i32,i32,i32),visible:bool,last_screen:Option<(i32,i32,i32,i32)>}
impl Drop for Player{fn drop(&mut self){unsafe{let _=self.inner.Shutdown();let _=DestroyWindow(self.hwnd);}}}
#[repr(C)]
#[derive(Default,Clone,Copy)]
pub struct State{pub status:i32,pub ready:u32,pub width:u32,pub height:u32,pub duration:f64,pub position:f64,pub volume:f32,pub muted:u32,pub first_ready_ms:u64}
thread_local!{static PLAYER:RefCell<Option<Player>>=const{RefCell::new(None)};}
fn code(r:Result<()>)->i32{match r{Ok(())=>0,Err(e)=>e.code().0}}
#[no_mangle]pub unsafe extern "system" fn next_gallery_open(parent:isize,path:*const u16,len:u32,x:i32,y:i32,w:i32,h:i32,autoplay:u32,muted:u32,volume:f32)->i32{
 if parent==0||path.is_null()||len==0||len>32767||w<=0||h<=0||w>8192||h>8192{return INVALID}
 let raw=match String::from_utf16(std::slice::from_raw_parts(path,len as usize)){Ok(v)=>v,Err(_)=>return INVALID};
 let path=match validate(&raw){Ok(v)=>v,Err(e)=>{eprintln!("NEXT_GALLERY_VALIDATE_FAILED {}",e.message());return e.code().0}};let parent=HWND(parent as *mut _);if !IsWindow(Some(parent)).as_bool(){return INVALID}
 PLAYER.with(|slot|{let mut slot=slot.borrow_mut();slot.take();let result=(||->Result<Player>{
  let session=Session::start()?;let started=Instant::now();let instance=HINSTANCE(GetModuleHandleW(None)?.0);
  let cname=w!("NEXT_Native_Gallery_Surface");let wc=WNDCLASSW{lpfnWndProc:Some(video_proc),hInstance:instance,lpszClassName:cname,..Default::default()};let _=RegisterClassW(&wc);
  let hwnd=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW,cname,w!(""),WS_POPUP|WS_CLIPSIBLINGS,0,0,w,h,Some(parent),None,Some(instance),None)?;
  let wide:Vec<u16>=path.encode_utf16().chain(std::iter::once(0)).collect();let mut inner=None;
  if let Err(e)=MFPCreateMediaPlayer(PCWSTR(wide.as_ptr()),false,MFP_OPTION_NONE,None::<&IMFPMediaPlayerCallback>,Some(hwnd),Some(&mut inner)){let _=DestroyWindow(hwnd);return Err(e)}
  let Some(inner)=inner else{let _=DestroyWindow(hwnd);return Err(err("native player unavailable"))};
  let muted=muted!=0;let volume=volume.clamp(0.,1.);let _=inner.SetMute(if autoplay==0{true}else{muted});let _=inner.SetVolume(if autoplay==0{0.}else{volume});let _=inner.SetAspectRatioMode(MFVideoARMode_PreservePicture.0 as u32);
  let mut player=Player{inner,hwnd,parent,_session:session,started,first_ready:0,duration:0.,width:0,height:0,muted,volume,autoplay:autoplay!=0,preroll_started:false,rect:(x,y,w,h),visible:true,last_screen:None};position_surface(&mut player);Ok(player)
 })();match result{Ok(p)=>{*slot=Some(p);0},Err(e)=>{eprintln!("NEXT_GALLERY_OPEN_FAILED {}",e.message());e.code().0}}})
}
unsafe fn position_surface(p:&mut Player){
 let (x,y,w,h)=p.rect;
 if !p.visible||!IsWindowVisible(p.parent).as_bool(){if p.last_screen.take().is_some(){let _=ShowWindow(p.hwnd,SW_HIDE);}return}
 let mut pt=POINT{x,y};if !ClientToScreen(p.parent,&mut pt).as_bool(){return}
 let next=(pt.x,pt.y,w,h);if p.last_screen==Some(next){return}
 if SetWindowPos(p.hwnd,Some(HWND_TOP),pt.x,pt.y,w,h,SWP_NOACTIVATE|SWP_SHOWWINDOW).is_ok(){p.last_screen=Some(next);if p.first_ready!=0{let _=p.inner.UpdateVideo();}}
}
fn secs(mut p:PROPVARIANT)->Option<f64>{unsafe{let n=PropVariantToInt64(&p).ok();let _=PropVariantClear(&mut p);n.map(|v|v as f64/10_000_000.0)}}
#[no_mangle]pub unsafe extern "system" fn next_gallery_state(out:*mut State)->i32{
 if out.is_null(){return INVALID}PLAYER.with(|slot|{let mut slot=slot.borrow_mut();let Some(p)=slot.as_mut()else{*out=State::default();return INVALID};
 position_surface(p);let mut status=p.inner.GetState().unwrap_or(MFP_MEDIAPLAYER_STATE_EMPTY).0;let position=p.inner.GetPosition(&MFP_POSITIONTYPE_100NS).ok().and_then(secs).unwrap_or(0.);
 if p.duration<=0.{p.duration=p.inner.GetDuration(&MFP_POSITIONTYPE_100NS).ok().and_then(secs).unwrap_or(0.);}
 if p.width==0||p.height==0{let mut size=SIZE::default();if p.inner.GetNativeVideoSize(Some(&mut size),None).is_ok(){p.width=size.cx.max(0)as u32;p.height=size.cy.max(0)as u32;}}
 let metadata=p.width>0&&p.height>0&&p.duration>0.;if metadata&&!p.preroll_started{if p.inner.Play().is_ok(){p.preroll_started=true;}}if metadata&&p.preroll_started&&p.first_ready==0&&position>0.025f64.min(p.duration*0.2){if !p.autoplay{if p.inner.Pause().is_ok(){status=MFP_MEDIAPLAYER_STATE_PAUSED.0;let _=p.inner.SetMute(p.muted);let _=p.inner.SetVolume(p.volume);}else{return INVALID}}p.first_ready=p.started.elapsed().as_millis().max(1)as u64;let _=p.inner.UpdateVideo();}let ready=p.first_ready!=0;
 *out=State{status,ready:ready as u32,width:p.width,height:p.height,duration:p.duration,position,volume:p.volume,muted:p.muted as u32,first_ready_ms:p.first_ready};0})
}
#[no_mangle]pub unsafe extern "system" fn next_gallery_control(command:u32,value:f64)->i32{
 PLAYER.with(|slot|{let mut slot=slot.borrow_mut();let Some(p)=slot.as_mut()else{return INVALID};match command{
  1=>code(p.inner.Play()),2=>code(p.inner.Pause()),3=>{if !value.is_finite()||value<0.{return INVALID}let duration=p.inner.GetDuration(&MFP_POSITIONTYPE_100NS).ok().and_then(secs).unwrap_or(0.);let pos=value.min(if duration>0.{duration}else{value});let v=PROPVARIANT{Anonymous:PROPVARIANT_0{Anonymous:std::mem::ManuallyDrop::new(PROPVARIANT_0_0{vt:VT_I8,wReserved1:0,wReserved2:0,wReserved3:0,Anonymous:PROPVARIANT_0_0_0{hVal:(pos*10_000_000.)as i64}})}};code(p.inner.SetPosition(&MFP_POSITIONTYPE_100NS,&v))},
  4=>{let muted=value!=0.;let r=p.inner.SetMute(muted);if r.is_ok(){p.muted=muted}code(r)},
  5=>{if !value.is_finite(){return INVALID}let volume=value.clamp(0.,1.)as f32;let r=p.inner.SetVolume(volume);if r.is_ok(){p.volume=volume}code(r)},6=>code(p.inner.Stop()),_=>INVALID}})
}
#[no_mangle]pub unsafe extern "system" fn next_gallery_rect(x:i32,y:i32,w:i32,h:i32,visible:u32)->i32{PLAYER.with(|slot|{let mut slot=slot.borrow_mut();let Some(p)=slot.as_mut()else{return INVALID};if visible==0||w<=0||h<=0{p.visible=false;position_surface(p);return 0}if w>8192||h>8192{return INVALID}p.rect=(x,y,w,h);p.visible=true;position_surface(p);0})}
#[no_mangle]pub extern "system" fn next_gallery_close(){PLAYER.with(|slot|{slot.borrow_mut().take();});}
#[repr(C)]#[derive(Clone,Copy)]pub struct Hole{pub x:i32,pub y:i32,pub w:i32,pub h:i32}
#[no_mangle]pub unsafe extern "system" fn next_gallery_holes(rects:*const Hole,count:u32)->i32{
 if count>32||count>0&&rects.is_null(){return INVALID}
 PLAYER.with(|slot|{let s=slot.borrow();let Some(p)=s.as_ref()else{return INVALID};
 if count==0{return if SetWindowRgn(p.hwnd,None,true)!=0{0}else{INVALID}}
 let mut r=RECT::default();if GetClientRect(p.hwnd,&mut r).is_err(){return INVALID}
 let region=CreateRectRgn(0,0,r.right,r.bottom);if region.0.is_null(){return INVALID}
 for hole in std::slice::from_raw_parts(rects,count as usize){if hole.w<=0||hole.h<=0{continue}let cut=CreateEllipticRgn(hole.x,hole.y,hole.x.saturating_add(hole.w),hole.y.saturating_add(hole.h));if !cut.0.is_null(){let _=CombineRgn(Some(region),Some(region),Some(cut),RGN_DIFF);let _=DeleteObject(HGDIOBJ(cut.0));}}
 if SetWindowRgn(p.hwnd,Some(region),true)==0{let _=DeleteObject(HGDIOBJ(region.0));return INVALID}0
 })
}