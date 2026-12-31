use std::{fs::File,io::{self,Read,Seek,SeekFrom,Write},net::TcpStream,path::Path};
use serde_json::Value;
use super::{validated_file,Media};
#[path="gallery_transcode.rs"] mod transcode;
fn range(raw:Option<&str>,len:u64)->Result<(u64,u64,bool),()>{
 if len==0{return if raw.is_none(){Ok((0,0,false))}else{Err(())}}
 let Some(raw)=raw else{return Ok((0,len-1,false))};
 let text=raw.strip_prefix("bytes=").ok_or(())?;if text.contains(','){return Err(())}
 let (a,b)=text.split_once('-').ok_or(())?;
 if a.is_empty(){let count=b.parse::<u64>().map_err(|_|())?;if count==0{return Err(())}return Ok((len.saturating_sub(count),len-1,true))}
 let start=a.parse::<u64>().map_err(|_|())?;if start>=len{return Err(())}
 let end=if b.is_empty(){len-1}else{b.parse::<u64>().map_err(|_|())?.min(len-1)};
 if end<start{return Err(())}Ok((start,end,true))
}
fn mime(path:&Path)->Option<&'static str>{Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str(){
 "mp4"|"m4v"=>"video/mp4","mov"=>"video/quicktime","mkv"=>"video/x-matroska","avi"=>"video/x-msvideo","webm"=>"video/webm","png"=>"image/png","jpg"|"jpeg"=>"image/jpeg","bmp"=>"image/bmp","gif"=>"image/gif","webp"=>"image/webp",_=>return None})}
#[cfg(windows)] fn verified_open(root:&Path,m:&Media)->io::Result<File>{
 use std::os::windows::io::AsRawHandle;
 #[link(name="kernel32")] extern "system"{fn GetFinalPathNameByHandleW(h:*mut std::ffi::c_void,out:*mut u16,len:u32,flags:u32)->u32;}
 let file=File::open(&m.path)?;let mut buf=vec![0u16;32768];let n=unsafe{GetFinalPathNameByHandleW(file.as_raw_handle(),buf.as_mut_ptr(),buf.len() as u32,0)} as usize;
 if n==0||n>=buf.len(){return Err(io::Error::other("unresolved media handle"))}
 let actual=String::from_utf16_lossy(&buf[..n]);let actual=actual.strip_prefix(r"\\?\").unwrap_or(&actual);
 if !Path::new(actual).starts_with(root)||!Path::new(actual).eq(&m.path){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"outside selected gallery"))}
 Ok(file)
}
#[cfg(not(windows))] fn verified_open(_: &Path,m:&Media)->io::Result<File>{File::open(&m.path)}
pub(super) fn serve(stream:&mut TcpStream,root:&Path,body:&Value)->io::Result<()>{
 let Some(m)=body["file"].as_str().and_then(|p|validated_file(root,p)) else{return super::super::super::send_json(stream,403,serde_json::json!({"error":"file_outside_gallery_or_unavailable"}))};
 let _capture_guard=match super::held_capture_guard(root,&m.path){Ok(g)=>g,Err((code,reason))=>return super::super::super::send_json(stream,code,serde_json::json!({"error":reason}))};
 if body["mode"]=="info"{return match transcode::info(&m){Some(v)=>super::super::super::send_json(stream,200,v),None=>super::super::super::send_json(stream,503,serde_json::json!({"error":"playback_codec_unavailable"}))}}
 if body["mode"]=="segment"{
  let target=body["segment"].as_u64().zip(body["track"].as_str()).and_then(|(n,t)|transcode::segment(&m,n,t));
  let Some(target)=target else{return super::super::super::send_json(stream,503,serde_json::json!({"error":"playback_segment_unavailable"}))};
  let f=File::open(&target)?;let n=f.metadata()?.len();let typ=if body["track"]=="audio"{"audio/webm"}else{"video/webm"};
  write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {typ}\r\nContent-Length: {n}\r\nCache-Control: no-store\r\nCross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n\r\n")?;io::copy(&mut f.take(n),stream)?;return stream.flush()
 }
 let Some(typ)=mime(&m.path) else{return super::super::super::send_json(stream,415,serde_json::json!({"error":"unsupported_media"}))};
 let mut file=match verified_open(root,&m){Ok(f)=>f,Err(_)=>return super::super::super::send_json(stream,403,serde_json::json!({"error":"media_open_denied"}))};
 let len=file.metadata()?.len();let head=body["head"].as_bool()==Some(true);
 let Ok((start,end,partial))=range(body["range"].as_str(),len)else{
  write!(stream,"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{len}\r\nAccept-Ranges: bytes\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;return stream.flush()
 };
 let count=if len==0{0}else{end-start+1};let status=if partial{"206 Partial Content"}else{"200 OK"};
 write!(stream,"HTTP/1.1 {status}\r\nContent-Type: {typ}\r\nContent-Length: {count}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n")?;
 if partial{write!(stream,"Content-Range: bytes {start}-{end}/{len}\r\n")?}stream.write_all(b"\r\n")?;if !head&&count>0{file.seek(SeekFrom::Start(start))?;io::copy(&mut file.take(count),stream)?;}stream.flush()
}
pub(super) fn dimensions(path:&Path)->Option<(u32,u32)>{
 let mut bytes=Vec::new();File::open(path).ok()?.take(256*1024).read_to_end(&mut bytes).ok()?;
 let be=|i:usize|->Option<u32>{Some(u32::from_be_bytes(bytes.get(i..i+4)?.try_into().ok()?))};
 let le=|i:usize|->Option<u32>{Some(u32::from_le_bytes(bytes.get(i..i+4)?.try_into().ok()?))};
 let d=if bytes.starts_with(b"\x89PNG\r\n\x1a\n")&&bytes.get(12..16)==Some(b"IHDR"){(be(16)?,be(20)?)}
 else if bytes.starts_with(b"GIF87a")||bytes.starts_with(b"GIF89a"){(u16::from_le_bytes(bytes.get(6..8)?.try_into().ok()?) as u32,u16::from_le_bytes(bytes.get(8..10)?.try_into().ok()?) as u32)}
 else if bytes.starts_with(b"BM"){(le(18)?,i32::from_le_bytes(bytes.get(22..26)?.try_into().ok()?).unsigned_abs())}
 else if bytes.starts_with(&[0xff,0xd8]){let mut i=2;let mut found=None;while i+4<bytes.len(){if bytes[i]!=0xff{break}while i<bytes.len()&&bytes[i]==0xff{i+=1}let marker=*bytes.get(i)?;i+=1;if marker==0xd9||marker==0xda{break}let n=u16::from_be_bytes(bytes.get(i..i+2)?.try_into().ok()?) as usize;if n<2||i+n>bytes.len(){break}if matches!(marker,0xc0|0xc1|0xc2|0xc3|0xc5|0xc6|0xc7|0xc9|0xca|0xcb|0xcd|0xce|0xcf)&&n>=7{found=Some((u16::from_be_bytes(bytes.get(i+5..i+7)?.try_into().ok()?) as u32,u16::from_be_bytes(bytes.get(i+3..i+5)?.try_into().ok()?) as u32));break}i+=n}found?}
 else{return None};
 (d.0>0&&d.1>0&&d.0<=65535&&d.1<=65535).then_some(d)
}
fn atom(file:&mut File,at:u64,end:u64)->Option<(u64,u64,[u8;4])>{
 if end.checked_sub(at)?<8{return None}let mut b=[0u8;8];file.seek(SeekFrom::Start(at)).ok()?;file.read_exact(&mut b).ok()?;let mut size=u32::from_be_bytes(b[..4].try_into().ok()?) as u64;let kind=b[4..8].try_into().ok()?;let mut header=8;
 if size==1{file.read_exact(&mut b).ok()?;size=u64::from_be_bytes(b);header=16}else if size==0{size=end-at}
 let next=at.checked_add(size)?;if size<header||next>end{return None}Some((at+header,next,kind))
}
pub(super) fn duration(path:&Path)->Option<String>{
 let ext=path.extension()?.to_str()?.to_ascii_lowercase();if !matches!(ext.as_str(),"mp4"|"m4v"|"mov"){return None}
 let mut f=File::open(path).ok()?;let end=f.metadata().ok()?.len();let mut at=0;
 for _ in 0..1024{let (body,next,kind)=atom(&mut f,at,end)?;if &kind==b"moov"{let mut pos=body;for _ in 0..1024{let (b,e,k)=atom(&mut f,pos,next)?;if &k==b"mvhd"{let mut v=[0u8;32];if e-b<32{return None}f.seek(SeekFrom::Start(b)).ok()?;f.read_exact(&mut v).ok()?;let (scale,ticks)=match v[0]{0=>(u32::from_be_bytes(v[12..16].try_into().ok()?),u32::from_be_bytes(v[16..20].try_into().ok()?) as u64),1=>(u32::from_be_bytes(v[20..24].try_into().ok()?),u64::from_be_bytes(v[24..32].try_into().ok()?)),_=>return None};if scale==0{return None}let secs=ticks/scale as u64;return Some(format!("{:02}:{:02}:{:02}",secs/3600,secs/60%60,secs%60))}pos=e;}return None}at=next;}None
}
#[cfg(test)] mod tests{use super::*;#[test]fn ranges(){assert_eq!(range(Some("bytes=2-4"),10),Ok((2,4,true)));assert_eq!(range(Some("bytes=-3"),10),Ok((7,9,true)));assert_eq!(range(Some("bytes=2-"),10),Ok((2,9,true)));assert!(range(Some("bytes=10-"),10).is_err());assert!(range(Some("bytes=1-2,4-5"),10).is_err());}}