//! Local Storage settings and folder browser. No capture, deletion or file migration.
use super::{control_token_matches,parse_json,send_json,send_store_error,Request,SharedState};
use serde_json::{json,Value};
use std::{fs,io,net::TcpStream,path::{Component,PathBuf},sync::Arc,time::{Duration,Instant}};
#[path="gallery_inventory.rs"] mod gallery_inventory;
#[path="gallery_capture.rs"] mod gallery_capture;
pub(crate) static DEV_STATE:std::sync::OnceLock<std::sync::Weak<SharedState>>=std::sync::OnceLock::new();
pub(super) fn watch_capture(state:Arc<SharedState>){
 let _=DEV_STATE.set(Arc::downgrade(&state));
 gallery_capture::watch(state);
}
pub(super) use gallery_inventory::manual::{prepare_stop,after_stop};
const KEY:&str="galleryStorage";
const MIB:u64=1024*1024;
const MAX_ENTRIES:usize=4096;

#[cfg(windows)]
mod windows {
 use std::{ffi::c_void,os::windows::{ffi::OsStrExt,fs::MetadataExt},path::Path};
 #[link(name="kernel32")] extern "system" {
  fn GetLogicalDrives()->u32;
  fn GetDriveTypeW(root:*const u16)->u32;
  fn GetDiskFreeSpaceExW(path:*const u16,available:*mut u64,total:*mut u64,free:*mut u64)->i32;
  fn CreateFileW(path:*const u16,access:u32,share:u32,security:*mut c_void,creation:u32,flags:u32,template:*mut c_void)->*mut c_void;
  fn CloseHandle(handle:*mut c_void)->i32;
 }
 fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
 pub fn kind(p:&Path)->u32{unsafe{GetDriveTypeW(wide(p).as_ptr())}}
 pub fn drives()->Vec<(String,&'static str)>{
  let bits=unsafe{GetLogicalDrives()}; (0..26).filter(|n|bits&(1<<n)!=0).filter_map(|n|{
   let root=format!("{}:\\",char::from(b'A'+n as u8));
   let kind=match kind(Path::new(&root)){3=>"fixed",2=>"removable",4=>"network",5=>"cdrom",6=>"ramdisk",_=>return None};
   Some((root,kind))
  }).collect()
 }
 pub fn space(p:&Path)->Option<(u64,u64)> {let(mut avail,mut total,mut free)=(0,0,0);(unsafe{GetDiskFreeSpaceExW(wide(p).as_ptr(),&mut avail,&mut total,&mut free)}!=0).then_some((total,avail))}
 pub fn hidden(meta:&std::fs::Metadata)->bool{meta.file_attributes()& (0x2|0x4|0x400)!=0}
 pub fn writable(p:&Path)->bool{unsafe{
  let h=CreateFileW(wide(p).as_ptr(),0x2|0x4,7,std::ptr::null_mut(),3,0x02000000,std::ptr::null_mut());
  if h as isize == -1{return false} CloseHandle(h);true
 }}
}
#[cfg(not(windows))]
mod windows {
 use std::path::Path;
 pub fn kind(_: &Path)->u32{0} pub fn drives()->Vec<(String,&'static str)>{vec![]} pub fn space(_: &Path)->Option<(u64,u64)>{None} pub fn hidden(_: &std::fs::Metadata)->bool{false} pub fn writable(_: &Path)->bool{false}
}
// Only fixed local drive paths are supported. No UNC/device paths, traversal or remote enumeration.
fn local_dir(raw:&str)->Option<PathBuf>{
 if raw.len()<2||raw.len()>32760||raw.chars().any(char::is_control){return None}
 let b=raw.as_bytes(); if !b[0].is_ascii_alphabetic()||b[1]!=b':'||raw[2..].contains(':'){return None}
 if b.len()>2 && b[2]!=b'\\' && b[2]!=b'/' {return None}
 let full=if raw.len()==2{format!("{raw}\\")}else{raw.to_string()};
 let path=PathBuf::from(full);
 if path.components().any(|c|matches!(c,Component::ParentDir)){return None}
 let root=PathBuf::from(format!("{}:\\",char::from(b[0].to_ascii_uppercase())));
 if windows::kind(&root)!=3||!path.is_dir(){return None}
 // Resolve junctions before trusting path; reject non-local redirected targets.
 let canon=fs::canonicalize(&path).ok()?; let resolved=canon.to_string_lossy();
 let resolved=resolved.strip_prefix(r"\\?\").unwrap_or(&resolved);
 let rb=resolved.as_bytes();if rb.len()<3||!rb[0].is_ascii_alphabetic()||rb[1]!=b':'{return None}
 let resolved_root=PathBuf::from(format!("{}:\\",char::from(rb[0].to_ascii_uppercase())));
 if windows::kind(&resolved_root)!=3{return None}
 Some(PathBuf::from(resolved))
}
fn capture_test_enabled()->bool{
 std::env::var("NEXT_CAPTURE_GALLERY_TEST").as_deref()==Ok("1")&&std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some()
}
fn approved_test_root(raw:&str)->Option<PathBuf>{
 let root=local_dir(raw)?;
 let sandbox=std::env::var("SHADOWPLAY_NEXT_DATA").ok()?;
 let scope=local_dir(&sandbox)?.join("Local").join("ShadowPlay NEXT TEST").join("NEXT Capture").join("Sessions");
 let rel=root.strip_prefix(&scope).ok()?;
 let parts=rel.components().map(|p|p.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>();
 if parts.len()!=3 || parts[0].parse::<u32>().ok().is_none()||!parts[1].eq_ignore_ascii_case("Output")||parts[2].is_empty(){return None}
 Some(root)
}
fn default_paths()->(String,String){
 if capture_test_enabled(){
  return (String::new(),std::env::var("SHADOWPLAY_NEXT_DATA").unwrap_or_default())
 }
 let videos=std::env::var_os("USERPROFILE").map(PathBuf::from).map(|p|p.join("Videos")).filter(|p|p.is_dir());
 let temp=std::env::temp_dir();
 (videos.and_then(|p|local_dir(&p.to_string_lossy())).map(|p|p.to_string_lossy().into_owned()).unwrap_or_default(),
 local_dir(&temp.to_string_lossy()).map(|p|p.to_string_lossy().into_owned()).unwrap_or_default())
}
fn prefs(snapshot:&Value)->Value{
 let (video,temp)=default_paths();let saved=&snapshot["values"][KEY];
 let requested=saved["path"].as_str().unwrap_or(&video);
 let path=if capture_test_enabled()&&approved_test_root(requested).is_none(){""}else{requested};
 json!({"path":path,"tempFolderPath":saved["tempFolderPath"].as_str().unwrap_or(&temp),
  "capacity":{"enabled":false,"capacityPercent":saved["capacityPercent"].as_f64().filter(|v|v.is_finite()&&*v>=10.0&&*v<=100.0).unwrap_or(100.0)},
  "configured":saved.is_object()})
}
fn settings(snapshot:&Value)->Value{
 let mut pref=prefs(snapshot);let path=pref["path"].as_str().unwrap_or("").to_string();
 let space=local_dir(&path).and_then(|p|windows::space(&p));
 pref["capacity"]["totalDiskSpaceMB"]=space.map(|(t,_)|json!(t/MIB)).unwrap_or(Value::Null);
 pref["capacity"]["freeSpaceMB"]=space.map(|(_,f)|json!(f/MIB)).unwrap_or(Value::Null);
 pref["capacity"]["usageMB"]=Value::Null;
 pref["capacity"]["usageAvailable"]=json!(false);
 pref["capacity"]["limitAvailable"]=json!(false);
 pref["userGalleryPath"]=json!(path);pref["available"]=json!(space.is_some());pref["captureProviderReady"]=json!(false);
 json!({"settings":pref})
}
fn folder_list(body:&Value)->Result<Value,(u16,&'static str)>{
 if body["shouldGetOnlyNv"].as_bool()==Some(true){return Ok(json!({"directories":[],"files":[],"available":false,"reason":"capture_inventory_unavailable"}))}
 let raw=body["directory"].as_str().ok_or((400,"directory_required"))?;
 if capture_test_enabled()&&approved_test_root(raw).is_none(){return Err((403,"outside_capture_test_root"))}
 if raw.is_empty(){return Ok(json!({"directories":windows::drives().into_iter().filter(|(_,kind)|*kind=="fixed").map(|(root,_)|root).collect::<Vec<_>>(),"files":[],"available":true}))}
 let p=local_dir(raw).ok_or((400,"invalid_or_unavailable_local_directory"))?;
 let iter=fs::read_dir(p).map_err(|_|(403,"directory_unreadable"))?;
 let start=Instant::now();let mut dirs=Vec::new();let mut truncated=false;
 for(index,item)in iter.enumerate(){if index>=MAX_ENTRIES||start.elapsed()>Duration::from_millis(500){truncated=true;break}
  let Ok(item)=item else{continue};let Ok(meta)=fs::symlink_metadata(item.path()) else{continue};
  if meta.is_dir()&&!meta.file_type().is_symlink()&&!windows::hidden(&meta){if let Ok(name)=item.file_name().into_string(){if !name.starts_with('$'){dirs.push(name)}}}
 }
 dirs.sort_by_key(|n|n.to_lowercase());Ok(json!({"directories":dirs,"files":[],"available":true,"truncated":truncated}))
}
fn update_prefs(old:&Value,body:&Value)->Result<Value,(u16,&'static str)>{
 let v=body.get("settings").unwrap_or(body);
 if !v.is_object(){return Err((400,"invalid_settings"))}
 let mut next=old.clone();
 for(key,alias)in [("path","userGalleryPath"),("tempFolderPath","tempFolderPath")]{
  if let(Some(a),Some(b))=(v.get(key),v.get(alias)){if a!=b{return Err((400,"conflicting_paths"))}}
  if let Some(raw)=v.get(key).or_else(||v.get(alias)){
   let path=raw.as_str().and_then(local_dir).ok_or((400,"invalid_or_unavailable_local_directory"))?;
   if capture_test_enabled()&&key=="path"&&approved_test_root(&path.to_string_lossy()).is_none(){return Err((403,"outside_capture_test_root"))}
   if !windows::writable(&path){return Err((403,"directory_not_writeable"))}
   next[key]=json!(path.to_string_lossy());
  }
 }
 if let Some(cap)=v.get("capacity"){if cap["enabled"].as_bool()==Some(true){return Err((409,"capture_limit_unavailable"))}
  if let Some(n)=cap["capacityPercent"].as_f64(){if !n.is_finite()||!(10.0..=100.0).contains(&n){return Err((400,"invalid_capacity_percent"))}next["capacity"]["capacityPercent"]=json!(n)}
 }
 Ok(json!({"path":next["path"],"tempFolderPath":next["tempFolderPath"],"capacityPercent":next["capacity"]["capacityPercent"]}))
}
pub fn handle(stream:&mut TcpStream,request:&Request,state:&Arc<SharedState>,method:&str)->io::Result<()>{
 {let rt=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?;if !control_token_matches(&rt,request){return send_json(stream,403,json!({"error":"control_token_required"}))}}
 let body=if request.body.is_empty(){json!({})}else{match parse_json(&request.body){Ok(v)=>v,Err(_)=>return send_json(stream,400,json!({"error":"invalid_json"}))}};
 if method=="ReadMedia"{let doc=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?.store.snapshot();let pref=prefs(&doc);return gallery_inventory::serve_media(stream,pref["path"].as_str().unwrap_or(""),&body)}
 let result:Result<Value,(u16,&'static str)>=match method{
  "EnumerateDrives"=>Ok(json!({"drives":windows::drives().into_iter().map(|(name,kind)|json!({"name":name,"type":kind})).collect::<Vec<_>>()})),
  "GetFolderListing" if body["shouldGetOnlyNv"].as_bool()!=Some(true)=>folder_list(&body),
  "GetFolderListing"|"GetFolderCRC"|"GetRecentUGC"|"GetAppStats"|"GetAppUGC"|"OpenFileLocation"|"GetFileMetadata"|"GetThumbnail"|"GetImageFileDimensions"=>{
   let doc=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?.store.snapshot();
   let pref=prefs(&doc);
   gallery_inventory::handle(pref["path"].as_str().unwrap_or(""),method,&body)
  },
  "GetDriveInfo"=>{let raw=body["drive"].as_str().or_else(||body["directory"].as_str()).or_else(||body["path"].as_str());let info=raw.and_then(|r|if r.len()==1&&r.as_bytes()[0].is_ascii_alphabetic(){local_dir(&format!("{r}:"))}else{local_dir(r)}).and_then(|p|windows::space(&p));match info{Some((total,free))=>Ok(json!({"available":true,"totalSpaceMB":total/MIB,"freeSpaceMB":free/MIB})),None=>Err((400,"drive_unavailable"))}},
  "IsDirectoryWriteable"=>{let p=body["directory"].as_str().or_else(||body["path"].as_str()).and_then(local_dir);let yes=p.as_ref().is_some_and(|p|windows::writable(p));Ok(json!({"writeable":yes,"writable":yes,"available":p.is_some()}))},
  "GalleryNotifications"|"GalleryUpdatedNotification"|"PathChangeNotification"|"TempFolderChangeNotification"|"GalleryCapStateChangeNotification"|"MontageNotification"=>Ok(Value::Null),
  "RemoveGalleryItem"=>{let doc=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?.store.snapshot();let pref=prefs(&doc);gallery_inventory::remove(pref["path"].as_str().unwrap_or(""),&body)},
  "GetSettings"=>{let doc=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?.store.snapshot();Ok(settings(&doc))},
  "SetSettings"=>{
   let doc=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?.store.snapshot();
   match update_prefs(&prefs(&doc),&body){
    Ok(next)=>{let mut rt=state.runtime.lock().map_err(|_|io::Error::other("Overlay state lock"))?;
     let rev=doc["revision"].as_u64().unwrap_or(0);match rt.store.patch(rev,json!({"galleryStorage":next})){
      Ok(saved)=>{state.changed.notify_all();drop(rt);let mut response=settings(&saved);response["saved"]=json!(true);response["filesMoved"]=json!(false);Ok(response)},
      Err(error)=>return send_store_error(stream,error),
     }
    },Err(e)=>Err(e)
   }
  },
  _=>Err((501,"unsupported_gallery_operation"))
 };
 match result{Ok(v)=>send_json(stream,200,v),Err((code,error))=>send_json(stream,code,json!({"error":error}))}
}
#[cfg(test)] mod tests{
 use super::*;
 #[test]fn unsafe_paths_rejected(){for p in ["","C:relative","C:\\..\\Windows","\\\\host\\share","\\\\?\\C:\\","C:\\a:b"]{assert!(local_dir(p).is_none(),"{p}")}}
 #[test]fn no_inventory_claim(){let v=folder_list(&json!({"shouldGetOnlyNv":true})).unwrap();assert_eq!(v["available"],false);assert_eq!(v["files"],json!([]));}
 #[cfg(windows)] #[test] fn real_local_folders_and_volume_metadata(){
  let p=std::env::temp_dir().join(format!("NEXT-storage-verify-{}",std::process::id()));
  fs::create_dir_all(p.join("Selected")).unwrap();let raw=p.to_string_lossy().into_owned();
  let local=local_dir(&raw).expect("temp folder local");assert!(windows::writable(&local));
  let(total,free)=windows::space(&local).expect("disk space");assert!(total>0&&free<=total);
  let list=folder_list(&json!({"directory":raw})).unwrap();assert!(list["directories"].as_array().unwrap().iter().any(|d|d=="Selected"));
  let selected=p.join("Selected").to_string_lossy().into_owned();let prefs=update_prefs(&prefs(&json!({})),&json!({"settings":{"path":selected}})).unwrap();
  let mut store=next_overlay_backend::OverlayDataStore::open(p.join("isolated-overlay-data.json")).unwrap();
  store.patch(0,json!({"galleryStorage":prefs})).unwrap();drop(store);
  let store=next_overlay_backend::OverlayDataStore::open(p.join("isolated-overlay-data.json")).unwrap();let observed=settings(&store.snapshot());
  assert_eq!(observed["settings"]["path"].as_str().and_then(local_dir),local_dir(&selected));assert_eq!(observed["settings"]["capacity"]["usageAvailable"],false);assert!(observed["settings"]["capacity"]["totalDiskSpaceMB"].as_u64().unwrap()>0);drop(store);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn unsupported_limit_fails(){assert_eq!(update_prefs(&prefs(&json!({})),&json!({"settings":{"capacity":{"enabled":true}}})).unwrap_err(),(409,"capture_limit_unavailable"));}
}

pub(super) fn poll_changes(state:&SharedState){
 let doc=match state.runtime.try_lock(){Ok(rt)=>rt.store.snapshot(),Err(_)=>return};let pref=prefs(&doc);
 let events=gallery_inventory::poll_events(pref["path"].as_str().unwrap_or(""));if events.is_empty(){return}
 if let Ok(mut rt)=state.runtime.lock(){for e in events{let _=super::push_event(&mut rt,"Gallery","GalleryNotifications",e.to_string());}state.changed.notify_all();}
}