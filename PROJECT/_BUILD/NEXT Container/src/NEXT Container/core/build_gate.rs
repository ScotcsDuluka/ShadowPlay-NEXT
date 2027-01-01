//! Service-owned build entitlement. Install receipts establish the build identity, never
//! entitlement. Only the pinned server key and a fresh challenge to the verified
//! interactive worker can unlock a Product; no cache, Boolean IPC or offline override.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{ffi::c_void,fs,io::{self,Read},path::{Path,PathBuf},ptr,
    sync::{Mutex,Arc},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use std::os::windows::{ffi::OsStrExt,fs::MetadataExt};

#[path="installed_build.rs"] mod installed_build;
#[path="ro_build_v2.rs"] mod ro_build_v2;
#[path="offline_entitlement.rs"] mod offline_entitlement;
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
enum Mode { Development, Locked, IdentityError, Absent, Global{version:String,sha256:String}, Product(BuildId) }

pub(super) fn development(root:&Path)->bool {
    // Pure unit-test fixtures only. Every executable build, including explicit
    // dev-manual or dev-synthetic-smoke flags and arbitrary portable folders,
    // must possess a genuine protected installed channel receipt and server lease.
    let n=root.file_name().and_then(|s|s.to_str()).unwrap_or("");
    let managed=n.eq_ignore_ascii_case("ShadowPlay NEXT")
        || n.split_once(' ').is_some_and(|(v,t)|version(v)&&t.starts_with('[')&&t.ends_with(']'))
        ||root.join(".next-image-install.json").exists()||root.join(".next-build-install.json").exists();
    development_lane(managed,cfg!(test))
}
fn development_lane(managed:bool,test:bool)->bool{!managed&&test}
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
fn manifest_path_safe(p:&str)->bool{
 if p.is_empty()||p.len()>512||p.contains('\\'){return false}
 p.split('/').all(|part|{
  let stem=part.split('.').next().unwrap_or("").to_ascii_uppercase();
  !part.is_empty()&&part!="."&&part!=".."&&!part.ends_with('.')&&!part.ends_with(' ')
    &&!part.chars().any(|c|c.is_control()||":*?\"<>|".contains(c))
    &&!["CON","PRN","AUX","NUL","CLOCK$"].contains(&stem.as_str())
    &&!(stem.len()==4&&(stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.as_bytes()[3].is_ascii_digit())
    &&!["_Build",".next-setup-owner",".next-build-install.json",".next-image-install.json"].iter().any(|x|part.eq_ignore_ascii_case(x))
 })
}
fn scoped_entry(e:&Value)->bool{
 let Some(p)=field(e,"path")else{return false};if !manifest_path_safe(p){return false}
 let p=p.to_lowercase();
 let permitted=["load broker/","next adapter/","next capture/","next graphics/","overlay on-screen control/"].iter().any(|x|p.starts_with(x))||p=="next container/next sphelper.exe";
 permitted&&e["size"].as_u64().is_some()&&field(e,"sha256").is_some_and(|h|hex(h,64))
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
        ||es.is_empty()||!es.iter().all(|e|scoped_entry(e)&&seen.insert(field(e,"path").unwrap().to_lowercase())) {return None}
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
    capture_peer(pipe,&root.join("NEXT Container").join("NEXT Container User.exe"),sid)
}
fn capture_peer(pipe:isize,expected:&Path,sid:&str)->Option<Peer>{
    let mut pid=0;if unsafe{GetNamedPipeClientProcessId(pipe,&mut pid)}==0{return None}
    // Query the caller under the pipe's authenticated client impersonation;
    // do not grant access based on a caller-supplied SID or path. Retain only
    // a synchronized process handle, revert before touching service state.
    if unsafe{ImpersonateNamedPipeClient(pipe)}==0{return None}
    struct Revert;impl Drop for Revert{fn drop(&mut self){if unsafe{RevertToSelf()}==0{std::process::abort()}}}
    let _revert=Revert;
     match identity(pid,expected,sid){Ok(p)=>Some(p),Err(e)=>{let _=fs::write(r"C:\ProgramData\ShadowPlay NEXT DEV\Logs\ro-peer-diagnostic.log",format!("worker identity rejected: {e}"));None}}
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
struct Active{peer:Peer,deadline:Instant,account_id:String,grant_id:String,offline:bool}
#[derive(Default)]
struct LeaseState{pending:Option<Pending>,active:Option<Active>,capture:Option<CaptureTicket>}
struct CaptureTicket{controller:Peer,lease_peer:Peer,account:String,grant:String,job:String,token:String,deadline:Instant}
fn capture_ticket(state:&mut LeaseState,product:bool,peer:&Peer,controller:bool,request:&Value,now:Instant)->Option<Value>{
    if !product || !peer.alive() || request["v"]!=1{return None}
    let active=state.active.as_ref().filter(|a|a.peer.alive()&&now<a.deadline&&a.peer.sid==peer.sid&&a.peer.session==peer.session)?;
    let job=field(request,"jobId").filter(|j|opaque(j))?;
    match field(request,"command")? {
        "build.capture_authorize" if controller&&request.as_object()?.len()==3=>{
            if state.capture.as_ref().is_some_and(|t|t.deadline>now&&t.controller.alive()){return None}
            let token=nonce()?;
            state.capture=Some(CaptureTicket{controller:peer.clone(),lease_peer:active.peer.clone(),account:active.account_id.clone(),grant:active.grant_id.clone(),
                job:job.into(),token:token.clone(),deadline:active.deadline.min(now+Duration::from_secs(10))});
            Some(json!({"v":1,"ok":true,"allowed":true,"ticket":token}))
        },
        "build.capture_consume" if !controller&&request.as_object()?.len()==4=>{
            let token=field(request,"ticket")?;
            let t=state.capture.take()?;
            if now>=t.deadline||!t.controller.alive()||t.controller.sid!=peer.sid||t.controller.session!=peer.session
                ||t.lease_peer!=active.peer||t.account!=active.account_id||t.grant!=active.grant_id||t.job!=job||t.token!=token{return None}
            Some(json!({"v":1,"ok":true,"allowed":true}))
        },
        _=>None
    }
}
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
        if v.as_object()?.len()!=10||v["version"]!=2||v["overlayEnabled"]!=true||v["nonce"]!=ch.nonce||v["channel"]!=id.channel||v["release"]!=id.release||v["packageSha256"]!=id.sha256{return None}
        let account=field(&v,"accountId")?;let grant=field(&v,"grantId")?;if !opaque(account)||!opaque(grant){return None}
        let issue=v["issuedAt"].as_u64()?;let expiry=v["expiresAt"].as_u64()?;
        if issue>utc.saturating_add(2)||expiry<=utc||expiry<=issue||expiry-issue>MAX_LEASE_SECONDS{return None}
        Some((now.checked_add(Duration::from_secs((expiry-utc).min(MAX_LEASE_SECONDS)))?,account.to_owned(),grant.to_owned()))
    })();
    if let Some((deadline,account_id,grant_id))=check{state.active=Some(Active{peer:peer.clone(),deadline,account_id,grant_id,offline:false});true}
    else{if state.active.as_ref().is_some_and(|x|&x.peer==peer){state.active=None;state.capture=None;}false}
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
            let next=match installed_build::inspect(&self.root){installed_build::Identity::Absent=>Mode::Absent,installed_build::Identity::Unknown=>Mode::Locked,installed_build::Identity::Error=>Mode::IdentityError,installed_build::Identity::Global{version,sha256}=>Mode::Global{version,sha256},installed_build::Identity::Build(id)=>Mode::Product(id)};
            if next!=state.0{*state=(next,LeaseState::default());}
            if state.1.active.as_ref().is_some_and(|a|Instant::now()>=a.deadline
                ||!a.peer.alive()){
                state.1.active=None;state.1.capture=None;
            }
        }
    }
    pub(super) fn allowed(&self)->bool{
        // Time-bound even between service polls; expiry always wins.
        self.inner.lock().is_ok_and(|s|s.0==Mode::Development||s.1.active.as_ref().is_some_and(|a|Instant::now()<a.deadline&&a.peer.alive()))
    }
    pub(super) fn peer(&self,pipe:isize,sid:&str)->Option<Peer>{worker_peer(pipe,&self.root,sid)}
pub(super) fn uninstall_request(&self,pipe:isize,sid:&str,request:&Value)->Value{
        let deny=||json!({"v":1,"ok":false,"error":"uninstall_identity_denied"});
        if request.as_object().is_none_or(|o|o.len()!=2)||request["v"]!=1||request["command"]!="build.uninstall_identity"{return deny()}
        let Some(image)=installed_build::uninstaller_path(&self.root)else{return deny()};
        let Some(peer)=capture_peer(pipe,&image,sid)else{return deny()};
        if !peer.alive(){return deny()}
        let status=installed_build::uninstall_status(&self.root);
        if !peer.alive(){return deny()}
        json!({"v":1,"ok":true,"identity":status})
    }        pub(super) fn capture_request(&self,pipe:isize,sid:&str,request:&Value)->Value{
        let deny=||json!({"v":1,"ok":false,"allowed":false,"error":"build_access_denied"});
        let controller=match field(request,"command"){Some("build.capture_authorize")=>true,Some("build.capture_consume")=>false,_=>return deny()};
        let expected=self.root.join("NEXT Capture").join(if controller{"NEXT Capture.exe"}else{"Duluka-Capture-Manual.exe"});
        let Some(peer)=capture_peer(pipe,&expected,sid) else{return deny()};
        self.refresh();
        let Ok(mut s)=self.inner.lock() else{return deny()};
        let product=matches!(s.0,Mode::Product(_));
        capture_ticket(&mut s.1,product,&peer,controller,request,Instant::now()).unwrap_or_else(deny)
    }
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
            ("build.match",mode) if exact(5)=>{let matches=match mode{Mode::Product(id)=>request["channel"]==id.channel&&request["release"]==id.release&&request["packageSha256"]==id.sha256,Mode::Global{version,sha256}=>request["channel"]=="GLOBAL"&&request["release"]==version&&request["packageSha256"]==sha256,_=>false};Some(json!({"v":1,"ok":true,"matchesCurrent":matches}))},
            ("build.identity",mode) if exact(2)=>{let identity=match mode{Mode::Absent=>installed_build::Identity::Absent,Mode::IdentityError=>installed_build::Identity::Error,Mode::Global{version,sha256}=>installed_build::Identity::Global{version,sha256},Mode::Product(id)=>installed_build::Identity::Build(id),_=>installed_build::Identity::Unknown};Some(json!({"v":1,"ok":true,"identity":identity.dto()}))},
            ("build.status",_) if exact(2)=>{
                let a=state.1.active.as_ref().filter(|_|valid);let id=if let Mode::Product(id)=&state.0{Some(id)}else{None};
                Some(json!({"v":1,"ok":true,"allowed":valid,
                    "leaseRemainingMs":a.map_or(0,|x|x.deadline.saturating_duration_since(now).as_millis()as u64),
                    "accountId":a.map(|x|&x.account_id),"grantId":a.map(|x|&x.grant_id),"channel":id.map(|x|&x.channel),"release":id.map(|x|&x.release),"overlayEnabled":valid,"offline":a.is_some_and(|x|x.offline)}))
            },
            ("build.release",_) if exact(2)=>{if state.1.active.as_ref().is_some_and(|a|a.peer==peer){state.1.active=None;state.1.capture=None;}if state.1.pending.as_ref().is_some_and(|p|p.peer==peer){state.1.pending=None;}Some(json!({"v":1,"ok":true,"allowed":false}))},
            ("build.deny",_) if exact(2)=>{if let Some(install)=installed_build::ro_install_id(&self.root){offline_entitlement::clear(&install);}if state.1.active.as_ref().is_some_and(|a|a.peer==peer){state.1.active=None;state.1.capture=None;}if state.1.pending.as_ref().is_some_and(|p|p.peer==peer){state.1.pending=None;}Some(json!({"v":1,"ok":true,"allowed":false}))},
            ("build.challenge",Mode::Product(id)) if exact(2)&&key_for(&id.channel).is_some()=>{
                // Do not permit another worker/session to replace a live challenge.
                if state.1.pending.as_ref().is_some_and(|p|p.peer!=peer&&p.deadline>now){return deny()}
                if state.1.active.as_ref().is_some_and(|a|a.peer!=peer&&a.deadline>now){return deny()}
                let Some(nonce)=nonce()else{return deny()};
                state.1.pending=Some(Pending{peer,id:id.clone(),nonce:nonce.clone(),deadline:now+CHALLENGE_TTL});
                
                let mut challenge=json!({"nonce":nonce,"channel":id.channel,"release":id.release,"packageSha256":id.sha256,"leaseVersion":2});
                if let Some(install)=installed_build::ro_install_id(&self.root){challenge["installId"]=json!(install);}
                Some(json!({"v":1,"ok":true,"challenge":challenge}))

            },
            ("build.prove",Mode::Product(id)) if exact(3)=>{
                if state.1.pending.as_ref().is_some_and(|p|p.peer!=peer){return deny()}
                let utc=now_utc().unwrap_or(0);
                
                let pending_nonce=state.1.pending.as_ref().map(|p|p.nonce.clone());
                let proof=&request["proof"];
                let online=if proof.as_object().is_some_and(|o|o.len()==4){json!({"payload":proof["payload"],"signature":proof["signature"]})}else{proof.clone()};
                let ok=utc!=0&&accept_proof(&mut state.1,&peer,&id,&online,now,utc,|p,s|key_for(&id.channel).is_some_and(|k|verify_key(k,p,s)));
                if ok{
                    if let (Some(install),Some(a),Some(k),Some(n))=(installed_build::ro_install_id(&self.root),state.1.active.as_ref(),key_for(&id.channel),pending_nonce.as_deref()){
                        let offline=json!({"payload":proof["offlinePayload"],"signature":proof["offlineSignature"]});
                        if offline_entitlement::verify(&offline,k,&id,&install,&a.account_id,utc,0,Some(n)).is_some_and(|v|v.grant==a.grant_id){
                            let _=offline_entitlement::remember(&install,&offline,&peer.sid,utc);
                        }else{offline_entitlement::clear(&install);}
                    }
                }

                if !ok{if state.1.active.as_ref().is_some_and(|a|a.peer==peer){state.1.active=None;state.1.capture=None;}return deny()}Some(json!({"v":1,"ok":true,"allowed":true}))
            },

            ("build.offline",Mode::Product(id)) if exact(3)=>{
                let Some(account)=field(request,"accountId").filter(|v|opaque(v))else{return deny()};
                let Some(install)=installed_build::ro_install_id(&self.root)else{return deny()};
                let Some(key)=key_for(&id.channel)else{return deny()};
                let Some(utc)=now_utc()else{return deny()};
                let Some(v)=offline_entitlement::use_cached(&install,key,&id,account,&peer.sid,utc)else{return deny()};
                if state.1.active.as_ref().is_some_and(|a|a.peer!=peer&&a.deadline>now){return deny()}
                state.1.active=Some(Active{peer,deadline:now+Duration::from_secs((v.expires-utc).min(15)),account_id:v.account,grant_id:v.grant,offline:true});
                Some(json!({"v":1,"ok":true,"allowed":true,"offline":true}))
            },
            _=>deny(),
        }
    }
}

/// Short-lived per-user observation of the authenticated SCM response. The
/// user-side loop/API cannot prolong a service lease by caching a bool.
#[derive(Clone)]
pub(super) struct Permit {metadata_root:Option<PathBuf>,dev:bool,until:Arc<Mutex<Option<Observed>>>,reconnect:Arc<std::sync::atomic::AtomicBool>}
#[derive(Clone)]struct Observed{deadline:Instant,channel:String,release:String,account:String,offline:bool}
impl Permit{
 pub(super) fn new(root:&Path)->Self{Self{metadata_root:Some(root.to_owned()),dev:development(root),until:Arc::new(Mutex::new(None)),reconnect:Arc::new(std::sync::atomic::AtomicBool::new(false))}}
 #[cfg(test)]pub(super) fn test_open()->Self{Self{metadata_root:None,dev:true,until:Arc::new(Mutex::new(None)),reconnect:Arc::new(std::sync::atomic::AtomicBool::new(false))}}
 // Read-only diagnostic. Never feeds permitted state or account authorization.
 pub(super) fn verified_build_metadata(&self)->Value{
  let result=(||{
   let path=self.metadata_root.as_ref()?.join("ro.build");
   let f=fs::File::open(path).ok()?;
   let mut bytes=Vec::new();
   f.take(65605).read_to_end(&mut bytes).ok()?;
   ro_build_v2::read_authenticated_metadata(&bytes)
  })();
  match result{Some(m)=>json!({"signatureValid":true,"build":m.build,"version":m.version,"exeCount":m.files.len(),"metadataSha256":m.metadata_sha256,"programFilesValid":self.metadata_root.as_ref().is_some_and(|r|ro_build_v2::verify_program_files(r,&m))}),None=>json!({"signatureValid":false})}
 }
 pub(super) fn dev(&self)->bool{self.dev}
 pub(super) fn set_reconnect(&self,value:bool){self.reconnect.store(value,std::sync::atomic::Ordering::Relaxed)}
 pub(super) fn allowed(&self)->bool{self.dev||self.until.lock().is_ok_and(|u|u.as_ref().is_some_and(|t|Instant::now()<t.deadline))}
 pub(super) fn runtime_status(&self,account:Option<&str>)->Value{
  if self.dev{return json!({"buildAuthorized":true,"channel":null,"release":null})}
  let observed=self.until.lock().ok().and_then(|u|u.as_ref().filter(|x|Instant::now()<x.deadline&&account==Some(x.account.as_str())).cloned());
  match observed{Some(x) if x.offline=>json!({"buildAuthorized":true,"channel":x.channel,"release":x.release,"offline":true}),Some(x)=>json!({"buildAuthorized":true,"channel":x.channel,"release":x.release}),None if self.reconnect.load(std::sync::atomic::Ordering::Relaxed)=>json!({"buildAuthorized":false,"channel":null,"release":null,"reconnectRequired":true}),None=>json!({"buildAuthorized":false,"channel":null,"release":null})}
 }
 pub(super) fn observe(&self,reply:Option<&Value>){
  if self.dev{return}
  if let Ok(mut u)=self.until.lock(){
   *u=reply.and_then(|v|{
     if v["v"]!=1||v["ok"]!=true||v["allowed"]!=true||v["overlayEnabled"]!=true{return None}
     let ms=v["leaseRemainingMs"].as_u64()?.checked_sub(500)?;if ms==0{return None}
     let channel=field(v,"channel")?;let release=field(v,"release")?;let account=field(v,"accountId")?;
     if !matches!(channel,"CBTTEST"|"CBT1")||!version(release)||!opaque(account){return None}
     Some(Observed{deadline:Instant::now()+Duration::from_millis(ms).min(POLL_TTL),channel:channel.to_owned(),release:release.to_owned(),account:account.to_owned(),offline:v["offline"]==true})
   });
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
  #[test]fn offline_entitlement_30_day_exact_binding_and_clock(){
    let f=Fixture::new();let id=id();let install="1".repeat(32);let nonce="a".repeat(64);let issue=1000u64;let expires=issue+30*86400;
    let mut d=json!({"version":1,"purpose":"offline_entitlement","audience":"ShadowPlay NEXT Container","channel":id.channel,"release":id.release,"packageSha256":id.sha256,"accountId":"fixture","grantId":"grant","installId":install,"nonce":nonce,"issuedAt":issue,"expiresAt":expires,"overlayEnabled":true});
    let signed=|d:&Value|{let raw=serde_json::to_vec(d).unwrap();let mut data=b"ShadowPlay-NEXT-Offline-v1\0".to_vec();data.extend_from_slice(&raw);let h=Sha256::digest(&data);let mut signature=vec![0u8;64];let mut n=0;assert_eq!(unsafe{BCryptSignHash(f.key.0,ptr::null_mut(),h.as_ptr(),32,signature.as_mut_ptr(),64,&mut n,0)},0);json!({"payload":URL_SAFE_NO_PAD.encode(raw),"signature":URL_SAFE_NO_PAD.encode(signature)})};
    let proof=signed(&d);let check=|p:&Value,at:u64,high:u64,account:&str,install:&str|offline_entitlement::verify(p,&f.xy,&id,install,account,at,high,None);
    assert!(check(&proof,issue,issue,"fixture",&install).is_some());assert!(check(&proof,expires-1,issue,"fixture",&install).is_some());assert!(check(&proof,expires,issue,"fixture",&install).is_none());assert!(check(&proof,issue+10,issue+15,"fixture",&install).is_none());assert!(check(&proof,issue,issue,"other",&install).is_none());assert!(check(&proof,issue,issue,"fixture",&"2".repeat(32)).is_none());
    let mut tamper=proof.clone();tamper["signature"]=json!("a".repeat(86));assert!(check(&tamper,issue,issue,"fixture",&install).is_none());
    d["expiresAt"]=json!(expires+1);assert!(check(&signed(&d),issue,issue,"fixture",&install).is_none());d["expiresAt"]=json!(expires);d["overlayEnabled"]=json!(false);assert!(check(&signed(&d),issue,issue,"fixture",&install).is_none());
  }
  #[test]
  #[ignore="Explicit LocalService DPAPI persistence test with synthetic grant only"]
  fn offline_localservice_cache_fixture(){
    let f=Fixture::new();let id=id();let install=nonce().unwrap()[..32].to_owned();let now=now_utc().unwrap();let expires=now+30*86400;
    let d=json!({"version":1,"purpose":"offline_entitlement","audience":"ShadowPlay NEXT Container","channel":id.channel,"release":id.release,"packageSha256":id.sha256,"accountId":"fixture","grantId":"grant","installId":install,"nonce":"a".repeat(64),"issuedAt":now,"expiresAt":expires,"overlayEnabled":true});
    let raw=serde_json::to_vec(&d).unwrap();let mut data=b"ShadowPlay-NEXT-Offline-v1\0".to_vec();data.extend_from_slice(&raw);let h=Sha256::digest(&data);let mut signature=vec![0u8;64];let mut n=0;assert_eq!(unsafe{BCryptSignHash(f.key.0,ptr::null_mut(),h.as_ptr(),32,signature.as_mut_ptr(),64,&mut n,0)},0);
    let proof=json!({"payload":URL_SAFE_NO_PAD.encode(raw),"signature":URL_SAFE_NO_PAD.encode(signature)});
    assert!(offline_entitlement::remember(&install,&proof,"fixture-sid",now));
    assert!(offline_entitlement::use_cached(&install,&f.xy,&id,"fixture","fixture-sid",now+3).is_some());
    assert!(offline_entitlement::use_cached(&install,&f.xy,&id,"other","fixture-sid",now+4).is_none());
    assert!(offline_entitlement::use_cached(&install,&f.xy,&id,"fixture","other-sid",now+4).is_none());
    assert!(offline_entitlement::use_cached(&install,&f.xy,&id,"fixture","fixture-sid",now-3).is_none());
    assert!(offline_entitlement::use_cached(&install,&f.xy,&id,"fixture","fixture-sid",expires).is_none());
    offline_entitlement::clear(&install);
    assert!(offline_entitlement::use_cached(&install,&f.xy,&id,"fixture","fixture-sid",now+4).is_none());
    println!("LocalService persisted cache, second read, wrong account/SID, rollback, expiry and revocation PASS");
  }
  #[test]fn signed_installed_identity_rejects_forgery_and_wrong_base(){
    let f=Fixture::new();
    let base=json!({"schema":1,"channel":"GLOBAL","archive_sha256":"a".repeat(64),"manifest":{"product":"ShadowPlay NEXT","release":"4.10.1001.1","entries":[{"path":"Runtime/CEF/libcef.dll","size":123,"sha256":"c".repeat(64)}]}});
    let b=json!({"schema":1,"channel":"CBTTEST","archive_sha256":"b".repeat(64),"base_archive_sha256":"a".repeat(64),"manifest":{"schema_version":1,"product":"ShadowPlay NEXT","package_kind":"shadowplay","channel":"CBTTEST","release":"4.10.1001.1","required_base_version":"4.10.1001.1","runtime_fingerprint":runtime_fingerprint(&base).unwrap(),"entries":[{"path":"NEXT Capture/NEXT Capture.exe","size":42,"sha256":"d".repeat(64)}]}});
    let mut d=json!({"schema":1,"product":"ShadowPlay NEXT","kind":"build","channel":"CBTTEST","version":"4.10.1001.1","package_sha256":"b".repeat(64),"manifest_sha256":installed_build::manifest_hash(&b).unwrap(),"base_sha256":"a".repeat(64),"base_manifest_sha256":installed_build::manifest_hash(&base).unwrap(),"runtime_sha256":runtime_fingerprint(&base).unwrap()});
    let sign=|d:&Value|{let raw=serde_json::to_vec(d).unwrap();let mut domain=b"ShadowPlay-NEXT-Release-v1\0".to_vec();domain.extend_from_slice(&raw);let h=Sha256::digest(&domain);let mut sig=vec![0u8;64];let mut n=0;assert_eq!(unsafe{BCryptSignHash(f.key.0,ptr::null_mut(),h.as_ptr(),32,sig.as_mut_ptr(),64,&mut n,0)},0);(raw,sig)};
    let (raw,sig)=sign(&d);assert!(matches!(installed_build::validate_ro_descriptor(&raw,&sig,&f.xy),Some(installed_build::Identity::Build(_)|installed_build::Identity::Global{..})));assert!(installed_build::validate_ro_descriptor(&raw,&sig,&Fixture::new().xy).is_none());let mut altered=raw.clone();altered[5]^=1;assert!(installed_build::validate_ro_descriptor(&altered,&sig,&f.xy).is_none());assert!(matches!(installed_build::validate_descriptor(&raw,&sig,&f.xy,&base,Some(&b)),Some(installed_build::Identity::Build(_))));
    assert!(installed_build::validate_descriptor(&raw,&sig,&Fixture::new().xy,&base,Some(&b)).is_none());
    let mut tamper=b.clone();tamper["manifest"]["entries"][0]["size"]=json!(43);assert!(installed_build::validate_descriptor(&raw,&sig,&f.xy,&base,Some(&tamper)).is_none());
    let mut wrong=base.clone();wrong["archive_sha256"]=json!("e".repeat(64));assert!(installed_build::validate_descriptor(&raw,&sig,&f.xy,&wrong,Some(&b)).is_none());
    d["channel"]=json!("CBT1");let (bad,sig2)=sign(&d);assert!(installed_build::validate_descriptor(&bad,&sig2,&f.xy,&base,Some(&b)).is_none());
    d["kind"]=json!("global");d["channel"]=json!("GLOBAL");d["package_sha256"]=json!("a".repeat(64));d["manifest_sha256"]=json!(installed_build::manifest_hash(&base).unwrap());d["base_sha256"]=Value::Null;d["base_manifest_sha256"]=Value::Null;
    let (raw,sig)=sign(&d);assert!(matches!(installed_build::validate_ro_descriptor(&raw,&sig,&f.xy),Some(installed_build::Identity::Build(_)|installed_build::Identity::Global{..})));assert!(installed_build::validate_ro_descriptor(&raw,&sig,&Fixture::new().xy).is_none());let mut altered=raw.clone();altered[5]^=1;assert!(installed_build::validate_ro_descriptor(&altered,&sig,&f.xy).is_none());assert!(matches!(installed_build::validate_descriptor(&raw,&sig,&f.xy,&base,None),Some(installed_build::Identity::Global{..})));assert!(installed_build::validate_descriptor(&raw,&sig,&f.xy,&base,Some(&b)).is_none());
    let root=PathBuf::from(r"C:\fixture");let env=json!({"schema":1,"descriptor_b64":URL_SAFE_NO_PAD.encode(&raw),"signature_b64":URL_SAFE_NO_PAD.encode(&sig),"root":root,"install_id":"a".repeat(32)});
    let bytes=serde_json::to_vec(&env).unwrap();assert!(installed_build::envelope(&root,&bytes).is_some());assert!(installed_build::envelope(Path::new(r"C:\other"),&bytes).is_none());
 }
fn fixture_peer()->Peer{let p=unsafe{OpenProcess(0x101000,0,std::process::id())};assert!(p!=0);Peer{pid:std::process::id(),session:1,created:3,sid:"fixture".to_owned(),process:Some(Arc::new(Process(p)))}}
 fn id()->BuildId{BuildId{channel:"CBTTEST".into(),release:"4.10.1001.1".into(),sha256:"a".repeat(64)}}
 fn pending(peer:&Peer,id:&BuildId,t:Instant)->LeaseState{LeaseState{pending:Some(Pending{peer:peer.clone(),id:id.clone(),nonce:"b".repeat(64),deadline:t+CHALLENGE_TTL}),active:None,capture:None}}
 fn payload(id:&BuildId)->Value{json!({"version":2,"overlayEnabled":true,"channel":id.channel,"release":id.release,"packageSha256":id.sha256,"nonce":"b".repeat(64),"accountId":"account_fixture","grantId":"grant_fixture","issuedAt":100,"expiresAt":145})}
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
    for(k,v) in [("channel",json!("CBT1")),("release",json!("4.10.1001.2")),("nonce",json!("a".repeat(64))),("packageSha256",json!("c".repeat(64))),("accountId",json!("../invalid")),("grantId",json!("")),("issuedAt",json!(104)),("expiresAt",json!(146)),("expiresAt",json!(99)),("version",json!(1)),("overlayEnabled",json!(false)),("overlayEnabled",json!("true"))]{
        let mut body=payload(&id);body[k]=v;let proof=f.sign(&body);assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&proof,start,100,|p,s|verify_key(&f.xy,p,s)),"must deny {k}");
    }
    let p=f.sign(&payload(&id));let mut other=peer.clone();other.created+=1;
    assert!(!accept_proof(&mut pending(&peer,&id,start),&other,&id,&p,start,100,|p,s|verify_key(&f.xy,p,s)));
    assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&p,start+CHALLENGE_TTL,100,|p,s|verify_key(&f.xy,p,s)));
    assert!(!accept_proof(&mut pending(&peer,&id,start),&peer,&id,&p,start,145,|p,s|verify_key(&f.xy,p,s)));
 }
 #[test]fn permission_is_time_bounded_and_denial_clears(){
    let gate=ServiceGate{root:PathBuf::from("fixture"),inner:Mutex::new((Mode::Product(id()),LeaseState{pending:None,active:Some(Active{peer:fixture_peer(),deadline:Instant::now()+Duration::from_secs(1),account_id:"fixture".into(),grant_id:"fixture".into(),offline:false}),capture:None}))};
    assert!(gate.allowed());gate.inner.lock().unwrap().1.active.as_mut().unwrap().deadline=Instant::now();assert!(!gate.allowed());
    let permit=Permit{metadata_root:None,dev:false,until:Arc::new(Mutex::new(None)),reconnect:Arc::new(std::sync::atomic::AtomicBool::new(false))};assert!(!permit.allowed());
    permit.observe(Some(&json!({"v":1,"ok":true,"allowed":true,"overlayEnabled":true,"channel":"CBTTEST","release":"4.10.1001.1","accountId":"fixture","leaseRemainingMs":40000})));assert!(permit.allowed());assert!(permit.until.lock().unwrap().as_ref().unwrap().deadline<=Instant::now()+POLL_TTL);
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
    assert!(!development_lane(false,false));assert!(!development_lane(true,false));
    assert!(development_lane(false,true));assert!(!development_lane(true,true));
 }
 #[test]fn recording_ticket_requires_signed_lease_matching_job_peer_and_consumes_once(){
    let signer=Fixture::new();let owner=fixture_peer();let id=id();let now=Instant::now();
    let mut state=pending(&owner,&id,now);
    let mut controller=owner.clone();controller.created+=1;
    let mut worker=owner.clone();worker.created+=2;
    let issue=json!({"v":1,"command":"build.capture_authorize","jobId":"job-1"});
    assert!(capture_ticket(&mut state,true,&controller,true,&issue,now).is_none());
    let proof=signer.sign(&payload(&id));
    assert!(accept_proof(&mut state,&owner,&id,&proof,now,100,|p,s|verify_key(&signer.xy,p,s)));
    assert!(capture_ticket(&mut state,false,&controller,true,&issue,now).is_none());
    assert!(capture_ticket(&mut state,true,&worker,false,&issue,now).is_none());
    let mut wrong=controller.clone();wrong.session+=1;
    assert!(capture_ticket(&mut state,true,&wrong,true,&issue,now).is_none());
    let issued=capture_ticket(&mut state,true,&controller,true,&issue,now).unwrap();
    let ticket=issued["ticket"].as_str().unwrap();
    assert!(capture_ticket(&mut state,true,&controller,true,&issue,now).is_none());
    let consume=json!({"v":1,"command":"build.capture_consume","jobId":"job-1","ticket":ticket});
    assert!(capture_ticket(&mut state,true,&controller,true,&consume,now).is_none());
    assert!(capture_ticket(&mut state,true,&worker,false,&consume,now).is_some());
    assert!(capture_ticket(&mut state,true,&worker,false,&consume,now).is_none());
    let issued=capture_ticket(&mut state,true,&controller,true,&issue,now).unwrap();
    let wrong_job=json!({"v":1,"command":"build.capture_consume","jobId":"other","ticket":issued["ticket"]});
    assert!(capture_ticket(&mut state,true,&worker,false,&wrong_job,now).is_none());
    let issued=capture_ticket(&mut state,true,&controller,true,&issue,now).unwrap();
    let old=json!({"v":1,"command":"build.capture_consume","jobId":"job-1","ticket":issued["ticket"]});
    assert!(capture_ticket(&mut state,true,&worker,false,&old,now+Duration::from_secs(11)).is_none());
    let issued=capture_ticket(&mut state,true,&controller,true,&issue,now).unwrap();
    let rotate=json!({"v":1,"command":"build.capture_consume","jobId":"job-1","ticket":issued["ticket"]});
    state.active.as_mut().unwrap().grant_id="different".into();
    assert!(capture_ticket(&mut state,true,&worker,false,&rotate,now).is_none());
    let mut renewed=pending(&owner,&id,now);let valid=signer.sign(&payload(&id));
    assert!(accept_proof(&mut renewed,&owner,&id,&valid,now,100,|p,s|verify_key(&signer.xy,p,s)));
    assert!(capture_ticket(&mut renewed,true,&controller,true,&issue,now).is_some());
    renewed.pending=pending(&owner,&id,now).pending;
    assert!(!accept_proof(&mut renewed,&owner,&id,&json!({"payload":"bad","signature":"bad"}),now,100,|p,s|verify_key(&signer.xy,p,s)));
    assert!(renewed.capture.is_none());
    let mut disabled=pending(&owner,&id,now);let valid=signer.sign(&payload(&id));
    assert!(accept_proof(&mut disabled,&owner,&id,&valid,now,100,|p,s|verify_key(&signer.xy,p,s)));
    let issued=capture_ticket(&mut disabled,true,&controller,true,&issue,now).unwrap();
    disabled.pending=pending(&owner,&id,now).pending;
    let mut revoked=payload(&id);revoked["overlayEnabled"]=json!(false);let revoked_proof=signer.sign(&revoked);
    assert!(!accept_proof(&mut disabled,&owner,&id,&revoked_proof,now,100,|p,s|verify_key(&signer.xy,p,s)));
    assert!(disabled.active.is_none());assert!(disabled.capture.is_none());
    let denied=json!({"v":1,"command":"build.capture_consume","jobId":"job-1","ticket":issued["ticket"]});
    assert!(capture_ticket(&mut disabled,true,&worker,false,&denied,now).is_none());
    state.active=None;assert!(capture_ticket(&mut state,true,&controller,true,&issue,now).is_none());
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
#[cfg(test)]mod runtime_overlay_contract_tests{
 use super::*;
 #[test]fn signed_overlay_gate_status_requires_same_account_and_exact_channel(){
  let p=Permit{metadata_root:None,dev:false,until:Arc::new(Mutex::new(None)),reconnect:Arc::new(std::sync::atomic::AtomicBool::new(false))};
  let mut status=json!({"v":1,"ok":true,"allowed":true,"overlayEnabled":true,"channel":"CBTTEST","release":"4.10.1001.1","accountId":"fixture","leaseRemainingMs":45000});
  p.observe(Some(&status));assert!(p.allowed());assert_eq!(p.runtime_status(Some("fixture")),json!({"buildAuthorized":true,"channel":"CBTTEST","release":"4.10.1001.1"}));assert_eq!(p.runtime_status(None)["buildAuthorized"],false);assert_eq!(p.runtime_status(Some("other"))["buildAuthorized"],false);
  status["overlayEnabled"]=json!(false);p.observe(Some(&status));assert!(!p.allowed());status.as_object_mut().unwrap().remove("overlayEnabled");p.observe(Some(&status));assert!(!p.allowed());
  status["overlayEnabled"]=json!(true);status["channel"]=json!("GLOBAL");p.observe(Some(&status));assert!(!p.allowed());
  status["channel"]=json!("CBT1");p.observe(Some(&status));assert!(p.allowed());
  p.until.lock().unwrap().as_mut().unwrap().deadline=Instant::now();assert!(!p.allowed());assert_eq!(p.runtime_status(Some("fixture"))["buildAuthorized"],false);
 }
}
