#![windows_subsystem="windows"]
#[path="../../../NEXT Container/src/NEXT Container/core/paths.rs"]
mod paths;
#[path="../../../NEXT Container/src/NEXT Container/core/install.rs"]
mod install;
include!(concat!(env!("OUT_DIR"),"/package_hashes.rs"));
fn main()->Result<(),Box<dyn std::error::Error>>{
    let own=std::env::current_exe()?;
    let target=own.with_file_name("NEXT Container.exe");
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args==["--verify-package"]{return Ok(install::verify_package_only(&target,&PINS)?)}
    if args.len()!=3 || args[0]!="--setup-elevated" || args[2]!="--quiet" {return Err("Run the elevated CBT Setup to provision NEXT Container".into())}
    Ok(install::run_for(target,Some(&PINS))?)
}

#[cfg(test)]
mod pin_tests{
 use super::*;
 #[test]fn actual_release_pins_and_tamper_rejection(){
  let root=std::path::PathBuf::from(std::env::var_os("SPN_TEST_PACKAGE_ROOT").unwrap());
  let exe=root.join("NEXT Container/NEXT Container.exe");
  install::verify_package_only(&exe,&PINS).unwrap();
  let wrong=install::PackageHashes{container:PINS.container,worker:PINS.worker,launcher:"000000"};
  assert!(install::verify_package_only(&exe,&wrong).is_err());
 }
}