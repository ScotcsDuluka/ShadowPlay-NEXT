 //! Isolated sealed-install prototype. Production entry is deliberately not yet
 //! wired to Setup: release authority and service SID activation remain gated.
 use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine};
 use serde::{Deserialize,Serialize};
 use std::{ffi::c_void,fs::{self,OpenOptions},io::{self,Write},os::windows::{ffi::OsStrExt,fs::OpenOptionsExt,io::FromRawHandle},path::{Path,PathBuf},ptr};
 use super::{R,fail,no_links};
 pub const BUILD_FILE:&str="ro.build";pub const GLOBAL_PROOF:&str="_BuildGlobalProof";
 #[allow(dead_code)]
#[path="build_sign_writer.rs"] pub(crate) mod build_sign_writer;
const ENTROPY:&[u8]=b"ShadowPlay-NEXT-Installed-Build-v1";
 const BUILD_CAP:usize=2*1024*1024;
 const SERVICE_SID:&str="S-1-5-80-261054792-1455021736-3813899383-2221758279-484994598";
 #[derive(Serialize,Deserialize,Debug,Clone,PartialEq,Eq)]#[serde(deny_unknown_fields)]
 pub struct Envelope{pub schema:u32,pub descriptor_b64:String,pub signature_b64:String,pub root:String,pub install_id:String}
 type H=*mut c_void;
 #[repr(C)]struct Blob{size:u32,data:*mut u8}
 #[repr(C)]struct Sa{len:u32,descriptor:H,inherit:i32}
 #[link(name="crypt32")]unsafe extern "system"{
   fn CryptProtectData(input:*mut Blob,desc:*const u16,entropy:*mut Blob,reserved:H,prompt:H,flags:u32,output:*mut Blob)->i32;
   fn CryptUnprotectData(input:*mut Blob,desc:*mut *mut u16,entropy:*mut Blob,reserved:H,prompt:H,flags:u32,output:*mut Blob)->i32;
 }
 #[link(name="kernel32")]unsafe extern "system"{
   fn LocalFree(p:H)->H;
   fn CreateFileW(name:*const u16,access:u32,share:u32,sa:*const Sa,create:u32,flags:u32,template:H)->H;
 }
 #[link(name="advapi32")]unsafe extern "system"{
   fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s:*const u16,revision:u32,descriptor:*mut H,size:*mut u32)->i32;
 }
 #[link(name="bcrypt")]unsafe extern "system"{fn BCryptGenRandom(h:H,out:*mut u8,len:u32,flags:u32)->i32;}
  #[link(name="advapi32")]unsafe extern "system"{
 fn GetNamedSecurityInfoW(name:*mut u16,kind:u32,info:u32,owner:*mut H,group:*mut H,dacl:*mut H,sacl:*mut H,descriptor:*mut H)->u32;
 fn GetAclInformation(acl:H,info:H,len:u32,kind:u32)->i32;
 fn GetAce(acl:H,index:u32,ace:*mut H)->i32;
 fn ConvertSidToStringSidW(sid:H,text:*mut *mut u16)->i32;
 fn GetSecurityDescriptorControl(sd:H,control:*mut u16,revision:*mut u32)->i32;
 }
 unsafe fn sid_text(sid:H)->R<String>{
 let mut t=ptr::null_mut();if sid.is_null()||unsafe{ConvertSidToStringSidW(sid,&mut t)}==0{return Err(fail("invalid ACL SID"))}
 let _g=Local(t.cast());let mut n=0;while n<256&&unsafe{*t.add(n)}!=0{n+=1}if n==256{return Err(fail("invalid SID length"))}
 Ok(String::from_utf16(unsafe{std::slice::from_raw_parts(t,n)})?)
 }
 fn trusted_write(s:&str)->bool{matches!(s,"S-1-5-18"|"S-1-5-32-544"|"S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464")}
 pub(crate) fn protected(path:&Path,exact_identity:bool)->R<()> {unsafe{
 no_links(path)?;let mut name=wide(path);let(mut owner,mut dacl,mut sd)=(ptr::null_mut(),ptr::null_mut(),ptr::null_mut());
 let rc=GetNamedSecurityInfoW(name.as_mut_ptr(),1,5,&mut owner,ptr::null_mut(),&mut dacl,ptr::null_mut(),&mut sd);
 if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}let _sd=Local(sd);
 if dacl.is_null()||!trusted_write(&sid_text(owner)?){return Err(fail("unprotected parent ownership"))}
 let mut info=[0u32;3];if GetAclInformation(dacl,info.as_mut_ptr().cast(),12,2)==0||info[0]>4096{return Err(fail("invalid parent ACL"))}
 let mut exact=std::collections::BTreeMap::new();
 if exact_identity {let mut control=0u16;let mut rev=0u32;if GetSecurityDescriptorControl(sd,&mut control,&mut rev)==0||control&0x1000==0||!matches!(sid_text(owner)?.as_str(),"S-1-5-18"|"S-1-5-32-544"){return Err(fail("_Build DACL must be protected"))}}
 for i in 0..info[0]{
 let mut ace=ptr::null_mut();if GetAce(dacl,i,&mut ace)==0||ace.is_null(){return Err(fail("malformed ACL"))}
 let a=ace.cast::<u8>();let kind=*a;let flags=*a.add(1);let len=u16::from_le_bytes([*a.add(2),*a.add(3)])as usize;
 if exact_identity {
 if kind!=0||flags!=0||len<16{return Err(fail("unexpected _Build ACE"))}
 let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
 let who=sid_text(a.add(8).cast())?;
 if exact.insert(who,mask).is_some(){return Err(fail("duplicate _Build ACE"))}
 }else if matches!(kind,0|5|9|11){
 if len<8{return Err(fail("malformed writable ACE"))}
 let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
 if mask&0x500d0156!=0{if kind!=0||len<16{return Err(fail("unsupported writable ACE"))}let who=sid_text(a.add(8).cast())?;
 if !trusted_write(&who)&&!(flags&0x08!=0&&who=="S-1-3-0"){return Err(fail("untrusted writable ACE"))}}
 }
 }
 if exact_identity && (exact.len()!=3||exact.get("S-1-5-18")!=Some(&0x1f01ff)||exact.get("S-1-5-32-544")!=Some(&0x1f01ff)||exact.get(SERVICE_SID)!=Some(&0x120089)){return Err(fail("_Build ACL differs from expected service-only read"))}
 Ok(())
 }}
struct Local(H);impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
 fn blob(b:&[u8])->Blob{Blob{size:b.len()as u32,data:b.as_ptr()as *mut u8}}
 fn random_id()->R<String>{
   let mut b=[0u8;16];if unsafe{BCryptGenRandom(ptr::null_mut(),b.as_mut_ptr(),16,2)}!=0{return Err(fail("random install identity unavailable"))}
   Ok(b.iter().map(|n|format!("{n:02x}")).collect())
 }
 fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
 fn seal(raw:&[u8])->R<Vec<u8>> {
   if raw.is_empty()||raw.len()>BUILD_CAP{return Err(fail("invalid _Build clear length"))}
   let mut input=blob(raw);let mut entropy=blob(ENTROPY);let mut out=Blob{size:0,data:ptr::null_mut()};
   // LOCAL_MACHINE is not access control: exact restricted DACL is required.
   let ok=unsafe{CryptProtectData(&mut input,ptr::null(),&mut entropy,ptr::null_mut(),ptr::null_mut(),0x5,&mut out)};
   if ok==0{return Err(io::Error::last_os_error().into())}
   let _buffer=Local(out.data.cast());
   if out.data.is_null()||out.size as usize>BUILD_CAP{return Err(fail("invalid _Build sealed length"))}
   Ok(unsafe{std::slice::from_raw_parts(out.data,out.size as usize)}.to_vec())
 }
 pub(crate) fn unseal(raw:&[u8])->R<Envelope>{
   let mut input=blob(raw);let mut entropy=blob(ENTROPY);let mut out=Blob{size:0,data:ptr::null_mut()};
   if unsafe{CryptUnprotectData(&mut input,ptr::null_mut(),&mut entropy,ptr::null_mut(),ptr::null_mut(),1,&mut out)}==0{return Err(io::Error::last_os_error().into())}
   let _buffer=Local(out.data.cast());if out.data.is_null()||out.size as usize>BUILD_CAP{return Err(fail("invalid decrypted size"))}
   let clear = unsafe{std::slice::from_raw_parts(out.data,out.size as usize)};
   let env:Envelope = serde_json::from_slice(clear)?;
   if !matches!(env.schema,1|2) || (env.schema==2 &&
       (raw.len()>65536 || serde_json::to_vec(&serde_json::to_value(&env)?)? != clear)) {
       return Err(fail("Invalid identity envelope encoding"))
   }
   let nested:serde_json::Value=serde_json::from_slice(&URL_SAFE_NO_PAD.decode(&env.descriptor_b64)?)?;
   if nested["schema"].as_u64()!=Some(env.schema.into()) {
       return Err(fail("Identity envelope schema mismatch"))
   }
   Ok(env)
 }
 pub(crate) fn final_root_identity(root:&Path)->R<String>{
   no_links(root)?;
   let parent=root.parent().ok_or_else(||fail("missing final parent"))?.canonicalize()?;
   no_links(&parent)?;
   let leaf=root.file_name().ok_or_else(||fail("invalid install root"))?;
   let final_path=parent.join(leaf);
   if root.exists()&&root.canonicalize()?.to_string_lossy().to_lowercase()!=final_path.to_string_lossy().to_lowercase(){return Err(fail("final root handle mismatch"))}
   final_path.to_str().map(|s|s.to_owned()).ok_or_else(||fail("non-Unicode install path"))
 }
 pub(crate) fn encode_for_root(root:&Path,descriptor:&[u8],signature:&[u8])->R<(Envelope,Vec<u8>)>{
   if descriptor.is_empty()||descriptor.len()>64*1024||signature.len()!=64{return Err(fail("invalid signed identity encoding"))}
   if serde_json::from_slice::<serde_json::Value>(descriptor)?["schema"]!=1{return Err(fail("Legacy writer requires schema 1"))}
   let item=Envelope{schema:1,descriptor_b64:URL_SAFE_NO_PAD.encode(descriptor),signature_b64:URL_SAFE_NO_PAD.encode(signature),root:final_root_identity(root)?,install_id:random_id()?};
   let bytes=seal(&serde_json::to_vec(&item)?)?;Ok((item,bytes))
 }
 pub(crate) fn production_root(root:&Path)->R<()> {
   if !super::windows_preflight::is_elevated()?{return Err(fail("elevated Setup required for sealed identity"))}
   let expected=super::windows_preflight::program_files()?.join("Duluka Studios\u{2122}").join("ShadowPlay NEXT");
   if final_root_identity(root)?.to_lowercase()!=final_root_identity(&expected)?.to_lowercase(){return Err(fail("unexpected Product root"))}Ok(())
 }
 // Only used in production *after* signed descriptor and exact inventory
 // verification and protected-root check by transaction owner. No inherited ACL.
 pub(crate) fn write_protected(staged:&Path,final_root:&Path,bytes:&[u8])->R<()> {write_protected_named(staged,final_root,BUILD_FILE,bytes)}
pub(crate) fn write_protected_named(staged:&Path,final_root:&Path,name:&str,bytes:&[u8])->R<()> { if !matches!(name,BUILD_FILE|GLOBAL_PROOF){return Err(fail("invalid protected sidecar name"))}
   if bytes.is_empty()||bytes.len()>BUILD_CAP{return Err(fail("invalid _Build stage"))}
   let mut f=create_restricted(staged,final_root,name)?;
   f.write_all(bytes)?;f.sync_all()?;drop(f);
   protected(&staged.join(name),true)
 }
 // CREATE_NEW with the same protected owner and exact DACL as ro.build.
 // The caller writes and syncs before publishing any transaction record.
 pub(crate) fn create_restricted(staged:&Path,final_root:&Path,name:&str)->R<fs::File>{
   if !matches!(name,BUILD_FILE|GLOBAL_PROOF|"journal.tmp"|"phase.tmp"|"lock.tmp"|"pending.tmp"|"supersession.tmp"|"replacement-pointer.tmp"|"replacement-activation.tmp"|"replacement-rollback.tmp"|"superseded.tmp"|"terminal-done.tmp"|"gate"){
     return Err(fail("invalid protected record name"))
   }
   production_root(final_root)?;
   no_links(staged)?;
   protected(staged,false)?; if !staged.is_dir(){return Err(fail("invalid _Build stage"))}
   let path=staged.join(name);
   no_links(&path)?;
   let sddl=format!("O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;{SERVICE_SID})");
   let ws:Vec<u16>=sddl.encode_utf16().chain(Some(0)).collect();
   let mut sd=ptr::null_mut();
   if unsafe{ConvertStringSecurityDescriptorToSecurityDescriptorW(ws.as_ptr(),1,&mut sd,ptr::null_mut())}==0{return Err(io::Error::last_os_error().into())}
   let _guard=Local(sd);let sa=Sa{len:std::mem::size_of::<Sa>()as u32,descriptor:sd,inherit:0};
   // CREATE_NEW, no sharing, OPEN_REPARSE_POINT on the final component.
   let h=unsafe{CreateFileW(wide(&path).as_ptr(),0x40000000,0,&sa,1,0x00200000|0x80,ptr::null_mut())};
   if h as isize == -1{return Err(io::Error::last_os_error().into())}
   Ok(unsafe{fs::File::from_raw_handle(h)})
 }
 // Medium-integrity fixture only. Never grants a production file ACL.
 #[cfg(test)]pub(crate) fn write_fixture(staged:&Path,bytes:&[u8])->R<()> {write_fixture_named(staged,BUILD_FILE,bytes)}
#[cfg(test)]pub(crate) fn write_fixture_named(staged:&Path,name:&str,bytes:&[u8])->R<()> {if !matches!(name,BUILD_FILE|GLOBAL_PROOF){return Err(fail("invalid fixture sidecar"))}
    no_links(staged)?;let path=staged.join(name);no_links(&path)?;
    let mut f=OpenOptions::new().create_new(true).write(true).share_mode(0).open(path)?;
    f.write_all(bytes)?;f.sync_all()?;Ok(())
 }
 #[cfg(test)]mod tests{
   use super::*;
   #[test]fn dpapi_roundtrip_tamper_and_root_binding(){
     let base=PathBuf::from(std::env::var_os("TEMP").unwrap());let root=base.join(format!("id-fixture-{}",random_id().unwrap()));fs::create_dir(&root).unwrap();
     let dest=root.join("product");
     let (env,cipher)=encode_for_root(&dest,b"{\"schema\":1}",&[7u8;64]).unwrap();
     assert!(!cipher.windows(env.descriptor_b64.len()).any(|x|x==env.descriptor_b64.as_bytes()));
     assert_eq!(unseal(&cipher).unwrap(),env);
     let mut corrupt=cipher.clone();let i=corrupt.len()/2;corrupt[i]^=1;assert!(unseal(&corrupt).is_err());
     write_fixture(&root,&cipher).unwrap();assert!(write_fixture(&root,&cipher).is_err());
     assert_ne!(final_root_identity(&root.join("other")).unwrap(),env.root);
     fs::remove_file(root.join(BUILD_FILE)).unwrap();fs::remove_dir(root).unwrap();
   }
 }



