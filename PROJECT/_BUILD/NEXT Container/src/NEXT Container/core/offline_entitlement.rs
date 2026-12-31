use super::*;
use std::io::Write;
const MAX_AGE:u64=30*86400;
const DOMAIN:&[u8]=b"ShadowPlay-NEXT-Offline-v1\0";
const ENTROPY:&[u8]=b"ShadowPlay-NEXT-Offline-Cache-v1";
#[derive(Clone,Debug)]
pub(super) struct Verdict{pub account:String,pub grant:String,pub issued:u64,pub expires:u64}
pub(super) fn verify(proof:&Value,key:&str,id:&BuildId,install:&str,account:&str,now:u64,last_seen:u64,nonce:Option<&str>)->Option<Verdict>{
 if proof.as_object()?.len()!=2||!hex(install,32)||!opaque(account)||now<last_seen.saturating_sub(2){return None}
 let p=field(proof,"payload")?;let s=field(proof,"signature")?;
 if p.len()>4096||s.len()!=86{return None}
 let raw=URL_SAFE_NO_PAD.decode(p).ok()?;let sig=URL_SAFE_NO_PAD.decode(s).ok()?;
 if URL_SAFE_NO_PAD.encode(&raw)!=p||sig.len()!=64{return None}
 let mut signed=DOMAIN.to_vec();signed.extend_from_slice(&raw);
 if !verify_key(key,&signed,&sig){return None}
 let v:Value=serde_json::from_slice(&raw).ok()?;
 if v.as_object()?.len()!=13||v["version"]!=1||v["purpose"]!="offline_entitlement"||v["audience"]!="ShadowPlay NEXT Container"||v["overlayEnabled"]!=true||v["channel"]!=id.channel||v["release"]!=id.release||v["packageSha256"]!=id.sha256||v["accountId"]!=account||v["installId"]!=install{return None}
 let n=field(&v,"nonce")?;if !hex(n,64)||nonce.is_some_and(|x|x!=n){return None}
 let g=field(&v,"grantId")?;if !opaque(g){return None}
 let issued=v["issuedAt"].as_u64()?;let expires=v["expiresAt"].as_u64()?;
 if issued>now.saturating_add(2)||expires<=now||expires<=issued||expires-issued>MAX_AGE{return None}
 Some(Verdict{account:account.into(),grant:g.into(),issued,expires})
}
#[repr(C)]struct Blob{size:u32,data:*mut u8}
#[link(name="crypt32")]extern "system"{
 fn CryptProtectData(input:*const Blob,description:*const u16,entropy:*const Blob,reserved:H,prompt:H,flags:u32,output:*mut Blob)->i32;
 fn CryptUnprotectData(input:*const Blob,description:*mut *mut u16,entropy:*const Blob,reserved:H,prompt:H,flags:u32,output:*mut Blob)->i32;
}
fn crypt(data:&[u8],seal:bool)->io::Result<Vec<u8>>{unsafe{
 if data.is_empty()||data.len()>8192{return Err(err("offline cache size"))}
 let input=Blob{size:data.len()as u32,data:data.as_ptr()as *mut u8};
 let entropy=Blob{size:ENTROPY.len()as u32,data:ENTROPY.as_ptr()as *mut u8};
 let mut out=Blob{size:0,data:ptr::null_mut()};
 // Current-user DPAPI: service runs as LocalService, not the interactive user.
 let ok=if seal{CryptProtectData(&input,ptr::null(),&entropy,ptr::null_mut(),ptr::null_mut(),1,&mut out)}else{CryptUnprotectData(&input,ptr::null_mut(),&entropy,ptr::null_mut(),ptr::null_mut(),1,&mut out)};
 if ok==0{return Err(io::Error::last_os_error())}
 let _guard=Local(out.data.cast());if out.data.is_null()||out.size>8192{return Err(err("offline cache invalid"))}
 Ok(std::slice::from_raw_parts(out.data,out.size as usize).to_vec())
}}
fn cache_path(install:&str)->io::Result<PathBuf>{
 if !hex(install,32)||std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(err("offline install id"))}
 let mut b=[0u16;260];if unsafe{SHGetFolderPathW(ptr::null_mut(),0x1c,ptr::null_mut(),0,b.as_mut_ptr())}<0{return Err(err("LocalService profile unavailable"))}
 let n=b.iter().position(|x|*x==0).unwrap_or(b.len());let base=PathBuf::from(String::from_utf16_lossy(&b[..n]));
 // Deliberately refuse user-profile paths. Only the service's private profile
 // is allowed to store anti-rollback state; no user-selected config path.
 if !base.to_string_lossy().to_ascii_lowercase().contains(r"\serviceprofiles\localservice\"){return Err(err("not LocalService profile"))}
 for p in base.ancestors(){if fs::symlink_metadata(p)?.file_attributes()&0x400!=0{return Err(err("offline cache ancestor link"))}}
 let dir=base.join("ShadowPlay NEXT Offline");fs::create_dir_all(&dir)?;
 if fs::symlink_metadata(&dir)?.file_attributes()&0x400!=0{return Err(err("offline cache directory link"))}
 Ok(dir.join(format!("{install}.dpapi")))
}
fn load(install:&str)->io::Result<Value>{
 let path=cache_path(install)?;
 let f=read(&path,8192)?;
 serde_json::from_slice(&crypt(&f,false)?).map_err(|_|err("offline cache state malformed"))
}
fn save(install:&str,v:&Value)->io::Result<()>{
 let p=cache_path(install)?;let raw=serde_json::to_vec(v).map_err(io::Error::other)?;let sealed=crypt(&raw,true)?;
 if let Ok(m)=fs::symlink_metadata(&p){if m.file_attributes()&0x400!=0{return Err(err("offline cache link"))}}
 let temp=p.with_extension(format!("{}.tmp",nonce().ok_or_else(||err("offline cache random"))?));
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;f.write_all(&sealed)?;f.sync_all()?;drop(f);
 if let Err(e)=fs::rename(&temp,&p){let _=fs::remove_file(&temp);return Err(e)}Ok(())
}
pub(super) fn remember(install:&str,proof:&Value,sid:&str,now:u64)->bool{
 save(install,&json!({"schema":1,"proof":proof,"sid":sid,"lastSeen":now})).is_ok()
}
pub(super) fn use_cached(install:&str,key:&str,id:&BuildId,account:&str,sid:&str,now:u64)->Option<Verdict>{
 let mut v=load(install).ok()?;
 if v.as_object()?.len()!=4||v["schema"]!=1||v["sid"]!=sid{return None}
 let high=v["lastSeen"].as_u64()?;let result=verify(&v["proof"],key,id,install,account,now,high,None)?;
 v["lastSeen"]=json!(high.max(now));save(install,&v).ok()?;Some(result)
}
pub(super) fn clear(install:&str){if let Ok(p)=cache_path(install){if let Ok(m)=fs::symlink_metadata(&p){if m.is_file()&&m.file_attributes()&0x400==0{let _=fs::remove_file(p);}}}}
