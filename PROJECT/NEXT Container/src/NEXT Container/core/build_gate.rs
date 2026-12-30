//! Service-owned build entitlement. Install receipts establish the build identity, never
//! entitlement. Only the pinned server key and a fresh challenge to the verified
//! interactive worker can unlock a Product; no cache, Boolean IPC or offline override.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{ffi::c_void,fs,io::{self,Read},path::{Path,PathBuf},ptr,
    sync::{Mutex,Arc},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use std::os::windows::{ffi::OsStrExt,fs::MetadataExt};

const MAX_RECEIPT:u64=16*1024*1024;
const CHALLENGE_TTL:Duration=Duration::from_secs(20);
const MAX_LEASE_SECONDS:u64=45;
const POLL_TTL:Duration=Duration::from_secs(3);
// No caller/runtime configuration is a trust anchor. A missing release-build
// key deliberately means no Product entitlement can be issued.
const PUBLIC_KEY:Option<&str>=option_env!("NEXT_BUILD_LEASE_PUBLIC_KEY_XY");
const CBT1_PUBLIC_KEY:Option<&str>=option_env!("NEXT_BUILD_LEASE_CBT1_PUBLIC_KEY_XY");
fn key_for(channel:&str)->Option<&'static str>{
    match channel{"CBTTEST"=>PUBLIC_KEY,"CBT1"=>CBT1_PUBLIC_KEY,_=>None}.filter(|k|hex(k,128))
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct BuildId { pub channel:String,pub release:String,pub sha256:String }
#[derive(Clone,Debug,PartialEq,Eq)]
enum Mode { Development, Locked, Product(BuildId) }

pub(super) fn development(root:&Path)->bool {
    // Keep established DEV and isolated TEST layouts unchanged. Installed
    // product trees, or copies with an install receipt, must never use DEV permission.
    let n=root.file_name().and_then(|s|s.to_str()).unwrap_or("");
    // Explicit DEV/TEST are still separate trusted development lanes, and
    // cannot use a GLOBAL/product receipt to impersonate the installed tree.
    let tagged=n.eq_ignore_ascii_case("ShadowPlay NEXT")
        || n.split_once(' ').is_some_and(|(v,t)| version(v)&&t.starts_with('[')&&t.ends_with(']'));
    development_lane(n,tagged||root.join(".next-image-install.json").exists()||root.join(".next-build-install.json").exists(),cfg!(test),cfg!(feature="dev-manual"),cfg!(feature="dev-synthetic-smoke"))
}
fn development_lane(n:&str,managed:bool,test:bool,manual:bool,synthetic:bool)->bool{
    !managed && (test||(manual&&n.eq_ignore_ascii_case("Build-DEV"))||(synthetic&&n.ends_with("-TEST")))
}
fn version(v:&str)->bool {
    v.split('.').count()==4 && v.split('.').all(|s| !s.is_empty() && s.bytes().all(|b|b.is_ascii_digit()) && s.parse::<u32>().is_ok())
}
fn hex(s:&str,n:usize)->bool{s.len()==n&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn opaque(s:&str)->bool{ !s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_') }
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::PermissionDenied,s)}
fn read(p:&Path,cap:u64)->io::Result<Vec<u8>> {
    if fs::symlink_metadata(p)?.file_attributes()&0x400!=0 {return Err(err("reparse receipt forbidden"))}
    let f=fs::File::open(p)?; if !f.metadata()?.is_file() || f.metadata()?.len()>cap{return Err(err("receipt size"))}
    let mut b=vec![]; f.take(cap+1).read_to_end(&mut b)?;if b.len() as u64>cap{return Err(err("receipt size"))}Ok(b)
}
fn field<'a>(v:&'a Value,k:&str)->Option<&'a str>{v.get(k)?.as_str()}
fn scoped_entry(e:&Value)->bool {
    let Some(p)=field(e,"path")else{return false};
    if !p.is_ascii()||p.is_empty()||p.len()>1024||p.contains('\\')||p.contains(':')||p.split('/').any(|c|c.is_empty()||c=="."||c==".."||c.ends_with(' ')||c.ends_with('.')) {return false}
    let p=p.to_ascii_lowercase();
    let permitted=["load broker/","next adapter/","next capture/","next graphics/","overlay on-screen control/"].iter().any(|x|p.starts_with(x))||p=="next container/next sphelper.exe";
    permitted && e["size"].as_u64().is_some() && field(e,"sha256").is_some_and(|h|hex(h,64))
}
fn runtime_fingerprint(base:&Value)->Option<String>{
    let entries=base["manifest"]["entries"].as_array()?;
    let mut parts=std::collections::BTreeMap::new();
    for e in entries{
        let path=field(e,"path")?.to_ascii_lowercase();
        if !path.starts_with("runtime/"){continue}
        let size=e["size"].as_u64()?;let h=field(e,"sha256")?.to_ascii_lowercase();
        if !path.is_ascii()||!hex(&h,64)||parts.insert(path,(size,h)).is_some(){return None}
    }
    if parts.is_empty(){return None}
    let mut digest=Sha256::new();
    for (path,(size,h)) in parts{digest.update(path.as_bytes());digest.update([0]);digest.update(size.to_string().as_bytes());digest.update([0]);digest.update(h.as_bytes());digest.update([b'\n']);}
    Some(format!("{:x}",digest.finalize()))
}
fn receipt_id(base:&Value,build:&Value)->Option<BuildId>{
    if base["schema"]!=1||base["channel"]!="GLOBAL"||base["manifest"]["product"]!="ShadowPlay NEXT" {return None}
    let base_release=field(&base["manifest"],"release")?;
    let base_hash=field(base,"archive_sha256")?;
    let m=build.get("manifest")?;
    let channel=field(build,"channel")?;
    let release=field(m,"release")?;
    let sha256=field(build,"archive_sha256")?;
    let es=m["entries"].as_array()?;
    let mut seen=std::collections::HashSet::new();
    if build["schema"]!=1||build["base_archive_sha256"]!=base_hash||!hex(base_hash,64)
        ||m["schema_version"]!=1||m["package_kind"]!="shadowplay"||m["product"]!="ShadowPlay NEXT"
        ||m["channel"]!=channel||!matches!(channel,"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT")
        ||!version(release)||!version(base_release)||m["required_base_version"]!=base_release
        ||!hex(sha256,64)||field(m,"runtime_fingerprint")!=runtime_fingerprint(base).as_deref()
        ||es.is_empty()||!es.iter().all(|e|scoped_entry(e)&&seen.insert(field(e,"path").unwrap().to_ascii_lowercase())) {return None}
    Some(BuildId{channel:channel.to_owned(),release:release.to_owned(),sha256:sha256.to_owned()})
}
type H=*mut c_void;
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
#[link(name="shell32")]extern "system"{
    fn SHGetFolderPathW(hwnd:H,folder:i32,token:H,flags:u32,path:*mut u16)->i32;
}
#[link(name="advapi32")]extern "system"{
    fn GetNamedSecurityInfoW(name:*mut u16,kind:u32,info:u32,owner:*mut H,group:*mut H,dacl:*mut H,sacl:*mut H,desc:*mut H)->u32;
    fn GetAclInformation(acl:H,info:H,len:u32,kind:u32)->i32;
    fn GetAce(acl:H,index:u32,ace:*mut H)->i32;
    fn ConvertSidToStringSidW(sid:*const c_void,out:*mut *mut u16)->i32;
}
#[link(name="kernel32")]extern "system"{fn LocalFree(p:H)->H;}
struct Local(H);
impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
unsafe fn sid_string(p:H)->io::Result<String>{
    let mut s=ptr::null_mut();if p.is_null()||ConvertSidToStringSidW(p,&mut s)==0{return Err(err("SID unavailable"))}
    let _h=Local(s.cast());let mut n=0;while n<256&&*s.add(n)!=0{n+=1}
    String::from_utf16(std::slice::from_raw_parts(s,n)).map_err(|_|err("SID invalid"))
}
fn trusted_sid(s:&str)->bool{matches!(s,"S-1-5-18"|"S-1-5-32-544"|"S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464")}
fn protected(path:&Path)->io::Result<()> {unsafe{
    let mut n:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
    let(mut owner,mut acl,mut desc)=(ptr::null_mut(),ptr::null_mut(),ptr::null_mut());
    let rc=GetNamedSecurityInfoW(n.as_mut_ptr(),1,5,&mut owner,ptr::null_mut(),&mut acl,ptr::null_mut(),&mut desc);
    if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32))}let _sd=Local(desc);
    if !trusted_sid(&sid_string(owner)?)||acl.is_null(){return Err(err("unprotected receipt owner"))}
    let mut info=[0u32;3];if GetAclInformation(acl,info.as_mut_ptr().cast(),12,2)==0||info[0]>4096{return Err(err("ACL unavailable"))}
    const WRITE:u32=0x500d0156;
    for i in 0..info[0]{
        let mut ace:H=ptr::null_mut();if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(err("bad ACL"))}
        let a=ace.cast::<u8>();let kind=*a;let flags=*a.add(1);let size=u16::from_le_bytes([*a.add(2),*a.add(3)])as usize;
        if matches!(kind,0|5|9|11){
            if size<8{return Err(err("bad ACE"))}let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
            if mask&WRITE!=0 {
                if kind!=0||size<16{return Err(err("unsupported writable ACE"))}
                let who=sid_string(a.add(8).cast())?;
                if !trusted_sid(&who)&&!(flags&0x08!=0&&who=="S-1-3-0"){return Err(err("untrusted write ACL"))}
            }
        }
    }
    Ok(())
}}
fn product_root()->io::Result<PathBuf>{
    let mut b=[0u16;260];if unsafe{SHGetFolderPathW(ptr::null_mut(),0x26,ptr::null_mut(),0,b.as_mut_ptr())}<0{return Err(err("Program Files unavailable"))}
    let n=b.iter().position(|x|*x==0).unwrap_or(b.len());Ok(PathBuf::from(String::from_utf16_lossy(&b[..n])).join("Duluka Studios\u{2122}").join("ShadowPlay NEXT"))
}
fn receipt(root:&Path)->io::Result<BuildId>{
    let expected=product_root()?;
    if !root.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy())
        || std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("untrusted Product root"))}
    for p in root.ancestors(){if fs::symlink_metadata(p)?.file_attributes()&0x400!=0{return Err(err("reparse product root"))}}
    for p in [expected.parent().unwrap().parent().unwrap(),expected.parent().unwrap(),root] {protected(p)?}
    let owner=root.join(".next-setup-owner");let base=root.join(".next-image-install.json");let build=root.join(".next-build-install.json");
    for p in [&owner,&base,&build]{protected(p)?}
    if read(&owner,256)?.as_slice()!=b"Duluka Studios ShadowPlay NEXT Setup v1"{return Err(err("image owner absent"))}
    let parse=|p:&Path|->io::Result<Value>{serde_json::from_slice(&read(p,MAX_RECEIPT)?).map_err(|_|err("malformed receipt"))};
    receipt_id(&parse(&base)?,&parse(&build)?).ok_or_else(||err("build receipt not committed"))
}

#[repr(C)]#[derive(Default)] struct FileTime{lo:u32,hi:u32}
#[link(name="kernel32")]extern "system"{
    fn GetNamedPipeClientProcessId(pipe:isize,pid:*mut u32)->i32;
    fn OpenProcess(access:u32,inherit:i32,pid:u32)->isize;
    fn QueryFullProcessImageNameW(process:isize,flags:u32,path:*mut u16,size:*mut u32)->i32;
    fn ProcessIdToSessionId(pid:u32,session:*mut u32)->i32;
    fn GetProcessTimes(process:isize,created:*mut FileTime,exit:*mut FileTime,kernel:*mut FileTime,user:*mut FileTime)->i32;
    fn CloseHandle(handle:isize)->i32;
    fn WaitForSingleObject(handle:isize,ms:u32)->u32;
}
#[link(name="advapi32")]extern "system"{
    fn OpenProcessToken(process:isize,access:u32,token:*mut isize)->i32;
    fn GetTokenInformation(token:isize,class:u32,buf:H,size:u32,needed:*mut u32)->i32;
    fn ImpersonateNamedPipeClient(pipe:isize)->i32;
    fn RevertToSelf()->i32;
}
#[derive(Debug)]struct Process(isize);
impl Drop for Process{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
#[derive(Debug,Clone)]
pub(super) struct Peer{pid:u32,session:u32,created:u64,sid:String,process:Option<Arc<Process>>}
impl PartialEq for Peer{fn eq(&self,other:&Self)->bool{self.pid==other.pid&&self.session==other.session&&self.created==other.created&&self.sid==other.sid}}
impl Eq for Peer{}
impl Peer{fn alive(&self)->bool{self.process.as_ref().is_some_and(|p|unsafe{WaitForSingleObject(p.0,0)}==258)}}
fn identity(pid:u32,expected:&Path,sid:&str)->io::Result<Peer>{
    let mut session=0;
    if pid==0||unsafe{ProcessIdToSessionId(pid,&mut session)}==0||session==0{return Err(err("not desktop peer"))}
    let raw=unsafe{OpenProcess(0x101000,0,pid)};if raw==0{return Err(io::Error::last_os_error())}let h=Process(raw);
    let(mut c,mut e,mut k,mut u)=(FileTime::default(),FileTime::default(),FileTime::default(),FileTime::default());
    if unsafe{GetProcessTimes(h.0,&mut c,&mut e,&mut k,&mut u)}==0||unsafe{WaitForSingleObject(h.0,0)}!=258{return Err(err("peer exited"))}
    let mut path=vec![0u16;32768];let mut n=path.len()as u32;
    if unsafe{QueryFullProcessImageNameW(h.0,0,path.as_mut_ptr(),&mut n)}==0||!String::from_utf16_lossy(&path[..n as usize]).eq_ignore_ascii_case(&expected.to_string_lossy()){return Err(err("unexpected worker image"))}
    let mut token=0;if unsafe{OpenProcessToken(h.0,8,&mut token)}==0{return Err(io::Error::last_os_error())}let t=Process(token);
    let mut n=0;unsafe{GetTokenInformation(t.0,1,ptr::null_mut(),0,&mut n);}
    if !(16..=4096).contains(&n){return Err(err("peer SID size"))}let mut b=vec![0usize;(n as usize).div_ceil(std::mem::size_of::<usize>())];
    if unsafe{GetTokenInformation(t.0,1,b.as_mut_ptr().cast(),n,&mut n)}==0{return Err(io::Error::last_os_error())}
    let peer_sid=unsafe{sid_string(b[0]as H)}?;if peer_sid!=sid{return Err(err("unexpected worker SID"))}
    Ok(Peer{pid,session,created:((c.hi as u64)<<32)|c.lo as u64,sid:peer_sid,process:Some(Arc::new(h))})
}
pub(super) fn worker_peer(pipe:isize,root:&Path,sid:&str)->Option<Peer>{
    let mut pid=0;if unsafe{GetNamedPipeClientProcessId(pipe,&mut pid)}==0{return None}
    // Query the caller under the pipe's authenticated client impersonation;
    // do not grant access based on a caller-supplied SID or path. Retain only
    // a synchronized process handle, revert before touching service state.
    if unsafe{ImpersonateNamedPipeClient(pipe)}==0{return None}
    struct Revert;impl Drop for Revert{fn drop(&mut self){if unsafe{RevertToSelf()}==0{std::process::abort()}}}
    let _revert=Revert;
    identity(pid,&root.join("NEXT Container/NEXT Container User.exe"),sid).ok()
}

#[link(name="bcrypt")]extern "system"{
    fn BCryptGenRandom(alg:H,buf:*mut u8,len:u32,flags:u32)->i32;
    fn BCryptOpenAlgorithmProvider(alg:*mut H,id:*const u16,implementation:*const u16,flags:u32)->i32;
    fn BCryptCloseAlgorithmProvider(alg:H,flags:u32)->i32;
    fn BCryptImportKeyPair(alg:H,import:H,blob:*const u16,key:*mut H,input:*const u8,len:u32,flags:u32)->i32;
    fn BCryptDestroyKey(key:H)->i32;
    fn BCryptVerifySignature(key:H,padding:H,hash:*const u8,hash_len:u32,signature:*const u8,sig_len:u32,flags:u32)->i32;
}
struct Algorithm(H);impl Drop for Algorithm{fn drop(&mut self){unsafe{BCryptCloseAlgorithmProvider(self.0,0);}}}
struct Key(H);impl Drop for Key{fn drop(&mut self){unsafe{BCryptDestroyKey(self.0);}}}
fn verify_key(xy:&str,bytes:&[u8],signature:&[u8])->bool{
    if !hex(xy,128)||signature.len()!=64{return false}
    let mut blob=vec![];blob.extend_from_slice(&0x31534345u32.to_le_bytes());blob.extend_from_slice(&32u32.to_le_bytes());
    for i in (0..xy.len()).step_by(2){blob.push(u8::from_str_radix(&xy[i..i+2],16).unwrap());}
    let mut alg=ptr::null_mut();let id=wide("ECDSA_P256");
    if unsafe{BCryptOpenAlgorithmProvider(&mut alg,id.as_ptr(),ptr::null(),0)}!=0{return false}let alg=Algorithm(alg);
    let mut key=ptr::null_mut();let kind=wide("ECCPUBLICBLOB");
    if unsafe{BCryptImportKeyPair(alg.0,ptr::null_mut(),kind.as_ptr(),&mut key,blob.as_ptr(),blob.len()as u32,0)}!=0{return false}let key=Key(key);
    let digest=Sha256::digest(bytes);
    unsafe{BCryptVerifySignature(key.0,ptr::null_mut(),digest.as_ptr(),32,signature.as_ptr(),64,0)==0}
}
fn nonce()->Option<String>{let mut b=[0u8;32];if unsafe{BCryptGenRandom(ptr::null_mut(),b.as_mut_ptr(),32,2)}!=0{return None}Some(b.iter().map(|b|format!("{b:02x}")).collect())}
fn now_utc()->Option<u64>{Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())}
#[derive(Clone)]
struct Pending{peer:Peer,id:BuildId,nonce:String,deadline:Instant}
#[derive(Clone)]
struct Active{peer:Peer,deadline:Instant,account_id:String,grant_id:String}
#[derive(Default)]
struct LeaseState{pending:Option<Pending>,active:Option<Active>}
fn accept_proof(state:&mut LeaseState,peer:&Peer,id:&BuildId,proof:&Value,now:Instant,utc:u64,verifier:impl FnOnce(&[u8],&[u8])->bool)->bool {
    // Challenge consumed regardless of verdict, even for a malformed signature.
    let Some(ch)=state.pending.take()else{return false};
    if &ch.peer!=peer||&ch.id!=id||now>=ch.deadline{return false}
    let check=(||->Option<(Instant,String,String)>{
        if proof.as_object()?.len()!=2{return None}
        let payload=field(proof,"payload")?;let sig=field(proof,"signature")?;
        if payload.len()>2048||sig.len()!=86{return None}
        let raw=URL_SAFE_NO_PAD.decode(payload).ok()?;let sig=URL_SAFE_NO_PAD.decode(sig).ok()?;
        if URL_SAFE_NO_PAD.encode(&raw)!=payload||sig.len()!=64||!verifier(&raw,&sig){return None}
        let v:Value=serde_json::from_slice(&raw).ok()?;
        if v.as_object()?.len()!=9||v["version"]!=1||v["nonce"]!=ch.nonce||v["channel"]!=id.channel||v["release"]!=id.release||v["packageSha256"]!=id.sha256{return None}
        let account=field(&v,"accountId")?;let grant=field(&v,"grantId")?;if !opaque(account)||!opaque(grant){return None}
        let issue=v["issuedAt"].as_u64()?;let expiry=v["expiresAt"].as_u64()?;
        if issue>utc.saturating_add(2)||expiry<=utc||expiry<=issue||expiry-issue>MAX_LEASE_SECONDS{return None}
        Some((now.checked_add(Duration::from_secs((expiry-utc).min(MAX_LEASE_SECONDS)))?,account.to_owned(),grant.to_owned()))
    })();
    if let Some((deadline,account_id,grant_id))=check{state.active=Some(Active{peer:peer.clone(),deadline,account_id,grant_id});true}
    else{if state.active.as_ref().is_some_and(|x|&x.peer==peer){state.active=None;}false}
}
pub(super) struct ServiceGate{root:PathBuf,inner:Mutex<(Mode,LeaseState)>}
impl ServiceGate{
    pub(super) fn new(root:&Path)->Self{
        let mode=if development(root){Mode::Development}else{Mode::Locked};
        let gate=Self{root:root.to_owned(),inner:Mutex::new((mode,LeaseState::default()))};gate.refresh();gate
    }
    pub(super) fn refresh(&self){
        if let Ok(mut state)=self.inner.lock(){
            if state.0==Mode::Development&&development(&self.root){return}
            let next=receipt(&self.root).map(Mode::Product).unwrap_or(Mode::Locked);
            if next!=state.0{*state=(next,LeaseState::default());}
            if state.1.active.as_ref().is_some_and(|a|Instant::now()>=a.deadline
                ||!a.peer.alive()){
                state.1.active=None;
            }
        }
    }
    pub(super) fn allowed(&self)->bool{
        // Time-bound even between service polls; expiry always wins.
        self.inner.lock().is_ok_and(|s|s.0==Mode::Development||s.1.active.as_ref().is_some_and(|a|Instant::now()<a.deadline&&a.peer.alive()))
    }
    pub(super) fn peer(&self,pipe:isize,sid:&str)->Option<Peer>{worker_peer(pipe,&self.root,sid)}
    pub(super) fn request(&self,peer:Option<Peer>,request:&Value)->Option<Value>{
        let command=field(request,"command")?;
        if !command.starts_with("build."){return None}
        let deny=||Some(json!({"v":1,"ok":false,"allowed":false,"error":"build_access_denied"}));
        let Some(peer)=peer else{return deny()};
        if request["v"]!=1||!request.is_object(){return deny()}
        self.refresh();
        let Ok(mut state)=self.inner.lock()else{return deny()};
        let now=Instant::now();let mode=state.0.clone();
        let valid=state.1.active.as_ref().is_some_and(|a|a.peer==peer&&now<a.deadline&&a.peer.alive());
        let exact=|n:usize|request.as_object().is_some_and(|o|o.len()==n);
        match (command,mode){
            ("build.status",_) if exact(2)=>{
                let a=state.1.active.as_ref().filter(|_|valid);
                Some(json!({"v":1,"ok":true,"allowed":valid,
                    "leaseRemainingMs":a.map_or(0,|x|x.deadline.saturating_duration_since(now).as_millis()as u64),
                    "accountId":a.map(|x|&x.account_id),"grantId":a.map(|x|&x.grant_id)}))
            },
            ("build.deny",_) if exact(2)=>{if state.1.active.as_ref().is_some_and(|a|a.peer==peer){state.1.active=None;}if state.1.pending.as_ref().is_some_and(|p|p.peer==peer){state.1.pending=None;}Some(json!({"v":1,"ok":true,"allowed":false}))},
            ("build.challenge",Mode::Product(id)) if exact(2)&&key_for(&id.channel).is_some()=>{
                // Do not permit another worker/session to replace a live challenge.
                if state.1.pending.as_ref().is_some_and(|p|p.peer!=peer&&p.deadline>now){return deny()}
                if state.1.active.as_ref().is_some_and(|a|a.peer!=peer&&a.deadline>now){return deny()}
                let Some(nonce)=nonce()else{return deny()};
                state.1.pending=Some(Pending{peer,id:id.clone(),nonce:nonce.clone(),deadline:now+CHALLENGE_TTL});
                Some(json!({"v":1,"ok":true,"challenge":{"nonce":nonce,"channel":id.channel,"release":id.release,"packageSha256":id.sha256}}))
            },
            ("build.prove",Mode::Product(id)) if exact(3)=>{
                if state.1.pending.as_ref().is_some_and(|p|p.peer!=peer){return deny()}
                let utc=now_utc().unwrap_or(0);
                let ok=utc!=0&&accept_proof(&mut state.1,&peer,&id,&request["proof"],now,utc,|p,s|key_for(&id.channel).is_some_and(|k|verify_key(k,p,s)));
                if !ok{if state.1.active.as_ref().is_some_and(|a|a.peer==peer){state.1.active=None;}return deny()}Some(json!({"v":1,"ok":true,"allowed":true}))
            },
            _=>deny(),
        }
    }
}

/// Short-lived per-user observation of the authenticated SCM response. The
/// user-side loop/API cannot prolong a service lease by caching a bool.
#[derive(Clone)]
pub(super) struct Permit {dev:bool,until:Arc<Mutex<Option<Instant>>>}
impl Permit {
    pub(super) fn new(root:&Path)->Self{Self{dev:development(root),until:Arc::new(Mutex::new(None))}}
    #[cfg(test)]pub(super) fn test_open()->Self{Self{dev:true,until:Arc::new(Mutex::new(None))}}
    pub(super) fn dev(&self)->bool{self.dev}
    pub(super) fn allowed(&self)->bool{self.dev||self.until.lock().is_ok_and(|u|u.is_some_and(|t|Instant::now()<t))}
    pub(super) fn observe(&self,reply:Option<&Value>){
        if self.dev{return}
        if let Ok(mut u)=self.until.lock(){
            *u=reply.filter(|v|v["v"]==1&&v["ok"]==true&&v["allowed"]==true)
                .and_then(|v|v["leaseRemainingMs"].as_u64()).filter(|ms|*ms>0)
                .map(|ms|Instant::now()+Duration::from_millis(ms.saturating_sub(500)).min(POLL_TTL));
        }
    }
}
pub(super) fn drain_request(method:&str,path:&str,body:&[u8])->bool{
    // Permit only native capture inspection/Stop for an already-running job.
    // Existing Gateway ownership checks remain authoritative; never Start or change settings.
    (method=="GET"&&path=="/v1/capture/status")||
    (method=="POST"&&path=="/v1/capture/request"&&serde_json::from_slice::<Value>(body).ok()
        .and_then(|v|v["command"].as_str().map(|c|matches!(c,"Status"|"Stop"|"GetResult")))==Some(true))
}

#[cfg(test)]
mod tests{
 use super::*;
 #[link(name="bcrypt")]extern "system"{
    fn BCryptGenerateKeyPair(algorithm:H,key:*mut H,length:u32,flags:u32)->i32;
    fn BCryptFinalizeKeyPair(key:H,flags:u32)->i32;
    fn BCryptExportKey(key:H,export:H,kind:*const u16,blob:*mut u8,len:u32,result:*mut u32,flags:u32)->i32;
    fn BCryptSignHash(key:H,padding:H,hash:*const u8,hash_len:u32,sig:*mut u8,sig_len:u32,result:*mut u32,flags:u32)->i32;
 }
 // Ephemeral fixture key only; never compiled into a production release.
 struct Fixture{_alg:Algorithm,key:Key,xy:String}
 impl Fixture{
    fn new()->Self{unsafe{
        let mut alg=ptr::null_mut();assert_eq!(BCryptOpenAlgorithmProvider(&mut alg,wide("ECDSA_P256").as_ptr(),ptr::null(),0),0);let alg=Algorithm(alg);
        let mut key=ptr::null_mut();assert_eq!(BCryptGenerateKeyPair(alg.0,&mut key,256,0),0);let key=Key(key);assert_eq!(BCryptFinalizeKeyPair(key.0,0),0);
        let mut b=[0u8;72];let mut n=0;assert_eq!(BCryptExportKey(key.0,ptr::null_mut(),wide("ECCPUBLICBLOB").as_ptr(),b.as_mut_ptr(),72,&mut n,0),0);assert_eq!(n,72);
        Self{_alg:alg,key,xy:b[8..].iter().map(|x|format!("{x:02x}")).collect()}
    }}
    fn sign(&self,p:&Value)->Value{
        let bytes=serde_json::to_vec(p).unwrap();let hash=Sha256::digest(&bytes);let mut sig=[0u8;64];let mut n=0;
        assert_eq!(unsafe{BCryptSignHash(self.key.0,ptr::null_mut(),hash.as_ptr(),32,sig.as_mut_ptr(),64,&mut n,0)},0);assert_eq!(n,64);
        json!({"payload":URL_SAFE_NO_PAD.encode(bytes),"signature":URL_SAFE_NO_PAD.encode(sig)})
    }
 }
 fn fixture_peer()->Peer{let p=unsafe{OpenProcess(0x101000,0,std::process::id())};assert!(p!=0);Peer{pid:std::process::id(),session:1,created:3,sid:"fixture".to_owned(),process:Some(Arc::new(Process(p)))}}
 fn id()->BuildId{BuildId{channel:"CBTTEST".into(),release:"4.10.1001.1".into(),sha256:"a".repeat(64)}}
 fn pending(peer:&Peer,id:&BuildId,t:Instant)->LeaseState{LeaseState{pending:Some(Pending{peer:peer.clone(),id:id.clone(),nonce:"b".repeat(64),deadline:t+CHALLENGE_TTL}),active:None}}
 fn payload(id:&BuildId)->Value{json!({"version":1,"channel":id.channel,"release":id.release,"packageSha256":id.sha256,"nonce":"b".repeat(64),"accountId":"account_fixture","grantId":"grant_fixture","issuedAt":100,"expiresAt":145})}
 #[test]fn signed_lease_real_crypto_and_replay(){
    let fixture=Fixture::new();let peer=fixture_peer();let id=id();let start=Instant::now();let mut state=pending(&peer,&id,start);let p=fixture.sign(&payload(&id));
    assert!(accept_proof(&mut state,&peer,&id,&p,start,100,|p,s|verify_key(&fixture.xy,p,s)));
    assert_eq!(state.active.as_ref().unwrap().deadline,start+Duration::from_secs(45));
    assert!(!accept_proof(&mut state,&peer,&id,&p,start,100,|p,s|verify_key(&fixture.xy,p,s)));
    let mut tampered=p.clone();let raw=URL_SAFE_NO_PAD.decode(p["payload"].as_str().unwrap()).unwrap();let mut v:Value=serde_json::from_slice(&raw).unwrap();v["accountId"]=json!("other_account");
    tampered["payload"]=json!(URL_SAFE_NO_PAD.encode(serde_json::to_vec(&v).unwrap()));
    assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&tampered,start,100,|p,s|verify_key(&fixture.xy,p,s)));
    let other=Fixture::new();assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&p,start,100,|p,s|verify_key(&other.xy,p,s)));
 }
 #[test]fn wrong_identity_wrong_build_or_expiry_denied_even_signed(){
    let f=Fixture::new();let peer=fixture_peer();let id=id();let start=Instant::now();
    for(k,v) in [("channel",json!("CBT1")),("release",json!("4.10.1001.2")),("nonce",json!("a".repeat(64))),("packageSha256",json!("c".repeat(64))),("accountId",json!("../invalid")),("grantId",json!("")),("issuedAt",json!(104)),("expiresAt",json!(146)),("expiresAt",json!(99)),("version",json!(2))]{
        let mut body=payload(&id);body[k]=v;let proof=f.sign(&body);assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&proof,start,100,|p,s|verify_key(&f.xy,p,s)),"must deny {k}");
    }
    let p=f.sign(&payload(&id));let mut other=peer.clone();other.created+=1;
    assert!(!accept_proof(&mut pending(&peer,&id,start),&other,&id,&p,start,100,|p,s|verify_key(&f.xy,p,s)));
    assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&p,start+CHALLENGE_TTL,100,|p,s|verify_key(&f.xy,p,s)));
    assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&p,start,145,|p,s|verify_key(&f.xy,p,s)));
 }
 #[test]fn permission_is_time_bounded_and_denial_clears(){
    let gate=ServiceGate{root:PathBuf::from("fixture"),inner:Mutex::new((Mode::Product(id()),LeaseState{pending:None,active:Some(Active{peer:fixture_peer(),deadline:Instant::now()+Duration::from_secs(1),account_id:"fixture".into(),grant_id:"fixture".into()})}))};
    assert!(gate.allowed());gate.inner.lock().unwrap().1.active.as_mut().unwrap().deadline=Instant::now();assert!(!gate.allowed());
    let permit=Permit{dev:false,until:Arc::new(Mutex::new(None))};assert!(!permit.allowed());
    permit.observe(Some(&json!({"v":1,"ok":true,"allowed":true,"leaseRemainingMs":40000})));assert!(permit.allowed());assert!(permit.until.lock().unwrap().unwrap()<=Instant::now()+POLL_TTL);
    permit.observe(None);assert!(!permit.allowed());
    permit.observe(Some(&json!({"v":1,"allowed":true,"leaseRemainingMs":40000})));assert!(!permit.allowed());
 }
 #[test]fn receipt_ownership_scoping_and_dev_lane(){
    let sha="a".repeat(64);let base=json!({"schema":1,"channel":"GLOBAL","archive_sha256":sha,"manifest":{"product":"ShadowPlay NEXT","release":"4.10.1001.1","entries":[{"path":"Runtime/CEF/libcef.dll","size":456,"sha256":"e".repeat(64)}]}});
    let mut build=json!({"schema":1,"channel":"CBTTEST","archive_sha256":"b".repeat(64),"base_archive_sha256":sha,"manifest":{"schema_version":1,"package_kind":"shadowplay","product":"ShadowPlay NEXT","channel":"CBTTEST","release":"4.10.1001.1","required_base_version":"4.10.1001.1","runtime_fingerprint":runtime_fingerprint(&base).unwrap(),"entries":[{"path":"NEXT Capture/NEXT Capture.exe","size":123,"sha256":"d".repeat(64)}]}});
    assert!(receipt_id(&base,&build).is_some());
    let mut wrong=build.clone();wrong["manifest"]["runtime_fingerprint"]=json!("c".repeat(64));assert!(receipt_id(&base,&wrong).is_none());
    build["manifest"]["entries"][0]["path"]=json!("NEXT Launcher/Launcher.dll");assert!(receipt_id(&base,&build).is_none());
    assert!(!development(Path::new("C:/Program Files/Duluka Studios\u{2122}/ShadowPlay NEXT")));
    assert!(!development(Path::new("C:/build/4.10.1001.1 [CBT1]")));
    assert!(development(Path::new("C:/isolated/Fixture-TEST"))); // compile-test only
    for n in ["Build-DEV","Fixture-TEST","PortableProduct"]{assert!(!development_lane(n,false,false,false,false));}
    assert!(development_lane("Build-DEV",false,false,true,false));assert!(!development_lane("Build-DEV",true,false,true,false));
 }
 #[test]fn locked_global_cannot_unlock_by_bool_or_start_new_work(){
    let gate=ServiceGate{root:PathBuf::from("C:/missing/ShadowPlay NEXT"),inner:Mutex::new((Mode::Locked,LeaseState::default()))};
    assert!(!gate.allowed());
    assert_eq!(gate.request(Some(fixture_peer()),&json!({"v":1,"command":"build.prove","allowed":true})).unwrap()["allowed"],false);
    assert_eq!(gate.request(None,&json!({"v":1,"command":"build.challenge"})).unwrap()["ok"],false);
    for c in ["Start","UpdateConfig","ListGalleryReceipts"]{assert!(!drain_request("POST","/v1/capture/request",&serde_json::to_vec(&json!({"command":c})).unwrap()))}
    assert!(drain_request("POST","/v1/capture/request",br#"{"command":"Stop"}"#));
 }
}
