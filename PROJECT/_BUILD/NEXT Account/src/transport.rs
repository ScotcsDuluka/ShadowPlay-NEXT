//! Windows HTTPS transport owned by Container USER. No credentials are exposed to CEF.
use serde_json::Value;
use std::{ffi::c_void,ptr};
type H=*mut c_void;
#[derive(Debug,Clone,PartialEq,Eq)]pub enum NetworkError{Input,Unavailable,Security,Malformed,TooLarge}
#[derive(Debug)]pub struct Reply{pub status:u16,pub json:Value}
pub struct MediaReply{pub status:u16,pub mime:String,pub bytes:Vec<u8>}
pub trait AccountTransport:Send+Sync{fn request(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>;fn request_media(&self,_path:&str,_bearer:&str,_max:usize)->Result<MediaReply,NetworkError>{Err(NetworkError::Security)}}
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
 // The authenticated CBT v2 website endpoint is a separate fixed-origin lane.
 pub fn cbt_website()->Self{Self{host:"shadowplay-next.pages.dev".into()}}
 fn allowed_route(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->bool{
  if self.host=="shadowplay-next.pages.dev"{
    let authorized=bearer.is_some_and(|t|!t.is_empty());
    let get=method=="GET"&&matches!(path,"/v1/cbt1/me"|"/v1/cbttest/me")&&body.is_none();
    let ack=method=="POST"&&path=="/v1/cbttest/notification-shown"&&body.is_some_and(|v|v.as_object().is_some_and(|o|o.len()==1)&&v["grantId"].as_str().is_some_and(|id|!id.is_empty()&&id.len()<=128&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')));
    let lease=method=="POST"&&body.is_some_and(|v|Self::build_challenge(v)&&matches!((path,v["channel"].as_str()),("/v1/cbttest/build-lease",Some("CBTTEST"))|("/v1/cbt1/build-lease",Some("CBT1"))));
    return authorized&&(get||ack||lease)
  }
  self.host=="aorus-desktop.taile6314b.ts.net"&&!path.starts_with("/v1/cbt1/")&&!path.starts_with("/v1/cbttest/")&&matches!(method,"GET"|"POST")&&Self::valid_path(path)
 }
 pub(crate) fn build_challenge(v:&Value)->bool{
    let hex=|v:&Value| v.as_str().is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')));
    v.as_object().is_some_and(|o|o.len()==5||o.len()==6&&v["installId"].as_str().is_some_and(|x|x.len()==32&&x.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))))&&v["leaseVersion"]==2&&matches!(v["channel"].as_str(),Some("CBTTEST"|"CBT1"))&&hex(&v["nonce"])&&hex(&v["packageSha256"])
      &&v["release"].as_str().is_some_and(|s|s.split('.').count()==4&&s.split('.').all(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit())&&n.parse::<u32>().is_ok()))
 }
 fn valid_media_path(path:&str)->bool{
  let Some((base,hash))=path.split_once("?hash=")else{return false};
  if hash.len()!=64||!hash.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return false}
  if base=="/v1/community/avatar-media/account"{return true}
  let Some(tail)=base.strip_prefix("/v1/community/profile-media/")else{return false};
  let Some((id,kind))=tail.split_once('/')else{return false};
  !id.is_empty()&&id.len()<=128&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')&&matches!(kind,"avatar"|"banner"|"motion")
 }
 fn valid_path(path:&str)->bool{path.len()<=1024&&path.starts_with("/v1/")&&!path.contains("..")&&path.bytes().all(|b|b.is_ascii_alphanumeric()||b"/_-?=&.".contains(&b))}
}
impl AccountTransport for DulukaHttps{
 #[cfg(windows)]fn request(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{
  if !self.allowed_route(method,path,body,bearer)||bearer.is_some_and(|t|t.len()>1024||t.is_empty()||!t.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_.".contains(&b))){return Err(NetworkError::Input)}
  let bytes=body.map(serde_json::to_vec).transpose().map_err(|_|NetworkError::Input)?.unwrap_or_default();if bytes.len()>64*1024{return Err(NetworkError::Input)}
  let origin=if matches!(path,"/v1/auth/github/start"|"/v1/auth/google/start"|"/v1/auth/discord/start"){"Origin: https://duluka-community.pages.dev\r\n"}else{""};
  let headers=format!("Accept: application/json\r\nCache-Control: no-store\r\n{}{}{}",origin,if body.is_some(){"Content-Type: application/json\r\n"}else{""},bearer.map(|t|format!("Authorization: Bearer {t}\r\n")).unwrap_or_default());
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
 #[cfg(windows)]fn request_media(&self,path:&str,bearer:&str,max:usize)->Result<MediaReply,NetworkError>{
  if self.host!="aorus-desktop.taile6314b.ts.net"||!Self::valid_media_path(path)||max==0||max>if path.contains("/motion?hash="){12*1024*1024}else{2*1024*1024}||bearer.is_empty()||bearer.len()>1024||!bearer.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_.".contains(&b)){return Err(NetworkError::Input)}
  let headers=format!("Accept: image/png, image/jpeg, image/webp, image/gif, video/mp4\r\nCache-Control: no-store\r\nAuthorization: Bearer {bearer}\r\n");
  let started=std::time::Instant::now();
  unsafe{
    let session=handle(WinHttpOpen(wide("ShadowPlay NEXT Account Media").as_ptr(),4,ptr::null(),ptr::null(),0))?;
    if WinHttpSetTimeouts(session.0,3000,5000,5000,8000)==0{return Err(error())}
    let conn=handle(WinHttpConnect(session.0,wide(&self.host).as_ptr(),443,0))?;
    let req=handle(WinHttpOpenRequest(conn.0,wide("GET").as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
    // Same canonical TLS trust + cookies/redirects/auto-auth disabled.
    let disable=7u32;if WinHttpSetOption(req.0,63,(&disable as *const u32).cast(),4)==0{return Err(error())}
    let w=wide(&headers);
    if WinHttpSendRequest(req.0,w.as_ptr(),(w.len()-1) as u32,ptr::null(),0,0,0)==0{return Err(error())}
    if WinHttpReceiveResponse(req.0,ptr::null_mut())==0{return Err(error())}
    let mut status=0u32;let mut size=4u32;
    if WinHttpQueryHeaders(req.0,19|0x20000000,ptr::null(),(&mut status as *mut u32).cast(),&mut size,ptr::null_mut())==0{return Err(error())}
    if !(100..=599).contains(&status)||(300..400).contains(&status){return Err(NetworkError::Security)}
    if status!=200{return Ok(MediaReply{status:status as u16,mime:String::new(),bytes:vec![]})}
    let mut ty=[0u16;128];let mut ty_bytes=(ty.len()*2)as u32;
    if WinHttpQueryHeaders(req.0,1,ptr::null(),ty.as_mut_ptr().cast(),&mut ty_bytes,ptr::null_mut())==0||ty_bytes as usize>ty.len()*2||ty_bytes%2!=0{return Err(NetworkError::Malformed)}
    let mime=String::from_utf16(&ty[..ty_bytes as usize/2]).map_err(|_|NetworkError::Malformed)?.trim_end_matches('\0').to_owned();
    if !(matches!(mime.as_str(),"image/png"|"image/jpeg"|"image/webp"|"image/gif")||(mime=="video/mp4"&&path.contains("/motion?hash="))){return Err(NetworkError::Malformed)}
    let mut output=Vec::with_capacity(max);let mut chunk=[0u8;8192];
    loop{
      if started.elapsed()>std::time::Duration::from_secs(15){return Err(NetworkError::Unavailable)}
      let mut read=0;if WinHttpReadData(req.0,chunk.as_mut_ptr().cast(),chunk.len()as u32,&mut read)==0{return Err(error())}
      if read==0{break}if output.len()+read as usize>max{return Err(NetworkError::TooLarge)}output.extend_from_slice(&chunk[..read as usize]);
    }
    Ok(MediaReply{status:200,mime,bytes:output})
  }
 }
 #[cfg(not(windows))]fn request(&self,_:&str,_:&str,_:Option<&Value>,_:Option<&str>)->Result<Reply,NetworkError>{Err(NetworkError::Security)}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn fixed_cbt_origin_read_only(){let c=DulukaHttps::cbt_website();assert!(c.allowed_route("GET","/v1/cbt1/me",None,Some("fixture")));for (m,p,b,k) in [("POST","/v1/cbt1/me",None,Some("fixture")),("GET","/v1/cbt1/apply",None,Some("fixture")),("GET","/v1/cbt1/me?x=1",None,Some("fixture")),("GET","/v1/account/me",None,Some("fixture")),("GET","/v1/cbt1/me",None,None)]{assert!(!c.allowed_route(m,p,b,k))}assert!(!DulukaHttps::canonical().allowed_route("GET","/v1/cbt1/me",None,Some("fixture")));}
 #[test]fn profile_media_only_registered_paths(){let h="a".repeat(64);assert!(DulukaHttps::valid_media_path(&format!("/v1/community/avatar-media/account?hash={h}")));assert!(DulukaHttps::valid_media_path(&format!("/v1/community/profile-media/duluka_acc_fixture/banner?hash={h}")));assert!(DulukaHttps::valid_media_path(&format!("/v1/community/profile-media/id/motion?hash={h}")));for bad in [format!("https://evil.invalid/?hash={h}"),format!("/v1/community/profile-media/id/banner?hash={h}&extra=1"),format!("/v1/community/profile-media/../avatar?hash={h}"),format!("/v1/community/avatar-media/community?hash={h}")]{assert!(!DulukaHttps::valid_media_path(&bad))}}
 #[test]fn only_relative_api_paths(){assert!(DulukaHttps::valid_path("/v1/community/profiles/duluka_acc_a?media=1"));for bad in ["https://evil/v1/","/v1/../admin","/v1/x\r\nHost:evil","/v1/x#secret","/ping"]{assert!(!DulukaHttps::valid_path(bad))}}
}

#[cfg(test)]#[test]fn cbttest_fixed_lane(){
 let c=DulukaHttps::cbt_website();let a=DulukaHttps::canonical();
 let body=serde_json::json!({"grantId":"grant_fixture"});let invalid=serde_json::json!({"grantId":"../oops"});
 assert!(c.allowed_route("GET","/v1/cbttest/me",None,Some("fixture")));
 assert!(c.allowed_route("POST","/v1/cbttest/notification-shown",Some(&body),Some("fixture")));
 for (m,p,b,k) in [("POST","/v1/cbttest/me",None,Some("fixture")),("GET","/v1/cbttest/me?x=1",None,Some("fixture")),("GET","/v1/cbttest/me",None,None),("POST","/v1/cbttest/notification-shown",Some(&invalid),Some("fixture")),("POST","/v1/cbttest/notification-shown",None,Some("fixture"))]{assert!(!c.allowed_route(m,p,b,k))}
 assert!(!a.allowed_route("GET","/v1/cbttest/me",None,Some("fixture")));assert!(!a.allowed_route("POST","/v1/cbttest/notification-shown",Some(&body),Some("fixture")));
}
