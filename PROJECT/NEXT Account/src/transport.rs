//! Windows HTTPS transport owned by Container USER. No credentials are exposed to CEF.
use serde_json::Value;
use std::{ffi::c_void,ptr};
type H=*mut c_void;
#[derive(Debug,Clone,PartialEq,Eq)]pub enum NetworkError{Input,Unavailable,Security,Malformed,TooLarge}
#[derive(Debug)]pub struct Reply{pub status:u16,pub json:Value}
pub trait AccountTransport:Send+Sync{fn request(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>;}
#[cfg(windows)]
#[link(name="winhttp")]
extern "system"{
 fn WinHttpOpen(agent:*const u16,access:u32,proxy:*const u16,bypass:*const u16,flags:u32)->H;
 fn WinHttpSetTimeouts(h:H,resolve:i32,connect:i32,send:i32,receive:i32)->i32;
 fn WinHttpConnect(session:H,server:*const u16,port:u16,reserved:u32)->H;
 fn WinHttpOpenRequest(connect:H,verb:*const u16,path:*const u16,version:*const u16,referrer:*const u16,types:*const *const u16,flags:u32)->H;
 fn WinHttpSetOption(h:H,option:u32,buffer:*const c_void,size:u32)->i32;
 fn WinHttpSendRequest(h:H,headers:*const u16,header_len:u32,body:*const c_void,body_len:u32,total:u32,context:usize)->i32;
 fn WinHttpReceiveResponse(h:H,reserved:*mut c_void)->i32;
 fn WinHttpQueryHeaders(h:H,level:u32,name:*const u16,buf:*mut c_void,size:*mut u32,index:*mut u32)->i32;
 fn WinHttpReadData(h:H,buffer:*mut c_void,len:u32,read:*mut u32)->i32;
 fn WinHttpCloseHandle(h:H)->i32;
}
#[cfg(windows)]#[link(name="kernel32")]extern "system"{fn GetLastError()->u32;}
#[cfg(windows)]struct Handle(H);
#[cfg(windows)]impl Drop for Handle{fn drop(&mut self){unsafe{WinHttpCloseHandle(self.0);}}}
#[cfg(windows)]fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(std::iter::once(0)).collect()}
#[cfg(windows)]fn error()->NetworkError{let e=unsafe{GetLastError()};match e{12002|12007|12029|12030|12031=>NetworkError::Unavailable,_=>NetworkError::Security}}
#[cfg(windows)]fn handle(h:H)->Result<Handle,NetworkError>{if h.is_null(){Err(error())}else{Ok(Handle(h))}}
pub struct DulukaHttps{host:String}
impl DulukaHttps{
 // The canonical public hostname is sourced from the existing Duluka Community client.
 pub fn canonical()->Self{Self{host:"aorus-desktop.taile6314b.ts.net".into()}}
 fn valid_path(path:&str)->bool{path.len()<=1024&&path.starts_with("/v1/")&&!path.contains("..")&&path.bytes().all(|b|b.is_ascii_alphanumeric()||b"/_-?=&.".contains(&b))}
}
impl AccountTransport for DulukaHttps{
 #[cfg(windows)]fn request(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{
  if !matches!(method,"GET"|"POST")||!Self::valid_path(path)||bearer.is_some_and(|t|t.len()>1024||t.is_empty()||!t.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_.".contains(&b))){return Err(NetworkError::Input)}
  let bytes=body.map(serde_json::to_vec).transpose().map_err(|_|NetworkError::Input)?.unwrap_or_default();if bytes.len()>64*1024{return Err(NetworkError::Input)}
  let headers=format!("Accept: application/json\r\nCache-Control: no-store\r\n{}{}",if body.is_some(){"Content-Type: application/json\r\n"}else{""},bearer.map(|t|format!("Authorization: Bearer {t}\r\n")).unwrap_or_default());
  unsafe{
    let session=handle(WinHttpOpen(wide("ShadowPlay NEXT Account").as_ptr(),4,ptr::null(),ptr::null(),0))?;
    if WinHttpSetTimeouts(session.0,3000,5000,5000,8000)==0{return Err(error())}
    let connection=handle(WinHttpConnect(session.0,wide(&self.host).as_ptr(),443,0))?;
    let request=handle(WinHttpOpenRequest(connection.0,wide(method).as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
    // Cookies, redirects and automatic authentication are disabled; never forward a bearer to a redirect.
    let disable=7u32;
    if WinHttpSetOption(request.0,63,(&disable as *const u32).cast(),4)==0{return Err(error())}
    let w=wide(&headers);
    if WinHttpSendRequest(request.0,w.as_ptr(),(w.len()-1) as u32,bytes.as_ptr().cast(),bytes.len() as u32,bytes.len() as u32,0)==0{return Err(error())}
    if WinHttpReceiveResponse(request.0,ptr::null_mut())==0{return Err(error())}
    let mut status=0u32;let mut size=4u32;
    if WinHttpQueryHeaders(request.0,19|0x20000000,ptr::null(),(&mut status as *mut u32).cast(),&mut size,ptr::null_mut())==0{return Err(error())}
    if !(100..=599).contains(&status)|| (300..400).contains(&status){return Err(NetworkError::Security)}
    let mut output=Vec::new();let mut chunk=[0u8;8192];
    loop{let mut read=0;if WinHttpReadData(request.0,chunk.as_mut_ptr().cast(),chunk.len() as u32,&mut read)==0{return Err(error())}if read==0{break}if output.len()+read as usize>1024*1024{return Err(NetworkError::TooLarge)}output.extend_from_slice(&chunk[..read as usize]);}
    let json=if status>=400{serde_json::from_slice(&output).unwrap_or(Value::Null)}else{serde_json::from_slice(&output).map_err(|_|NetworkError::Malformed)?};
    Ok(Reply{status:status as u16,json})
  }
 }
 #[cfg(not(windows))]fn request(&self,_:&str,_:&str,_:Option<&Value>,_:Option<&str>)->Result<Reply,NetworkError>{Err(NetworkError::Security)}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn only_relative_api_paths(){assert!(DulukaHttps::valid_path("/v1/community/profiles/duluka_acc_a?media=1"));for bad in ["https://evil/v1/","/v1/../admin","/v1/x\r\nHost:evil","/v1/x#secret","/ping"]{assert!(!DulukaHttps::valid_path(bad))}}
}
