//! Read a verified public Drive release artifact. The caller must supply an
//! independently authenticated file ID, exact size and SHA-256; a public feed
//! or user-provided URL alone is not an installation authorization.
use super::{R,fail,no_links,valid_hash};
use sha2::{Digest,Sha256};
use std::{ffi::c_void,fs::{self,OpenOptions},io::{self,Write},path::Path,time::{Duration,Instant}};
use std::os::windows::fs::OpenOptionsExt;
use windows_sys::Win32::Networking::WinHttp::*;
const HOST:&str="drive.usercontent.google.com";
const MAGIC:[u8;6]=[0x37,0x7a,0xbc,0xaf,0x27,0x1c];
const MAX:u64=2*1024*1024*1024;
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn path(id:&str)->R<String>{
 if id.len()<5||id.len()>128||!id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){return Err(fail("invalid Drive file ID"))}
 // Explicit fixed provider confirmation for a large public file; no cookies,
 // dynamic redirects or authorization headers are accepted.
 Ok(format!("/download?id={id}&export=download&confirm=t"))
}
struct H(*mut c_void);
impl H{fn new(p:*mut c_void)->R<Self>{if p.is_null(){Err(io::Error::last_os_error().into())}else{Ok(Self(p))}}}
impl Drop for H{fn drop(&mut self){unsafe{WinHttpCloseHandle(self.0)};}}
fn ok(v:i32)->R<()>{if v==0{Err(io::Error::last_os_error().into())}else{Ok(())}}
pub fn download_7z<F:FnMut(u64,u64)>(id:&str,expected_size:u64,expected_hash:&str,destination:&Path,progress:F)->R<()>{download_7z_cancellable(id,expected_size,expected_hash,destination,progress,||false)}
fn cancelled()->Box<dyn std::error::Error>{io::Error::new(io::ErrorKind::Interrupted,"Package download cancelled").into()}
fn retry_log(line:&str){if let Ok(p)=std::env::current_dir(){if let Ok(mut f)=OpenOptions::new().create(true).append(true).open(p.join("setup-runtime.log")){let _=writeln!(f,"{line}");}}}
pub fn transient(e:&(dyn std::error::Error+'static))->bool {
 e.downcast_ref::<io::Error>().is_some_and(|v|matches!(v.raw_os_error(),Some(12002|12007|12029|12030|12031|12152)) || matches!(v.kind(),io::ErrorKind::TimedOut|io::ErrorKind::ConnectionReset|io::ErrorKind::ConnectionAborted))
}
pub fn retry_pause(cancel:impl Fn()->bool,attempt:u32)->bool{
 for _ in 0..(attempt*10){if cancel(){return false}std::thread::sleep(Duration::from_millis(100));} !cancel()
}
pub fn download_7z_cancellable<F:FnMut(u64,u64),C:Fn()->bool>(id:&str,expected_size:u64,expected_hash:&str,destination:&Path,mut progress:F,cancel:C)->R<()> {
 for attempt in 1..=3{
  if cancel(){return Err(cancelled())}
  match download_once(id,expected_size,expected_hash,destination,&mut progress,&cancel){
   Ok(())=>return Ok(()),
   Err(e) if transient(e.as_ref()) && attempt<3 => {retry_log(&format!("Package network timeout/connection error; retry {}/3: {}",attempt+1,e));if !retry_pause(&cancel,attempt){return Err(cancelled())}},
   Err(e) if transient(e.as_ref()) => return Err(fail(&format!("Google Drive connection timed out after 3 attempts. Check internet and retry. ({e})"))),
   Err(e)=>return Err(e)
  }
 } unreachable!()
}
// Interrupted downloads own no installation state. Leave an old partial
// untouched; allocate a different sibling exclusively and never overwrite a
// final archive that appeared during transport.
fn reserve_partial(destination:&Path)->R<(std::path::PathBuf,fs::File)>{
    use std::sync::atomic::{AtomicU32,Ordering};
    static NEXT:AtomicU32=AtomicU32::new(0);
    for _ in 0..64 {
        let mut n=destination.as_os_str().to_owned();
        n.push(format!(".{:x}-{:x}.part",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        let p=std::path::PathBuf::from(n);
        no_links(&p)?;
        match OpenOptions::new().create_new(true).write(true).share_mode(0).open(&p) {
            Ok(f)=>return Ok((p,f)),
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
            Err(e)=>return Err(e.into()),
        }
    }
    Err(fail("No free download staging file"))
}
fn publish_partial(part:&Path,destination:&Path)->R<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW,MOVEFILE_WRITE_THROUGH};
    no_links(part)?;
    no_links(destination)?;
    let wide=|p:&Path|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    let (a,b)=(wide(part),wide(destination));
    ok(unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),MOVEFILE_WRITE_THROUGH)})
}
fn download_once<F:FnMut(u64,u64),C:Fn()->bool>(id:&str,expected_size:u64,expected_hash:&str,destination:&Path,mut progress:F,cancel:C)->R<()> {
 if cancel(){return Err(cancelled())}
 let request=path(id)?;
 if expected_size<6||expected_size>MAX||!valid_hash(expected_hash){return Err(fail("invalid trusted release size or digest"))}
 no_links(destination)?;let parent=destination.parent().ok_or_else(||fail("missing download directory"))?;no_links(parent)?;
 if !parent.is_dir()||destination.exists(){return Err(fail("download directory absent or target exists"))}
 let (part,mut output)=reserve_partial(destination)?;
 let result=(||->R<()>{unsafe{
  let session=H::new(WinHttpOpen(wide("ShadowPlay NEXT Package").as_ptr(),WINHTTP_ACCESS_TYPE_NO_PROXY,std::ptr::null(),std::ptr::null(),0))?;
  ok(WinHttpSetTimeouts(session.0,15000,20000,30000,45000))?;
  let conn=H::new(WinHttpConnect(session.0,wide(HOST).as_ptr(),443,0))?;
  let r=H::new(WinHttpOpenRequest(conn.0,wide("GET").as_ptr(),wide(&request).as_ptr(),std::ptr::null(),std::ptr::null(),std::ptr::null(),WINHTTP_FLAG_SECURE))?;
  let disabled=WINHTTP_DISABLE_COOKIES|WINHTTP_DISABLE_AUTHENTICATION|WINHTTP_DISABLE_REDIRECTS;let never=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
  ok(WinHttpSetOption(r.0,WINHTTP_OPTION_DISABLE_FEATURE,&disabled as *const _ as *const c_void,4))?;
  ok(WinHttpSetOption(r.0,WINHTTP_OPTION_REDIRECT_POLICY,&never as *const _ as *const c_void,4))?;
  ok(WinHttpSendRequest(r.0,wide("Accept: application/octet-stream, application/x-7z-compressed\r\nCache-Control: no-cache\r\n").as_ptr(),u32::MAX,std::ptr::null(),0,0,0))?;
  ok(WinHttpReceiveResponse(r.0,std::ptr::null_mut()))?;if cancel(){return Err(cancelled())}
  let mut code=0u32;let mut n=4u32;ok(WinHttpQueryHeaders(r.0,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,std::ptr::null(),&mut code as *mut _ as *mut c_void,&mut n,std::ptr::null_mut()))?;
  if matches!(code,408|429|500|502|503|504){return Err(io::Error::new(io::ErrorKind::TimedOut,format!("Google Drive HTTP {code}")).into())}if code!=200{return Err(fail(&format!("package download returned HTTP {code}")))}
  let mut header_size=0u32;n=4;
  ok(WinHttpQueryHeaders(r.0,WINHTTP_QUERY_CONTENT_LENGTH|WINHTTP_QUERY_FLAG_NUMBER,std::ptr::null(),&mut header_size as *mut _ as *mut c_void,&mut n,std::ptr::null_mut()))?;
  if u64::from(header_size)!=expected_size{return Err(fail("package Content-Length mismatch"))}
  let start=Instant::now();let mut hasher=Sha256::new();let mut total=0u64;let mut header=Vec::with_capacity(6);let mut block=vec![0u8;128*1024];
  loop{
   if cancel(){return Err(cancelled())}
   if start.elapsed()>Duration::from_secs(1800){return Err(fail("package download time limit exceeded"))}
   let mut got=0u32;ok(WinHttpReadData(r.0,block.as_mut_ptr() as *mut c_void,block.len() as u32,&mut got))?;
   if cancel(){return Err(cancelled())}if got==0{break}let bytes=&block[..got as usize];
   if header.len()<6{header.extend_from_slice(&bytes[..bytes.len().min(6-header.len())]);if header.len()==6&&header.as_slice()!=MAGIC{return Err(fail("response is not a 7z archive"))}}
   total=total.checked_add(got as u64).filter(|v|*v<=expected_size).ok_or_else(||fail("package exceeds authenticated size"))?;
   hasher.update(bytes);output.write_all(bytes)?;progress(total,expected_size);if cancel(){return Err(cancelled())}
  }
  if total!=expected_size||header.as_slice()!=MAGIC||!format!("{:x}",hasher.finalize()).eq_ignore_ascii_case(expected_hash){return Err(fail("package SHA-256 or size mismatch"))}
  if cancel(){return Err(cancelled())}output.sync_all()?;Ok(())
 }})();
 drop(output);
 match result {Ok(()) if cancel()=>{fs::remove_file(&part)?;Err(cancelled())},Ok(())=>publish_partial(&part,destination),Err(e)=>{fs::remove_file(&part)?;if cancel(){Err(cancelled())}else{Err(e)}}}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn stale_partial_and_colliding_final_are_never_overwritten()->R<()> {
    let dir=super::super::unique(&std::env::temp_dir(),"download")?;
    let final_path=dir.join("original.7z");
    let stale=dir.join("original.7z.part");
    fs::write(&stale,b"interrupted")?;
    let (first,mut f)=reserve_partial(&final_path)?;
    f.write_all(b"first")?;f.sync_all()?;drop(f);
    let (second,mut f)=reserve_partial(&final_path)?;
    f.write_all(b"second")?;f.sync_all()?;drop(f);
    publish_partial(&first,&final_path)?;
    assert!(publish_partial(&second,&final_path).is_err());
    assert_eq!(fs::read(&final_path)?,b"first");
    assert_eq!(fs::read(&second)?,b"second");
    assert_eq!(fs::read(&stale)?,b"interrupted");
    Ok(())
 }
 #[test]fn retry_only_network_errors(){assert!(transient(&io::Error::from_raw_os_error(12002)));assert!(transient(&io::Error::new(io::ErrorKind::TimedOut,"HTTP 503")));assert!(!transient(&io::Error::other("SHA mismatch")));assert!(!transient(&io::Error::from_raw_os_error(5)));assert!(!retry_pause(||true,1));} #[test]fn fixed_endpoint_only(){assert_eq!(path("1UFSZxyjlDLWgTvVKcozysg-haBHLhTr_").unwrap(),"/download?id=1UFSZxyjlDLWgTvVKcozysg-haBHLhTr_&export=download&confirm=t");for bad in ["https://example.com/a","abcde&confirm=no","../abcde","aaa?x","x"]{assert!(path(bad).is_err())}}
}
