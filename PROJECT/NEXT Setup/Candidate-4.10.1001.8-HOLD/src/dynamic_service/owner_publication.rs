//! Fresh COMMITTED owner publication. Existing owner credentials are never
//! rewritten: a partial pair may resume only from this verified transaction's
//! protected hash-only intent and exact staged files.
use super::{err, no_links, product_owner, protected_parent, R};
use crate::pinned_online::owner_parent;
use crate::dynamic_handoff::{image_identity, lock_image};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs::{self, File, OpenOptions}, io::{self, Read, Write}, os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle}}, path::{Path, PathBuf}};
use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, FILE_RENAME_INFO};

const INTENT: &str = "owner-pair.intent";
const CONFIG: &str = "Container.config.json";
const TOKEN: &str = "OverlayControl.token";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum State { Absent, Pending, Complete }

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    schema: u32,
    transaction: String,
    owner_sid: String,
    nonce: String,
    config_sha256: String,
    token_sha256: String,
}

fn hex(s: &str, length: usize) -> bool {
    s.len() == length && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn tx_name(tx: &Path) -> R<String> {
    let name = tx.file_name().and_then(|n| n.to_str()).ok_or("Invalid owner transaction")?;
    let fields: Vec<_> = name.strip_prefix(".next-rc107-").ok_or("Invalid owner transaction prefix")?.split('-').collect();
    if fields.len() != 3 || fields.iter().any(|n| n.is_empty() || n.len()>24 || !n.bytes().all(|b| b.is_ascii_digit())) {
        return Err(err("Invalid owner transaction ID"));
    }
    Ok(name.to_owned())
}
fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn config(owner: &str) -> R<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(&serde_json::json!({"Control":{"AllowedClientSid":owner}}))?)
}
fn random<const N: usize>() -> R<String> {
    #[link(name="bcrypt")]
    unsafe extern "system" { fn BCryptGenRandom(h:*mut std::ffi::c_void, b:*mut u8, n:u32, flags:u32)->i32; }
    let mut bytes = [0u8; N];
    if unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), N as u32, 2) } != 0 {
        return Err(err("Windows random owner publication identity unavailable"));
    }
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn present(p: &Path) -> R<bool> {
    no_links(p)?;
    match fs::symlink_metadata(p) {
        Ok(_) => Ok(true),
        Err(e) if e.kind()==io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into())
    }
}
fn checks(p: &Path, protect: impl Fn(&Path)->R<()>, expected: &str, len: u64) -> R<()> {
    no_links(p)?;
    protect(p)?;
    let f=lock_image(p)?;
    if f.metadata()?.len()!=len || image_identity(&f)?.0 != expected {
        return Err(err("Owner publication bytes differ from protected intent"));
    }
    Ok(())
}
type H = *mut std::ffi::c_void;
#[repr(C)] struct Sa { len:u32, descriptor:H, inherit:i32 }
#[link(name="advapi32")]
unsafe extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(text:*const u16, rev:u32, sd:*mut H, size:*mut u32)->i32;
    fn GetSecurityDescriptorControl(sd:H, control:*mut u16, revision:*mut u32)->i32;
}
#[link(name="kernel32")]
unsafe extern "system" {
    fn CreateFileW(name:*const u16,access:u32,share:u32,sa:*const Sa,create:u32,flags:u32,template:H)->H;
}
fn sid_shape(s:&str)->bool {
    s.starts_with("S-1-") && s.len() <= 184 && s[4..].split('-').all(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit()))
}
fn secret_grants(owner:&str)->R<std::collections::BTreeMap<String,u32>> {
    if !sid_shape(owner) || ["S-1-5-18","S-1-5-32-544","S-1-5-19"].contains(&owner) {
        return Err(err("Invalid original owner for credential ACL"));
    }
    Ok([("S-1-5-18",0x1f01ff),("S-1-5-32-544",0x1f01ff),("S-1-5-19",0x120089),(owner,0x120089)]
        .into_iter().map(|(s,m)|(s.to_owned(),m)).collect())
}
fn exact_acl(path:&Path, allowed_owner:&[&str], expected:&std::collections::BTreeMap<String,u32>)->R<()> {
    use crate::pinned_online::{GetNamedSecurityInfoW,GetAclInformation,GetAce,sid_string,Local};
    no_links(path)?;
    let mut wide=path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    unsafe {
        let(mut owner,mut acl,mut sd)=(std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut());
        let rc=GetNamedSecurityInfoW(wide.as_mut_ptr(),1,5,&mut owner,std::ptr::null_mut(),&mut acl,std::ptr::null_mut(),&mut sd);
        if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}
        let _guard=Local(sd);
        let(mut control,mut rev)=(0u16,0u32);
        if acl.is_null() || !allowed_owner.contains(&sid_string(owner)?.as_str()) ||
            GetSecurityDescriptorControl(sd,&mut control,&mut rev)==0 || control&0x1000==0 {
            return Err(err("Credential owner or DACL is not protected"));
        }
        let mut inf=[0u32;3];
        if GetAclInformation(acl,inf.as_mut_ptr().cast(),12,2)==0 || inf[0] as usize!=expected.len(){return Err(err("Credential ACL count differs"))}
        let mut actual=std::collections::BTreeMap::new();
        for i in 0..inf[0] {
            let mut ace:H=std::ptr::null_mut();
            if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(err("Invalid credential ACE"))}
            let a=ace.cast::<u8>();
            let n=u16::from_le_bytes([*a.add(2),*a.add(3)])as usize;
            if *a!=0||*a.add(1)!=0||n<16{return Err(err("Unexpected credential ACE"))}
            let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
            if actual.insert(sid_string(a.add(8).cast())?,mask).is_some(){return Err(err("Duplicate credential ACE"))}
        }
        if &actual!=expected{return Err(err("Unexpected credential ACL grants"))}
    }
    Ok(())
}
fn verify_secret(path:&Path,owner:&str)->R<()> {
    exact_acl(path,&["S-1-5-18","S-1-5-32-544"],&secret_grants(owner)?)
}
fn create_with_sddl(path:&Path,bytes:&[u8],sddl:&str)->R<()> {
    use crate::pinned_online::Local;
    no_links(path)?;
    let wide=path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    let sdtext=sddl.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let mut sd=std::ptr::null_mut();
    if unsafe{ConvertStringSecurityDescriptorToSecurityDescriptorW(sdtext.as_ptr(),1,&mut sd,std::ptr::null_mut())}==0 {
        return Err(io::Error::last_os_error().into());
    }
    let _sd=Local(sd);
    let sa=Sa{len:std::mem::size_of::<Sa>() as u32,descriptor:sd,inherit:0};
    let raw=unsafe{CreateFileW(wide.as_ptr(),0x40000000,0,&sa,1,0x00200080,std::ptr::null_mut())};
    if raw as isize == -1 || raw.is_null(){return Err(io::Error::last_os_error().into())}
    let mut f=unsafe{File::from_raw_handle(raw)};
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}
fn create_secret(path:&Path,bytes:&[u8],owner:&str)->R<()> {
    secret_grants(owner)?;
    // LocalService must read the fresh control identity before the subsequent
    // service-specific SID transition. Desktop access is restricted to the
    // original account, never BUILTIN\Users or another interactive user.
    let sddl=format!("O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;LS)(A;;FR;;;{owner})");
    create_with_sddl(path,bytes,&sddl)?;
    verify_secret(path,owner)?;
    checks(path,protected_parent,&digest(bytes),bytes.len() as u64)
}
#[derive(Clone, Copy)]
struct Policy {
    protect:fn(&Path)->R<()>,
    verify:fn(&Path,&str)->R<()>,
    create:fn(&Path,&[u8],&str)->R<()>,
}
const LIVE:Policy=Policy{protect:protected_parent,verify:verify_secret,create:create_secret};

fn targets(folder: &Path)->[PathBuf;2] { [folder.join(CONFIG),folder.join(TOKEN)] }
fn staged(tx:&Path, nonce:&str)->[PathBuf;2] {
    [tx.join(format!("owner-{nonce}.config")), tx.join(format!("owner-{nonce}.token"))]
}
fn marker(tx: &Path, owner: &str, protect: impl Fn(&Path)->R<()>) -> R<Option<Intent>> {
    let p = tx.join(INTENT);
    if !present(&p)? { return Ok(None); }
    protect(&p)?;
    let mut f = lock_image(&p)?;
    let len = f.metadata()?.len();
    if len==0 || len>4096 { return Err(err("Invalid owner publication intent length")); }
    let mut data = Vec::new();
    (&mut f).take(4097).read_to_end(&mut data)?;
    if data.len() as u64 != len { return Err(err("Owner publication intent changed")); }
    let value: Intent = serde_json::from_slice(&data)?;
    if serde_json::to_vec(&value)?!=data || value.schema!=1
        || value.transaction!=tx_name(tx)? || value.owner_sid!=owner
        || !hex(&value.nonce,32) || !hex(&value.token_sha256,64)
        || value.config_sha256!=digest(&config(owner)?) {
        return Err(err("Foreign or altered owner publication intent"));
    }
    Ok(Some(value))
}
fn inspect_at(folder:&Path, tx:&Path, owner:&str, policy: Policy) -> R<State> {
    let protect=policy.protect;
    no_links(folder)?;
    no_links(tx)?;
    protect(tx)?;
    let dst=targets(folder);
    let exists=[present(&dst[0])?,present(&dst[1])?];
    let Some(i)=marker(tx,owner,protect)? else {
        return match exists {
            [false,false]=>Ok(State::Absent),
            [true,true]=>Ok(State::Complete), // caller verifies the established owner SID and exact files
            _=>Err(err("Incomplete owner files without protected transaction intent; preserve evidence"))
        };
    };
    let src=staged(tx,&i.nonce);
    let expected=[i.config_sha256.as_str(),i.token_sha256.as_str()];
    let lengths=[config(owner)?.len() as u64,64];
    for index in 0..2 {
        match (present(&src[index])?,exists[index]) {
            (true,false)=>{(policy.verify)(&src[index],owner)?;checks(&src[index],protect,expected[index],lengths[index])?},
            (false,true)=>{(policy.verify)(&dst[index],owner)?;checks(&dst[index],protect,expected[index],lengths[index])?},
            _=>return Err(err("Missing or conflicting owner publication evidence")),
        }
    }
    Ok(if exists==[true,true] {State::Complete} else {State::Pending})
}
fn create_new(path:&Path, bytes:&[u8], protect: impl Fn(&Path)->R<()> + Copy)->R<()> {
    no_links(path)?;
    let mut f=OpenOptions::new().write(true).create_new(true).share_mode(0).custom_flags(0x00200000).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    checks(path,protect,&digest(bytes),bytes.len() as u64)
}
fn move_new(src:&Path,dst:&Path)->R<()> {
    no_links(src)?;
    if present(dst)? { return Err(err("Owner publication destination exists")); }
    let wide=|p:&Path|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    // WRITE_THROUGH, no replace/copy/delete fallback. A cross-volume layout is
    // denied rather than silently performing a non-atomic copy.
    if unsafe {MoveFileExW(wide(src).as_ptr(),wide(dst).as_ptr(),8)}==0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}
fn hold_folder(folder:&Path)->R<File> {
    no_links(folder)?;
    let guard=OpenOptions::new().access_mode(0x00100082).share_mode(3)
        .custom_flags(0x02000000|0x00200000).open(folder)?;
    use std::os::windows::fs::MetadataExt;
    let m=guard.metadata()?;
    if !m.is_dir()||m.file_attributes()&0x400!=0{return Err(err("Invalid Product owner directory handle"))}
    Ok(guard)
}
fn move_into(src:&Path, folder:&File, leaf:&str)->R<()> {
    if !matches!(leaf,CONFIG|TOKEN){return Err(err("Invalid owner publication target"))}
    no_links(src)?;
    // The target basename resolves relative to this already checked directory
    // handle, not a path which could be reparsed after verification.
    let f=OpenOptions::new().access_mode(0xc0010000).share_mode(1)
        .custom_flags(0x80200000).open(src)?;
    let name=leaf.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let bytes=std::mem::size_of::<FILE_RENAME_INFO>()+name.len()*2;
    let mut buf=vec![0usize;bytes.div_ceil(std::mem::size_of::<usize>())];
    let ptr=buf.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*ptr).RootDirectory=folder.as_raw_handle();
        (*ptr).FileNameLength=((name.len()-1)*2) as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(),std::ptr::addr_of_mut!((*ptr).FileName).cast::<u16>(),name.len());
        // ReplaceIfExists remains zero. No alternate stream/relative traversal.
        // The Win32 wrapper rejects a non-null RootDirectory on this Windows
        // build. Native user-mode FileRenameInformation supports this documented
        // handle-relative form, without bypassing filesystem access checks.
        #[link(name="ntdll")] unsafe extern "system" {
            fn NtSetInformationFile(handle:H,io:*mut usize,info:H,len:u32,class:u32)->i32;
            fn RtlNtStatusToDosError(status:i32)->u32;
        }
        let mut ios=[0usize;2];
        let code=NtSetInformationFile(f.as_raw_handle(),ios.as_mut_ptr(),ptr.cast(),bytes as u32,10);
        if code!=0 {
            let e=io::Error::from_raw_os_error(RtlNtStatusToDosError(code) as i32);
            if e.raw_os_error()==Some(17){return Err(err("ProgramData and the protected owner transaction must be on the same volume; activation remains pending"))}
            return Err(e.into());
        }
    }
    f.sync_all()?;
    Ok(())
}
fn prepare(tx:&Path,owner:&str,policy:Policy)->R<()> {
    let protect=policy.protect;
    let nonce=random::<16>()?;
    let paths=staged(tx,&nonce);
    let config=config(owner)?;
    let token=random::<32>()?;
    (policy.create)(&paths[0],&config,owner)?;
    (policy.create)(&paths[1],token.as_bytes(),owner)?;
    let intent=Intent {schema:1,transaction:tx_name(tx)?,owner_sid:owner.to_owned(),nonce,
        config_sha256:digest(&config),token_sha256:digest(token.as_bytes())};
    let tmp=tx.join(format!("owner-{}.intent.tmp",intent.nonce));
    create_new(&tmp,&serde_json::to_vec(&intent)?,protect)?;
    move_new(&tmp,&tx.join(INTENT))?;
    marker(tx,owner,protect)?.ok_or("Missing owner publication intent after write-through")?;
    Ok(())
}
fn publish_at(folder:&Path,tx:&Path,owner:&str, policy:Policy, mut fault:impl FnMut(usize)->R<()>)->R<()> {
    let protect=policy.protect;
    let guard=hold_folder(folder)?;
    match inspect_at(folder,tx,owner,policy)? {
        State::Complete=>return Ok(()),
        State::Absent=>prepare(tx,owner,policy)?,
        State::Pending=>{},
    }
    let intent=marker(tx,owner,protect)?.ok_or("Missing protected owner intent")?;
    let src=staged(tx,&intent.nonce);
    let dst=targets(folder);
    for index in 0..2 {
        inspect_at(folder,tx,owner,policy)?;
        fault(index*2)?;
        if present(&src[index])? { if present(&dst[index])? {return Err(err("Owner publication destination exists"))} move_into(&src[index],&guard,[CONFIG,TOKEN][index])?; }
        fault(index*2+1)?;
    }
    if inspect_at(folder,tx,owner,policy)? != State::Complete {return Err(err("Owner publication incomplete"))}
    Ok(())
}
fn folder() -> R<PathBuf> {
    Ok(super::windows_preflight::program_data()?.join("ShadowPlay NEXT"))
}
pub(super) fn inspect(tx:&Path,owner:&str)->R<State>{
    inspect_at(&folder()?,tx,owner,LIVE)
}
// Only the signed, committed transaction caller with an exact fresh journal
// and no service, task or owned process may invoke this method. The original
// Windows user owns the brand-new pair. No prior token is replaced or copied.
pub(super) fn publish(tx:&Path,owner:&str)->R<()> {
    let folder=folder()?;
    if !present(&folder)? {
        fs::create_dir(&folder)?;
    }
    no_links(&folder)?;
    // Hold the directory against rename/delete while publishing. Ordinary
    // ProgramData child creation is allowed but not deletion/ACL/ownership;
    // destination collision fails closed instead of overwriting any file.
    let guard=hold_folder(&folder)?;
    owner_parent(&folder)?;
    publish_at(&folder,tx,owner,LIVE,|_|Ok(()))?;
    product_owner(owner)?;
    drop(guard);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name:&str)->(PathBuf,PathBuf) {
        let root=std::env::temp_dir().join(format!("next-a01-{name}-{}-{}",std::process::id(),random::<8>().unwrap()));
        let tx=root.join(".next-rc107-1-2-3");
        let folder=root.join("fixture-data");
        fs::create_dir_all(&tx).unwrap();
        fs::create_dir(&folder).unwrap();
        (folder,tx)
    }
    fn protect(_: &Path)->R<()> {Ok(())}
    fn fixture_verify(_: &Path,_:&str)->R<()> {Ok(())}
    fn fixture_create(p:&Path,b:&[u8],_:&str)->R<()> {create_new(p,b,protect)}
    const FIXTURE:Policy=Policy{protect,verify:fixture_verify,create:fixture_create};
    #[test] fn publication_restarts_after_each_file_move() {
        for cut in 0..4 {
            let (f,t)=fixture(&format!("cut-{cut}"));
            assert!(publish_at(&f,&t,"fixture-sid",FIXTURE,|i|if i==cut {Err(err("fixture interruption"))}else{Ok(())}).is_err());
            publish_at(&f,&t,"fixture-sid",FIXTURE,|_|Ok(())).unwrap();
            assert_eq!(inspect_at(&f,&t,"fixture-sid",FIXTURE).unwrap(),State::Complete);
            assert!(marker(&t,"other-sid",protect).is_err());
            fs::remove_dir_all(f.parent().unwrap()).unwrap();
        }
    }
    #[test] fn crash_child() {
        let Some(base)=std::env::var_os("NEXT_A01_FIXTURE_CHILD") else{return};
        let base=PathBuf::from(base);
        let temp=std::env::temp_dir();
        assert_eq!(base.parent(),Some(temp.as_path()));
        assert!(base.file_name().and_then(|x|x.to_str()).is_some_and(|x|x.starts_with("next-a01-process-")));
        let cut:usize=std::env::var("NEXT_A01_FIXTURE_CUT").unwrap().parse().unwrap();
        assert!(cut<4);
        publish_at(&base.join("fixture-data"),&base.join(".next-rc107-1-2-3"),"fixture-sid",FIXTURE,|i| {
            if i==cut { std::process::exit(97) }
            Ok(())
        }).unwrap();
        panic!("Fixture interruption was not reached");
    }
    #[test] fn actual_child_exit_then_relaunch_all_file_move_cuts() {
        for cut in 0..4 {
            let (f,t)=fixture(&format!("process-{cut}"));
            let base=f.parent().unwrap();
            let status=std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact","pinned_online::dynamic::bridge::owner_publication::tests::crash_child","--nocapture"])
                .env("NEXT_A01_FIXTURE_CHILD",base).env("NEXT_A01_FIXTURE_CUT",cut.to_string()).status().unwrap();
            assert_eq!(status.code(),Some(97));
            publish_at(&f,&t,"fixture-sid",FIXTURE,|_|Ok(())).unwrap();
            assert_eq!(inspect_at(&f,&t,"fixture-sid",FIXTURE).unwrap(),State::Complete);
            fs::remove_dir_all(base).unwrap();
        }
    }
    #[test] fn no_unproven_partial_or_foreign_collision() {
        let (f,t)=fixture("unproven");
        fs::write(f.join(TOKEN),b"fixture bytes").unwrap();
        assert!(inspect_at(&f,&t,"fixture-sid",FIXTURE).is_err());
        assert!(publish_at(&f,&t,"fixture-sid",FIXTURE,|_|Ok(())).is_err());
        assert_eq!(fs::read(f.join(TOKEN)).unwrap(),b"fixture bytes");
        fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test] fn changed_staging_and_duplicate_destination_refused() {
        let (f,t)=fixture("collision");
        prepare(&t,"fixture-sid",FIXTURE).unwrap();
        let i=marker(&t,"fixture-sid",protect).unwrap().unwrap();
        fs::write(f.join(CONFIG),config("fixture-sid").unwrap()).unwrap();
        assert!(inspect_at(&f,&t,"fixture-sid",FIXTURE).is_err());
        fs::remove_file(f.join(CONFIG)).unwrap();
        let src=staged(&t,&i.nonce);
        fs::write(&src[1],b"tamper").unwrap();
        assert!(inspect_at(&f,&t,"fixture-sid",FIXTURE).is_err());
        fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test] fn directory_no_delete_sharing_allows_child_publication() {
        let (f,t)=fixture("directory-lock");
        let guard=OpenOptions::new().read(true).share_mode(3).custom_flags(0x02000000|0x00200000).open(&f).unwrap();
        publish_at(&f,&t,"fixture-sid",FIXTURE,|_|Ok(())).unwrap();
        assert_eq!(inspect_at(&f,&t,"fixture-sid",FIXTURE).unwrap(),State::Complete);
        drop(guard);
        fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test] fn durable_intent_with_missing_source_or_altered_final_is_refused() {
        let (f,t)=fixture("missing");
        prepare(&t,"fixture-sid",FIXTURE).unwrap();
        let i=marker(&t,"fixture-sid",protect).unwrap().unwrap();
        let src=staged(&t,&i.nonce);
        move_new(&src[0],&f.join(CONFIG)).unwrap();
        fs::write(f.join(CONFIG),b"foreign").unwrap();
        assert!(inspect_at(&f,&t,"fixture-sid",FIXTURE).is_err());
        fs::write(f.join(CONFIG),config("fixture-sid").unwrap()).unwrap();
        fs::remove_file(&src[1]).unwrap();
        assert!(inspect_at(&f,&t,"fixture-sid",FIXTURE).is_err());
        fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test] fn real_fixture_dacl_is_exact_and_survives_relative_move() {
        let (f,t)=fixture("dacl");
        let current=crate::pinned_online::sid().unwrap();
        assert!(sid_shape(&current));
        let grants=[(current.clone(),0x1f01ff),("S-1-5-19".to_owned(),0x120089)].into_iter().collect::<std::collections::BTreeMap<_,_>>();
        let sddl=format!("O:{current}D:P(A;;FA;;;{current})(A;;FR;;;LS)");
        let src=t.join("fixture-credential");
        create_with_sddl(&src,b"INERT TEST DATA ONLY",&sddl).unwrap();
        exact_acl(&src,&[current.as_str()],&grants).unwrap();
        let guard=hold_folder(&f).unwrap();
        move_into(&src,&guard,TOKEN).unwrap();
        let destination=f.join(TOKEN);
        exact_acl(&destination,&[current.as_str()],&grants).unwrap();
        let mut wrong=grants.clone();
        wrong.insert("S-1-5-32-545".to_owned(),0x120089);
        assert!(exact_acl(&destination,&[current.as_str()],&wrong).is_err());
        drop(guard);
        fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test] fn unpublished_attempt_does_not_poison_retry() {
        let (f,t)=fixture("stale");
        fs::write(staged(&t,"abandoned-fixture")[0].clone(),b"interrupted stage").unwrap();
        assert_eq!(inspect_at(&f,&t,"fixture-sid",FIXTURE).unwrap(),State::Absent);
        publish_at(&f,&t,"fixture-sid",FIXTURE,|_|Ok(())).unwrap();
        assert_eq!(inspect_at(&f,&t,"fixture-sid",FIXTURE).unwrap(),State::Complete);
        fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
}