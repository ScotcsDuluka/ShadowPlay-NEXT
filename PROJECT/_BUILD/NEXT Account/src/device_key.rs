//! User-scoped Windows CNG persistent P-256 device key.
//! A caller explicitly chooses TPM or software provider and never silently replaces an existing key.
use super::{decode,LeaseError,SPKI_PREFIX,URL_SAFE_NO_PAD,Engine,Sha256,Digest};
use std::{ffi::c_void,ptr};
const SILENT:u32=0x40;
type Handle=usize;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum KeyProvider{Tpm,Software}
impl KeyProvider{fn name(self)->&'static str{match self{Self::Tpm=>"Microsoft Platform Crypto Provider",Self::Software=>"Microsoft Software Key Storage Provider"}}}
#[link(name="ncrypt")]
extern "system"{
 fn NCryptOpenStorageProvider(prov:*mut Handle,name:*const u16,flags:u32)->i32;
 fn NCryptCreatePersistedKey(prov:Handle,key:*mut Handle,alg:*const u16,name:*const u16,spec:u32,flags:u32)->i32;
 fn NCryptOpenKey(prov:Handle,key:*mut Handle,name:*const u16,spec:u32,flags:u32)->i32;
 fn NCryptSetProperty(key:Handle,name:*const u16,input:*const u8,len:u32,flags:u32)->i32;
 fn NCryptGetProperty(key:Handle,name:*const u16,buf:*mut u8,len:u32,out:*mut u32,flags:u32)->i32;
 fn NCryptFinalizeKey(key:Handle,flags:u32)->i32;
 fn NCryptExportKey(key:Handle,exporter:Handle,kind:*const u16,param:*mut c_void,buf:*mut u8,len:u32,out:*mut u32,flags:u32)->i32;
 fn NCryptSignHash(key:Handle,padding:*mut c_void,hash:*const u8,hash_len:u32,sig:*mut u8,sig_len:u32,out:*mut u32,flags:u32)->i32;
 fn NCryptFreeObject(obj:Handle)->i32;
 #[cfg(test)] fn NCryptDeleteKey(key:Handle,flags:u32)->i32;
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(std::iter::once(0)).collect()}
fn key_name(id:&str)->Result<Vec<u16>,LeaseError>{
 if id.len()<16||id.len()>64||!id.bytes().all(|b|b.is_ascii_hexdigit()){return Err(LeaseError::Format)}
 Ok(wide(&format!("Duluka.NEXT.CBT1.{}",id.to_ascii_lowercase())))
}
struct Provider(Handle);
impl Drop for Provider{fn drop(&mut self){unsafe{NCryptFreeObject(self.0);}}}
impl Provider{fn open(provider:KeyProvider)->Result<Self,LeaseError>{let mut h=0; if unsafe{NCryptOpenStorageProvider(&mut h,wide(provider.name()).as_ptr(),0)}!=0{return Err(LeaseError::Platform)} Ok(Self(h))}}
pub struct DeviceKey{handle:Handle,provider:KeyProvider}
impl Drop for DeviceKey{fn drop(&mut self){if self.handle!=0{unsafe{NCryptFreeObject(self.handle);}}}}
impl DeviceKey{
 /// Create once, fail if the same name exists. No overwrite flag and no software fallback.
 pub fn create(id:&str,provider:KeyProvider)->Result<Self,LeaseError>{
  let name=key_name(id)?;let p=Provider::open(provider)?;let mut h=0;
  if unsafe{NCryptCreatePersistedKey(p.0,&mut h,wide("ECDSA_P256").as_ptr(),name.as_ptr(),0,0)}!=0{return Err(LeaseError::Platform)}
  let result=Self{handle:h,provider};
  // Zero export policy; if provider doesn't honor it, fail instead of creating an exportable device key.
  if unsafe{NCryptSetProperty(h,wide("Export Policy").as_ptr(),0u32.to_le_bytes().as_ptr(),4,0)}!=0{return Err(LeaseError::Platform)}
  if unsafe{NCryptFinalizeKey(h,SILENT)}!=0{return Err(LeaseError::Platform)}
  result.verify_nonexportable()?;Ok(result)
 }
 /// Reopen explicitly recorded provider and key id; never auto-create on missing key.
 pub fn open(id:&str,provider:KeyProvider)->Result<Self,LeaseError>{
  let name=key_name(id)?;let p=Provider::open(provider)?;let mut h=0;
  if unsafe{NCryptOpenKey(p.0,&mut h,name.as_ptr(),0,SILENT)}!=0{return Err(LeaseError::Platform)}
  let result=Self{handle:h,provider};result.verify_nonexportable()?;Ok(result)
 }
 pub fn provider(&self)->KeyProvider{self.provider}
 fn verify_nonexportable(&self)->Result<(),LeaseError>{
  let mut value=[0u8;4];let mut read=0;
  if unsafe{NCryptGetProperty(self.handle,wide("Export Policy").as_ptr(),value.as_mut_ptr(),4,&mut read,SILENT)}!=0||read!=4||u32::from_le_bytes(value)!=0{return Err(LeaseError::Platform)}
  Ok(())
 }
 /// Only export public coordinates, then encode the standard DER SubjectPublicKeyInfo.
 pub fn public_spki(&self)->Result<String,LeaseError>{
  let mut blob=[0u8;72];let mut read=0;
  if unsafe{NCryptExportKey(self.handle,0,wide("ECCPUBLICBLOB").as_ptr(),ptr::null_mut(),blob.as_mut_ptr(),72,&mut read,SILENT)}!=0||read!=72||blob[..4]!=0x31534345u32.to_le_bytes()||blob[4..8]!=32u32.to_le_bytes(){return Err(LeaseError::Platform)}
  let mut spki=SPKI_PREFIX.to_vec();spki.extend_from_slice(&blob[8..]);Ok(URL_SAFE_NO_PAD.encode(spki))
 }
 /// Sign only a valid CBT entitlement challenge for the expected authenticated account/device and this key.
 pub fn sign_challenge(&self,encoded:&str,account:&str,device:&str)->Result<String,LeaseError>{
  let raw=decode(encoded,1024)?;let text=std::str::from_utf8(&raw).map_err(|_|LeaseError::Format)?;
  let fields:Vec<_>=text.split('\n').collect();
  if fields.len()!=6||fields[0]!="DULUKA-NEXT-CBT1-ENTITLEMENT-v1"||decode(fields[1],64)?.len()!=24||decode(fields[2],64)?.len()!=32||fields[3]!=account||fields[4]!=device{return Err(LeaseError::Identity)}
  let key=decode(&self.public_spki()?,256)?;
  if fields[5]!=URL_SAFE_NO_PAD.encode(Sha256::digest(&key)){return Err(LeaseError::Identity)}
  let hash=Sha256::digest(&raw);let mut sig=[0u8;64];let mut read=0;
  if unsafe{NCryptSignHash(self.handle,ptr::null_mut(),hash.as_ptr(),32,sig.as_mut_ptr(),64,&mut read,SILENT)}!=0||read!=64{return Err(LeaseError::Platform)}
  Ok(URL_SAFE_NO_PAD.encode(sig))
 }
 #[cfg(test)]fn delete_test_key(mut self){unsafe{if NCryptDeleteKey(self.handle,SILENT)==0{self.handle=0;}}}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn user_scoped_nonexportable_cng_key_reopens_and_signs(){
  let id=format!("{:032x}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
  let key=DeviceKey::create(&id,KeyProvider::Software).unwrap();let spki=key.public_spki().unwrap();assert!(DeviceKey::create(&id,KeyProvider::Software).is_err());
  let mut exported=0;let private_status=unsafe{NCryptExportKey(key.handle,0,wide("ECCPRIVATEBLOB").as_ptr(),ptr::null_mut(),ptr::null_mut(),0,&mut exported,SILENT)};assert_ne!(private_status,0);
  drop(key);
  let key=DeviceKey::open(&id,KeyProvider::Software).unwrap();assert_eq!(spki,key.public_spki().unwrap());
  let pubbytes=decode(&spki,256).unwrap();
  let message=format!("DULUKA-NEXT-CBT1-ENTITLEMENT-v1\n{}\n{}\naccount-a\ndevice-a\n{}",URL_SAFE_NO_PAD.encode([1u8;24]),URL_SAFE_NO_PAD.encode([2u8;32]),URL_SAFE_NO_PAD.encode(Sha256::digest(&pubbytes)));
  let encoded=URL_SAFE_NO_PAD.encode(message.as_bytes());
  let signed=key.sign_challenge(&encoded,"account-a","device-a").unwrap();
  assert!(key.sign_challenge(&encoded,"account-b","device-a").is_err());
  assert!(key.sign_challenge(&encoded,"account-a","device-b").is_err());
  assert!(super::super::platform::verify(&pubbytes,message.as_bytes(),&decode(&signed,128).unwrap()).is_ok());
  key.delete_test_key();
 }
}
