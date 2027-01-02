use std::{io::{self,Read,Write},path::{Path,PathBuf},process::{Command,Stdio},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use std::os::windows::{ffi::OsStringExt,fs::OpenOptionsExt,process::CommandExt};
use sha2::{Digest,Sha256};
const CREATE_NO_WINDOW:u32=0x08000000;
const MAX_BOOTSTRAPPER:u64=16*1024*1024;
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn err(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
#[link(name="kernel32")]unsafe extern "system"{fn GetSystemDirectoryW(path:*mut u16,size:u32)->u32;}
fn powershell()->R<(PathBuf,PathBuf)>{
 let mut w=vec![0u16;32768];let n=unsafe{GetSystemDirectoryW(w.as_mut_ptr(),w.len()as u32)}as usize;
 if n==0||n>=w.len(){return Err(err("Windows system directory unavailable"))}
 let home=PathBuf::from(std::ffi::OsString::from_wide(&w[..n])).join("WindowsPowerShell/v1.0");
 let exe=home.join("powershell.exe");let modules=home.join("Modules");
 use std::os::windows::fs::MetadataExt;
 for p in exe.ancestors().chain(modules.ancestors()){if std::fs::symlink_metadata(p)?.file_attributes()&0x400!=0{return Err(err("Linked Windows PowerShell path refused"))}}
 if !exe.is_file()||!modules.is_dir(){return Err(err("Windows PowerShell unavailable"))}
 Ok((exe,modules))
}
fn system_ps(exe:&Path,modules:&Path,script:&str,stage:&Path)->Command{
 let mut c=Command::new(exe);c.current_dir(stage).env("PSModulePath",modules).args(["-NoLogo","-NoProfile","-NonInteractive","-Command",script]).creation_flags(CREATE_NO_WINDOW);c
}
const DOWNLOAD:&str=r#"
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$r=Microsoft.PowerShell.Utility\Invoke-WebRequest -UseBasicParsing -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -TimeoutSec 60
$stream=$r.RawContentStream
if($null -eq $stream -or $stream.Length -lt 4096 -or $stream.Length -gt 16777216){throw 'Invalid Microsoft Bootstrapper response length.'}
$stream.Position=0
$stream.CopyTo([Console]::OpenStandardOutput())
"#;
const AUTHENTICODE:&str=r#"
$ErrorActionPreference='Stop'
$s=Microsoft.PowerShell.Security\Get-AuthenticodeSignature -LiteralPath $env:NEXT_WEBVIEW2_BOOTSTRAPPER
if($s.Status -ne 'Valid' -or !$s.SignerCertificate -or $s.SignerCertificate.Subject -notmatch '(?:^|,\s*)CN=Microsoft Corporation(?:,|$)'){throw 'Microsoft Authenticode validation failed.'}
"#;
fn copy_bounded(mut input:impl Read,mut out:impl Write,max:u64)->R<u64>{
 let mut total=0u64;let mut b=[0u8;65536];
 loop{let n=input.read(&mut b)?;if n==0{break}total=total.checked_add(n as u64).ok_or_else(||err("Bootstrapper length overflow"))?;if total>max{return Err(err("Microsoft Bootstrapper response exceeded limit"))}out.write_all(&b[..n])?}Ok(total)
}
fn download(ps:&Path,modules:&Path,stage:&Path,file:&mut std::fs::File)->R<u64>{
 // PowerShell never gets a file path to write. Rust keeps the CREATE_NEW
 // protected file open exclusively and streams only the official response.
 let mut child=system_ps(ps,modules,DOWNLOAD,stage).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
 let mut stdout=child.stdout.take().ok_or_else(||err("Microsoft Bootstrapper stream unavailable"))?;
 let copied=copy_bounded(&mut stdout,&mut *file,MAX_BOOTSTRAPPER);
 drop(stdout);
 if copied.is_err(){let _=child.kill();let _=child.wait();return copied}
 let status=child.wait()?;let n=copied?;if !status.success()||n<4096{return Err(err("Official Microsoft WebView2 Bootstrapper download failed"))}file.sync_all()?;Ok(n)
}
fn held_digest(file:&mut std::fs::File)->R<(u64,String)>{
 use std::io::{Seek,SeekFrom};file.seek(SeekFrom::Start(0))?;let mut hash=Sha256::new();let count=io::copy(file,&mut hash)?;Ok((count,format!("{:x}",hash.finalize())))
}
fn install_official()->R<()>{
 use super::protected_stage as protected;
 if !super::startup_elevation::elevated()?{return Err(err("WebView2 Runtime missing. Restart NEXT Setup and approve administrator access."))}
 let _identity=super::startup_elevation::desktop_identity()?;
 let parent=std::env::current_dir()?;
 // The outer elevated SFX created this admin/SYSTEM-only protected directory
 // and holds it while the inner runs. If that authority is absent, fail closed.
 let _ancestors=protected::lock_parent_chain(&parent)?;
 let _parent=protected::verify_locked_directory(&parent)?;
 let stage=parent.join(format!("NEXT-WebView2-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()));
 let directory=protected::create_removable_directory(&stage)?;
 let exe=stage.join("MicrosoftEdgeWebview2Setup.exe");
 let mut running=false;
 let result=(||->R<()>{
  let (ps,modules)=powershell()?;let _ps=std::fs::OpenOptions::new().read(true).share_mode(1).open(&ps)?;
  let mut file=protected::create_file(&exe)?;let expected=download(&ps,&modules,&stage,&mut file)?;drop(file);
  // Validate exact protected file ACL and keep this non-write/non-delete-shared
  // handle alive through Authenticode validation and actual execution.
  let mut held=protected::lock_file(&exe)?;let before=held_digest(&mut held)?;
  if before.0!=expected||before.0<4096||before.0>MAX_BOOTSTRAPPER{return Err(err("Microsoft Bootstrapper size changed"))}
  let status=system_ps(&ps,&modules,AUTHENTICODE,&stage).env("NEXT_WEBVIEW2_BOOTSTRAPPER",&exe).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
  if !status.success(){return Err(err("Official Microsoft WebView2 Bootstrapper Authenticode validation failed"))}
  if held_digest(&mut held)?!=before{return Err(err("Microsoft Bootstrapper changed during signature verification"))}
  let mut child=Command::new(&exe).current_dir(&stage).args(["/silent","/install"]).creation_flags(CREATE_NO_WINDOW).spawn()?;running=true;
  let start=Instant::now();loop{if let Some(status)=child.try_wait()?{running=false;if !status.success(){return Err(err("Microsoft WebView2 Runtime installer failed"))}break}
   if start.elapsed()>Duration::from_secs(600){return Err(err("Microsoft WebView2 Runtime installer is still running. Retry Setup after it finishes."))}std::thread::sleep(Duration::from_millis(250))}
  drop(held);Ok(())
 })();
 // No path cleanup when a process can still be using the file. Otherwise
 // remove only this exact owned leaf and release the directory by its handle.
 if running{drop(directory)}else{let _=std::fs::remove_file(&exe);protected::remove_empty_stage(directory)}
 result
}
pub fn detected()->Option<String>{wry::webview_version().ok().filter(|v|!v.trim().is_empty()&&v!="0.0.0.0")}
pub fn ensure()->R<bool>{
 if let Some(v)=detected(){super::log(&format!("WebView2 Runtime detected: {v}; no download"));return Ok(true)}
 let body=wide("Microsoft Edge WebView2 Runtime is required to display Setup. Download and install the shared Microsoft Runtime now?");
 let caption=wide("ShadowPlay NEXT Setup");
 let yes=unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),body.as_ptr(),caption.as_ptr(),0x24)}==6;
 if !yes{return Ok(false)}
 if let Err(e)=install_official(){return Err(err(&format!("WebView2 Runtime is missing. Setup could not securely install the official prerequisite: {e}. Install Microsoft Edge WebView2 Runtime from Microsoft and retry NEXT Setup.")))}
 if let Some(v)=detected(){super::log(&format!("WebView2 Runtime installed: {v}"));Ok(true)}else{Err(err("Runtime installer completed but WebView2 is not available. Restart Windows if required and retry."))}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn bounded_microsoft_binary_stream(){
  let mut out=vec![];assert_eq!(copy_bounded(&b"abc"[..],&mut out,3).unwrap(),3);assert_eq!(out,b"abc");
  let mut out=vec![];assert!(copy_bounded(&b"abcd"[..],&mut out,3).is_err());assert!(out.is_empty());
 }
 #[test]fn official_source_and_signature_contract(){
  assert!(DOWNLOAD.contains("https://go.microsoft.com/fwlink/p/?LinkId=2124703"));assert!(!DOWNLOAD.contains("-OutFile"));
  assert!(AUTHENTICODE.contains("Get-AuthenticodeSignature"));assert!(AUTHENTICODE.contains("Microsoft Corporation"));assert!(AUTHENTICODE.contains("Status -ne 'Valid'"));
 }
}

