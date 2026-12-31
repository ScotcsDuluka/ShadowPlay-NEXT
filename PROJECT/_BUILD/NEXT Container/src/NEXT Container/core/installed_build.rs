use super::*;
use std::os::windows::{fs::OpenOptionsExt,io::AsRawHandle};
use std::collections::{BTreeMap,BTreeSet};
const DOMAIN:&[u8]=b"ShadowPlay-NEXT-Release-v1\0";
const ENTROPY:&[u8]=b"ShadowPlay-NEXT-Installed-Build-v1";
const SERVICE_SID:&str="S-1-5-80-261054792-1455021736-3813899383-2221758279-484994598";
const MAX_ENVELOPE:u64=64*1024;
const DESCRIPTOR_PIN:Option<&str>=option_env!("NEXT_RELEASE_DESCRIPTOR_PUBLIC_KEY_XY");
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) enum Identity{Absent,Unknown,Error,Global{version:String,sha256:String},Build(BuildId)}
impl Identity{
 pub(super) fn dto(&self)->Value{match self{
 Self::Absent=>json!({"state":"absent","channel":null,"release":null}),
 Self::Error=>json!({"state":"error","channel":null,"release":null}),
 Self::Unknown=>json!({"state":"unknown","channel":null,"release":null}),
 Self::Global{version,..}=>json!({"state":"global","channel":"GLOBAL","release":version}),
 Self::Build(id)=>json!({"state":"valid","channel":id.channel,"release":id.release})
 }}
}
fn digest(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
pub(super) fn manifest_hash(v:&Value)->Option<String>{Some(digest(&serde_json::to_vec(v.get("manifest")?).ok()?))}
fn strict_fields(v:&Value,keys:&[&str])->bool{v.as_object().is_some_and(|o|o.len()==keys.len()&&keys.iter().all(|k|o.contains_key(*k)))}
fn decode(s:&str,max:usize)->Option<Vec<u8>>{if s.len()>max*2{return None}let b=URL_SAFE_NO_PAD.decode(s).ok()?;(b.len()<=max&&URL_SAFE_NO_PAD.encode(&b)==s).then_some(b)}
pub(super) fn validate_descriptor(raw:&[u8],sig:&[u8],key:&str,base:&Value,build:Option<&Value>)->Option<Identity>{
 if raw.len()>4096||sig.len()!=64{return None}
 let mut signed=DOMAIN.to_vec();signed.extend_from_slice(raw);if !verify_key(key,&signed,sig){return None}
 let d:Value=serde_json::from_slice(raw).ok()?;if serde_json::to_vec(&d).ok()?.as_slice()!=raw{return None}
 if !strict_fields(&d,&["schema","product","kind","channel","version","package_sha256","manifest_sha256","base_sha256","base_manifest_sha256","runtime_sha256"])
   ||d["schema"]!=1||d["product"]!="ShadowPlay NEXT"||!version(field(&d,"version")?)||!hex(field(&d,"package_sha256")?,64)
   ||!hex(field(&d,"manifest_sha256")?,64)||!hex(field(&d,"runtime_sha256")?,64)
   ||base["schema"]!=1||base["channel"]!="GLOBAL"||base["manifest"]["product"]!="ShadowPlay NEXT"
   ||!version(field(&base["manifest"],"release")?)||!hex(field(base,"archive_sha256")?,64)
   ||field(&d,"runtime_sha256")?!=runtime_fingerprint(base)? {return None}
 match field(&d,"kind")?{
  "global" if build.is_none()&&d["channel"]=="GLOBAL"&&d["base_sha256"].is_null()&&d["base_manifest_sha256"].is_null()
    &&d["version"]==base["manifest"]["release"]&&d["package_sha256"]==base["archive_sha256"]&&field(&d,"manifest_sha256")?==manifest_hash(base)?=>
      Some(Identity::Global{version:field(&d,"version")?.into(),sha256:field(&d,"package_sha256")?.into()}),
  "build"=>{
    let b=build?;let id=receipt_id(base,b)?;
    if d["channel"]!=id.channel||d["version"]!=id.release||d["package_sha256"]!=id.sha256
       ||d["base_sha256"]!=base["archive_sha256"]||field(&d,"base_manifest_sha256")?!=manifest_hash(base)?
       ||field(&d,"manifest_sha256")?!=manifest_hash(b)? {return None}
    Some(Identity::Build(id))
  },_=>None
 }
}
#[repr(C)]struct Blob{size:u32,data:*mut u8}
#[link(name="crypt32")]extern "system"{fn CryptUnprotectData(input:*const Blob,description:*mut *mut u16,entropy:*const Blob,reserved:H,prompt:H,flags:u32,output:*mut Blob)->i32;}
fn unseal(bytes:&[u8])->io::Result<Vec<u8>>{unsafe{
 let input=Blob{size:bytes.len()as u32,data:bytes.as_ptr()as *mut u8};let entropy=Blob{size:ENTROPY.len()as u32,data:ENTROPY.as_ptr()as *mut u8};
 let mut output=Blob{size:0,data:ptr::null_mut()};if CryptUnprotectData(&input,ptr::null_mut(),&entropy,ptr::null_mut(),ptr::null_mut(),1,&mut output)==0{return Err(err("identity DPAPI unavailable"))}
 let _out=Local(output.data.cast());if output.data.is_null()||output.size as u64>MAX_ENVELOPE{return Err(err("identity size"))}
 Ok(std::slice::from_raw_parts(output.data,output.size as usize).to_vec())
}}
#[link(name="advapi32")]extern "system"{
 fn GetSecurityInfo(handle:H,kind:u32,info:u32,owner:*mut H,group:*mut H,dacl:*mut H,sacl:*mut H,descriptor:*mut H)->u32;
 fn GetSecurityDescriptorControl(descriptor:H,control:*mut u16,revision:*mut u32)->i32;
}
fn strict_acl(f:&fs::File)->io::Result<()> { strict_acl_reader(f,SERVICE_SID) }
fn strict_acl_reader(f:&fs::File,reader:&str)->io::Result<()> {unsafe{
 let(mut owner,mut acl,mut desc)=(ptr::null_mut(),ptr::null_mut(),ptr::null_mut());
 let rc=GetSecurityInfo(f.as_raw_handle().cast(),1,5,&mut owner,ptr::null_mut(),&mut acl,ptr::null_mut(),&mut desc);
 if rc!=0{return Err(err("identity ACL unavailable"))}let _desc=Local(desc);
 let mut flags=0u16;let mut revision=0u32;
 if !matches!(sid_string(owner)?.as_str(),"S-1-5-18"|"S-1-5-32-544")||acl.is_null()||GetSecurityDescriptorControl(desc,&mut flags,&mut revision)==0||flags&0x1000==0{return Err(err("identity ACL unprotected"))}
 let mut info=[0u32;3];if GetAclInformation(acl,info.as_mut_ptr().cast(),12,2)==0||info[0]!=3{return Err(err("identity ACL not exact"))}
 let mut seen=BTreeSet::new();for i in 0..info[0]{
  let mut ace:H=ptr::null_mut();if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(err("identity ACE unavailable"))}
  let a=ace.cast::<u8>();let size=u16::from_le_bytes([*a.add(2),*a.add(3)])as usize;
  if *a!=0||*a.add(1)!=0||size<16{return Err(err("identity ACE invalid"))}
  let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);let sid=sid_string(a.add(8).cast())?;
  let expected=match sid.as_str(){"S-1-5-18"|"S-1-5-32-544"=>0x1f01ff,x if x==reader=>0x120089,_=>return Err(err("identity ACE unauthorized"))};
  if mask!=expected||!seen.insert(sid){return Err(err("identity ACE unexpected"))}
 }
 Ok(())
}}
pub(super) fn envelope(root:&Path,raw:&[u8])->Option<(Vec<u8>,Vec<u8>)>{
 let v:Value=serde_json::from_slice(raw).ok()?;
 if !strict_fields(&v,&["schema","descriptor_b64","signature_b64","root","install_id"])||v["schema"]!=1||!hex(field(&v,"install_id")?,32)
 ||!field(&v,"root")?.eq_ignore_ascii_case(root.to_str()?){return None}
 let d=decode(field(&v,"descriptor_b64")?,4096)?;let s=decode(field(&v,"signature_b64")?,64)?;if s.len()!=64{return None}Some((d,s))
}
fn read_nofollow(path:&Path,cap:u64,strict:bool)->io::Result<Vec<u8>>{
 let f=fs::OpenOptions::new().read(true).share_mode(1).custom_flags(0x00200000).open(path)?;
 let m=f.metadata()?;if !m.is_file()||m.file_attributes()&0x400!=0||m.len()>cap{return Err(err("identity file invalid"))}
 if strict{strict_acl(&f)?}else{protected(path)?}
 let mut data=vec![];f.take(cap+1).read_to_end(&mut data)?;if data.len()as u64>cap{return Err(err("identity file too large"))}Ok(data)
}
fn manifest_entries(v:&Value)->Option<BTreeMap<String,(String,u64,String)>>{
 let mut result=BTreeMap::new();for e in v["manifest"]["entries"].as_array()?{
  let p=field(e,"path")?;let h=field(e,"sha256")?;let size=e["size"].as_u64()?;
  if !manifest_path_safe(p)||!hex(h,64)||result.insert(p.to_lowercase(),(p.to_owned(),size,h.to_owned())).is_some(){return None}
 }if result.is_empty(){return None}Some(result)
}
fn safe_roots(root:&Path)->io::Result<PathBuf>{
 let expected=product_root()?;
 if !root.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy())||std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("identity root not installed"))}
 for p in root.ancestors(){if fs::symlink_metadata(p)?.file_attributes()&0x400!=0{return Err(err("identity root link"))}}
 for p in [expected.parent().unwrap().parent().unwrap(),expected.parent().unwrap(),root]{protected(p)?}
 fs::canonicalize(root)
}
fn verify_content(f:&mut impl Read,sha:&str)->io::Result<()>{let mut hash=Sha256::new();let mut buf=[0u8;65536];loop{let n=f.read(&mut buf)?;if n==0{break}hash.update(&buf[..n]);}if format!("{:x}",hash.finalize())!=sha{return Err(err("identity file digest mismatch"))}Ok(())}
fn audit_files(root:&Path,base:&Value,build:Option<&Value>)->io::Result<()>{
 let mut all=manifest_entries(base).ok_or_else(||err("identity base manifest invalid"))?;
 if let Some(b)=build{for (key,value) in manifest_entries(b).ok_or_else(||err("identity build manifest invalid"))?{if all.insert(key,value).is_some(){return Err(err("identity scope collision"))}}}
 let mut dirs=BTreeSet::new();
 for (_, (rel,size,sha)) in all{
  let p=root.join(rel);for d in p.parent().unwrap().ancestors().take_while(|d|*d!=root){if dirs.insert(d.to_owned()){if fs::symlink_metadata(d)?.file_attributes()&0x400!=0{return Err(err("identity file parent link"))}protected(d)?}}
  let mut f=fs::OpenOptions::new().read(true).share_mode(1).custom_flags(0x00200000).open(&p)?;
  let m=f.metadata()?;if !m.is_file()||m.file_attributes()&0x400!=0||m.len()!=size{return Err(err("identity file mismatch"))}protected(&p)?;
  verify_content(&mut f,&sha)?;
 }
 Ok(())
}
fn inspect_inner(root:&Path,key:&str)->io::Result<(Identity,Vec<PathBuf>)>{
 let canonical=safe_roots(root)?;let path=root.join("_Build");
 let sealed=match read_nofollow(&path,MAX_ENVELOPE,true){Ok(b)=>b,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok((Identity::Absent,vec![])),Err(e)=>return Err(e)};
 let (raw,sig)=envelope(&canonical,&unseal(&sealed)?).ok_or_else(||err("identity envelope invalid"))?;
 let owner=read_nofollow(&root.join(".next-setup-owner"),256,false)?;
 if owner.as_slice()!=b"Duluka Studios ShadowPlay NEXT Setup v1"{return Err(err("identity owner missing"))}
 let base:Value=serde_json::from_slice(&read_nofollow(&root.join(".next-image-install.json"),MAX_RECEIPT,false)?).map_err(|_|err("identity base receipt invalid"))?;
 let build=match read_nofollow(&root.join(".next-build-install.json"),MAX_RECEIPT,false){Ok(b)=>Some(serde_json::from_slice::<Value>(&b).map_err(|_|err("identity build receipt invalid"))?),Err(e)if e.kind()==io::ErrorKind::NotFound=>None,Err(e)=>return Err(e)};
 let identity=validate_descriptor(&raw,&sig,key,&base,build.as_ref()).ok_or_else(||err("identity signature or manifest mismatch"))?;
 audit_files(root,&base,build.as_ref())?; let mut paths=vec![root.join("_Build"),root.join(".next-setup-owner"),root.join(".next-image-install.json"),root.join(".next-build-install.json")]; for (_, (rel,_,_)) in manifest_entries(&base).ok_or_else(||err("base entries"))?.into_iter().chain(build.as_ref().and_then(manifest_entries).unwrap_or_default()){paths.push(root.join(rel));} Ok((identity,paths))
}
// // // First/full audits run away from SCM startup and IPC loops. Until a protected
// identity is completely audited, it is unknown and cannot obtain a lease.
// Metadata change invalidates the cached result immediately on the next bounded
// poll; ordinary users cannot alter protected files. Admin-proofing is not claimed.
#[derive(Clone,PartialEq,Eq)]struct Stamp{size:u64,write:u64,attributes:u32}
fn stamp(p:&Path)->Option<Stamp>{let m=fs::symlink_metadata(p).ok()?;if m.file_attributes()&0x400!=0{return None}Some(Stamp{size:m.len(),write:m.last_write_time(),attributes:m.file_attributes()})}
struct Cached{identity:Identity,stamps:Vec<(PathBuf,Option<Stamp>)>,checked:Instant}
enum CacheEntry{Pending(u64),Ready(Cached)}
static GENERATION:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
static CACHE:std::sync::OnceLock<Mutex<BTreeMap<PathBuf,CacheEntry>>>=std::sync::OnceLock::new();
fn cache()->&'static Mutex<BTreeMap<PathBuf,CacheEntry>>{CACHE.get_or_init(||Mutex::new(BTreeMap::new()))}
fn schedule(root:PathBuf,key:&'static str,generation:u64){
 let fallback=root.clone();
 if std::thread::Builder::new().name("next-build-identity-audit".into()).spawn(move||{
    let fixed=["_Build",".next-setup-owner",".next-image-install.json",".next-build-install.json"];
    let before=fixed.map(|p|stamp(&root.join(p)));
    let result=inspect_inner(&root,key).ok().and_then(|(identity,paths)|{
       if fixed.map(|p|stamp(&root.join(p)))!=before{return None}
       let mut stamps=vec![];
       for p in paths{let s=stamp(&p);if s.is_none()&&!(matches!(&identity,Identity::Global{..})&&p==root.join(".next-build-install.json")){return None}stamps.push((p,s));}
       Some(Cached{identity,stamps,checked:Instant::now()})
    }).unwrap_or(Cached{identity:Identity::Unknown,stamps:vec![],checked:Instant::now()});
    if let Ok(mut c)=cache().lock(){if matches!(c.get(&root),Some(CacheEntry::Pending(g)) if *g==generation){c.insert(root,CacheEntry::Ready(result));}}
 }).is_err(){if let Ok(mut c)=cache().lock(){c.remove(&fallback);}}
}
fn missing_identity(root:&Path)->Identity{
 if fs::symlink_metadata(root).is_ok_and(|m|m.file_attributes()&0x400!=0){return Identity::Unknown}
 for rel in [".next-build-install.json","Load Broker","NEXT Adapter","NEXT Capture","NEXT Graphics","Overlay On-Screen Control"]{
    match fs::symlink_metadata(root.join(rel)){Ok(_)=>return Identity::Unknown,Err(e)if e.kind()==io::ErrorKind::NotFound=>{},Err(_)=>return Identity::Unknown}
 }
 let module=root.join("NEXT Container");match fs::symlink_metadata(&module){
  Ok(m)if m.is_dir()&&m.file_attributes()&0x400==0=>match fs::symlink_metadata(module.join("NEXT SPHelper.exe")){Ok(_)=>Identity::Unknown,Err(e)if e.kind()==io::ErrorKind::NotFound=>Identity::Absent,Err(_)=>Identity::Unknown},
  Err(e)if e.kind()==io::ErrorKind::NotFound=>Identity::Absent,_=>Identity::Unknown
 }
}

// The owner-approved new format is identity-only, not an immutable payload audit.
// The archived package digest is a signed release ID used by the server, not a
// claim that mutable local files still match that archive. Legacy _Build remains
// on its old verifier until an authorized installer migrates it.
const RO_BUILD:&str="ro.build";
const GLOBAL_PROOF:&str="_BuildGlobalProof";
pub(super) const UNINSTALLER_NAME:&str="NEXT Uninstall.exe";
const UNINSTALLER_PIN:Option<&str>=option_env!("NEXT_UNINSTALL_EXE_SHA256");
fn global_proof(bytes:&[u8],key:&str,base:&Value)->bool{
 if bytes.len() as u64>MAX_ENVELOPE{return false}
 let Some(v)=serde_json::from_slice::<Value>(bytes).ok() else{return false};
 // Canonical envelope rejects duplicate fields, alternate spellings and trailing bytes.
 if !strict_fields(&v,&["schema","descriptor_b64","signature_b64"])||v["schema"]!=1||serde_json::to_vec(&v).ok().as_deref()!=Some(bytes){return false}
 let Some(raw)=field(&v,"descriptor_b64").and_then(|s|decode(s,4096)) else{return false};
 let Some(sig)=field(&v,"signature_b64").and_then(|s|decode(s,64)) else{return false};
 matches!(validate_descriptor(&raw,&sig,key,base,None),Some(Identity::Global{..}))
}
fn uninstall_dto(identity:Identity,manifest_peer:bool,proof:bool)->Value{
 let full=manifest_peer&&matches!(&identity,Identity::Global{..}|Identity::Build(_));
 let build=full&&proof&&matches!(&identity,Identity::Build(_));
 let mut v=identity.dto();v["canRemoveBuild"]=json!(build);v["canRemoveFull"]=json!(full);v
}
/// Protected sibling (outside the removable Product tree). The exact final
/// Uninstaller image is pinned into the Container binary; default unset denies.
pub(super) fn uninstaller_path(root:&Path)->Option<PathBuf>{
 safe_roots(root).ok()?;
 let pin=UNINSTALLER_PIN.filter(|s|hex(s,64))?;
 let path=root.parent()?.join(UNINSTALLER_NAME);
 let mut f=fs::OpenOptions::new().read(true).share_mode(1).custom_flags(0x00200000).open(&path).ok()?;
 let m=f.metadata().ok()?;
 if !m.is_file()||m.file_attributes()&0x400!=0||m.len()==0||m.len()>128*1024*1024{return None}
 protected(&path).ok()?;verify_content(&mut f,pin).ok()?;Some(path)
}
/// Read-only capability, not an authorization ticket. Mutable operations must
/// independently revalidate under elevated transaction ownership. No account
/// or lease state is read: a revoked/signed-out person can remove their product.
pub(super) fn uninstall_status(root:&Path)->Value{
 let current=inspect(root);let denied=||uninstall_dto(Identity::Unknown,false,false);
 if !matches!(&current,Identity::Global{..}|Identity::Build(_)){return uninstall_dto(current,false,false)}
 let Some(key)=DESCRIPTOR_PIN.filter(|k|hex(k,128))else{return denied()};
 let check=(||->io::Result<(bool,bool)>{
  let canonical=safe_roots(root)?;
  let sealed=read_nofollow(&root.join(RO_BUILD),MAX_ENVELOPE,true)?;
  let (raw,sig)=envelope(&canonical,&unseal(&sealed)?).ok_or_else(||err("identity envelope invalid"))?;
  let base:Value=serde_json::from_slice(&read_nofollow(&root.join(".next-image-install.json"),MAX_RECEIPT,false)?).map_err(io::Error::other)?;
  let build=match read_nofollow(&root.join(".next-build-install.json"),MAX_RECEIPT,false){Ok(b)=>Some(serde_json::from_slice::<Value>(&b).map_err(io::Error::other)?),Err(e)if e.kind()==io::ErrorKind::NotFound=>None,Err(e)=>return Err(e)};
  // Current Build signature binds this same base archive, base manifest and
  // runtime fingerprint. Independently signing a different Global is insufficient.
  if validate_descriptor(&raw,&sig,key,&base,build.as_ref()).as_ref()!=Some(&current){return Err(err("identity changed"))}
  audit_files(root,&base,build.as_ref())?;
  let peer=uninstaller_path(root).is_some();
  let proof=matches!(&current,Identity::Build(_))&&read_nofollow(&root.join(GLOBAL_PROOF),MAX_ENVELOPE,true).ok().is_some_and(|b|global_proof(&b,key,&base));
  Ok((peer,proof))
 })();
 match check{Ok((peer,proof))=>uninstall_dto(current,peer,proof),Err(_)=>denied()}
}
// // // 
pub(super) fn validate_ro_descriptor(raw:&[u8],sig:&[u8],key:&str)->Option<Identity>{
 if raw.len()>4096||sig.len()!=64{return None}
 let mut signed=DOMAIN.to_vec();signed.extend_from_slice(raw);
 if !verify_key(key,&signed,sig){return None}
 let d:Value=serde_json::from_slice(raw).ok()?;
 if serde_json::to_vec(&d).ok()?.as_slice()!=raw||
 !strict_fields(&d,&["schema","product","kind","channel","version","package_sha256","manifest_sha256","base_sha256","base_manifest_sha256","runtime_sha256"])||
 d["schema"]!=1||d["product"]!="ShadowPlay NEXT"||!version(field(&d,"version")?)||
 !["package_sha256","manifest_sha256","runtime_sha256"].iter().all(|k|field(&d,k).is_some_and(|h|hex(h,64))){return None}
 let release=field(&d,"version")?.to_owned();
 let sha256=field(&d,"package_sha256")?.to_owned();
 match field(&d,"kind")?{
  "global" if d["channel"]=="GLOBAL"&&d["base_sha256"].is_null()&&d["base_manifest_sha256"].is_null()=>Some(Identity::Global{version:release,sha256}),
  "build" if matches!(field(&d,"channel")?,"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT")&&
   ["base_sha256","base_manifest_sha256"].iter().all(|k|field(&d,k).is_some_and(|h|hex(h,64)))=>
   Some(Identity::Build(BuildId{channel:field(&d,"channel")?.to_owned(),release,sha256})),
  _=>None
 }
}
fn read_ro(path:&Path)->io::Result<Vec<u8>>{
 let f=fs::OpenOptions::new().read(true).share_mode(1).custom_flags(0x00200000).open(path)?;
 let m=f.metadata()?;
 if !m.is_file()||m.file_attributes()&0x400!=0||m.len()>MAX_ENVELOPE{return Err(err("ro.build file invalid"))}
 // LocalService is read-only for the present SCM configuration. A dedicated
 // service SID works too when provisioned. Admin/System own the file.
 if strict_acl_reader(&f,SERVICE_SID).is_err(){strict_acl_reader(&f,"S-1-5-19")?}
 let mut data=vec![];f.take(MAX_ENVELOPE+1).read_to_end(&mut data)?;
 if data.len() as u64>MAX_ENVELOPE{return Err(err("ro.build too large"))}Ok(data)
}
fn ro_root(root:&Path)->io::Result<PathBuf>{
 if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("untrusted validation override"))}
 if !root.is_absolute()||root.to_string_lossy().starts_with(r"\\"){return Err(err("local root required"))}
 for p in root.ancestors(){if fs::symlink_metadata(p)?.file_attributes()&0x400!=0{return Err(err("ro.build root link"))}}
 fs::canonicalize(root)
}

pub(super) fn ro_install_id(root:&Path)->Option<String>{
 let canonical=ro_root(root).ok()?;
 let sealed=read_ro(&root.join(RO_BUILD)).ok()?;
 let raw=unseal(&sealed).ok()?;
 envelope(&canonical,&raw)?;
 let v:Value=serde_json::from_slice(&raw).ok()?;
 let install=field(&v,"install_id")?.to_owned();
 hex(&install,32).then_some(install)
}
fn inspect_ro(root:&Path,key:&str)->Identity{
 (||->io::Result<Identity>{
  let canonical=ro_root(root)?;
  let sealed=read_ro(&root.join(RO_BUILD))?;
  let (raw,sig)=envelope(&canonical,&unseal(&sealed)?).ok_or_else(||err("ro.build envelope mismatch"))?;
  validate_ro_descriptor(&raw,&sig,key).ok_or_else(||err("ro.build signature mismatch"))
  })().unwrap_or_else(|e|{let _=fs::write(r"C:\ProgramData\ShadowPlay NEXT DEV\Logs\ro-file-diagnostic.log",format!("ro.build inspect: {e}"));Identity::Error})
}

pub(super) fn inspect(root:&Path)->Identity{
 // Never fall back to older identity if a new file is present but invalid.
 match fs::symlink_metadata(root.join(RO_BUILD)){
  Ok(_)=>return DESCRIPTOR_PIN.filter(|k|hex(k,128)).map_or(Identity::Error,|k|inspect_ro(root,k)),
  Err(e) if e.kind()==io::ErrorKind::NotFound=>{},
  Err(_)=>return Identity::Error,
 }

 let p=root.join("_Build");
 match fs::symlink_metadata(&p){Err(e)if e.kind()==io::ErrorKind::NotFound=>{if let Ok(mut c)=cache().lock(){c.remove(root);}return missing_identity(root)},Err(_)=>return Identity::Unknown,_=>{}}
 let Some(key)=DESCRIPTOR_PIN.filter(|k|hex(k,128))else{return Identity::Unknown};
 let Ok(mut entries)=cache().lock()else{return Identity::Unknown};
 if let Some(CacheEntry::Pending(_))=entries.get(root){return Identity::Unknown}
 if let Some(CacheEntry::Ready(c))=entries.get(root){if c.checked.elapsed()<Duration::from_secs(1){return c.identity.clone()}}
 if let Some(CacheEntry::Ready(c))=entries.get_mut(root){
  if c.identity!=Identity::Unknown&&safe_roots(root).is_ok()&&read_nofollow(&p,MAX_ENVELOPE,true).is_ok()&&c.stamps.iter().all(|(p,s)|stamp(p)==*s){c.checked=Instant::now();return c.identity.clone()}
 }
 let generation=GENERATION.fetch_add(1,std::sync::atomic::Ordering::Relaxed);entries.insert(root.to_owned(),CacheEntry::Pending(generation));drop(entries);schedule(root.to_owned(),key,generation);Identity::Unknown
}
#[cfg(test)]mod tests{
 use super::*;
 #[link(name="crypt32")]extern "system"{fn CryptProtectData(input:*const Blob,description:*const u16,entropy:*const Blob,reserved:H,prompt:H,flags:u32,output:*mut Blob)->i32;}
 #[test]fn integrity_and_sanitized_status_no_legacy_fallback(){
   assert!(verify_content(&mut &b"valid bytes"[..],&digest(b"valid bytes")).is_ok());assert!(manifest_path_safe("Overlay On-Screen Control/OSC/docs/[ไทย] UI.md"));assert!(scoped_entry(&json!({"path":"Overlay On-Screen Control/OSC/docs/[ไทย] UI.md","size":1,"sha256":"c".repeat(64)})));assert!(!manifest_path_safe("Overlay On-Screen Control/AUX.txt"));assert!(!manifest_path_safe("Runtime/../escape"));
   assert!(verify_content(&mut &b"wrong bytes"[..],&digest(b"valid bytes")).is_err());
   let dto=Identity::Build(BuildId{channel:"CBTTEST".into(),release:"4.10.1001.1".into(),sha256:"a".repeat(64)}).dto();
   assert_eq!(dto,json!({"state":"valid","channel":"CBTTEST","release":"4.10.1001.1"}));assert!(dto.get("packageSha256").is_none());
   let dir=std::env::temp_dir().join(format!("next-identity-legacy-{}",std::process::id()));fs::create_dir(&dir).unwrap();
   assert_eq!(inspect(&dir),Identity::Absent);fs::create_dir(dir.join("NEXT Adapter")).unwrap();assert_eq!(inspect(&dir),Identity::Unknown);fs::remove_dir(dir.join("NEXT Adapter")).unwrap();fs::write(dir.join(".next-build-install.json"),b"fixture legacy").unwrap();assert_eq!(inspect(&dir),Identity::Unknown);
   fs::write(dir.join("_Build"),b"untrusted").unwrap();assert_eq!(inspect(&dir),Identity::Unknown);
   let _=fs::remove_file(dir.join(".next-build-install.json"));let _=fs::remove_file(dir.join("_Build"));let _=fs::remove_dir(dir);
 }
 #[test]fn machine_dpapi_round_trip_tamper_and_untrusted_acl(){
  let data=b"fixture only";let sealed=unsafe{
    let input=Blob{size:data.len()as u32,data:data.as_ptr()as *mut u8};let entropy=Blob{size:ENTROPY.len()as u32,data:ENTROPY.as_ptr()as *mut u8};
    let mut output=Blob{size:0,data:ptr::null_mut()};assert_ne!(CryptProtectData(&input,ptr::null(),&entropy,ptr::null_mut(),ptr::null_mut(),5,&mut output),0);
    let _out=Local(output.data.cast());std::slice::from_raw_parts(output.data,output.size as usize).to_vec()
  };
  assert_eq!(unseal(&sealed).unwrap(),data);let mut tamper=sealed.clone();let n=tamper.len()/2;tamper[n]^=1;assert!(unseal(&tamper).is_err());
  let p=std::env::temp_dir().join(format!("next-identity-fixture-{}.bin",std::process::id()));
  let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&p).unwrap();use std::io::Write;file.write_all(&sealed).unwrap();drop(file);
  // Default user-owned temp ACL must never be accepted as a product receipt.
  assert!(read_nofollow(&p,MAX_ENVELOPE,true).is_err());let _=fs::remove_file(p);
 }
}
#[cfg(test)]#[test]#[ignore="Explicit public-only Setup archive fixture"]
fn setup_archive_interop(){
 let p=PathBuf::from(std::env::var_os("NEXT_IDENTITY_FIXTURE_DIR").expect("public-only fixture path"));assert!(p.is_absolute());
 let key=fs::read_to_string(p.join("public.xy")).unwrap();let base:Value=serde_json::from_slice(&fs::read(p.join("base.json")).unwrap()).unwrap();let build:Value=serde_json::from_slice(&fs::read(p.join("build.json")).unwrap()).unwrap();
 let raw=fs::read(p.join("descriptor.json")).unwrap();let sig=URL_SAFE_NO_PAD.decode(fs::read_to_string(p.join("signature.b64")).unwrap().trim()).unwrap();
 assert!(matches!(validate_descriptor(&raw,&sig,key.trim(),&base,Some(&build)),Some(Identity::Build(_))));
 assert!(manifest_entries(&base).is_some());assert!(manifest_entries(&build).is_some());
 let mut tampered=build.clone();tampered["manifest"]["entries"][0]["size"]=json!(0);assert!(validate_descriptor(&raw,&sig,key.trim(),&base,Some(&tampered)).is_none());
}
#[cfg(test)]
#[test]
#[ignore="Explicit elevated read-only verification of owner DEV ro.build"]
fn actual_dev_ro_build(){
 let root=Path::new(r"C:\ShadowPlay-NEXT\Build-DEV");
 let id=inspect(root);
 assert!(matches!(&id,Identity::Build(i) if i.channel=="CBTTEST"&&i.release=="4.10.1001.1"));
 println!("actual DEV ro.build validates: CBTTEST 4.10.1001.1");
}
