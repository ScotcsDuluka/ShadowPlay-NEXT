 //! Exact release descriptor checks shared by the isolated Setup writer.
 use serde::{Deserialize,Serialize};
 use serde_json::Value;
 use sha2::{Digest,Sha256};
 use std::{ffi::c_void,ptr};
 use super::{R,fail,Entry,Manifest,v_ok,validate};
 #[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]#[serde(deny_unknown_fields)]
 pub struct Descriptor {pub schema:u32,pub product:String,pub kind:String,pub channel:String,pub version:String,
 pub package_sha256:String,pub manifest_sha256:String,pub base_sha256:Option<String>,pub base_manifest_sha256:Option<String>,pub runtime_sha256:String}
 fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|x|x.is_ascii_digit()||matches!(x,b'a'..=b'f'))}
 fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
 fn manifest_hash(v:&Value)->R<String>{Ok(sha(&serde_json::to_vec(v)?))}
 type H=*mut c_void;
 #[link(name="bcrypt")]unsafe extern "system"{
 fn BCryptOpenAlgorithmProvider(alg:*mut H,id:*const u16,implementation:*const u16,flags:u32)->i32;
 fn BCryptCloseAlgorithmProvider(alg:H,flags:u32)->i32;
 fn BCryptImportKeyPair(alg:H,import:H,blob:*const u16,key:*mut H,input:*const u8,len:u32,flags:u32)->i32;
 fn BCryptDestroyKey(key:H)->i32;
 fn BCryptVerifySignature(key:H,padding:H,hash:*const u8,hash_len:u32,signature:*const u8,sig_len:u32,flags:u32)->i32;
 #[cfg(test)]fn BCryptGenerateKeyPair(alg:H,key:*mut H,bitlen:u32,flags:u32)->i32;
 #[cfg(test)]fn BCryptFinalizeKeyPair(key:H,flags:u32)->i32;
 #[cfg(test)]fn BCryptExportKey(key:H,export:H,kind:*const u16,output:*mut u8,len:u32,result:*mut u32,flags:u32)->i32;
 #[cfg(test)]fn BCryptSignHash(key:H,padding:H,hash:*const u8,hash_len:u32,sig:*mut u8,sig_len:u32,result:*mut u32,flags:u32)->i32;
 }
 struct Algorithm(H);impl Drop for Algorithm{fn drop(&mut self){unsafe{BCryptCloseAlgorithmProvider(self.0,0);}}}
 struct Key(H);impl Drop for Key{fn drop(&mut self){unsafe{BCryptDestroyKey(self.0);}}}
 fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
 fn domain(raw:&[u8])->Vec<u8>{let mut out=b"ShadowPlay-NEXT-Release-v1\0".to_vec();out.extend_from_slice(raw);out}
 pub(crate) fn verify_signature(xy:&str,raw:&[u8],signature:&[u8])->bool{verify_message(xy,&domain(raw),signature)}
 pub(crate) fn verify_message(xy:&str,raw:&[u8],signature:&[u8])->bool{
 if xy.len()!=128||!xy.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||signature.len()!=64||raw.len()>64*1024{return false}
 let mut blob=vec![];blob.extend_from_slice(&0x31534345u32.to_le_bytes());blob.extend_from_slice(&32u32.to_le_bytes());
 for i in (0..xy.len()).step_by(2){blob.push(u8::from_str_radix(&xy[i..i+2],16).unwrap())}
 let mut a=ptr::null_mut();if unsafe{BCryptOpenAlgorithmProvider(&mut a,wide("ECDSA_P256").as_ptr(),ptr::null(),0)}!=0{return false}let a=Algorithm(a);
 let mut k=ptr::null_mut();if unsafe{BCryptImportKeyPair(a.0,ptr::null_mut(),wide("ECCPUBLICBLOB").as_ptr(),&mut k,blob.as_ptr(),blob.len()as u32,0)}!=0{return false}let k=Key(k);
 let digest=Sha256::digest(raw);
 unsafe{BCryptVerifySignature(k.0,ptr::null_mut(),digest.as_ptr(),32,signature.as_ptr(),64,0)==0}
 }
  pub(crate) fn verify_detached(raw:&[u8],sig:&[u8],public_key:&str)->R<Descriptor>{
 if !verify_signature(public_key,raw,sig){return Err(fail("release descriptor signature invalid"))}
 let d:Descriptor=serde_json::from_slice(raw)?;
 let payload:Value=serde_json::from_slice(raw)?;
 if serde_json::to_vec(&payload)?.as_slice()!=raw{return Err(fail("noncanonical signed descriptor"))}
 if payload.as_object().map_or(0,|o|o.len())!=10||d.schema!=1||d.product!="ShadowPlay NEXT"||!v_ok(&d.version)||
 !hash(&d.package_sha256)||!hash(&d.manifest_sha256)||!hash(&d.runtime_sha256){return Err(fail("release descriptor identity invalid"))}
 match d.kind.as_str(){
 "global" if d.channel=="GLOBAL"&&d.base_sha256.is_none()&&d.base_manifest_sha256.is_none()=>(),
 "build" if matches!(d.channel.as_str(),"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT")&&
 d.base_sha256.as_ref().is_some_and(|h|hash(h))&&d.base_manifest_sha256.as_ref().is_some_and(|h|hash(h))=>(),
 _=>return Err(fail("release descriptor kind/channel invalid"))
 }Ok(d)
 }
 pub(crate) fn verify_descriptor(raw:&[u8],sig:&[u8],public_key:&str,base:&Value,build:Option<&Value>)->R<(Descriptor,Vec<Entry>)>{
 let d=verify_detached(raw,sig,public_key)?;
 receipt(d,base,build)
 }
 pub(crate) fn verify_dynamic_detached(raw:&[u8], sig:&[u8], key:&str)->R<Descriptor>{
    match serde_json::from_slice::<Value>(raw)?["schema"].as_u64(){
        Some(1)=>verify_detached(raw,sig,key),
        Some(2)=>crate::identity_writer::build_sign_writer::verify(raw,sig,key),
        _=>Err(fail("Unknown dynamic identity schema")),
    }
 }
 pub(crate) fn verify_dynamic(raw:&[u8],sig:&[u8],key:&str,base:&Value,build:Option<&Value>)->R<(Descriptor,Vec<Entry>)>{
    receipt(verify_dynamic_detached(raw,sig,key)?, base, build)
 }
 fn receipt(d:Descriptor,base:&Value,build:Option<&Value>)->R<(Descriptor,Vec<Entry>)>{
if base["schema"]!=1||base["channel"]!="GLOBAL"||base["archive_sha256"].as_str().is_none_or(|h|!hash(h)){return Err(fail("invalid base receipt"))}
 let bm:Manifest=serde_json::from_value(base["manifest"].clone())?;
 validate(&bm)?;let runtime=super::component_package::runtime_fingerprint(&bm.entries)?;
 if runtime!=d.runtime_sha256{return Err(fail("runtime fingerprint mismatch"))}
 let expected_base_manifest=manifest_hash(&base["manifest"])?;
 let mut entries=bm.entries.clone();
 match (d.kind.as_str(),build){
 ("global",None) if d.channel=="GLOBAL"&&d.base_sha256.is_none()&&d.base_manifest_sha256.is_none()
 &&d.version==bm.release&&base["archive_sha256"]==d.package_sha256&&expected_base_manifest==d.manifest_sha256=>(),
 ("build",Some(b)) if matches!(d.channel.as_str(),"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT")
 && d.base_sha256.as_ref().is_some_and(|h|hash(h)&&base["archive_sha256"]==*h)
 && d.base_manifest_sha256.as_ref().is_some_and(|h|hash(h)&&*h==expected_base_manifest)=>{
   if b["schema"]!=1||b["channel"]!=d.channel||b["archive_sha256"]!=d.package_sha256||b["base_archive_sha256"]!=base["archive_sha256"]
   || b["manifest"]["schema_version"]!=1||b["manifest"]["package_kind"]!="shadowplay"||b["manifest"]["product"]!="ShadowPlay NEXT"
   ||b["manifest"]["channel"]!=d.channel||b["manifest"]["release"]!=d.version||b["manifest"]["required_base_version"]!=bm.release
   ||b["manifest"]["runtime_fingerprint"]!=d.runtime_sha256||manifest_hash(&b["manifest"])?!=d.manifest_sha256{return Err(fail("signed Build receipt mismatch"))}
   let more:Vec<Entry>=serde_json::from_value(b["manifest"]["entries"].clone())?;
   if more.is_empty(){return Err(fail("missing Build entries"))}entries.extend(more);
 },
 _=>return Err(fail("signed descriptor/installed receipt kind mismatch"))
 }
 // Validate unique paths, Windows names and digest format for both partitions.
 validate(&Manifest{schema_version:1,product:"ShadowPlay NEXT".into(),release:d.version.clone(),entries:entries.clone()})?;
 if entries.iter().any(|e|!hash(&e.sha256)){return Err(fail("noncanonical file digest"))}
 Ok((d,entries))
 }
 #[cfg(test)]pub(crate) fn fixture_sign_many(raws:&[&[u8]])->(String,Vec<Vec<u8>>){
 fixture_with_signer(|key,sign|(key.to_owned(),raws.iter().map(|r|sign(r)).collect())) } 
 #[cfg(test)]pub(crate) fn fixture_with_signer<T>(op:impl FnOnce(&str,&dyn Fn(&[u8])->Vec<u8>)->T)->T{
 let mut a=ptr::null_mut();assert_eq!(unsafe{BCryptOpenAlgorithmProvider(&mut a,wide("ECDSA_P256").as_ptr(),ptr::null(),0)},0);let a=Algorithm(a);
 let mut k=ptr::null_mut();assert_eq!(unsafe{BCryptGenerateKeyPair(a.0,&mut k,256,0)},0);let k=Key(k);assert_eq!(unsafe{BCryptFinalizeKeyPair(k.0,0)},0);
 let mut blob=[0u8;72];let mut count=0;assert_eq!(unsafe{BCryptExportKey(k.0,ptr::null_mut(),wide("ECCPUBLICBLOB").as_ptr(),blob.as_mut_ptr(),72,&mut count,0)},0);assert_eq!(count,72);
 let key:String=blob[8..].iter().map(|b|format!("{b:02x}")).collect();
 op(&key,&|raw|{let mut count=0u32;let h=if raw.starts_with(b"ShadowPlay-NEXT-Dynamic-Setup-v1\0")||raw.starts_with(b"ShadowPlay-NEXT-Build-Sign-v2\0"){Sha256::digest(raw)}else{Sha256::digest(domain(raw))};let mut sig=vec![0u8;64];assert_eq!(unsafe{BCryptSignHash(k.0,ptr::null_mut(),h.as_ptr(),32,sig.as_mut_ptr(),64,&mut count,0)},0);assert_eq!(count,64);sig})
 }

 #[cfg(test)]pub(crate) fn fixture_sign(raw:&[u8])->(String,Vec<u8>){let (k,mut s)=fixture_sign_many(&[raw]);(k,s.remove(0))}
 #[cfg(test)]mod tests{
 use super::*;
 #[test]fn correctly_signed_noncanonical_descriptor_is_rejected(){
 let raw=br#"{ "schema":1, "product":"ShadowPlay NEXT","kind":"global","channel":"GLOBAL","version":"4.10.1001.1","package_sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","manifest_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","base_sha256":null,"base_manifest_sha256":null,"runtime_sha256":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}"#;
 let (key,sig)=fixture_sign(raw);assert!(verify_signature(&key,raw,&sig));
 let e=verify_descriptor(raw,&sig,&Value::Null.to_string(),&Value::Null,None).unwrap_err();assert!(e.to_string().contains("signature"));
 let e=verify_descriptor(raw,&sig,&key,&Value::Null,None).unwrap_err();assert!(e.to_string().contains("noncanonical"));
 }
 }



