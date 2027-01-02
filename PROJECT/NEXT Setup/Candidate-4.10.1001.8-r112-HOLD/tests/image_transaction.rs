use next_rust_setup::{digest_file,image_transaction::install_image};
use std::{path::{Path,PathBuf},fs,process::Command,time::{SystemTime,UNIX_EPOCH}};
fn lab()->PathBuf{static COUNT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);loop{let base=std::env::temp_dir().join(format!("next-image-lab-{}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),COUNT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));match fs::create_dir(&base){Ok(())=>return base,Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("failed creating isolated test lab: {e}")}}}
fn package(lab:&Path,version:&str,content:&str)->(PathBuf,String){
 let dir=lab.join(format!("payload-{}-{}",version,content));fs::create_dir(&dir).unwrap();fs::create_dir(dir.join("_metadata")).unwrap();
 fs::write(dir.join("_Build"),"CBT_TEST").unwrap();fs::write(dir.join("_metadata/_version"),version).unwrap();
 fs::write(dir.join("_metadata/!anti_rollback"),"true").unwrap();fs::write(dir.join("_metadata/_info"),"Company = Duluka Studio\u{2122}\nPublisher = Google LLC").unwrap();
 let image=dir.join("image");fs::create_dir_all(image.join("NEXT Container")).unwrap();
 fs::write(image.join("ROOT_Package"),"").unwrap();fs::write(image.join("Launcher.exe"),content).unwrap();
 for name in ["NEXT Container.exe","NEXT Container User.exe","NEXT Setup Provisioner.exe"]{fs::write(image.join("NEXT Container").join(name),"test only").unwrap();}
 let archive=lab.join(format!("{version}-{content}.7z"));let exe=PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");
 assert!(Command::new(exe).current_dir(&dir).args(["a","-t7z","-mx=1","-bd"]).arg(&archive).args(["_Build","_metadata","image"]).output().unwrap().status.success());
 let hash=digest_file(&archive).unwrap();(archive,hash)
}
#[test]fn fresh_empty_folder_upgrade_and_rollback(){
 let lab=lab();let root=lab.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");fs::create_dir_all(&root).unwrap();
 let(a,h)=package(&lab,"4.10.1001.1","one");let r=install_image(&a,&h,"CBT_TEST","4.10.1001.1",&root,|p|{assert_eq!(fs::read_to_string(p.join("Launcher.exe"))?,"one");Ok(())}).unwrap();assert_eq!(r.files,5);assert!(!root.join("_metadata").exists()&&!root.join("_Build").exists());assert!(root.join(".next-setup-owner").is_file());
 let(b,hb)=package(&lab,"4.10.1001.2","two");let old=fs::read(root.join(".next-image-install.json")).unwrap();
 assert!(install_image(&b,&hb,"CBT_TEST","4.10.1001.2",&root,|_|Err(std::io::Error::other("injected failure").into())).is_err());
 assert_eq!(fs::read_to_string(root.join("Launcher.exe")).unwrap(),"one");assert_eq!(fs::read(root.join(".next-image-install.json")).unwrap(),old);assert!(!root.parent().unwrap().join(".next-image-install.lock").exists());
 let upgrade=install_image(&b,&hb,"CBT_TEST","4.10.1001.2",&root,|_|Ok(())).unwrap();assert_eq!(upgrade.changed,1);assert_eq!(fs::read_to_string(root.join("Launcher.exe")).unwrap(),"two");assert_eq!(fs::read_to_string(upgrade.backup.unwrap().join("Launcher.exe")).unwrap(),"one");
 assert!(install_image(&a,&h,"CBT_TEST","4.10.1001.1",&root,|_|Ok(())).is_err());
 let(c,hc)=package(&lab,"4.10.1001.2","changed_same_version");assert!(install_image(&c,&hc,"CBT_TEST","4.10.1001.2",&root,|_|Ok(())).is_err());assert_eq!(fs::read_to_string(root.join("Launcher.exe")).unwrap(),"two");
 fs::write(root.join("foreign.txt"),"keep").unwrap();assert!(install_image(&b,&hb,"CBT_TEST","4.10.1001.2",&root,|_|Ok(())).is_err());assert_eq!(fs::read_to_string(root.join("foreign.txt")).unwrap(),"keep");
}
#[test]fn rejects_unowned_wrong_digest_wrong_channel_and_lock(){
 let lab=lab();let root=lab.join("ShadowPlay NEXT");let(a,h)=package(&lab,"4.10.1001.1","one");
 fs::create_dir(&root).unwrap();fs::write(root.join("foreign.txt"),"keep").unwrap();assert!(install_image(&a,&h,"CBT_TEST","4.10.1001.1",&root,|_|Ok(())).is_err());fs::remove_file(root.join("foreign.txt")).unwrap();
 assert!(install_image(&a,&"0".repeat(64),"CBT_TEST","4.10.1001.1",&root,|_|Ok(())).is_err());
 assert!(install_image(&a,&h,"CBT1","4.10.1001.1",&root,|_|Ok(())).is_err());assert!(!root.join("Launcher.exe").exists());
 fs::write(lab.join(".next-image-install.lock"),"retained").unwrap();assert!(install_image(&a,&h,"CBT_TEST","4.10.1001.1",&root,|_|Ok(())).is_err());assert!(!root.join("Launcher.exe").exists());
}
#[test] #[ignore] fn actual_package_file_transaction(){
 let archive=PathBuf::from(std::env::var_os("NEXT_IMAGE_TEST_ARCHIVE").unwrap());let hash=std::env::var("NEXT_IMAGE_TEST_SHA").unwrap();
 let parent=PathBuf::from(std::env::var_os("NEXT_IMAGE_LAB_ROOT").unwrap());
 assert!(parent.is_absolute()&&parent.file_name().unwrap()=="File-Transaction-Lab");assert!(!parent.exists());
 fs::create_dir(&parent).unwrap();let root=parent.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");fs::create_dir_all(&root).unwrap();
 let report=install_image(&archive,&hash,"CBT_TEST","4.10.1001.1",&root,|p|{
   let exe=p.join("NEXT Container/NEXT Setup Provisioner.exe");
   let status=Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").status()?;
   if !status.success(){return Err(std::io::Error::other("Provisioner refused actual image").into())}
   Ok(())
 }).unwrap();
 assert_eq!(report.files,1196);assert!(!root.join("_metadata").exists()&&!root.join("_Build").exists());println!("{}",serde_json::to_string_pretty(&report).unwrap());
}

#[test] #[ignore] fn actual_drive_file_transaction(){
 let hash="8F587AD30C2AAC7418BE50DE650E96F9CB6C2CF8277AC35607A8260309052873";
 let parent=PathBuf::from(std::env::var_os("NEXT_IMAGE_LAB_ROOT").unwrap());
 assert!(parent.is_absolute()&&parent.file_name().unwrap()=="File-Transaction-Lab");assert!(!parent.exists());fs::create_dir(&parent).unwrap();
 let temp=lab();let archive=temp.join("NEXT Package.7z");let mut reported=0;
 next_rust_setup::package_download::download_7z("1UFSZxyjlDLWgTvVKcozysg-haBHLhTr_",204990127,hash,&archive,|n,total|{let p=n*100/total;if p>=reported+10||p==100{reported=p;println!("Download {p}%: {n}/{total}")}}).unwrap();
 assert_eq!(digest_file(&archive).unwrap().to_ascii_uppercase(),hash);
 let root=parent.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");fs::create_dir_all(&root).unwrap();
 let report=install_image(&archive,hash,"CBT_TEST","4.10.1001.1",&root,|p|{
   let exe=p.join("NEXT Container/NEXT Setup Provisioner.exe");
   let status=Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").status()?;
   if !status.success(){return Err(std::io::Error::other("Provisioner refused actual image").into())}Ok(())
 }).unwrap();
 assert_eq!(report.files,1196);assert!(!root.join("_metadata").exists()&&!root.join("_Build").exists());
 println!("{}",serde_json::to_string_pretty(&report).unwrap());fs::remove_file(archive).unwrap();fs::remove_dir(temp).unwrap();
}

#[test]fn precheck_failure_keeps_old_directory(){
 use next_rust_setup::image_transaction::install_image_checked;
 let lab=lab();let root=lab.join("ShadowPlay NEXT");let(a,h)=package(&lab,"4.10.1001.1","one");
 install_image(&a,&h,"CBT_TEST","4.10.1001.1",&root,|_|Ok(())).unwrap();
 let(b,hb)=package(&lab,"4.10.1001.2","two");let r=install_image_checked(&b,&hb,"CBT_TEST","4.10.1001.2",&root,|_|Err(std::io::Error::other("Provisioner precheck rejected").into()),|_|panic!("must never swap"));
 assert!(r.is_err());assert_eq!(fs::read_to_string(root.join("Launcher.exe")).unwrap(),"one");assert!(!lab.join(".next-image-install.lock").exists());
}

#[test] #[ignore] fn actual_global_launcher_base_is_scoped() {
 let archive=PathBuf::from(std::env::var_os("NEXT_GLOBAL_TEST_ARCHIVE").unwrap());
 let hash=digest_file(&archive).unwrap();
 let lab=PathBuf::from(std::env::var_os("NEXT_GLOBAL_TEST_LAB").unwrap());
 assert!(lab.is_absolute()&&lab.file_name().unwrap()=="Global-Base-Lab"&&!lab.exists());
 fs::create_dir(&lab).unwrap();
 let root=lab.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");fs::create_dir_all(root.parent().unwrap()).unwrap();
 let verify=|p:&Path|->Result<(),Box<dyn std::error::Error>>{
   let exe=p.join("NEXT Container/NEXT Setup Provisioner.exe");
   assert!(Command::new(&exe).current_dir(exe.parent().unwrap()).arg("--verify-package").status()?.success());
   assert!(!p.join("NEXT Capture").exists());
   assert!(!p.join("Overlay On-Screen Control").exists());
   Ok(())
 };
 let r=next_rust_setup::image_transaction::install_image_checked(&archive,&hash,"GLOBAL","4.10.1001.1",&root,verify,verify).unwrap();
 let record:serde_json::Value=serde_json::from_slice(&fs::read(root.join(".next-image-install.json")).unwrap()).unwrap();
 assert_eq!(record["channel"],"GLOBAL");
 assert!(root.join("NEXT Launcher/Launcher.dll").exists());
 assert!(root.join("Runtime/CEF/libcef.dll").exists()&&root.join("Runtime/CEF128/libcef.dll").exists());
 assert!(!root.join("_metadata").exists());
 println!("GLOBAL BASE transaction {:?}",r);
 // A GLOBAL base cannot silently transform into a CBT installation through the legacy full image transaction.
 let (cbt,cbt_hash)=package(&lab,"4.10.1001.1","not-entitled");
 assert!(install_image(&cbt,&cbt_hash,"CBT_TEST","4.10.1001.1",&root,|_|Ok(())).is_err());
 assert_eq!(serde_json::from_slice::<serde_json::Value>(&fs::read(root.join(".next-image-install.json")).unwrap()).unwrap(),record);
}
