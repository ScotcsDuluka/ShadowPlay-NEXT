//! Full-image transaction. The caller must authenticate the release digest and
//! hold a protected, same-volume destination parent before invoking this module.
//! These functions do not elevate, stop processes, create services or launch any
//! package executable; the caller must arrange that separately.
use super::{R,fail,no_links,walk,file_matches,valid_hash,Entry,Manifest,validate};
use crate::package7z::read_next_package;
use serde::{Deserialize,Serialize};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},path::{Path,PathBuf},collections::BTreeSet};
use std::os::windows::fs::OpenOptionsExt;
const OWNER:&str=".next-setup-owner";
const OWNER_TEXT:&str="Duluka Studios ShadowPlay NEXT Setup v1";
const RECORD:&str=".next-image-install.json";
const LOCK:&str=".next-image-install.lock";
const JOURNAL:&str="transaction.log";
const REQUIRED:&[&str]=&["Launcher.exe","NEXT Container/NEXT Container.exe","NEXT Container/NEXT Container User.exe","NEXT Container/NEXT Setup Provisioner.exe","ROOT_Package"];

#[derive(Debug,Serialize,Deserialize,Clone)]
#[serde(deny_unknown_fields)]
struct Installed {schema:u32, channel:String, archive_sha256:String, manifest:Manifest}
#[derive(Debug,Serialize)]
pub struct ImageReport {pub channel:String,pub release:String,pub files:usize,pub bytes:u64,pub unchanged:usize,pub changed:usize,pub backup:Option<PathBuf>,pub transaction:PathBuf}

fn version(s:&str)->R<[u32;4]>{
 let parts=s.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>,_>>()?;
 parts.try_into().map_err(|_|fail("invalid release version"))
}
fn equal(a:&str,b:&str)->bool{a.eq_ignore_ascii_case(b)}
fn reserved(s:&str)->bool{s.split('/').any(|part|[OWNER,RECORD,LOCK,".next-rust-install.json"].iter().any(|q|equal(part,q)))}
fn write_new(p:&Path,bytes:&[u8])->R<()>{
 no_links(p)?;let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(p)?;
 f.write_all(bytes)?;f.sync_all()?;Ok(())
}
fn bounded_read(p:&Path,cap:u64)->R<Vec<u8>>{no_links(p)?;let mut f=File::open(p)?.take(cap+1);let mut b=Vec::new();f.read_to_end(&mut b)?;if b.len() as u64>cap{return Err(fail("installed record exceeds limit"))}Ok(b)}
fn entry_inventory(root:&Path)->R<Vec<Entry>>{
 let mut list=Vec::new();walk(root,root,&mut list)?;list.sort_by(|a,b|a.path.cmp(&b.path));Ok(list)
}
fn names(root:&Path,at:&Path,out:&mut Vec<String>)->R<()>{
 no_links(at)?;for entry in fs::read_dir(at)?{let p=entry?.path();no_links(&p)?;let m=fs::metadata(&p)?;if m.is_dir(){names(root,&p,out)?}else if m.is_file(){let rel=p.strip_prefix(root)?.to_str().ok_or_else(||fail("non-Unicode image path"))?.replace('\\',"/");super::norm(&rel)?;out.push(rel)}else{return Err(fail("unsupported image path"))}}Ok(())
}
fn image_names(root:&Path)->R<Vec<String>>{let mut n=Vec::new();names(root,root,&mut n)?;Ok(n)}
fn previous(root:&Path)->R<Option<Installed>>{
 no_links(root)?;
 if !root.exists(){return Ok(None)}
 if !root.is_dir(){return Err(fail("installation path is not a directory"))}
 if fs::read_dir(root)?.next().is_none(){return Ok(None)}
 let owner=root.join(OWNER);let record=root.join(RECORD);
 if bounded_read(&owner,512).ok().as_deref()!=Some(OWNER_TEXT.as_bytes()){return Err(fail("existing target ownership unverified"))}
 let prior:Installed=serde_json::from_slice(&bounded_read(&record,16*1024*1024)?)?;
 if prior.schema!=1||!valid_hash(&prior.archive_sha256)||version(&prior.manifest.release).is_err(){return Err(fail("invalid installed image record"))}
 validate(&prior.manifest)?;
 let known:BTreeSet<String>=prior.manifest.entries.iter().map(|e|e.path.to_lowercase()).collect();
 for entry in image_names(root)?{
   if equal(&entry,OWNER)||equal(&entry,RECORD){continue}
   if !known.contains(&entry.to_lowercase()){return Err(fail("foreign file in existing install; refusing replacement"))}
 }
 Ok(Some(prior))
}
fn verify_image(root:&Path,record:&Installed)->R<()>{
 for e in &record.manifest.entries{if !file_matches(root,e)?{return Err(fail("image file hash mismatch"))}}
 let inventory=image_names(root)?;
 let known:BTreeSet<String>=record.manifest.entries.iter().map(|e|e.path.to_lowercase()).collect();
 for e in inventory {if !equal(&e,OWNER)&&!equal(&e,RECORD)&&!known.contains(&e.to_lowercase()){return Err(fail("unexpected file in installed image"))}}
 if bounded_read(&root.join(OWNER),512)?!=OWNER_TEXT.as_bytes(){return Err(fail("invalid ownership marker"))}
 let written:Installed=serde_json::from_slice(&bounded_read(&root.join(RECORD),16*1024*1024)?)?;
 if written.archive_sha256!=record.archive_sha256||written.channel!=record.channel||serde_json::to_vec(&written.manifest)?!=serde_json::to_vec(&record.manifest)?{return Err(fail("installed record mismatch"))}
 Ok(())
}
fn log(f:&mut File,state:&str)->R<()>{writeln!(f,"{state}")?;f.sync_all()?;Ok(())}

// The callback is a read-only post-swap validation; do not perform system
// mutations in it. If services are added, restore their prior configuration and
// quiesce them before invoking file rollback. The transaction directory retains
// journal and backup on failure, making interrupted work visible and blocking a
// second installer via the sibling lock.
pub fn install_image<F>(archive:&Path,digest:&str,channel:&str,release:&str,root:&Path,postcheck:F)->R<ImageReport> where F:FnOnce(&Path)->R<()>{install_image_checked(archive,digest,channel,release,root,|_|Ok(()),postcheck)}
pub fn install_image_checked<P,F>(archive:&Path,digest:&str,channel:&str,release:&str,root:&Path,precheck:P,postcheck:F)->R<ImageReport>
where P:FnOnce(&Path)->R<()>, F:FnOnce(&Path)->R<()> {
 if !root.is_absolute()||root.file_name().is_none()||!valid_hash(digest){return Err(fail("invalid install destination or trusted digest"))}
 no_links(root)?;no_links(archive)?;
 let parent=root.parent().ok_or_else(||fail("missing install parent"))?.canonicalize()?;
 no_links(&parent)?;let root=parent.join(root.file_name().unwrap());
 let archive=archive.canonicalize()?;if archive.starts_with(&root){return Err(fail("archive must be outside target"))}
 let lock_path=parent.join(LOCK);no_links(&lock_path)?;
 let lock=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&lock_path)?;
 let setup_result=(||->R<(ImageReport,bool)>{
   let prior=previous(&root)?;
   let exists=root.exists();
   let txn=super::unique(&parent,"image-transaction")?;
   let mut journal=OpenOptions::new().create_new(true).append(true).open(txn.join(JOURNAL))?;
   log(&mut journal,"STAGING")?;
   let image=txn.join("image");let backup=txn.join("previous");
   let meta=read_next_package(&archive,digest,Some(&image))?;
   if !equal(&meta.build,channel)||meta.version!=release{return Err(fail("archive identity does not match release request"))}
   if let Some(old)=&prior{
     if !equal(&old.channel,channel){return Err(fail("channel switch requires separate migration"))}
     if version(&meta.version)?<version(&old.manifest.release)?{return Err(fail("downgrade rejected"))}
     if version(&meta.version)?==version(&old.manifest.release)?&&!equal(&old.archive_sha256,digest){return Err(fail("same release has a different digest"))}
   }
   let entries=entry_inventory(&image)?;
   if entries.iter().any(|e|reserved(&e.path)){return Err(fail("reserved image path"))}
   let count=entries.len();let bytes=entries.iter().map(|e|e.size).sum();
   if count!=meta.image_files||bytes!=meta.image_bytes{return Err(fail("image inventory mismatch"))}
   for required in REQUIRED {if !entries.iter().any(|e|equal(&e.path,required)){return Err(fail("required product file absent"))}}
   if equal(channel,"GLOBAL"){
     const BASE_REQUIRED:&[&str]=&["NEXT Launcher/Launcher.dll","Runtime/CEF/libcef.dll","Runtime/CEF128/libcef.dll","NEXT Container/user_startup.ps1"];
     for r in BASE_REQUIRED{if !entries.iter().any(|e|equal(&e.path,r)){return Err(fail("required launcher base dependency absent"))}}
     for e in &entries{let p=e.path.to_ascii_lowercase();if !(p=="launcher.exe"||p=="root_package"||p.starts_with("next launcher/")||p.starts_with("runtime/cef/")||p.starts_with("runtime/cef128/")||["next container/next container.exe","next container/next container user.exe","next container/next setup provisioner.exe","next container/user_startup.ps1","next container/next container user bootstrap.exe","next container/startup_task_policy.ps1"].contains(&p.as_str())){return Err(fail("launcher base may not contain product-channel modules"))}}
   }
   let manifest=Manifest{schema_version:1,product:"ShadowPlay NEXT".to_owned(),release:meta.version.clone(),entries};
   validate(&manifest)?;
   let record=Installed{schema:1,channel:meta.build.clone(),archive_sha256:digest.to_ascii_lowercase(),manifest};
   let mut unchanged=0; if prior.is_some(){for e in &record.manifest.entries{if file_matches(&root,e)?{unchanged+=1}}}
   write_new(&image.join(OWNER),OWNER_TEXT.as_bytes())?;
   write_new(&image.join(RECORD),&serde_json::to_vec(&record)?)?;
   verify_image(&image,&record)?;precheck(&image)?;
   log(&mut journal,"PREPARED")?;
   // Recheck the root to detect changes by another process while staging.
   no_links(&root)?;
   if root.exists()!=exists||serde_json::to_vec(&previous(&root)?)?!=serde_json::to_vec(&prior)?{return Err(fail("install target changed while staging"))}
   if exists{log(&mut journal,"MOVING_PREVIOUS")?;fs::rename(&root,&backup)?;}
   let promotion=(||->R<()>{log(&mut journal,"PROMOTING")?;fs::rename(&image,&root)?;Ok(())})();
   if let Err(e)=promotion{
      if exists&&fs::rename(&backup,&root).is_err(){let _=log(&mut journal,"RECOVERY_REQUIRED");return Ok((ImageReport{channel:meta.build,release:meta.version,files:count,bytes,unchanged,changed:count-unchanged,backup:Some(backup),transaction:txn},false))}
      log(&mut journal,"ROLLED_BACK")?;return Err(e)
   }
   let result=(||->R<()>{log(&mut journal,"PROMOTED")?;verify_image(&root,&record)?;postcheck(&root)?;log(&mut journal,"VERIFIED")?;Ok(())})();
   if let Err(e)=result{
      let failed=txn.join("failed-image");
      if fs::rename(&root,&failed).is_err()||exists&&fs::rename(&backup,&root).is_err(){let _=log(&mut journal,"RECOVERY_REQUIRED");return Ok((ImageReport{channel:meta.build,release:meta.version,files:count,bytes,unchanged,changed:count-unchanged,backup:if exists{Some(backup)}else{None},transaction:txn},false))}
      log(&mut journal,"ROLLED_BACK")?;return Err(e)
   }
   Ok((ImageReport{channel:meta.build,release:meta.version,files:count,bytes,unchanged,changed:count-unchanged,backup:if exists{Some(backup)}else{None},transaction:txn},true))
 })();
 drop(lock);
 match setup_result {
   Ok((r,true))=>{fs::remove_file(&lock_path)?;Ok(r)}
   Ok((r,false))=>Err(io::Error::other(format!("Install recovery required; retain lock and journal at {}",r.transaction.display())).into()),
   Err(e)=>{ // only ordinary verified preflight errors or completed rollback reach here
      fs::remove_file(&lock_path)?;Err(e)
   }
 }
}
