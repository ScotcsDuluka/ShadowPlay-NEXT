use std::{io::{BufRead,BufReader,Write},path::Path,process::{Child,ChildStdin,Command,Stdio},sync::{Mutex,OnceLock,mpsc::{self,Receiver}},time::Duration,thread};
use serde_json::{json,Value};
struct Worker{child:Child,input:ChildStdin,output:Receiver<Value>}
impl Drop for Worker{fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}}
impl Worker{
 fn start()->Option<Self>{
  let exe=std::env::current_exe().ok()?.parent()?.join("GalleryProvider").join("NEXT Gallery Provider.exe");
  if !exe.is_file(){return None}
  let mut c=Command::new(exe);c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
  #[cfg(windows)]{use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}
  let mut child=c.spawn().ok()?;let input=child.stdin.take()?;let out=child.stdout.take()?;let(tx,rx)=mpsc::channel();
  thread::spawn(move||{let reader=BufReader::new(out);for line in reader.lines(){let Ok(line)=line else{break};if let Some(v)=line.strip_prefix("NEXT_GALLERY_RESPONSE:"){if v.len()>1_500_000{break}if let Ok(v)=serde_json::from_str(v){if tx.send(v).is_err(){break}}}}});Some(Self{child,input,output:rx})
 }
 fn request(&mut self,path:&Path,w:i32,h:i32)->Option<Option<String>>{
  let data=serde_json::to_string(&json!({"file":path.to_string_lossy(),"width":w,"height":h})).ok()?;
  self.input.write_all(data.as_bytes()).ok()?;self.input.write_all(b"\n").ok()?;self.input.flush().ok()?;
  let res=self.output.recv_timeout(Duration::from_secs(28)).ok()?;
  if res["ok"].as_bool()!=Some(true){return Some(None)}
  let thumb=res["thumbnail"].as_str()?;if thumb.starts_with("data:image/png;base64,")&&thumb.len()<=1_048_576{Some(Some(thumb.into()))}else{Some(None)}
 }
}
static WORKER:OnceLock<Mutex<Option<Worker>>>=OnceLock::new();
pub(super) fn get(path:&Path,w:i32,h:i32)->Option<String>{
 let mut lock=WORKER.get_or_init(Default::default).lock().ok()?;
 if lock.is_none(){*lock=Worker::start()}
 let result=lock.as_mut()?.request(path,w,h);
 if result.is_none(){*lock=None;}result.flatten()
}