use next_rust_setup::{legacy_migration::{migrate_legacy_combined_checked,LEGACY_062},digest_file};
use std::{path::{Path,PathBuf},fs,process::Command,io};
#[test]#[ignore]
fn exact_062_to_079_migration(){
 let root=PathBuf::from(std::env::var_os("NEXT_LEGACY_EXACT_LAB").expect("explicit V fixture"));
 assert!(root.to_str().unwrap().starts_with("V:\\ShadowPlay-NEXT-Package-Validation\\Legacy-Migration-081\\exact-062-lab\\"));
 assert_eq!(digest_file(&root.join(".next-image-install.json")).unwrap(),LEGACY_062.receipt_sha);
 let base=PathBuf::from(std::env::var_os("NEXT_FINAL_BASE").unwrap());let build=PathBuf::from(std::env::var_os("NEXT_FINAL_BUILD").unwrap());
 let bh="a3879218917984fad9293c22c8aebcd141a86710476cd25a2c4b4a5a98de7e7c";let ph="5fbb915758b1522e7d19825567e57d92e7c85edd816051d536d36f6e6a787a79";
 let verify=|p:&Path|->Result<(),Box<dyn std::error::Error>>{let exe=p.join("NEXT Container/NEXT Setup Provisioner.exe");if !Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").status()?.success(){return Err(io::Error::other("Provisioner rejected").into())}Ok(())};
 let r=migrate_legacy_combined_checked(&root,LEGACY_062,&base,bh,"4.10.1001.1",&build,ph,"CBTTEST","4.10.1001.1",||Ok(()),|_|Ok(()),verify,|_|Ok(())).unwrap();
 assert_eq!(r.previous_files,1196);assert_eq!(r.base_files,443);assert_eq!(r.product_files,719);
 assert_eq!(digest_file(&r.backup.join(".next-image-install.json")).unwrap(),LEGACY_062.receipt_sha);
 let new:serde_json::Value=serde_json::from_slice(&fs::read(root.join(".next-build-install.json")).unwrap()).unwrap();
 assert_eq!(new["archive_sha256"],ph);assert_eq!(new["base_archive_sha256"],bh);
 assert!(!root.parent().unwrap().join(".next-image-install.lock").exists());
 assert_eq!(fs::read_to_string(r.transaction.join("transaction.log")).unwrap().lines().last(),Some("VERIFIED"));
 verify(&root).unwrap();
 println!("EXACT LEGACY 062 -> 079: 1196 old backup, 443+719 new verified; real Provisioner exit0, no SCM operation");
}

#[test]#[ignore]
fn exact_079_registration_repair_validation(){
 let root=PathBuf::from(std::env::var_os("NEXT_LEGACY_EXACT_LAB").expect("explicit V fixture"));
 assert!(root.to_str().unwrap().starts_with("V:\\ShadowPlay-NEXT-Package-Validation\\Legacy-Migration-081\\exact-062-lab\\"));
 assert!(next_rust_setup::legacy_migration::recognize_079(&root).unwrap());
 next_rust_setup::legacy_migration::verify_079_registration_repair(&root,|_|Ok(())).unwrap();
 let exe=root.join("NEXT Container/NEXT Setup Provisioner.exe");assert!(Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").status().unwrap().success());
 println!("EXACT 079 registration repair preflight validated all 1162 installed files and Provisioner; SCM not mutated");
}
