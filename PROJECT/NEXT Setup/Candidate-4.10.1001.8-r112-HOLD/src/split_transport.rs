//! RC097 transport adapter: immutable component pins, V2 role URLs, offline wrapper, same elevation contract.
use super::*;
use std::io::{Read,Write,Seek,SeekFrom};
use sha2::{Digest,Sha256};
use sevenz_rust2::{ArchiveReader,Password,Error};
use next_rust_setup::split_release::{TransportPin,EMBEDDED_PROFILE,PROFILE_SHA,transport_pins};
pub(super) fn enabled()->bool{option_env!("NEXT_SETUP_SPLIT_097")==Some("1")}
pub(super) fn mode(p:&Pin)->&'static str{if p.channel=="GLOBAL"{"launcher"}else{"cbttest"}}
fn role_ids(pins:&[TransportPin],body:&[u8])->R<Vec<String>>{
 let v:serde_json::Value=serde_json::from_slice(body)?;let s=&v["release_set"];
 if v["schema_version"]!=2||s["revision"]!="100"||s["sha256"]!=PROFILE_SHA||s["version"]!="4.10.1001.1"{return Err(err("Global RC100 release set has not been published"))}
 let l=&v["launcher"];if l["server_status"]!="online"||l["maintenance"]!=false||l["version"]!="4.10.1001.1"{return Err(err("Launcher unavailable"))}if pins.iter().any(|p|p.role=="build"){let b=&v["channels"]["cbt_test"];if b["server_status"]!="online"||b["maintenance"]!=false||b["version"]!="4.10.1001.1"{return Err(err("CBTTEST unavailable"))}}let mut out=vec![];for p in pins{let r=&s["roles"][&p.role];if r["sha256"].as_str()!=Some(p.sha.as_str())||r["size_bytes"].as_u64()!=Some(p.size){return Err(err(&format!("{}: release role identity differs",p.role)))}let id=r["download_url"].as_str().and_then(crate::package_flow::drive_id).ok_or_else(||err(&format!("{}: package URL not published",p.role)))?;out.push(id.to_owned());}Ok(out)
}
pub(super) fn ready(p:&Pin,reuse:bool)->R<()>{let pins=transport_pins(mode(p),reuse)?;if full_source()?.is_some(){return Ok(())}role_ids(&pins,&crate::package_flow::fetch_feed()?).map(|_|())}
fn outer(source:&Path,dir:&Path,required:&[TransportPin],control:&InstallControl,progress:&mut impl FnMut(u64,u64))->R<()>{
 let (sha,size,_)=full_pin().ok_or_else(||err("missing split Full pin"))?;
 no_links(source)?;let mut f=OpenOptions::new().read(true).share_mode(1).open(source)?;
 if f.metadata()?.len()!=size{return Err(err("Full size mismatch"))}let mut h=Sha256::new();io::copy(&mut f,&mut h)?;if !format!("{:x}",h.finalize()).eq_ignore_ascii_case(sha){return Err(err("Full SHA mismatch"))}
 f.seek(SeekFrom::Start(0))?;let mut r=ArchiveReader::new_with_memory_limit(f,Password::empty(),512*1024)?;r.set_thread_count(1);
 let all=transport_pins("cbttest",false)?;let count=r.archive().files.len();if !(4..=5).contains(&count){return Err(err("unexpected Full members"))}
 let mut seen=std::collections::BTreeSet::new();
 for e in &r.archive().files{if e.is_anti_item||e.windows_attributes&0x400!=0||((e.windows_attributes>>16)&0o170000)==0o120000||!seen.insert(e.name.clone()){return Err(err("unsafe Full member"))}
 if (e.name=="packages"&&e.is_directory)||(e.name=="release-set.json"&&!e.is_directory&&e.size==EMBEDDED_PROFILE.len()as u64){continue}
 if !all.iter().any(|p|e.name==format!("packages/{}",p.filename)&&!e.is_directory&&e.size==p.size){return Err(err("unexpected Full role"))}
 }
 if !seen.contains("release-set.json")||!all.iter().all(|p|seen.contains(&format!("packages/{}",p.filename))){return Err(err("Full role missing"))}
 if r.read_file("release-set.json")?!=EMBEDDED_PROFILE{return Err(err("Full transport profile mismatch"))}
 let total=required.iter().map(|p|p.size).sum::<u64>();let mut n=0u64;let mut completed=std::collections::BTreeSet::new();
 r.for_each_entries(|e,input|{if control.cancelled(){return Err(Error::Other("cancelled".into()))}
 let Some(pin)=required.iter().find(|p|e.name==format!("packages/{}",p.filename))else{return Ok(true)};
 let mut out=OpenOptions::new().create_new(true).write(true).share_mode(0).open(dir.join(&pin.filename))?;
 let mut h=Sha256::new();let mut cur=0u64;let mut b=[0u8;65536];loop{if control.cancelled(){return Err(Error::Other("cancelled".into()))}let k=input.read(&mut b)?;if k==0{break}cur+=k as u64;if cur>pin.size{return Err(Error::Other("oversized role".into()))}h.update(&b[..k]);out.write_all(&b[..k])?;n+=k as u64;progress(n,total);}
 out.sync_all()?;if cur!=pin.size||format!("{:x}",h.finalize())!=pin.sha{return Err(Error::Other("Full role SHA mismatch".into()))}completed.insert(pin.role.clone());Ok(true)
 }).map_err(|e|if control.cancelled(){cancelled()}else{Box::new(e)})?;
 if completed.len()!=required.len(){return Err(err("Full extraction incomplete"))}Ok(())
}
fn temp()->R<PathBuf>{let t=std::env::temp_dir();no_links(&t)?;let d=t.join(format!("NEXT-Split097-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()));fs::create_dir(&d)?;Ok(d)}
 // Cache is scoped to this live installer session, not a trusted installation.
 // Every reused role is rehashed here and again in the elevated worker.
 fn online_cache()->R<PathBuf>{
  static CACHE:std::sync::OnceLock<PathBuf>=std::sync::OnceLock::new();
  if let Some(d)=CACHE.get(){no_links(d)?;if !d.is_dir(){return Err(err("Retry cache unavailable; reopen Setup"))}return Ok(d.clone())}
  let d=temp()?;CACHE.set(d.clone()).map_err(|_|err("Retry cache already initialized"))?;Ok(d)
 }
 fn cache_role(path:&Path,pin:&TransportPin)->R<bool>{
  no_links(path)?;
  match fs::metadata(path){
   Ok(m)=>{if !m.is_file(){return Err(err("Retry cache is not a regular file"))}
    if m.len()==pin.size&&next_rust_setup::digest_file(path)?==pin.sha{return Ok(true)}
    fs::remove_file(path)?;Ok(false)},
   Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e.into())
  }
 }
 fn cleanup(d:&Path,pins:&[TransportPin])->bool{let mut fail=false;for p in pins.iter().map(|p|d.join(&p.filename)).chain(std::iter::once(d.join("release-set.json"))){match fs::remove_file(p){Ok(())=>{},Err(e)if e.kind()==io::ErrorKind::NotFound=>{},Err(_)=>fail=true}}if fs::remove_dir(d).is_err(){fail=true}fail}
pub(super) fn verify_full()->R<()>{let p=pin().ok_or_else(||err("missing pinned content"))?;let source=full_source()?.ok_or_else(||err("missing RC097 Full Package"))?;let pins=transport_pins(mode(&p),false)?;let d=temp()?;let result=outer(&source,&d,&pins,&InstallControl::default(),&mut |_,_|{});cleanup(&d,&pins);result}
pub(super) fn install(control:&InstallControl,mut progress:impl FnMut(u64,u64),mut sealing:impl FnMut(&str))->R<(bool,Option<String>)>{
 let p=pin().ok_or_else(||err("missing content pin"))?;let (root,mode_target)=target()?;prior_runtime_closed(&root,windows_preflight::query_service()?.as_ref())?;if !matches!(mode_target,TargetMode::Fresh|TargetMode::Global|TargetMode::SealedRepair){return Err(err("RC097 transport does not support this migration"))}
 #[cfg(feature="sealed-build-identity")]
 if mode_target==TargetMode::SealedRepair&&p.channel=="GLOBAL"&&exact_global_repair(&root,&p).is_ok(){
  if control.cancelled()||!control.seal(){return Err(cancelled())}
  sealing("Verified existing Launcher and Runtime. Repairing Windows Service without downloading or replacing files.");
  let deferred=elevate(Path::new(GLOBAL_REPAIR_MARKER),mode_target,&mut sealing)?;
  return Ok((deferred,create_user_shortcuts(&root).err().map(|e|e.to_string())))
 }
 let pins=transport_pins(mode(&p),mode_target==TargetMode::Global)?;let source=full_source()?;let online=source.is_none();let d=if online{online_cache()?}else{temp()?};let profile=d.join("release-set.json");
 let result=(||->R<()>{no_links(&profile)?;if profile.exists(){if fs::metadata(&profile)?.len()!=EMBEDDED_PROFILE.len()as u64||fs::read(&profile)?!=EMBEDDED_PROFILE{return Err(err("Retry cache profile mismatch"))}}else{let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&profile)?;f.write_all(EMBEDDED_PROFILE)?;f.sync_all()?;drop(f);}
 if let Some(source)=source.as_ref(){outer(source,&d,&pins,control,&mut progress)?}else{let ids=role_ids(&pins,&crate::package_flow::fetch_feed()?)?;let total=pins.iter().map(|p|p.size).sum::<u64>();let mut received=0u64;for (pin,id) in pins.iter().zip(ids){if control.cancelled(){return Err(cancelled())}if cache_role(&d.join(&pin.filename),pin)?{received+=pin.size;progress(received,total);super::super::log(&format!("Reusing verified {}",pin.role));continue}super::super::log(&format!("Downloading {} ({} bytes)",pin.role,pin.size));package_download::download_7z_cancellable(&id,pin.size,&pin.sha,&d.join(&pin.filename),|n,_|progress(received+n,total),||control.cancelled()).map_err(|e|{if control.cancelled(){cancelled()}else{err(&format!("{} download failed: {}",pin.role,e))}})?;received+=pin.size;}}
 if control.cancelled()||target()? != (root.clone(),mode_target)||!control.seal(){return Err(cancelled())}Ok(())})();
 if let Err(e)=result{if !online||control.cancelled(){cleanup(&d,&pins);}return Err(e)}
 sealing("Verifying Launcher and Runtime and starting installation.");let deferred=match elevate(&profile,mode_target,&mut sealing){Ok(x)=>x,Err(e)=>{if !online{cleanup(&d,&pins);}return Err(e)}};
 let mut warning=create_user_shortcuts(&root).err().map(|e|e.to_string());if cleanup(&d,&pins){warning=Some("Installation verified; temporary cleanup incomplete.".into())}Ok((deferred,warning))
}
pub(super) fn worker_profile(path:&Path,p:&Pin,target_mode:TargetMode)->R<(PathBuf,PathBuf)>{
 if path.file_name().and_then(|v|v.to_str())!=Some("release-set.json")||next_rust_setup::digest_file(path)?!=PROFILE_SHA{return Err(err("split profile pin mismatch"))}
 let dir=path.parent().ok_or_else(||err("missing split transport directory"))?.to_owned();
 let pins=transport_pins(mode(p),target_mode==TargetMode::Global)?;
 for pin in &pins{let f=dir.join(&pin.filename);no_links(&f)?;if fs::metadata(&f)?.len()!=pin.size||next_rust_setup::digest_file(&f)?!=pin.sha{return Err(err(&format!("{}: split transport changed",pin.role)))}}
 let selected=pins.iter().find(|r|r.role==if p.channel=="GLOBAL"{"launcher"}else{"build"}).ok_or_else(||err("selected role missing"))?;
 Ok((dir.clone(),dir.join(&selected.filename)))
}