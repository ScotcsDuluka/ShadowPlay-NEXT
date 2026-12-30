/* Local per-user Game Profile history. Only acknowledged foreground ontology
 * matches reach this module. No changes to capture, discovery or attachment. */
use serde_json::{json,Value};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},sync::{Mutex,OnceLock},time::{SystemTime,UNIX_EPOCH}};
const LIMIT:usize=40;
const MAX:usize=128*1024;
static HISTORY:OnceLock<Mutex<History>>=OnceLock::new();
#[derive(Default)]
struct History { path:Option<PathBuf>, rows:Vec<Value> }
fn now()->u64 {SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
fn local_exe(p:&str)->bool {
 let b=p.as_bytes();
 b.len()>7&&b.len()<=1024&&b[0].is_ascii_alphabetic()&&b[1]==b':'&&matches!(b[2],b'\\'|b'/')&&!p.chars().any(char::is_control)&&p.to_ascii_lowercase().ends_with(".exe")
}
fn row_valid(r:&Value)->bool {
 r["gameId"].as_str().is_some_and(|s|!s.is_empty()&&s.len()<=128)
 &&r["exePath"].as_str().is_some_and(local_exe)
 &&r["lastPlayedUtcMs"].as_u64().is_some_and(|n|n<=now())
}
fn load(path:&Path)->Vec<Value>{
 let Ok(file)=fs::File::open(path)else{return vec![]};
 let mut bytes=Vec::new();if file.take((MAX+1) as u64).read_to_end(&mut bytes).is_err()||bytes.len()>MAX{return vec![]}
 serde_json::from_slice::<Value>(&bytes).ok().and_then(|v|v["games"].as_array().cloned()).unwrap_or_default().into_iter().filter(row_valid).take(LIMIT).collect()
}
fn state()->&'static Mutex<History>{HISTORY.get_or_init(||Mutex::new(History::default()))}
pub(super) fn initialize(path:PathBuf){
 if let Ok(mut h)=state().lock(){if h.path.is_none(){h.rows=load(&path);h.path=Some(path)}}
}
fn update(rows:&mut Vec<Value>,game_id:&str,path:&str,stamp:u64){
 rows.retain(|r|r["gameId"]!=game_id);
 rows.insert(0,json!({"gameId":game_id,"exePath":path,"lastPlayedUtcMs":stamp}));
 rows.truncate(LIMIT);
}
fn persist(h:&History)->std::io::Result<()>{
 let Some(path)=h.path.as_ref()else{return Ok(())};
 let Some(parent)=path.parent()else{return Ok(())};
 super::reject_link(parent)?;super::reject_link(path)?;
 let payload=serde_json::to_vec(&json!({"schemaVersion":1,"games":h.rows})).map_err(std::io::Error::other)?;
 if payload.len()>MAX{return Err(std::io::Error::other("history bounds"))}
 let temp=parent.join(format!(".game-history-{}-{}.tmp",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()));
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
 let written=f.write_all(&payload).and_then(|_|f.sync_all());drop(f);
 let result=written.and_then(|_|fs::rename(&temp,path));
 if result.is_err(){let _=fs::remove_file(temp);} result
}
pub(super) fn observe(game_id:&str,exe_path:&str){
 if game_id.is_empty()||game_id.len()>128||!local_exe(exe_path)||!Path::new(exe_path).is_file(){return}
 if let Ok(mut h)=state().lock(){
  if h.path.is_none(){return}
  update(&mut h.rows,game_id,exe_path,now());let _=persist(&h);
 }
}
pub(super) fn recent()->Vec<Value>{state().lock().map(|h|h.rows.clone()).unwrap_or_default()}
pub(super) fn launch(row:&Value)->(u16,Value){
 let Some(path)=row["exePath"].as_str().filter(|p|local_exe(p))else{return (404,json!({"error":"game-unavailable"}))};
 let p=Path::new(path);
 if !p.is_file()||super::reject_link(p).is_err(){return (404,json!({"error":"game-unavailable"}))}
 let Some(parent)=p.parent()else{return (404,json!({"error":"game-unavailable"}))};
 // No arguments, shell, custom command, elevation or executable from caller.
 match std::process::Command::new(p).current_dir(parent).spawn(){
  Ok(_)=>(200,json!({"launched":true})),
  Err(_)=>(503,json!({"error":"launch-failed"}))
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn order_dedup_limit(){
  let mut rows=vec![];update(&mut rows,"first","C:\\Games\\one.exe",1);update(&mut rows,"second","C:\\Games\\two.exe",2);update(&mut rows,"first","C:\\Games\\one.exe",3);
  assert_eq!(rows.len(),2);assert_eq!(rows[0]["gameId"],"first");assert_eq!(rows[0]["lastPlayedUtcMs"],3);
  for n in 0..100 {update(&mut rows,&n.to_string(),"C:\\Games\\one.exe",n)}assert_eq!(rows.len(),LIMIT);
 }
 #[test]fn paths(){assert!(local_exe("C:\\Games\\one.EXE"));assert!(!local_exe("\\\\network\\one.exe"));assert!(!local_exe("cmd.exe"));assert!(!local_exe("C:\\x.exe\u{0}"));}
 #[test]fn persist_reopen(){let dir=std::env::temp_dir().join(format!("next-history-{}-{}",std::process::id(),now()));fs::create_dir(&dir).unwrap();let path=dir.join("history.json");let mut h=History{path:Some(path.clone()),rows:vec![]};update(&mut h.rows,"one","C:\\Games\\one.exe",now());persist(&h).unwrap();assert_eq!(load(&path)[0]["gameId"],"one");update(&mut h.rows,"two","C:\\Games\\two.exe",now());persist(&h).unwrap();assert_eq!(load(&path).len(),2);fs::remove_file(path).unwrap();fs::remove_dir(dir).unwrap();}
}