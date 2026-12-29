#[path="gallery_native_provider.rs"] mod native_provider;
use native_provider::get as decode;
// Same cache identity as the original OSC Gallery: file + size + modification + requested dimensions.
 // The disk cache stores only authentic OSC Gallery.dll PNG output.
 use sha2::{Digest,Sha256};
 use std::{collections::HashMap,fs,io::Read,path::{Path,PathBuf},sync::{Arc,Mutex,OnceLock},time::{Instant,Duration,SystemTime}};
 const MAX_ENTRY:usize=1024*1024;
 const MEMORY_BYTES:usize=48*1024*1024;
 const DISK_BYTES:u64=192*1024*1024;
 #[derive(Default)] struct Cache{items:HashMap<String,(Arc<str>,u64)>,bytes:usize,clock:u64,last_trim:Option<Instant>}
 static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();
 static MISS:OnceLock<Mutex<()>>=OnceLock::new();
 fn key(path:&Path,size:u64,modified:u64,w:i32,h:i32)->String{
  let mut hash=Sha256::new();hash.update(b"next-gallery-osc-native-11.0.5.420-v2");hash.update(path.to_string_lossy().as_bytes());hash.update(size.to_le_bytes());hash.update(modified.to_le_bytes());hash.update(w.to_le_bytes());hash.update(h.to_le_bytes());format!("{:x}",hash.finalize())
 }
 fn cache_dir()->Option<PathBuf>{
  let mut p=PathBuf::from(std::env::var_os("LOCALAPPDATA")?);p.push("Duluka Studios");p.push("ShadowPlay NEXT");p.push("GalleryThumbnails-OSC-v2");
  fs::create_dir_all(&p).ok()?;let m=fs::symlink_metadata(&p).ok()?;if !m.is_dir()||m.file_type().is_symlink(){return None}Some(p)
 }
 fn read_disk(dir:&Path,id:&str)->Option<String>{
  let p=dir.join(format!("{id}.thumb"));let m=fs::symlink_metadata(&p).ok()?;if !m.is_file()||m.file_type().is_symlink()||m.len()>MAX_ENTRY as u64{return None}
  let mut s=String::new();fs::File::open(p).ok()?.take(MAX_ENTRY as u64+1).read_to_string(&mut s).ok()?;
  if s.len()>MAX_ENTRY||!s.starts_with("data:image/png;base64,"){return None}Some(s)
 }
 fn write_disk(dir:&Path,id:&str,value:&str){
  if value.len()>MAX_ENTRY{return}let p=dir.join(format!("{id}.thumb"));let temp=dir.join(format!("{id}.{}.tmp",std::process::id()));
  if let Ok(mut f)=fs::OpenOptions::new().write(true).create_new(true).open(&temp){use std::io::Write;if f.write_all(value.as_bytes()).is_ok(){drop(f);let _=fs::rename(&temp,&p);}else{drop(f);}let _=fs::remove_file(&temp);}
 }
 fn trim(dir:&Path){
  let Ok(iter)=fs::read_dir(dir) else{return};let mut entries=Vec::new();let mut total=0;
  for item in iter.take(8192).flatten(){let p=item.path();if p.extension().and_then(|x|x.to_str())!=Some("thumb"){continue}
   let Ok(meta)=fs::symlink_metadata(&p)else{continue};if !meta.is_file()||meta.file_type().is_symlink(){continue}total+=meta.len();entries.push((meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),p,meta.len()));
  }if total<=DISK_BYTES{return}entries.sort_by_key(|x|x.0);for(_,path,n)in entries{if total<=DISK_BYTES{break}if fs::remove_file(path).is_ok(){total=total.saturating_sub(n)}}
 }
 fn mem_get(id:&str)->Option<Arc<str>>{let mut c=CACHE.get_or_init(Default::default).lock().ok()?;c.clock=c.clock.wrapping_add(1);let tick=c.clock;let item=c.items.get_mut(id)?;item.1=tick;Some(item.0.clone())}
 fn mem_insert(id:String,value:&str){let Ok(mut c)=CACHE.get_or_init(Default::default).lock()else{return};
  if value.len()>MAX_ENTRY{return}
  while c.bytes+value.len()>MEMORY_BYTES||c.items.len()>=256{let Some(k)=c.items.iter().min_by_key(|(_,v)|v.1).map(|(k,_)|k.clone())else{break};if let Some((v,_))=c.items.remove(&k){c.bytes-=v.len()}}
  c.clock=c.clock.wrapping_add(1);let tick=c.clock;if let Some((old,_))=c.items.insert(id,(Arc::from(value),tick)){c.bytes-=old.len()}c.bytes+=value.len();
 }
 pub(super) fn cached(path:&Path,size:u64,modified:u64,w:i32,h:i32)->(Option<String>,&'static str){
  let id=key(path,size,modified,w,h);if let Some(v)=mem_get(&id){return(Some(v.to_string()),"memory")}
  let Ok(_guard)=MISS.get_or_init(Default::default).lock()else{return(None,"unavailable")};
  if let Some(v)=mem_get(&id){return(Some(v.to_string()),"memory")}
  let dir=cache_dir();if let Some(v)=dir.as_ref().and_then(|p|read_disk(p,&id)){mem_insert(id,&v);return(Some(v),"disk")}
  let Some(value)=decode(path,w,h)else{return(None,"unavailable")};
  if let Some(p)=dir{write_disk(&p,&id,&value);let run={let mut c=CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner());if c.last_trim.is_none_or(|t|t.elapsed()>Duration::from_secs(300)){c.last_trim=Some(Instant::now());true}else{false}};if run{trim(&p)}}
  mem_insert(id,&value);(Some(value),"generated")
 }
 #[cfg(test)] mod cache_tests{
  use super::*;
  #[test] fn cache_identity(){let p=Path::new("test.mp4");let a=key(p,10,20,160,160);assert_eq!(a,key(p,10,20,160,160));assert_ne!(a,key(p,10,21,160,160));assert_ne!(a,key(p,11,20,160,160));assert_ne!(a,key(p,10,20,256,256));}
  #[test] fn mem_roundtrip(){let id="fixture-identical".to_string();mem_insert(id.clone(),"data:image/png;base64,AAAA");assert_eq!(&*mem_get(&id).unwrap(),"data:image/png;base64,AAAA");}
 }