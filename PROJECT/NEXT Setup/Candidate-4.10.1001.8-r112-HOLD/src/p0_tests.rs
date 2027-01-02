//! P0 readback and fault tests. Never run a Product binary, register services,
//! call a signer, mint a ticket, touch an account or accept unsigned installs.
use super::*;
use crate::global_v2::{resolve,CHANNEL_ID,LAUNCHER_ID,RUNTIME_ID};

fn lab() -> PathBuf {
    let p=PathBuf::from(std::env::var_os("ASTRA_P0").unwrap());
    assert_eq!(p,Path::new(r"V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101"));
    no_links(&p).unwrap();
    p
}
fn signed_prior() -> R<Verified> {
    let dir=lab().join("inputs");
    let setup=fs::read(dir.join("NEXT Setup.8-HOLD.exe"))?;
    let id=sha(&setup);
    assert_eq!(id,"e4b48b7ad5a420d6dcb1cbc932147a538d4f4d1a97beab2017422a58300499ac");
    Ok(resolve(&id,setup.len() as u64,None,1,|key| {
        let file=match key {
            LAUNCHER_ID=>"launcher.json", RUNTIME_ID=>"runtime.json",
            "1TgE8QB1hHrhl92Q_agggQaOXL6O_2aWf"=>"dynamic_catalog.8-PRIVATE-TEST.json",
            CHANNEL_ID=>panic!("Launcher-only must not fetch Build policy"),
            _=>panic!("unknown source"),
        };
        Ok(fs::read(dir.join(file))?)
    },||Ok(fs::read(dir.join("V2.8-PRIVATE-TEST.signed.json"))?))?.0)
}
fn evaluate(root:&Path) -> R<Selection> {
    signed_prior()?.select_with(root,None,1,KEY,false)
}
fn fresh() -> R<Selection> {
    let root=crate::unique(&lab().join("temp"),"p0")?.join("Image");
    let s=evaluate(&root)?;
    assert!(s.fresh());
    assert_eq!(s.roles(),[Role::Launcher,Role::Runtime]);
    assert_eq!(s.packages().count(),2);
    Ok(s)
}
fn assert_global(root:&Path) -> R<()> {
    let marker:Value=serde_json::from_slice(&fs::read(root.join(DISPLAY))?)?;
    assert_eq!(marker["authorizesInstallation"],false);
    assert_eq!(marker["installedVersion"],"4.10.1001.1");
    assert_eq!(marker["manifestSha256"],"44d188b48e0215ea143d718781beed826db79c471109c0d75d6819a1789981f7");
    assert_eq!(marker["channel"],"Stable");
    assert_eq!(marker["distribution"],"Global");
    for leaf in [BUILD,"NEXT Container/NEXT SPHelper.exe","NEXT Capture","Overlay On-Screen Control","NEXT Graphics"] {
        assert!(!root.join(leaf).try_exists()?);
    }
    let env=w::unseal(&fs::read(root.join(w::BUILD_FILE))?)?;
    assert_eq!(env.schema,1);
    assert_eq!(env.root,w::final_root_identity(root)?);
    let verified=evaluate(root)?;
    assert!(verified.roles().is_empty() && !verified.fresh());
    assert_eq!(verified.prior.as_ref().unwrap().base.len(),445);
    assert!(verified.prior.as_ref().unwrap().build.is_empty());
    Ok(())
}
#[test] #[ignore="frozen signed V: inputs"]
fn p0_clean_launcher_only_and_display_is_inert() -> R<()> {
    let s=fresh()?;
    let dir=lab().join("inputs");
    let root=&s.root;
    s.preflight(&dir)?.commit(||Ok(()),|_|Ok(()))?;
    assert_global(root)?;
    println!("signed control clean + verified readback: 445, Launcher + Runtime, no Build or channel fetch");
    let marker=root.join(DISPLAY);
    fs::write(&marker,br#"{"authorizesInstallation":true,"channel":"CBT1","installedVersion":"99.99.99.99"}"#)?;
    assert!(evaluate(root)?.roles().is_empty());
    fs::remove_file(&marker)?;
    assert!(evaluate(root)?.roles().is_empty());
    fs::write(&marker,br#"{"installedVersion":"4.10.1001.1"}"#)?;
    let runtime=root.join("Runtime/CEF/cef.pak");
    let mut bytes=fs::read(&runtime)?;
    bytes[0]^=1;
    fs::write(runtime,bytes)?;
    assert!(evaluate(root).is_err());
    let empty=root.parent().unwrap().join("marker-only");
    fs::create_dir(&empty)?;
    fs::copy(marker,empty.join(DISPLAY))?;
    assert!(evaluate(&empty).is_err());
    println!("forged/missing display inert; changed Runtime rejected; display alone rejected");
    Ok(())
}
#[test] #[ignore="isolated signed file transaction"]
fn p0_precommit_rolls_back() -> R<()> {
    let s=fresh()?;
    let result=s.preflight(&lab().join("inputs"))?.commit(||Ok(()),|path|{
        assert!(path.join(DISPLAY).is_file());
        Err(fail("p0 injected verification error"))
    });
    assert!(result.unwrap_err().to_string().contains("p0 injected"));
    assert!(!s.root.try_exists()?);
    recovery::clean(s.root.parent().unwrap())?;
    recovery::fixture_recover(&s.root,KEY)?;
    assert!(evaluate(&s.root)?.fresh());
    println!("verification error after promotion restored absent root and no active locks");
    Ok(())
}
#[test] #[ignore="isolated signed file transaction"]
fn p0_committed_recovered_once() -> R<()> {
    let s=fresh()?;
    let prepared=s.preflight(&lab().join("inputs"))?;
    super::super::recovery_tests::p0_fail_after_commit();
    let e=prepared.commit(||Ok(()),|_|Ok(())).unwrap_err();
    assert!(e.to_string().contains("Activation pending"),"{e}");
    assert!(s.root.join(DISPLAY).is_file());
    let id=fs::read(s.root.join(w::BUILD_FILE))?;
    assert!(recovery::clean(s.root.parent().unwrap()).is_err());
    recovery::fixture_recover(&s.root,KEY)?;
    recovery::fixture_recover(&s.root,KEY)?;
    assert_eq!(id,fs::read(s.root.join(w::BUILD_FILE))?);
    recovery::clean(s.root.parent().unwrap())?;
    assert_global(&s.root)?;
    println!("cold resume and retry after COMMITTED: identity preserved, activation settled");
    Ok(())
}

#[test] #[ignore="checks held artifacts offline; does not install them"]
fn p0_hold_archives() -> R<()> {
    let w=lab();
    let review:Value=serde_json::from_slice(&fs::read(w.join("out/pair-review.json"))?)?;
    let l:Package=serde_json::from_value(review["launcher"].clone())?;
    let r:Package=serde_json::from_value(review["runtime"].clone())?;
    let fp=review["global"]["runtime_sha256"].as_str().unwrap();
    let launcher=w.join("inputs/1276f61928bd74606a845b10c7e2a4c51d6a50d43094c2d3f8630187cb69f7b6.7z");
    let runtime=w.join("inputs/d798bedc271ce6cf1291f38995e795f2f38f945b34fa18f3948d3967f6cfcfc3.7z");
    assert_eq!(l.sha256,"1276f61928bd74606a845b10c7e2a4c51d6a50d43094c2d3f8630187cb69f7b6");
    assert_eq!(r.sha256,"d798bedc271ce6cf1291f38995e795f2f38f945b34fa18f3948d3967f6cfcfc3");
    let prior=signed_prior()?;
    assert!(split::dynamic_role(&launcher,&prior.body.launcher,fp,None).is_err());
    assert!(split::dynamic_role(&runtime,&l,fp,None).is_err());
    let stage=crate::unique(&w.join("temp"),"p0-role")?;
    let mut entries=split::dynamic_role(&launcher,&l,fp,Some(&stage))?;
    assert_eq!(entries.len(),306);
    entries.extend(split::dynamic_role(&runtime,&r,fp,Some(&stage))?);
    assert_eq!(entries.len(),445);
    split::check_layout(&entries,&[],fp)?;
    for entry in &entries { assert!(file_matches(&stage,entry)?,"{}",entry.path); }
    for name in [DISPLAY,BUILD,w::BUILD_FILE,OWNER,BASE,"NEXT Container/NEXT SPHelper.exe"] {
        assert!(!stage.join(name).try_exists()?);
    }
    let pair=sha(&serde_json::to_vec(&json!({"launcher":l.sha256,"runtime":r.sha256}))?);
    assert_eq!(review["global"]["package_sha256"],pair);
    let base=global_receipt(&pair,&l.version,entries.clone())?;
    let manifest=sha(&serde_json::to_vec(&base["manifest"])?);
    assert_eq!(review["global"]["manifest_sha256"],manifest);
    assert!(d::verify_descriptor(&prior.global.raw,&prior.global.sig,KEY,&base,None).is_err());
    println!("r111 independently verified 445/445; no extras or Build. Old signature rejected. Global pair {pair}, manifest {manifest}");
    let inventory:Value=serde_json::from_slice(&fs::read(w.join("out/CBT1-review.json"))?)?;
    let pin:Package=serde_json::from_value(inventory["source"].clone())?;
    assert_eq!(pin.sha256,"606a58953bba823bb586de299e863a782866b24ffc51cb08ff63a11dff6f0d51");
    assert_eq!(pin.runtime_sha256,Some(r.sha256));
    let held=PathBuf::from(std::env::var_os("ASTRA_CBT_PATH").unwrap());
    let build=split::dynamic_role(&held,&pin,fp,None)?;
    assert_eq!(build.len(),719);
    split::check_layout(&entries,&build,fp)?;
    println!("CBT1 archive only: 719; separate role layout, no extraction into Launcher, no entitlement decision");
    Ok(())
}


#[test]
#[ignore = "NTFS stream enumeration in the P0 lab only"]
fn p0_long_inventory_members() -> R<()> {
    use std::os::windows::ffi::OsStrExt;
    let root = crate::unique(&lab().join("temp"), "p0-length")?;
    let folder = root.join("fixture-".repeat(13)).join("media");
    fs::create_dir_all(&folder)?;
    let file = folder.join(format!("Loading-end-{}.bmp", "9".repeat(64)));
    fs::write(&file, b"fixture")?;
    let length = file.as_os_str().encode_wide().count();
    assert!(length >= 260 && fs::read(&file)? == b"fixture");
    println!("ordinary NTFS read OK, file path length {length} UTF-16 units");
    evidence::reject_streams(&file, false)?;
    assert_eq!(evidence::open_single(&file)?.metadata()?.len(), 7);
    let deep = folder.join("nested".repeat(10));
    fs::create_dir(&deep)?;
    assert!(deep.as_os_str().encode_wide().count() >= 260);
    evidence::reject_streams(&deep, true)?;
    for (member, is_directory) in [(&file, false), (&deep, true)] {
        let mut stream = member.as_os_str().to_os_string();
        stream.push(":P0Evidence");
        fs::write(&stream, b"foreign")?;
        let err = evidence::reject_streams(member, is_directory).unwrap_err();
        assert!(err.to_string().contains("Foreign data stream"), "{err}");
        assert_eq!(fs::read(stream)?, b"foreign");
    }
    println!("long ordinary file and directory accepted, both named streams rejected and retained");
    Ok(())
}
