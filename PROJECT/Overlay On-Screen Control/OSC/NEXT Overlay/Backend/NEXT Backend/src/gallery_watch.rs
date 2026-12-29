#[cfg(windows)] mod native{
 use std::{ffi::c_void,os::windows::ffi::OsStrExt,path::Path};
 #[link(name="kernel32")] extern "system"{fn FindFirstChangeNotificationW(p:*const u16,subtree:i32,filter:u32)->*mut c_void;fn FindNextChangeNotification(h:*mut c_void)->i32;fn FindCloseChangeNotification(h:*mut c_void)->i32;fn WaitForSingleObject(h:*mut c_void,ms:u32)->u32;}
 pub struct Watch(usize);
 impl Watch{
  pub fn open(root:&Path)->Option<Self>{let w:Vec<u16>=root.as_os_str().encode_wide().chain(Some(0)).collect();let h=unsafe{FindFirstChangeNotificationW(w.as_ptr(),1,1|2|8|16)};if h as isize == -1||h.is_null(){None}else{Some(Self(h as usize))}}
  // Non-blocking; the kernel only signals actual filesystem changes.
  pub fn changed(&self)->Option<bool>{unsafe{match WaitForSingleObject(self.0 as *mut _,0){0=>if FindNextChangeNotification(self.0 as *mut _)!=0{Some(true)}else{None},258=>Some(false),_=>None}}}
 }
 impl Drop for Watch{fn drop(&mut self){unsafe{FindCloseChangeNotification(self.0 as *mut _);}}}
}
#[cfg(windows)] pub(super) use native::Watch;
#[cfg(not(windows))] pub(super) struct Watch;
#[cfg(not(windows))] impl Watch{pub fn open(_: &std::path::Path)->Option<Self>{None}pub fn changed(&self)->Option<bool>{None}}