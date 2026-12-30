//! A version-pinned online installer, separate from the generic Launcher
//! updater. No public V2 feed, command-line hash or URL can authorize elevation.
use std::{ffi::c_void,fs::{self,OpenOptions},io,path::{Path,PathBuf},process::Command,ptr,time::{SystemTime,UNIX_EPOCH}};
use std::os::windows::{ffi::OsStrExt,fs::OpenOptionsExt,process::CommandExt};
use next_rust_setup::{package_download,image_transaction,windows_preflight::{self,Guard}};
type R<T>=Result<T,Box<dyn std::error::Error>>;
type H=*mut c_void;
fn err(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn wide_path(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
fn quote(s:&str)->R<String>{if s.contains('"')||s.contains('\0')||s.ends_with('\\'){return Err(err("invalid worker argument"))}Ok(format!("\"{s}\""))}
struct Pin{channel:&'static str,metadata_channel:&'static str,version:&'static str,id:&'static str,hash:&'static str,size:u64}
fn pin()->Option<Pin>{
 let mode=option_env!("NEXT_SETUP_MODE")?;
 if mode!="online"&&mode!="launcher"&&mode!="package"{return None}
 let channel=option_env!("NEXT_SETUP_CHANNEL")?;let metadata_channel=match channel{"GLOBAL" if mode=="launcher"=>"GLOBAL","CBTTEST"=>"CBT_TEST","CBT1"=>"CBT1","STABLE"=>"STABLE","BETA"=>"BETA","OBT"=>"OBT",_=>return None};
 let version=option_env!("NEXT_SETUP_VERSION")?;let id=option_env!("NEXT_SETUP_PIN_FILE_ID")?;let hash=option_env!("NEXT_SETUP_PIN_SHA256")?;let size=option_env!("NEXT_SETUP_PIN_SIZE")?.parse::<u64>().ok()?;
 if version.split('.').count()!=4||!version.split('.').all(|n|!n.is_empty()&&n.bytes().all(|c|c.is_ascii_digit())&&n.parse::<u16>().is_ok())||id.len()<5||id.len()>128||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-')||hash.len()!=64||!hash.bytes().all(|c|c.is_ascii_hexdigit())||!(6..=2*1024*1024*1024u64).contains(&size){return None}
 if (mode=="launcher")!=(channel=="GLOBAL"){return None}let args=std::env::args_os().skip(1).collect::<Vec<_>>();if args.first().is_some_and(|x|x=="--launcher-channel")&&(args.len()!=2||args[1].to_str().is_none_or(|x|!x.eq_ignore_ascii_case(channel))){return None} Some(Pin{channel,metadata_channel,version,id,hash,size})
}
fn base_pin()->Option<Pin>{
 if option_env!("NEXT_SETUP_MODE")!=Some("package"){return None}
 let version=option_env!("NEXT_SETUP_BASE_VERSION")?;
 let id=option_env!("NEXT_SETUP_BASE_PIN_FILE_ID")?;let hash=option_env!("NEXT_SETUP_BASE_PIN_SHA256")?;let size=option_env!("NEXT_SETUP_BASE_PIN_SIZE")?.parse::<u64>().ok()?;
 if version.split('.').count()!=4||!version.split('.').all(|n|!n.is_empty()&&n.bytes().all(|c|c.is_ascii_digit())&&n.parse::<u16>().is_ok())||id.len()<5||id.len()>128||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-')||hash.len()!=64||!hash.bytes().all(|c|c.is_ascii_hexdigit())||!(6..=2*1024*1024*1024u64).contains(&size){return None}
 Some(Pin{channel:"GLOBAL",metadata_channel:"GLOBAL",version,id,hash,size})
}

fn full_pin()->Option<(&'static str,u64,&'static str)>{
 if option_env!("NEXT_SETUP_MODE")!=Some("package"){return None}
 let hash=option_env!("NEXT_SETUP_FULL_SHA256")?;let size=option_env!("NEXT_SETUP_FULL_SIZE")?.parse::<u64>().ok()?;
 let name=option_env!("NEXT_SETUP_FULL_FILENAME")?;
 if hash.len()!=64||!hash.bytes().all(|c|c.is_ascii_hexdigit())||!(6..=4*1024*1024*1024u64).contains(&size)||name.is_empty()||name.contains(['\\','/',':','\0'])||!name.ends_with(".7z"){return None}
 Some((hash,size,name))
}
fn full_source()->R<Option<PathBuf>>{
 let Some((hash,size,name))=full_pin() else{return Ok(None)};
 let args=std::env::args_os().skip(1).collect::<Vec<_>>();let args=if args.first().is_some_and(|a|a=="--verify-full-package"){&args[1..]}else{args.as_slice()};
 let explicit=args.len()==2&&args[0]=="--offline-full";
 let path=if explicit{PathBuf::from(&args[1])}else{std::env::current_exe()?.parent().ok_or_else(||err("missing installer directory"))?.join(name)};
 if !explicit&&!path.exists(){return Ok(None)}
 no_links(&path)?;
 if !path.is_file()||fs::metadata(&path)?.len()!=size||!next_rust_setup::digest_file(&path)?.eq_ignore_ascii_case(hash){return Err(err("Offline Full Package does not match this Setup's immutable SHA-256/size pin"))}
 Ok(Some(path))
}
fn pinned_ready(p:&Pin)->R<()>{
 if p.id=="v2-feed"{super::package_flow::resolve_pinned_id(p.channel,p.version,p.hash,p.size)?;}
 Ok(())
}
fn stage_full(source:&Path,base:&Pin,build:&Pin,base_dest:&Path,build_dest:&Path,include_base:bool,control:&InstallControl,progress:&mut impl FnMut(u64,u64))->R<()>{
 use std::io::{Seek,SeekFrom,Write};use sha2::{Digest,Sha256};use sevenz_rust2::{ArchiveReader,Password,Error};
 let (expected,size,_)=full_pin().ok_or_else(||err("missing pinned full archive identity"))?;
 no_links(source)?;let mut file=OpenOptions::new().read(true).share_mode(1).open(source)?;
 if file.metadata()?.len()!=size{return Err(err("Offline Full Package size changed"))}
 let mut h=Sha256::new();io::copy(&mut file,&mut h)?;if !format!("{:x}",h.finalize()).eq_ignore_ascii_case(expected){return Err(err("Offline Full Package SHA-256 mismatch"))}
 file.seek(SeekFrom::Start(0))?;let mut reader=ArchiveReader::new_with_memory_limit(file,Password::empty(),512*1024)?;reader.set_thread_count(1);
 let mut seen=std::collections::BTreeSet::new();
 for e in &reader.archive().files{
  if e.is_anti_item||e.windows_attributes&0x400!=0||((e.windows_attributes>>16)&0o170000)==0o120000||!seen.insert(e.name.clone()){return Err(err("unsafe or duplicate Offline Full Package entry"))}
  match (e.name.as_str(),e.is_directory){("packages",true)=>{},("manifest.json",false) if e.size<=65536=>{},("packages/launcher.7z",false) if e.size==base.size=>{},("packages/build.7z",false) if e.size==build.size=>{},_=>return Err(err("Unexpected Offline Full Package member"))}
 }
 if !seen.contains("manifest.json")||!seen.contains("packages/launcher.7z")||!seen.contains("packages/build.7z"){return Err(err("Offline Full Package incomplete"))}
 let m:serde_json::Value=serde_json::from_slice(&reader.read_file("manifest.json")?)?;
 if m["schema_version"]!=1||m["package_kind"]!="offline_full"||m["product"]!="ShadowPlay NEXT"||m["channel"].as_str()!=Some(build.channel)||m["release"].as_str()!=Some(build.version)||m["launcher"]["version"].as_str()!=Some(base.version)||m["launcher"]["sha256"].as_str().is_none_or(|x|!x.eq_ignore_ascii_case(base.hash))||m["launcher"]["size_bytes"].as_u64()!=Some(base.size)||m["build"]["sha256"].as_str().is_none_or(|x|!x.eq_ignore_ascii_case(build.hash))||m["build"]["size_bytes"].as_u64()!=Some(build.size){return Err(err("Offline Full Package manifest does not match both Setup pins"))}
 let mut completed=std::collections::BTreeSet::new();let mut received=0u64;let total=if include_base{base.size+build.size}else{build.size};
 reader.for_each_entries(|e,r|{
  if control.cancelled(){return Err(Error::Other("cancelled".into()))}
  let (pin,dest)=match e.name.as_str(){"packages/launcher.7z" if include_base=>(base,base_dest),"packages/build.7z"=>(build,build_dest),_=>return Ok(true)};
  let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(dest)?;
  let mut h=Sha256::new();let mut count=0u64;let mut b=[0u8;65536];
  loop{if control.cancelled(){return Err(Error::Other("cancelled".into()))}let n=r.read(&mut b)?;if n==0{break}count+=n as u64;if count>pin.size{return Err(Error::Other("Offline package member too large".into()))}h.update(&b[..n]);f.write_all(&b[..n])?;received+=n as u64;progress(received,total);}
  f.sync_all()?;if count!=pin.size||!format!("{:x}",h.finalize()).eq_ignore_ascii_case(pin.hash){return Err(Error::Other("Offline inner package SHA-256 mismatch".into()))}
  completed.insert(e.name.clone());Ok(true)
 }).map_err(|e|if control.cancelled(){cancelled()}else{Box::new(e)})?;
 if completed.len()!=if include_base{2}else{1}{return Err(err("Offline Full Package missing inner packages"))}Ok(())
}

pub fn verify_full_staging()->R<()>{
 let p=pin().ok_or_else(||err("missing Build pin"))?;let b=base_pin().ok_or_else(||err("missing Launcher pin"))?;
 let source=full_source()?.ok_or_else(||err("Offline Full Package not located beside Setup"))?;
 let tmp=std::env::temp_dir();no_links(&tmp)?;
 let d=tmp.join(format!("NEXT-Full-Verify-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()));
 fs::create_dir(&d)?;
 let base=d.join("launcher.7z");let build=d.join("build.7z");
 let result=stage_full(&source,&b,&p,&base,&build,true,&InstallControl::default(),&mut |_,_|{});
 for f in [&base,&build]{if f.exists(){fs::remove_file(f)?}}
 fs::remove_dir(&d)?;
 result
}


pub fn verify_release_profile()->R<()>{
 let p=pin().ok_or_else(||err("invalid immutable Setup release pin"))?;
 if p.id!="v2-feed"{return Err(err("not V2-pinned online Setup"))}
 if option_env!("NEXT_SETUP_MODE")==Some("package"){
  let b=base_pin().ok_or_else(||err("invalid immutable Launcher pin"))?;
  if b.id!="v2-feed"||full_pin().is_none(){return Err(err("missing V2 base or full archive pin"))}
 }else if p.channel!="GLOBAL"{return Err(err("not a Launcher installer"))}
 Ok(())
}

fn root()->R<PathBuf>{Ok(windows_preflight::program_files()?.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT"))}
fn no_links(path:&Path)->R<()> {use std::os::windows::fs::MetadataExt;for p in path.ancestors(){match fs::symlink_metadata(p){Ok(m) if m.file_attributes()&0x400!=0=>return Err(err("linked installation path rejected")),Err(e) if e.kind()!=io::ErrorKind::NotFound=>return Err(e.into()),_=>{}}}Ok(())}
fn fresh()->R<PathBuf>{
 if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("test data override is active"))}
 let root=root()?;no_links(&root)?;
 let svc=windows_preflight::query_service()?;match windows_preflight::classify(svc.as_ref(),&root){Guard::Fresh|Guard::DevRuntime=>{},_=>return Err(err("An existing NEXT Container service requires a verified updater or migration; this is a clean installer."))}
 let parent=root.parent().ok_or_else(||err("missing company folder"))?;if parent.exists(){protected_parent(parent)?}else{protected_parent(parent.parent().ok_or_else(||err("missing Program Files root"))?)?}
 if root.exists()&&(!root.is_dir()||fs::read_dir(&root)?.next().is_some()){return Err(err("Existing product folder is not empty. Use a verified updater."))}
 Ok(root)
}

fn target()->R<(PathBuf,bool)>{
 if option_env!("NEXT_SETUP_MODE")!=Some("package"){return Ok((fresh()?,false))}
 let root=root()?;no_links(&root)?;
 if !root.exists()||(root.is_dir()&&fs::read_dir(&root)?.next().is_none()){return Ok((fresh()?,false))}
 if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("test data override is active"))}
 let b=base_pin().ok_or_else(||err("missing pinned Launcher package"))?;
 let parent=root.parent().ok_or_else(||err("missing company folder"))?;protected_parent(parent)?;protected_parent(&root)?;
 let owner=root.join(".next-setup-owner");let record=root.join(".next-image-install.json");let build_receipt=root.join(".next-build-install.json");
 for f in [&owner,&record,&build_receipt]{no_links(f)?;}
 if build_receipt.exists(){return Err(err("Existing Package Build requires a verified update. Preserve the installed build."))}
 if !owner.is_file()||fs::metadata(&owner)?.len()>512||fs::read_to_string(&owner)?!="Duluka Studios ShadowPlay NEXT Setup v1"||!record.is_file()||fs::metadata(&record)?.len()>16*1024*1024{return Err(err("Existing installation is not a verified GLOBAL Launcher base"))}
 protected_parent(&owner)?;protected_parent(&record)?;
 let r:serde_json::Value=serde_json::from_slice(&fs::read(&record)?)?;
 if r["schema"]!=1||r["channel"]!="GLOBAL"||r["manifest"]["release"].as_str()!=Some(b.version)||r["archive_sha256"].as_str().is_none_or(|h|!h.eq_ignore_ascii_case(b.hash)){return Err(err("Installed Launcher base differs from the pinned required version or digest"))}
 let service=windows_preflight::query_service()?;
 if !matches!(windows_preflight::classify(service.as_ref(),&root),Guard::Fresh|Guard::OwnedRunning|Guard::OwnedStopped|Guard::DevRuntime){return Err(err("Existing NEXT service cannot be verified"))}
 Ok((root,true))
}
pub fn status()->Option<serde_json::Value>{
 let p=pin()?;let root=root().ok()?;let check=(||->R<(PathBuf,bool)>{let (path,existing)=target()?;if option_env!("NEXT_SETUP_MODE")==Some("package"){let base=base_pin().ok_or_else(||err("Missing pinned Launcher package"))?;if full_source()?.is_none(){if !existing{pinned_ready(&base)?}pinned_ready(&p)?}}else{pinned_ready(&p)?}Ok((path,existing))})();let ready=check.is_ok();let existing_base=check.as_ref().is_ok_and(|(_,existing)|*existing);let dev=windows_preflight::query_service().map(|v|windows_preflight::classify(v.as_ref(),&root)==Guard::DevRuntime).unwrap_or(false);
 Some(serde_json::json!({"kind":"package-status","mode":if p.channel=="GLOBAL"{"Launcher installer"}else if option_env!("NEXT_SETUP_MODE")==Some("package"){"Package installer"}else{"Online installer"},"installed":if root.is_dir()&&fs::read_dir(&root).map(|mut d|d.next().is_some()).unwrap_or(false){"Existing installation detected"}else{"Not installed"},"location":root,"channel":p.channel,"version":p.version,"state":if ready{"Ready"}else{"Blocked"},"message":if ready&&existing_base{"Verified Launcher base already installed. Download only the selected Package Build; existing Runtime will be reused.".to_owned()}else if ready&&dev{if p.channel=="GLOBAL"{"Build-DEV is active separately. Launcher will be installed without switching the service. Close Build-DEV and open the installed Launcher when ready.".to_owned()}else{"Build-DEV is active separately. Product will be installed without switching the service. Close Build-DEV and open the Product Launcher when ready.".to_owned()}}else if ready{if p.channel=="GLOBAL"{"Installs only Launcher, Runtime and its account service. Sign in to Launcher to check access to CBTTEST or CBT1.".to_owned()}else{if option_env!("NEXT_SETUP_MODE")==Some("package"){"Installs the pinned Launcher and selected Build. Sign in with an authorized account to unlock the installed Build.".to_owned()}else{"The release is pinned in this installer. Continue to download, verify and request administrator approval.".to_owned()}}}else{check.err().unwrap().to_string()},"ready":ready}))
}
#[repr(C)]struct ExecuteInfo{size:u32,mask:u32,hwnd:H,verb:*const u16,file:*const u16,parameters:*const u16,directory:*const u16,show:i32,instance:H,id_list:H,class:*const u16,class_key:H,hot_key:u32,icon:H,process:H}
#[link(name="shell32")]unsafe extern "system"{fn ShellExecuteExW(info:*mut ExecuteInfo)->i32;}
#[link(name="kernel32")]unsafe extern "system"{fn WaitForSingleObject(handle:H,ms:u32)->u32;fn GetExitCodeProcess(handle:H,code:*mut u32)->i32;fn CloseHandle(handle:H)->i32;fn GetCurrentProcess()->H;fn LocalFree(p:H)->H;fn GetSystemDirectoryW(path:*mut u16,size:u32)->u32;fn GetProcessId(handle:H)->u32;}
#[link(name="advapi32")]unsafe extern "system"{fn OpenProcessToken(process:H,access:u32,token:*mut H)->i32;fn GetTokenInformation(token:H,class:u32,info:H,size:u32,needed:*mut u32)->i32;fn ConvertSidToStringSidW(sid:H,text:*mut *mut u16)->i32;}
struct Handle(H);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn sid()->R<String>{unsafe{
 let mut token=ptr::null_mut();if OpenProcessToken(GetCurrentProcess(),8,&mut token)==0{return Err(io::Error::last_os_error().into())}let token=Handle(token);
 let mut size=0u32;GetTokenInformation(token.0,1,ptr::null_mut(),0,&mut size);if !(8..=65536).contains(&size){return Err(err("Windows user SID unavailable"))}
 let mut words=vec![0usize;(size as usize).div_ceil(std::mem::size_of::<usize>())];
 if GetTokenInformation(token.0,1,words.as_mut_ptr().cast(),size,&mut size)==0{return Err(io::Error::last_os_error().into())}
 let mut text=ptr::null_mut();if ConvertSidToStringSidW(words[0] as H,&mut text)==0{return Err(io::Error::last_os_error().into())}
 let mut n=0;while n<256&&*text.add(n)!=0{n+=1}let s=String::from_utf16(std::slice::from_raw_parts(text,n));LocalFree(text.cast());let s=s?;
 if !s.strip_prefix("S-1-5-21-").is_some_and(|x|x.split('-').count()==4&&x.split('-').all(|a|a.parse::<u32>().is_ok())){return Err(err("Use the interactive Windows desktop account"))}Ok(s)
}}
fn install_phase(pid:u32)->Option<&'static str>{
 use std::io::Read;
 let r=root().ok()?;let parent=r.parent()?;no_links(parent).ok()?;
 let prefix=format!(".next-image-transaction-{pid}-");
 for e in fs::read_dir(parent).ok()?{
  let e=e.ok()?;let name=e.file_name().to_string_lossy().into_owned();
  if !name.starts_with(&prefix)||!name[prefix.len()..].bytes().all(|b|b.is_ascii_digit()||b==b'-'){continue}
  let log=e.path().join("transaction.log");no_links(&log).ok()?;
  let mut text=String::new();fs::File::open(log).ok()?.take(4096).read_to_string(&mut text).ok()?;
  return match text.lines().last()?{
   "STAGING"=>Some("Extracting the verified package and checking each file."),
   "PREPARED"=>Some("Package files verified. Preparing the destination."),
   "MOVING_PREVIOUS"|"PROMOTING"=>Some("Installing files. Please wait; this step cannot be interrupted."),
   "PROMOTED"=>Some("Verifying installed file checksums."),
   "VERIFIED"=>Some("Finalizing installation and shortcuts."),
   "ROLLED_BACK"=>Some("Previous files restored."),
   "RECOVERY_REQUIRED"=>Some("Installation needs recovery. Keep the verified backup."),
   _=>None
  }
 }
 None
}

fn elevate(archive:&Path,phase:&mut impl FnMut(&str))->R<bool>{
 let account=sid()?;let exe=std::env::current_exe()?;no_links(&exe)?;
 // Hold the running image read-only so a path replacement cannot race the
 // UAC launch. The elevated child rechecks its embedded digest and account.
 let _hold=OpenOptions::new().read(true).share_mode(1).open(&exe)?;
 let parameters=format!("--install-pinned-elevated {} {}",quote(&archive.to_string_lossy())?,quote(&account)?);
 let v=wide("runas");let f=wide_path(&exe);let args=wide(&parameters);let dir=wide_path(exe.parent().ok_or_else(||err("missing executable directory"))?);
 let mut info=ExecuteInfo{size:std::mem::size_of::<ExecuteInfo>() as u32,mask:0x40,hwnd:ptr::null_mut(),verb:v.as_ptr(),file:f.as_ptr(),parameters:args.as_ptr(),directory:dir.as_ptr(),show:1,instance:ptr::null_mut(),id_list:ptr::null_mut(),class:ptr::null(),class_key:ptr::null_mut(),hot_key:0,icon:ptr::null_mut(),process:ptr::null_mut()};
 unsafe{if ShellExecuteExW(&mut info)==0||info.process.is_null(){return Err(io::Error::last_os_error().into())}let p=Handle(info.process);let pid=GetProcessId(p.0);let mut last="";loop{match WaitForSingleObject(p.0,500){0=>break,258=>{if let Some(value)=install_phase(pid){if value!=last{last=value;phase(value);}}},_=>return Err(err("elevated installer wait failed"))}}let mut code=1u32;if GetExitCodeProcess(p.0,&mut code)==0||!(code==0||code==10){return Err(err("Administrator installation did not complete. Check the installer error."))}Ok(code==10)}
}
#[derive(Default)]pub struct InstallControl(std::sync::atomic::AtomicU8);
impl InstallControl{
 pub fn request_cancel(&self)->bool{use std::sync::atomic::Ordering::SeqCst;match self.0.compare_exchange(0,1,SeqCst,SeqCst){Ok(_)=>true,Err(1)=>true,_=>false}}
 pub fn cancelled(&self)->bool{self.0.load(std::sync::atomic::Ordering::SeqCst)==1}
 pub fn seal(&self)->bool{use std::sync::atomic::Ordering::SeqCst;self.0.compare_exchange(0,2,SeqCst,SeqCst).is_ok()}
}
fn cancelled()->Box<dyn std::error::Error>{io::Error::new(io::ErrorKind::Interrupted,"Installation cancelled before administrator approval").into()}
const LAUNCHER_BASE:&[u8]=include_bytes!(concat!(env!("OUT_DIR"),"/launcher-base.7z"));
const SHADOWPLAY_BUILD:&[u8]=include_bytes!(concat!(env!("OUT_DIR"),"/shadowplay-build.7z"));
pub fn verify_embedded_launcher()->R<()>{
 use sha2::{Digest,Sha256};let p=pin().filter(|p|p.channel=="GLOBAL").ok_or_else(||err("not a pinned Launcher installer"))?;
 if LAUNCHER_BASE.len() as u64!=p.size||!format!("{:x}",Sha256::digest(LAUNCHER_BASE)).eq_ignore_ascii_case(p.hash){return Err(err("embedded Launcher package SHA-256 mismatch"))}Ok(())
}
fn copy_embedded(p:&Pin,bytes:&[u8],archive:&Path,control:&InstallControl,progress:&mut impl FnMut(u64,u64))->R<()>{
 use std::io::Write;use sha2::{Digest,Sha256};
 if bytes.len() as u64!=p.size{return Err(err("embedded package size mismatch"))}
 let result=(||->R<()>{
  let mut out=OpenOptions::new().write(true).create_new(true).share_mode(0).open(archive)?;
  let mut sha=Sha256::new();let mut total=0u64;
  for chunk in bytes.chunks(1024*1024){if control.cancelled(){return Err(cancelled())}out.write_all(chunk)?;sha.update(chunk);total+=chunk.len() as u64;progress(total,p.size);}
  out.sync_all()?;if !format!("{:x}",sha.finalize()).eq_ignore_ascii_case(p.hash){return Err(err("embedded Launcher package SHA-256 mismatch"))}Ok(())
 })();
 if result.is_err(){let _=fs::remove_file(archive);}result
}
fn obtain(p:&Pin,bytes:&[u8],dest:&Path,control:&InstallControl,mut progress:impl FnMut(u64,u64))->R<()>{
 if control.cancelled(){return Err(cancelled())}
 if p.id=="embedded"{copy_embedded(p,bytes,dest,control,&mut progress)}else{let resolved=if p.id=="v2-feed"{super::package_flow::resolve_pinned_id(p.channel,p.version,p.hash,p.size)?}else{p.id.to_owned()};package_download::download_7z_cancellable(&resolved,p.size,p.hash,dest,|n,t|progress(n,t),||control.cancelled()).map(|_|())}
}
pub fn download_and_install(control:&InstallControl,mut progress:impl FnMut(u64,u64),mut sealing:impl FnMut(&str))->R<(bool,Option<String>)>{
 let p=pin().ok_or_else(||err("no authenticated package pin in this installer"))?;let (installed_root,existing_base)=target()?;
 let tmp=std::env::temp_dir();no_links(&tmp)?;let work=tmp.join(format!("NEXT-Pinned-Install-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()));fs::create_dir(&work)?;
 let archive=work.join("NEXT Package.7z");
 let base_archive=work.join("NEXT Launcher Package.7z");
 let base=base_pin();let total=base.as_ref().filter(|_|!existing_base).map_or(0,|b|b.size).checked_add(p.size).ok_or_else(||err("invalid package total"))?;
 let cleanup=||{let mut failed=false;for path in [&archive,&base_archive]{if path.exists()&&fs::remove_file(path).is_err(){failed=true}}if fs::remove_dir(&work).is_err(){failed=true}failed};
 let result=(||->R<()>{if option_env!("NEXT_SETUP_MODE")==Some("package")&&base.is_none(){return Err(err("missing Launcher package pin"))}
  if let Some(source)=full_source()?{let b=base.as_ref().ok_or_else(||err("full package requires base pin"))?;stage_full(&source,b,&p,&base_archive,&archive,!existing_base,control,&mut progress)?;}else{
   let mut received=0u64;
   if let Some(b)=base.as_ref().filter(|_|!existing_base){obtain(b,LAUNCHER_BASE,&base_archive,control,|n,_|progress(n,total))?;received=b.size;}
   let data=if p.channel=="GLOBAL"{LAUNCHER_BASE}else{SHADOWPLAY_BUILD};
   obtain(&p,data,&archive,control,|n,_|progress(received+n,total))?;
  }
  if control.cancelled(){return Err(cancelled())}if target()?!=(installed_root.clone(),existing_base){return Err(err("Installation target changed during package preparation"))}if !control.seal(){return Err(cancelled())}Ok(())
 })();
 if let Err(e)=result{let _=cleanup();return Err(e)}
 sealing("Requesting administrator approval.");let deferred=elevate(&archive,&mut sealing)?;
 let mut warning=create_user_shortcuts(&installed_root).err().map(|e|e.to_string());if cleanup(){warning=Some("Installation verified; temporary package cleanup incomplete.".to_owned())}Ok((deferred,warning))
}
pub fn elevated_worker(args:&[std::ffi::OsString])->R<bool>{
 let p=pin().ok_or_else(||err("install worker requires an immutable embedded release pin"))?;
 if args.len()!=3||args[0]!="--install-pinned-elevated"||!windows_preflight::is_elevated()?||args[2].to_str()!=Some(sid()?.as_str()){return Err(err("Administrator approval must use the same Windows account"))}
 let (root,existing_base)=target()?;let parent=root.parent().ok_or_else(||err("missing company folder"))?;no_links(parent)?;if !parent.exists(){fs::create_dir(parent)?}no_links(parent)?;protected_parent(parent)?;
 let archive=Path::new(&args[1]);no_links(archive)?;let archive=archive.canonicalize()?;let tmp=std::env::temp_dir().canonicalize()?;if !archive.starts_with(&tmp){return Err(err("package is not in the local Temp directory"))}
 if fs::metadata(&archive)?.len()!=p.size{return Err(err("package size changed before elevation"))}
 let verify=|at:&Path|->R<()>{
   let exe=at.join("NEXT Container").join("NEXT Setup Provisioner.exe");no_links(&exe)?;protected_parent(at)?;protected_parent(exe.parent().unwrap())?;protected_parent(&exe)?;
   let status=Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").creation_flags(0x08000000).status()?;
   if !status.success(){return Err(err("package Provisioner verification failed"))}Ok(())
 };
 let transaction=if option_env!("NEXT_SETUP_MODE")==Some("package"){
  let b=base_pin().ok_or_else(||err("missing trusted Launcher package pin"))?;
  if existing_base{
   next_rust_setup::component_package::install_build_into_global_checked(&archive,p.hash,p.channel,p.version,&root,b.hash,verify,verify)?.transaction
  }else{
   let base_archive=archive.parent().ok_or_else(||err("missing package Temp folder"))?.join("NEXT Launcher Package.7z");
   no_links(&base_archive)?;
   if fs::metadata(&base_archive)?.len()!=b.size{return Err(err("Launcher package size changed before elevation"))}
   next_rust_setup::component_package::install_combined_clean_checked(&base_archive,b.hash,b.version,&archive,p.hash,p.channel,p.version,&root,verify,verify)?.transaction
  }
 }else{image_transaction::install_image_checked(&archive,p.hash,p.metadata_channel,p.version,&root,verify,verify)?.transaction};
 // Only clean-install provisioning is allowed here. Never migrate DEV or an
 // unknown service, and do not roll back files beneath a partially started
 // service. The journal and image are retained for recovery if SCM fails.
 let svc=windows_preflight::query_service()?;let guard=windows_preflight::classify(svc.as_ref(),&root);
 if existing_base{let deferred=guard!=Guard::OwnedRunning;fs::write(transaction.join("provisioned.txt"),"Package Build files verified; existing Launcher, Runtime and service untouched. User entitlement gate controls product activation.")?;return Ok(deferred)}
 match guard{Guard::DevRuntime=>{fs::write(transaction.join("provisioned.txt"),"Product files verified. Build-DEV remains active; activation deferred until Product Launcher is opened.")?;return Ok(true)},Guard::Fresh=>{},_=>return Err(err("A different NEXT service appeared during installation. Files retained; no service changed."))}
 let exe=root.join("NEXT Container").join("NEXT Setup Provisioner.exe");let account=sid()?;
 let status=Command::new(&exe).current_dir(exe.parent().unwrap()).args(["--setup-elevated",&account,"--quiet"]).creation_flags(0x08000000).status()?;
 if !status.success(){return Err(err("Files verified but Container provisioning failed; keep installation and transaction for recovery"))}
 let svc=windows_preflight::query_service()?;if windows_preflight::classify(svc.as_ref(),&root)!=Guard::OwnedRunning||svc.as_ref().is_none_or(|x|x.startup!=2){return Err(err("Installed service did not verify as running and automatic"))}
 // The Provisioner validates the limited interactive startup task and control
 // pipe. The actual elevated path remains untested on a clean Windows host.
 fs::write(transaction.join("provisioned.txt"),"NEXT Container running, automatic LocalService; native Provisioner accepted")?;
 Ok(false)
}

#[link(name="advapi32")]unsafe extern "system"{
 fn GetNamedSecurityInfoW(name:*mut u16,kind:u32,info:u32,owner:*mut H,group:*mut H,dacl:*mut H,sacl:*mut H,descriptor:*mut H)->u32;
 fn GetAclInformation(acl:H,info:H,len:u32,kind:u32)->i32;
 fn GetAce(acl:H,index:u32,ace:*mut H)->i32;
}
struct Local(H);impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
fn trusted_sid(s:&str)->bool{matches!(s,"S-1-5-18"|"S-1-5-32-544"|"S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464")}
unsafe fn sid_string(p:H)->R<String>{
 let mut text=ptr::null_mut();if p.is_null()||unsafe{ConvertSidToStringSidW(p,&mut text)}==0{return Err(err("Cannot verify installation directory SID"))}
 let guard=Local(text.cast());let mut n=0;while n<256&&unsafe{*text.add(n)}!=0{n+=1}let s=String::from_utf16(unsafe{std::slice::from_raw_parts(text,n)})?;drop(guard);Ok(s)
}
fn protected_parent(path:&Path)->R<()>{unsafe{
 let mut name=wide_path(path);let mut owner=ptr::null_mut();let mut acl=ptr::null_mut();let mut desc=ptr::null_mut();
 let rc=GetNamedSecurityInfoW(name.as_mut_ptr(),1,5,&mut owner,ptr::null_mut(),&mut acl,ptr::null_mut(),&mut desc);
 if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}let _desc=Local(desc);
 if !trusted_sid(&sid_string(owner)?)||acl.is_null(){return Err(err("Installation directory owner or ACL is not protected"))}
 let mut info=[0u32;3];if GetAclInformation(acl,info.as_mut_ptr().cast(),12,2)==0||info[0]>4096{return Err(err("Unable to verify installation directory ACL"))}
 const WRITE:u32=0x500d_0156; // file create/write/delete-child, DELETE, WRITE_DAC/OWNER, GENERIC_WRITE/ALL
 for i in 0..info[0]{let mut ace:H=ptr::null_mut();if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(err("Unable to verify directory ACE"))}
  let a=ace.cast::<u8>();let kind=*a;let flags=*a.add(1);let len=u16::from_le_bytes([*a.add(2),*a.add(3)]) as usize;
  // Inheritance-only writes may affect files created under this parent, so reject unknown grantees too.
  if matches!(kind,0|5|9|11){
    if len<8{return Err(err("Invalid ACL ACE"))}let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
    if mask&WRITE!=0{if kind!=0||len<16{return Err(err("Unsupported writable ACL ACE"))}let who=sid_string(a.add(8).cast())?;if !trusted_sid(&who)&&!(flags&0x08!=0&&who=="S-1-3-0"){return Err(err("Installation folder grants write permission to an untrusted account"))}}
  }
 }
 Ok(())
}}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn cancel_gate_closes_at_elevation(){let c=InstallControl::default();assert!(c.request_cancel());assert!(c.cancelled());assert!(!c.seal());let c=InstallControl::default();assert!(c.seal());assert!(!c.request_cancel());assert!(!c.cancelled());}
 #[test]fn quote_rejects_injection(){assert!(quote("a\" --other").is_err());assert!(quote("C:\\temp\\").is_err());assert_eq!(quote("C:\\My Folder\\NEXT.7z").unwrap(),"\"C:\\My Folder\\NEXT.7z\"");}
 #[test]#[ignore]fn actual_pinned_status_separates_dev(){let p=pin().expect("pinned CBTTEST build");assert_eq!(p.channel,"CBTTEST");assert_eq!(p.size,204990127);let v=status().unwrap();println!("{}",v);assert_eq!(v["installed"],"Not installed");assert_eq!(v["state"],"Ready");assert_eq!(v["ready"],true);assert!(v["message"].as_str().unwrap().contains("Build-DEV"));}
}
fn create_user_shortcuts(root:&Path)->R<()>{
 let launcher=root.join("Launcher.exe");no_links(&launcher)?;
 if !launcher.is_file(){return Err(err("Launcher missing after install"))}
 // Use the system's WScript Shell COM implementation from the original,
 // non-elevated desktop account. Never replace a link to another product.
 const SCRIPT:&str=r#"$ErrorActionPreference='Stop';$target=$env:NEXT_SETUP_SHORTCUT_TARGET;$root=[IO.Path]::GetDirectoryName($target);$shell=New-Object -ComObject WScript.Shell;foreach($folder in @([Environment]::GetFolderPath('Programs'),[Environment]::GetFolderPath('DesktopDirectory'))){if([string]::IsNullOrWhiteSpace($folder) -or !(Test-Path -LiteralPath $folder -PathType Container)){throw 'Shortcut folder unavailable'};$path=Join-Path $folder 'ShadowPlay NEXT.lnk';if(Test-Path -LiteralPath $path){$old=$shell.CreateShortcut($path);if($old.TargetPath -ine $target){$path=Join-Path $folder 'ShadowPlay NEXT (CBTTEST).lnk'}};if(Test-Path -LiteralPath $path){$old=$shell.CreateShortcut($path);if($old.TargetPath -ine $target){throw 'An unrelated shortcut already uses this name'}};$link=$shell.CreateShortcut($path);$link.TargetPath=$target;$link.WorkingDirectory=$root;$link.IconLocation=$target+',0';$link.Description='ShadowPlay NEXT';$link.Save();if($shell.CreateShortcut($path).TargetPath -ine $target){throw 'Shortcut verification failed'}}"#;
 let mut system=[0u16;260];let n=unsafe{GetSystemDirectoryW(system.as_mut_ptr(),system.len() as u32)};if n==0||n as usize>=system.len(){return Err(err("System directory unavailable"))}
 let ps=PathBuf::from(String::from_utf16(&system[..n as usize])?).join("WindowsPowerShell/v1.0/powershell.exe");no_links(&ps)?;
 let result=Command::new(ps).env("NEXT_SETUP_SHORTCUT_TARGET",&launcher).args(["-NoProfile","-NonInteractive","-Command",SCRIPT]).creation_flags(0x08000000).output()?;
 if !result.status.success(){return Err(err("Program installed; one or more shortcuts could not be created"))}Ok(())
}
