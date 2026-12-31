use tao::{window::Window,platform::windows::WindowExtWindows};
use windows_sys::Win32::{Foundation::{POINT,RECT,HWND},Graphics::Gdi::{GetMonitorInfoW,MonitorFromPoint,MonitorFromWindow,MONITORINFO,MONITOR_DEFAULTTONEAREST},UI::WindowsAndMessaging::{GetCursorPos,GetWindowRect,SetWindowPos,SWP_NOSIZE,SWP_NOZORDER,SWP_NOACTIVATE}};

// Work-area coordinates and the actual DPI-adjusted outer window rectangle
// are in Windows screen coordinates. Center on the monitor where Setup was
// opened (cursor monitor); fall back to the window monitor.
fn origin(left:i32,top:i32,right:i32,bottom:i32,w:i32,h:i32)->(i32,i32){
 let ax=((right as i64-left as i64-w.max(0) as i64)/2).max(0);
 let ay=((bottom as i64-top as i64-h.max(0) as i64)/2).max(0);
 ((left as i64+ax).clamp(i32::MIN as i64,i32::MAX as i64) as i32,(top as i64+ay).clamp(i32::MIN as i64,i32::MAX as i64) as i32)
}
pub fn center(window:&Window)->bool{
 let hwnd=window.hwnd() as HWND;
 unsafe {
  let mut pt=POINT{x:0,y:0};
  let mon=if GetCursorPos(&mut pt)!=0{MonitorFromPoint(pt,MONITOR_DEFAULTTONEAREST)}else{MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST)};
  if mon.is_null(){return false}
  let mut info:MONITORINFO=std::mem::zeroed();
  info.cbSize=std::mem::size_of::<MONITORINFO>() as u32;
  let mut rect:RECT=std::mem::zeroed();
  if GetMonitorInfoW(mon,&mut info)==0 || GetWindowRect(hwnd,&mut rect)==0{return false}
  let a=info.rcWork;
  let(x,y)=origin(a.left,a.top,a.right,a.bottom,rect.right.saturating_sub(rect.left),rect.bottom.saturating_sub(rect.top));
  SetWindowPos(hwnd,std::ptr::null_mut(),x,y,0,0,SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE)!=0
 }
}
#[cfg(test)]
mod tests{
 use super::origin;
 #[test]fn centers_in_work_area(){assert_eq!(origin(0,0,1920,1040,960,540),(480,250));}
 #[test]fn negative_monitor_origin(){assert_eq!(origin(-1920,30,0,1080,960,540),(-1440,285));}
 #[test]fn high_dpi_window_uses_actual_pixels(){assert_eq!(origin(0,0,2560,1400,1440,810),(560,295));}
 #[test]fn oversized_window_keeps_top_left_accessible(){assert_eq!(origin(1920,50,3200,760,1440,810),(1920,50));}
}
