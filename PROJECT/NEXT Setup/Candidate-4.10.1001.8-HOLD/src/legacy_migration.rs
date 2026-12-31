//! Narrow 062 combined legacy -> 079 split receipt migration. No service stops,
//! force kills, account changes, or source/live deployment. Elevated caller
//! must authenticate Program Files destination/ACL and SCM quiescence. Windows
//! share-delete-only handles block new old and staged image reads/starts across
//! sessions, remain held through journaled per-file move and rollback.
use super::{Entry,Manifest,R,fail,no_links,norm,valid_hash,validate,unique};
use super::component_package::{install_combined_clean_checked,ShadowplayManifest};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},ffi::c_void,fs::{self,File,OpenOptions},io::{self,Read,Seek,SeekFrom,Write},path::{Path,PathBuf}};
use std::os::windows::{fs::{MetadataExt,OpenOptionsExt},io::AsRawHandle};
const OWNER:&str=".next-setup-owner";
const OWNER_TEXT:&[u8]=b"Duluka Studios ShadowPlay NEXT Setup v1";
const RECORD:&str=".next-image-install.json";
const BUILD_RECORD:&str=".next-build-install.json";
const LOCK:&str=".next-image-install.lock";
const RECEIPT_CAP:u64=16*1024*1024;

#[derive(Debug,Clone,Copy)]
pub struct LegacyPin<'a>{pub receipt_sha:&'a str,pub archive_sha:&'a str,pub channel:&'a str,pub version:&'a str,pub files:usize}
pub const LEGACY_062:LegacyPin<'static>=LegacyPin{
 receipt_sha:"01974994c6684c588b94ffc88c6f20c52786fc2c666e0a24510f165917580ec6",
 archive_sha:"8f587ad30c2aac7418be50de650e96f9cb6c2cf8277ac35607a8260309052873",
 channel:"CBT_TEST",version:"4.10.1001.1",files:1196};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageReceipt{schema:u32,channel:String,archive_sha256:String,manifest:Manifest}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildReceipt{schema:u32,channel:String,archive_sha256:String,base_archive_sha256:String,manifest:ShadowplayManifest}
#[derive(Debug,Serialize)]
pub struct LegacyMigrationReport{pub transaction:PathBuf,pub backup:PathBuf,pub base_files:usize,pub product_files:usize,pub previous_files:usize}
fn hash_bytes(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn bound(p:&Path,cap:u64)->R<Vec<u8>>{
 no_links(p)?;let mut f=OpenOptions::new().read(true).share_mode(1).open(p)?;
 if !f.metadata()?.is_file()||f.metadata()?.len()>cap{return Err(fail("receipt not a bounded regular file"))}
 let mut b=Vec::new();Read::by_ref(&mut f).take(cap+1).read_to_end(&mut b)?;if b.len() as u64>cap{return Err(fail("receipt exceeds limit"))}Ok(b)
}
fn old_receipt(root:&Path,pin:LegacyPin<'_>)->R<(ImageReceipt,Vec<u8>)>{
 no_links(root)?;if !root.is_dir()||root.join(BUILD_RECORD).exists(){return Err(fail("not the legacy combined Product root"))}
 if bound(&root.join(OWNER),512)?!=OWNER_TEXT{return Err(fail("legacy owner marker invalid"))}
 let raw=bound(&root.join(RECORD),RECEIPT_CAP)?;
 if !valid_hash(pin.receipt_sha)||!valid_hash(pin.archive_sha)||!hash_bytes(&raw).eq_ignore_ascii_case(pin.receipt_sha){
  return Err(fail("legacy predecessor receipt is not the independently pinned original"))
 }
 let prior:ImageReceipt=serde_json::from_slice(&raw)?;
 validate(&prior.manifest)?;
 if prior.schema!=1||prior.channel!=pin.channel||!prior.archive_sha256.eq_ignore_ascii_case(pin.archive_sha)||prior.manifest.release!=pin.version||prior.manifest.entries.len()!=pin.files{
  return Err(fail("legacy predecessor channel/build/archive mismatch"))
 }
 Ok((prior,raw))
}
/// UI recognition only. Full payload verification, ACL and runtime exclusion
/// are repeated in elevated migration. Unknown receipts never fall back.
pub fn recognize_062(root:&Path)->R<bool>{
 let raw=bound(&root.join(RECORD),RECEIPT_CAP)?;
 if !hash_bytes(&raw).eq_ignore_ascii_case(LEGACY_062.receipt_sha){return Ok(false)}
 old_receipt(root,LEGACY_062)?;Ok(true)
}
fn metadata_entry(path:&str,b:&[u8])->Entry{Entry{path:path.into(),size:b.len() as u64,sha256:hash_bytes(b)}}
fn expected_map(entries:&[Entry],receipts:&[(&str,&[u8])])->R<BTreeMap<String,Entry>>{
 let mut out=BTreeMap::new();
 for e in entries.iter().cloned().chain(std::iter::once(metadata_entry(OWNER,OWNER_TEXT))).chain(receipts.iter().map(|(p,b)|metadata_entry(p,b))){
  norm(&e.path)?;if !valid_hash(&e.sha256)||out.insert(e.path.to_lowercase(),e).is_some(){return Err(fail("duplicate/invalid migration member"))}
 }
 Ok(out)
}
fn inventory(root:&Path,at:&Path,files:&mut BTreeMap<String,PathBuf>,dirs:&mut Vec<PathBuf>)->R<()>{
 no_links(at)?;if !at.is_dir(){return Err(fail("migration root/dir missing"))}dirs.push(at.to_owned());
 for f in fs::read_dir(at)?{
  let p=f?.path();no_links(&p)?;let m=fs::symlink_metadata(&p)?;
  if m.file_attributes()&0x400!=0{return Err(fail("linked migration entry"))}
  if m.is_dir(){inventory(root,&p,files,dirs)?;}else if m.is_file(){
   let rel=p.strip_prefix(root)?.to_str().ok_or_else(||fail("non-unicode migration member"))?.replace('\\',"/");norm(&rel)?;
   if files.insert(rel.to_lowercase(),p).is_some(){return Err(fail("duplicate migration member"))}
  }else{return Err(fail("unsupported migration member"))}
 }
 Ok(())
}
fn map_names(root:&Path)->R<(BTreeMap<String,PathBuf>,Vec<PathBuf>)>{
 let mut files=BTreeMap::new();let mut dirs=vec![];inventory(root,root,&mut files,&mut dirs)?;Ok((files,dirs))
}
type H=*mut c_void;
#[repr(C)]#[derive(Default)]struct FileInfo{
 attr:u32,creation:[u32;2],access:[u32;2],write:[u32;2],volume:u32,size_high:u32,size_low:u32,links:u32,id_high:u32,id_low:u32
}
#[repr(C)]struct ProcessEntry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,exe:[u16;260]}
#[link(name="kernel32")]unsafe extern "system"{
 fn GetFileInformationByHandle(h:H,info:*mut FileInfo)->i32;
 fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->H;
 fn Process32FirstW(h:H,e:*mut ProcessEntry)->i32;
 fn Process32NextW(h:H,e:*mut ProcessEntry)->i32;
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->H;
 fn QueryFullProcessImageNameW(h:H,flags:u32,path:*mut u16,size:*mut u32)->i32;
 fn CloseHandle(h:H)->i32;
}
struct Handle(H);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct FileIdentity{volume:u32,id_high:u32,id_low:u32,size:u64}
fn file_id(f:&File)->R<FileIdentity>{
 let mut i=FileInfo::default();
 if unsafe{GetFileInformationByHandle(f.as_raw_handle(),&mut i)}==0{return Err(io::Error::last_os_error().into())}
 if i.links!=1||i.attr&(0x400|0x10)!=0{return Err(fail("migration rejects hardlink/reparse/directory identity"))}
 Ok(FileIdentity{volume:i.volume,id_high:i.id_high,id_low:i.id_low,size:((i.size_high as u64)<<32)|i.size_low as u64})
}
fn metadata_id(p:&Path)->R<FileIdentity>{
 no_links(p)?;
 // Access mode 0 requests metadata only: unrelated to read/write file
 // sharing, so this can identify names while our read lock is held.
 let f=OpenOptions::new().read(true).access_mode(0).share_mode(7).custom_flags(0x00200000).open(p)?;
 file_id(&f)
}
fn fold_path(p:&Path)->R<String>{
 let raw=p.to_str().ok_or_else(||fail("non-Unicode process path"))?.replace('/',"\\");Ok(raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_lowercase())
}
fn canonical_fold(p:&Path)->R<String>{fold_path(&p.canonicalize()?)}
fn root_fold(p:&Path)->R<String>{
 if p.exists(){return canonical_fold(p)}
 let parent=p.parent().ok_or_else(||fail("missing process root parent"))?.canonicalize()?;
 fold_path(&parent.join(p.file_name().ok_or_else(||fail("missing process root name"))?))
}
fn under(path:&str,root:&str)->bool{path==root||path.strip_prefix(root).is_some_and(|tail|tail.starts_with('\\'))}
fn process_names(expected:&BTreeMap<String,Entry>)->BTreeSet<String>{
 expected.keys().filter_map(|p|p.rsplit('/').next()).filter(|name|name.ends_with(".exe")).map(str::to_owned).collect()
}
#[derive(Debug,Clone)]pub struct OwnedProcess{pub pid:u32,pub image:PathBuf}
fn owned_processes(root:&Path,expected:&BTreeMap<String,Entry>)->R<Vec<OwnedProcess>>{
 scan_owned(root,&process_names(expected))
}
fn scan_owned(root:&Path,names:&BTreeSet<String>)->R<Vec<OwnedProcess>>{
 let prefix=root_fold(root)?;let mut owned=vec![];
 unsafe{
  let h=CreateToolhelp32Snapshot(2,0);if h as isize == -1 || h.is_null(){return Err(io::Error::last_os_error().into())}let h=Handle(h);
  let mut e:ProcessEntry=std::mem::zeroed();e.size=std::mem::size_of::<ProcessEntry>() as u32;
  if Process32FirstW(h.0,&mut e)==0{return Err(io::Error::last_os_error().into())}
  loop{
   let n=e.exe.iter().position(|c|*c==0).ok_or_else(||fail("unterminated process executable"))?;
   let name=String::from_utf16(&e.exe[..n])?.to_lowercase();
   if names.contains(&name){
    let p=OpenProcess(0x1000,0,e.pid);
    if p.is_null(){return Err(fail("matching Product executable process identity unavailable; close it before migration"))}
    let p=Handle(p);let mut buf=vec![0u16;32768];let mut cap=buf.len() as u32;
    if QueryFullProcessImageNameW(p.0,0,buf.as_mut_ptr(),&mut cap)==0{return Err(fail("matching process path unavailable; migration refused"))}
    let actual=PathBuf::from(String::from_utf16(&buf[..cap as usize])?);
    if under(&fold_path(&actual)?,&prefix)||under(&canonical_fold(&actual)?,&prefix){owned.push(OwnedProcess{pid:e.pid,image:actual});}
   }
   if Process32NextW(h.0,&mut e)==0{let error=io::Error::last_os_error();if error.raw_os_error()!=Some(18){return Err(error.into())}break}
  }
 }
 Ok(owned)
}
fn no_owned_processes(root:&Path,expected:&BTreeMap<String,Entry>)->R<()>{
 require_idle(&owned_processes(root,expected)?)
}
fn require_idle(owned:&[OwnedProcess])->R<()>{
 if !owned.is_empty(){return Err(fail("a Product process is still running; no files changed"))}Ok(())
}
pub fn legacy_owned_processes(root:&Path)->R<Vec<OwnedProcess>>{
 let (r,raw)=old_receipt(root,LEGACY_062)?;owned_processes(root,&expected_map(&r.manifest.entries,&[(RECORD,&raw)])?)
}
// Exact executable basenames from authenticated 062 and 079 manifests. Used
// only to detect orphaned old processes when the branded root is empty.
pub fn prior_retirement_processes(root:&Path)->R<Vec<OwnedProcess>>{
 let names=["launcher.exe","next capture.exe","duluka-capture-manual.exe","duluka-capture-worker.exe","next osc128.exe","next osc.exe","next backend.exe"].into_iter().map(str::to_owned).collect();
 scan_owned(root,&names)
}
pub fn orphan_owned_processes(root:&Path)->R<Vec<OwnedProcess>>{
 let names=["duluka-capture-manual.exe","duluka-capture-worker.exe","ffmpeg.exe","ffprobe.exe","launcher.exe","next attach.exe","next backend.exe","next-capture-cli.exe","next capture.exe","next container.exe","next container user.exe","next container user bootstrap.exe","next gallery provider.exe","next graphics.exe","next helper.exe","next load broker.exe","next osc128.exe","next osc.exe","next setup provisioner.exe","next sphelper.exe","next wbhelper.exe","nvnode.exe","osc adapter.exe","sdk cpu sensors.exe","sdk-presentmon.exe","sdk viewer.exe"].into_iter().map(str::to_owned).collect();
 scan_owned(root,&names)
}
const BASE_079:&str="a3879218917984fad9293c22c8aebcd141a86710476cd25a2c4b4a5a98de7e7c";
const BUILD_079:&str="5fbb915758b1522e7d19825567e57d92e7c85edd816051d536d36f6e6a787a79";
pub fn recognize_079(root:&Path)->R<bool>{
 if !root.join(BUILD_RECORD).is_file(){return Ok(false)}
 let a=bound(&root.join(RECORD),RECEIPT_CAP)?;let b=bound(&root.join(BUILD_RECORD),RECEIPT_CAP)?;
 if hash_bytes(&a)!="b66daa41c2ae1dd0c61b6433680307f3391821c1a9e70ee8d03a964c000f1bcd"||hash_bytes(&b)!="5c8bdf4a7627e24556cf9fd65e2e8dba6573121241d864fbe5693435ba34f2bd"{return Ok(false)}
 new_expected(root,BASE_079,"4.10.1001.1",BUILD_079,"CBTTEST","4.10.1001.1")?;Ok(true)
}
pub fn verify_079_registration_repair<P:Fn(&Path)->R<()>>(root:&Path,protected:P)->R<()>{
 if !recognize_079(root)?{return Err(fail("existing Product receipt is not exact pinned 079"))}
 let (expected,n,m)=new_expected(root,BASE_079,"4.10.1001.1",BUILD_079,"CBTTEST","4.10.1001.1")?;
 if n!=443||m!=719{return Err(fail("existing Product inventory mismatch"))}
 let locked=LockedTree::lock(root,expected,&protected)?;no_owned_processes(root,&locked.expected)?;locked.verify_at(root)?;Ok(())
}#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum MigrationPhase{Initial,Locked,Recheck}
struct Held{_file:File,id:FileIdentity}
struct LockedTree{expected:BTreeMap<String,Entry>,files:BTreeMap<String,Held>,dirs:BTreeSet<String>}
fn relative_dirs(root:&Path,dirs:&[PathBuf])->R<BTreeSet<String>>{
 dirs.iter().filter(|p|p.as_path()!=root).map(|p|{
  let rel=p.strip_prefix(root)?.to_str().ok_or_else(||fail("non-Unicode migration directory"))?.replace('\\',"/");
  norm(&rel)?;Ok(rel)
 }).collect()
}
impl LockedTree{
 fn lock<P>(root:&Path,expected:BTreeMap<String,Entry>,protected:&P)->R<Self> where P:Fn(&Path)->R<()>{
  let (actual,dirs)=map_names(root)?;
  if actual.len()!=expected.len()||actual.keys().any(|k|!expected.contains_key(k)){return Err(fail("migration old/new image has unowned or missing payload files"))}
  for d in &dirs{protected(d)?}
  let dirs=relative_dirs(root,&dirs)?;
  let mut files=BTreeMap::new();
  for (key,e) in &expected{
   let p=actual.get(key).ok_or_else(||fail("missing migration payload"))?;
   let rel=p.strip_prefix(root)?.to_str().ok_or_else(||fail("non-Unicode member"))?.replace('\\',"/");
   if rel!=e.path{return Err(fail("migration member path case/identity mismatch"))}
   protected(p)?;no_links(p)?;
   // FILE_SHARE_DELETE only: no other new read/write or execute can open
   // this payload until transaction finishes; individual file rename is
   // permitted. Directory rename with child handles is NOT supported.
   let mut file=OpenOptions::new().read(true).share_mode(4).custom_flags(0x00200000).open(p)?;
   let id=file_id(&file)?;if id.size!=e.size{return Err(fail("migration member size mismatch"))}
   file.seek(SeekFrom::Start(0))?;let mut sha=Sha256::new();io::copy(&mut file,&mut sha)?;
   if !format!("{:x}",sha.finalize()).eq_ignore_ascii_case(&e.sha256){return Err(fail("migration member SHA-256 mismatch"))}
   files.insert(key.clone(),Held{_file:file,id});
  }
  let result=Self{expected,files,dirs};result.verify_at(root)?;Ok(result)
 }
 fn verify_at(&self,root:&Path)->R<()>{
  let (actual,dirs)=map_names(root)?;
  if relative_dirs(root,&dirs)?!=self.dirs||actual.len()!=self.files.len()||actual.keys().any(|k|!self.files.contains_key(k)){return Err(fail("migration layout changed while locked"))}
  for (key,held) in &self.files{
   let p=actual.get(key).ok_or_else(||fail("migration member disappeared"))?;
   let rel=p.strip_prefix(root)?.to_str().ok_or_else(||fail("non-Unicode member"))?.replace('\\',"/");
   if rel!=self.expected[key].path||metadata_id(p)?!=held.id{return Err(fail("migration locked member identity changed"))}
  }
  Ok(())
 }
 fn create_dirs<P>(&self,root:&Path,protected:&P)->R<()> where P:Fn(&Path)->R<()>{
  no_links(root)?;fs::create_dir(root)?;protected(root)?;
  for rel in &self.dirs{
   let p=root.join(norm(rel)?);no_links(&p)?;fs::create_dir_all(&p)?;no_links(&p)?;protected(&p)?;
  }
  Ok(())
 }
 fn move_one(&self,key:&str,from:&Path,to:&Path)->R<()>{
  let entry=self.expected.get(key).ok_or_else(||fail("unknown move member"))?;
  let rel=norm(&entry.path)?;let a=from.join(&rel);let b=to.join(&rel);no_links(&a)?;no_links(&b)?;
  if b.exists()||metadata_id(&a)?!=self.files[key].id{return Err(fail("migration move source/destination identity changed"))}
  fs::rename(&a,&b)?;
  Ok(())
 }
 fn verify_move(&self,key:&str,at:&Path)->R<()>{
  if metadata_id(&at.join(norm(&self.expected[key].path)?))?!=self.files[key].id{return Err(fail("moved image file identity changed"))}Ok(())
 }
 // Old Build receipt must be withdrawn first, and authenticated new
 // receipts appear last only after moving every validated payload file.
 fn move_order(&self,old:bool)->Vec<String>{
  let mut keys:Vec<String>=self.expected.keys().filter(|k|*k!=OWNER&&*k!=RECORD&&*k!=BUILD_RECORD).cloned().collect();
  if old{keys.insert(0,OWNER.into());keys.insert(0,RECORD.into());}
  else{keys.push(OWNER.into());keys.push(RECORD.into());keys.push(BUILD_RECORD.into());}
  keys
 }
}
fn new_expected(root:&Path,base_sha:&str,base_version:&str,build_sha:&str,channel:&str,release:&str)->R<(BTreeMap<String,Entry>,usize,usize)>{
 if bound(&root.join(OWNER),512)?!=OWNER_TEXT{return Err(fail("staged Product owner invalid"))}
 let a=bound(&root.join(RECORD),RECEIPT_CAP)?;let b=bound(&root.join(BUILD_RECORD),RECEIPT_CAP)?;
 let base:ImageReceipt=serde_json::from_slice(&a)?;let build:BuildReceipt=serde_json::from_slice(&b)?;
 validate(&base.manifest)?;
 let common=Manifest{schema_version:build.manifest.schema_version,product:build.manifest.product.clone(),release:build.manifest.release.clone(),entries:build.manifest.entries.clone()};
 validate(&common)?;
 if base.schema!=1||base.channel!="GLOBAL"||!base.archive_sha256.eq_ignore_ascii_case(base_sha)||base.manifest.release!=base_version||
 build.schema!=1||build.channel!=channel||!build.archive_sha256.eq_ignore_ascii_case(build_sha)||!build.base_archive_sha256.eq_ignore_ascii_case(base_sha)||
 build.manifest.channel!=channel||build.manifest.release!=release||build.manifest.required_base_version!=base_version||
 build.manifest.package_kind!="shadowplay"{
  return Err(fail("staged new receipt does not match immutable destination release pin"))
 }
 let n=base.manifest.entries.len();let m=build.manifest.entries.len();
 let mut all=base.manifest.entries;all.extend(build.manifest.entries);
 Ok((expected_map(&all,&[(RECORD,&a),(BUILD_RECORD,&b)])?,n,m))
}
fn log(f:&mut File,state:&str)->R<()>{writeln!(f,"{state}")?;f.sync_all()?;Ok(())}
/// Complete replacement for one independently authenticated legacy image.
/// No arbitrary channel/version migration and no live service shutdown.
/// Callback Q must independently verify SCM is Fresh/owned stopped/DEV only.
/// P verifies root and every member ACL; V invokes pinned new Provisioner
/// while staging is private and before exclusive read locks are taken.
/// In-flight errors preserve old image exactly or retain the lock/journal for
/// explicit recovery. The old backup is never silently deleted.
pub fn migrate_legacy_with_shutdown<Q,P,V,F>(
 root:&Path,old_pin:LegacyPin<'_>,base_archive:&Path,base_sha:&str,base_version:&str,
 build_archive:&Path,build_sha:&str,channel:&str,release:&str,
 quiescent:Q,protected:P,verify:V,postcheck:F
)->R<LegacyMigrationReport>
where Q:FnMut(MigrationPhase,&[OwnedProcess])->R<()>,P:Fn(&Path)->R<()>,V:Fn(&Path)->R<()>,F:FnOnce(&Path)->R<()>{
 migrate_checked(root,old_pin,base_archive,base_sha,base_version,build_archive,build_sha,channel,release,
   quiescent,protected,verify,postcheck,owned_processes)
}
// Private seam for tests with synthetic process observations. The public API
// always uses the Windows scanner, including both checks under file locks.
fn migrate_checked<Q,P,V,F>(
 root:&Path,old_pin:LegacyPin<'_>,base_archive:&Path,base_sha:&str,base_version:&str,
 build_archive:&Path,build_sha:&str,channel:&str,release:&str,
 mut quiescent:Q,protected:P,verify:V,postcheck:F,
 scan:impl Fn(&Path,&BTreeMap<String,Entry>)->R<Vec<OwnedProcess>>
)->R<LegacyMigrationReport>
where Q:FnMut(MigrationPhase,&[OwnedProcess])->R<()>,P:Fn(&Path)->R<()>,V:Fn(&Path)->R<()>,F:FnOnce(&Path)->R<()>{
 if channel!="CBTTEST"||old_pin.channel!="CBT_TEST"||release!=old_pin.version||base_version!=release||!valid_hash(base_sha)||!valid_hash(build_sha)||!root.is_absolute(){return Err(fail("unsupported legacy migration release pin"))}
 no_links(root)?;no_links(base_archive)?;no_links(build_archive)?;
 let parent=root.parent().ok_or_else(||fail("legacy migration parent required"))?.canonicalize()?;
 let root=parent.join(root.file_name().ok_or_else(||fail("legacy root filename required"))?);
 protected(&parent)?;protected(&root)?;
 let (old,raw)=old_receipt(&root,old_pin)?;
 let old_expected=expected_map(&old.manifest.entries,&[(RECORD,&raw)])?;
 // Cheap no-process check first; exclusive locks and a second complete
 // cross-session process audit later close the race.
 let initial=scan(&root,&old_expected)?;quiescent(MigrationPhase::Initial,&initial)?;
 let lock_path=parent.join(LOCK);no_links(&lock_path)?;
 let lock=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&lock_path)?;
 let mut recovery=false;
 let result=(||->R<LegacyMigrationReport>{
  let txn=unique(&parent,"legacy-migration")?;protected(&txn)?;
  let staged=txn.join("new");let backup=txn.join("previous-062");
  let mut journal=OpenOptions::new().create_new(true).append(true).share_mode(1).open(txn.join("transaction.log"))?;
  log(&mut journal,"STAGING")?;
  // Full regular component transaction into a protected sibling, not live.
  let built=install_combined_clean_checked(base_archive,base_sha,base_version,build_archive,build_sha,channel,release,&staged,|p|verify(p),|p|verify(p))?;
  let (new_expected,base_files,product_files)=new_expected(&staged,base_sha,base_version,build_sha,channel,release)?;
  if base_files!=built.base_files||product_files!=built.product_files{return Err(fail("staged split inventory mismatch"))}
  // Both complete images locked before moving either. Any direct old/new
  // executable launch fails at the kernel file sharing boundary.
  let old_locked=LockedTree::lock(&root,old_expected, &protected)?;
  let new_locked=LockedTree::lock(&staged,new_expected,&protected)?;
  old_locked.verify_at(&root)?;new_locked.verify_at(&staged)?;let owned=scan(&root,&old_locked.expected)?;quiescent(MigrationPhase::Locked,&owned)?;
  require_idle(&scan(&root,&old_locked.expected)?)?;require_idle(&scan(&staged,&new_locked.expected)?)?;
    log(&mut journal,"PREPARED_LOCKED_NO_PRODUCT_PROCESSES")?;
  let old_dirs=txn.join("previous-empty-directory-tree");let failed_dirs=txn.join("failed-empty-directory-tree");
  let mut old_moved=Vec::<String>::new();let mut new_moved=Vec::<String>::new();
  let mut old_dirs_moved=false;let mut new_root_created=false;
  let moving=(||->R<()>{
   old_locked.create_dirs(&backup,&protected)?;
   for key in old_locked.move_order(true){
    log(&mut journal,&format!("MOVE_OLD {}",old_locked.expected[&key].path))?;
    old_locked.move_one(&key,&root,&backup)?;
    old_moved.push(key.clone());old_locked.verify_move(&key,&backup)?;
   }
   old_locked.verify_at(&backup)?;
   let (remaining,_)=map_names(&root)?;if !remaining.is_empty(){return Err(fail("legacy root gained a file; migration refused"))}
   // No open file remains inside this old directory tree. Preserve original
   // directory ACL/identity objects separately for exact rollback.
   log(&mut journal,"MOVING_EMPTY_LEGACY_DIRECTORY_TREE")?;
   fs::rename(&root,&old_dirs)?;old_dirs_moved=true;
   log(&mut journal,"CREATING_NEW_DIRECTORY_TREE")?;
   // Mark immediately after create so rollback can preserve even partial
   // directory construction. Every path belongs to new staged inventory.
   fs::create_dir(&root)?;new_root_created=true;protected(&root)?;
   for rel in &new_locked.dirs{let p=root.join(norm(rel)?);no_links(&p)?;fs::create_dir_all(&p)?;no_links(&p)?;protected(&p)?}
   quiescent(MigrationPhase::Recheck,&[])?;
   for key in new_locked.move_order(false){
    log(&mut journal,&format!("MOVE_NEW {}",new_locked.expected[&key].path))?;
    new_locked.move_one(&key,&staged,&root)?;
    new_moved.push(key.clone());new_locked.verify_move(&key,&root)?;
   }
   log(&mut journal,"PROMOTED_BOTH_RECEIPTS")?;
   new_locked.verify_at(&root)?;old_locked.verify_at(&backup)?;quiescent(MigrationPhase::Recheck,&[])?;
   // Incoming files cannot be opened/launched yet; callback is metadata only.
   postcheck(&root)?;new_locked.verify_at(&root)?;old_locked.verify_at(&backup)?;quiescent(MigrationPhase::Recheck,&[])?;
   log(&mut journal,"VERIFIED")?;Ok(())
  })();
  if let Err(e)=moving{
   let rolled=(||->R<()>{
    // Both old/new files still locked. Do not repair underneath changed SCM
    // ownership; retain journal/lock for explicit recovery if this fails.
    quiescent(MigrationPhase::Recheck,&[])?;log(&mut journal,"ROLLING_BACK")?;
    for key in new_moved.iter().rev(){new_locked.move_one(key,&root,&staged)?;new_locked.verify_move(key,&staged)?}
    if new_root_created{
     let (remaining,_)=map_names(&root)?;if !remaining.is_empty(){return Err(fail("new root still contains files during rollback"))}
     fs::rename(&root,&failed_dirs)?;
    }
    if old_dirs_moved{fs::rename(&old_dirs,&root)?;}
    // Original directory tree preserved. The old receipt returns last.
    for key in old_moved.iter().rev(){old_locked.move_one(key,&backup,&root)?;old_locked.verify_move(key,&root)?}
    old_locked.verify_at(&root)?;new_locked.verify_at(&staged)?;
    log(&mut journal,"ROLLED_BACK")?;Ok(())
   })();
   if rolled.is_err(){recovery=true;let _=log(&mut journal,"RECOVERY_REQUIRED");return Err(e)}
   return Err(e)
  }
Ok(LegacyMigrationReport{transaction:txn,backup,base_files,product_files,previous_files:old_pin.files})
 })();
 drop(lock);
 if recovery{return Err(fail("Legacy migration recovery required; retain protected transaction lock/journal and backups"))}
 fs::remove_file(&lock_path)?;
 result
}

/// Fixture/read-only caller variant requires all Product processes already
/// closed. Production uses migrate_legacy_with_shutdown with a narrow SCM
/// callback, which is invoked only after both exact images are locked.
pub fn migrate_legacy_combined_checked<Q,P,V,F>(
 root:&Path,old_pin:LegacyPin<'_>,base_archive:&Path,base_sha:&str,base_version:&str,
 build_archive:&Path,build_sha:&str,channel:&str,release:&str,
 mut quiescent:Q,protected:P,verify:V,postcheck:F
)->R<LegacyMigrationReport> where Q:FnMut()->R<()>,P:Fn(&Path)->R<()>,V:Fn(&Path)->R<()>,F:FnOnce(&Path)->R<()>{
 migrate_legacy_with_shutdown(root,old_pin,base_archive,base_sha,base_version,build_archive,build_sha,channel,release,
  |_,owned|{require_idle(owned)?;quiescent()},protected,verify,postcheck)
}
#[cfg(test)]mod tests{
 use super::*;
 use std::process::{Command,Stdio};
 fn fixture_root()->PathBuf{
  let t=std::env::temp_dir();unique(&t,"legacy-probe").unwrap()
 }
 #[test]fn exact_locked_tree_denies_reads_launches_and_allows_checked_member_move(){
  let t=fixture_root();let root=t.join("root");fs::create_dir(&root).unwrap();
  // Current test image is trusted fixture, --list runs no fixture tests.
  let exe=root.join("fixture.exe");fs::copy(std::env::current_exe().unwrap(),&exe).unwrap();
  let bytes=fs::read(&exe).unwrap();let entries=[metadata_entry("fixture.exe",&bytes)];
  fs::write(root.join(OWNER),OWNER_TEXT).unwrap();
  let expected=expected_map(&entries,&[]).unwrap();
  let held=LockedTree::lock(&root,expected,&|_|Ok(())).unwrap();
  assert!(File::open(&exe).is_err());assert!(Command::new(&exe).arg("--list").stdout(Stdio::null()).stderr(Stdio::null()).status().is_err());
  let backup=t.join("backup");held.create_dirs(&backup,&|_|Ok(())).unwrap();for key in held.expected.keys(){held.move_one(key,&root,&backup).unwrap();}held.verify_at(&backup).unwrap();fs::rename(&root,t.join("empty-root")).unwrap();
  drop(held);assert!(Command::new(backup.join("fixture.exe")).arg("--list").stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success());
 }
 #[test]fn unknown_payload_and_tamper_are_rejected_before_move(){
  let t=fixture_root();let root=t.join("root");fs::create_dir(&root).unwrap();fs::write(root.join(OWNER),OWNER_TEXT).unwrap();fs::write(root.join("known.txt"),b"old").unwrap();
  let expected=||expected_map(&[metadata_entry("known.txt",b"old")],&[]).unwrap();
  fs::write(root.join("foreign.txt"),b"foreign").unwrap();assert!(LockedTree::lock(&root,expected(),&|_|Ok(())).is_err());
  fs::remove_file(root.join("foreign.txt")).unwrap();fs::write(root.join("known.txt"),b"bad").unwrap();assert!(LockedTree::lock(&root,expected(),&|_|Ok(())).is_err());assert_eq!(fs::read(root.join("known.txt")).unwrap(),b"bad");
 }
 #[test]fn hardlink_alias_is_rejected(){
  let t=fixture_root();let root=t.join("root");fs::create_dir(&root).unwrap();fs::write(root.join(OWNER),OWNER_TEXT).unwrap();fs::write(root.join("known.txt"),b"old").unwrap();
  fs::hard_link(root.join("known.txt"),t.join("alias")).unwrap();
  assert!(LockedTree::lock(&root,expected_map(&[metadata_entry("known.txt",b"old")],&[]).unwrap(),&|_|Ok(())).is_err());
 }
}

#[cfg(test)]
#[path = "../tests/support/legacy_transactions.rs"]
mod legacy_transactions;
