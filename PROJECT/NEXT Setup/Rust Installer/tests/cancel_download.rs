use next_rust_setup::package_download::download_7z_cancellable;
use std::{fs,sync::atomic::{AtomicBool,Ordering},time::{SystemTime,UNIX_EPOCH}};
#[test]#[ignore]fn live_cancel_download_removes_partial(){
 let p=std::env::temp_dir().join(format!("next-cancel-lab-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&p).unwrap();
 let archive=p.join("NEXT Package.7z");let cancel=AtomicBool::new(false);
 let result=download_7z_cancellable("1UFSZxyjlDLWgTvVKcozysg-haBHLhTr_",204990127,"8F587AD30C2AAC7418BE50DE650E96F9CB6C2CF8277AC35607A8260309052873",&archive,|n,_|{if n>=5*1024*1024{cancel.store(true,Ordering::SeqCst);println!("Cancel requested at {n} bytes")}},||cancel.load(Ordering::SeqCst));
 let e=result.unwrap_err();assert_eq!(e.downcast_ref::<std::io::Error>().unwrap().kind(),std::io::ErrorKind::Interrupted);
 assert!(!archive.exists());assert_eq!(fs::read_dir(&p).unwrap().count(),0);fs::remove_dir(&p).unwrap();println!("Partial archive removed; no final file");
}
