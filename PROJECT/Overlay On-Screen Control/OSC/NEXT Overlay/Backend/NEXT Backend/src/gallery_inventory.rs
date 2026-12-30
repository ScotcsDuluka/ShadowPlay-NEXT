use super::{local_dir,windows};
use serde_json::{json,Value};
use std::{collections::{BTreeMap,hash_map::DefaultHasher},fs,hash::{Hash,Hasher},path::{Path,PathBuf},sync::{Mutex,OnceLock},time::{Duration,Instant,UNIX_EPOCH}};
#[path="gallery_thumbnail.rs"] mod thumb;
#[path="gallery_media.rs"] mod media;
#[path="gallery_recycle.rs"] mod recycle;
#[path="gallery_location.rs"] mod location;
#[path="gallery_watch.rs"] mod watch;
#[path="gallery_manual.rs"] pub(crate) mod manual;
#[derive(Clone)] struct Media {path:PathBuf,group:String,kind:&'static str,size:u64,modified:u64,owned:bool}
fn media_type(path:&Path)->Option<&'static str>{match path.extension()?.to_str()?.to_ascii_lowercase().as_str(){
 "png"|"jpg"|"jpeg"|"bmp"|"gif"|"webp"=>Some("image"),"mp4"|"mkv"|"mov"|"webm"|"avi"|"m4v"=>Some("video"),_=>None}}
fn make_media(root:&Path,path:PathBuf,meta:&fs::Metadata)->Option<Media>{
 if capture_owned_path(root,&path)&&capture_registered(&path).is_none(){return None}
 make_media_raw(root,path,meta)
}
fn make_media_raw(root:&Path,path:PathBuf,meta:&fs::Metadata)->Option<Media>{
 if !meta.is_file()||meta.file_type().is_symlink()||windows::hidden(meta){return None}
 let kind=media_type(&path)?;let rel=path.strip_prefix(root).ok()?;
 let group=rel.parent().filter(|p|!p.as_os_str().is_empty()).map(|p|p.to_string_lossy().into_owned()).unwrap_or_else(||".".into());
 let modified=meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
 let owned=capture_owned_path(root,&path);Some(Media{path,group,kind,size:meta.len(),modified,owned})
}
// Capture-owned TEST files are not ordinary media until the owner supplies
// a verified terminal receipt. Registry is memory-only authority; a new
// Backend must rediscover and revalidate receipts, never trust a UI ledger.
static CAPTURE_FILES:OnceLock<Mutex<BTreeMap<PathBuf,Value>>>=OnceLock::new();
fn capture_test_path(path:&Path)->bool {
    let parts=path.components().map(|p|p.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>();
    if parts.len()<8{return false}
    let p=&parts[parts.len()-8..];
    p[0].eq_ignore_ascii_case("ShadowPlay NEXT TEST")
    && p[1].eq_ignore_ascii_case("NEXT Capture") && p[2].eq_ignore_ascii_case("Sessions")
    && !p[3].is_empty() && p[3].bytes().all(|c|c.is_ascii_digit())
    && p[4].eq_ignore_ascii_case("Output")
    && p[6].len()==32 && p[6].bytes().all(|c|c.is_ascii_hexdigit())
    // Exclude pending.mp4 and any unverified media in an owned job folder.
}
fn capture_owned_path(root:&Path,path:&Path)->bool {
    if capture_test_path(path){return true}
    path.strip_prefix(root).ok().and_then(|p|p.components().next())
        .is_some_and(|v|v.as_os_str().eq_ignore_ascii_case("ShadowPlay NEXT Capture Outputs"))
}
#[cfg(windows)]
fn capture_parent_guards(path:&Path)->Option<Vec<fs::File>>{
    use std::os::windows::fs::{MetadataExt,OpenOptionsExt};
    let parent=path.parent()?;
    parent.ancestors().collect::<Vec<_>>().into_iter().rev().map(|p|{
        let f=fs::OpenOptions::new().access_mode(0x80).share_mode(3).custom_flags(0x02000000|0x00200000).open(p).ok()?;
        let m=f.metadata().ok()?;if !m.is_dir()||m.file_attributes()&0x400!=0{return None}Some(f)
    }).collect()
}
#[cfg(not(windows))]
fn capture_parent_guards(_: &Path)->Option<Vec<fs::File>>{None}
struct CaptureMediaGuard{_dirs:Vec<fs::File>,_file:fs::File}
#[cfg(windows)]
fn capture_file_identity(path:&Path)->Option<(fs::File,Value)> {capture_file_identity_for(path,1)}
#[cfg(windows)]
fn capture_file_identity_for(path:&Path,share:u32)->Option<(fs::File,Value)> {
    use std::os::windows::{fs::OpenOptionsExt,io::AsRawHandle};
    #[repr(C)] struct FileTime{low:u32,high:u32}
    #[repr(C)] struct Info{attr:u32,creation:FileTime,access:FileTime,write:FileTime,volume:u32,size_high:u32,size_low:u32,links:u32,index_high:u32,index_low:u32}
    #[link(name="kernel32")] extern "system" {fn GetFileInformationByHandle(handle:*mut std::ffi::c_void,info:*mut Info)->i32;}
    // Do not follow the final reparse point; deny writer/delete sharing.
    let f=fs::OpenOptions::new().read(true).share_mode(share).custom_flags(0x00200000).open(path).ok()?;
    let mut info:Info=unsafe{std::mem::zeroed()};
    if unsafe{GetFileInformationByHandle(f.as_raw_handle(),&mut info)}==0 || info.links!=1 || info.attr&(0x400|0x10)!=0{return None}
    let join=|h:u32,l:u32| ((h as u64)<<32)|l as u64;
    let size=join(info.size_high,info.size_low);
    let index=join(info.index_high,info.index_low);
    let write=join(info.write.high,info.write.low);
    if size==0||index==0||write==0{return None}
    Some((f,json!({"volumeSerial":info.volume,"fileIndex":format!("{index:016x}"),"lastWrite":format!("{write:016x}"),"sizeBytes":size})))
}
#[cfg(not(windows))]
fn capture_file_identity(_: &Path)->Option<(fs::File,Value)>{None}
#[cfg(not(windows))]
fn capture_file_identity_for(_: &Path,_:u32)->Option<(fs::File,Value)>{None}
fn capture_registered(path:&Path)->Option<Value>{
    let data=CAPTURE_FILES.get()?.lock().ok()?.get(path)?.clone();
    let _dirs=capture_parent_guards(path)?;let (_,observed)=capture_file_identity(path)?;
    (observed==data["identity"]).then_some(data)
}
fn held_capture_guard(root:&Path,path:&Path)->Result<Option<CaptureMediaGuard>,(u16,&'static str)>{
    if !capture_owned_path(root,path){return Ok(None)}
    let data=CAPTURE_FILES.get().and_then(|reg|reg.lock().ok()?.get(path).cloned()).ok_or((403,"capture_receipt_missing"))?;
    let dirs=capture_parent_guards(path).ok_or((403,"capture_media_unavailable"))?;
    let (guard,identity)=capture_file_identity(path).ok_or((403,"capture_media_unavailable"))?;
    if identity!=data["identity"]{return Err((403,"capture_media_changed"))}
    Ok(Some(CaptureMediaGuard{_dirs:dirs,_file:guard}))
}
pub(super) fn register_capture_receipt(root_raw:&str,r:&Value)->Result<Value,&'static str>{
    let root=local_dir(root_raw).ok_or("gallery_binding_unavailable")?;
    let path=r["path"].as_str().ok_or("gallery_binding_unavailable")?;
    let candidate=PathBuf::from(path);
    let result=&r["result"];let proof=&result["verification"];
    let job=r["jobId"].as_str().ok_or("invalid_receipt")?;
    let output=result["outputs"].as_array().filter(|a|a.len()==1).and_then(|a|a.first()).ok_or("invalid_receipt")?;
    let desktop_allowed=result["source"]=="Desktop" && result["reason"]=="verified_desktop_test"
        && r["desktopTest"]["durationMs"].as_u64().is_some_and(|v|(500..=5000).contains(&v)
            && output["durationMs"].as_u64().is_some_and(|ms|ms>0&&ms<=v+250))
        && proof["decodedFrames"].as_u64().is_some_and(|n|(2..=151).contains(&n)
            && proof["sceneHits"].as_array().is_some_and(|a|a.len()==2&&a.iter().all(|v|v.as_u64().is_some_and(|x|x>0))
                && a[0].as_u64().and_then(|x|x.checked_add(a[1].as_u64().unwrap_or(0)))==Some(n)));
    if r["channel"]!="TEST" || r["profile"]!="h264" || result["engineId"]!="duluka"
        || !(result["source"]=="Synthetic"||desktop_allowed) || result["encoder"]!="nvenc" || result["outcome"]!="Saved"
        || r["fileId"]!=job || result["jobId"]!=job || result["sessionId"]!=r["sessionId"]
        || output["fileId"]!=job || output["relativePath"]!=format!("{job}/recording.mp4")
        || !output["durationMs"].as_u64().is_some_and(|v|v>0)
        || proof["level"]!="FullDecode" || proof["passed"]!=true || proof["expectedFrames"]!=proof["decodedFrames"]
        || !proof["decodedFrames"].as_u64().is_some_and(|v|v>0) || proof["audioTracks"]!=0
        || !capture_test_path(&candidate) || candidate.file_name().and_then(|n|n.to_str())!=Some("recording.mp4")
    {return Err("invalid_receipt")}
    let parent=candidate.parent().ok_or("gallery_binding_unavailable")?;
    if parent.file_name().and_then(|n|n.to_str())!=Some(job)
        || parent.parent().and_then(Path::file_name).and_then(|n|n.to_str())!=r["outputFolder"].as_str()
        || local_dir(&parent.to_string_lossy()).as_deref()!=Some(parent)
        || parent.parent()!=Some(root.as_path())
        || (super::capture_test_enabled() && super::approved_test_root(root_raw).as_ref()!=Some(&root))
        || (super::capture_test_enabled() && root.parent().and_then(Path::parent).and_then(Path::file_name)
            .and_then(|n|n.to_str()).and_then(|n|n.parse::<u64>().ok())!=r["windowsSessionId"].as_u64())
    {return Err("gallery_binding_unavailable")}
    let _dirs=capture_parent_guards(&candidate).ok_or("gallery_media_unavailable")?;
    let (_guard,identity)=capture_file_identity(&candidate).ok_or("gallery_media_unavailable")?;
    if identity!=r["mediaIdentity"]{return Err("gallery_media_changed")}
    let meta=fs::symlink_metadata(&candidate).map_err(|_|"gallery_media_unavailable")?;
    let m=make_media_raw(&root,candidate.clone(),&meta).ok_or("gallery_media_unavailable")?;
    let duration_ms=output["durationMs"].as_u64().unwrap();
    let sec=duration_ms/1000;
    let duration=format!("{:02}:{:02}:{:02}",sec/3600,sec/60%60,sec%60);
    let binding=json!({"identity":identity,"duration":duration});
    let mut registry=CAPTURE_FILES.get_or_init(Default::default).lock().map_err(|_|"gallery_unavailable")?;
    if registry.get(&candidate).is_some_and(|old|old!=&binding){return Err("gallery_media_changed")}
    registry.insert(candidate,binding);
    drop(registry);
    // Insert into the original cache before publication (same path-derived ID).
    // The ordinary watcher will see the same row, not create a second card.
    if let Some(cache)=CACHE.get(){if let Ok(mut lock)=cache.lock(){if let Some(s)=lock.as_mut(){if s.root==root{
        s.items.retain(|v|v.path!=m.path);s.items.push(m.clone());
        s.items.sort_by(|a,b|b.modified.cmp(&a.modified).then_with(||a.path.cmp(&b.path)));
    }}}}
    let mut ugc=entry(&m);
    ugc["fileSubType"]=json!("Manual");ugc["duration"]=json!(duration);
    Ok(json!({"captureSaved":{"unannounced":false,"ugc":ugc}}))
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
 let s=lock.as_ref().unwrap();
 // Files in Capture job folders never become ordinary items if their
 // immutable identity fails between inventory scan and a cached read.
 let items=s.items.iter().filter(|m|!m.owned||capture_registered(&m.path).is_some()).cloned().collect();
 (items,s.partial)
}
pub(super) fn poll_events(root_raw:&str)->Vec<Value>{
 let Some(cache)=CACHE.get()else{return vec![]};let Some(root)=local_dir(root_raw)else{return vec![]};let Ok(mut lock)=cache.try_lock()else{return vec![]};
 if lock.is_none(){return vec![]}refresh(&mut lock,&root);let events=lock.as_mut().map(|s|std::mem::take(&mut s.events)).unwrap_or_default();
 events.into_iter().filter(|ev|{let Some(path)=ev["captureSaved"]["ugc"]["path"].as_str() else {return true};let p=Path::new(path);p.starts_with(&root)&&(!capture_owned_path(&root,p)||capture_registered(p).is_some())}).collect()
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
fn entry(m:&Media)->Value{
 let mut h=DefaultHasher::new();m.path.hash(&mut h);
 let bound=if m.owned{capture_registered(&m.path)}else{None};
 let manual_duration=manual::recent_duration(m);
 let subtype=if m.owned||manual_duration.is_some(){"Manual"}else{"Normal"};
 let duration=bound.as_ref().and_then(|v|v["duration"].as_str()).or(manual_duration.as_deref()).unwrap_or("");
 json!({"id":format!("{:x}",h.finish()),"DRSProfileName":m.group,"path":m.path.to_string_lossy(),"fileType":m.kind,"fileSubType":subtype,"fileSource":"Undefined","date":date(m.modified),"fileSizeKB":m.size.div_ceil(1024),"audiotype":"Unknown","duration":duration,"modifiedMs":m.modified})
}
fn validated_file(root:&Path,raw:&str)->Option<Media>{
 let p=PathBuf::from(raw);if !p.is_absolute()||p.components().any(|c|matches!(c,std::path::Component::ParentDir)){return None}
 let parent=local_dir(&p.parent()?.to_string_lossy())?;
 let candidate=parent.join(p.file_name()?);if !candidate.starts_with(root){return None}
 let meta=fs::symlink_metadata(&candidate).ok()?;make_media(root,candidate,&meta)
}
pub(super) fn serve_media(stream:&mut std::net::TcpStream,root_raw:&str,body:&Value)->std::io::Result<()>{match local_dir(root_raw){Some(root)=>media::serve(stream,&root,body),None=>super::super::send_json(stream,409,json!({"error":"gallery_directory_unavailable"}))}}
pub(super) fn handle(root_raw:&str,method:&str,body:&Value)->Result<Value,(u16,&'static str)>{
 let root=local_dir(root_raw).ok_or((409,"gallery_directory_unavailable"))?;
 if method=="OpenFileLocation" { return location::reveal(&root,body); }
 if matches!(method,"GetFileMetadata"|"GetThumbnail"|"GetImageFileDimensions"){
  let raw=body["file"].as_str().ok_or((400,"file_required"))?;
  let m=validated_file(&root,raw).ok_or((403,"file_outside_gallery_or_unavailable"))?;
  let _capture_guard=held_capture_guard(&root,&m.path)?;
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
}#[cfg(windows)] #[test] fn capture_owned_receipt_requires_same_root_identity_and_proof(){
 let base=std::env::temp_dir().join(format!("NEXT-gallery-receipt-{}-{}",std::process::id(),SystemTimeForTest::stamp()));
 let root=base.join("ShadowPlay NEXT TEST").join("NEXT Capture").join("Sessions").join("1").join("Output").join("Synthetic");
 let job="1234567890abcdef1234567890abcdef";
 let dir=root.join(job);fs::create_dir_all(&dir).unwrap();
 let path=dir.join("recording.mp4");fs::write(&path,b"TEST owned fixture, not a decoded media claim").unwrap();fs::write(dir.join("pending.mp4"),b"unverified pending fixture").unwrap();
 let root=local_dir(&root.to_string_lossy()).unwrap();
 let path=root.join(job).join("recording.mp4");
 let (_,identity)=capture_file_identity(&path).unwrap();
 let receipt=json!({"channel":"TEST","profile":"h264","jobId":job,"sessionId":"session","fileId":job,"outputFolder":"Synthetic",
  "path":path,"mediaIdentity":identity,"result":{"jobId":job,"sessionId":"session","engineId":"duluka","source":"Synthetic","encoder":"nvenc","outcome":"Saved",
  "outputs":[{"fileId":job,"relativePath":format!("{job}/recording.mp4"),"durationMs":1000}],
  "verification":{"level":"FullDecode","passed":true,"expectedFrames":30,"decodedFrames":30,"audioTracks":0}}});
 assert!(capture_test_path(&path));assert!(inventory(&root).0.is_empty());
 let other=base.join("Other");fs::create_dir_all(&other).unwrap();
 assert!(register_capture_receipt(&other.to_string_lossy(),&receipt).is_err());
 let mut partial=receipt.clone();partial["result"]["outcome"]=json!("Partial");
 assert!(register_capture_receipt(&root.to_string_lossy(),&partial).is_err());
 let mut bad=receipt.clone();bad["mediaIdentity"]["sizeBytes"]=json!(9999);
 assert!(register_capture_receipt(&root.to_string_lossy(),&bad).is_err());
 let event=register_capture_receipt(&root.to_string_lossy(),&receipt).unwrap();
 assert_eq!(event["captureSaved"]["ugc"]["fileSubType"],"Manual");
 let items=inventory(&root).0;assert_eq!(items.len(),1);
 assert_eq!(entry(&items[0])["id"],event["captureSaved"]["ugc"]["id"]);
 let again=register_capture_receipt(&root.to_string_lossy(),&receipt).unwrap();
 assert_eq!(event,again);
 let before=cached(&root).0;assert_eq!(before.len(),1);
 fs::write(&path,b"different identity length").unwrap();
 assert!(cached(&root).0.is_empty(),"stale owned cache must not become a Normal card");
 assert!(validated_file(&root,&path.to_string_lossy()).is_none());
 assert!(inventory(&root).0.is_empty());
 assert!(register_capture_receipt(&root.to_string_lossy(),&receipt).is_err());
 fs::remove_dir_all(base).unwrap();
}
#[cfg(windows)] struct SystemTimeForTest;
#[cfg(windows)] impl SystemTimeForTest{fn stamp()->u128{std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()}}

#[cfg(test)]
mod production_output_tests {
    use super::*;
    #[test]
    fn unverified_product_job_never_downgrades_to_normal_media(){
        let base=std::env::temp_dir().join(format!("NEXT-product-gallery-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let dir=base.join("ShadowPlay NEXT Capture Outputs").join("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        fs::create_dir_all(&dir).unwrap();
        let pending=dir.join("pending.mp4");let renamed=dir.join("recording.mp4");
        let ordinary=base.join("ordinary.mp4");
        let misplaced=base.join("ShadowPlay NEXT Capture Outputs").join("pending.mp4");
        let nested=base.join("ShadowPlay NEXT Capture Outputs").join("malformed");fs::create_dir(&nested).unwrap();let nested=nested.join("recording.mp4");
        let other=base.join("Other").join("ShadowPlay NEXT Capture Outputs");fs::create_dir_all(&other).unwrap();let other=other.join("normal.mp4");
        for f in [&pending,&renamed,&ordinary,&misplaced,&nested,&other]{fs::write(f,b"synthetic fixture").unwrap();}
        let (result,_)=inventory(&base);
        assert_eq!(result.len(),2);assert!(result.iter().any(|m|m.path==ordinary));assert!(result.iter().any(|m|m.path==other));
        assert_eq!(held_capture_guard(&base,&pending).err(),Some((403,"capture_receipt_missing")));
        assert_eq!(held_capture_guard(&base,&renamed).err(),Some((403,"capture_receipt_missing")));
        fs::remove_dir_all(&base).unwrap();
    }
}