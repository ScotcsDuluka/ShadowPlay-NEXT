//! A version-pinned online installer, separate from the generic Launcher
//! updater. No public V2 feed, command-line hash or URL can authorize elevation.
use std::{ffi::c_void,fs::{self,OpenOptions},io,path::{Path,PathBuf},process::Command,ptr,time::{SystemTime,UNIX_EPOCH}};
use std::os::windows::{ffi::OsStrExt,fs::OpenOptionsExt,process::CommandExt};
use next_rust_setup::{package_download,image_transaction,windows_preflight::{self,Guard}};
#[path="split_transport.rs"] mod split_transport;
type R<T>=Result<T,Box<dyn std::error::Error>>;
type H=*mut c_void;
fn err(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn wide_path(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
fn quote(s:&str)->R<String>{if s.contains('"')||s.contains('\0')||s.ends_with('\\'){return Err(err("invalid worker argument"))}Ok(format!("\"{s}\""))}
#[derive(Clone)] struct Pin{channel:&'static str,metadata_channel:&'static str,version:&'static str,id:&'static str,hash:&'static str,size:u64}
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

pub fn verify_full_staging()->R<()>{ if split_transport::enabled(){return split_transport::verify_full()}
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


 #[cfg(feature="sealed-build-identity")]
 fn signed_profile(p:&Pin)->R<(next_rust_setup::identity_transaction::EmbeddedSigned,Option<next_rust_setup::identity_transaction::EmbeddedSigned>)>{
 use next_rust_setup::identity_transaction::embedded_descriptor;
 let selected=embedded_descriptor(false)?;selected.check_pin(p.channel,p.version,p.hash)?;
 let base=if p.channel=="GLOBAL"{None}else{let b=base_pin().ok_or_else(||err("missing signed Global base pin"))?;let d=embedded_descriptor(true)?;d.check_pin("GLOBAL",b.version,b.hash)?;selected.check_base(&d)?;Some(d)};Ok((selected,base))
 }
pub fn verify_release_profile()->R<()>{
 let p=pin().ok_or_else(||err("invalid immutable Setup release pin"))?;
 if split_transport::enabled(){next_rust_setup::split_release::transport_pins(split_transport::mode(&p),false)?;} if p.id!="v2-feed"{return Err(err("not V2-pinned online Setup"))} #[cfg(feature="sealed-build-identity")] {signed_profile(&p)?;}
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

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum TargetMode{Fresh,Global,Legacy062,OrphanedProduct,Repair079,SealedRepair}
impl TargetMode{fn wire(self)->&'static str{match self{Self::Fresh=>"fresh",Self::Global=>"global",Self::Legacy062=>"legacy062",Self::OrphanedProduct=>"orphan",Self::Repair079=>"repair079",Self::SealedRepair=>"sealed-repair"}}}
fn legacy_policy()->bool{
 pin().is_some_and(|p|p.channel=="CBTTEST"&&p.version=="4.10.1001.1"&&p.hash.eq_ignore_ascii_case("5fbb915758b1522e7d19825567e57d92e7c85edd816051d536d36f6e6a787a79"))&&
 base_pin().is_some_and(|p|p.version=="4.10.1001.1"&&p.hash.eq_ignore_ascii_case("a3879218917984fad9293c22c8aebcd141a86710476cd25a2c4b4a5a98de7e7c"))
}
fn read_small(path:&Path,cap:u64)->R<Vec<u8>>{
 use std::io::Read;
 no_links(path)?;let mut f=OpenOptions::new().read(true).share_mode(1).open(path)?;
 if !f.metadata()?.is_file()||f.metadata()?.len()>cap{return Err(err("recovery ownership file invalid"))}
 let mut bytes=vec![];Read::by_ref(&mut f).take(cap+1).read_to_end(&mut bytes)?;
 if bytes.len() as u64>cap{return Err(err("recovery ownership file exceeds limit"))}Ok(bytes)
}
fn system_directory()->R<PathBuf>{
 let mut b=[0u16;260];let n=unsafe{GetSystemDirectoryW(b.as_mut_ptr(),b.len() as u32)} as usize;
 if n==0||n>=b.len(){return Err(err("Windows system directory unavailable"))}
 let p=PathBuf::from(String::from_utf16(&b[..n])?);no_links(&p)?;Ok(p)
}
fn product_owner(account:&str)->R<()>{
 let folder=windows_preflight::program_data()?.join("ShadowPlay NEXT");no_links(&folder)?;
 // Corroborating the service's existing Product channel account. Never
 // copy, regenerate, expose or log the control token in Setup.
 let config=folder.join("Container.config.json");let token_path=folder.join("OverlayControl.token");no_links(&config)?;no_links(&token_path)?;protected_parent(&config)?;protected_parent(&token_path)?;let cfg:serde_json::Value=serde_json::from_slice(&read_small(&config,1024*1024)?)?;
 if cfg.pointer("/Control/AllowedClientSid").and_then(serde_json::Value::as_str)!=Some(account){return Err(err("Existing stopped Product registration belongs to an unverified or different Windows account"))}
 let token=read_small(&token_path,80)?;protected_parent(&config)?;protected_parent(&token_path)?;
 let text=std::str::from_utf8(&token)?.trim();
 if text.len()!=64||!text.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err(err("Existing Product registration has no verified control ownership"))}
 Ok(())
}
/// Classification is independent of Task Scheduler mutation. A stale task
/// alone is never authority for another install path, user or privilege.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum OrphanDecision{NotApplicable,RequireConfirmation,Deny}
fn orphan_decision(service_absent:bool,root_empty:bool,worker_absent:bool,task_exact_stopped:bool,
 protected_root:bool,credentials_safe:bool,processes_absent:bool)->OrphanDecision{
 if !task_exact_stopped{return OrphanDecision::NotApplicable}
 if service_absent&&root_empty&&worker_absent&&protected_root&&credentials_safe&&processes_absent{
  OrphanDecision::RequireConfirmation
 }else{OrphanDecision::Deny}
}
fn path_absent(path:&Path)->R<bool>{
 no_links(path)?;
 match fs::symlink_metadata(path){Err(e)if e.kind()==io::ErrorKind::NotFound=>Ok(true),Ok(_)=>Ok(false),Err(e)=>Err(e.into())}
}
fn product_owner_files_absent()->R<bool>{
 let folder=windows_preflight::program_data()?.join("ShadowPlay NEXT");no_links(&folder)?;
 // One file absent and the other present is incomplete ownership, not fresh.
 Ok(path_absent(&folder.join("Container.config.json"))?&&path_absent(&folder.join("OverlayControl.token"))?)
}
fn task_recovery_message(code:&str)->&'static str{
 match code{
 "duplicate-task"=>"More than one NEXT Container User task was found. Preserve them and contact support; nothing replaced.",
 "different-account"=>"The NEXT Container User startup task belongs to a different Windows account. Sign in to its original account or use the approved uninstaller; nothing replaced.",
 "different-path"=>"The NEXT Container User startup task points to a different or unverifiable installation path. Use the approved uninstaller or verified migration for that installation; nothing replaced.",
 "unexpected-action"=>"NEXT Container User has an unexpected action or privilege policy. Preserve the task and contact support; nothing replaced.",
 "active-task"=>"Close NEXT Launcher, Overlay and Capture safely and let the startup task finish. Setup will not force-stop it.",
 "security-unreadable"=>"Setup could not verify the existing startup task security descriptor. Preserve the task and use administrator-approved recovery.",
 _=>"The existing NEXT Container User task could not be verified. Preserve it; no automatic replacement is allowed."
 }
}
fn confirm_same_root_orphan(root:&Path)->R<()>{
 // Separate from ordinary UAC. Never approve on another account.
 let msg=format!("An inactive startup task already points to this exact installation location and belongs to your Windows account, but its old worker is missing. Existing verified account settings, if present, will be kept.\n\n{}\n\nSetup will preserve the startup-task XML and security descriptor, then recreate the verified Product's missing files and initialize this same account. No other installation/task will be removed.\n\nDo you approve this exact same-location repair?",root.display());
 let answer=unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(ptr::null_mut(),wide(&msg).as_ptr(),wide("ShadowPlay NEXT Setup - recover startup").as_ptr(),0x00000004|0x00000030|0x00000100)};
 if answer==6{Ok(())}else{Err(err("Startup task recovery cancelled; nothing replaced."))}
}
fn task_snapshot(root:&Path,account:&str)->R<serde_json::Value>{task_snapshot_mode(root,account,false)}
fn task_snapshot_mode(root:&Path,account:&str,allow_running:bool)->R<serde_json::Value>{
 use base64::Engine;
 let worker=root.join("NEXT Container").join("NEXT Container User.exe");
 let script=r#"
$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
function Resolve-Sid([string]$s){try{return ([Security.Principal.SecurityIdentifier]::new($s)).Value}catch{return ([Security.Principal.NTAccount]::new($s)).Translate([Security.Principal.SecurityIdentifier]).Value}}
function RejectTask([string]$code){@{present=$true;error=$code}|ConvertTo-Json -Compress;exit 0}
$task=@(Get-ScheduledTask -TaskPath '\' -ErrorAction Stop | Where-Object TaskName -ieq 'NEXT Container User')
if($task.Count -eq 0){@{present=$false}|ConvertTo-Json -Compress;exit 0}
if($task.Count -ne 1){RejectTask 'duplicate-task'}
$t=$task[0];$actions=@($t.Actions)
if($actions.Count -ne 1){RejectTask 'unexpected-action'}
try{$sid=Resolve-Sid ([string]$t.Principal.UserId)}catch{RejectTask 'different-account'}
if($sid -ne $env:NEXT_RECOVERY_SID){RejectTask 'different-account'}
$actual=([string]$actions[0].Execute).Trim('"')
if($actual -notmatch '^[A-Za-z]:\\' -or [IO.Path]::GetFullPath($actual) -ine $env:NEXT_RECOVERY_WORKER){RejectTask 'different-path'}
if(![string]::IsNullOrEmpty($actions[0].Arguments) -or [string]$t.Principal.LogonType -ne 'Interactive' -or [string]$t.Principal.RunLevel -ne 'Limited'){RejectTask 'unexpected-action'}
if([string]$t.State -notin @('Ready','Disabled') -and !($env:NEXT_ALLOW_RUNNING_TASK -eq '1' -and [string]$t.State -eq 'Running')){RejectTask 'active-task'}
if($env:NEXT_ALLOW_RUNNING_TASK -eq '1' -and $actions[0].WorkingDirectory -ine [IO.Path]::GetDirectoryName($env:NEXT_RECOVERY_WORKER)){RejectTask 'unexpected-action'}
try{
 $svc=New-Object -ComObject 'Schedule.Service';$svc.Connect()
 $registered=$svc.GetFolder('\').GetTask('NEXT Container User')
 $sddl=$registered.GetSecurityDescriptor(7)
 if([string]::IsNullOrWhiteSpace($sddl)){RejectTask 'security-unreadable'}
 $xml=Export-ScheduledTask -TaskName 'NEXT Container User' -TaskPath '\'
}catch{RejectTask 'security-unreadable'}
@{present=$true;enabled=[bool]$t.Settings.Enabled;xml_base64=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($xml));sddl_base64=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($sddl))}|ConvertTo-Json -Compress
"#;
 let encoded=base64::engine::general_purpose::STANDARD.encode(script.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
 let ps=system_directory()?.join("WindowsPowerShell/v1.0/powershell.exe");no_links(&ps)?;
 let out=Command::new(&ps).args(["-NoLogo","-NoProfile","-NonInteractive","-EncodedCommand",&encoded])
  .env("NEXT_RECOVERY_WORKER",&worker).env("NEXT_RECOVERY_SID",account).env("NEXT_ALLOW_RUNNING_TASK",if allow_running{"1"}else{"0"}).creation_flags(0x08000000).output()?;
 if !out.status.success()||out.stdout.len()>1024*1024{return Err(err("Existing NEXT Container User startup task cannot be verified as this stopped Product/account"))}
 let value:serde_json::Value=serde_json::from_slice(&out.stdout)?;
 if let Some(code)=value.get("error").and_then(serde_json::Value::as_str){return Err(err(task_recovery_message(code)))}if value.get("present").and_then(serde_json::Value::as_bool).is_none(){return Err(err("invalid startup task recovery snapshot"))}Ok(value)
}
fn owner_and_task(root:&Path)->R<serde_json::Value>{let account=sid()?;product_owner(&account)?;task_snapshot(root,&account)}
fn legacy_runtime(root:&Path,phase:next_rust_setup::legacy_migration::MigrationPhase,owned:&[next_rust_setup::legacy_migration::OwnedProcess])->R<()>{
 use next_rust_setup::legacy_migration::MigrationPhase;
 let svc=windows_preflight::query_service()?;
 match windows_preflight::classify(svc.as_ref(),root){
  Guard::Fresh|Guard::OwnedStopped|Guard::DevRuntime=>{
   if owned.is_empty(){Ok(())}else{Err(err("Close Product Launcher/Overlay and Capture safely before migration; this Setup never force-stops a recording or a different build."))}
  },
  Guard::OwnedRunning if phase!=MigrationPhase::Recheck=>{
   let s=svc.as_ref().unwrap();
   let exact=root.join("NEXT Container").join("NEXT Container.exe").canonicalize()?;
   if s.startup!=2||s.pid==0||owned.len()!=1||owned[0].pid!=s.pid||owned[0].image.canonicalize()?!=exact{
    return Err(err("A Product Launcher, Overlay, Capture or unknown process is still active. Close Product activity safely and retry; Setup will stop its exact idle service only."))
   }
   if phase==MigrationPhase::Locked{windows_preflight::stop_owned_idle_service(root,s.pid)?}
   Ok(())
  },
  _=>Err(err("NEXT Container registration/transition cannot be verified; no service or file changed"))
 }
}
fn target()->R<(PathBuf,TargetMode)>{
 let root=root()?;no_links(&root)?;let elevated=windows_preflight::is_elevated()?; #[cfg(feature="sealed-build-identity")] {signed_profile(&pin().ok_or_else(||err("missing signed package pin"))?)?;}
 if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("test data override is active"))}
 if !root.exists()||(root.is_dir()&&fs::read_dir(&root)?.next().is_none()){
  let svc=windows_preflight::query_service()?;
  if legacy_policy()&&windows_preflight::classify(svc.as_ref(),&root)==Guard::OwnedStopped&&svc.as_ref().is_some_and(|s|s.startup==2&&s.pid==0){
   let parent=root.parent().ok_or_else(||err("missing company folder"))?;protected_parent(parent)?;if root.exists(){protected_parent(&root)?}
   if elevated{owner_and_task(&root)?;if !next_rust_setup::legacy_migration::orphan_owned_processes(&root)?.is_empty(){return Err(err("Stale Product executable is still active; close it safely before recovery."))}}
   return Ok((root,TargetMode::OrphanedProduct))
  }
  return Ok((fresh()?,TargetMode::Fresh))
 }
 #[cfg(feature="sealed-build-identity")]{
 let p=pin().ok_or_else(||err("missing signed release pin"))?;
 let b=if p.channel=="GLOBAL"{p.clone()}else{base_pin().ok_or_else(||err("missing signed base pin"))?};
 let parent=root.parent().ok_or_else(||err("missing company folder"))?;protected_parent(parent)?;protected_parent(&root)?;
 let owner=root.join(".next-setup-owner");let record=root.join(".next-image-install.json");let build=root.join(".next-build-install.json");
 for f in [&owner,&record,&build]{no_links(f)?}
 if !owner.is_file()||read_small(&owner,512)?!=b"Duluka Studios ShadowPlay NEXT Setup v1"{return Err(err("Unknown install ownership; preserve files and use separately authorized exact migration"))}
 protected_parent(&owner)?;protected_parent(&record)?;
 let base:serde_json::Value=serde_json::from_slice(&read_small(&record,16*1024*1024)?)?;
 if base["schema"]!=1||base["channel"]!="GLOBAL"||base["manifest"]["release"]!=b.version||base["archive_sha256"].as_str().is_none_or(|h|!h.eq_ignore_ascii_case(b.hash)){return Err(err("Existing signed base differs; separately authenticated migration required"))}
 let service=windows_preflight::query_service()?;let guard=windows_preflight::classify(service.as_ref(),&root);
 if !build.exists()&&p.channel!="GLOBAL"{
 if !matches!(guard,Guard::Fresh|Guard::OwnedRunning|Guard::OwnedStopped|Guard::DevRuntime){return Err(err("Existing NEXT service cannot be verified"))}
 return Ok((root,TargetMode::Global))
 }
 if build.exists(){
 if p.channel=="GLOBAL"{return Err(err("Build installation preserved; choose Build-only uninstall or signed repair"))}
 protected_parent(&build)?;let m:serde_json::Value=serde_json::from_slice(&read_small(&build,16*1024*1024)?)?;
 if m["schema"]!=1||m["channel"]!=p.channel||m["manifest"]["release"]!=p.version||m["archive_sha256"].as_str().is_none_or(|h|!h.eq_ignore_ascii_case(p.hash)){return Err(err("Existing Build differs; separately authenticated migration required"))}
 }
 if !matches!(guard,Guard::Fresh|Guard::OwnedStopped|Guard::DevRuntime){return Err(err("Close Product and stop exact owned service safely before signed Install/Repair. DEV remains untouched."))}
 if elevated&&!next_rust_setup::legacy_migration::orphan_owned_processes(&root)?.is_empty(){return Err(err("Close active Product before signed Install/Repair"))}
 return Ok((root,TargetMode::SealedRepair))
 }
 if option_env!("NEXT_SETUP_MODE")!=Some("package"){return Err(err("Existing Product folder is not empty. Use the pinned Product Setup."))}
 let b=base_pin().ok_or_else(||err("missing pinned Launcher package"))?;
 let parent=root.parent().ok_or_else(||err("missing company folder"))?;protected_parent(parent)?;protected_parent(&root)?;
 let owner=root.join(".next-setup-owner");let record=root.join(".next-image-install.json");let build_receipt=root.join(".next-build-install.json");
 for f in [&owner,&record,&build_receipt]{no_links(f)?;}
 if !owner.is_file()||fs::metadata(&owner)?.len()>512||fs::read_to_string(&owner)?!="Duluka Studios ShadowPlay NEXT Setup v1"||!record.is_file()||fs::metadata(&record)?.len()>16*1024*1024{return Err(err("Existing installation ownership is not verified"))}
 protected_parent(&owner)?;protected_parent(&record)?;
 let service=windows_preflight::query_service()?;let guard=windows_preflight::classify(service.as_ref(),&root);
 if build_receipt.exists(){
  protected_parent(&build_receipt)?;
  if legacy_policy()&&next_rust_setup::legacy_migration::recognize_079(&root)?&&matches!(guard,Guard::Fresh|Guard::OwnedStopped){
   if elevated{if guard==Guard::OwnedStopped{owner_and_task(&root)?;}if !next_rust_setup::legacy_migration::orphan_owned_processes(&root)?.is_empty(){return Err(err("Close active Product processes before registration repair."))}}
   return Ok((root,TargetMode::Repair079))
  }
  return Err(err("Existing Package Build is preserved; arbitrary same-channel replacement is not authorized. If the exact 079 Product is active, no update is needed."))
 }
 if legacy_policy()&&next_rust_setup::legacy_migration::recognize_062(&root)?{
  if !matches!(guard,Guard::Fresh|Guard::OwnedStopped|Guard::OwnedRunning|Guard::DevRuntime){return Err(err("Existing service cannot be verified for exact legacy migration"))}
  // An unelevated front door may be unable to query another session`s
  // LocalService process or task. Do not deem it safe or stop anything;
  // full ownership and cross-session process audit is mandatory in UAC worker.
  if elevated{if matches!(guard,Guard::OwnedRunning|Guard::OwnedStopped){owner_and_task(&root)?;}let processes=next_rust_setup::legacy_migration::legacy_owned_processes(&root)?;legacy_runtime(&root,next_rust_setup::legacy_migration::MigrationPhase::Initial,&processes)?;}
  return Ok((root,TargetMode::Legacy062))
 }
 let r:serde_json::Value=serde_json::from_slice(&fs::read(&record)?)?;
 if r["schema"]!=1||r["channel"]!="GLOBAL"||r["manifest"]["release"].as_str()!=Some(b.version)||r["archive_sha256"].as_str().is_none_or(|h|!h.eq_ignore_ascii_case(b.hash)){return Err(err("Installed Launcher base differs from the pinned required version or digest"))}
 if !matches!(guard,Guard::Fresh|Guard::OwnedRunning|Guard::OwnedStopped|Guard::DevRuntime){return Err(err("Existing NEXT service cannot be verified"))}
 Ok((root,TargetMode::Global))
}
pub fn status()->Option<serde_json::Value>{
 let p=pin()?;let root=root().ok()?;let check=(||->R<(PathBuf,TargetMode)>{let (path,mode)=target()?;prior_runtime_closed(&path,windows_preflight::query_service()?.as_ref())?;
 if mode!=TargetMode::Repair079{
  if split_transport::enabled(){split_transport::ready(&p,mode==TargetMode::Global)?;}else if option_env!("NEXT_SETUP_MODE")==Some("package"){let base=base_pin().ok_or_else(||err("Missing pinned Launcher package"))?;if full_source()?.is_none(){if mode!=TargetMode::Global{pinned_ready(&base)?}pinned_ready(&p)?}}else{pinned_ready(&p)?}
 }Ok((path,mode))})();
 let ready=check.is_ok();let mode=check.as_ref().ok().map(|(_,m)|*m);let dev=windows_preflight::query_service().map(|v|windows_preflight::classify(v.as_ref(),&root)==Guard::DevRuntime).unwrap_or(false);
 let message=if !ready{check.err().unwrap().to_string()}else{match mode.unwrap(){
 TargetMode::Legacy062=>"Exact original CBTTEST 062 receipt recognized. Administrator verification required: Setup will verify all installed files and process ownership before migrating both pinned packages, lock both images against new execution, cooperatively stop the exact idle Product service if needed, preserve the verified old backup, and re-provision. DEV remains untouched.".into(),
 TargetMode::OrphanedProduct=>"Exact stopped Product registration detected. Administrator verification required: Setup will verify account/startup ownership, preserve its registration snapshot, install both pinned packages, and repair the service without deleting account data.".into(),
 TargetMode::Repair079=>"Exact 079 receipts recognized. Administrator verification required: Setup will verify every installed file and repair the stopped/missing Product registration without downloading or replacing packages.".into(),
 TargetMode::Global=>"Verified Launcher base already installed. Download only the selected Package Build; existing Runtime will be reused.".into(),
 TargetMode::Fresh if dev=>"Setup must verify the prior build is closed safely, then switch the exact existing service before reporting success. Save any recording and close previous Capture, Overlay and Launcher before continuing.".into(),
 TargetMode::Fresh if p.channel=="GLOBAL"=>"Installs only Launcher, Runtime and its account service. Sign in to Launcher to check access to CBTTEST or CBT1.".into(),
 TargetMode::Fresh=>"Installs the pinned Launcher and selected Build. Sign in with an authorized account to unlock the installed Build.".into(), TargetMode::SealedRepair=>"Verified signed Install/Repair. Existing exact image is preserved as backup; unknown or changed payload refuses repair.".into(),
 }};
 Some(serde_json::json!({"kind":"package-status","mode":if p.channel=="GLOBAL"{"Launcher installer"}else if option_env!("NEXT_SETUP_MODE")==Some("package"){"Package installer"}else{"Online installer"},"installed":if root.is_dir()&&fs::read_dir(&root).map(|mut d|d.next().is_some()).unwrap_or(false){"Existing installation detected"}else{"Not installed"},"location":root,"channel":p.channel,"version":p.version,"state":if ready{"Ready"}else{"Blocked"},"message":message,"ready":ready}))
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
 use std::io::{Read,Seek,SeekFrom};
 let r=root().ok()?;let parent=r.parent()?;no_links(parent).ok()?;
 let prefixes=[format!(".next-image-transaction-{pid}-"),format!(".next-legacy-migration-{pid}-"),format!(".next-sealed-install-{pid}-")];
 for e in fs::read_dir(parent).ok()?{
  let e=e.ok()?;let name=e.file_name().to_string_lossy().into_owned();
  if !prefixes.iter().any(|p|name.strip_prefix(p).is_some_and(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit()||b==b'-'))){continue}
  let log=e.path().join("transaction.log");no_links(&log).ok()?;
  let mut file=OpenOptions::new().read(true).share_mode(3).open(log).ok()?;let len=file.metadata().ok()?.len();
  file.seek(SeekFrom::Start(len.saturating_sub(64*1024))).ok()?;let mut bytes=vec![];file.take(64*1024).read_to_end(&mut bytes).ok()?;
  let text=String::from_utf8_lossy(&bytes);let last=text.lines().last()?;
  return match last{
   "STAGING"=>Some("Extracting the verified package and checking each file."),
   "PREPARED"|"PREPARED_LOCKED_NO_PRODUCT_PROCESSES"=>Some("Both package images verified. Preparing the destination."),
   "MOVING_PREVIOUS"|"PROMOTING"|"MOVING_EMPTY_LEGACY_DIRECTORY_TREE"|"CREATING_NEW_DIRECTORY_TREE"=>Some("Installing files. Please wait; this step cannot be interrupted."),
   "PROMOTED"|"PROMOTED_BOTH_RECEIPTS"=>Some("Verifying installed file checksums."),
   "VERIFIED"=>Some("Finalizing installation, service registration and shortcuts."),
   "ROLLING_BACK"=>Some("Restoring the previously verified Product."),
   "ROLLED_BACK"=>Some("Previous files restored."),
   "RECOVERY_REQUIRED"=>Some("Installation needs recovery. Keep the verified backup."),
   _ if last.starts_with("MOVE_OLD ")=>Some("Protecting previous Product files in a verified backup."),
   _ if last.starts_with("MOVE_NEW ")=>Some("Installing verified Launcher and selected Build. Do not close Setup."),
   _=>None
  }
 }
 None
}
fn activation_completed(code:i32)->bool{code==0}
fn elevate(archive:&Path,mode:TargetMode,phase:&mut impl FnMut(&str))->R<bool>{
 // Startup already obtained native administrator consent for the same desktop
 // account. Do not trigger a second ShellExecute/runaS prompt.
 if !windows_preflight::is_elevated()?{return Err(err("Setup must receive administrator approval at launch"))}
 let identity=super::startup_elevation::desktop_identity()?;let account=sid()?;if identity.sid!=account{return Err(err("Windows account changed"))}
 let exe=std::env::current_exe()?;no_links(&exe)?;let _hold=OpenOptions::new().read(true).share_mode(1).open(&exe)?;
 let mut child=Command::new(&exe).current_dir(exe.parent().ok_or_else(||err("missing executable directory"))?).arg("--install-pinned-elevated").arg(archive).arg(&account).arg(mode.wire()).creation_flags(0x08000000).spawn()?;
 let pid=child.id();let mut last="";loop{if let Some(status)=child.try_wait()?{let code=status.code().unwrap_or(1);if !activation_completed(code){return Err(err("Installation incomplete. Finish and save any recording, close the previous Capture, Overlay and Launcher safely, then retry verified Setup. No successful activation was confirmed."))}return Ok(false)}if let Some(value)=install_phase(pid){if value!=last{last=value;phase(value);}}std::thread::sleep(std::time::Duration::from_millis(500));}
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
fn write_recovery_file(path:&Path,bytes:&[u8])->R<()>{
 use std::io::Write;
 no_links(path)?;let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(path)?;f.write_all(bytes)?;f.sync_all()?;Ok(())
}
fn snapshot_registration(root:&Path)->R<PathBuf>{
 use base64::Engine;
 let parent=root.parent().ok_or_else(||err("missing Product parent"))?;protected_parent(parent)?;
 let before=windows_preflight::query_service()?;let guard=windows_preflight::classify(before.as_ref(),root);
 let mode=match guard{Guard::Fresh=>"fresh",Guard::OwnedStopped=>"exact-stopped-product",Guard::OwnedRunning=>"exact-product",Guard::DevRuntime=>return Err(err("NEXT Setup preserves Build-DEV")),_=>return Err(err("NEXT service ownership changed before recovery snapshot"))};
 let txn=parent.join(format!(".next-registration-recovery-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()));
 no_links(&txn)?;fs::create_dir(&txn)?;protected_parent(&txn)?;
 write_recovery_file(&txn.join("service-before.json"),&serde_json::to_vec_pretty(&serde_json::json!({"mode":mode,"service":before}))?)?;
 // Preserve prior exact DEV task XML/SDDL before native transition; no credentials copied.
 if guard==Guard::DevRuntime{
  let old=prior_dev_root(root,before.as_ref())?.ok_or_else(||err("missing previous exact root"))?;
  let account=sid()?;let task=task_snapshot_mode(&old,&account,true)?;if task["present"].as_bool()!=Some(true){return Err(err("Previous startup task did not verify"))}
  for (key,file,max) in [("xml_base64","NEXT-Container-User-before.xml",1024*1024),("sddl_base64","NEXT-Container-User-before.sddl",65536)]{let raw=base64::engine::general_purpose::STANDARD.decode(task[key].as_str().ok_or_else(||err("missing prior task backup"))?)?;if raw.is_empty()||raw.len()>max{return Err(err("invalid prior task backup"))}write_recovery_file(&txn.join(file),&raw)?;}
 }else{
  let account=sid()?;
  let task=task_snapshot(root,&account)?;
  let present=task["present"].as_bool()==Some(true);
  let mut needs_orphan_confirmation=false;
  let mut orphan_credentials_absent=false;
  if matches!(guard,Guard::OwnedStopped|Guard::OwnedRunning){product_owner(&account)?;}
  else if present{
   orphan_credentials_absent=product_owner_files_absent()?;
   if !orphan_credentials_absent{product_owner(&account)?;}
   // Fresh empty known root with stale same-account/same-path task needs
   // explicit recovery approval, even if prior account settings are intact.
   let empty=path_absent(root)?||(root.is_dir()&&fs::read_dir(root)?.next().is_none());
   let worker=root.join("NEXT Container").join("NEXT Container User.exe");
   let absent=path_absent(&worker)?;
   if empty||orphan_credentials_absent{
    let rooted=root==&self::root()?&&protected_parent(parent).is_ok();
    let idle=next_rust_setup::legacy_migration::orphan_owned_processes(root)?.is_empty();
    let decision=orphan_decision(guard==Guard::Fresh,empty,absent,true,rooted,true,idle);
    if !cfg!(feature="sealed-build-identity")||decision!=OrphanDecision::RequireConfirmation{
     return Err(err("The old startup task lacks authenticated installation ownership. Preserve it and use approved recovery; nothing replaced."));
    }
    needs_orphan_confirmation=true;
   }
  }
  if task["present"].as_bool()==Some(true){
   let raw=task["xml_base64"].as_str().ok_or_else(||err("missing task XML backup"))?;
   let xml=base64::engine::general_purpose::STANDARD.decode(raw)?;
   if xml.len()>1024*1024{return Err(err("task XML backup too large"))}
        write_recovery_file(&txn.join("NEXT-Container-User-before.xml"),&xml)?;
     let sd=task["sddl_base64"].as_str().ok_or_else(||err("missing existing task security descriptor"))?;
     let sddl=base64::engine::general_purpose::STANDARD.decode(sd)?;
     if sddl.is_empty()||sddl.len()>65536{return Err(err("invalid task security descriptor backup"))}
     write_recovery_file(&txn.join("NEXT-Container-User-before.sddl"),&sddl)?;
     if needs_orphan_confirmation{
      confirm_same_root_orphan(root)?;
      if windows_preflight::classify(windows_preflight::query_service()?.as_ref(),root)!=Guard::Fresh||
        (if orphan_credentials_absent{!product_owner_files_absent()?}else{product_owner(&account).is_err()})||task_snapshot(root,&account)?!=task||
        !next_rust_setup::legacy_migration::orphan_owned_processes(root)?.is_empty(){
       return Err(err("Startup ownership changed during confirmation; nothing replaced."));
      }
      write_recovery_file(&txn.join("same-root-orphan-approved.txt"),b"Same account and exact stopped recognized root; XML/security backup retained; explicit owner approval")?;
     }
  }else{write_recovery_file(&txn.join("NEXT-Container-User-before.absent"),b"Task was absent")?}
  if matches!(guard,Guard::OwnedStopped|Guard::OwnedRunning){
   let sc=system_directory()?.join("sc.exe");no_links(&sc)?;
   for action in ["qc","qfailure","qfailureflag","sdshow"]{
    let result=Command::new(&sc).args([action,"NEXT Container"]).creation_flags(0x08000000).output()?;
    if !result.status.success()||result.stdout.len()>65536{return Err(err("Could not back up exact Product SCM configuration; no changes made"))}
    write_recovery_file(&txn.join(format!("service-{action}.txt")),&result.stdout)?;
   }
  }
 }
 Ok(txn)
}
/// Recheck the exact stopped task snapshot throughout signed promotion. This
/// is read-only; a race or changed ACL never authorizes replacement.
fn verify_task_recovery_snapshot(root:&Path,txn:&Path)->R<()>{verify_task_recovery_snapshot_mode(root,txn,false)}
fn verify_task_recovery_snapshot_mode(root:&Path,txn:&Path,allow_running:bool)->R<()>{
 use base64::Engine;
 let absent=txn.join("NEXT-Container-User-before.absent");
 let xml=txn.join("NEXT-Container-User-before.xml");let sd=txn.join("NEXT-Container-User-before.sddl");
 if path_absent(&absent)?&&path_absent(&xml)?&&path_absent(&sd)?{return Err(err("required startup recovery snapshot missing"))} // distinct DEV is skipped by caller
 let account=sid()?;let now=task_snapshot_mode(root,&account,allow_running)?;
 if !path_absent(&absent)?{if now["present"].as_bool()==Some(false){return Ok(())}return Err(err("Startup task appeared during installation; preserve existing registration."))}
 let prev_xml=read_small(&xml,1024*1024)?;let prev_sd=read_small(&sd,65536)?;
 let actual_xml=base64::engine::general_purpose::STANDARD.decode(now["xml_base64"].as_str().ok_or_else(||err("Startup task disappeared or changed during recovery"))?)?;
 let actual_sd=base64::engine::general_purpose::STANDARD.decode(now["sddl_base64"].as_str().ok_or_else(||err("Startup task security disappeared or changed during recovery"))?)?;
 if prev_xml!=actual_xml||prev_sd!=actual_sd{return Err(err("Startup task or its security changed during package preparation; nothing replaced."))}Ok(())
}
fn prior_dev_root(root:&Path,svc:Option<&windows_preflight::ServiceInfo>)->R<Option<PathBuf>>{
 if windows_preflight::classify(svc,root)!=Guard::DevRuntime{return Ok(None)}
 let s=svc.ok_or_else(||err("missing prior SCM identity"))?;
 let old=decode_prior_dev_root(&s.binary)?;let exe=old.join("NEXT Container").join("NEXT Container.exe");no_links(&exe)?;Ok(Some(old))
}
fn decode_prior_dev_root(binary:&str)->R<PathBuf>{
 let raw=binary.strip_prefix('"').and_then(|v|v.strip_suffix("\" --service")).ok_or_else(||err("unexpected prior SCM command"))?;
 let exe=PathBuf::from(raw);let old=exe.parent().and_then(Path::parent).ok_or_else(||err("invalid prior SCM executable"))?.to_path_buf();
 if !old.is_absolute()||!old.file_name().is_some_and(|x|x.to_string_lossy().eq_ignore_ascii_case("Build-DEV"))||!exe.to_string_lossy().eq_ignore_ascii_case(&old.join("NEXT Container").join("NEXT Container.exe").to_string_lossy()){return Err(err("unexpected prior SCM root"))}
 Ok(old)
}
fn prior_runtime_closed(root:&Path,svc:Option<&windows_preflight::ServiceInfo>)->R<()>{
 if let Some(old)=prior_dev_root(root,svc)?{
  if !next_rust_setup::legacy_migration::prior_retirement_processes(&old)?.is_empty(){return Err(err("Previous build has no verified retirement acknowledgement. Finish and save any recording, close Capture, Overlay and Launcher safely; no files or service changed by this preflight."))}
  let account=sid()?;if task_snapshot_mode(&old,&account,true)?["present"].as_bool()!=Some(true){return Err(err("Previous runtime startup task ownership cannot be verified. No unsafe switch."))}
 }Ok(())
}
fn provision_verified(root:&Path,transaction:&Path,recover_existing:bool)->R<bool>{
 // Only verified files reach this stage. Do not roll file image back beneath
 // a partially started service; retain transaction/registration snapshot.
 let svc=windows_preflight::query_service()?;let guard=windows_preflight::classify(svc.as_ref(),root);
 match guard{
  Guard::DevRuntime=>return Err(err("NEXT Setup preserves Build-DEV")),
  Guard::Fresh if !recover_existing=>{},
  Guard::OwnedStopped if recover_existing=>{owner_and_task(root)?;},
  _=>return Err(err("A different or unexpected NEXT service appeared during installation. Verified files and recovery snapshot retained; no service replaced."))
 }
 let exe=root.join("NEXT Container").join("NEXT Setup Provisioner.exe");let account=sid()?;
 no_links(&exe)?;protected_parent(&exe)?;
 let status=Command::new(&exe).current_dir(exe.parent().unwrap()).args(["--setup-elevated",&account,"--quiet"]).creation_flags(0x08000000).status()?;
 if !status.success(){return Err(err(if cfg!(feature="sealed-build-identity"){"Files verified but Container provisioning failed. Recovery snapshot and previous image retained. Close Product safely and retry this exact signed Setup using the same Windows account; if the startup task belongs to another installation/account, use approved uninstall or migration, never delete it manually."}else{"Files verified but Container provisioning failed; recovery snapshot and prior verified backup retained. Retry the pinned Setup's exact-079 registration repair."}))}
 let svc=windows_preflight::query_service()?;
 if windows_preflight::classify(svc.as_ref(),root)!=Guard::OwnedRunning||svc.as_ref().is_none_or(|x|x.startup!=2){return Err(err("Installed service did not verify as running and automatic; keep recovery snapshot."))}
 product_owner(&account)?;
 let activated_task=task_snapshot_mode(root,&account,true)?;if activated_task["present"].as_bool()!=Some(true)||activated_task["enabled"].as_bool()!=Some(true){return Err(err("Product startup task did not verify after service activation; installation incomplete."))}
 fs::write(transaction.join("provisioned.txt"),"NEXT Container running, automatic LocalService; exact Product owner/task verified")?;
 Ok(false)
}
 const REPAIR_MARKER:&str="@repair-installed-079";
 #[cfg(feature="sealed-build-identity")]
 const GLOBAL_REPAIR_MARKER:&str="@repair-exact-global100";
 #[cfg(feature="sealed-build-identity")]
 fn exact_global_repair(root:&Path,p:&Pin)->R<()>{
  if p.channel!="GLOBAL"{return Err(err("Global repair requires Global release"))}
  let (signed,_)=signed_profile(p)?;
  next_rust_setup::identity_transaction::verify_global_registration_repair(root,&signed.signed())?;
  Ok(())
 }
pub fn download_and_install(control:&InstallControl,mut progress:impl FnMut(u64,u64),mut sealing:impl FnMut(&str))->R<(bool,Option<String>)>{ if split_transport::enabled(){return split_transport::install(control,progress,sealing)}
 let p=pin().ok_or_else(||err("no authenticated package pin in this installer"))?;let (installed_root,mode)=target()?;prior_runtime_closed(&installed_root,windows_preflight::query_service()?.as_ref())?;let existing_base=mode==TargetMode::Global;
 if mode==TargetMode::Repair079{if control.cancelled()||!control.seal(){return Err(cancelled())}sealing("Starting approved administrator registration repair.");let deferred=elevate(Path::new(REPAIR_MARKER),mode,&mut sealing)?;return Ok((deferred,create_user_shortcuts(&installed_root).err().map(|e|e.to_string())))}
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
  if control.cancelled(){return Err(cancelled())}if target()?!=(installed_root.clone(),mode){return Err(err("Installation target changed during package preparation"))}if !control.seal(){return Err(cancelled())}Ok(())
 })();
 if let Err(e)=result{let _=cleanup();return Err(e)}
 sealing("Starting approved administrator installation.");let deferred=match elevate(&archive,mode,&mut sealing){Ok(false)=>false,Ok(true)=>{let _=cleanup();return Err(err("Activation incomplete; retry verified Setup"))},Err(e)=>{let _=cleanup();return Err(e)}};
 let mut warning=create_user_shortcuts(&installed_root).err().map(|e|e.to_string());if cleanup(){warning=Some("Installation verified; temporary package cleanup incomplete.".to_owned())}Ok((deferred,warning))
}
pub fn elevated_worker(args:&[std::ffi::OsString])->R<bool>{
 let p=pin().ok_or_else(||err("install worker requires an immutable embedded release pin"))?;
 if args.len()!=4||args[0]!="--install-pinned-elevated"||!windows_preflight::is_elevated()?||args[2].to_str()!=Some(sid()?.as_str()){return Err(err("Administrator approval must use the same Windows account"))}
 let (root,mode)=target()?;if args[3].to_str()!=Some(mode.wire()){return Err(err("Installation mode changed after approval; retry to review current state"))}
 prior_runtime_closed(&root,windows_preflight::query_service()?.as_ref())?;
 let parent=root.parent().ok_or_else(||err("missing company folder"))?;no_links(parent)?;if !parent.exists(){fs::create_dir(parent)?}no_links(parent)?;protected_parent(parent)?;
 let verify=|at:&Path|->R<()>{
   let exe=at.join("NEXT Container").join("NEXT Setup Provisioner.exe");no_links(&exe)?;protected_parent(at)?;protected_parent(exe.parent().unwrap())?;protected_parent(&exe)?;
   let status=Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").creation_flags(0x08000000).status()?;
   if !status.success(){return Err(err("package Provisioner verification failed"))}Ok(())
 };
  #[cfg(feature="sealed-build-identity")]
 if args[1].to_str()==Some(GLOBAL_REPAIR_MARKER){
  if mode!=TargetMode::SealedRepair||p.channel!="GLOBAL"{return Err(err("Exact Global registration repair is not authorized for this mode"))}
  exact_global_repair(&root,&p)?;
  let snapshot=snapshot_registration(&root)?;
  prior_runtime_closed(&root,windows_preflight::query_service()?.as_ref())?;
  if !next_rust_setup::legacy_migration::orphan_owned_processes(&root)?.is_empty(){return Err(err("Close Product activity safely before Global repair"))}
  exact_global_repair(&root,&p)?;verify(&root)?;
  let deferred=provision_verified(&root,&snapshot,true)?;
  if !deferred{next_rust_setup::identity_service_sid::finish_global_provisioning(&root,&snapshot)?;}
  exact_global_repair(&root,&p)?;
  return Ok(deferred)
 }
if mode==TargetMode::Repair079{
  if args[1].to_str()!=Some(REPAIR_MARKER)||!legacy_policy(){return Err(err("invalid exact registration repair request"))}
  let snapshot=snapshot_registration(&root)?;
  next_rust_setup::legacy_migration::verify_079_registration_repair(&root,protected_parent)?;
  verify(&root)?;return provision_verified(&root,&snapshot,true)
 }
 let archive=Path::new(&args[1]);no_links(archive)?;let archive=archive.canonicalize()?;let tmp=std::env::temp_dir().canonicalize()?;if !archive.starts_with(&tmp){return Err(err("package is not in the local Temp directory"))}
  let split_profile=if split_transport::enabled(){Some(archive.clone())}else{None};
 let split_dir;let archive=if let Some(profile)=&split_profile{let (d,a)=split_transport::worker_profile(profile,&p,mode)?;split_dir=Some(d);a}else{split_dir=None;if fs::metadata(&archive)?.len()!=p.size{return Err(err("package size changed before elevation"))}archive};
 #[cfg(feature="sealed-build-identity")]{
 use next_rust_setup::identity_transaction::{install_verified,add_verified_build,Archives};
 let (signed,base_signed)=signed_profile(&p)?;
 if mode==TargetMode::Global{
 let b=base_pin().ok_or_else(||err("missing signed Global pin"))?;let old=base_signed.as_ref().ok_or_else(||err("missing signed Global descriptor"))?;
 let result=add_verified_build(&root,&archive,p.hash,p.channel,p.version,b.hash,&old.signed(),&signed.signed(),verify,verify)?;
 let svc=windows_preflight::query_service()?;let guard=windows_preflight::classify(svc.as_ref(),&root);
 if guard!=Guard::OwnedRunning{provision_verified(&root,&result.transaction,true)?;}
 next_rust_setup::identity_service_sid::verify_started(&root)?;
 let account=sid()?;product_owner(&account)?;let activated_task=task_snapshot_mode(&root,&account,true)?;if activated_task["present"].as_bool()!=Some(true)||activated_task["enabled"].as_bool()!=Some(true){return Err(err("Product startup task did not verify; installation incomplete."))}
 fs::write(result.transaction.join("provisioned.txt"),"Verified signed Build identity committed; Global/Runtime reused. User entitlement required; Product service verified.")?;
 return Ok(false)
 }
 if !matches!(mode,TargetMode::Fresh|TargetMode::SealedRepair){return Err(err("Legacy migration requires a separate immutable approved profile; sealed installer refuses fallback"))}
 let snapshot=snapshot_registration(&root)?;
 let other_base=if p.channel=="GLOBAL"||split_transport::enabled(){None}else{Some(archive.parent().ok_or_else(||err("missing Temp folder"))?.join("NEXT Launcher Package.7z"))};
 let b=base_pin();
 if let (Some(path),Some(pin))=(&other_base,&b){no_links(path)?;if fs::metadata(path)?.len()!=pin.size{return Err(err("Launcher archive size changed after UAC"))}}
 let archives=if split_transport::enabled(){None}else{Some(if p.channel=="GLOBAL"{Archives{base:&archive,base_sha:p.hash,base_version:p.version,build:None}}else{let b=b.as_ref().ok_or_else(||err("missing authenticated Global pin"))?;Archives{base:other_base.as_ref().ok_or_else(||err("missing Launcher archive"))?,base_sha:b.hash,base_version:b.version,build:Some((&archive,p.hash,p.channel,p.version))}})};
 let who=windows_preflight::query_service()?;let original=windows_preflight::classify(who.as_ref(),&root);
 let signed_raw=signed.signed();
 let quiescent=||->R<()>{let now=windows_preflight::query_service()?;let g=windows_preflight::classify(now.as_ref(),&root);
 if g!=original||!matches!(g,Guard::Fresh|Guard::OwnedStopped|Guard::DevRuntime)||!next_rust_setup::legacy_migration::orphan_owned_processes(&root)?.is_empty(){return Err(err("Product runtime/registration changed during signed Install; no unsafe swap"))}if g==Guard::DevRuntime{let old=who.as_ref().ok_or_else(||err("missing initial prior service"))?;let new=now.as_ref().ok_or_else(||err("missing current prior service"))?;if old.binary!=new.binary||old.account!=new.account||old.state!=new.state||old.kind!=new.kind||old.startup!=new.startup||old.pid!=new.pid{return Err(err("Prior service identity changed; no unsafe swap"))}prior_runtime_closed(&root,now.as_ref())?;let prior=prior_dev_root(&root,now.as_ref())?.ok_or_else(||err("missing prior root"))?;verify_task_recovery_snapshot_mode(&prior,&snapshot,true)?;}else{verify_task_recovery_snapshot(&root,&snapshot)?}Ok(())};
  let result=if let (Some(profile),Some(dir))=(split_profile.as_ref(),split_dir.as_ref()){
 next_rust_setup::identity_transaction::install_split_verified(&root,profile,dir,split_transport::mode(&p),&signed_raw,(mode==TargetMode::SealedRepair).then_some(&signed_raw),quiescent,verify)?
 }else{install_verified(&root,archives.as_ref().ok_or_else(||err("missing archive plan"))?,&signed_raw,(mode==TargetMode::SealedRepair).then_some(&signed_raw),quiescent,verify)?};
 fs::write(result.transaction.join("registration-recovery-snapshot.txt"),snapshot.to_string_lossy().as_bytes())?;
 let deferred=provision_verified(&root,&result.transaction,mode==TargetMode::SealedRepair)?;
 if !deferred{if p.channel=="GLOBAL"{next_rust_setup::identity_service_sid::finish_global_provisioning(&root,&result.transaction)?;}else{next_rust_setup::identity_service_sid::verify_started(&root)?}}
 return Ok(deferred)
 }
 let recovery=if matches!(mode,TargetMode::Legacy062|TargetMode::OrphanedProduct){Some(snapshot_registration(&root)?)}else{None};
 let transaction=if option_env!("NEXT_SETUP_MODE")==Some("package"){
  let b=base_pin().ok_or_else(||err("missing trusted Launcher package pin"))?;
  if mode==TargetMode::Global{
   next_rust_setup::component_package::install_build_into_global_checked(&archive,p.hash,p.channel,p.version,&root,b.hash,verify,verify)?.transaction
  }else{
   let base_archive=archive.parent().ok_or_else(||err("missing package Temp folder"))?.join("NEXT Launcher Package.7z");
   no_links(&base_archive)?;if fs::metadata(&base_archive)?.len()!=b.size{return Err(err("Launcher package size changed before elevation"))}
   if mode==TargetMode::Legacy062{
    if !legacy_policy(){return Err(err("unsupported immutable migration release"))}
    next_rust_setup::legacy_migration::migrate_legacy_with_shutdown(&root,next_rust_setup::legacy_migration::LEGACY_062,&base_archive,b.hash,b.version,&archive,p.hash,p.channel,p.version,
     |phase,processes|legacy_runtime(&root,phase,processes),protected_parent,verify,|at|protected_parent(at))?.transaction
   }else{
    next_rust_setup::component_package::install_combined_clean_checked(&base_archive,b.hash,b.version,&archive,p.hash,p.channel,p.version,&root,verify,verify)?.transaction
   }
  }
 }else{image_transaction::install_image_checked(&archive,p.hash,p.metadata_channel,p.version,&root,verify,verify)?.transaction};
 if let Some(snapshot)=recovery{fs::write(transaction.join("registration-recovery-snapshot.txt"),snapshot.to_string_lossy().as_bytes())?;}
 // Existing verified Global reuse does not alter its service.
 if mode==TargetMode::Global{
  let svc=windows_preflight::query_service()?;let guard=windows_preflight::classify(svc.as_ref(),&root);
  let deferred=guard!=Guard::OwnedRunning;fs::write(transaction.join("provisioned.txt"),"Package Build files verified; existing Launcher, Runtime and service untouched. User entitlement gate controls product activation.")?;return Ok(deferred)
 }
 provision_verified(&root,&transaction,matches!(mode,TargetMode::Legacy062|TargetMode::OrphanedProduct))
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
fn protected_parent(path:&Path)->R<()>{protected_parent_mask(path,0x500d_0156)}
// Owner publication holds the directory without delete sharing. Allow only the
// existing ProgramData create-child rights; file ACL and no-replace move checks
// independently reject any writable or foreign credential file.
fn owner_parent(path:&Path)->R<()>{protected_parent_mask(path,0x100d_0040)}
fn protected_parent_mask(path:&Path,write_mask:u32)->R<()>{unsafe{
 let mut name=wide_path(path);let mut owner=ptr::null_mut();let mut acl=ptr::null_mut();let mut desc=ptr::null_mut();
 let rc=GetNamedSecurityInfoW(name.as_mut_ptr(),1,5,&mut owner,ptr::null_mut(),&mut acl,ptr::null_mut(),&mut desc);
 if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}let _desc=Local(desc);
 if !trusted_sid(&sid_string(owner)?)||acl.is_null(){return Err(err("Installation directory owner or ACL is not protected"))}
 let mut info=[0u32;3];if GetAclInformation(acl,info.as_mut_ptr().cast(),12,2)==0||info[0]>4096{return Err(err("Unable to verify installation directory ACL"))}
 // Caller selects whether directory child creation itself is permitted.
 for i in 0..info[0]{let mut ace:H=ptr::null_mut();if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(err("Unable to verify directory ACE"))}
  let a=ace.cast::<u8>();let kind=*a;let flags=*a.add(1);let len=u16::from_le_bytes([*a.add(2),*a.add(3)]) as usize;
  // Inheritance-only writes may affect files created under this parent, so reject unknown grantees too.
  if matches!(kind,0|5|9|11){
    if len<8{return Err(err("Invalid ACL ACE"))}let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
    if mask&write_mask!=0{if kind!=0||len<16{return Err(err("Unsupported writable ACL ACE"))}let who=sid_string(a.add(8).cast())?;if !trusted_sid(&who)&&!(flags&0x08!=0&&who=="S-1-3-0"){return Err(err("Installation folder grants write permission to an untrusted account"))}}
  }
 }
 Ok(())
}}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn same_root_orphan_policy_denies_every_missing_assertion(){
  assert_eq!(orphan_decision(true,true,true,true,true,true,true),OrphanDecision::RequireConfirmation);
  let mut facts=[true;7];for i in 0..7{facts[i]=false;assert_ne!(orphan_decision(facts[0],facts[1],facts[2],facts[3],facts[4],facts[5],facts[6]),OrphanDecision::RequireConfirmation);facts[i]=true;}
 }
 #[test]fn startup_recovery_reason_is_specific_and_non_destructive(){
  assert!(task_recovery_message("different-account").contains("different Windows account"));
  assert!(task_recovery_message("different-path").contains("different or unverifiable installation path"));
  assert!(task_recovery_message("active-task").contains("not force-stop"));
  assert!(task_recovery_message("security-unreadable").contains("security descriptor"));
  assert!(task_recovery_message("unknown").contains("no automatic replacement"));
 }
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



#[cfg(test)] mod activation_096_tests{
 use super::*;
 #[test]fn only_zero_completes(){assert!(activation_completed(0));assert!(!activation_completed(10));assert!(!activation_completed(1));assert!(!activation_completed(-1));}
 #[test]fn exact_previous_path_only(){
  let cmd=r#""C:\ShadowPlay-NEXT\Build-DEV\NEXT Container\NEXT Container.exe" --service"#;
  assert_eq!(decode_prior_dev_root(cmd).unwrap(),PathBuf::from(r"C:\ShadowPlay-NEXT\Build-DEV"));
  for cmd in [r#""C:\ShadowPlay-NEXT\Build-DEV\NEXT Container\NEXT Container.exe" --service --test"#,r#""C:\Other\NEXT Container\NEXT Container.exe" --service"#,r#""Build-DEV\NEXT Container\NEXT Container.exe" --service"#,r#""C:\Build-DEV\fake\NEXT Container.exe" --service"#,r#"C:\Build-DEV\NEXT Container\NEXT Container.exe --service"#]{assert!(decode_prior_dev_root(cmd).is_err(),"{cmd}");}
 }
}

#[path="dynamic_online.rs"] pub mod dynamic;
