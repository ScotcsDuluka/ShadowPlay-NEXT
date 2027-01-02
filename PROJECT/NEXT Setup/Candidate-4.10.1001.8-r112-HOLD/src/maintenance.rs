 //! Isolated 093 maintenance sibling and normal ARP registration. No silent
 //! uninstall, no Shared LocalService write grant, no private signing key.
 use std::{ffi::c_void,fs::{self,OpenOptions},io::{self,Write},os::windows::fs::OpenOptionsExt,path::{Path,PathBuf},ptr};
 use sha2::{Digest,Sha256};
 use super::{R,fail,no_links,identity_writer as w};
 const EXE:&str="NEXT Uninstall.exe";
 const KEY:&str=r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\ShadowPlay NEXT";
 const PUBLISHER:&str="Duluka Studios\u{2122}";
 const BYTES:&[u8]=include_bytes!(concat!(env!("OUT_DIR"),"/next-uninstall.exe"));
 const PIN:Option<&str>=option_env!("NEXT_SETUP_UNINSTALLER_SHA256");
 pub fn verify_embedded_maintenance()->R<()>{
 let pin=PIN.ok_or_else(||fail("maintenance digest not pinned"))?;
 if BYTES.is_empty()||pin.len()!=64||!pin.bytes().all(|b|b.is_ascii_hexdigit())||!format!("{:x}",Sha256::digest(BYTES)).eq_ignore_ascii_case(pin){return Err(fail("maintenance embedded binary missing or SHA mismatch"))}Ok(())
 }
 fn expected_path(root:&Path)->R<PathBuf>{w::production_root(root)?;let parent=root.parent().ok_or_else(||fail("missing trusted company folder"))?;no_links(parent)?;w::protected(parent,false)?;Ok(parent.join(EXE))}
 const RC103:&str="5affeca43a147971de1a9a837f8ccea5ca7e90e18b02f74e430ce3bdb3437f8d";
 fn file_pin(path:&Path)->R<String>{
    let mut f=super::identity_transaction::open_maintenance_file(path)?;
    if !(1..=32*1024*1024).contains(&f.metadata()?.len()){return Err(fail("Maintenance size invalid"))}
    let mut h=Sha256::new();io::copy(&mut f,&mut h)?;
    Ok(format!("{:x}",h.finalize()))
 }
 fn verify_file(path:&Path)->R<()>{
    w::protected(path,false)?;
    if Some(file_pin(path)?.as_str())!=PIN{return Err(fail("protected maintenance sibling SHA mismatch"))}
    Ok(())
 }
 // Only the exact shipped RC103 sibling of a registered, verified predecessor
 // can migrate. Never launch it as the new maintenance program.
 fn legacy_sibling(root:&Path,previous:Option<&str>)->R<bool>{
    let Some(old)=previous else{return Ok(false)};
    let path=expected_path(root)?;
    if !path.try_exists()?||PIN==Some(RC103){return Ok(false)}
    w::protected(&path,false)?;
    if file_pin(&path)?!=RC103{return Ok(false)}
    verify_arp_at(hklm(),KEY,&arp_values(root,&path,old)?)?;
    Ok(true)
 }
 fn retain_rc103(path:&Path,backup:&Path)->R<()>{
    no_links(path)?;no_links(backup)?;
    if file_pin(path)?!=RC103{return Err(fail("Prior maintenance identity changed"))}
    let (from,to)=(wide_path(path),wide_path(backup));
    if unsafe{windows_sys::Win32::Storage::FileSystem::MoveFileExW(from.as_ptr(),to.as_ptr(),8)}==0 {
       return Err(io::Error::last_os_error().into())
    }
    if file_pin(backup)?!=RC103{return Err(fail("Preserved maintenance readback failed"))}
    Ok(())
 }
 #[derive(Debug)]pub struct Prepared{path:PathBuf,newly_created:bool}
 // New sibling may be staged before image transaction. Only exact existing
 // sibling reused. Different binary is never silently replaced.
 pub fn preflight(root:&Path,version:&str)->R<()>{
 verify_embedded_maintenance()?;let path=expected_path(root)?;check_arp(root,&path,version)?;
 if path.try_exists()?{verify_file(&path)?}Ok(())
 }
 // Only the exact signed predecessor or target display version is accepted.
 fn transition_version(previous:Option<&str>,target:&str)->R<()> {let target=crate::dynamic_plan::Version::parse(target).map_err(fail)?;if let Some(p)=previous{if crate::dynamic_plan::Version::parse(p).map_err(fail)?>target{return Err(fail("ARP downgrade refused"))}}Ok(())}
 pub fn preflight_transition(root:&Path,version:&str,previous:Option<&str>,installed:bool)->R<bool>{
    transition_version(previous,version)?;
    verify_embedded_maintenance()?;
    if installed && legacy_sibling(root,previous)?{return Ok(true)}
    match preflight(root,version){
        Ok(())=>Ok(false),
        Err(e)=>match previous{Some(old)if old!=version=>preflight(root,old).map(|_|false),_=>Err(e)}
    }
 }
 pub fn activate_transition(root:&Path,version:&str,previous:Option<&str>,installed:bool)->R<()>{
  let path=expected_path(root)?;
  if preflight_transition(root,version,previous,installed)?{
    // Only the post-COMMITTED activation owner can get here. A cut before
    // the move leaves the exact predecessor. A cut after it leaves the ARP
    // pointer and no sibling, so prepare() resumes with create-new semantics.
    let saved=super::unique(path.parent().ok_or("missing company parent")?,"retained-rc103")?;
    w::protected(&saved,false)?;
    retain_rc103(&path,&saved.join(EXE))?;
  }
  if check_arp(root,&path,version).is_ok(){return prepare(root,version)?.register(root,version)}
  let old=previous.ok_or_else(||fail("ARP predecessor unavailable"))?;
  let prepared=prepare(root,old)?;prepared.verify()?;
  let prior=arp_values(root,&path,old)?;let next=arp_values(root,&path,version)?;
  if !super::windows_preflight::is_elevated()?{return Err(fail("ARP registration requires elevated Setup"))}
  apply_arp_atomic(hklm(),KEY,&next,Some(&prior),|_|Ok(()))
 }
 pub fn prepare(root:&Path,version:&str)->R<Prepared>{
 verify_embedded_maintenance()?;let path=expected_path(root)?;check_arp(root,&path,version)?;
 match fs::symlink_metadata(&path){
 Ok(_)=>{verify_file(&path)?;return Ok(Prepared{path,newly_created:false})},
 Err(e)if e.kind()==io::ErrorKind::NotFound=>(),Err(e)=>return Err(e.into())}
 let parent=path.parent().ok_or_else(||fail("missing company parent"))?;
 let stage=super::unique(parent,"uninstall-stage")?;w::protected(&stage,false)?;
 let temp=stage.join(EXE);let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&temp)?;
 f.write_all(BYTES)?;f.sync_all()?;drop(f);verify_file(&temp)?;
 let a=wide_path(&temp);let b=wide_path(&path);
 // No replace-existing flags: collision or foreign destination fails closed.
 let res=unsafe{windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(),b.as_ptr(),8)};
 if res==0{return Err(io::Error::last_os_error().into())}
 verify_file(&path)?;fs::remove_dir(&stage)?;Ok(Prepared{path,newly_created:true})
 }
 impl Prepared{
 pub fn rollback_before_image_commit(&self)->R<()>{
 if self.newly_created{if self.path.parent().ok_or_else(||fail("missing maintenance parent"))?.join(".next-image-install.lock").exists(){return Err(fail("image recovery lock retained: preserve maintenance binary for recovery"))}verify_file(&self.path)?;fs::remove_file(&self.path)?}Ok(())
 }
 pub fn verify(&self)->R<()>{verify_file(&self.path)}
 pub fn register(&self,root:&Path,version:&str)->R<()>{self.verify()?;if self.path.to_string_lossy().to_lowercase()!=expected_path(root)?.to_string_lossy().to_lowercase(){return Err(fail("maintenance path changed"))}register_arp(root,&self.path,version)}
 }
 use std::os::windows::ffi::OsStrExt;
 fn wide_path(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
 fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
 fn plain(p:&Path)->R<String>{let p=p.to_str().ok_or_else(||fail("non-Unicode install path"))?;Ok(p.strip_prefix(r"\\?\").unwrap_or(p).to_owned())}
 fn arp_values(root:&Path,path:&Path,version:&str)->R<Vec<(&'static str,String)>>{
 if !super::v_ok(version){return Err(fail("invalid maintenance display version"))}
 let loc=plain(root)?;let exe=plain(path)?;if loc.contains('"')||exe.contains('"'){return Err(fail("invalid fixed installation path"))}
 Ok(vec![("DisplayName","ShadowPlay NEXT".into()),("DisplayVersion",version.into()),("Publisher",PUBLISHER.into()),("InstallLocation",loc),("UninstallString",format!("\"{exe}\" --from=control-panel --lane=product"))])
 }
 type H=*mut c_void;
 #[link(name="advapi32")]unsafe extern "system"{
 fn RegCreateKeyTransactedW(key:H,sub:*const u16,reserved:u32,class:*mut u16,options:u32,access:u32,sa:H,result:*mut H,disposition:*mut u32,transaction:H,extended:*mut c_void)->i32;
 fn RegCloseKey(key:H)->i32;fn RegOpenKeyExW(key:H,sub:*const u16,options:u32,access:u32,result:*mut H)->i32;
 fn RegSetValueExW(key:H,name:*const u16,reserved:u32,kind:u32,bytes:*const u8,len:u32)->i32;
 fn RegQueryValueExW(key:H,name:*const u16,reserved:*mut u32,kind:*mut u32,bytes:*mut u8,len:*mut u32)->i32;
 #[cfg(test)]fn RegDeleteKeyExW(key:H,sub:*const u16,access:u32,reserved:u32)->i32;
 }
 // Registry publication uses KTM/TxR, not the unrelated filesystem TxF.
 // A crash before CommitTransaction leaves no partially published ARP key.
 // No fallback to ordinary writes: unavailable TxR keeps activation pending.
 #[link(name="ktmw32")]unsafe extern "system"{
 fn CreateTransaction(sa:H,uow:H,options:u32,isolation_level:u32,isolation_flags:u32,timeout:u32,description:*const u16)->H;
 fn CommitTransaction(transaction:H)->i32;
 fn RollbackTransaction(transaction:H)->i32;
 }
 struct RegistryTransaction{handle:H,committed:bool}
 impl RegistryTransaction{
 fn new()->R<Self>{
 let h=unsafe{CreateTransaction(ptr::null_mut(),ptr::null_mut(),0,0,0,0,ptr::null())};
 if h.is_null()||h as isize == -1{return Err(io::Error::last_os_error().into())}
 Ok(Self{handle:h,committed:false})
 }
 fn commit(&mut self)->R<()>{
 if unsafe{CommitTransaction(self.handle)}==0{return Err(io::Error::last_os_error().into())}
 self.committed=true;Ok(())
 }
 }
 impl Drop for RegistryTransaction{
 fn drop(&mut self){unsafe{
 if !self.committed{RollbackTransaction(self.handle);}
 windows_sys::Win32::Foundation::CloseHandle(self.handle);
 }}
 }
 fn hklm()->H{0x80000002u32 as i32 as isize as H}
 struct KeyHandle(H);impl Drop for KeyHandle{fn drop(&mut self){unsafe{RegCloseKey(self.0);}}}
 fn error(code:i32)->Box<dyn std::error::Error>{io::Error::from_raw_os_error(code).into()}
 fn read_sz(key:H,name:&str)->R<Option<String>> {
 let mut len=0u32;let mut kind=0u32;let name=wide(name);
 let rc=unsafe{RegQueryValueExW(key,name.as_ptr(),ptr::null_mut(),&mut kind,ptr::null_mut(),&mut len)};
 if rc==2{return Ok(None)}if rc!=0{return Err(error(rc))}
 if kind!=1||len==0||len>32768||len%2!=0{return Err(fail("unexpected ARP registration value type"))}
 let mut value=vec![0u16;len as usize/2];let rc=unsafe{RegQueryValueExW(key,name.as_ptr(),ptr::null_mut(),&mut kind,value.as_mut_ptr().cast(),&mut len)};if rc!=0{return Err(error(rc))}
 if kind!=1||len as usize!=value.len()*2||value.last()!=Some(&0)||value[..value.len()-1].contains(&0){return Err(fail("invalid ARP string"))}Ok(Some(String::from_utf16(&value[..value.len()-1])?))
 }
   fn validate_existing<F>(values:&[(&str,String)],mut read:F)->R<()> where F:FnMut(&str)->R<Option<String>>{
 for n in ["QuietUninstallString","ModifyPath","RepairPath"]{if read(n)?.is_some(){return Err(fail("unexpected legacy silent/maintenance ARP action; do not overwrite"))}}
 for(name,value)in values{if read(name)?.as_deref()!=Some(value.as_str()){return Err(fail("existing ARP registration differs; do not overwrite"))}}Ok(())
 }
 fn matches_arp(key:H,values:&[(&str,String)])->R<()>{validate_existing(values,|n|read_sz(key,n))}
// An intact exact uninstall registration can survive deletion of Program Files.
 // This can authorize a display version transition only, never a payload.
 pub fn orphan_display_version(root:&Path,target:&str)->R<Option<String>>{
    let path=expected_path(root)?;
    let mut h=ptr::null_mut();
    let rc=unsafe{RegOpenKeyExW(hklm(),wide(KEY).as_ptr(),0,0x0100|1,&mut h)};
    if rc==2{return Ok(None)}
    if rc!=0{return Err(error(rc))}
    let key=KeyHandle(h);
    let old=read_sz(key.0,"DisplayVersion")?.ok_or("Missing orphan display version")?;
    transition_version(Some(&old),target)?;
    matches_arp(key.0,&arp_values(root,&path,&old)?)?;
    Ok(Some(old))
 }
fn check_arp(root:&Path,path:&Path,version:&str)->R<()>{
 let values=arp_values(root,path,version)?;let hklm=0x80000002u32 as i32 as isize as H;let sub=wide(KEY);let mut h=ptr::null_mut();
 let rc=unsafe{RegOpenKeyExW(hklm,sub.as_ptr(),0,0x0100|1,&mut h)};
 if rc==2{return Ok(())}if rc!=0{return Err(error(rc))}let key=KeyHandle(h);matches_arp(key.0,&values)
 }
 // Open the committed key independently, require its whole expected identity.
 // Unlike preflight, a missing key is never a successful post-commit readback.
 fn verify_arp_at(hive:H,sub:&str,values:&[(&str,String)])->R<()>{
 let mut h=ptr::null_mut();let name=wide(sub);
 let rc=unsafe{RegOpenKeyExW(hive,name.as_ptr(),0,0x0100|1,&mut h)};
 if rc!=0{return Err(error(rc))}let key=KeyHandle(h);matches_arp(key.0,values)
 }
 fn set_arp_value(h:H,name:&str,value:&str)->R<()>{
 let w=wide(value);
 let rc=unsafe{RegSetValueExW(h,wide(name).as_ptr(),0,1,w.as_ptr().cast(),(w.len()*2)as u32)};
 if rc!=0{return Err(error(rc))}Ok(())
 }
 // The hook only allows fixture fault injection; production supplies a no-op.
 fn apply_arp_atomic(
     hive:H,sub:&str,values:&[(&str,String)],previous:Option<&[(&str,String)]>,
     mut checkpoint:impl FnMut(usize)->R<()>
 )->R<()>{
 let mut transaction=RegistryTransaction::new()?;
 let (mut h,mut disp)=(ptr::null_mut(),0u32);let name=wide(sub);
 let rc=unsafe{RegCreateKeyTransactedW(hive,name.as_ptr(),0,ptr::null_mut(),0,0x0100|1|2,ptr::null_mut(),&mut h,&mut disp,transaction.handle,ptr::null_mut())};
 if rc!=0{return Err(error(rc))}let key=KeyHandle(h);
 checkpoint(0)?;
 match disp{
  1=>{for (i,(n,v)) in values.iter().enumerate(){set_arp_value(key.0,n,v)?;checkpoint(i+1)?;}},
  2=>{
   // Never adopt or repair a partial/foreign key, even during cold recovery.
   // Only a complete current identity or exact signed predecessor is legal.
   if let Err(e)=matches_arp(key.0,values){
    let old=previous.ok_or(e)?;matches_arp(key.0,old)?;
    let version=values.iter().find(|(n,_)|*n=="DisplayVersion").ok_or_else(||fail("Missing ARP target version"))?;
    set_arp_value(key.0,version.0,&version.1)?;checkpoint(1)?;
   }
  }
  _=>return Err(fail("unknown ARP creation disposition"))
 }
 matches_arp(key.0,values)?;checkpoint(values.len()+1)?;
 // Commit while the transacted key still exists. A failed write/validation or
 // aborted process leaves transaction rollback to KTM, never deletes live keys.
 transaction.commit()?;
 drop(key);
 verify_arp_at(hive,sub,values)
 }
fn register_arp(root:&Path,path:&Path,version:&str)->R<()>{
 if !super::windows_preflight::is_elevated()?{return Err(fail("ARP registration requires elevated Setup"))}
 let values=arp_values(root,path,version)?;
 apply_arp_atomic(hklm(),KEY,&values,None,|_|Ok(()))
 }
 #[cfg(test)]mod tests{
 use super::*;
 fn fixture_hive()->H{0x80000001u32 as i32 as isize as H}
 fn fixture_values(version:&str)->Vec<(&'static str,String)>{
  let root=Path::new(r"C:\fixture\ShadowPlay NEXT");
  arp_values(root,&root.parent().unwrap().join(EXE),version).unwrap()
 }
 fn fixture_name()->String{
  format!(r"Software\Ajaw_NEXT_ARP_A02_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())
 }
 fn fixture_absent(sub:&str)->bool{
  let mut h=ptr::null_mut();let rc=unsafe{RegOpenKeyExW(fixture_hive(),wide(sub).as_ptr(),0,0x0100|1,&mut h)};
  if rc==0{drop(KeyHandle(h));}else if rc!=2{panic!("Fixture open failed: {rc}");}
  rc==2
 }
 fn fixture_delete(sub:&str){
  assert!(sub.starts_with(r"Software\Ajaw_NEXT_ARP_A02_"));
  let rc=unsafe{RegDeleteKeyExW(fixture_hive(),wide(sub).as_ptr(),0x0100,0)};
  assert!(rc==0||rc==2,"fixture deletion failed: {rc}");
 }
 #[test]fn a02_crash_child(){
  let Ok(sub)=std::env::var("AJAW_A02_FIXTURE") else{return};
  assert!(sub.starts_with(r"Software\Ajaw_NEXT_ARP_A02_"));
  assert!(sub[r"Software\Ajaw_NEXT_ARP_A02_".len()..].chars().all(|c|c.is_ascii_digit()||c=='_'));
  let cut=std::env::var("AJAW_A02_CUT").unwrap().parse::<usize>().unwrap();
  assert!(cut<=6);
  let update=std::env::var("AJAW_A02_UPDATE").as_deref()==Ok("1");
  let new=fixture_values("4.10.1001.2");let old=fixture_values("4.10.1001.1");
  apply_arp_atomic(fixture_hive(),&sub,&new,update.then_some(old.as_slice()),|point|{
   // Terminate process without Rust Drop so only registry transaction recovery
   // can discard the incomplete operation.
   if point==cut{std::process::exit(91)}Ok(())
  }).unwrap();
  panic!("Fixture crash point missed");
 }
 fn fixture_crash(sub:&str,cut:usize,update:bool){
  let result=std::process::Command::new(std::env::current_exe().unwrap())
  .args(["--exact","maintenance::tests::a02_crash_child","--nocapture"])
  .env("AJAW_A02_FIXTURE",sub).env("AJAW_A02_CUT",cut.to_string())
  .env("AJAW_A02_UPDATE",if update{"1"}else{"0"})
  .status().unwrap();
  assert_eq!(result.code(),Some(91),"fixture must exit mid-transaction");
 }
 #[test]fn a02_fresh_crash_relaunch_every_cut_is_atomic(){
  let values=fixture_values("4.10.1001.2");
  for cut in 0..=6{
   let sub=fixture_name();assert!(fixture_absent(&sub));
   fixture_crash(&sub,cut,false);
   assert!(fixture_absent(&sub),"partial final key is visible after crash at {cut}");
   apply_arp_atomic(fixture_hive(),&sub,&values,None,|_|Ok(())).unwrap();
   verify_arp_at(fixture_hive(),&sub,&values).unwrap();
   apply_arp_atomic(fixture_hive(),&sub,&values,None,|_|Ok(())).unwrap();
   fixture_delete(&sub);
  }
 }
 #[test]fn a02_predecessor_update_atomic_and_rejects_foreign_partial_key(){
  let old=fixture_values("4.10.1001.1");let new=fixture_values("4.10.1001.2");
  for cut in [0,1,6]{
   let sub=fixture_name();assert!(fixture_absent(&sub));
   apply_arp_atomic(fixture_hive(),&sub,&old,None,|_|Ok(())).unwrap();
   fixture_crash(&sub,cut,true);
   verify_arp_at(fixture_hive(),&sub,&old).unwrap();
   apply_arp_atomic(fixture_hive(),&sub,&new,Some(&old),|_|Ok(())).unwrap();
   verify_arp_at(fixture_hive(),&sub,&new).unwrap();
   fixture_delete(&sub);
  }
  // Older partial files can't be identified as ours with sufficient certainty.
  // Retain them, don't delete or overwrite them in the production route.
  let sub=fixture_name();assert!(fixture_absent(&sub));
  let partial=&new[..2];
  apply_arp_atomic(fixture_hive(),&sub,partial,None,|_|Ok(())).unwrap();
  assert!(apply_arp_atomic(fixture_hive(),&sub,&new,Some(&old),|_|Ok(())).is_err());
  verify_arp_at(fixture_hive(),&sub,partial).unwrap();
  assert!(verify_arp_at(fixture_hive(),&sub,&new).is_err());
  fixture_delete(&sub);
 }

 #[test]#[ignore="V: isolated RC103 and updated Maintenance binaries"]
 fn maintenance_predecessor_retained_without_replace()->R<()>{
    verify_embedded_maintenance()?;
    let dir=crate::unique(&std::env::temp_dir(),"maintenance-replay")?;
    let sibling=dir.join(EXE);let saved=dir.join("preserved");
    let prior=std::env::var_os("ASTRA_MAINTENANCE_PRIOR").unwrap();
    fs::copy(prior,&sibling)?;
    assert_eq!(file_pin(&sibling)?,RC103);
    fs::write(&saved,b"occupied")?;
    assert!(retain_rc103(&sibling,&saved).is_err());
    assert_eq!(fs::read(&saved)?,b"occupied");
    let backup=dir.join("previous");
    retain_rc103(&sibling,&backup)?;
    assert!(!sibling.try_exists()?);
    assert_eq!(file_pin(&backup)?,RC103);
    let mut f=OpenOptions::new().create_new(true).write(true).open(&sibling)?;
    f.write_all(BYTES)?;f.sync_all()?;drop(f);
    assert_eq!(file_pin(&sibling)?,PIN.unwrap());
    assert!(retain_rc103(&sibling,&dir.join("unexpected")).is_err());
    assert_eq!(file_pin(&backup)?,RC103);
    let alias=dir.join("alias");
    fs::hard_link(&sibling,&alias)?;
    assert!(file_pin(&sibling).is_err());
    Ok(())
 }
 #[test]fn arp_is_fixed_quoted_non_silent(){
 let root=Path::new(r"C:\Program Files\Duluka Studios™\ShadowPlay NEXT");let sibling=root.parent().unwrap().join(EXE);
 let rows=arp_values(root,&sibling,"4.10.1001.1").unwrap();assert_eq!(rows.len(),5);
 let cmd=rows.iter().find(|(k,_)|*k=="UninstallString").unwrap().1.clone();
 assert_eq!(cmd,"\"C:\\Program Files\\Duluka Studios™\\NEXT Uninstall.exe\" --from=control-panel --lane=product");
 assert!(!rows.iter().any(|(k,_)|*k=="QuietUninstallString"));
 assert!(arp_values(root,&sibling,"invalid").is_err());
 }
 #[test]fn embedded_maintenance_exact_or_fail_closed(){if PIN.is_some(){verify_embedded_maintenance().unwrap()}else{assert!(verify_embedded_maintenance().is_err())}}
 
 #[test]fn transition_metadata_rejects_downgrade_and_invalid_versions(){assert!(transition_version(Some("4.10.1001.1"),"4.10.1001.2").is_ok());assert!(transition_version(Some("4.10.1001.2"),"4.10.1001.1").is_err());assert!(transition_version(Some("bad"),"4.10.1001.2").is_err());assert!(transition_version(None,"4.10.1001.2").is_ok());}
 #[test]fn existing_arp_exact_only_no_hidden_legacy_command(){
 let root=Path::new(r"C:\Program Files\Duluka Studios™\ShadowPlay NEXT");let sibling=root.parent().unwrap().join(EXE);let expected=arp_values(root,&sibling,"4.10.1001.1").unwrap();
 let mut map=std::collections::BTreeMap::from_iter(expected.iter().map(|(k,v)|(k.to_string(),v.clone())));
 assert!(validate_existing(&expected,|n|Ok(map.get(n).cloned())).is_ok());
 map.insert("QuietUninstallString".into(),"legacy /quiet".into());assert!(validate_existing(&expected,|n|Ok(map.get(n).cloned())).is_err());map.remove("QuietUninstallString");
 map.insert("UninstallString".into(),"foreign.exe".into());assert!(validate_existing(&expected,|n|Ok(map.get(n).cloned())).is_err());
 map.remove("UninstallString");assert!(validate_existing(&expected,|n|Ok(map.get(n).cloned())).is_err());
 }
}

pub fn launch_verified_ui(root:&Path)->R<()>{
    verify_embedded_maintenance()?;
    let path=expected_path(root)?;
    verify_file(&path)?;
    let mut image=OpenOptions::new().read(true).share_mode(1).open(&path)?;
    let mut digest=Sha256::new();io::copy(&mut image,&mut digest)?;
    if !format!("{:x}",digest.finalize()).eq_ignore_ascii_case(PIN.ok_or_else(||fail("missing maintenance digest"))?){return Err(fail("maintenance image changed"))}
    let status=std::process::Command::new(&path).current_dir(path.parent().unwrap()).args(["--from=setup","--lane=product"]).status()?;
    if !matches!(status.code(),Some(0|1)){return Err(fail("Uninstall Mode refused or requires recovery"))}
    Ok(())
}