use std::{io,path::PathBuf,process::Command};
use std::os::windows::process::CommandExt;
const CREATE_NO_WINDOW:u32=0x08000000;
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn err(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
pub fn detected()->Option<String>{wry::webview_version().ok().filter(|v|!v.trim().is_empty()&&v!="0.0.0.0")}
/// No runtime bundled. On a missing Runtime only, ask the installer user before
/// downloading the official Microsoft Evergreen Bootstrapper. Refuse untrusted
/// or non-Microsoft Authenticode certificates. Recheck after completion.
pub fn ensure()->R<bool>{
 if let Some(v)=detected(){super::log(&format!("WebView2 Runtime detected: {v}; no download"));return Ok(true)}
 let body=wide("Microsoft Edge WebView2 Runtime is required to display Setup. Download and install the shared Microsoft Runtime now?");
 let caption=wide("ShadowPlay NEXT Setup");
 let yes=unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),body.as_ptr(),caption.as_ptr(),0x24)}==6;
 if !yes{return Ok(false)}
 // Use the system Windows PowerShell path and a constant script. No user data
 // or network-supplied instructions are executed as shell code.
 let sys=std::env::var_os("SystemRoot").ok_or_else(||err("Windows system directory unavailable"))?;
 let powershell=PathBuf::from(sys).join("System32/WindowsPowerShell/v1.0/powershell.exe");
 let script=r#"
$ErrorActionPreference='Stop'
$dir=Join-Path ([IO.Path]::GetTempPath()) ('NEXT-WebView2-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($dir)|Out-Null
$exe=Join-Path $dir 'MicrosoftEdgeWebview2Setup.exe'
try {
 Invoke-WebRequest -UseBasicParsing -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $exe -TimeoutSec 60
 $s=Get-AuthenticodeSignature -LiteralPath $exe
 if($s.Status -ne 'Valid' -or !$s.SignerCertificate -or $s.SignerCertificate.Subject -notmatch '(?:^|,\s*)CN=Microsoft Corporation(?:,|$)'){throw 'Microsoft Authenticode validation failed.'}
 $proc=Start-Process -FilePath $exe -ArgumentList '/silent','/install' -PassThru
 if(!$proc.WaitForExit(600000)){throw 'Microsoft Runtime installer did not complete yet.'}
 if($proc.ExitCode -ne 0){throw ('Microsoft installer exit '+$proc.ExitCode)}
} finally {
 if(Test-Path -LiteralPath $exe){Remove-Item -LiteralPath $exe -Force -ErrorAction SilentlyContinue}
 if((Test-Path -LiteralPath $dir) -and -not (Get-ChildItem -LiteralPath $dir -Force -ErrorAction SilentlyContinue)){Remove-Item -LiteralPath $dir -Force -ErrorAction SilentlyContinue}
}
"#;
 let status=Command::new(powershell).args(["-NoProfile","-NonInteractive","-Command",script]).creation_flags(CREATE_NO_WINDOW).status()?;
 if !status.success(){return Err(err("Microsoft WebView2 Runtime installation failed. Connect to the Internet and retry."))}
 if let Some(v)=detected(){super::log(&format!("WebView2 Runtime installed: {v}"));Ok(true)}else{Err(err("Runtime installer completed but WebView2 is not available. Restart Windows if required and retry."))}
}