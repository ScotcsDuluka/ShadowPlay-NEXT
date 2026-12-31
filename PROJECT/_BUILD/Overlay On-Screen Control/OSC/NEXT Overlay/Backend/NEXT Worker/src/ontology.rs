//! An event-driven, read-only Catalog version check. Container User retains ownership.
#[path="gpu_http.rs"]mod local_http;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{io,net::SocketAddr,sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant}};
const PATH:&str="/api/v1/catalog/manifest";
pub(super) const INTERNAL_PREFIX:&str="/v1/internal/ontology/";
type Fetch= dyn Fn()->(Option<Value>,io::Result<Value>)+Send+Sync;
type Apply=dyn Fn(&Value)->Result<Value,String>+Send+Sync;
#[derive(Clone)]pub(super) struct Worker(Arc<Inner>);
struct Inner { state:Mutex<Value>,busy:AtomicBool,last:Mutex<Option<Instant>>,fetch:Arc<Fetch>,apply:Option<Arc<Apply>>}
fn version(s:&str)->Option<[u32;3]> {
 let parts=s.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>,_>>().ok()?;
 parts.try_into().ok()
}
fn checked(local:Option<Value>,remote:io::Result<Value>)->Value{
 let local_version=local.as_ref().and_then(|x|x["catalogVersion"].as_str()).filter(|v|version(v).is_some());
 let local_ready=local.as_ref().is_some_and(|x|x["catalogReady"]==true)&&local_version.is_some();
 let mut state=json!({"localAvailable":local_ready,"localVersion":local_version,"publicStatus":"unavailable","publicVersion":null,"updateAvailable":null,"updateApplied":false});
 let Ok(r)=remote else{return state};
 let Some(v)=r["catalogVersion"].as_str().filter(|s|version(s).is_some()) else{state["publicStatus"]=json!("invalid");return state};
 let hash=r["sha256"].as_str().unwrap_or("");
 if r["component"]!="ApplicationOntology"||r["artifactType"]!="catalog-json"||r["sizeBytes"].as_u64().is_none_or(|n|n==0||n>4*1024*1024)
 ||r["gameCount"].as_u64().is_none_or(|n|n==0||n>10000)||hash.len()!=64||!hash.bytes().all(|b|b.is_ascii_hexdigit())
 ||r["downloadUrl"].as_str()!=Some(format!("https://nv-ontology.pages.dev/api/v1/catalog/download/{v}").as_str()){
  state["publicStatus"]=json!("invalid");return state
 }
 state["publicStatus"]=json!("ready");state["publicVersion"]=json!(v);
 if let Some(l)=local_version {state["updateAvailable"]=json!(version(v)>version(l));state["rollbackRejected"]=json!(version(v)<version(l));}
 state
}
fn fetch()->(Option<Value>,io::Result<Value>){
 let local=local_http::request_upstream("127.0.0.1:59012".parse::<SocketAddr>().unwrap(),"GET","/v1/ontology/status",&[])
 .ok().and_then(|x|local_http::response(&x)).filter(|(s,_)|*s==200).map(|(_,v)|v);
 let public=super::remote_overlay::fetch_ontology_manifest(PATH).and_then(|bytes|serde_json::from_slice(&bytes).map_err(io::Error::other));
 (local,public)
}
fn envelope(manifest:&Value,bytes:Vec<u8>)->Result<Vec<u8>,String>{
 if bytes.is_empty()||bytes.len()>128*1024||manifest["sizeBytes"].as_u64()!=Some(bytes.len()as u64)||manifest["sha256"].as_str()!=Some(format!("{:x}",Sha256::digest(&bytes)).as_str()){return Err("catalog integrity mismatch".into())}
 let text=String::from_utf8(bytes).map_err(|_|"catalog encoding")?;
 let doc:Value=serde_json::from_str(&text).map_err(|_|"catalog JSON")?;
 if doc["catalogVersion"]!=manifest["catalogVersion"]||doc["entries"].as_array().map(|a|a.len()as u64)!=manifest["gameCount"].as_u64(){return Err("catalog schema mismatch".into())}
 let out=serde_json::to_vec(&json!({"manifest":manifest,"catalog":text})).map_err(|_|"envelope encoding")?;
 if out.len()>240*1024{return Err("catalog local transfer limit".into())}Ok(out)
}
fn download_and_apply(m:&Value)->Result<Value,String>{
 let version=m["catalogVersion"].as_str().ok_or("catalog version")?;
 let bytes=super::remote_overlay::fetch_ontology_catalog(version).map_err(|_|"catalog download unavailable")?;
 let body=envelope(m,bytes)?;
 let reply=local_http::request_upstream("127.0.0.1:59012".parse::<SocketAddr>().unwrap(),"POST","/v1/ontology/cache/update",&body).map_err(|_|"Container unavailable")?;
 let (status,value)=local_http::response(&reply).ok_or("invalid Container response")?;
 if status!=200||value["catalogVersion"]!=version||value["applied"].as_bool().is_none(){return Err("Container rejected catalog".into())}
 Ok(value)
}
impl Worker {
 pub(super) fn new()->Self{
  #[cfg(not(test))]{let w=Self::with_apply(fetch,Some(Arc::new(download_and_apply)));w.refresh();w}
  #[cfg(test)]{Self::with_fetch(||(None,Err(io::Error::other("test offline"))))}
 }
 fn with_fetch(f:impl Fn()->(Option<Value>,io::Result<Value>)+Send+Sync+'static)->Self {
  Self::with_apply(f,None)
 }
 fn with_apply(f:impl Fn()->(Option<Value>,io::Result<Value>)+Send+Sync+'static,apply:Option<Arc<Apply>>)->Self {
  Self(Arc::new(Inner{state:Mutex::new(json!({"localAvailable":false,"publicStatus":"unchecked","updateAvailable":null,"updateApplied":false})),busy:AtomicBool::new(false),last:Mutex::new(None),fetch:Arc::new(f),apply}))
 }
 pub(super) fn status(&self)->Value{
  let mut v=self.0.state.lock().unwrap_or_else(|e|e.into_inner()).clone();v["checking"]=json!(self.0.busy.load(Ordering::Acquire));v
 }
 pub(super) fn refresh(&self)->bool{
  let mut last=self.0.last.lock().unwrap_or_else(|e|e.into_inner());
  let cooldown=if self.status()["publicStatus"]=="ready" && self.status()["localAvailable"]==true && self.status()["updateError"].is_null(){1800}else{60};
  if last.is_some_and(|t|t.elapsed()<Duration::from_secs(cooldown))||self.0.busy.swap(true,Ordering::AcqRel){return false}
  *last=Some(Instant::now());drop(last);
  let inner=self.0.clone();
  if thread::Builder::new().name("NEXT Worker / Application Ontology".into()).spawn(move||{
      let (local,remote)=(inner.fetch)();
   let candidate=remote.as_ref().ok().cloned();
   let mut result=checked(local,remote);
   if result["updateAvailable"]==true {
    if let (Some(manifest),Some(apply))=(candidate,inner.apply.as_ref()){
     match apply(&manifest){
      Ok(receipt)=>{result["updateApplied"]=receipt["applied"].clone();result["localVersion"]=receipt["catalogVersion"].clone();result["updateAvailable"]=json!(false);}
      Err(error)=>{result["updateError"]=json!(error);}
     }
    }
   }
   *inner.state.lock().unwrap_or_else(|e|e.into_inner())=result;inner.busy.store(false,Ordering::Release);
  }).is_err(){self.0.busy.store(false,Ordering::Release);return false}
  true
 }
 pub(super) fn handle(&self,method:&str,path:&str,body:&[u8])->(u16,Value){
  match(method,path){
   ("GET","/v1/internal/ontology/status")=>(200,self.status()),
   ("POST","/v1/internal/ontology/check") if body==b"{}"||body.is_empty()=>{let started=self.refresh();(202,json!({"started":started,"status":self.status()}))},
   _=>(404,json!({"error":"not_found"}))
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn manifest(v:&str)->Value{json!({"component":"ApplicationOntology","artifactType":"catalog-json","catalogVersion":v,"sizeBytes":500,"gameCount":1,"sha256":"a".repeat(64),"downloadUrl":format!("https://nv-ontology.pages.dev/api/v1/catalog/download/{v}")})}
 fn local(v:&str)->Value{json!({"catalogReady":true,"catalogVersion":v})}
 #[test]fn current(){assert_eq!(checked(Some(local("1.2.10")),Ok(manifest("1.2.10")))["updateAvailable"],false)}
 #[test]fn newer_and_rollback(){assert_eq!(checked(Some(local("1.2.10")),Ok(manifest("1.3.0")))["updateAvailable"],true);assert_eq!(checked(Some(local("1.2.10")),Ok(manifest("1.2.9")))["rollbackRejected"],true)}
 #[test]fn offline_keeps_local(){let v=checked(Some(local("1.2.10")),Err(io::Error::other("offline")));assert_eq!(v["localAvailable"],true);assert_eq!(v["publicStatus"],"unavailable");assert!(v["updateAvailable"].is_null())}
 #[test]fn unsafe_url(){let mut m=manifest("1.2.10");m["downloadUrl"]=json!("https://example.com/a");assert_eq!(checked(Some(local("1.2.10")),Ok(m))["publicStatus"],"invalid")}
 #[test]fn absent_container(){let v=checked(None,Ok(manifest("1.2.10")));assert_eq!(v["publicStatus"],"ready");assert!(v["updateAvailable"].is_null())}
 #[test]fn verified_download_envelope(){
  let bytes=br#"{"catalogVersion":"1.2.11","entries":[{}]}"#.to_vec();let mut m=manifest("1.2.11");m["sizeBytes"]=json!(bytes.len());m["sha256"]=json!(format!("{:x}",Sha256::digest(&bytes)));
  assert!(envelope(&m,bytes.clone()).is_ok());let mut corrupt=bytes;corrupt[0]^=1;assert!(envelope(&m,corrupt).is_err());
 }
 #[test]fn single_flight(){let w=Worker::with_fetch(||(Some(local("1.2.10")),Ok(manifest("1.2.10"))));assert!(w.refresh());assert!(!w.refresh());for _ in 0..100{if w.status()["checking"]==false{break}thread::sleep(Duration::from_millis(2));}assert_eq!(w.status()["publicVersion"],"1.2.10");}
 #[test]#[ignore]fn live_public(){let bytes=super::super::remote_overlay::fetch_ontology_manifest(PATH).unwrap();let r=serde_json::from_slice(&bytes).unwrap();let r:Value=r;let payload=super::super::remote_overlay::fetch_ontology_catalog(r["catalogVersion"].as_str().unwrap()).unwrap();assert!(envelope(&r,payload).is_ok());let v=checked(Some(local("1.2.10")),Ok(r));assert_eq!(v["publicStatus"],"ready");println!("{}",v);}
}
