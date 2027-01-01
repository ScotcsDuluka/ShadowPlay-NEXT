//! Container User-owned local-first game discovery. Catalog matches are hints,
//! never authorization to attach to an application. No network or process writes.
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{collections::{HashMap,HashSet},sync::{Arc,Mutex,OnceLock,Condvar,atomic::{AtomicBool,Ordering}},fs,io::{Read,Write},path::{Path,PathBuf}};

#[path = "ontology_history.rs"]
mod history;

const SEED: &[u8]=include_bytes!("../../Resources/ApplicationOntology/application-ontology-catalog.json");
const MANIFEST: &[u8]=include_bytes!("../../Resources/ApplicationOntology/manifest.json");
const MAX:usize=128*1024;
const MAX_ENVELOPE:usize=240*1024;
#[derive(Clone)]
struct Catalog { version:String, entries:Vec<Value>, names:HashMap<String,usize> }
fn version(s:&str)->bool { let p:Vec<_>=s.split('.').collect();p.len()==3&&p.iter().all(|n|!n.is_empty()&&n.parse::<u32>().is_ok()&&n.bytes().all(|b|b.is_ascii_digit())) }
fn exe_name(s:&str)->Option<String>{
 if s.is_empty()||s.len()>260||s.contains(['/', '\\', ':'])||s.chars().any(char::is_control)||!s.to_ascii_lowercase().ends_with(".exe"){return None}
 Some(s.to_lowercase())
}
fn parse_catalog(bytes:&[u8],manifest:&[u8])->Result<Catalog,String>{
 if bytes.is_empty()||bytes.len()>MAX||manifest.len()>65536{return Err("artifact bounds".into())}
 let m:Value=serde_json::from_slice(manifest).map_err(|_|"manifest JSON")?;
 let ver=m["catalogVersion"].as_str().filter(|s|version(s)).ok_or("version")?;
 if m["component"]!="ApplicationOntology"||m["artifactType"]!="catalog-json"||m["sizeBytes"].as_u64()!=Some(bytes.len() as u64)
 ||m["sha256"].as_str()!=Some(format!("{:x}",Sha256::digest(bytes)).as_str())
 ||m["downloadUrl"].as_str()!=Some(format!("https://nv-ontology.pages.dev/api/v1/catalog/download/{ver}").as_str()){
  return Err("manifest mismatch".into());
 }
 let x:Value=serde_json::from_slice(bytes).map_err(|_|"catalog JSON")?;
 let entries=x["entries"].as_array().ok_or("entries")?;
 if x["catalogVersion"]!=ver||entries.is_empty()||entries.len()>10000||m["gameCount"].as_u64()!=Some(entries.len() as u64){return Err("catalog mismatch".into())}
 let mut names=HashMap::new();let mut ids=HashSet::new();
 for (i,e) in entries.iter().enumerate(){
  let id=e["gameId"].as_str().filter(|s|!s.is_empty()&&s.len()<=128).ok_or("gameId")?;
  if !ids.insert(id)||e["displayName"].as_str().is_none_or(|s|s.is_empty()||s.len()>256){return Err("duplicate/invalid identity".into())}
  let apis=e["renderApis"].as_array().ok_or("renderApis")?;
  if apis.iter().any(|a|!matches!(a.as_str(),Some("d3d9"|"d3d10"|"d3d11"|"d3d12"|"vulkan"|"opengl"))){return Err("unsupported API hint".into())}
  let hashes=e["sha256"].as_array().ok_or("sha256")?;
  if hashes.iter().any(|h|h.as_str().is_none_or(|s|s.len()!=64||!s.bytes().all(|b|b.is_ascii_hexdigit()))){return Err("invalid hash".into())}
  let executables=e["executableNames"].as_array().filter(|a|!a.is_empty()&&a.len()<=128).ok_or("names")?;
  for n in executables{
   let name=exe_name(n.as_str().ok_or("name type")?).ok_or("invalid executable name")?;
   if names.insert(name,i).is_some(){return Err("ambiguous executable name".into())}
  }
 }
 Ok(Catalog{version:ver.into(),entries:entries.clone(),names})
}
struct Active { catalog:Arc<Catalog>, source:&'static str, path:Option<PathBuf> }
static CATALOG:OnceLock<Result<Mutex<Active>,String>>=OnceLock::new();
fn bundled()->Result<Arc<Catalog>,String>{
 static SEED_CATALOG:OnceLock<Result<Arc<Catalog>,String>>=OnceLock::new();
 SEED_CATALOG.get_or_init(||parse_catalog(SEED,MANIFEST).map(Arc::new)).clone()
}
fn initial(path:Option<PathBuf>)->Result<Active,String>{
 let seed=bundled()?;
 let cached=path.as_deref().and_then(|p|load_cache(p).ok()).filter(|c|rank(&c.version)>rank(&seed.version));
 let (catalog,source)=match cached{Some(c)=>(Arc::new(c),"cache"),None=>(seed,"bundled")};
 Ok(Active{catalog,source,path})
}
fn active()->Result<&'static Mutex<Active>,String>{CATALOG.get_or_init(||initial(None).map(Mutex::new)).as_ref().map_err(Clone::clone)}
pub(super) fn initialize(path:PathBuf){if let Some(parent)=path.parent(){history::initialize(parent.join("NEXT-GameHistory.json"));}let _=CATALOG.get_or_init(||initial(Some(path)).map(Mutex::new));}
fn catalog()->Result<Arc<Catalog>,String>{Ok(active()?.lock().map_err(|_|"catalog state poisoned")?.catalog.clone())}
fn rank(s:&str)->Option<[u32;3]>{s.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>,_>>().ok()?.try_into().ok()}
fn reject_link(p:&Path)->std::io::Result<()>{
 match fs::symlink_metadata(p){
  Ok(m)=>{
   #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err(std::io::Error::other("reparse path"))}}
   if m.file_type().is_symlink(){return Err(std::io::Error::other("symlink"))}Ok(())
  }
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e)
 }
}
fn parse_envelope(body:&[u8])->Result<Catalog,String>{
 if body.len()>MAX_ENVELOPE{return Err("oversized".into())}
 let v:Value=serde_json::from_slice(body).map_err(|_|"envelope JSON")?;
 let raw=v["catalog"].as_str().ok_or("catalog text")?;
 let manifest=serde_json::to_vec(&v["manifest"]).map_err(|_|"manifest")?;
 parse_catalog(raw.as_bytes(),&manifest)
}
fn load_cache(path:&Path)->Result<Catalog,String>{
 reject_link(path).map_err(|e|e.to_string())?;
 let mut bytes=Vec::new();fs::File::open(path).map_err(|e|e.to_string())?.take((MAX_ENVELOPE+1)as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 parse_envelope(&bytes)
}
fn commit(a:&mut Active,body:&[u8])->Result<bool,String>{
 let next=parse_envelope(body)?;
 if rank(&next.version)<=rank(&a.catalog.version){return Ok(false)}
 let path=a.path.as_ref().ok_or("cache storage unavailable")?;
 let parent=path.parent().ok_or("cache parent")?;
 reject_link(parent).map_err(|e|e.to_string())?;reject_link(path).map_err(|e|e.to_string())?;
 let temp=parent.join(format!(".ontology-{}-{}.tmp",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos()));
 let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
 let write=file.write_all(body).and_then(|_|file.sync_all());drop(file);
 let result=write.and_then(|_|fs::rename(&temp,path));
 if let Err(e)=result{let _=fs::remove_file(&temp);return Err(e.to_string())}
 a.catalog=Arc::new(next);a.source="cache";Ok(true)
}
fn resolve_in(c:&Catalog,name:&str)->Value{
 let Some(key)=exe_name(name)else{return json!({"status":"unknown","reason":"invalid-executable-name","catalogVersion":c.version})};
 let Some(i)=c.names.get(&key)else{return json!({"status":"unknown","reason":"not-found","catalogVersion":c.version})};
 let e=&c.entries[*i];
 json!({"status":"matched","gameId":e["gameId"],"displayName":e["displayName"],"executableName":key,
 "matchedBy":"executableName","identityVerified":false,"renderApis":e["renderApis"],"renderApiVariants":e.get("renderApiVariants").cloned().unwrap_or(json!([])),
 "catalogVersion":c.version,"renderApiConfirmed":false,"attachmentAuthorized":false})
}
// One snapshot of the live catalog. The bundled entry bounds what an
// unsigned discovery cache can authorize, even after a catalog refresh.
pub(super) fn attach_entry(name:&str)->Result<(Value,String,Option<Value>),String>{
 let key=exe_name(name).ok_or("invalid-executable-name")?;
 let current=catalog()?;
 let index=*current.names.get(&key).ok_or("not-found")?;
 let seed=bundled()?;
 let original=seed.names.get(&key).map(|i|seed.entries[*i].clone());
 Ok((current.entries[index].clone(),current.version.clone(),original))
}
#[derive(Default)]
struct Foreground{ generation:u64, current:Option<Value>, observed:Option<(u32,u64,String)> }
static FOREGROUND:OnceLock<Mutex<Foreground>>=OnceLock::new();
static FOREGROUND_CHANGED:Condvar=Condvar::new();
static WATCH_WAITING:AtomicBool=AtomicBool::new(false);
struct WatchSlot;
impl Drop for WatchSlot{fn drop(&mut self){WATCH_WAITING.store(false,Ordering::Release);}}
fn watch_foreground(body:&[u8])->(u16,Value){
 if body.len()>128{return (400,json!({"error":"watch-request-bounds"}))}
 let Some(known)=serde_json::from_slice::<Value>(body).ok().and_then(|v|v["knownGeneration"].as_u64()) else{return (400,json!({"error":"knownGeneration required"}))};
 // Leave the other 15 control API request slots available. One observer is owned by Container User.
 if WATCH_WAITING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Relaxed).is_err(){return (409,json!({"error":"watch-already-active"}))}
 let _slot=WatchSlot;
 let Ok(s)=foreground().lock() else{return (503,json!({"error":"state-unavailable"}))};
 match FOREGROUND_CHANGED.wait_timeout_while(s,std::time::Duration::from_secs(15),|s|s.generation==known){
  Ok((state,_))=>(200,snapshot(&state)),Err(_)=>(503,json!({"error":"state-unavailable"}))
 }
}
fn foreground()->&'static Mutex<Foreground>{FOREGROUND.get_or_init(||Mutex::new(Foreground::default()))}
// Render mode and hook readiness come from the mode controller, never a constant.
fn snapshot(s:&Foreground)->Value{let mode=super::render_mode::status();json!({"schemaVersion":1,"generation":s.generation,"foregroundGame":s.current,"renderMode":mode["renderMode"],"hookReady":mode["hookReady"]})}
fn reconcile(c:&Catalog,s:&mut Foreground)->Option<Value>{
 let next=s.observed.as_ref().and_then(|(pid,created,name)|{
  let mut value=resolve_in(c,name);if value["status"]!="matched"{return None}
  value["pid"]=json!(pid);value["processCreated"]=json!(created.to_string());Some(value)
 });
 if s.current==next{return None}
 s.generation=s.generation.wrapping_add(1);s.current=next;FOREGROUND_CHANGED.notify_all();Some(snapshot(s))
}
pub(super) fn record_foreground(observation:Option<(u32,u64,&str)>)->Option<Value>{
 // Lock order: active catalog then foreground, including on cache replacement.
 // Foreground events still retain only the basename. History stores the observed local path separately for the local Game Profile and Play actions.
 let a=active().ok()?.lock().ok()?;
 let mut s=foreground().lock().ok()?;
 s.observed=observation.and_then(|(pid,created,path)|{
  let name=std::path::Path::new(path).file_name()?.to_str()?;
  Some((pid,created,exe_name(name)?))
 });
 let change=reconcile(&a.catalog,&mut s);
 let recent=change.as_ref().and_then(|_|s.current.as_ref()).and_then(|v|v["gameId"].as_str()).zip(observation.map(|(_,_,path)|path)).map(|(id,path)|(id.to_string(),path.to_string()));
 drop(s);drop(a);
 if let Some((id,path))=recent{history::observe(&id,&path);}
 change
}
fn foreground_icon()->Value {
 // Read only the currently matched process. The caller cannot supply an EXE
 // path or PID. Query identity from the same handle; reject stale generations.
 let Some((generation,game))=foreground().lock().ok().and_then(|s|s.current.clone().map(|g|(s.generation,g))) else{return json!({"available":false})};
 let Some((pid,created,path))=super::gpu_foreground::foreground() else{return json!({"available":false})};
 if game["pid"].as_u64()!=Some(pid as u64)||game["processCreated"].as_str()!=Some(created.to_string().as_str())||std::path::Path::new(&path).file_name().and_then(|s|s.to_str()).and_then(exe_name).as_deref()!=game["executableName"].as_str(){return json!({"available":false})}
 let icon=super::gpu_profiles::icon_data_uri(Path::new(&path)).filter(|s|s.len()<=512*1024);
 let still_current=foreground().lock().ok().is_some_and(|s|s.generation==generation&&s.current.as_ref()==Some(&game));
 if !still_current{return json!({"available":false})}
 json!({"available":icon.is_some(),"generation":generation,"pid":pid,"processCreated":created.to_string(),"gameId":game["gameId"],"iconDataUri":icon})
}
// Artwork gating is local and independent of attachment authorization.
// Hash only the observed executable of a catalog entry with a published pin.
// The file is opened read-only and bounded, and size evidence rejects updates cheaply.
fn artwork_verified(entry:&Value,path:&Path)->bool{
 let Some(hashes)=entry["sha256"].as_array().filter(|h|!h.is_empty()) else{return false};
 if reject_link(path).is_err(){return false}
 let Ok(mut f)=fs::File::open(path)else{return false};
 let Ok(before)=f.metadata()else{return false};
 if !before.is_file()||before.len()==0||before.len()>256*1024*1024{return false}
 if let Some(evidence)=entry["identity"]["evidence"].as_array().filter(|e|!e.is_empty()){
  if !evidence.iter().any(|e|e["sizeBytes"].as_u64()==Some(before.len())){return false}
 }
 let mut sha=Sha256::new();let mut buf=[0u8;64*1024];let mut read=0u64;
 loop{match f.read(&mut buf){Ok(0)=>break,Ok(n)=>{read+=n as u64;if read>before.len(){return false}sha.update(&buf[..n]);},Err(_)=>return false}}
 let Ok(after)=f.metadata()else{return false};
 if read!=before.len()||after.len()!=before.len()||before.modified().ok()!=after.modified().ok(){return false}
 let digest=format!("{:x}",sha.finalize());
 hashes.iter().any(|h|h.as_str().is_some_and(|pin|pin.eq_ignore_ascii_case(&digest)))
}
fn artwork_history_rows()->Result<Vec<Value>,String>{
 let c=catalog()?;let mut rows=history_rows()?;
 for row in rows.iter_mut().take(12){
  let verified=row["exePath"].as_str().and_then(|path|c.entries.iter().find(|e|e["gameId"]==row["gameId"]).map(|e|artwork_verified(e,Path::new(path)))).unwrap_or(false);
  row["artworkVerified"]=json!(verified);
 }
 Ok(rows)
}
fn history_rows()->Result<Vec<Value>,String>{let c=catalog()?;Ok(history::recent().into_iter().filter_map(|mut r|{let name=Path::new(r["exePath"].as_str()?).file_name()?.to_str()?;let resolved=resolve_in(&c,name);if resolved["status"]!="matched"||resolved["gameId"]!=r["gameId"]{return None}r["displayName"]=resolved["displayName"].clone();Some(r)}).collect())}
pub(super) fn route(method:&str,path:&str,body:&[u8])->Option<(u16,Value)>{
 match (method,path){
  ("GET","/v1/ontology/history")=>Some(match artwork_history_rows(){Ok(games)=>(200,json!({"schemaVersion":1,"games":games})),Err(_)=>(503,json!({"error":"history-unavailable"}))}),
  ("POST","/v1/ontology/history/play")=>Some(if body.len()>256{(400,json!({"error":"request-bounds"}))}else{let id=serde_json::from_slice::<Value>(body).ok().and_then(|v|v["gameId"].as_str().map(str::to_owned));match (id,history_rows()){(Some(id),Ok(rows))=>match rows.iter().find(|r|r["gameId"]==id){Some(row)=>history::launch(row),None=>(404,json!({"error":"game-unavailable"}))},_=>(400,json!({"error":"invalid-game-id"}))}}),
  ("GET","/v1/ontology/status")=>Some(match active().and_then(|a|{let s=a.lock().map_err(|_|"catalog state poisoned")?;Ok((s.catalog.clone(),s.source))}){
   Ok((c,source))=>(200,json!({"schemaVersion":1,"catalogReady":true,"source":source,"catalogVersion":c.version,"gameCount":c.entries.len(),"knownExecutableNames":c.names.len(),"publicReachability":"unchecked","refreshImplemented":true})),
   Err(_)=>(503,json!({"catalogReady":false,"error":"invalid-bundled-catalog"}))
  }),
  ("POST","/v1/ontology/cache/update")=>Some(match active().and_then(|a|{let mut a=a.lock().map_err(|_|"catalog state poisoned")?;let changed=commit(&mut a,body)?;let update=if changed {foreground().lock().ok().and_then(|mut s|reconcile(&a.catalog,&mut s))}else{None};Ok((changed,a.catalog.version.clone(),update))}){
   Ok((changed,version,update))=>(200,json!({"applied":changed,"catalogVersion":version,"foregroundUpdate":update})),
   Err(_)=>(400,json!({"applied":false,"error":"catalog-rejected"}))
  }),
  ("POST","/v1/ontology/foreground/watch")=>Some(watch_foreground(body)),
  ("GET","/v1/ontology/foreground/icon")=>Some((200,foreground_icon())),
  ("GET","/v1/ontology/foreground")=>Some(match foreground().lock(){
   Ok(s)=>(200,snapshot(&s)),Err(_)=>(503,json!({"error":"state-unavailable"}))
  }),
  ("POST","/v1/ontology/resolve")=>Some(match (catalog(),serde_json::from_slice::<Value>(body)){
   (Ok(c),Ok(v))=>match v["executableName"].as_str(){Some(name)=>(200,resolve_in(&c,name)),None=>(400,json!({"error":"executableName required"}))},
   (Err(_),_)=>(503,json!({"error":"catalog-unavailable"})),_=>(400,json!({"error":"invalid-json"}))
  }),
  (_,p) if p.starts_with("/v1/ontology/")=>Some((404,json!({"error":"not-found"}))),
  _=>None
 }
}
#[cfg(test)]mod tests{
 #[test]fn artwork_requires_exact_pinned_bytes(){
  let dir=std::env::temp_dir().join(format!("next-artwork-{}",std::process::id()));let _=fs::create_dir(&dir);let file=dir.join("fixture.exe");
  fs::write(&file,b"fixture").unwrap();let digest=format!("{:x}",Sha256::digest(b"fixture"));
  let pinned=json!({"sha256":[digest],"identity":{"evidence":[{"sizeBytes":7}]}});
  assert!(artwork_verified(&pinned,&file));assert!(!artwork_verified(&json!({"sha256":[]}),&file));
  fs::write(&file,b"changed").unwrap();assert!(!artwork_verified(&pinned,&file));
  fs::write(&file,b"fixture-updated").unwrap();assert!(!artwork_verified(&pinned,&file));let _=fs::remove_file(&file);let _=fs::remove_dir(&dir);
 }
 use super::*;
 #[test]fn seed(){let c=catalog().unwrap();assert_eq!(c.version,"1.2.10");assert_eq!(c.entries.len(),23);assert_eq!(c.names.len(),26);}
 #[test]fn tamper(){let mut b=SEED.to_vec();b[10]^=1;assert!(parse_catalog(&b,MANIFEST).is_err());}
 #[test]fn offline_resolve(){let c=catalog().unwrap();let v=resolve_in(&c,"IDENTITYV.EXE");assert_eq!(v["gameId"],"netease.identity-v");assert_eq!(v["identityVerified"],false);assert_eq!(v["attachmentAuthorized"],false);}
 #[test]fn unknown(){let c=catalog().unwrap();assert_eq!(resolve_in(&c,"unknown.exe")["status"],"unknown");assert_eq!(resolve_in(&c,"C:\\Fake\\dwrg.exe")["reason"],"invalid-executable-name");}
 #[test]fn local_routes(){assert_eq!(route("GET","/v1/ontology/status",b"").unwrap().1["gameCount"],23);assert_eq!(route("POST","/v1/ontology/resolve",br#"{"executableName":"dwrg.exe"}"#).unwrap().1["gameId"],"netease.identity-v");assert_eq!(route("POST","/v1/ontology/resolve",b"no").unwrap().0,400);}
 #[test]fn atomic_update_and_offline_reopen(){
  let dir=std::env::temp_dir().join(format!("next-ontology-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  fs::create_dir(&dir).unwrap();let path=dir.join("catalog.json");let mut a=initial(Some(path.clone())).unwrap();
  let mut doc:Value=serde_json::from_slice(SEED).unwrap();doc["catalogVersion"]=json!("1.2.11");
  let text=doc.to_string();let mut m:Value=serde_json::from_slice(MANIFEST).unwrap();m["catalogVersion"]=json!("1.2.11");m["downloadUrl"]=json!("https://nv-ontology.pages.dev/api/v1/catalog/download/1.2.11");m["sizeBytes"]=json!(text.len());m["sha256"]=json!(format!("{:x}",Sha256::digest(text.as_bytes())));
  let body=serde_json::to_vec(&json!({"manifest":m,"catalog":text})).unwrap();
  assert!(commit(&mut a,&body).unwrap());assert_eq!(load_cache(&path).unwrap().version,"1.2.11");assert_eq!(initial(Some(path.clone())).unwrap().catalog.version,"1.2.11");assert!(!commit(&mut a,&body).unwrap());assert!(commit(&mut a,b"garbage").is_err());assert_eq!(load_cache(&path).unwrap().version,"1.2.11");fs::remove_file(path).unwrap();fs::remove_dir(dir).unwrap();
 }
 #[test]fn foreground_watch_wakes_on_generation_change() {
  let _=record_foreground(None);let known=foreground().lock().unwrap().generation;
  let body=serde_json::to_vec(&json!({"knownGeneration":known})).unwrap();
  let th=std::thread::spawn(move||watch_foreground(&body));
  let deadline=std::time::Instant::now()+std::time::Duration::from_secs(2); while !WATCH_WAITING.load(Ordering::Acquire) && !th.is_finished() && std::time::Instant::now()<deadline {std::thread::sleep(std::time::Duration::from_millis(2));}
  assert!(WATCH_WAITING.load(Ordering::Acquire));
  assert_eq!(watch_foreground(&serde_json::to_vec(&json!({"knownGeneration":known})).unwrap()).0,409);
  let changed=record_foreground(Some((43,6,"C:\\Test\\dwrg.exe"))).unwrap();
  let (status,reply)=th.join().unwrap();assert_eq!(status,200);assert_eq!(reply["generation"],changed["generation"]);assert_eq!(reply["foregroundGame"]["pid"],43);assert_eq!(reply["hookReady"],false);
  assert_eq!(watch_foreground(b"bad").0,400);let _=record_foreground(None);
 }
 #[test]fn foreground_events(){let _=record_foreground(None);let a=record_foreground(Some((42,5,"C:\\Test\\dwrg.exe"))).unwrap();assert_eq!(a["foregroundGame"]["pid"],42);assert!(record_foreground(Some((42,5,"C:\\Test\\dwrg.exe"))).is_none());let b=record_foreground(None).unwrap();assert!(b["foregroundGame"].is_null());assert_ne!(a["generation"],b["generation"]);}
}
