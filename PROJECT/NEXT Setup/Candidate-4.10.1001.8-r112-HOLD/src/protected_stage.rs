//! Elevated SFX extraction must not trust a medium-writable Temp directory.
//! Explicit protected ACLs at CREATE_NEW, held ancestor handles (no delete
//! sharing), verified object identity and final file read lock before spawn.
use std::{ffi::c_void,fs::{self,File},io,path::{Path,PathBuf},ptr};
use std::os::windows::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt},io::{FromRawHandle,AsRawHandle}};
type H=*mut c_void;type R<T>=Result<T,Box<dyn std::error::Error>>;
#[repr(C)]struct Sa{len:u32,descriptor:H,inherit:i32}
#[link(name="kernel32")]unsafe extern "system"{
 fn CreateDirectoryW(path:*const u16,sa:*const Sa)->i32;
 fn CreateFileW(path:*const u16,access:u32,share:u32,sa:*const Sa,create:u32,flags:u32,template:H)->H;
 fn CloseHandle(h:H)->i32;fn LocalFree(p:H)->H;
 fn SetFileInformationByHandle(h:H,class:u32,data:*const u8,len:u32)->i32;
 fn GetFileInformationByHandle(h:H,data:*mut u32)->i32;fn GetFinalPathNameByHandleW(h:H,path:*mut u16,size:u32,flags:u32)->u32;
 fn GetLongPathNameW(short:*const u16,long:*mut u16,size:u32)->u32;
}
#[link(name="advapi32")]unsafe extern "system"{
 fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s:*const u16,revision:u32,descriptor:*mut H,size:*mut u32)->i32;
 fn GetSecurityInfo(h:H,kind:u32,info:u32,owner:*mut H,group:*mut H,dacl:*mut H,sacl:*mut H,descriptor:*mut H)->u32;
 fn GetSecurityDescriptorControl(sd:H,control:*mut u16,revision:*mut u32)->i32;
 fn GetAclInformation(acl:H,info:H,len:u32,kind:u32)->i32;fn GetAce(acl:H,index:u32,ace:*mut H)->i32;
 fn ConvertSidToStringSidW(sid:H,text:*mut *mut u16)->i32;
}
struct Local(H);impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
pub struct Handle(H);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn fail(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
fn descriptor(directory:bool)->R<Local>{let s=if directory{"O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"}else{"O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)"};let w:Vec<u16>=s.encode_utf16().chain(Some(0)).collect();let mut p=ptr::null_mut();if unsafe{ConvertStringSecurityDescriptorToSecurityDescriptorW(w.as_ptr(),1,&mut p,ptr::null_mut())}==0{return Err(io::Error::last_os_error().into())}Ok(Local(p))}
fn security(d:&Local)->Sa{Sa{len:std::mem::size_of::<Sa>()as u32,descriptor:d.0,inherit:0}}
unsafe fn sid_text(sid:H)->R<String>{let mut text=ptr::null_mut();if sid.is_null()||ConvertSidToStringSidW(sid,&mut text)==0{return Err(fail("Invalid protected stage SID"))}let _guard=Local(text.cast());let mut n=0;while n<256&&*text.add(n)!=0{n+=1}if n==256{return Err(fail("Invalid protected stage SID length"))}Ok(String::from_utf16(std::slice::from_raw_parts(text,n))?)}
fn exact_acl(h:H,directory:bool)->R<()>{unsafe{
 let(mut owner,mut acl,mut sd)=(ptr::null_mut(),ptr::null_mut(),ptr::null_mut());let rc=GetSecurityInfo(h,1,5,&mut owner,ptr::null_mut(),&mut acl,ptr::null_mut(),&mut sd);
 if rc!=0{return Err(io::Error::from_raw_os_error(rc as i32).into())}let _sd=Local(sd);let(mut control,mut rev)=(0u16,0u32);
 if acl.is_null()||!matches!(sid_text(owner)?.as_str(),"S-1-5-18"|"S-1-5-32-544")||GetSecurityDescriptorControl(sd,&mut control,&mut rev)==0||control&0x1000==0{return Err(fail("Elevated stage ownership/ACL unprotected"))}
 let mut info=[0u32;3];if GetAclInformation(acl,info.as_mut_ptr().cast(),12,2)==0||info[0]!=2{return Err(fail("Elevated stage ACL has unexpected ACEs"))}
 let mut seen=std::collections::BTreeSet::new();
 for i in 0..2{let mut ace=ptr::null_mut();if GetAce(acl,i,&mut ace)==0||ace.is_null(){return Err(fail("Elevated stage ACE missing"))}
 let a=ace.cast::<u8>();let len=u16::from_le_bytes([*a.add(2),*a.add(3)]);
 let flags=if directory{3}else{0};let mask=u32::from_le_bytes([*a.add(4),*a.add(5),*a.add(6),*a.add(7)]);
 if len<16||*a!=0||*a.add(1)!=flags||mask!=0x1f01ff{return Err(fail("Elevated stage ACE differs"))}
 let s=sid_text(a.add(8).cast())?;if !matches!(s.as_str(),"S-1-5-18"|"S-1-5-32-544")||!seen.insert(s){return Err(fail("Unexpected elevated stage ACL principal"))}
 }Ok(())
}}
fn directory_info(h:H)->R<[u32;13]>{
 let mut info=[0u32;13];if unsafe{GetFileInformationByHandle(h,info.as_mut_ptr())}==0||info[0]&0x410!=0x10{return Err(fail("Opened staging directory is reparse/invalid"))}Ok(info)
}
fn final_name(h:H)->R<String>{
 let mut name=vec![0u16;32768];let n=unsafe{GetFinalPathNameByHandleW(h,name.as_mut_ptr(),name.len()as u32,0)}as usize;
 if n==0||n>=name.len(){return Err(fail("Staging directory final identity unavailable"))}Ok(String::from_utf16(&name[..n])?)
}
fn extended_name(name:&str)->R<String>{
 let plain=name.strip_prefix(r"\\?\").unwrap_or(name);let b=plain.as_bytes();
 if b.len()<3||!b[0].is_ascii_alphabetic()||b[1]!=b':'||b[2]!=b'\\'||plain.contains('\0'){return Err(fail("Local drive staging path required"))}
 Ok(format!(r"\\?\{}",plain))
}
fn long_name(p:&Path)->R<String>{
 // Expand real NTFS 8.3 aliases, not arbitrary redirections. Every ancestor is
 // independently opened with OPEN_REPARSE_POINT and checked by handle below.
 let requested=p.to_str().ok_or_else(||fail("Non-Unicode staging path"))?;
 let extended=extended_name(requested)?;let w:Vec<u16>=extended.encode_utf16().chain(Some(0)).collect();let mut out=vec![0u16;32768];
 let n=unsafe{GetLongPathNameW(w.as_ptr(),out.as_mut_ptr(),out.len()as u32)}as usize;
 if n==0||n>=out.len(){return Err(fail("Windows long staging path unavailable"))}
 extended_name(&String::from_utf16(&out[..n])?)
}
fn same_path(a:&str,b:&str)->bool{a.trim_end_matches('\\').eq_ignore_ascii_case(b.trim_end_matches('\\'))}

fn same_file(a:&[u32;13],b:&[u32;13])->bool{a[7]==b[7]&&a[11]==b[11]&&a[12]==b[12]&&a[1]==b[1]&&a[2]==b[2]}
fn open_dir(p:&Path,delete:bool)->R<Handle>{
 use std::os::windows::fs::MetadataExt;
 let meta=fs::symlink_metadata(p)?;if !meta.is_dir()||meta.file_attributes()&0x400!=0{return Err(fail("Unsafe staging directory"))}
 let h=unsafe{CreateFileW(wide(p).as_ptr(),0x80020080|if delete{0x10000}else{0},3,ptr::null(),3,0x02200000,ptr::null_mut())};
 if h as isize == -1{return Err(io::Error::last_os_error().into())}
 let guard=Handle(h);let before=directory_info(h)?;let actual=final_name(h)?;let expected=long_name(p)?;
 if !same_path(&actual,&expected){return Err(fail("Staging directory final path mismatch"))}
 // Verify the long name refers to the same original no-follow handle, not an
 // alias that changed targets. The probe shares delete solely to coexist with
 // an owned removable directory handle; original guard still denies rename.
 let probe=unsafe{CreateFileW(wide(Path::new(&expected)).as_ptr(),0x20080,7,ptr::null(),3,0x02200000,ptr::null_mut())};
 if probe as isize == -1{return Err(io::Error::last_os_error().into())}let probe=Handle(probe);
 let reopened=directory_info(probe.0)?;let after=directory_info(h)?;
 if !same_file(&before,&reopened)||!same_file(&before,&after)||!same_path(&final_name(probe.0)?,&actual)||!same_path(&final_name(h)?,&actual){return Err(fail("Staging directory file identity changed"))}
 Ok(guard)
}
pub fn lock_parent_chain(parent:&Path)->R<Vec<Handle>>{
 if !parent.is_absolute(){return Err(fail("Absolute Temp path required"))}
 let mut paths:Vec<PathBuf>=parent.ancestors().map(Path::to_owned).collect();paths.reverse();
 let mut held=Vec::new();for p in paths{held.push(open_dir(&p,false)?)}Ok(held)
}
pub fn create_directory(path:&Path)->R<Handle>{create_directory_with(path,false)}
pub fn create_removable_directory(path:&Path)->R<Handle>{create_directory_with(path,true)}
fn create_directory_with(path:&Path,delete:bool)->R<Handle>{
 let d=descriptor(true)?;let sa=security(&d);
 if unsafe{CreateDirectoryW(wide(path).as_ptr(),&sa)}==0{return Err(io::Error::last_os_error().into())}
 let h=open_dir(path,delete)?;exact_acl(h.0,true)?;Ok(h)
}
pub fn verify_locked_directory(path:&Path)->R<Handle>{let h=open_dir(path,false)?;exact_acl(h.0,true)?;Ok(h)}
pub fn create_file(path:&Path)->R<File>{
 let d=descriptor(false)?;let sa=security(&d);
 let h=unsafe{CreateFileW(wide(path).as_ptr(),0xc0020000,0,&sa,1,0x00200080,ptr::null_mut())};
 if h as isize == -1{return Err(io::Error::last_os_error().into())}
 let f=unsafe{File::from_raw_handle(h)};exact_acl(f.as_raw_handle(),false)?;Ok(f)
}
pub fn remove_empty_stage(h:Handle){unsafe{let _=SetFileInformationByHandle(h.0,4,[1u8].as_ptr(),1);}drop(h);}
pub fn lock_file(path:&Path)->R<File>{
 let meta=fs::symlink_metadata(path)?;if !meta.is_file()||meta.file_attributes()&0x400!=0{return Err(fail("Unsafe elevated inner image"))}
 let f=fs::OpenOptions::new().read(true).share_mode(1).open(path)?;exact_acl(f.as_raw_handle(),false)?;Ok(f)
}

#[cfg(test)]mod tests{
 use super::*;use std::time::{SystemTime,UNIX_EPOCH};
 #[test]fn held_exact_directory_prevents_rename(){
  let root=std::env::temp_dir().join(format!("stage-guard-fixture-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
  fs::create_dir(&root).unwrap();let moved=root.with_extension("moved");let locks=lock_parent_chain(&root).unwrap();assert!(fs::rename(&root,&moved).is_err());drop(locks);fs::rename(&root,&moved).unwrap();fs::remove_dir(&moved).unwrap();
 }
}
#[cfg(test)]mod canonical_path_tests{
 use super::*;
 #[test]fn real_short_alias_matches_long_handle(){
  let alias=std::env::var("NEXT_SETUP_ALIAS_FIXTURE").expect("actual Windows alias fixture required");let long=std::env::var("NEXT_SETUP_LONG_FIXTURE").expect("actual Windows long fixture required");
  assert_ne!(alias.to_ascii_lowercase(),long.to_ascii_lowercase());let a=lock_parent_chain(Path::new(&alias)).unwrap();let b=lock_parent_chain(Path::new(&long)).unwrap();
  assert!(same_path(&long_name(Path::new(&alias)).unwrap(),&long_name(Path::new(&long)).unwrap()));
  assert!(same_file(&directory_info(a.last().unwrap().0).unwrap(),&directory_info(b.last().unwrap().0).unwrap()));
 }
 #[test]fn real_junction_rejected_even_child(){let j=PathBuf::from(std::env::var_os("NEXT_SETUP_JUNCTION_FIXTURE").expect("junction fixture required"));assert!(lock_parent_chain(&j).is_err());assert!(lock_parent_chain(&j.join("nested")).is_err());}
 #[test]fn root_and_extended_spellings(){assert!(same_path(r"\\?\V:\",r"\\?\V:"));assert_eq!(extended_name(r"V:\").unwrap(),r"\\?\V:\");assert!(extended_name(r"\\server\share").is_err());}
}
