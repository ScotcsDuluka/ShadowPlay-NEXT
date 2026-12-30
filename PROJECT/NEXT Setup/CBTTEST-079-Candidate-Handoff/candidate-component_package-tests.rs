use next_rust_setup::{Entry,digest_file,component_package::{ShadowplayManifest,runtime_fingerprint,verify_shadowplay_package,stage_shadowplay_package}};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io,process::Command,path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH}};

const RELEASE:&str="4.10.1001.1";
const BASE_DIGEST:&str="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const BASE_FILES:&[&str]=&[
    "Launcher.exe","ROOT_Package","NEXT Launcher/Launcher.dll",
    "NEXT Container/NEXT Container.exe","NEXT Container/NEXT Container User.exe",
    "NEXT Container/NEXT Setup Provisioner.exe","NEXT Container/user_startup.ps1",
    "Runtime/CEF/libcef.dll","Runtime/CEF128/libcef.dll",
];
const PRODUCT_FILES:&[&str]=&[
    "Load Broker/load.dll","NEXT Adapter/adapter.dll","NEXT Capture/capture.exe",
    "NEXT Graphics/graphics.exe","Overlay On-Screen Control/osc.dll",
    "Overlay On-Screen Control/เอกสาร UI.md","NEXT Container/NEXT SPHelper.exe",
];
fn fixture()->PathBuf{
    let p=std::env::temp_dir().join(format!("next-component-package-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&p).unwrap();p
}
fn entry(path:&str,bytes:&[u8])->Entry{
    Entry{path:path.into(),size:bytes.len() as u64,sha256:format!("{:x}",Sha256::digest(bytes))}
}
fn put(root:&Path,path:&str,bytes:&[u8])->Entry{
    let f=root.join(path);fs::create_dir_all(f.parent().unwrap()).unwrap();fs::write(&f,bytes).unwrap();
    entry(path,bytes)
}
fn make_base(root:&Path)->Vec<Entry>{
    fs::create_dir(root).unwrap();
    let entries:Vec<Entry>=BASE_FILES.iter().map(|p|put(root,p,p.as_bytes())).collect();
    fs::write(root.join(".next-setup-owner"),b"Duluka Studios ShadowPlay NEXT Setup v1").unwrap();
    fs::write(root.join(".next-image-install.json"),serde_json::to_vec(&json!({
        "schema":1,"channel":"GLOBAL","archive_sha256":BASE_DIGEST,
        "manifest":{"schema_version":1,"product":"ShadowPlay NEXT","release":RELEASE,"entries":entries}
    })).unwrap()).unwrap();
    entries
}
fn prepare(root:&Path,base:&[Entry])->ShadowplayManifest{
    fs::create_dir(root).unwrap();
    let entries:Vec<Entry>=PRODUCT_FILES.iter().map(|p|put(&root.join("payload"),p,p.as_bytes())).collect();
    ShadowplayManifest{schema_version:1,package_kind:"shadowplay".into(),product:"ShadowPlay NEXT".into(),channel:"CBTTEST".into(),release:RELEASE.into(),required_base_version:RELEASE.into(),runtime_fingerprint:runtime_fingerprint(base).unwrap(),entries}
}
fn archive(dir:&Path,path:&Path,m:&Value){
    fs::write(dir.join("manifest.json"),serde_json::to_vec(m).unwrap()).unwrap();
    let seven=PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");
    let status=Command::new(seven).current_dir(dir).args(["a","-t7z","-mx=1"]).arg(path).args(["manifest.json","payload"]).output().unwrap();
    assert!(status.status.success(),"7z failed: {}",String::from_utf8_lossy(&status.stderr));
}
fn setup()->(PathBuf,PathBuf,PathBuf,Vec<Entry>,ShadowplayManifest){
    let p=fixture();let b=p.join("base");let pkg=p.join("pkg");let entries=make_base(&b);let m=prepare(&pkg,&entries);(p,b,pkg,entries,m)
}
#[test]
fn verifies_exact_content_and_stages_composite_without_touching_base(){
    let(p,b,pkg,base,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());
    let h=digest_file(&a).unwrap();let check=verify_shadowplay_package(&a,&h,"CBTTEST",RELEASE).unwrap();assert_eq!(check.entries.len(),PRODUCT_FILES.len());
    let before=fs::read(b.join(".next-image-install.json")).unwrap();
    let s=p.join("stage");let report=stage_shadowplay_package(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,&s).unwrap();
    assert_eq!(report.runtime_files_reused,2);assert_eq!(report.base_files_reused,base.len());assert_eq!(report.product_files,PRODUCT_FILES.len());
    for e in &base {assert_eq!(digest_file(&s.join(&e.path)).unwrap(),e.sha256);assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256);}
    for e in &m.entries {assert_eq!(digest_file(&s.join(&e.path)).unwrap(),e.sha256);assert!(!b.join(&e.path).exists());}
    assert_eq!(before,fs::read(b.join(".next-image-install.json")).unwrap());
    assert_eq!(before,fs::read(s.join(".next-image-install.json")).unwrap());
    assert!(!s.join(".next-build-install.json").exists());
    assert!(stage_shadowplay_package(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,&s).is_err());
}
#[test]
fn runtime_fingerprint_contract_sorted_case_normalized(){
    let mut entries=vec![
        entry("Runtime/CEF128/libcef.dll",b"def"),
        entry("RUNTIME/CEF/LIBCEF.DLL",b"abc"),
        entry("Launcher.exe",b"ignored"),
    ];
    let text=format!("runtime/cef/libcef.dll\0{}\0{}\nruntime/cef128/libcef.dll\0{}\0{}\n",entries[1].size,entries[1].sha256,entries[0].size,entries[0].sha256);
    let expected=format!("{:x}",Sha256::digest(text.as_bytes()));
    assert_eq!(runtime_fingerprint(&entries).unwrap(),expected);
    entries.swap(0,2);assert_eq!(runtime_fingerprint(&entries).unwrap(),expected);
    entries.push(entry("runtime/cef/libcef.dll",b"duplicate"));
    assert!(runtime_fingerprint(&entries).is_err());
}
#[test]
fn rejects_wrong_hash_channel_release_and_base_identity(){
    let(p,b,pkg,_,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());let h=digest_file(&a).unwrap();
    assert!(verify_shadowplay_package(&a,&"0".repeat(64),"CBTTEST",RELEASE).is_err());
    assert!(verify_shadowplay_package(&a,&h,"CBT1",RELEASE).is_err());
    assert!(verify_shadowplay_package(&a,&h,"CBT_TEST",RELEASE).is_err());
    assert!(verify_shadowplay_package(&a,&h,"CBTTEST","4.10.1001.2").is_err());
    assert!(stage_shadowplay_package(&a,&h,"CBTTEST",RELEASE,&b,&"0".repeat(64),&p.join("badbase")).is_err());
    let mut changed=m.clone();changed.required_base_version="4.10.1001.2".into();
    let other=p.join("other.7z");archive(&pkg,&other,&serde_json::to_value(&changed).unwrap());
    assert!(stage_shadowplay_package(&other,&digest_file(&other).unwrap(),"CBTTEST",RELEASE,&b,BASE_DIGEST,&p.join("badversion")).is_err());
    changed.required_base_version=RELEASE.into();changed.runtime_fingerprint="0".repeat(64);
    let other=p.join("fingerprint.7z");archive(&pkg,&other,&serde_json::to_value(&changed).unwrap());
    assert!(stage_shadowplay_package(&other,&digest_file(&other).unwrap(),"CBTTEST",RELEASE,&b,BASE_DIGEST,&p.join("badfingerprint")).is_err());
}
#[test]
fn rejects_missing_corrupt_or_unknown_installed_runtime_and_marker(){
    for problem in ["missing","corrupt","unknown_file","unknown_directory","unknown_owner","wrong_receipt","changed_launcher"]{
        let(p,b,pkg,_,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());
        let before=fs::read(b.join(".next-image-install.json")).unwrap();
        match problem{
            "missing"=>fs::remove_file(b.join("Runtime/CEF/libcef.dll")).unwrap(),
            "corrupt"=>fs::write(b.join("Runtime/CEF/libcef.dll"),b"x").unwrap(),
            "unknown_file"=>{put(&b,"Runtime/CEF/unknown.dll",b"x");},
            "unknown_directory"=>fs::create_dir(b.join("Runtime/CEF/unknown")).unwrap(),
            "unknown_owner"=>fs::write(b.join(".next-setup-owner"),b"wrong").unwrap(),
            "wrong_receipt"=>{let mut receipt:Value=serde_json::from_slice(&before).unwrap();receipt["channel"]=json!("CBT1");fs::write(b.join(".next-image-install.json"),serde_json::to_vec(&receipt).unwrap()).unwrap();},
            "changed_launcher"=>fs::write(b.join("Launcher.exe"),b"bad").unwrap(),
            _=>unreachable!(),
        }
        assert!(stage_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE,&b,BASE_DIGEST,&p.join("stage")).is_err(),"{problem}");
        assert!(!b.join("NEXT Capture/capture.exe").exists());
        if problem!="wrong_receipt"{assert_eq!(before,fs::read(b.join(".next-image-install.json")).unwrap())}
    }
}
#[test]
fn rejects_manifest_traversal_aliases_reserved_and_partition_overlap(){
    let(p,_b,pkg,_,m)=setup();
    for (i,bad) in ["../escape","NEXT Capture/../../Launcher.exe","Launcher.exe","Runtime/CEF/libcef.dll","NEXT Container/NEXT Container.exe","NEXT Container/NEXT Container User.exe","NEXT Container/NEXT Setup Provisioner.exe","NEXT Container/user_startup.ps1","NEXT Container/settings.json","NEXT Capture/CON .txt","NEXT Capture/CONIN$","NEXT Capture/COM1.txt","NEXT Capture/AUX.txt","NEXT Capture/.next-build-install.json","NEXT Capture/foo~1.dll","NEXT Capture/abc:evil","NEXT Capture/foo. ","NEXT Capture\\file","NEXT Capture/é.dll"].iter().enumerate(){
        let mut bad_m=m.clone();bad_m.entries.push(entry(bad,b"x"));
        let a=p.join(format!("bad{i}.7z"));archive(&pkg,&a,&serde_json::to_value(&bad_m).unwrap());
        assert!(verify_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE).is_err(),"{bad}");
    }
    let mut duplicate=m.clone();duplicate.entries.push(entry("NEXT CAPTURE/CAPTURE.EXE",b"x"));
    let a=p.join("duplicate.7z");archive(&pkg,&a,&serde_json::to_value(&duplicate).unwrap());assert!(verify_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE).is_err());
}
#[test]
fn rejects_extra_unlisted_file_same_size_tamper_and_unknown_manifest_field(){
    let(p,_b,pkg,_,mut m)=setup();
    m.entries[0].sha256="0".repeat(64);
    let a=p.join("tamper.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());assert!(verify_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE).is_err());
    m.entries[0]=entry(PRODUCT_FILES[0],PRODUCT_FILES[0].as_bytes());put(&pkg.join("payload"),"NEXT Capture/extra.dll",b"unlisted");
    let a=p.join("extra.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());assert!(verify_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE).is_err());
    fs::remove_file(pkg.join("payload/NEXT Capture/extra.dll")).unwrap();
    let mut unknown=serde_json::to_value(&m).unwrap();unknown["untrusted_override"]=json!(true);
    let a=p.join("unknown.7z");archive(&pkg,&a,&unknown);assert!(verify_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE).is_err());
}
#[test]
fn rejects_stage_inside_base_or_archive_inside_base(){
    let(p,b,pkg,_,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());let h=digest_file(&a).unwrap();
    assert!(stage_shadowplay_package(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,&b.join("stage")).is_err());
    let inside=b.join("product.7z");fs::copy(&a,&inside).unwrap();assert!(stage_shadowplay_package(&inside,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,&p.join("stage")).is_err());
}
#[test]
fn rejects_reparse_base_runtime_when_windows_permissions_allow(){
    use std::os::windows::fs::symlink_dir;
    let(p,b,pkg,_,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());
    let outside=p.join("external");fs::rename(b.join("Runtime/CEF"),&outside).unwrap();
    match symlink_dir(&outside,b.join("Runtime/CEF")){
        Ok(())=>assert!(stage_shadowplay_package(&a,&digest_file(&a).unwrap(),"CBTTEST",RELEASE,&b,BASE_DIGEST,&p.join("stage")).is_err()),
        Err(e) if e.kind()==io::ErrorKind::PermissionDenied || e.raw_os_error()==Some(1314)=>eprintln!("Windows symlink permissions unavailable; reparse fixture skipped"),
        Err(e)=>panic!("{e}"),
    }
}
#[test]
#[ignore]
fn actual_component_validation(){
    let archive=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_ARCHIVE").unwrap());
    let base=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_BASE").unwrap());
    let stage=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_STAGE").unwrap());
    let product_hash=std::env::var("NEXT_COMPONENT_TEST_SHA").unwrap();
    let base_hash=std::env::var("NEXT_COMPONENT_TEST_BASE_SHA").unwrap();
    assert!(stage.file_name().unwrap().to_string_lossy().starts_with("Component-Composite-Validation"));
    let r=stage_shadowplay_package(&archive,&product_hash,"CBTTEST",RELEASE,&base,&base_hash,&stage).unwrap();
    println!("Actual product files {}, verified/reused base {}, Runtime {}, combined bytes {}",r.product_files,r.base_files_reused,r.runtime_files_reused,r.bytes);
}


fn global_archive(p:&Path,b:&Path)->(PathBuf,String){
    let dir=p.join("global-archive");fs::create_dir(&dir).unwrap();
    fs::write(dir.join("_Build"),b"GLOBAL").unwrap();
    fs::create_dir(dir.join("_metadata")).unwrap();
    fs::write(dir.join("_metadata/_version"),RELEASE).unwrap();
    fs::write(dir.join("_metadata/_info"),b"Company=Duluka Studios\nPublisher=Duluka Studios\n").unwrap();
    fs::write(dir.join("_metadata/!anti_rollback"),b"true").unwrap();
    for path in BASE_FILES{put(&dir.join("image"),path,&fs::read(b.join(path)).unwrap());}
    let a=p.join("global.7z");
    let seven=PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");
    let result=Command::new(seven).current_dir(&dir).args(["a","-t7z","-mx=1"]).arg(&a).args(["_Build","_metadata","image"]).output().unwrap();
    assert!(result.status.success(),"7z failed:{}",String::from_utf8_lossy(&result.stderr));
    let h=digest_file(&a).unwrap();(a,h)
}
#[test]
fn combined_clean_installs_both_pinned_images_with_separate_receipts(){
    use next_rust_setup::component_package::{install_combined_clean_checked,BuildReceipt};
    let(p,b,pkg,base,m)=setup();let(a,h)=global_archive(&p,&b);let product=p.join("product.7z");archive(&pkg,&product,&serde_json::to_value(&m).unwrap());
    let ph=digest_file(&product).unwrap();let root=p.join("install");fs::create_dir(&root).unwrap();
    let report=install_combined_clean_checked(&a,&h,RELEASE,&product,&ph,"CBTTEST",RELEASE,&root,
       |stage|{assert!(stage.join("Runtime/CEF/libcef.dll").is_file());assert!(stage.join("NEXT Capture/capture.exe").is_file());assert!(stage.join(".next-build-install.json").is_file());assert!(fs::read_dir(&root).unwrap().next().is_none());Ok(())},
       |promoted|{assert_eq!(promoted,root.canonicalize()?.as_path());assert!(promoted.join("NEXT Container/NEXT Setup Provisioner.exe").is_file());Ok(())}).unwrap();
    assert_eq!(report.base_files,base.len());assert_eq!(report.product_files,m.entries.len());assert!(report.backup.unwrap().is_dir());
    assert_eq!(fs::read_to_string(report.transaction.join("transaction.log")).unwrap().lines().last(),Some("VERIFIED"));
    assert!(!p.join(".next-image-install.lock").exists());
    for e in base.iter().chain(&m.entries){assert_eq!(digest_file(&root.join(&e.path)).unwrap(),e.sha256);}
    let base_receipt:Value=serde_json::from_slice(&fs::read(root.join(".next-image-install.json")).unwrap()).unwrap();
    let build:BuildReceipt=serde_json::from_slice(&fs::read(root.join(".next-build-install.json")).unwrap()).unwrap();
    assert_eq!(base_receipt["channel"],"GLOBAL");assert_eq!(base_receipt["archive_sha256"],h);assert_eq!(build.schema,1);assert_eq!(build.channel,"CBTTEST");assert_eq!(build.base_archive_sha256,h);assert_eq!(build.archive_sha256,ph);assert_eq!(build.manifest.runtime_fingerprint,m.runtime_fingerprint);
    assert_eq!(base_receipt["manifest"]["entries"].as_array().unwrap().len(),base.len());
    assert_eq!(build.manifest.entries.len(),m.entries.len());
}
#[test]
fn combined_clean_rolls_back_new_or_empty_root_after_callback_failure(){
    use next_rust_setup::component_package::install_combined_clean_checked;
    for (exists,pre_fails) in [(false,false),(true,false),(false,true),(true,true)]{
        let(p,b,pkg,_,m)=setup();let(a,h)=global_archive(&p,&b);let product=p.join("product.7z");archive(&pkg,&product,&serde_json::to_value(&m).unwrap());let ph=digest_file(&product).unwrap();let root=p.join("install");
        if exists{fs::create_dir(&root).unwrap()}
        let r=install_combined_clean_checked(&a,&h,RELEASE,&product,&ph,"CBTTEST",RELEASE,&root,
            |_|{if pre_fails{Err(io::Error::other("fixture precheck failed").into())}else{Ok(())}},
            |_|Err(io::Error::other("fixture postcheck failed").into()));
        assert!(r.is_err());assert_eq!(root.exists(),exists);if exists{assert!(fs::read_dir(&root).unwrap().next().is_none())}
        assert!(!p.join(".next-image-install.lock").exists());
    }
}
#[test]
fn combined_clean_rejects_bad_pins_scope_and_existing_data(){
    use next_rust_setup::component_package::install_combined_clean_checked;
    let(p,b,pkg,_,mut m)=setup();let(a,h)=global_archive(&p,&b);let product=p.join("product.7z");archive(&pkg,&product,&serde_json::to_value(&m).unwrap());let ph=digest_file(&product).unwrap();let root=p.join("install");
    let nope=|_:&Path|->Result<(),Box<dyn std::error::Error>>{panic!("rejected package must never invoke callback")};
    assert!(install_combined_clean_checked(&a,&"0".repeat(64),RELEASE,&product,&ph,"CBTTEST",RELEASE,&root,nope,nope).is_err());
    assert!(install_combined_clean_checked(&a,&h,RELEASE,&product,&"0".repeat(64),"CBTTEST",RELEASE,&root,nope,nope).is_err());
    assert!(install_combined_clean_checked(&a,&h,RELEASE,&product,&ph,"CBT1",RELEASE,&root,nope,nope).is_err());
    assert!(install_combined_clean_checked(&a,&h,"4.10.1001.2",&product,&ph,"CBTTEST",RELEASE,&root,nope,nope).is_err());
    assert!(!root.exists());
    fs::create_dir(&root).unwrap();fs::write(root.join("private.cfg"),b"preserve").unwrap();
    assert!(install_combined_clean_checked(&a,&h,RELEASE,&product,&ph,"CBTTEST",RELEASE,&root,nope,nope).is_err());
    assert_eq!(fs::read(root.join("private.cfg")).unwrap(),b"preserve");
    fs::remove_file(root.join("private.cfg")).unwrap();
    m.entries.push(entry("Launcher.exe",b"evil"));
    let malicious=p.join("overlap.7z");archive(&pkg,&malicious,&serde_json::to_value(&m).unwrap());assert!(install_combined_clean_checked(&a,&h,RELEASE,&malicious,&digest_file(&malicious).unwrap(),"CBTTEST",RELEASE,&root,nope,nope).is_err());
    assert!(fs::read_dir(&root).unwrap().next().is_none());
    assert!(!p.join(".next-image-install.lock").exists());
}
#[test]
fn combined_clean_rejects_same_size_corruption_and_keeps_destination(){
    use next_rust_setup::component_package::install_combined_clean_checked;
    let(p,b,pkg,_,mut m)=setup();let(a,h)=global_archive(&p,&b);m.entries[0].sha256="0".repeat(64);
    let product=p.join("product.7z");archive(&pkg,&product,&serde_json::to_value(&m).unwrap());let ph=digest_file(&product).unwrap();let root=p.join("install");fs::create_dir(&root).unwrap();
    assert!(install_combined_clean_checked(&a,&h,RELEASE,&product,&ph,"CBTTEST",RELEASE,&root,|_|panic!("bad image"),|_|panic!("bad image")).is_err());
    assert!(fs::read_dir(&root).unwrap().next().is_none());
}
#[test]
#[ignore]
fn actual_combined_validation(){
    use next_rust_setup::component_package::install_combined_clean_checked;
    let archive=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_ARCHIVE").unwrap());
    let base_archive=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_BASE_ARCHIVE").unwrap());
    let root=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_COMBINED").unwrap());
    let product_hash=std::env::var("NEXT_COMPONENT_TEST_SHA").unwrap();
    let base_hash=std::env::var("NEXT_COMPONENT_TEST_BASE_SHA").unwrap();
    assert!(root.file_name().unwrap().to_string_lossy().starts_with("Component-Combined-Validation"));
    let r=install_combined_clean_checked(&base_archive,&base_hash,RELEASE,&archive,&product_hash,"CBTTEST",RELEASE,&root,|p|{
        if !p.join("NEXT Container/NEXT Setup Provisioner.exe").is_file(){return Err(io::Error::other("Provisioner missing").into())}Ok(())
    }, |_|Ok(())).unwrap();
    println!("Actual clean composite {} base + {} product files, {} bytes, transaction {}",r.base_files,r.product_files,r.bytes,r.transaction.display());
}


#[test]
fn first_product_install_reuses_locked_global_files_in_place_and_publishes_receipt_last(){
    use next_rust_setup::component_package::{install_build_into_global_checked,BuildReceipt};
    use std::{fs::OpenOptions,os::windows::fs::OpenOptionsExt};
    let(p,b,pkg,base,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());let h=digest_file(&a).unwrap();
    let global=fs::read(b.join(".next-image-install.json")).unwrap();
    let before:Vec<_>=base.iter().map(|e|fs::metadata(b.join(&e.path)).unwrap().modified().unwrap()).collect();
    // Persistent read handles deny delete/replace. An attempted full-root or
    // shared file swap would fail; actual install must only touch product roots.
    let guards:Vec<_>=base.iter().map(|e|OpenOptions::new().read(true).share_mode(1).open(b.join(&e.path)).unwrap()).collect();
    let r=install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,
        |root|{assert!(root.join("Runtime/CEF/libcef.dll").is_file());assert!(!root.join("NEXT Capture").exists());assert!(!root.join(".next-build-install.json").exists());Ok(())},
        |root|{assert!(root.join("NEXT Capture/capture.exe").is_file());assert!(root.join("NEXT Container/NEXT SPHelper.exe").is_file());assert!(!root.join(".next-build-install.json").exists());Ok(())}).unwrap();
    assert_eq!(r.product_files,m.entries.len());assert_eq!(r.base_files,base.len());assert_eq!(r.runtime_files_reused,2);
    assert_eq!(r.bytes,m.entries.iter().map(|e|e.size).sum::<u64>());
    let build:BuildReceipt=serde_json::from_slice(&fs::read(b.join(".next-build-install.json")).unwrap()).unwrap();
    assert_eq!(build.channel,"CBTTEST");assert_eq!(build.archive_sha256,h);assert_eq!(build.base_archive_sha256,BASE_DIGEST);
    assert_eq!(global,fs::read(b.join(".next-image-install.json")).unwrap());
    for(e,mtime) in base.iter().zip(before){assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256);assert_eq!(fs::metadata(b.join(&e.path)).unwrap().modified().unwrap(),mtime)}
    for e in &m.entries{assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256)}
    assert_eq!(fs::read_to_string(r.transaction.join("transaction.log")).unwrap().lines().last(),Some("VERIFIED"));
    assert!(!p.join(".next-image-install.lock").exists());
    assert!(install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,|_|panic!("existing build"),|_|panic!("existing build")).is_err());
    drop(guards);
}
#[test]
fn first_product_install_rolls_back_only_product_on_pre_or_post_failure(){
    use next_rust_setup::component_package::install_build_into_global_checked;
    for pre_fails in [false,true]{
        let(p,b,pkg,base,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());let h=digest_file(&a).unwrap();
        let global=fs::read(b.join(".next-image-install.json")).unwrap();let result=install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,
            |_|{if pre_fails{Err(io::Error::other("precheck failed").into())}else{Ok(())}},
            |_|Err(io::Error::other("postcheck failed").into()));
        assert!(result.is_err());assert!(!b.join(".next-build-install.json").exists());
        for e in &m.entries{assert!(!b.join(&e.path).exists())}
        for e in &base{assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256)}
        assert_eq!(fs::read(b.join(".next-image-install.json")).unwrap(),global);
        assert!(!p.join(".next-image-install.lock").exists());
    }
}
#[test]
fn first_product_install_rejects_missing_wrong_base_collision_and_wrong_pins(){
    use next_rust_setup::component_package::install_build_into_global_checked;
    let(p,b,pkg,_,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());let h=digest_file(&a).unwrap();
    let nope=|_:&Path|->Result<(),Box<dyn std::error::Error>>{panic!("invalid install must not enter callback")};
    assert!(install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,&"0".repeat(64),nope,nope).is_err());
    assert!(install_build_into_global_checked(&a,&"0".repeat(64),"CBTTEST",RELEASE,&b,BASE_DIGEST,nope,nope).is_err());
    assert!(install_build_into_global_checked(&a,&h,"CBT1",RELEASE,&b,BASE_DIGEST,nope,nope).is_err());
    assert!(install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&p.join("missing"),BASE_DIGEST,nope,nope).is_err());
    put(&b,"NEXT Capture/private.cfg",b"must survive");
    assert!(install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,nope,nope).is_err());
    assert_eq!(fs::read(b.join("NEXT Capture/private.cfg")).unwrap(),b"must survive");
    fs::remove_file(b.join("NEXT Capture/private.cfg")).unwrap();fs::remove_dir(b.join("NEXT Capture")).unwrap();
    put(&b,"NEXT Container/NEXT SPHelper.exe",b"collision");
    assert!(install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,nope,nope).is_err());
    assert_eq!(fs::read(b.join("NEXT Container/NEXT SPHelper.exe")).unwrap(),b"collision");
    fs::remove_file(b.join("NEXT Container/NEXT SPHelper.exe")).unwrap();
    fs::write(b.join("Runtime/CEF/libcef.dll"),b"wrong bytes").unwrap();
    assert!(install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,nope,nope).is_err());
    assert!(!b.join(".next-build-install.json").exists());
    assert!(!p.join(".next-image-install.lock").exists());
}
#[test]
fn first_product_install_rejects_collision_appearing_during_precheck_without_removal(){
    use next_rust_setup::component_package::install_build_into_global_checked;
    let(p,b,pkg,_,m)=setup();let a=p.join("product.7z");archive(&pkg,&a,&serde_json::to_value(&m).unwrap());let h=digest_file(&a).unwrap();
    let r=install_build_into_global_checked(&a,&h,"CBTTEST",RELEASE,&b,BASE_DIGEST,
        |root|{put(root,"NEXT Graphics/foreign.txt",b"external state");Ok(())},
        |_|panic!("must not reach promotion"));
    assert!(r.is_err());assert_eq!(fs::read(b.join("NEXT Graphics/foreign.txt")).unwrap(),b"external state");
    assert!(!b.join("NEXT Capture").exists());assert!(!b.join(".next-build-install.json").exists());
}
#[test]
#[ignore]
fn actual_first_product_into_global_validation(){
    use next_rust_setup::component_package::install_build_into_global_checked;
    let archive=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_ARCHIVE").unwrap());
    let base=PathBuf::from(std::env::var_os("NEXT_COMPONENT_TEST_BASE").unwrap());
    let product_hash=std::env::var("NEXT_COMPONENT_TEST_SHA").unwrap();
    let base_hash=std::env::var("NEXT_COMPONENT_TEST_BASE_SHA").unwrap();
    assert!(base.file_name().unwrap().to_string_lossy().starts_with("Component-GlobalOnly-Validation"));
    let r=install_build_into_global_checked(&archive,&product_hash,"CBTTEST",RELEASE,&base,&base_hash,|p|{
        if !p.join("NEXT Container/NEXT Setup Provisioner.exe").is_file(){return Err(io::Error::other("Provisioner missing").into())}
        Ok(())
    },|p|{
        if p.join(".next-build-install.json").exists(){return Err(io::Error::other("build receipt premature").into())}
        Ok(())
    }).unwrap();
    println!("Actual product add {} files, existing base {}, Runtime {} reused, downloaded/staged product bytes {}, txn {}",r.product_files,r.base_files,r.runtime_files_reused,r.bytes,r.transaction.display());
}

const NEXT_RELEASE:&str="4.10.1001.2";
fn prior_build()->(PathBuf,PathBuf,Vec<Entry>,ShadowplayManifest,String,String,Vec<u8>,PathBuf,ShadowplayManifest,String){
    use next_rust_setup::component_package::install_build_into_global_checked;
    let (p,b,pkg,base,old)=setup();
    let a=p.join("old.7z");archive(&pkg,&a,&serde_json::to_value(&old).unwrap());
    let old_sha=digest_file(&a).unwrap();
    install_build_into_global_checked(&a,&old_sha,"CBTTEST",RELEASE,&b,BASE_DIGEST,|_|Ok(()),|_|Ok(())).unwrap();
    let receipt=fs::read(b.join(".next-build-install.json")).unwrap();
    let receipt_sha=format!("{:x}",Sha256::digest(&receipt));
    let np=p.join("new-pkg");let mut new=prepare(&np,&base);
    new.release=NEXT_RELEASE.to_owned();
    // Same-channel complete image with one stale file removed, one changed
    // executable, and one extra new file. Base and Runtime remain read-only.
    let stale=PRODUCT_FILES[5];
    fs::remove_file(np.join("payload").join(stale)).unwrap();
    new.entries.retain(|e|e.path!=stale);
    let changed=PRODUCT_FILES[2];
    let entry=put(&np.join("payload"),changed,b"new candidate payload");
    new.entries.retain(|e|e.path!=changed);new.entries.push(entry);
    new.entries.push(put(&np.join("payload"),"NEXT Capture/new-helper.dll",b"new file"));
    let na=p.join("new.7z");archive(&np,&na,&serde_json::to_value(&new).unwrap());
    let nh=digest_file(&na).unwrap();
    (p,b,base,old,old_sha,receipt_sha,receipt,na,new,nh)
}
#[test]
fn existing_build_updates_only_verified_partition_with_receipt_last(){
    use next_rust_setup::component_package::{update_existing_build_checked,PreviousBuildPin,BuildReceipt};
    use std::{fs::OpenOptions,os::windows::fs::OpenOptionsExt};
    let (p,b,base,old,old_sha,rs,receipt,a,new,nh)=prior_build();
    let global=fs::read(b.join(".next-image-install.json")).unwrap();
    let guards:Vec<_>=base.iter().map(|e|OpenOptions::new().read(true).share_mode(1).open(b.join(&e.path)).unwrap()).collect();
    let data=p.join("user-account");fs::write(&data,b"keep").unwrap();
    let r=update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,PreviousBuildPin{release:RELEASE,archive_sha256:&old_sha,receipt_sha256:&rs},
        |_|Ok(()),|root|{assert_eq!(fs::read(root.join(".next-build-install.json")).unwrap(),receipt);Ok(())},
        |root|{assert!(!root.join(".next-build-install.json").exists());assert_eq!(digest_file(&root.join(PRODUCT_FILES[2])).unwrap(),new.entries.iter().find(|e|e.path==PRODUCT_FILES[2]).unwrap().sha256);Ok(())}).unwrap();
    assert_eq!(r.runtime_files_reused,2);assert_eq!(r.product_files,new.entries.len());
    let rec:BuildReceipt=serde_json::from_slice(&fs::read(b.join(".next-build-install.json")).unwrap()).unwrap();
    assert_eq!(rec.manifest.release,NEXT_RELEASE);assert_eq!(rec.archive_sha256,nh);
    for e in &base{assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256)}
    for e in &new.entries{assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256)}
    assert!(!b.join(PRODUCT_FILES[5]).exists());
    assert_eq!(fs::read(b.join(".next-image-install.json")).unwrap(),global);
    let backup=r.transaction.join("previous-build");
    assert_eq!(fs::read(backup.join(".next-build-install.json")).unwrap(),receipt);
    for e in &old.entries{assert_eq!(digest_file(&backup.join(&e.path)).unwrap(),e.sha256)}
    assert_eq!(fs::read(&data).unwrap(),b"keep");
    assert_eq!(fs::read_to_string(r.transaction.join("transaction.log")).unwrap().lines().last(),Some("VERIFIED"));
    assert!(!p.join(".next-image-install.lock").exists());drop(guards);
}
#[test]
fn existing_update_rolls_back_receipt_and_exact_files_on_postcheck_failure(){
    use next_rust_setup::component_package::{update_existing_build_checked,PreviousBuildPin};
    let (p,b,base,old,old_sha,rs,receipt,a,_,nh)=prior_build();
    let r=update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,PreviousBuildPin{release:RELEASE,archive_sha256:&old_sha,receipt_sha256:&rs},
        |_|Ok(()),|_|Ok(()),|root|{assert!(!root.join(".next-build-install.json").exists());Err(io::Error::other("postcheck failed").into())});
    assert!(r.is_err());
    assert_eq!(fs::read(b.join(".next-build-install.json")).unwrap(),receipt);
    for e in base.iter().chain(old.entries.iter()){assert_eq!(digest_file(&b.join(&e.path)).unwrap(),e.sha256)}
    assert!(!b.join("NEXT Capture/new-helper.dll").exists());
    assert!(!p.join(".next-image-install.lock").exists());
}
#[test]
fn existing_update_rejects_bad_pins_downgrade_foreign_data_tamper_and_busy(){
    use next_rust_setup::component_package::{update_existing_build_checked,PreviousBuildPin};
    let (p,b,_,_,old_sha,rs,receipt,a,_,nh)=prior_build();let pin=PreviousBuildPin{release:RELEASE,archive_sha256:&old_sha,receipt_sha256:&rs};
    let never=|_:&Path|->Result<(),Box<dyn std::error::Error>>{panic!("unsafe path reached pre/postcheck")};
    assert!(update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,pin.clone(),|_|Err(io::Error::other("unknown active service/capture").into()),never,never).is_err());
    assert!(update_existing_build_checked(&a,&nh,"CBT1",NEXT_RELEASE,&b,BASE_DIGEST,pin.clone(),|_|Ok(()),never,never).is_err());
    assert!(update_existing_build_checked(&a,&nh,"CBTTEST","4.10.1000.1",&b,BASE_DIGEST,pin.clone(),|_|Ok(()),never,never).is_err());
    assert!(update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,PreviousBuildPin{receipt_sha256:&"0".repeat(64),..pin.clone()},|_|Ok(()),never,never).is_err());
    put(&b,"NEXT Capture/user.cfg",b"retain unknown");
    assert!(update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,pin.clone(),|_|Ok(()),never,never).is_err());
    assert_eq!(fs::read(b.join("NEXT Capture/user.cfg")).unwrap(),b"retain unknown");fs::remove_file(b.join("NEXT Capture/user.cfg")).unwrap();
    fs::write(b.join(PRODUCT_FILES[2]),b"broken").unwrap();
    assert!(update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,pin.clone(),|_|Ok(()),never,never).is_err());
    fs::write(b.join(PRODUCT_FILES[2]),PRODUCT_FILES[2].as_bytes()).unwrap();
    fs::write(b.join("Runtime/CEF/libcef.dll"),b"bad base").unwrap();
    assert!(update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,pin,|_|Ok(()),never,never).is_err());
    assert_eq!(fs::read(b.join(".next-build-install.json")).unwrap(),receipt);assert!(!p.join(".next-image-install.lock").exists());
}
#[test]
fn existing_update_lost_interlock_retains_lock_and_withdraws_receipt(){
    use next_rust_setup::component_package::{update_existing_build_checked,PreviousBuildPin};
    let(p,b,_,_,old_sha,rs,receipt,a,_,nh)=prior_build();
    let mut calls=0;
    let r=update_existing_build_checked(&a,&nh,"CBTTEST",NEXT_RELEASE,&b,BASE_DIGEST,PreviousBuildPin{release:RELEASE,archive_sha256:&old_sha,receipt_sha256:&rs},|_|{
       calls+=1;if calls==4{Err(io::Error::other("interlock lost").into())}else{Ok(())}
    }, |_|Ok(()), |_|panic!("cannot postcheck"));
    assert!(r.is_err());assert_eq!(calls,4,"must not retry after losing the interlock");assert!(p.join(".next-image-install.lock").exists());assert!(!b.join(".next-build-install.json").exists());
    let mut found=false;
    for e in fs::read_dir(&p).unwrap(){let d=e.unwrap().path();let q=d.join("previous-build/.next-build-install.json");
       if q.exists(){found=true;assert_eq!(fs::read(q).unwrap(),receipt);assert!(fs::read_to_string(d.join("transaction.log")).unwrap().contains("RECOVERY_REQUIRED"))}
    }
    assert!(found);
}

