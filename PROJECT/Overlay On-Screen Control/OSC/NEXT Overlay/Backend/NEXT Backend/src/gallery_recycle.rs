#[cfg(windows)] mod native{
 use std::{ffi::c_void,os::windows::ffi::OsStrExt,path::Path};
 #[repr(C)] struct Guid{a:u32,b:u16,c:u16,d:[u8;8]}
 const CLSID:Guid=Guid{a:0x3ad05575,b:0x8857,c:0x4850,d:[0x92,0x77,0x11,0xb8,0x5b,0xdb,0x8e,0x09]};
 const IID_FILE_OPERATION:Guid=Guid{a:0x947aab5f,b:0x0a5c,c:0x4c13,d:[0xb4,0xd6,0x4b,0xf7,0x83,0x6f,0xc9,0xf8]};
 const IID_ITEM:Guid=Guid{a:0x43826d1e,b:0xe718,c:0x42ee,d:[0xbc,0x55,0xa1,0xe2,0x61,0xc3,0x7b,0xfe]};
 #[repr(C)] struct Obj{vt:*const usize}
 #[link(name="ole32")] extern "system"{fn CoInitializeEx(p:*mut c_void,flags:u32)->i32;fn CoUninitialize();fn CoCreateInstance(clsid:*const Guid,outer:*mut c_void,ctx:u32,iid:*const Guid,out:*mut *mut Obj)->i32;}
 #[link(name="shell32")] extern "system"{fn SHCreateItemFromParsingName(path:*const u16,ctx:*mut c_void,iid:*const Guid,out:*mut *mut Obj)->i32;}
 unsafe fn slot<T:Copy>(obj:*mut Obj,i:usize)->T{std::mem::transmute_copy(&*(*obj).vt.add(i))}
 unsafe fn release(obj:*mut Obj){let f:unsafe extern "system" fn(*mut Obj)->u32=slot(obj,2);f(obj);}
 pub fn recycle(path:&Path)->bool{unsafe{
  if CoInitializeEx(std::ptr::null_mut(),2)<0{return false}
  let result=(||{let mut item=std::ptr::null_mut();let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();if SHCreateItemFromParsingName(wide.as_ptr(),std::ptr::null_mut(),&IID_ITEM,&mut item)<0||item.is_null(){return false}
   let mut op=std::ptr::null_mut();let ok=if CoCreateInstance(&CLSID,std::ptr::null_mut(),1,&IID_FILE_OPERATION,&mut op)<0||op.is_null(){false}else{
    let flags:unsafe extern "system" fn(*mut Obj,u32)->i32=slot(op,5);let delete:unsafe extern "system" fn(*mut Obj,*mut Obj,*mut c_void)->i32=slot(op,18);let perform:unsafe extern "system" fn(*mut Obj)->i32=slot(op,21);let aborted:unsafe extern "system" fn(*mut Obj,*mut i32)->i32=slot(op,22);
    // FOFX_RECYCLEONDELETE forces Recycle Bin semantics. No permanent-delete fallback.
    let mut was_aborted=1;let ok=flags(op,0x00080000|0x0040|0x0004|0x0400)>=0&&delete(op,item,std::ptr::null_mut())>=0&&perform(op)>=0&&aborted(op,&mut was_aborted)>=0&&was_aborted==0&&!path.exists();release(op);ok
   };release(item);ok})();CoUninitialize();result
 }}
}
#[cfg(windows)] pub(super) use native::recycle;
#[cfg(not(windows))] pub(super) fn recycle(_: &std::path::Path)->bool{false}