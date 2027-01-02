//! TEST identities exist only inside the isolated libtest. No executable in a
//! package is started. Registration and account bindings are simulated.
use super::*;
use crate::{dynamic_catalog as cat,global_v2 as feed};
use plan::{Intent,Binding};
const LAB:&str=r"V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101";
const TEST:&str="TEST/R111-HOLD";
fn workspace()->PathBuf { PathBuf::from(LAB) }
fn lab_key()-> &'static str { option_env!("ASTRA_LAB_XY").expect("isolated lab key") }
fn load(name:&str,leaf:&str)->R<Vec<u8>> {
    let path=workspace().join(TEST).join(name).join(leaf);
    no_links(&path)?;
    Ok(fs::read(path)?)
}
fn grant(setup:&cat::Pin,cat:&[u8],ch:&str,version:&str)->R<Grant>{
    Ok(Grant{binding:Binding{account:"lab-fixture".into(),session:1},expires:120,
        intent:Intent{channel:Channel::parse(ch)?,version:Version::parse(version)?,catalog_sha256:sha(cat)},
        setup_sha256:setup.sha256.clone()})
}
fn open(root:&Path,name:&str,build:bool)->R<Selection>{
    let key=lab_key();
    assert_ne!(key,KEY);
    let setup:cat::Pin=serde_json::from_slice(&load("","setup.json")?)?;
    assert_eq!(Some(setup.sha256.as_str()),option_env!("ASTRA_LAB_SETUP"));
    assert_eq!(setup.version,cat::VERSION);
    let catalog=load(name,"dynamic_catalog.json")?;
    let source=load(name,"V2.json")?;
    let g=if build{Some(grant(&setup,&catalog,"CBT1","4.10.1004.1")?)}else{None};
    let metadata=cat::ReleaseSource::parse(&source,&setup.sha256,setup.size_bytes,g.as_ref())?;
    assert!(metadata.authenticate().is_err());
    let id=metadata.catalog_id()?;
    let (verified,_)=feed::resolve_with_key(&setup.sha256,setup.size_bytes,g.as_ref(),1,|k|match k {
        feed::LAUNCHER_ID=>load(name,"launcher.json"),feed::RUNTIME_ID=>load(name,"runtime.json"),
        feed::CHANNEL_ID if build=>load(name,"channel.json"),
        k if k==id=>Ok(catalog.clone()),_=>panic!("unauthorized metadata request")
    },||Ok(source.clone()),key)?;
    let proof=if build{Some(serde_json::from_slice(&load(name,"binding.json")?)?)}else{None};
    verified.matrix_selection(root,g.as_ref(),key,proof.as_ref())
}
fn image()->R<PathBuf>{
    let p=crate::unique(&workspace().join("TEST"),"img")?.join("Image");
    no_links(&p)?;Ok(p)
}
fn commit(s:&Selection)->R<PathBuf>{s.preflight(&workspace().join("inputs"))?.commit(||Ok(()),|_|Ok(()))}
fn audit(root:&Path,scenario:&str,name:&str,build:bool)->R<Vec<u8>> {
    let c=open(root,name,build)?;
    assert!(c.roles().is_empty());
    let prior=c.prior.as_ref().unwrap();
    assert_eq!((prior.base.len(),prior.build.len()),(445,if build{719}else{0}));
    let cipher=bounded(&root.join(w::BUILD_FILE),65536)?;
    let env=w::unseal(&cipher)?;
    assert_eq!(env.schema,if build{2}else{1});
    assert_eq!(env.root,w::final_root_identity(root)?);
    assert!(w::protected(&root.join(w::BUILD_FILE),true).is_err(),"medium integrity is never a Service-only ACL");
    if name!="r109" {
        assert_eq!(fs::read(root.join(BASE))?,load("review","Global-receipt.json")?);
    }
    if build{
        assert_eq!(fs::read(root.join(BUILD))?,load("review","CBT1-receipt.json")?);
        assert_eq!(prior.signed.raw,load("cbt1","build-sign.json")?);
        assert!(d::verify_dynamic_detached(&prior.signed.raw,&prior.signed.sig,KEY).is_err());
    }else{
        assert!(!root.join(BUILD).try_exists()? && !root.join("NEXT Capture").try_exists()?);
    }
    recovery::clean(root.parent().unwrap())?;
    println!("IMAGE {}",json!({"case":scenario,"root":root,"labOnly":true,"registration":"fixture",
        "launcher":c.global_version(),"runtime":"4.10.1001.1","version":c.version(),"label":c.channel(),
        "schema":env.schema,"baseFiles":prior.base.len(),"buildFiles":prior.build.len(),
        "roBuildSha256":sha(&cipher),"descriptorSha256":sha(&prior.signed.raw),"selection":"current"}));
    Ok(cipher)
}
#[test] #[ignore="isolated r111 lab metadata only"]
fn r111_clean_and_cb_v2_rollback_and_resume()->R<()>{
    let root=image()?;
    let clean=open(&root,"r111",false)?;
    assert_eq!(clean.roles(),[Role::Launcher,Role::Runtime]);
    assert!(open(&root,"cbt1",true).is_err());
    commit(&clean)?;
    let old=audit(&root,"clean-r111","r111",false)?;
    let build=open(&root,"cbt1",true)?;
    assert_eq!(build.roles(),[Role::Build]);
    let prep=build.preflight(&workspace().join("inputs"))?;
    let reason=prep.commit(||Ok(()),|at|{
        assert_eq!(w::unseal(&bounded(&at.join(w::BUILD_FILE),65536)?)?.schema,2);
        Err(fail("r111 injected postverify"))
    }).unwrap_err();
    assert!(reason.to_string().contains("r111 injected postverify"),"{reason}");
    assert_eq!(old,audit(&root,"cbt1-rollback","r111",false)?);
    let build=open(&root,"cbt1",true)?;
    let prep=build.preflight(&workspace().join("inputs"))?;
    super::super::recovery_tests::p0_fail_after_commit();
    let reason=prep.commit(||Ok(()),|_|Ok(())).unwrap_err();
    assert!(reason.to_string().contains("Activation pending"),"{reason}");
    let sealed=bounded(&root.join(w::BUILD_FILE),65536)?;
    assert!(recovery::clean(root.parent().unwrap()).is_err());
    for _ in 0..2{
        let result=std::process::Command::new(std::env::current_exe()?)
            .args(["--exact","identity_transaction::dynamic::r111_tests::cold_resume","--nocapture"])
            .env("ASTRA_COLD_IMAGE",&root).output()?;
        assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("cold recovery complete"),
            "{:?}",result);
        assert_eq!(sealed,bounded(&root.join(w::BUILD_FILE),65536)?);
    }
    assert_eq!(sealed,audit(&root,"cbt1-cold-resume-twice","cbt1",true)?);
    assert_ne!(sealed,old);
    assert!(open(&root,"r111",false).is_err());
    assert!(open(&root,"cbt1",false).is_err());
    Ok(())
}
#[test]
fn cold_resume()->R<()> {
    let Some(path)=std::env::var_os("ASTRA_COLD_IMAGE") else {return Ok(())};
    let root=PathBuf::from(path);
    let parent=root.parent().unwrap();
    assert_eq!(parent.parent(),Some(workspace().join("TEST").as_path()));
    assert!(parent.file_name().unwrap().to_str().unwrap().starts_with(".next-img-"));
    assert_eq!(root.file_name().unwrap(),"Image");
    no_links(&root)?;
    recovery::fixture_recover(&root,lab_key())?;
    println!("cold recovery complete");
    Ok(())
}
#[test] #[ignore="isolated signed r109 to r111, no services"]
fn r111_update_launcher_only_and_build()->R<()> {
    let root=image()?;
    commit(&open(&root,"r109",false)?)?;
    let old=audit(&root,"prior-r109","r109",false)?;
    let upgrade=open(&root,"r111",false)?;
    assert_eq!(upgrade.roles(),[Role::Launcher]);
    let err=upgrade.preflight(&workspace().join("inputs"))?.commit(||Ok(()),|_|Err(fail("rollback r111"))).unwrap_err();
    assert!(err.to_string().contains("rollback r111"),"{err}");
    assert_eq!(old,audit(&root,"launcher-rollback","r109",false)?);
    commit(&open(&root,"r111",false)?)?;
    let updated=audit(&root,"update-r109-to-r111","r111",false)?;
    assert_ne!(old,updated);
    assert!(open(&root,"r109",false).is_err());
    let s=open(&root,"cbt1",true)?;
    assert_eq!(s.roles(),[Role::Build]);
    commit(&s)?;
    audit(&root,"cbt1-installed","cbt1",true)?;
    Ok(())
}
#[test]
fn v2_all_builds_promotion_and_denials()->R<()>{
    d::fixture_with_signer(|key,sign|->R<()>{
        let setup=cat::Pin{version:cat::VERSION.into(),sha256:sha(b"test-only-setup"),size_bytes:15};
        for label in ["STABLE","OBT","CBT1","CBTTEST"] {
            let dir=crate::unique(&std::env::temp_dir(),"buildsign")?;
            let version="4.10.1004.1";
            let (_,source,_)=crate::dynamic_fixtures::make_for(&dir,sign,"4.10.1002.1","4.10.1001.1",version,vec![],setup.clone(),label,"fixture");
            let decode_value=|value:&Value|->R<Value>{Ok(serde_json::from_slice(&B64.decode(value.as_str().unwrap())?)?)};
            let mut body=decode_value(&serde_json::from_slice::<Value>(&source)?["catalog_b64"])?;
            let mut d=decode_value(&body["builds"][0]["descriptor"]["descriptor_b64"])?;
            for channel in ["PROD","TEST"]{
                let root=crate::unique(&dir,"case")?.join("Image");
                d["schema"]=json!(2); d["alg"]=json!("ES256"); d["channel"]=json!(channel);
                d["build"]=json!(if label=="STABLE" {"Stable"}else{label});
                let xy=(0..key.len()).step_by(2).map(|i|u8::from_str_radix(&key[i..i+2],16).unwrap()).collect::<Vec<u8>>();
                d["kid"]=json!(sha(&xy));
                let raw=serde_json::to_vec(&d)?;
                let sig=sign(&[b"ShadowPlay-NEXT-Build-Sign-v2\0".as_slice(),&raw].concat());
                body["builds"][0]["descriptor"]=json!({"descriptor_b64":B64.encode(&raw),"signature_b64":B64.encode(&sig)});
                let bytes=serde_json::to_vec(&body)?;
                let catalog=serde_json::to_vec(&json!({"catalog_b64":B64.encode(&bytes),"signature_b64":B64.encode(sign(&cat::domain(&bytes)))}))?;
                let metadata=crate::dynamic_fixtures::feed(&setup,"4.10.1002.1",version,&catalog,sign);
                let select=|g:Option<&Grant>,proof:Option<&BuildSignBinding>|->R<Selection>{
                    cat::ReleaseSource::parse(&metadata,&setup.sha256,setup.size_bytes,g)?
                        .verify_with(&catalog,key)?.matrix_selection(&root,g,key,proof)
                };
                select(None,None)?.preflight(&dir)?.commit(||Ok(()),|_|Ok(()))?;
                let proof=BuildSignBinding{channel:channel.into(),descriptor_sha256:sha(&raw),package_sha256:d["package_sha256"].as_str().unwrap().into()};
                let g=grant(&setup,&catalog,label,version)?;
                assert!(select(Some(&g),None).is_err());
                assert!(select(None,Some(&proof)).is_err());
                for field in 0..3{
                    let mut bad=proof.clone();
                    match field {0=>bad.channel=if channel=="TEST" {"PROD"}else{"TEST"}.into(),
                        1=>bad.descriptor_sha256="0".repeat(64),_=>bad.package_sha256="0".repeat(64)}
                    assert!(select(Some(&g),Some(&bad)).is_err());
                }
                let mut expired=g.clone();expired.expires=1;
                assert!(select(Some(&expired),Some(&proof)).is_err());
                let s=select(Some(&g),Some(&proof))?;
                assert_eq!(s.roles(),[Role::Build]);
                s.preflight(&dir)?.commit(||Ok(()),|_|Ok(()))?;
                let env=w::unseal(&fs::read(root.join(w::BUILD_FILE))?)?;
                assert_eq!(env.schema,2);assert_eq!(env.root,w::final_root_identity(&root)?);
                assert_eq!(env.descriptor_b64,B64.encode(&raw));
                assert!(select(Some(&g),Some(&proof))?.roles().is_empty());
                assert!(select(None,None).is_err());
                let path=root.join(BUILD);let saved=fs::read(&path)?;
                fs::write(&path,[saved.as_slice(),b" "].concat())?;
                assert!(select(Some(&g),Some(&proof)).is_err());
                fs::write(&path,saved)?;
                fs::rename(root.join(w::GLOBAL_PROOF),root.parent().unwrap().join("withheld"))?;
                assert!(select(Some(&g),Some(&proof)).is_err());
                println!("V2 {channel} {label} promotion, readback and rejection cases OK");
            }
        }
        Ok(())
    })
}

#[test]
fn r111_exit_worker()->R<()> {
    let Some(path)=std::env::var_os("ASTRA_COMBINED_IMAGE") else {return Ok(())};
    let root=PathBuf::from(path);
    let parent=root.parent().unwrap();
    assert_eq!(parent.parent(),Some(workspace().join("TEST").as_path()));
    assert!(parent.file_name().unwrap().to_str().unwrap().starts_with(".next-img-"));
    assert_eq!(root.file_name().unwrap(),"Image");
    no_links(&root)?;
    let selection=open(&root,"cbt1",true)?;
    assert_eq!(selection.roles(),[Role::Launcher,Role::Build]);
    let prepared=selection.preflight(&workspace().join("inputs"))?;
    super::super::recovery_tests::r111_crash_after_commit();
    prepared.commit(||Ok(()),|_|Ok(()))?;
    Err(fail("child did not stop at commit"))
}

#[test] #[ignore="Combined update with actual lab payloads, abrupt test child exit"]
fn r111_combined_process_exit()->R<()> {
    let root=image()?;
    println!("COMBINED initial isolated image {}",root.display());
    commit(&open(&root,"r109",false)?)?;
    let old=audit(&root,"combined-start","r109",false)?;
    let result=std::process::Command::new(std::env::current_exe()?)
        .args(["--exact","identity_transaction::dynamic::r111_tests::r111_exit_worker","--nocapture"])
        .env("ASTRA_COMBINED_IMAGE",&root).output()?;
    assert_eq!(result.status.code(),Some(73),"{:?}",result);
    assert!(String::from_utf8_lossy(&result.stdout).contains("durable COMMITTED"));
    assert!(recovery::clean(root.parent().unwrap()).is_err());
    let sealed=bounded(&root.join(w::BUILD_FILE),65536)?;
    assert_ne!(old,sealed);
    println!("COMBINED Launcher + Build, retained Runtime, test child exit 73 after COMMITTED SHA256 {}",sha(&sealed));
    for _ in 0..2{
        recovery::fixture_recover(&root,lab_key())?;
        assert_eq!(sealed,bounded(&root.join(w::BUILD_FILE),65536)?);
    }
    assert_eq!(sealed,audit(&root,"combined-crash-recovery","cbt1",true)?);
    Ok(())
}


// r112 TEST only. Nothing here signs a catalog, grants an entitlement,
// or passes a new, unverified Selection to the transaction writer.
#[test]
#[ignore = "Global only, pinned r111 TEST control in a fresh TEST folder"]
fn r112_signed_control_rollback() -> R<()> {
    let root=image()?;
    let s=open(&root,"r111",false)?;
    assert_eq!(s.roles(),[Role::Launcher,Role::Runtime]);
    let error=s.preflight(&workspace().join("inputs"))?.commit(||Ok(()),|installed|{
        assert!(installed.join(DISPLAY).is_file());
        assert!(installed.join("NEXT Launcher/Launcher.dll").is_file());
        assert!(!installed.join(BUILD).try_exists()?);
        Err(fail("r112 injected verification failure in signed control"))
    }).unwrap_err();
    assert!(error.to_string().contains("r112 injected verification failure"),"{error}");
    assert!(!root.try_exists()?);
    recovery::clean(root.parent().unwrap())?;
    recovery::fixture_recover(&root,lab_key())?;
    assert!(open(&root,"r111",false)?.fresh());
    println!("PASS precommit injected failure after promotion, absent root and no active lock, signed r111 TEST only");
    Ok(())
}

#[test]
#[ignore = "Frozen signed r111 TEST control. Mock registration. No service calls"]
fn r112_signed_control_install_recovery() -> R<()> {
    let root=image()?;
    let s=open(&root,"r111",false)?;
    assert_eq!(s.roles(),[Role::Launcher, Role::Runtime]);
    let prepared=s.preflight(&workspace().join("inputs"))?;
    super::super::recovery_tests::p0_fail_after_commit();
    let error=prepared.commit(||Ok(()),|_|Ok(())).unwrap_err();
    assert!(error.to_string().contains("Activation pending"),"{error}");
    let id=bounded(&root.join(w::BUILD_FILE),65536)?;
    assert!(recovery::clean(root.parent().unwrap()).is_err());
    for _ in 0..2 {
        let r=std::process::Command::new(std::env::current_exe()?)
          .args(["--exact","identity_transaction::dynamic::r111_tests::cold_resume","--nocapture"])
          .env("ASTRA_COLD_IMAGE",&root).output()?;
        assert!(r.status.success() && String::from_utf8_lossy(&r.stdout).contains("cold recovery complete"),"{:?}",r);
        assert_eq!(id,bounded(&root.join(w::BUILD_FILE),65536)?);
    }
    assert_eq!(id,audit(&root,"r112-signed-control","r111",false)?);
    let marker:Value=serde_json::from_slice(&fs::read(root.join(DISPLAY))?)?;
    assert_eq!(marker["authorizesInstallation"],false);
    assert_eq!(marker["installedVersion"],"4.10.1001.1");
    let now=open(&root,"r111",false)?;
    let prior=now.prior.as_ref().unwrap();
    for e in &prior.base {assert!(file_matches(&root,e)?,"{}",e.path)}
    println!("PASS clean Global control 445/445 signed r111 TEST, no Build, COMMITTED recovery twice in new processes, identity preserved");
    Ok(())
}

#[test]
#[ignore = "r112 offline unpack and rejection only; never installs an unsigned package"]
fn r112_stage_and_refusal() -> R<()> {
    let dir=workspace();
    let info:Value=serde_json::from_slice(&fs::read(dir.join("out/pair-review.json"))?)?;
    assert_eq!(info["authorizesInstallation"],false);
    // There is no transport. The low-level archive reader takes a String for the URL.
    // Never use this in the catalog or resolver. No URL or signature is supplied.
    let local=|name:&str|->R<Package>{
        let mut v=info[name].clone();
        assert!(v["download_url"].is_null());
        v["download_url"]=json!("");
        Ok(serde_json::from_value(v)?)
    };
    let l=local("launcher")?;let r=local("runtime")?;
    assert_eq!(l.revision,"112");assert_eq!(r.revision,"097");
    let fp=info["global"]["runtime_sha256"].as_str().unwrap();
    let lp=dir.join("Global/Launcher-4.10.1002.1-r112-HOLD.7z");
    let rp=dir.join("Global/Runtime-4.10.1001.1-HOLD.7z");
    let ctrl=open(&image()?,"r111",false)?;
    let old=&ctrl.catalog.body.launcher;
    assert_ne!(old.sha256,l.sha256);assert_eq!(old.version,l.version);
    assert_eq!(ctrl.catalog.body.runtime.sha256,r.sha256);
    assert!(split::dynamic_role(&lp,old,fp,None).is_err());
    assert!(split::dynamic_role(&rp,&l,fp,None).is_err());
    let stage=crate::unique(&dir.join("TEST"),"r112-staging")?;
    let mut entries=split::dynamic_role(&lp,&l,fp,Some(&stage))?;
    assert_eq!(entries.len(),306);
    entries.extend(split::dynamic_role(&rp,&r,fp,Some(&stage))?);
    assert_eq!(entries.len(),445);split::check_layout(&entries,&[],fp)?;
    for e in &entries {assert!(file_matches(&stage,e)?,"{}",e.path)}
    for name in [BUILD,DISPLAY,OWNER,BASE,w::BUILD_FILE,"NEXT Capture","NEXT Container/NEXT SPHelper.exe"] {
        assert!(!stage.join(name).try_exists()?);
    }
    let pair=sha(&serde_json::to_vec(&json!({"launcher":l.sha256,"runtime":r.sha256}))?);
    assert_eq!(info["global"]["package_sha256"],pair);
    let receipt=global_receipt(&pair,&l.version,entries)?;
    assert_eq!(fs::read(dir.join("meta/Global-receipt.json"))?,serde_json::to_vec(&receipt)?);
    assert_eq!(info["global"]["manifest_sha256"],sha(&serde_json::to_vec(&receipt["manifest"])?));
    let prior=&ctrl.catalog.global;
    assert!(d::verify_descriptor(&prior.raw,&prior.sig,lab_key(),&receipt,None).is_err());
    assert!(open(&stage,"r111",false).is_err());
    let setup=fs::read(dir.join("Global/NEXT Setup.exe"))?;
    let pin:cat::Pin=serde_json::from_slice(&fs::read(dir.join("meta/setup-pin.json"))?)?;
    assert_eq!(sha(&setup),pin.sha256);assert_eq!(setup.len() as u64,pin.size_bytes);
    for bytes in [load("r111","V2.json")?,fs::read(dir.join("meta/V2.INCOMPLETE.json"))?]{
        assert!(cat::ReleaseSource::parse(&bytes,&pin.sha256,pin.size_bytes,None).is_err());
    }
    let art=|p:&Package|->R<Artifact>{Ok(Artifact{version:Version::parse(&p.version)?,sha256:p.sha256.clone(),size:p.size_bytes})};
    let catalog=plan::Catalog{setup:pin.artifact()?,launcher:art(&l)?,runtime:art(&r)?,builds:Default::default()};
    let state=plan::Installed{launcher:Some(art(old)?),runtime:Some(art(&r)?),build:None};
    // Pure planning model. No grant, no online handoff or live catalog.
    assert_eq!(plan::plan(&state,&catalog,None,&pair,1),Ok(Action::Update(vec![Role::Launcher])));
    let current=plan::Installed{launcher:Some(art(&l)?),..state};
    assert_eq!(plan::plan(&current,&catalog,None,&pair,1),Ok(Action::Current));
    println!("PASS r112 staged 445/445, r111 signature and stale or unsigned Setup feed rejected, r111 -> r112 Launcher-only plan, current no-op. No install");
    Ok(())
}
