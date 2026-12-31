use std::{path::PathBuf,process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/setup.ico");
    for key in ["NEXT_SETUP_SPLIT_097","NEXT_SETUP_MODE","NEXT_SETUP_CHANNEL","NEXT_SETUP_VERSION","NEXT_SETUP_PIN_FILE_ID","NEXT_SETUP_PIN_SHA256","NEXT_SETUP_PIN_SIZE","NEXT_SETUP_BASE_VERSION","NEXT_SETUP_BASE_PIN_FILE_ID","NEXT_SETUP_BASE_PIN_SHA256","NEXT_SETUP_BASE_PIN_SIZE","NEXT_SETUP_FULL_SHA256","NEXT_SETUP_FULL_SIZE","NEXT_SETUP_FULL_FILENAME"]{println!("cargo:rerun-if-env-changed={key}");if let Ok(value)=std::env::var(key){println!("cargo:rustc-env={key}={value}");}}
    println!("cargo:rerun-if-env-changed=NEXT_SETUP_SFX_PAYLOAD");println!("cargo:rerun-if-env-changed=NEXT_SETUP_INNER_SHA256");
    let out=PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for k in ["NEXT_SETUP_UNINSTALLER_PAYLOAD","NEXT_SETUP_UNINSTALLER_SHA256"]{println!("cargo:rerun-if-env-changed={k}");}
    let maintenance=out.join("next-uninstall.exe");
    if let Some(source)=std::env::var_os("NEXT_SETUP_UNINSTALLER_PAYLOAD").filter(|v|!v.is_empty()){let source=PathBuf::from(source);println!("cargo:rerun-if-changed={}",source.display());std::fs::copy(source,&maintenance).unwrap();}else{std::fs::write(&maintenance,[]).unwrap();}
    if let Ok(pin)=std::env::var("NEXT_SETUP_UNINSTALLER_SHA256"){println!("cargo:rustc-env=NEXT_SETUP_UNINSTALLER_SHA256={pin}");}
    let payload=out.join("setup-sfx.7z");if let Some(source)=std::env::var_os("NEXT_SETUP_SFX_PAYLOAD").filter(|v|!v.is_empty()){let source=PathBuf::from(source);println!("cargo:rerun-if-changed={}",source.display());std::fs::copy(source,&payload).unwrap();}else{std::fs::write(&payload,[]).unwrap();}println!("cargo:rustc-env=NEXT_SETUP_INNER_SHA256={}",std::env::var("NEXT_SETUP_INNER_SHA256").unwrap_or_default());
    println!("cargo:rerun-if-env-changed=NEXT_SETUP_BASE_PAYLOAD");
    let base=out.join("launcher-base.7z");
    if let Some(source)=std::env::var_os("NEXT_SETUP_BASE_PAYLOAD").filter(|v|!v.is_empty()){let source=PathBuf::from(source);println!("cargo:rerun-if-changed={}",source.display());std::fs::copy(source,&base).unwrap();}else{std::fs::write(&base,[]).unwrap();}
    println!("cargo:rerun-if-env-changed=NEXT_SETUP_BUILD_PAYLOAD");
    let build=out.join("shadowplay-build.7z");
    if let Some(source)=std::env::var_os("NEXT_SETUP_BUILD_PAYLOAD").filter(|v|!v.is_empty()){let source=PathBuf::from(source);println!("cargo:rerun-if-changed={}",source.display());std::fs::copy(source,&build).unwrap();}else{std::fs::write(&build,[]).unwrap();}
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return}
    let root=PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out=PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let icon=root.join("assets/setup.ico");
    let rc_file=out.join("setup-icon.rc");
    let res=out.join("setup-icon.res");
    println!("cargo:rerun-if-env-changed=NEXT_SETUP_FILE_VERSION");
    let version=std::env::var("NEXT_SETUP_FILE_VERSION").ok().filter(|v|!v.is_empty()).unwrap_or_else(||"4.10.1001.1".into());
    let numbers=version.split('.').map(|v|v.parse::<u16>()).collect::<Result<Vec<_>,_>>().expect("valid Setup version");
    assert_eq!(numbers.len(),4,"four-part Setup file version");
    assert_eq!(version,numbers.iter().map(u16::to_string).collect::<Vec<_>>().join("."),"canonical Setup file version");
    println!("cargo:rustc-env=NEXT_DYNAMIC_VERSION={version}");
    let comma=numbers.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(",");
    let rc_text=format!(r#"#pragma code_page(65001)
1 ICON "{}"
1 VERSIONINFO
FILEVERSION {}
PRODUCTVERSION {}
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", L"Duluka Studios™\0"
   VALUE "FileDescription", "ShadowPlay NEXT Setup\0"
   VALUE "FileVersion", "{}\0"
   VALUE "OriginalFilename", "NEXT Setup.exe\0"
   VALUE "ProductName", "ShadowPlay NEXT\0"
   VALUE "ProductVersion", "{}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#,icon.display().to_string().replace('\\',"\\\\"),comma,comma,version,version);
    let rc_text=match std::env::var("NEXT_SETUP_MODE").as_deref(){Ok("dynamic")=>rc_text.replace("ShadowPlay NEXT Setup\\0","ShadowPlay NEXT Project\\0").replace("NEXT Setup.exe\\0","NEXT Setup.exe\\0"),Ok("launcher")=>rc_text.replace("ShadowPlay NEXT Setup\\0","NEXT Launcher Setup\\0").replace("NEXT Setup.exe\\0","NEXT Launcher Setup.exe\\0"),Ok("package")=>rc_text.replace("ShadowPlay NEXT Setup\\0","NEXT Package Setup\\0").replace("NEXT Setup.exe\\0","NEXT Package Setup.exe\\0"),_=>rc_text};
    std::fs::write(&rc_file,rc_text).unwrap();
    let rc=std::env::var_os("RC").map(PathBuf::from).or_else(||{
        let pf=std::env::var_os("ProgramFiles(x86)")?;
        let sdk=PathBuf::from(pf).join("Windows Kits/10/bin");
        let mut dirs=std::fs::read_dir(sdk).ok()?.filter_map(Result::ok).map(|e|e.path()).collect::<Vec<_>>();
        dirs.sort();
        dirs.into_iter().rev().map(|p|p.join("x64/rc.exe")).find(|p|p.is_file())
    }).unwrap_or_else(||PathBuf::from("rc.exe"));
    let status=Command::new(rc).arg("/nologo").arg(format!("/fo{}",res.display())).arg(rc_file).status().expect("Windows resource compiler missing");
    assert!(status.success(),"setup icon resource build failed");
    println!("cargo:rustc-link-arg-bin=next-rust-setup={}",res.display());println!("cargo:rustc-link-arg-bin=next-setup-bootstrap={}",res.display());
}