//! Local package architecture. No automatic network, process/service shutdown or privilege escalation.
//! The SHA-256 passed to verify/install must come from a trusted release channel;
//! it is not authenticated merely because it is supplied next to a downloaded file.
pub mod package7z;
pub mod windows_preflight;
pub mod package_download;
pub mod image_transaction;
pub mod component_package;
pub mod legacy_migration;
pub mod identity_writer;
pub mod maintenance;
mod identity_descriptor;
pub mod identity_transaction;
pub mod identity_service_sid;
mod uninstall_entry_contract;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,OpenOptions},io::{self,Read,Write},path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH}};
use std::os::windows::fs::{MetadataExt,OpenOptionsExt};
use zip::{ZipArchive,ZipWriter,write::SimpleFileOptions,CompressionMethod};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const MARK:&str=".next-rust-install.json";
const LIMIT:u64=16*1024*1024*1024;
const MANIFEST_LIMIT:u64=8*1024*1024;
fn fail(s:&str)->Box<dyn std::error::Error>{io::Error::new(io::ErrorKind::InvalidData,s).into()}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry{pub path:String,pub size:u64,pub sha256:String}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest{pub schema_version:u32,pub product:String,pub release:String,pub entries:Vec<Entry>}
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct Report{pub release:String,pub files:usize,pub bytes:u64,pub unchanged:usize,pub changed:usize,pub backup:Option<PathBuf>}
pub fn digest_file(p:&Path)->R<String>{let mut f=File::open(p)?;let mut h=Sha256::new();io::copy(&mut f,&mut h)?;Ok(format!("{:x}",h.finalize()))}
fn valid_hash(h:&str)->bool{h.len()==64&&h.bytes().all(|x|x.is_ascii_hexdigit())}
fn norm(x:&str)->R<PathBuf>{
 if x.is_empty()||x.starts_with('/')||x.starts_with('\\')||x.contains('\\')||x.len()>512{return Err(fail("invalid relative path"))}
 let mut out=PathBuf::new();for s in x.split('/'){
  let stem=s.split('.').next().unwrap_or("").to_ascii_uppercase();
  if s.is_empty()||s=="."||s==".."||s.ends_with('.')||s.ends_with(' ')||s.chars().any(|c|c.is_control()||":*?\"<>|".contains(c))||["CON","PRN","AUX","NUL","CLOCK$"].contains(&stem.as_str())||(stem.len()==4&&(stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.as_bytes()[3].is_ascii_digit())||s.eq_ignore_ascii_case(MARK)||s.eq_ignore_ascii_case("_Build")||s.eq_ignore_ascii_case("ro.build")||s.eq_ignore_ascii_case("_BuildGlobalProof"){return Err(fail("unsafe package path"))}out.push(s);
 }Ok(out)
}
fn no_links(p:&Path)->R<()>{
 for a in p.ancestors(){match fs::symlink_metadata(a){Ok(m) if m.file_attributes()&0x400!=0=>return Err(fail("reparse point not permitted")),Err(e) if e.kind()!=io::ErrorKind::NotFound=>return Err(e.into()),_=>{}}}Ok(())
}
fn v_ok(v:&str)->bool{let fields:Vec<_>=v.split('.').collect();fields.len()==4&&fields.iter().all(|x|!x.is_empty()&&x.bytes().all(|b|b.is_ascii_digit())&&x.parse::<u16>().is_ok())}
fn validate(m:&Manifest)->R<u64>{
 if m.schema_version!=1||m.product!="ShadowPlay NEXT"||!v_ok(&m.release)||m.entries.is_empty()||m.entries.len()>100_000{return Err(fail("invalid manifest identity"))}
 let mut keys=BTreeSet::new();let mut total=0u64;
 for e in &m.entries{norm(&e.path)?;if !valid_hash(&e.sha256)||!keys.insert(e.path.to_lowercase()){return Err(fail("duplicate path or invalid hash"))}total=total.checked_add(e.size).filter(|x|*x<=LIMIT).ok_or_else(||fail("package exceeds size cap"))?;}
 for k in &keys{let mut s=k.as_str();while let Some((p,_))=s.rsplit_once('/'){if keys.contains(p){return Err(fail("file/directory conflict"))}s=p;}}
 Ok(total)
}
fn walk(root:&Path,at:&Path,entries:&mut Vec<Entry>)->R<()>{
 no_links(at)?;for x in fs::read_dir(at)?{let p=x?.path();no_links(&p)?;let m=fs::metadata(&p)?;if m.is_dir(){walk(root,&p,entries)?}else if m.is_file(){let file=p.strip_prefix(root)?.to_str().ok_or_else(||fail("non-unicode path"))?.replace('\\',"/");norm(&file)?;entries.push(Entry{path:file,size:m.len(),sha256:digest_file(&p)?});}else{return Err(fail("unsupported file"))}}Ok(())
}
pub fn pack(root:&Path,archive:&Path,release:&str)->R<String>{
 let root=root.canonicalize()?;no_links(&root)?;let parent=archive.parent().ok_or_else(||fail("archive requires parent"))?.canonicalize()?;if parent.starts_with(&root){return Err(fail("archive inside payload"))}
 let mut entries=vec![];walk(&root,&root,&mut entries)?;entries.sort_by(|a,b|a.path.cmp(&b.path));let m=Manifest{schema_version:1,product:"ShadowPlay NEXT".into(),release:release.into(),entries};validate(&m)?;
 let mut z=ZipWriter::new(OpenOptions::new().create_new(true).write(true).open(archive)?);let opts=SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(true);
 z.start_file("manifest.json",opts)?;z.write_all(&serde_json::to_vec(&m)?)?;
 for e in &m.entries{let f=root.join(norm(&e.path)?);no_links(&f)?;z.start_file(format!("payload/{}",e.path),opts)?;let mut input=File::open(&f)?;let n=io::copy(&mut input,&mut z)?;if n!=e.size{return Err(fail("payload changed during packaging"))}}
 z.finish()?.sync_all()?;let hash=digest_file(archive)?;verify(archive,&hash,None)?;Ok(hash)
}
pub fn verify(archive:&Path,expected:&str,stage:Option<&Path>)->R<Manifest>{
 no_links(archive)?;if !valid_hash(expected){return Err(fail("expected a trusted 64-digit SHA-256"))}
 // Hash the same open file handle used by ZIP; prevent a path-replacement race.
 let mut file=OpenOptions::new().read(true).share_mode(1).open(archive)?;let mut h=Sha256::new();io::copy(&mut file,&mut h)?;if !format!("{:x}",h.finalize()).eq_ignore_ascii_case(expected){return Err(fail("archive SHA-256 mismatch"))}
 use std::io::{Seek,SeekFrom};file.seek(SeekFrom::Start(0))?;let mut z=ZipArchive::new(file)?;
 let m:Manifest={let mut f=z.by_name("manifest.json")?;if f.size()>MANIFEST_LIMIT{return Err(fail("manifest too large"))}let mut b=Vec::new();f.by_ref().take(MANIFEST_LIMIT+1).read_to_end(&mut b)?;serde_json::from_slice(&b)?};validate(&m)?;
 let map:BTreeMap<_,_>=m.entries.iter().map(|e|(format!("payload/{}",e.path),e)).collect();let mut seen=BTreeSet::new();
 if z.len()!=m.entries.len()+1{return Err(fail("unexpected/missing ZIP entries"))}
 for i in 0..z.len(){let mut f=z.by_index(i)?;let name=f.name().to_string();if !seen.insert(name.to_lowercase())||f.is_dir()||f.enclosed_name().is_none()||f.unix_mode().map(|m|m&0o170000==0o120000).unwrap_or(false){return Err(fail("unsafe ZIP entry"))}if name=="manifest.json"{continue}
  let e=map.get(&name).ok_or_else(||fail("unlisted ZIP entry"))?;if f.size()!=e.size{return Err(fail("entry size mismatch"))}
  let mut h=Sha256::new();let mut written=0u64;let mut buf=[0u8;65536];let mut output=if let Some(root)=stage{let target=root.join(norm(&e.path)?);no_links(&target)?;fs::create_dir_all(target.parent().ok_or_else(||fail("bad parent"))?)?;no_links(&target)?;Some(OpenOptions::new().create_new(true).write(true).open(target)?)}else{None};
  loop{let n=f.read(&mut buf)?;if n==0{break}written=written.checked_add(n as u64).filter(|v|*v<=e.size).ok_or_else(||fail("oversized entry"))?;h.update(&buf[..n]);if let Some(o)=&mut output{o.write_all(&buf[..n])?}}
  if written!=e.size||!format!("{:x}",h.finalize()).eq_ignore_ascii_case(&e.sha256){return Err(fail("per-file SHA-256 mismatch"))}if let Some(o)=output{o.sync_all()?}
 }Ok(m)
}
fn unique(parent:&Path,prefix:&str)->R<PathBuf>{for i in 0..30 {let t=SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();let p=parent.join(format!(".next-{prefix}-{}-{t}-{i}",std::process::id()));match fs::create_dir(&p){Ok(())=>return Ok(p),Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.into())}}Err(fail("could not reserve stage"))}
fn parse_installed(root:&Path)->R<Option<Manifest>>{if !root.exists(){return Ok(None)}no_links(root)?;let marker=root.join(MARK);no_links(&marker)?;if !marker.is_file(){return Err(fail("existing target not owned by Rust Setup; refusing replacement"))}let m:Manifest=serde_json::from_slice(&fs::read(marker)?)?;validate(&m)?;Ok(Some(m))}
fn file_matches(root:&Path,e:&Entry)->R<bool>{let f=root.join(norm(&e.path)?);no_links(&f)?;let m=match fs::metadata(&f){Ok(m)=>m,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(false),Err(e)=>return Err(e.into())};Ok(m.is_file()&&m.len()==e.size&&digest_file(&f)?.eq_ignore_ascii_case(&e.sha256))}
pub fn install(archive:&Path,expected:&str,root:&Path)->R<Report>{
 if !root.is_absolute()||root.file_name().is_none(){return Err(fail("choose an explicit application directory"))}no_links(root)?;
 let parent=root.parent().ok_or_else(||fail("root parent required"))?;let parent=parent.canonicalize()?;let root=parent.join(root.file_name().unwrap());let archive=archive.canonicalize()?;if archive.starts_with(&root){return Err(fail("package must be outside installation directory"))}
 let old=parse_installed(&root)?;let stage=unique(&parent,"stage")?;
 let m=verify(&archive,expected,Some(&stage))?;let total=validate(&m)?;let mut unchanged=0;let mut changed=vec![];
 for e in &m.entries{if old.is_some()&&file_matches(&root,e)?{unchanged+=1}else{changed.push(e.clone())}}
 let backup=if old.is_none(){fs::write(stage.join(MARK),serde_json::to_vec(&m)?)?;fs::rename(&stage,&root)?;None}else{
  let previous=old.unwrap();if m.release.split('.').map(|x|x.parse::<u16>().unwrap()).collect::<Vec<_>>() < previous.release.split('.').map(|x|x.parse::<u16>().unwrap()).collect::<Vec<_>>(){return Err(fail("downgrade rejected"))}
  let prior_keys:BTreeSet<_>=previous.entries.iter().map(|e|e.path.to_lowercase()).collect();for e in &changed{let f=root.join(norm(&e.path)?);if f.exists()&&!prior_keys.contains(&e.path.to_lowercase()){return Err(fail("unowned file collision"))}} let backup=unique(&parent,"rollback")?;let lock=root.join(".next-patch-lock");let _guard=OpenOptions::new().create_new(true).write(true).open(&lock)?;
  let mut moved:Vec<(PathBuf,PathBuf)>=vec![];let mut installed:Vec<PathBuf>=vec![];
  let result=(||->R<()>{
    let mut replace=changed.iter().map(|e|e.path.clone()).collect::<Vec<_>>();
    let newkeys:BTreeSet<_>=m.entries.iter().map(|x|x.path.to_lowercase()).collect();for e in previous.entries{if !newkeys.contains(&e.path.to_lowercase()){replace.push(e.path)}}
    for rel in replace{let f=root.join(norm(&rel)?);no_links(&f)?;if f.exists(){if !f.is_file(){return Err(fail("non-file at managed path"))}let b=backup.join(norm(&rel)?);fs::create_dir_all(b.parent().unwrap())?;fs::rename(&f,&b)?;moved.push((b,f));}}
    for e in &changed{let f=root.join(norm(&e.path)?);no_links(&f)?;fs::create_dir_all(f.parent().unwrap())?;fs::rename(stage.join(norm(&e.path)?),&f)?;installed.push(f);}
    let prior=root.join(MARK);let b=backup.join(MARK);fs::rename(&prior,&b)?;moved.push((b,prior.clone()));fs::write(stage.join(MARK),serde_json::to_vec(&m)?)?;fs::rename(stage.join(MARK),&prior)?;installed.push(prior);
    for e in &m.entries{if !file_matches(&root,e)?{return Err(fail("post-install verification failed"))}}
    Ok(())
  })(); drop(_guard);
  if let Err(e)=result{let mut recovery_ok=true;for f in installed.iter().rev(){if fs::remove_file(f).is_err(){recovery_ok=false}}for(b,f)in moved.iter().rev(){if fs::rename(b,f).is_err(){recovery_ok=false}}if recovery_ok{let _=fs::remove_file(&lock);return Err(e)}return Err(fail("rollback incomplete; backup and lock retained"))}
  fs::remove_file(&lock)?;Some(backup)
 };
 Ok(Report{release:m.release,files:m.entries.len(),bytes:total,unchanged,changed:changed.len(),backup})
}










pub mod split_release;
pub mod dynamic_plan;
pub mod dynamic_catalog;
pub mod global_v2;
pub mod dynamic_service;
#[cfg(test)] mod dynamic_fixtures;
