 //! Clean verified installation transaction for _Build. Deliberately separate
 //! from active 081 entrypoints until the signed-release authority is approved.
 use super::{R,fail,no_links,norm,file_matches,Entry};
 use super::{identity_writer as w,identity_descriptor as d};
 use serde_json::Value;
 use std::{collections::BTreeSet,fs::{self,OpenOptions},io::{self,Read,Write},os::windows::fs::OpenOptionsExt,path::{Path,PathBuf}};
 const OWNER:&str=".next-setup-owner";
 const BASE:&str=".next-image-install.json";
 const DISPLAY:&str="Runtime.version.json";
const BUILD:&str=".next-build-install.json";
 const OWNER_BYTES:&[u8]=b"Duluka Studios ShadowPlay NEXT Setup v1";
 const LOCK:&str=".next-image-install.lock";
 
/// Image promotion already committed; do not invoke pre-image-commit rollback.
/// The retained image lock is an explicit recovery blocker, not success.
#[derive(Debug)]
pub struct CommittedImageCleanupError { transaction:PathBuf, source:io::Error }
impl std::fmt::Display for CommittedImageCleanupError {
 fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
  write!(f,"Image committed but transaction lock cleanup failed; activation blocked, preserve {}: {}",self.transaction.display(),self.source)
 }
}
impl std::error::Error for CommittedImageCleanupError {
 fn source(&self)->Option<&(dyn std::error::Error+'static)>{Some(&self.source)}
}
fn finish_image_lock<T>(lock_path:&Path,result:R<T>,transaction:impl Fn(&T)->&Path)->R<T>{
 match fs::remove_file(lock_path) {
  Ok(())=>result,
  Err(source)=>match result {
   Ok(value)=>Err(CommittedImageCleanupError{transaction:transaction(&value).to_path_buf(),source}.into()),
   Err(cause)=>Err(fail(&format!("Transaction failed: {cause}; lock cleanup failed: {source}; recovery required"))),
  }
 }
}
const MAX:u64=16*1024*1024;
 // Immutable deployment authority, intentionally unconfigured in this prototype.
 const RELEASE_KEY:Option<&str>=option_env!("NEXT_RELEASE_DESCRIPTOR_PUBLIC_KEY_XY");
 pub struct Signed<'a>{pub raw:&'a[u8],pub sig:&'a[u8]}
 pub struct Archives<'a>{pub base:&'a Path,pub base_sha:&'a str,pub base_version:&'a str,pub build:Option<(&'a Path,&'a str,&'a str,&'a str)>}
  pub struct EmbeddedSigned{raw:Vec<u8>,sig:Vec<u8>,descriptor:d::Descriptor}
 impl EmbeddedSigned {
 pub fn signed(&self)->Signed<'_>{Signed{raw:&self.raw,sig:&self.sig}}
 pub fn check_pin(&self,channel:&str,version:&str,sha:&str)->R<()>{
 if self.descriptor.channel!=channel||self.descriptor.version!=version||self.descriptor.package_sha256!=sha.to_ascii_lowercase(){return Err(fail("detached release descriptor differs from immutable Setup pin"))}Ok(())
 }
 pub fn check_base(&self,base:&Self)->R<()>{
 if self.descriptor.kind!="build"||base.descriptor.kind!="global"||
 self.descriptor.base_sha256.as_deref()!=Some(base.descriptor.package_sha256.as_str())||
 self.descriptor.base_manifest_sha256.as_deref()!=Some(base.descriptor.manifest_sha256.as_str())||
 self.descriptor.runtime_sha256!=base.descriptor.runtime_sha256{return Err(fail("signed base/build descriptor binding mismatch"))}Ok(())
 }
 }
 pub fn embedded_descriptor(base:bool)->R<EmbeddedSigned>{
 use base64::{Engine,engine::general_purpose::URL_SAFE_NO_PAD};
 let key=RELEASE_KEY.ok_or_else(||fail("trusted release signer unconfigured"))?;
 let (r,s)=if base{(option_env!("NEXT_SETUP_BASE_DESCRIPTOR_B64"),option_env!("NEXT_SETUP_BASE_SIGNATURE_B64"))}else{(option_env!("NEXT_SETUP_RELEASE_DESCRIPTOR_B64"),option_env!("NEXT_SETUP_RELEASE_SIGNATURE_B64"))};
 let r=r.ok_or_else(||fail("detached release descriptor unconfigured"))?;let s=s.ok_or_else(||fail("detached release signature unconfigured"))?;
 let raw=URL_SAFE_NO_PAD.decode(r)?;let sig=URL_SAFE_NO_PAD.decode(s)?;
 if URL_SAFE_NO_PAD.encode(&raw)!=r||URL_SAFE_NO_PAD.encode(&sig)!=s{return Err(fail("noncanonical detached descriptor encoding"))}
 let descriptor=d::verify_detached(&raw,&sig,key)?;
 Ok(EmbeddedSigned{raw,sig,descriptor})
 }
#[derive(Debug)]pub struct Installed{pub transaction:PathBuf,pub backup:Option<PathBuf>,pub identity:w::Envelope}
 fn bounded(path:&Path,cap:u64)->R<Vec<u8>>{
 no_links(path)?;let mut f=OpenOptions::new().read(true).share_mode(1).open(path)?;
 if !f.metadata()?.is_file()||f.metadata()?.len()>cap{return Err(fail("unknown identity input exceeds limit"))}
 let mut v=Vec::new();f.take(cap+1).read_to_end(&mut v)?;if v.len()as u64>cap{return Err(fail("identity input changed size"))}Ok(v)
 }
 fn receipts(root:&Path)->R<(Value,Option<Value>)>{
 if bounded(&root.join(OWNER),512)?!=OWNER_BYTES{return Err(fail("unknown install owner"))}
 let base=serde_json::from_slice(&bounded(&root.join(BASE),MAX)?)?;
 let p=root.join(BUILD);let build=match fs::symlink_metadata(&p){Ok(_)=>Some(serde_json::from_slice(&bounded(&p,MAX)?)?),Err(e)if e.kind()==io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.into())};Ok((base,build))
 }
 fn collect(root:&Path,at:&Path,files:&mut BTreeSet<String>,dirs:&mut BTreeSet<String>,protect:bool)->R<()>{
 no_links(at)?;if protect{w::protected(at,false)?}
 for e in fs::read_dir(at)?{let p=e?.path();no_links(&p)?;let m=fs::metadata(&p)?;
 let rel=p.strip_prefix(root)?.to_str().ok_or_else(||fail("invalid image path"))?.replace('\\',"/");
 let key=rel.to_ascii_lowercase();
 if m.is_dir(){norm(&rel)?;if !dirs.insert(key){return Err(fail("duplicate directory"))}collect(root,&p,files,dirs,protect)?}
 else if m.is_file(){if ![OWNER,BASE,BUILD,w::BUILD_FILE,w::GLOBAL_PROOF].iter().any(|x|rel.eq_ignore_ascii_case(x)){norm(&rel)?;}
 if protect{w::protected(&p,rel.eq_ignore_ascii_case(w::BUILD_FILE)||rel.eq_ignore_ascii_case(w::GLOBAL_PROOF))?}
 if key==DISPLAY.to_ascii_lowercase(){
    if rel!=DISPLAY || !(1..8192).contains(&evidence::open_single(&p)?.metadata()?.len()){return Err(fail("Unsafe runtime display sidecar"))}
 }
 if !files.insert(key){return Err(fail("duplicate file"))}}
 else{return Err(fail("unsupported file type"))}}
 Ok(())
 }
 fn exact_inventory(root:&Path,entries:&[Entry],build:bool,identity:bool,protect:bool,allow_invalid_identity_acl:bool)->R<()>{
 let mut files=BTreeSet::new();let mut dirs=BTreeSet::new();collect(root,root,&mut files,&mut dirs,protect&&!allow_invalid_identity_acl)?;
 let mut exp:BTreeSet<String>=[OWNER,BASE].iter().map(|x|x.to_string()).collect();
 if identity && files.contains(&DISPLAY.to_ascii_lowercase()){exp.insert(DISPLAY.to_ascii_lowercase());}
 if build{exp.insert(BUILD.into());}if identity{exp.insert(w::BUILD_FILE.to_ascii_lowercase());}if root.join(w::GLOBAL_PROOF).try_exists()?{exp.insert(w::GLOBAL_PROOF.to_ascii_lowercase());}
 let mut ed=BTreeSet::new();
 for e in entries{let p=e.path.to_ascii_lowercase();if !exp.insert(p.clone())||!file_matches(root,e)?{return Err(fail("signed file digest/inventory mismatch"))}
 let mut k=p.as_str();while let Some((parent,_))=k.rsplit_once('/'){ed.insert(parent.to_owned());k=parent;}}
 if files!=exp||dirs!=ed{return Err(fail("foreign, missing or unexpected image files/directories; retain installation unchanged"))}
 if protect&&allow_invalid_identity_acl{for p in files.iter().filter(|p|p.as_str()!=w::BUILD_FILE.to_ascii_lowercase()){w::protected(&root.join(p.replace('/',"\\")),false)?}for p in dirs{w::protected(&root.join(p.replace('/',"\\")),false)?}w::protected(root,false)?}
 Ok(())
 }
 fn verify_global_proof(root:&Path,base:&Value,key:&str,protect:bool)->R<()>{
   let p=root.join(w::GLOBAL_PROOF);
   if !p.try_exists()?{return Ok(())} // legacy verified installs can be migrated
   if protect{w::protected(&p,true)?}
   let raw=bounded(&p,65536)?;let val:Value=serde_json::from_slice(&raw)?;
   if val.as_object().is_none_or(|o|o.len()!=3)||val["schema"]!=1||serde_json::to_vec(&val)?!=raw{return Err(fail("invalid Global maintenance proof"))}
   let d=crate::dynamic_catalog::Detached{descriptor_b64:val["descriptor_b64"].as_str().ok_or("missing Global proof descriptor")?.to_owned(),signature_b64:val["signature_b64"].as_str().ok_or("missing Global proof signature")?.to_owned()}.verify(key)?;
   let (desc,_)=crate::identity_descriptor::verify_descriptor(&d.raw,&d.sig,key,base,None)?;
   if desc.kind!="global"{return Err(fail("maintenance proof is not Global"))}Ok(())
 }
 fn checked(root:&Path,signed:&Signed,key:&str,identity:bool,protect:bool,recover:bool)->R<d::Descriptor>{
 let (base,build)=receipts(root)?;let (desc,entries)=d::verify_dynamic(signed.raw,signed.sig,key,&base,build.as_ref())?;
 if desc.schema==2 && !root.join(w::GLOBAL_PROOF).try_exists()?{return Err(fail("Missing v2 Global proof"))}
 exact_inventory(root,&entries,build.is_some(),identity,protect,recover)?;verify_global_proof(root,&base,key,protect)?;
 Ok(desc)
 }
 fn log(f:&mut fs::File,s:&str)->R<()>{writeln!(f,"{s}")?;f.sync_all()?;Ok(())}
 fn exists(root:&Path)->R<bool>{no_links(root)?;match fs::symlink_metadata(root){Ok(m)if m.is_dir()=>Ok(true),Ok(_)=>Err(fail("target not directory")),Err(e)if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e.into())}}
 // Only complete exact signed image allowed. Old unknown/corrupt identity is
 // repairable if old signed release descriptor + full inventory still match;
 // anything else remains untouched. Existing data lives outside image root.
 fn run<P,F>(root:&Path,archives:&Archives,signed:&Signed,predecessor:Option<&Signed>,key:&str,protect:bool,quiescent:P,postcheck:F)->R<Installed>
 where P:FnMut()->R<()>,F:FnOnce(&Path)->R<()>{
 let hash=archives.build.map_or(archives.base_sha,|x|x.1);
 run_prepared(root,hash,signed,predecessor,None,key,protect,quiescent,postcheck,|stage|{
 if let Some((path,sha,channel,version))=archives.build{
 super::component_package::install_combined_clean_checked(archives.base,archives.base_sha,archives.base_version,path,sha,channel,version,stage,|_|Ok(()),|_|Ok(()))?;
 }else{super::image_transaction::install_image_checked(archives.base,archives.base_sha,"GLOBAL",archives.base_version,stage,|_|Ok(()),|_|Ok(()))?;}Ok(())})
 }
 fn run_prepared<P,F,S>(root:&Path,expected_content_sha:&str,signed:&Signed,predecessor:Option<&Signed>,authorized_prior:Option<&[u8]>,key:&str,protect:bool,
 mut quiescent:P,postcheck:F,stage_fn:S)->R<Installed>
 where P:FnMut()->R<()>,F:FnOnce(&Path)->R<()>,S:FnOnce(&Path)->R<()>{
 no_links(root)?;
 let parent=root.parent().ok_or_else(||fail("missing product parent"))?.canonicalize()?;
 let root=parent.join(root.file_name().ok_or_else(||fail("missing product leaf"))?);
 no_links(&root)?;
 if protect{w::production_root(&root)?;w::protected(&parent,false)?;w::protected(parent.parent().ok_or_else(||fail("missing Program Files"))?,false)?;}
 let existed=exists(&root)?;
 let prior_required=existed&&fs::read_dir(&root)?.next().is_some(); if authorized_prior.is_some()&&!prior_required{return Err(fail("predecessor disappeared"))}  let verify_old=||->R<()>{if existed&&!prior_required&&fs::read_dir(&root)?.next().is_some(){return Err(fail("previously empty target changed"))}if prior_required{
 let prior=predecessor.ok_or_else(||fail("Unknown Channel needs verified signed predecessor for preserved repair"))?; if let Some(cipher)=authorized_prior {if bounded(&root.join(w::BUILD_FILE),MAX)?!=cipher{return Err(fail("sealed predecessor changed"))}checked(&root,prior,key,true,protect,false)?;return Ok(())} if prior.raw!=signed.raw{return Err(fail("this repair path permits exact signed identity only; channel/version migration requires explicit authenticated policy"))}
 // Corrupt/missing _Build is the only ignored content, never a symlink.
 let identity=match fs::symlink_metadata(root.join(w::BUILD_FILE)){Ok(m)if m.is_file()=>{no_links(&root.join(w::BUILD_FILE))?;true},Ok(_)=>return Err(fail("unknown identity is not a regular file")),Err(e)if e.kind()==io::ErrorKind::NotFound=>false,Err(e)=>return Err(e.into())};
 checked(&root,prior,key,identity,protect,true)?;}Ok(())};
 verify_old()?;quiescent()?;
 let lock_path=parent.join(LOCK);no_links(&lock_path)?;
 let lock=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&lock_path)?;
 let mut recovery_required=false;
 let result=(||->R<Installed>{
 if exists(&root)?!=existed{return Err(fail("target changed"))}verify_old()?;
 let tx=super::unique(&parent,"sealed-install")?;let stage=tx.join("image");let backup=tx.join("previous-image");
 let mut j=OpenOptions::new().create_new(true).append(true).share_mode(1).open(tx.join("transaction.log"))?;
 log(&mut j,"STAGING")?;
 // Existing 081 routines derive exact receipt from authenticated archive
 // pins, verify every staged file and do not provision or launch anything.
 stage_fn(&stage)?;
 let desc=checked(&stage,signed,key,false,protect,false)?;
 if desc.package_sha256!=expected_content_sha.to_ascii_lowercase(){return Err(fail("descriptor and content pin mismatch"))}
 let (identity,bytes)=w::encode_for_root(&root,signed.raw,signed.sig)?;
 if protect{w::write_protected(&stage,&root,&bytes)?}else{
 #[cfg(test)]w::write_fixture(&stage,&bytes)?;
 #[cfg(not(test))]return Err(fail("unprotected identity creation unavailable"));
 }
 checked(&stage,signed,key,true,protect,false)?;
 if bounded(&stage.join(w::BUILD_FILE),MAX)?!=bytes{return Err(fail("sealed receipt staging mismatch"))}
 log(&mut j,"PREPARED")?;quiescent()?;verify_old()?;
 if exists(&root)?!=existed{return Err(fail("target changed before promotion"))}
 if existed{log(&mut j,"RETIRE_IDENTITY_AND_BACKUP_INTENT")?;fs::rename(&root,&backup).map_err(|e|fail(&format!("Cannot move existing Product to recovery backup: {e}. Close Explorer windows showing the Product folder, Launcher, Overlay and any other process using it, then Retry. The verified old installation is unchanged.")))?;}
 let mut promoted=false;
 let promotion=(||->R<()>{log(&mut j,"PROMOTING")?;fs::rename(&stage,&root)?;promoted=true;quiescent()?;
 if w::final_root_identity(&root)?!=identity.root{return Err(fail("post-promotion root mismatch"))}
 checked(&root,signed,key,true,protect,false)?;if bounded(&root.join(w::BUILD_FILE),MAX)?!=bytes{return Err(fail("sealed receipt changed"))}
 postcheck(&root)?;
 checked(&root,signed,key,true,protect,false)?;if bounded(&root.join(w::BUILD_FILE),MAX)?!=bytes{return Err(fail("identity changed after check"))}
 log(&mut j,"COMMITTED")?;Ok(())})();
 if let Err(e)=promotion{let failed=tx.join("failed-image");let fail_move=promoted&&fs::rename(&root,&failed).is_err();
 let rollback_failed=fail_move||(existed&&fs::rename(&backup,&root).is_err());
 if rollback_failed {recovery_required=true;let _=log(&mut j,"RECOVERY_REQUIRED");}else{let _=log(&mut j,"ROLLED_BACK");}return Err(e)}
 Ok(Installed{transaction:tx,backup:existed.then_some(backup),identity})
 })();
 drop(lock);if recovery_required{return Err(fail("recovery required; preserve transaction lock/journal"))}
 finish_image_lock(&lock_path,result,|value|&value.transaction)
 }
 struct GlobalTransition<'a>{old:&'a Signed<'a>,new:&'a Signed<'a>,key:&'a str,prior:Vec<u8>,new_cipher:std::cell::RefCell<Option<Vec<u8>>>,protect:bool}
 fn old_sealed(root:&Path,signed:&Signed,key:&str,protect:bool)->R<Vec<u8>>{
 let desc=checked(root,signed,key,true,protect,false)?;
 if desc.kind!="global"{return Err(fail("signed predecessor is not Global"))}
 let p=root.join(w::BUILD_FILE);if protect{w::protected(&p,true)?}
 let bytes=bounded(&p,MAX)?;let e=w::unseal(&bytes)?;
 use base64::{Engine,engine::general_purpose::URL_SAFE_NO_PAD};
 if e.schema!=1||e.root.to_lowercase()!=w::final_root_identity(root)?.to_lowercase()||e.install_id.len()!=32||
 !e.install_id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
 e.descriptor_b64!=URL_SAFE_NO_PAD.encode(signed.raw)||e.signature_b64!=URL_SAFE_NO_PAD.encode(signed.sig){
 return Err(fail("authenticated Global _Build is missing, corrupted or mismatched"))
 }Ok(bytes)
 }
 // Only an intact exact signed Global image may bypass file replacement.
 pub fn verify_global_registration_repair(root:&Path,signed:&Signed)->R<()>{
  w::production_root(root)?;w::protected(root,false)?;
  w::protected(root.parent().ok_or_else(||fail("missing Product parent"))?,false)?;
  let key=RELEASE_KEY.ok_or_else(||fail("trusted release signer unconfigured"))?;
  old_sealed(root,signed,key,true)?;
  Ok(())
 }
 impl super::component_package::IdentityTransition for GlobalTransition<'_>{
 fn check_old(&self,base:&Path)->R<()>{
 if old_sealed(base,self.old,self.key,self.protect)?!=self.prior{return Err(fail("sealed Global identity changed during transaction"))}Ok(())
 }
 fn prepare(&self,base:&Path,txn:&Path,base_record:&[u8],build_record:&[u8])->R<()>{
 let b:Value=serde_json::from_slice(base_record)?;let m:Value=serde_json::from_slice(build_record)?;
 let (desc,_)=d::verify_descriptor(self.new.raw,self.new.sig,self.key,&b,Some(&m))?;
 if desc.kind!="build"{return Err(fail("new descriptor is not Build"))}
 let (_,cipher)=w::encode_for_root(base,self.new.raw,self.new.sig)?;
 if self.protect{w::write_protected(txn,base,&cipher)?}else{
 #[cfg(test)]w::write_fixture(txn,&cipher)?;
 #[cfg(not(test))]return Err(fail("unprotected transition unavailable"))
 }
 *self.new_cipher.borrow_mut()=Some(cipher);Ok(())
 }
 fn check_new_stage(&self,txn:&Path)->R<()>{
 let p=txn.join(w::BUILD_FILE);if self.protect{w::protected(&p,true)?}
 if self.new_cipher.borrow().as_ref().is_none_or(|expected|bounded(&p,MAX).ok().as_ref()!=Some(expected)){return Err(fail("staged sealed identity changed"))}Ok(())
 }
 }
 fn add_first_build<P,F>(root:&Path,archive:&Path,sha:&str,channel:&str,release:&str,base_sha:&str,old:&Signed,new:&Signed,key:&str,protect:bool,pre:P,post:F)->R<super::component_package::BuildInstallReport>
 where P:FnOnce(&Path)->R<()>,F:FnOnce(&Path)->R<()>{
 if protect{w::production_root(root)?;w::protected(root,false)?;w::protected(root.parent().ok_or_else(||fail("missing parent"))?,false)?}
 let prior=old_sealed(root,old,key,protect)?;
 let t=GlobalTransition{old,new,key,prior,new_cipher:std::cell::RefCell::new(None),protect};
 super::component_package::install_build_into_global_core(archive,sha,channel,release,root,base_sha,pre,post,Some(&t))
 }
 pub fn add_verified_build<P,F>(root:&Path,archive:&Path,sha:&str,channel:&str,release:&str,base_sha:&str,old:&Signed,new:&Signed,pre:P,post:F)->R<super::component_package::BuildInstallReport>
 where P:FnOnce(&Path)->R<()>,F:FnOnce(&Path)->R<()> {
 let key=RELEASE_KEY.ok_or_else(||fail("trusted release signer unconfigured"))?;
 add_first_build(root,archive,sha,channel,release,base_sha,old,new,key,true,pre,post)
 }
 // Not exposed to current shipping Setup; no key means no sealed release.
 pub fn install_verified<P,F>(root:&Path,archives:&Archives,signed:&Signed,predecessor:Option<&Signed>,quiescent:P,postcheck:F)->R<Installed>
 where P:FnMut()->R<()>,F:FnOnce(&Path)->R<()>{
 let key=RELEASE_KEY.ok_or_else(||fail("trusted release signer unconfigured"))?;
 run(root,archives,signed,predecessor,key,true,quiescent,postcheck)
 }

 #[cfg(test)]mod tests{
 use super::*;
 use serde_json::json;
 use sha2::{Digest,Sha256};
 use std::process::Command;
 const VER:&str="4.10.1001.1";
 fn file(root:&Path,rel:&str,bytes:&[u8])->Entry{let f=root.join(rel);fs::create_dir_all(f.parent().unwrap()).unwrap();fs::write(&f,bytes).unwrap();Entry{path:rel.into(),size:bytes.len()as u64,sha256:format!("{:x}",Sha256::digest(bytes))}}
 fn zip(root:&Path,archive:&Path,paths:&[&str]){let exe=PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");assert!(Command::new(exe).current_dir(root).args(["a","-t7z","-mx=1","-bd"]).arg(archive).args(paths).output().unwrap().status.success())}
 fn package(lab:&Path)->(PathBuf,String,Value,PathBuf,String,Value,String){
 let b=lab.join("base-source");fs::create_dir_all(b.join("_metadata")).unwrap();fs::write(b.join("_Build"),"GLOBAL").unwrap();fs::write(b.join("_metadata/_version"),VER).unwrap();fs::write(b.join("_metadata/!anti_rollback"),"true").unwrap();fs::write(b.join("_metadata/_info"),"Company = Duluka Studio\u{2122}\nPublisher = fixture").unwrap();
 let mut be:Vec<Entry>=["Launcher.exe","ROOT_Package","NEXT Launcher/Launcher.dll","NEXT Container/NEXT Container.exe","NEXT Container/NEXT Container User.exe","NEXT Container/NEXT Setup Provisioner.exe","NEXT Container/user_startup.ps1","Runtime/CEF/libcef.dll","Runtime/CEF128/libcef.dll"].iter().map(|p|file(&b.join("image"),p,p.as_bytes())).collect();
 be.sort_by(|a,b|a.path.cmp(&b.path));
 let bm=json!({"schema_version":1,"product":"ShadowPlay NEXT","release":VER,"entries":be});let rt=super::super::component_package::runtime_fingerprint(&be).unwrap();
 let ba=lab.join("global.7z");zip(&b,&ba,&["_Build","_metadata","image"]);let bh=super::super::digest_file(&ba).unwrap();
 let f=lab.join("build-source");let e:Vec<Entry>=["Load Broker/load.dll","NEXT Adapter/adapter.dll","NEXT Capture/capture.exe","NEXT Graphics/graphics.exe","Overlay On-Screen Control/osc.dll","NEXT Container/NEXT SPHelper.exe"].iter().map(|p|file(&f.join("payload"),p,p.as_bytes())).collect();
 let m=json!({"schema_version":1,"package_kind":"shadowplay","product":"ShadowPlay NEXT","channel":"CBTTEST","release":VER,"required_base_version":VER,"runtime_fingerprint":rt,"entries":e});
 fs::write(f.join("manifest.json"),serde_json::to_vec(&m).unwrap()).unwrap();
 let a=lab.join("build.7z");zip(&f,&a,&["manifest.json","payload"]);let h=super::super::digest_file(&a).unwrap();
 (ba,bh,bm,a,h,m,rt)
 }
 fn hash(v:&Value)->String{format!("{:x}",Sha256::digest(serde_json::to_vec(v).unwrap()))}
 #[test]fn sealed_clean_install_unknown_repair_rollback_and_foreign_refusal(){
 let lab=super::super::unique(&std::env::temp_dir(),"signed-install-test").unwrap();
 let (ba,bh,bm,a,h,m,rt)=package(&lab);
 let global=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"global","channel":"GLOBAL","version":VER,"package_sha256":bh,"manifest_sha256":hash(&bm),"base_sha256":null,"base_manifest_sha256":null,"runtime_sha256":rt});
 let raw=serde_json::to_vec(&global).unwrap();let (key,sig)=d::fixture_sign(&raw);let signed=Signed{raw:&raw,sig:&sig};
 let archives=Archives{base:&ba,base_sha:&bh,base_version:VER,build:None};
 let root=lab.join("global-product");let report=run(&root,&archives,&signed,None,&key,false,||Ok(()),|_|Ok(())).unwrap();assert_eq!(report.identity.root,w::final_root_identity(&root).unwrap());assert!(root.join("ro.build").is_file());
 // Unknown -> repair only with a verified predecessor and unchanged exact files.
 fs::write(root.join("ro.build"),b"corrupt identity").unwrap();
 assert!(run(&root,&archives,&signed,None,&key,false,||Ok(()),|_|Ok(())).is_err());
 assert!(run(&root,&archives,&signed,Some(&signed),&key,false,||Ok(()),|_|Err(fail("injected post-swap error"))).is_err());
 assert_eq!(fs::read(root.join("ro.build")).unwrap(),b"corrupt identity");
 let repair=run(&root,&archives,&signed,Some(&signed),&key,false,||Ok(()),|_|Ok(())).unwrap();assert!(repair.backup.as_ref().unwrap().join("ro.build").is_file());assert_ne!(report.identity.install_id,repair.identity.install_id);
 let bad=root.join("foreign.data");fs::write(&bad,b"keep").unwrap();assert!(run(&root,&archives,&signed,Some(&signed),&key,false,||Ok(()),|_|Ok(())).is_err());assert_eq!(fs::read(bad).unwrap(),b"keep");
 let build=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"build","channel":"CBTTEST","version":VER,"package_sha256":h,"manifest_sha256":hash(&m),"base_sha256":bh,"base_manifest_sha256":hash(&bm),"runtime_sha256":rt});
 let br=serde_json::to_vec(&build).unwrap();let (k,sign)=d::fixture_sign(&br);let build_signed=Signed{raw:&br,sig:&sign};let all=Archives{base:&ba,base_sha:&bh,base_version:VER,build:Some((&a,&h,"CBTTEST",VER))};
 let product=lab.join("build-product");let rep=run(&product,&all,&build_signed,None,&k,false,||Ok(()),|_|Ok(())).unwrap();assert!(product.join("NEXT Capture/capture.exe").is_file());assert!(product.join("ro.build").is_file());assert!(!rep.transaction.join("previous-image").exists());
 let mut sig_bad=sign.clone();sig_bad[0]^=1;let reject=Signed{raw:&br,sig:&sig_bad};
 let invalid=lab.join("invalid");assert!(run(&invalid,&all,&reject,None,&k,false,||Ok(()),|_|Ok(())).is_err());assert!(!invalid.exists());
 // Archive/transaction path reservation: metadata is permitted only at root.
 assert!(norm("image/_Build").is_err());assert!(norm("Runtime/_build").is_err());
 println!("fixture preserved: {}",lab.display());
 }
 
 #[test] #[ignore]fn actual_079_signed_combined_fixture(){
 let predecessor=PathBuf::from(r"V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Reroll-Pipeline-079\final-079");
 let ba=predecessor.join("output/NEXT Package Launcher 4.10.1001.1 Global.7z");let a=predecessor.join("output/NEXT Package Build 4.10.1001.1 CBTTEST.7z");
 let bh="a3879218917984fad9293c22c8aebcd141a86710476cd25a2c4b4a5a98de7e7c";let h="5fbb915758b1522e7d19825567e57d92e7c85edd816051d536d36f6e6a787a79";
 assert_eq!(super::super::digest_file(&ba).unwrap(),bh);assert_eq!(super::super::digest_file(&a).unwrap(),h);
 let mut be:Vec<Entry>=serde_json::from_slice(&fs::read(predecessor.join("output/Launcher-inventory.json")).unwrap()).unwrap();be.sort_by(|a,b|a.path.cmp(&b.path));assert_eq!(be.len(),443);
 let bm=json!({"schema_version":1,"product":"ShadowPlay NEXT","release":VER,"entries":be});
 let m:Value=serde_json::from_slice(&fs::read(predecessor.join("stage/build/manifest.json")).unwrap()).unwrap();assert_eq!(m["entries"].as_array().unwrap().len(),719);
 let rt=super::super::component_package::runtime_fingerprint(&be).unwrap();
 let build=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"build","channel":"CBTTEST","version":VER,"package_sha256":h,"manifest_sha256":hash(&m),"base_sha256":bh,"base_manifest_sha256":hash(&bm),"runtime_sha256":rt});
 let raw=serde_json::to_vec(&build).unwrap();let (key,sig)=d::fixture_sign(&raw);let signed=Signed{raw:&raw,sig:&sig};let archives=Archives{base:&ba,base_sha:bh,base_version:VER,build:Some((&a,h,"CBTTEST",VER))};
 let lab=super::super::unique(&std::env::temp_dir(),"actual-079-signed-fixture").unwrap();let root=lab.join("Product");
 let report=run(&root,&archives,&signed,None,&key,false,||Ok(()),|image|{
 let p=image.join("NEXT Container/NEXT Setup Provisioner.exe");let result=Command::new(&p).current_dir(p.parent().unwrap()).arg("--verify-package").status()?;
 if result.success(){Ok(())}else{Err(fail("079 Provisioner fails exact fixture"))}
 }).unwrap();
 let (base,build)=receipts(&root).unwrap();let (_,entries)=d::verify_descriptor(&raw,&sig,&key,&base,build.as_ref()).unwrap();assert_eq!(entries.len(),1162);
 assert!(root.join("ro.build").is_file());assert!(report.backup.is_none());println!("actual 079 1162 files verified: {}",root.display())
 }

 #[test] #[ignore]fn export_public_actual_fixture_signature(){
 let root=PathBuf::from(std::env::var_os("NEXT_IDENTITY_TEST_PRODUCT").expect("exact disposable fixture path"));
 let root=root.canonicalize().unwrap();
 let prefix=std::env::temp_dir().canonicalize().unwrap();
 assert!(root.starts_with(&prefix)&&root.file_name().unwrap()=="Product");
 let (base,build)=receipts(&root).unwrap();let build=build.unwrap();
 let desc=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"build","channel":"CBTTEST","version":VER,"package_sha256":build["archive_sha256"],"manifest_sha256":hash(&build["manifest"]),"base_sha256":base["archive_sha256"],"base_manifest_sha256":hash(&base["manifest"]),"runtime_sha256":build["manifest"]["runtime_fingerprint"]});
 let raw=serde_json::to_vec(&desc).unwrap();let (key,sig)=d::fixture_sign(&raw);let (_,files)=d::verify_descriptor(&raw,&sig,&key,&base,Some(&build)).unwrap();assert_eq!(files.len(),1162);
 use base64::{Engine,engine::general_purpose::URL_SAFE_NO_PAD};
 let output=root.parent().unwrap().join("public-fixture");fs::create_dir(&output).unwrap();fs::write(output.join("descriptor.json"),&raw).unwrap();fs::write(output.join("signature.b64"),URL_SAFE_NO_PAD.encode(&sig)).unwrap();fs::write(output.join("public-key-xy.txt"),key).unwrap();fs::copy(root.join(BASE),output.join(BASE)).unwrap();fs::copy(root.join(BUILD),output.join(BUILD)).unwrap();println!("Public test-only fixture: {}",output.display())
 }

 #[test] fn signed_global_to_build_reuses_files_and_rolls_back_identity(){
 let lab=super::super::unique(&std::env::temp_dir(),"sealed-global-build").unwrap();let (ba,bh,bm,a,h,m,rt)=package(&lab);
 let global=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"global","channel":"GLOBAL","version":VER,"package_sha256":bh,"manifest_sha256":hash(&bm),"base_sha256":null,"base_manifest_sha256":null,"runtime_sha256":rt});
 let build=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"build","channel":"CBTTEST","version":VER,"package_sha256":h,"manifest_sha256":hash(&m),"base_sha256":bh,"base_manifest_sha256":hash(&bm),"runtime_sha256":rt});
 let gr=serde_json::to_vec(&global).unwrap();let br=serde_json::to_vec(&build).unwrap();let (key,sigs)=d::fixture_sign_many(&[&gr,&br]);
 let old=Signed{raw:&gr,sig:&sigs[0]};let new=Signed{raw:&br,sig:&sigs[1]};let archives=Archives{base:&ba,base_sha:&bh,base_version:VER,build:None};let root=lab.join("Product");
 run(&root,&archives,&old,None,&key,false,||Ok(()),|_|Ok(())).unwrap();
 let prior=fs::read(root.join("ro.build")).unwrap();let runtime=fs::read(root.join("Runtime/CEF/libcef.dll")).unwrap();let launch=fs::read(root.join("Launcher.exe")).unwrap();
 assert!(add_first_build(&root,&a,&h,"CBTTEST",VER,&bh,&old,&new,&key,false,|_|Ok(()),|_|Err(fail("injected post-check error"))).is_err());
 assert_eq!(fs::read(root.join("ro.build")).unwrap(),prior);assert!(!root.join(".next-build-install.json").exists());assert!(!root.join("NEXT Capture").exists());
 let rep=add_first_build(&root,&a,&h,"CBTTEST",VER,&bh,&old,&new,&key,false,|_|Ok(()),|_|Ok(())).unwrap();
 assert_eq!(rep.runtime_files_reused,2);assert_eq!(fs::read(root.join("Runtime/CEF/libcef.dll")).unwrap(),runtime);assert_eq!(fs::read(root.join("Launcher.exe")).unwrap(),launch);
 assert_ne!(fs::read(root.join("ro.build")).unwrap(),prior);assert_eq!(fs::read(rep.transaction.join("previous-ro.build")).unwrap(),prior);checked(&root,&new,&key,true,false,false).unwrap();
 assert!(root.join("NEXT Capture/capture.exe").is_file());assert!(add_first_build(&root,&a,&h,"CBTTEST",VER,&bh,&old,&new,&key,false,|_|Ok(()),|_|Ok(())).is_err());
 println!("Signed Global->Build no Runtime download fixture: {}",root.display());
 }
}

// Candidate-only test integration: RC097 is a new transport for exact signed RC096 content.
// The reference receipt bytes do not establish authority: checked() independently verifies the detached
// existing release signature, receipt manifest digests, and every staged byte before promotion.
#[cfg(test)] mod split_transport_tests{
 use super::*;use base64::{Engine,engine::general_purpose::URL_SAFE_NO_PAD};
 const PUBLIC:&str="4d988fdb5a632bdcbe1a9b112dfaefa0a9fdba7d0f18e617414b41dcf2f5abc266de177eb56a443973f2b18d29547ae3ee090b04da0429415fbe5939136100fb";
 #[test]#[ignore]fn rc097_split_signed_content_transaction(){
 let r=PathBuf::from(r"V:\ShadowPlay-NEXT-Package-Validation\RC097-Split");
 let old=PathBuf::from(r"V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Reroll-Pipeline-096\candidate-096-final2");
 let raw=fs::read(old.join("unsigned-output/CBTTEST.descriptor.json")).unwrap();let sig_b64=fs::read_to_string(old.join("signed-descriptors/CBTTEST.signature.b64")).unwrap();let sig=URL_SAFE_NO_PAD.decode(sig_b64.trim()).unwrap();let desc=d::verify_detached(&raw,&sig,PUBLIC).unwrap();let signed=Signed{raw:&raw,sig:&sig};
 let base=fs::read(old.join("Final-Combined-Lab/.next-image-install.json")).unwrap();let build=fs::read(old.join("Final-Combined-Lab/.next-build-install.json")).unwrap();
 let lab=super::super::unique(&r,"split-signed-fixture").unwrap();let target=lab.join("Product");
 run_prepared(&target,&desc.package_sha256,&signed,None,None,PUBLIC,false,||Ok(()),|path|{let exe=path.join("NEXT Container/NEXT Setup Provisioner.exe");let s=std::process::Command::new(exe).arg("--verify-package").status()?;if !s.success(){return Err(fail("native Provisioner failed"))}Ok(())},|stage|{
 assert_eq!(super::super::split_release::stage_candidate(&r.join("release-set.unsigned.json"),&r.join("archives"),"cbttest",stage)?,1162);
 fs::write(stage.join(OWNER),OWNER_BYTES)?;fs::write(stage.join(BASE),&base)?;fs::write(stage.join(BUILD),&build)?;Ok(())}).unwrap();
 let (_,more)=receipts(&target).unwrap();assert!(more.is_some());let verified=checked(&target,&signed,PUBLIC,true,false,false).unwrap();assert_eq!(verified.package_sha256,desc.package_sha256);println!("RC097 signed-content isolated transaction PASS: {}",target.display());
 }
}
/// RC097 transport uses exact signed RC096 content provenance, not a new entitlement.
/// Every component is authenticated by the immutable transport pin; `checked` authenticates the
/// reference receipt with the detached content signature before any promotion. Product root/ACL,
/// quiescence, rollback and postcheck remain the same production transaction.
#[cfg(feature="sealed-build-identity")]
pub fn install_split_verified<P,F>(root:&Path,profile:&Path,dir:&Path,mode:&str,signed:&Signed,predecessor:Option<&Signed>,quiescent:P,postcheck:F)->R<Installed>
 where P:FnMut()->R<()>,F:FnOnce(&Path)->R<()> {
 let key=RELEASE_KEY.ok_or_else(||fail("trusted release signer unconfigured"))?;
 let desc=d::verify_detached(signed.raw,signed.sig,key)?;
 let expect=match mode{"launcher"=>"global",_=>return Err(fail("Global Launcher Setup has no Build mode"))};
 if desc.kind!=expect || (expect=="build"&&desc.channel!="CBTTEST"){return Err(fail("signed content role mismatch"))}
 let base=include_bytes!("../assets/split097/base-receipt.json");
 run_prepared(root,&desc.package_sha256,signed,predecessor,None,key,true,quiescent,postcheck,|stage|{
 let count=super::split_release::stage_candidate(profile,dir,mode,stage)?;
 if count!=443{return Err(fail("split staged inventory count mismatch"))}
 for (name,data) in [(OWNER,OWNER_BYTES),(BASE,base.as_slice())]{let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(stage.join(name))?;f.write_all(data)?;f.sync_all()?;}
 Ok(())})
 }

#[path="dynamic_install.rs"] pub mod dynamic;
#[path="recovery_evidence.rs"] mod evidence;
pub(crate) fn open_maintenance_file(path:&Path)->R<fs::File>{evidence::open_single(path)}
#[path="recovery_layout.rs"] mod layout;
#[path="recovery.rs"] pub mod recovery;
#[cfg(test)] #[path="recovery_tests.rs"] mod recovery_tests;
