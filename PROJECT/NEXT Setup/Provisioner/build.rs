use std::{env,fs,path::PathBuf,io::Read};
use sha2::{Digest,Sha256};
fn main(){
 let manifest=PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
 println!("cargo:rerun-if-env-changed=SPN_SETUP_PACKAGE_ROOT");
 let root=env::var_os("SPN_SETUP_PACKAGE_ROOT").map(PathBuf::from).unwrap_or_else(||manifest.join("../../../Build/Build-DEV"));
 let digest=|rel:&str|{
  let path=root.join(rel);println!("cargo:rerun-if-changed={}",path.display());
  let mut file=fs::File::open(path).expect("exact release package binary");
  let mut h=Sha256::new();let mut buf=[0u8;65536];loop{let n=file.read(&mut buf).unwrap();if n==0{break}h.update(&buf[..n]);}
  format!("{:x}",h.finalize())
 };
 let pins=format!("const PINS: install::PackageHashes = install::PackageHashes {{container: \"{}\", worker: \"{}\", launcher: \"{}\"}};",digest("NEXT Container/NEXT Container.exe"),digest("NEXT Container/NEXT Container User.exe"),digest("Launcher.exe"));
 fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("package_hashes.rs"),pins).unwrap();
}
