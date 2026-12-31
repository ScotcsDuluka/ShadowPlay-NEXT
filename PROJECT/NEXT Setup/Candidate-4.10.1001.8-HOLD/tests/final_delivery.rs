
use std::{path::{Path,PathBuf},fs,process::Command};
use next_rust_setup::{component_package::install_combined_clean_checked,digest_file,package7z::read_next_package};
#[test] #[ignore]
fn exact_final_release_candidate_combined_install(){
 let base=PathBuf::from(std::env::var_os("NEXT_FINAL_BASE").expect("base archive"));
 let build=PathBuf::from(std::env::var_os("NEXT_FINAL_BUILD").expect("build archive"));
 let base_sha=std::env::var("NEXT_FINAL_BASE_SHA").expect("trusted base digest");
 let build_sha=std::env::var("NEXT_FINAL_BUILD_SHA").expect("trusted build digest");
 assert_eq!(digest_file(&base).unwrap(),base_sha.to_ascii_lowercase());
 assert_eq!(digest_file(&build).unwrap(),build_sha.to_ascii_lowercase());
 let base_meta=read_next_package(&base,&base_sha,None).unwrap();
 let root=PathBuf::from(std::env::var_os("NEXT_FINAL_LAB").expect("isolated target"));
 assert!(root.is_absolute()&&root.file_name().unwrap()=="Final-Combined-Lab"&&!root.exists());
 let verify=|p:&Path|->Result<(),Box<dyn std::error::Error>>{let exe=p.join("NEXT Container/NEXT Setup Provisioner.exe");if !Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").status()?.success(){return Err(std::io::Error::other("exact final base Provisioner rejected").into())}Ok(())};
 let r=install_combined_clean_checked(&base,&base_sha,&base_meta.version,&build,&build_sha,"CBTTEST","4.10.1001.1",&root,verify,verify).unwrap();
 assert_eq!(r.base_files,base_meta.image_files);assert_eq!(r.product_files,719);
 let base_record:serde_json::Value=serde_json::from_slice(&fs::read(root.join(".next-image-install.json")).unwrap()).unwrap();
 let build_record:serde_json::Value=serde_json::from_slice(&fs::read(root.join(".next-build-install.json")).unwrap()).unwrap();
 assert_eq!(base_record["channel"],"GLOBAL");assert_eq!(build_record["channel"],"CBTTEST");
 assert_eq!(build_record["archive_sha256"],build_sha.to_ascii_lowercase());assert_eq!(build_record["base_archive_sha256"],base_sha.to_ascii_lowercase());
 assert_eq!(base_record["manifest"]["entries"].as_array().unwrap().iter().filter(|e|e["path"].as_str().unwrap_or("").starts_with("Runtime/")).count(),139);
 assert!(!root.join("_metadata").exists());
 assert!(fs::read_to_string(r.transaction.join("transaction.log")).unwrap().contains("VERIFIED"));
 println!("EXACT FINAL ARCHIVE PAIR: {} base + {} product; SHA-verified and Provisioner accepted, no service changes",r.base_files,r.product_files);
}
