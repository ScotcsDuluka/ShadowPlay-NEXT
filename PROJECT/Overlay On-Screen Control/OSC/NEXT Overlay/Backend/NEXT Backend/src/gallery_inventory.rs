use super::{local_dir,windows};
use serde_json::{json,Value};
use std::{collections::{BTreeMap,hash_map::DefaultHasher},fs,hash::{Hash,Hasher},path::{Path,PathBuf},sync::{Mutex,OnceLock},time::{Duration,Instant,UNIX_EPOCH}};
#[path="gallery_thumbnail.rs"] mod thumb;
#[path="gallery_media.rs"] mod media;
#[path="gallery_recycle.rs"] mod recycle;
#[path="gallery_watch.rs"] mod watch;
#[derive(Clone)] struct Media {path:PathBuf,group:String,kind:&'static str,size:u64,modified:u64}
fn media_type(path:&Path)->Option<&'static str>{match path.extension()?.to_str()?.to_ascii_lowercase().as_str(){
 "png"|"jpg"|"jpeg"|"bmp"|"gif"|"webp"=>Some("image"),"mp4"|"mkv"|"mov"|"webm"|"avi"|"m4v"=>Some("video"),_=>None}}
fn make_media(root:&Path,path:PathBuf,meta:&fs::Metadata)->Option<Media>{
 if !meta.is_file()||meta.file_type().is_symlink()||windows::hidden(meta){return None}
 let kind=media_type(&path)?;let rel=path.strip_prefix(root).ok()?;
 let group=rel.parent().filter(|p|!p.as_os_str().is_empty()).map(|p|p.to_string_lossy().into_owned()).unwrap_or_else(||".".into());
 let modified=meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
 Some(Media{path,group,kind,size:meta.len(),modified})
}
fn inventory(root:&Path)->(Vec<Media>,bool){
 let mut result=Vec::new();let mut pending=vec![(root.to_path_buf(),0)];let mut visited=0;let start=Instant::now();let mut partial=false;
 'scan:while let Some((dir,depth))=pending.pop(){
  let Ok(entries)=fs::read_dir(dir) else{partial=true;continue};
  for item in entries{
   if visited>=12000||start.elapsed()>Duration::from_millis(900){partial=true;break 'scan}visited+=1;
   let Ok(item)=item else{partial=true;continue};let Ok(meta)=fs::symlink_metadata(item.path()) else{continue};
   if meta.file_type().is_symlink()||windows::hidden(&meta){continue}
   if meta.is_dir(){if depth<8{pending.push((item.path(),depth+1))}else{partial=true}}
   else if let Some(m)=make_media(root,item.path(),&meta){result.push(m)}
  }
 }
 result.sort_by(|a,b|b.modified.cmp(&a.modified).then_with(||a.path.cmp(&b.path)));(result,partial)
}
struct Snapshot {root:PathBuf,time:Instant,items:Vec<Media>,partial:bool,watch:Option<watch::Watch>,events:Vec<Value>}
static CACHE:OnceLock<Mutex<Option<Snapshot>>>=OnceLock::new();
fn refresh(lock:&mut Option<Snapshot>,root:&Path){
 if let Some(old)=lock.as_mut(){
  if old.root==root{
   let signal=old.watch.as_ref().and_then(|w|w.changed());
   if signal==Some(false)||signal.is_none()&&old.time.elapsed()<Duration::from_secs(2){return}
   if signal.is_none(){old.watch=watch::Watch::open(root)}
   let (items,partial)=inventory(root);
   if !partial&&!old.partial{
    let before:std::collections::HashMap<_,_>=old.items.iter().map(|m|(&m.path,m)).collect();
    let after:std::collections::HashMap<_,_>=items.iter().map(|m|(&m.path,m)).collect();
    for m in old.items.iter().filter(|m|!after.contains_key(&m.path)).take(64){old.events.push(json!({"ugcDeleted":{"ugc":entry(m)}}));}
    for m in items.iter().filter(|m|before.get(&m.path).is_none_or(|old|old.size!=m.size||old.modified!=m.modified)).take(64){old.events.push(json!({"captureSaved":{"unannounced":true,"ugc":entry(m)}}));}
    if old.events.len()>128{old.events.drain(..old.events.len()-128);}
   }
   old.items=items;old.partial=partial;old.time=Instant::now();return
  }
 }
 let watch=watch::Watch::open(root);let(items,partial)=inventory(root);*lock=Some(Snapshot{root:root.to_path_buf(),time:Instant::now(),items,partial,watch,events:Vec::new()});
}
fn cached(root:&Path)->(Vec<Media>,bool){
 let mut lock=CACHE.get_or_init(||Mutex::new(None)).lock().unwrap_or_else(|e|e.into_inner());refresh(&mut lock,root);
 let s=lock.as_ref().unwrap();(s.items.clone(),s.partial)
}
pub(super) fn poll_events(root_raw:&str)->Vec<Value>{
 let Some(cache)=CACHE.get()else{return vec![]};let Some(root)=local_dir(root_raw)else{return vec![]};let Ok(mut lock)=cache.try_lock()else{return vec![]};
 if lock.is_none(){return vec![]}refresh(&mut lock,&root);lock.as_mut().map(|s|std::mem::take(&mut s.events)).unwrap_or_default()
}
pub(super) fn remove(root_raw:&str,body:&Value)->Result<Value,(u16,&'static str)>{
 if body["forceDelete"].as_bool()==Some(true){return Err((409,"permanent_delete_not_supported"))}
 let root=local_dir(root_raw).ok_or((409,"gallery_directory_unavailable"))?;let raw=body["file"].as_str().ok_or((400,"file_required"))?;
 let m=validated_file(&root,raw).ok_or((403,"file_outside_gallery_or_unavailable"))?;
 if !recycle::recycle(&m.path){return Err((409,"recycle_bin_operation_failed"))}
 let _=cached(&root);Ok(json!(true))
}
fn date(ms:u64)->String{
 let t=(ms/1000) as i64;let z=t/86400+719468;let era=z.div_euclid(146097);let doe=z-era*146097;
 let yoe=(doe-doe/1460+doe/36524-doe/146096)/365;let mut y=yoe+era*400;
 let doy=doe-(365*yoe+yoe/4-yoe/100);let mp=(5*doy+2)/153;let d=doy-(153*mp+2)/5+1;
 let m=mp+if mp<10{3}else{-9};if m<=2{y+=1}
 format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",t/3600%24,t/60%60,t%60)
}
fn entry(m:&Media)->Value{let mut h=DefaultHasher::new();m.path.hash(&mut h);json!({"id":format!("{:x}",h.finish()),"DRSProfileName":m.group,"path":m.path.to_string_lossy(),"fileType":m.kind,"fileSubType":"Normal","fileSource":"Undefined","date":date(m.modified),"fileSizeKB":m.size.div_ceil(1024),"audiotype":"Unknown","duration":"","modifiedMs":m.modified})}
fn validated_file(root:&Path,raw:&str)->Option<Media>{
 let p=PathBuf::from(raw);if !p.is_absolute()||p.components().any(|c|matches!(c,std::path::Component::ParentDir)){return None}
 let parent=local_dir(&p.parent()?.to_string_lossy())?;
 let candidate=parent.join(p.file_name()?);if !candidate.starts_with(root){return None}
 let meta=fs::symlink_metadata(&candidate).ok()?;make_media(root,candidate,&meta)
}
pub(super) fn serve_media(stream:&mut std::net::TcpStream,root_raw:&str,body:&Value)->std::io::Result<()>{match local_dir(root_raw){Some(root)=>media::serve(stream,&root,body),None=>super::super::send_json(stream,409,json!({"error":"gallery_directory_unavailable"}))}}
pub(super) fn handle(root_raw:&str,method:&str,body:&Value)->Result<Value,(u16,&'static str)>{
 let root=local_dir(root_raw).ok_or((409,"gallery_directory_unavailable"))?;
 if matches!(method,"GetFileMetadata"|"GetThumbnail"|"GetImageFileDimensions"){
  let raw=body["file"].as_str().ok_or((400,"file_required"))?;
  let m=validated_file(&root,raw).ok_or((403,"file_outside_gallery_or_unavailable"))?;
  let mut v=entry(&m);
  if method=="GetImageFileDimensions"{return media::dimensions(&m.path).map(|(width,height)|json!({"width":width,"height":height})).ok_or((400,"image_dimensions_unavailable"))} if m.kind=="video"{if let Some(d)=media::duration(&m.path){v["duration"]=json!(d)}} if method=="GetFileMetadata"&&body["width"].as_u64().unwrap_or(0)==0&&body["height"].as_u64().unwrap_or(0)==0{return Ok(v)}
  let w=body["width"].as_u64().unwrap_or(160).clamp(16,256) as i32;let h=body["height"].as_u64().unwrap_or(160).clamp(16,256) as i32;
  let (thumbnail,cache)=thumb::cached(&m.path,m.size,m.modified,w,h);v["thumbnailCache"]=json!(cache);if let Some(t)=thumbnail{v["thumbnail"]=json!(t)}else{v["thumbnailAvailable"]=json!(false)}
  return Ok(v)
 }
 let (items,partial)=cached(&root);let mut groups=BTreeMap::<String,(usize,usize)>::new();
 for m in &items{let counts=groups.entry(m.group.clone()).or_default();if m.kind=="image"{counts.0+=1}else{counts.1+=1}}
 let result=match method{
 "GetFolderListing"=>{if !body["directory"].as_str().and_then(local_dir).is_some_and(|p|p==root){return Err((403,"outside_gallery"))}
 json!({"directories":groups.keys().collect::<Vec<_>>(),"files":[],"available":true,"truncated":partial})},
 "GetRecentUGC"=>{let count=body["count"].as_u64().unwrap_or(20).min(100) as usize;json!({"recents":items.iter().take(count).map(entry).collect::<Vec<_>>(),"truncated":partial})},
 "GetAppUGC"=>{let group=body["appName"].as_str().unwrap_or("");json!({"ugc":items.iter().filter(|m|m.group.eq_ignore_ascii_case(group)).map(entry).collect::<Vec<_>>(),"truncated":partial})},
 "GetAppStats"=>{let group=body["appName"].as_str().unwrap_or("");let (screenshots,videos)=groups.get(group).copied().unwrap_or_default();json!({"screenshots":screenshots,"videos":videos,"truncated":partial})},
 "GetFolderCRC"=>{let raw=body["directory"].as_str().unwrap_or("");let dir=local_dir(raw).ok_or((403,"outside_gallery"))?;if !dir.starts_with(&root){return Err((403,"outside_gallery"))}
 let mut hasher=DefaultHasher::new();dir.hash(&mut hasher);for m in items.iter().filter(|m|m.path.starts_with(&dir)){m.path.hash(&mut hasher);m.size.hash(&mut hasher);m.modified.hash(&mut hasher)}
 json!({"crc":(hasher.finish() as u32).max(1),"truncated":partial})},
 _=>return Err((501,"unsupported_gallery_read"))
 };Ok(result)
}
#[cfg(test)] mod tests{
 use super::*;
 #[test] fn dates(){assert_eq!(date(0),"1970-01-01T00:00:00Z");assert_eq!(date(1704067200000),"2024-01-01T00:00:00Z")}
 #[cfg(windows)] #[test] fn read_only_inventory_and_scope(){
 let root=std::env::temp_dir().join(format!("NEXT-gallery-test-{}",std::process::id()));fs::create_dir_all(root.join("Game").join("Nested")).unwrap();
 fs::write(root.join("Game").join("Nested").join("sample.mp4"),b"synthetic fixture").unwrap();fs::write(root.join("other.txt"),b"ignore").unwrap();fs::write(root.join("screenshot.png"),b"fixture").unwrap();
 let root=local_dir(&root.to_string_lossy()).unwrap();let (items,partial)=inventory(&root);assert!(!partial);assert_eq!(items.len(),2);assert!(items.iter().any(|m|m.group=="Game\\Nested"&&m.kind=="video"));assert!(items.iter().any(|m|m.group=="."&&m.kind=="image"));
 assert!(validated_file(&root,&root.join("other.txt").to_string_lossy()).is_none());assert!(validated_file(&root,"C:\\Windows\\test.png").is_none());
 let r=handle(&root.to_string_lossy(),"GetFolderListing",&json!({"directory":root.to_string_lossy()})).unwrap();assert_eq!(r["directories"].as_array().unwrap().len(),2);
 let r=handle(&root.to_string_lossy(),"GetAppStats",&json!({"appName":"Game\\Nested"})).unwrap();assert_eq!(r["videos"],1);fs::remove_dir_all(root).unwrap();
 }
}