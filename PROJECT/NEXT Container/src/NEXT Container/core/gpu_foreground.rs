/* Event-driven Game Profile GPU observation: one foreground hook, one bounded
 * worker. No recurring process scan, GPU sampling or window polling. */
use super::{gpu_manager, gpu_profiles, gpu_telemetry, EventPublisher, Log};
use serde_json::json;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},

    mem,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{atomic::{AtomicBool, Ordering}, mpsc::{self, SyncSender}, Arc, Mutex},
    thread,
    time::Duration,
};
const EVENT_SYSTEM_FOREGROUND: u32 = 3;
const WM_QUIT: u32 = 0x0012;
const WINEVENT_OUTOFCONTEXT: u32 = 0;
const WINEVENT_SKIPOWNPROCESS: u32 = 2;
const MAX_SEEN: usize = 256;

#[repr(C)]
struct Message { hwnd:isize, message:u32, w_param:usize, l_param:isize, time:u32, x:i32,y:i32, private:u32 }
#[repr(C)]
#[derive(Default)]
struct FileTime { low:u32, high:u32 }
#[link(name="user32")]
extern "system" {
 fn SetWinEventHook(min:u32,max:u32,module:isize,cb:extern "system" fn(isize,u32,isize,i32,i32,u32,u32),pid:u32,tid:u32,flags:u32)->isize;
 fn UnhookWinEvent(h:isize)->i32;
 fn GetForegroundWindow()->isize;
 fn GetWindowThreadProcessId(hwnd:isize,pid:*mut u32)->u32;
 fn GetMessageW(msg:*mut Message,hwnd:isize,min:u32,max:u32)->i32;
 fn PeekMessageW(msg:*mut Message,hwnd:isize,min:u32,max:u32,remove:u32)->i32;
 fn PostThreadMessageW(tid:u32,msg:u32,w:usize,l:isize)->i32;
}
#[link(name="kernel32")]
extern "system" {
 fn GetCurrentThreadId()->u32;
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->isize;
 fn GetProcessTimes(h:isize,created:*mut FileTime,exited:*mut FileTime,kernel:*mut FileTime,user:*mut FileTime)->i32;
 fn QueryFullProcessImageNameW(h:isize,flags:u32,name:*mut u16,size:*mut u32)->i32;
 fn CloseHandle(h:isize)->i32;
}
thread_local! { static SENDER: RefCell<Option<(SyncSender<()>,SyncSender<()>)>> = const { RefCell::new(None) }; }
extern "system" fn changed(_:isize,event:u32,hwnd:isize,_object:i32,_child:i32,_thread:u32,_time:u32){
 if event==EVENT_SYSTEM_FOREGROUND && hwnd!=0 {
  SENDER.with(|s|{if let Ok(sender)=s.try_borrow(){if let Some((detect,gpu))=sender.as_ref(){let _=detect.try_send(());let _=gpu.try_send(());}}});
 }
}
pub(super) fn foreground()->Option<(u32,u64,String)> {
 let hwnd=unsafe{GetForegroundWindow()};if hwnd==0{return None}
 let mut pid=0;unsafe{GetWindowThreadProcessId(hwnd,&mut pid)};if pid==0||pid==std::process::id(){return None}
 let h=unsafe{OpenProcess(0x1000,0,pid)};if h==0{return None}
 let (mut c,mut e,mut k,mut u)=(FileTime::default(),FileTime::default(),FileTime::default(),FileTime::default());
 let mut image=vec![0u16;32768];let mut len=image.len() as u32;
 let ok=unsafe{GetProcessTimes(h,&mut c,&mut e,&mut k,&mut u)}!=0
  &&unsafe{QueryFullProcessImageNameW(h,0,image.as_mut_ptr(),&mut len)}!=0;
 unsafe{CloseHandle(h)};
 if !ok{return None}
 // The window and process identity must still refer to the same foreground.
 let mut latest_pid=0;let latest=unsafe{GetForegroundWindow()};
 if latest!=hwnd||unsafe{GetWindowThreadProcessId(latest,&mut latest_pid)}==0||latest_pid!=pid{return None}
 let exe=String::from_utf16(image.get(..len as usize)?).ok()?;
 Some((pid,(u64::from(c.high)<<32)|u64::from(c.low),exe))
}
fn gpu_notifications_enabled()->bool{
 let addr:SocketAddr="127.0.0.1:59015".parse().expect("fixed loopback address");
 let Ok(mut s)=TcpStream::connect_timeout(&addr,Duration::from_millis(700)) else{return false};
 let _=s.set_read_timeout(Some(Duration::from_secs(1)));let _=s.set_write_timeout(Some(Duration::from_secs(1)));
 if s.write_all(b"GET /v1/overlay-data HTTP/1.1\r\nHost: 127.0.0.1:59015\r\nConnection: close\r\n\r\n").is_err(){return false}
 let mut out=Vec::new();if s.take(256*1024).read_to_end(&mut out).is_err(){return false}
 let Some(split)=out.windows(4).position(|w|w==b"\r\n\r\n") else{return false};
 if !out.starts_with(b"HTTP/1.1 200 ")&&!out.starts_with(b"HTTP/1.0 200 "){return false}
 serde_json::from_slice::<serde_json::Value>(&out[split+4..]).ok().is_some_and(|v|v["values"].is_object()&&v["values"]["gpuNotifications"].as_bool().unwrap_or(true))
}
#[derive(Default)]
struct Seen{rows:HashMap<(u32,u64,String),bool>,order:VecDeque<(u32,u64,String)>}
impl Seen{
 fn contains(&self,key:&(u32,u64,String))->bool{self.rows.contains_key(key)}
 fn insert(&mut self,key:(u32,u64,String)){if self.rows.contains_key(&key){return}self.rows.insert(key.clone(),true);self.order.push_back(key);if self.order.len()>MAX_SEEN{if let Some(old)=self.order.pop_front(){self.rows.remove(&old);}}}
}
fn observed(result:&serde_json::Value,pid:u32)->bool{
 result["pid"].as_u64()==Some(u64::from(pid))&&result["state"].as_str()==Some("Verified")&&result["adapters"].as_array().is_some_and(|a|a.len()==1&&a[0]["name"].as_str().is_some_and(|n|!n.is_empty()))
}
pub(super) struct GpuForegroundWatcher{stop:Arc<AtomicBool>,thread_id:u32,hook:Option<thread::JoinHandle<()>>,worker:Option<thread::JoinHandle<()>>,detector:Option<thread::JoinHandle<()>>,ontology_publisher:Option<thread::JoinHandle<()>>}
impl GpuForegroundWatcher{
 pub(super) fn start(log:Log,publish:EventPublisher)->std::io::Result<Self>{
  let (tx,rx)=mpsc::sync_channel::<()>(1);
  let (detect_tx,detect_rx)=mpsc::sync_channel::<()>(1);
  let (init_tx,init_rx)=mpsc::sync_channel::<Result<u32,std::io::Error>>(1);
  let stop=Arc::new(AtomicBool::new(false));
  let hook=thread::Builder::new().name("next-gpu-foreground-events".into()).spawn(move||{
   let mut message:Message=unsafe{mem::zeroed()};unsafe{PeekMessageW(&mut message,0,0,0,0)};
   let tid=unsafe{GetCurrentThreadId()};
   SENDER.with(|s|*s.borrow_mut()=Some((detect_tx.clone(),tx.clone())));
   let handle=unsafe{SetWinEventHook(EVENT_SYSTEM_FOREGROUND,EVENT_SYSTEM_FOREGROUND,0,changed,0,0,WINEVENT_OUTOFCONTEXT|WINEVENT_SKIPOWNPROCESS)};
   if handle==0{let _=init_tx.send(Err(std::io::Error::last_os_error()));SENDER.with(|s|s.borrow_mut().take());return}
   let _=init_tx.send(Ok(tid));let _=detect_tx.try_send(());let _=tx.try_send(());
   while unsafe{GetMessageW(&mut message,0,0,0)}>0 {}
   unsafe{UnhookWinEvent(handle)};SENDER.with(|s|s.borrow_mut().take());
  })?;
  let tid=match init_rx.recv(){Ok(Ok(v))=>v,Ok(Err(e))=>{let _=hook.join();return Err(e)},Err(_)=>{let _=hook.join();return Err(std::io::Error::other("foreground hook exited"))}};
  //   // Ontology detection has its own bounded event lane. It does not wait for
  // the GPU notifier's debounce, telemetry sampling, retry or network.
  // The publisher separately delivers the latest immutable generation; slow
  // Backend responses cannot delay the authoritative local game state.
  let (publish_tx,publish_rx)=mpsc::sync_channel::<()>(1);
  let latest=Arc::new(Mutex::new(None::<(serde_json::Value,u128)>));
  let deliver=latest.clone();let publisher_halt=stop.clone();let ontology_log=log.clone();let ontology_publish=publish.clone();
  let ontology_publisher=match thread::Builder::new().name("next-ontology-publish".into()).spawn(move||{
   while publish_rx.recv().is_ok(){
    if publisher_halt.load(Ordering::Relaxed){break}
    let state=deliver.lock().ok().and_then(|mut v|v.take());
    if let Some((state,detect_us))=state {
     let id=state["foregroundGame"]["gameId"].as_str().unwrap_or("none");
     ontology_log(format!("[ontology] generation={} game={} detect_us={}",state["generation"],id,detect_us));
     if let Err(error)=ontology_publish(json!({"events":[{"name":"/Duluka/v1/OntologyForegroundState","data":state}]})){
      ontology_log(format!("[ontology] foreground event delivery failed: {error}"));
     }
    }
   }
  }){
   Ok(worker)=>worker,Err(e)=>{unsafe{PostThreadMessageW(tid,WM_QUIT,0,0)};let _=hook.join();return Err(e)}
  };
  let detector_halt=stop.clone();
  let detector=match thread::Builder::new().name("next-ontology-detect".into()).spawn(move||{
   while detect_rx.recv().is_ok(){
    if detector_halt.load(Ordering::Relaxed){break}
    while detect_rx.try_recv().is_ok(){}
    let start=std::time::Instant::now();
    let current=foreground();
    if let Some(state)=super::ontology::record_foreground(current.as_ref().map(|(p,c,x)|(*p,*c,x.as_str()))){
     if let Ok(mut slot)=latest.lock(){*slot=Some((state,start.elapsed().as_micros()));let _=publish_tx.try_send(());}
    }
   }
  }){
   Ok(worker)=>worker,Err(e)=>{stop.store(true,Ordering::Relaxed);unsafe{PostThreadMessageW(tid,WM_QUIT,0,0)};let _=hook.join();let _=ontology_publisher.join();return Err(e)}
  };
let halt=stop.clone();let worker_log=log.clone();
  let worker=match thread::Builder::new().name("next-gpu-foreground-check".into()).spawn(move||{
   let mut seen=Seen::default();
   while rx.recv().is_ok(){
    if halt.load(Ordering::Relaxed){break}
    // Coalesce focus churn without global polling. Read only the latest foreground.
    thread::sleep(Duration::from_millis(650));
    while rx.try_recv().is_ok(){}
    if halt.load(Ordering::Relaxed){break}
    let Some((pid,created,exe))=foreground() else{continue};
    let key=(pid,created,exe.to_lowercase());
    if seen.contains(&key)||!gpu_profiles::profile_exists(&exe).unwrap_or(false)||!gpu_notifications_enabled(){continue}
    // One bounded retry for initial game startup before the 3D engine is active.
    for attempt in 0..2 {
     if halt.load(Ordering::Relaxed)||foreground().is_none_or(|(p,c,x)|p!=pid||c!=created||!x.eq_ignore_ascii_case(&exe)){break}
     let Ok(adapters)=gpu_manager::telemetry_adapter_ids() else{break};
     let body=json!({"exePath":exe}).to_string();
     let (status,result)=gpu_telemetry::runtime_check(body.as_bytes(),&adapters);
     if status==200&&observed(&result,pid){
      if publish(json!({"events":[{"name":"/Duluka/v1/GpuRuntimeState","data":result}]})).is_ok(){seen.insert(key.clone());worker_log("[gpu-notifier] verified foreground profile event published".into());break}
     }
     if attempt==0{thread::sleep(Duration::from_millis(1400))}
    }
   }
  }){
   Ok(worker)=>worker,Err(e)=>{stop.store(true,Ordering::Relaxed);unsafe{PostThreadMessageW(tid,WM_QUIT,0,0)};let _=hook.join();let _=detector.join();let _=ontology_publisher.join();return Err(e)}
  };
  log("[gpu-notifier] foreground event watcher ready".into());
  log("[ontology] independent foreground detection and publication lanes ready".into());
  Ok(Self{stop,thread_id:tid,hook:Some(hook),worker:Some(worker),detector:Some(detector),ontology_publisher:Some(ontology_publisher)})
 }
}
impl Drop for GpuForegroundWatcher{
 fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);unsafe{PostThreadMessageW(self.thread_id,WM_QUIT,0,0)};if let Some(t)=self.hook.take(){let _=t.join();}if let Some(t)=self.worker.take(){let _=t.join();}if let Some(t)=self.detector.take(){let _=t.join();}if let Some(t)=self.ontology_publisher.take(){let _=t.join();}}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn verified_only_exact_pid_and_adapter(){assert!(observed(&json!({"state":"Verified","pid":42,"adapters":[{"name":"GPU"}]}),42));assert!(!observed(&json!({"state":"Unknown","pid":42,"adapters":[]}),42));assert!(!observed(&json!({"state":"Verified","pid":43,"adapters":[{"name":"GPU"}]}),42));assert!(!observed(&json!({"state":"MultipleAdapters","pid":42,"adapters":[{"name":"GPU"},{"name":"Other"}]}),42));}
 #[test]fn bounded_identity_dedupe(){let mut s=Seen::default();let a=(1,5,"game.exe".into());s.insert(a.clone());assert!(s.contains(&a));assert!(!s.contains(&(1,6,"game.exe".into())));for i in 2..300{s.insert((i,5,"game.exe".into()));}assert_eq!(s.rows.len(),MAX_SEEN);assert!(!s.contains(&a));}
}
