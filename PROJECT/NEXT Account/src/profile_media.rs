use super::*;
use crate::transport::MediaReply;
use base64::{engine::general_purpose::STANDARD,Engine};
const MAX_IMAGE:usize=2*1024*1024;
const MAX_VIDEO:usize=12*1024*1024;
const MAX_MOTION_DATA:usize=((MAX_VIDEO+2)/3)*4+32;
const CHUNK:usize=24*1024;
const INLINE:usize=8192;
const MAX_DATA:usize=((MAX_IMAGE+2)/3)*4+32;
#[derive(Default)]pub(super) struct MediaCache{avatar:Option<Cached>,banner:Option<Cached>,motion:Option<Cached>,motion_webm:Option<Cached>}
#[derive(Clone)]struct Reference{path:String,mime:String,hash:String,size:usize}
struct Cached{account:String,device:String,reference:Reference,data:String}
impl MediaCache{pub(super) fn clear(&mut self){self.avatar=None;self.banner=None;self.motion=None;self.motion_webm=None;}}
fn valid_hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn reference(v:&Value,expected:&str)->Option<Reference>{
 let hash=v.get("hash")?.as_str()?;let mime=v.get("mime")?.as_str()?;let path=v.get("path")?.as_str()?;let size=usize::try_from(v.get("bytes")?.as_u64()?).ok()?;
 let motion=expected.ends_with("/motion");
 if !valid_hash(hash)||!(if motion{mime=="video/mp4"}else{matches!(mime,"image/png"|"image/jpeg"|"image/webp"|"image/gif")})||size==0||size>(if motion{MAX_VIDEO}else{MAX_IMAGE})||path!=format!("{expected}?hash={hash}"){return None}
 Some(Reference{path:path.into(),mime:mime.into(),hash:hash.into(),size})
}
fn refs(profile:&profile::ProfileSnapshot,kind:&str)->Vec<Reference>{
 let id=&profile.account.id;if id.is_empty()||id.len()>128||!safe_id(id){return vec![]}
 let mut out=Vec::new();
 if profile.community_state==profile::CommunityState::Active{
   let field=match kind{"avatar"=>"avatarMedia","banner"=>"bannerMedia","motion"=>{if profile.presentation["bannerMotion"]["enabled"]!=true{return out} "bannerMotionMedia"},_=>return out};
   let path=format!("/v1/community/profile-media/{id}/{kind}");
   if let Some(r)=reference(&profile.presentation[field],&path){out.push(r)}
 }
 if kind=="avatar"{
   if let Some(r)=profile.account.avatar.as_ref().and_then(|r|reference(r,"/v1/community/avatar-media/account")){
      if !out.iter().any(|x|x.path==r.path){out.push(r)}
   }
 }
 out
}
fn same_ref(a:&Reference,b:&Reference)->bool{a.path==b.path&&a.hash==b.hash&&a.mime==b.mime&&a.size==b.size}
fn matches_cache(c:&Cached,s:&Session,r:&Reference)->bool{c.account==s.account&&c.device==s.device&&same_ref(&c.reference,r)}
fn magic(mime:&str,b:&[u8])->bool{match mime{
 "image/png"=>b.starts_with(b"\x89PNG\r\n\x1a\n"),
 "image/jpeg"=>b.starts_with(b"\xff\xd8\xff"),
 "image/webp"=>b.len()>=12&&b.starts_with(b"RIFF")&&&b[8..12]==b"WEBP",
 "image/gif"=>b.starts_with(b"GIF87a")||b.starts_with(b"GIF89a"),"video/mp4"=>b.len()>=12&&&b[4..8]==b"ftyp",_=>false}}
fn encode(r:&Reference,m:MediaReply)->Option<String>{
 if m.status!=200||m.mime!=r.mime||m.bytes.len()!=r.size||m.bytes.len()>(if r.mime=="video/mp4"{MAX_VIDEO}else{MAX_IMAGE})||!magic(&m.mime,&m.bytes){return None}
 let refv=json!({"hash":r.hash,"mime":r.mime,"bytes":r.size});
 if !profile::media_bytes_valid(&refv,&m.mime,&m.bytes){return None}
 let data=format!("data:{};base64,{}",m.mime,STANDARD.encode(&m.bytes));
 (data.len()<=if r.mime=="video/mp4"{MAX_MOTION_DATA}else{MAX_DATA}).then_some(data)
}
fn get<T:AccountTransport>(transport:&T,s:&Session,refs:Vec<Reference>,cached:&mut Option<Cached>)->Result<(),ClientError>{
 // Preferred community first; fallback only to the already validated own
 // Duluka account avatar. Cache keys bind owner/device + exact current ref.
 if refs.is_empty(){*cached=None;return Ok(())}
 if cached.as_ref().is_some_and(|c|matches_cache(c,s,&refs[0])){return Ok(())}
 let old=cached.take();
 for r in refs{
   if let Some(c)=old.as_ref().filter(|c|matches_cache(c,s,&r)){
     *cached=Some(Cached{account:c.account.clone(),device:c.device.clone(),reference:c.reference.clone(),data:c.data.clone()});return Ok(())
   }
   match transport.request_media(&r.path,&s.token,r.size){
    Ok(m) if matches!(m.status,401|403)=>return Err(ClientError::Rejected(m.status)),
    Ok(m)=>if let Some(data)=encode(&r,m){*cached=Some(Cached{account:s.account.clone(),device:s.device.clone(),reference:r,data});return Ok(())},
    Err(_)=>{}
   }
 }
 Ok(())
}
#[cfg(windows)]
fn transcode_webm(ffmpeg:&std::path::Path,input:&[u8],start:f64,end:f64)->Option<Vec<u8>>{
 use std::{fs,io::Write,os::windows::process::CommandExt,process::{Command,Stdio},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
 if !ffmpeg.is_file()||!start.is_finite()||!end.is_finite()||start<0.||end<=start||end-start>30.001||input.len()>MAX_VIDEO{return None}
 let temp=std::env::temp_dir().join(format!("next-banner-motion-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos()));
 fs::create_dir(&temp).map_err(|e|{#[cfg(test)]eprintln!("temp dir {e}");e}).ok()?;struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_file(self.0.join("in.mp4"));let _=fs::remove_file(self.0.join("out.webm"));let _=fs::remove_dir(&self.0);}}let _cleanup=Cleanup(temp.clone());
 let source=temp.join("in.mp4");let output=temp.join("out.webm");fs::OpenOptions::new().write(true).create_new(true).open(&source).ok()?.write_all(input).ok()?;
 let mut c=Command::new(ffmpeg).args(["-nostdin","-hide_banner","-loglevel","error","-threads","1","-filter_threads","1","-protocol_whitelist","file,pipe","-ss",&format!("{start:.3}"),"-i"]).arg(&source).args(["-map","0:v:0","-t",&format!("{:.3}",end-start),"-an","-sn","-dn","-vf","fps=20,scale=w=min(640\\,iw):h=-2","-c:v","libvpx","-deadline","realtime","-cpu-used","6","-threads","1","-b:v","450k","-maxrate","600k","-bufsize","1M","-f","webm","-n"]).arg(&output).stdin(Stdio::null()).stdout(Stdio::null()).stderr(if cfg!(test){Stdio::inherit()}else{Stdio::null()}).creation_flags(0x08004000).spawn().map_err(|e|{#[cfg(test)]eprintln!("spawn {e}");e}).ok()?;
 let deadline=Instant::now()+Duration::from_secs(17);loop{if let Ok(Some(status))=c.try_wait(){if !status.success(){#[cfg(test)]eprintln!("ffmpeg status {status}");return None}break}if Instant::now()>=deadline||fs::metadata(&output).is_ok_and(|m|m.len()>5*1024*1024){let _=c.kill();let _=c.wait();return None}std::thread::sleep(Duration::from_millis(50));}
 let bytes=fs::read(&output).ok()?;if bytes.len()<=4||bytes.len()>5*1024*1024||!bytes.starts_with(b"\x1a\x45\xdf\xa3"){return None}Some(bytes)
}
#[cfg(windows)]
fn bundled_ffmpeg()->Option<std::path::PathBuf>{let exe=std::env::current_exe().ok()?;let root=exe.parent()?.parent()?;let dir=root.join("Overlay On-Screen Control").join("OSC").join("NEXT Overlay").join("Backend").join("NEXT Backend").join("GalleryMedia");Some(dir.join("ffmpeg.exe"))}
impl<T:AccountTransport> Client<T>{
 /// Verified own profile only, no arbitrary route or image supplied by renderer.
 /// Small images inline; all images have bounded authenticated chunks.
 pub fn profile_media(&mut self)->Result<Value,ClientError>{
   let Some(s)=self.session.as_ref()else{self.media_cache.clear();return Err(ClientError::Invalid)};
   let Some(p)=self.profile.as_ref().filter(|p|p.account.id==s.account)else{self.media_cache.clear();return Err(ClientError::Invalid)};
   let result=get(&self.transport,s,refs(p,"avatar"),&mut self.media_cache.avatar)
      .and_then(|_|get(&self.transport,s,refs(p,"banner"),&mut self.media_cache.banner));
   if let Err(e)=result{self.media_cache.clear();if matches!(e,ClientError::Rejected(401|403)){self.session=None;self.profile=None;}return Err(e)}
   let descriptor=|c:&Option<Cached>|c.as_ref().map(|c|json!({"hash":c.reference.hash,"mime":c.reference.mime,"length":c.data.len()}));
   let inline=|c:&Option<Cached>|c.as_ref().filter(|c|c.data.len()<=INLINE).map(|c|c.data.clone());
   Ok(json!({"avatar":descriptor(&self.media_cache.avatar),"banner":descriptor(&self.media_cache.banner),"avatarDataUrl":inline(&self.media_cache.avatar),"bannerDataUrl":inline(&self.media_cache.banner)}))
 }
 pub fn profile_motion(&mut self)->Result<Value,ClientError>{
   let Some(s)=self.session.as_ref()else{self.media_cache.clear();return Err(ClientError::Invalid)};
   let Some(p)=self.profile.as_ref().filter(|p|p.account.id==s.account)else{self.media_cache.clear();return Err(ClientError::Invalid)};
   if let Err(e)=get(&self.transport,s,refs(p,"motion"),&mut self.media_cache.motion){self.media_cache.motion=None;if matches!(e,ClientError::Rejected(401|403)){self.media_cache.clear();self.session=None;self.profile=None;}return Err(e)}
   Ok(json!({"motion":self.media_cache.motion.as_ref().map(|c|json!({"hash":c.reference.hash,"mime":c.reference.mime,"length":c.data.len()}))}))
 }
 pub fn profile_motion_webm(&mut self)->Result<Value,ClientError>{
   self.profile_motion()?;
   let Some(s)=self.session.as_ref()else{return Err(ClientError::Invalid)};let Some(p)=self.profile.as_ref().filter(|p|p.account.id==s.account)else{return Err(ClientError::Invalid)};
   let Some(original)=self.media_cache.motion.as_ref()else{return Ok(json!({"motion":null}))};
   if self.media_cache.motion_webm.as_ref().is_some_and(|c|matches_cache(c,s,&original.reference)){let c=self.media_cache.motion_webm.as_ref().unwrap();return Ok(json!({"motion":{"hash":c.reference.hash,"mime":"video/webm","length":c.data.len(),"trimmed":true}}))}
   #[cfg(windows)]{
     let start=p.presentation["bannerMotion"]["start"].as_f64().filter(|x|x.is_finite()).ok_or(ClientError::Invalid)?;let end=p.presentation["bannerMotion"]["end"].as_f64().filter(|x|x.is_finite()).ok_or(ClientError::Invalid)?;
     let raw=original.data.strip_prefix("data:video/mp4;base64,").and_then(|x|STANDARD.decode(x).ok()).ok_or(ClientError::Invalid)?;
     let Some(bytes)=bundled_ffmpeg().and_then(|f|transcode_webm(&f,&raw,start,end))else{return Ok(json!({"motion":null}))};
     let data=format!("data:video/webm;base64,{}",STANDARD.encode(bytes));self.media_cache.motion_webm=Some(Cached{account:s.account.clone(),device:s.device.clone(),reference:original.reference.clone(),data});
     let c=self.media_cache.motion_webm.as_ref().unwrap();return Ok(json!({"motion":{"hash":c.reference.hash,"mime":"video/webm","length":c.data.len(),"trimmed":true}}))
   }
   #[cfg(not(windows))]{let _=(p,original);Ok(json!({"motion":null}))}
 }
 pub fn profile_media_chunk(&self,kind:&str,hash:&str,offset:usize)->Result<Value,ClientError>{
   if !matches!(kind,"avatar"|"banner"|"motion"|"motion_webm")||!valid_hash(hash)||offset>(if matches!(kind,"motion"|"motion_webm"){MAX_MOTION_DATA}else{MAX_DATA}){return Err(ClientError::Invalid)}
   let s=self.session.as_ref().ok_or(ClientError::Invalid)?;
   let p=self.profile.as_ref().filter(|p|p.account.id==s.account).ok_or(ClientError::Invalid)?;
   let c=match kind{"avatar"=>self.media_cache.avatar.as_ref(),"motion"=>self.media_cache.motion.as_ref(),"motion_webm"=>self.media_cache.motion_webm.as_ref(),_=>self.media_cache.banner.as_ref()}.ok_or(ClientError::Invalid)?;
   if c.reference.hash!=hash||offset>=c.data.len()||offset%CHUNK!=0||!refs(p,if kind=="motion_webm"{"motion"}else{kind}).iter().any(|r|matches_cache(c,s,r)){return Err(ClientError::Invalid)}
   let end=(offset+CHUNK).min(c.data.len());
   Ok(json!({"kind":kind,"hash":hash,"offset":offset,"chunk":&c.data[offset..end],"nextOffset":end,"length":c.data.len(),"done":end==c.data.len()}))
 }
}
#[cfg(test)]mod tests{
 #[cfg(windows)]#[test]fn real_webm_fixture_conversion(){let (Ok(f),Ok(input))=(std::env::var("NEXT_MOTION_FFMPEG"),std::env::var("NEXT_MOTION_FIXTURE"))else{return};let bytes=std::fs::read(input).unwrap();let out=transcode_webm(std::path::Path::new(&f),&bytes,0.,2.).expect("VP8 converter failed");assert!(out.starts_with(b"\x1a\x45\xdf\xa3"));assert!(out.len()<5*1024*1024);if let Ok(path)=std::env::var("NEXT_MOTION_WEBM_OUT"){std::fs::write(path,out).unwrap();}}
 use super::*;use crate::transport::Reply;use sha2::{Digest,Sha256};use std::sync::Mutex;
 fn png(n:usize)->Vec<u8>{let mut b=b"\x89PNG\r\n\x1a\n".to_vec();b.resize(n,7);b}
 fn ref_for(path:&str,b:&[u8])->Value{let mime="image/png";let h=format!("{:x}",Sha256::digest(format!("data:{mime};base64,{}",STANDARD.encode(b))));json!({"hash":h,"mime":mime,"bytes":b.len(),"path":format!("{path}?hash={h}")})}
 struct Mock(Mutex<Vec<(String,MediaReply)>>);
 impl AccountTransport for Mock{fn request(&self,_:&str,_:&str,_:Option<&Value>,_:Option<&str>)->Result<Reply,NetworkError>{panic!("unexpected JSON request")}
 fn request_media(&self,path:&str,bearer:&str,max:usize)->Result<MediaReply,NetworkError>{let (expected,r)=self.0.lock().unwrap().remove(0);assert_eq!(path,expected);assert_eq!(bearer,"duluka_st_fixture");assert_eq!(max,r.bytes.len());Ok(r)}}
 fn client(a:Value,community:Value,mocks:Vec<(String,MediaReply)>)->Client<Mock>{
  let mut c=Client::new(Mock(Mutex::new(mocks)),true);c.session=Some(Session{token:"duluka_st_fixture".into(),account:"duluka_acc_fixture".into(),device:"duluka_dev_fixture".into()});
  let acc=profile::read_account(200,&json!({"ok":true,"resource":{"accountId":"duluka_acc_fixture","displayName":"Fixture","profileMedia":a}})).unwrap();
  c.profile=profile::resolve_profile(&acc,true,Some((200,&json!({"ok":true,"resource":community})))).ok();c
 }
 fn m(b:Vec<u8>)->MediaReply{MediaReply{status:200,mime:"image/png".into(),bytes:b}}
 #[test]fn motion_is_separate_and_scoped_to_verified_profile(){let mut b=b"\x00\x00\x00\x18ftypmp42".to_vec();b.resize(70000,42);let mime="video/mp4";let hash=format!("{:x}",Sha256::digest(format!("data:{mime};base64,{}",STANDARD.encode(&b))));let path=format!("/v1/community/profile-media/duluka_acc_fixture/motion?hash={hash}");let motion=json!({"hash":hash,"mime":mime,"bytes":b.len(),"path":path});let mut c=client(Value::Null,json!({"owner":"duluka_acc_fixture","published":true,"bannerMotionMedia":motion,"bannerMotion":{"enabled":true,"autoplay":true,"loop":true,"start":0.0,"end":5.0,"speed":2.0,"zoom":1.0,"x":0.0,"y":0.0}}),vec![(path,MediaReply{status:200,mime:mime.into(),bytes:b.clone()})]);let d=c.profile_motion().unwrap();assert_eq!(d["motion"]["mime"],mime);assert_eq!(d["motion"]["hash"],hash);let mut off=0;let mut complete=String::new();loop{let ch=c.profile_media_chunk("motion",&hash,off).unwrap();assert!(ch.to_string().len()<32768);complete.push_str(ch["chunk"].as_str().unwrap());off=ch["nextOffset"].as_u64().unwrap()as usize;if ch["done"]==true{break}}assert_eq!(complete,format!("data:{mime};base64,{}",STANDARD.encode(b)));assert!(c.profile_media_chunk("banner",&hash,0).is_err());c.session=None;assert!(c.profile_media_chunk("motion",&hash,0).is_err());assert!(c.profile_motion().is_err());}
 #[test]fn own_avatar_and_banner_chunked_cached_no_token(){
  let a=png(100);let b=png(50000);let avatar=ref_for("/v1/community/avatar-media/account",&a);
  let banner=ref_for("/v1/community/profile-media/duluka_acc_fixture/banner",&b);
  let mocks=vec![(avatar["path"].as_str().unwrap().into(),m(a.clone()))];
  #[cfg(feature="community")]let mocks={let mut q=mocks;q.push((banner["path"].as_str().unwrap().into(),m(b.clone())));q};
  let mut c=client(avatar,json!({"owner":"duluka_acc_fixture","published":true,"bannerMedia":banner}),mocks);
  let v=c.profile_media().unwrap();assert!(v["avatarDataUrl"].as_str().unwrap().starts_with("data:image/png;base64,"));assert!(!v.to_string().contains("duluka_st_fixture"));assert_eq!(v,c.profile_media().unwrap());
  #[cfg(feature="community")]{
   let desc=&v["banner"];assert!(v["bannerDataUrl"].is_null());let hash=desc["hash"].as_str().unwrap();let mut offset=0;let mut full=String::new();
   loop{let ch=c.profile_media_chunk("banner",hash,offset).unwrap();assert!(ch.to_string().len()<32768);full.push_str(ch["chunk"].as_str().unwrap());offset=ch["nextOffset"].as_u64().unwrap() as usize;if ch["done"]==true{break}}
   assert_eq!(full,format!("data:image/png;base64,{}",STANDARD.encode(b)));assert!(c.profile_media_chunk("banner","wrong",0).is_err());assert!(c.profile_media_chunk("banner",hash,1).is_err());
  }
  c.session=None;assert!(c.profile_media().is_err());assert!(c.media_cache.avatar.is_none());
 }
 #[test]fn tampered_media_rejected(){
  let a=png(100);let mut bad=a.clone();bad[20]=9;let avatar=ref_for("/v1/community/avatar-media/account",&a);
  let mut c=client(avatar.clone(),json!({"owner":"duluka_acc_fixture","published":false}),vec![(avatar["path"].as_str().unwrap().into(),m(bad))]);let v=c.profile_media().unwrap();assert!(v["avatar"].is_null());
 }
 #[cfg(feature="community")]#[test]fn community_preferred_and_account_fallback(){
  let a=png(100);let b=png(101);let avatar=ref_for("/v1/community/avatar-media/account",&a);let ca=ref_for("/v1/community/profile-media/duluka_acc_fixture/avatar",&b);
  let mut wrong=b.clone();wrong[20]=0;
  let mut c=client(avatar.clone(),json!({"owner":"duluka_acc_fixture","published":true,"avatarMedia":ca}),vec![(ca["path"].as_str().unwrap().into(),m(wrong)),(avatar["path"].as_str().unwrap().into(),m(a))]);let v=c.profile_media().unwrap();assert_eq!(v["avatar"]["hash"],avatar["hash"]);
 }
 #[test]fn no_arbitrary_path_or_mime(){let b=png(100);let r=ref_for("https://evil.invalid",&b);assert!(reference(&r,"/v1/community/avatar-media/account").is_none());let mut r=ref_for("/v1/community/avatar-media/account",&b);r["mime"]=json!("image/svg+xml");assert!(reference(&r,"/v1/community/avatar-media/account").is_none());}
}
