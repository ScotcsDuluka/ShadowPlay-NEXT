use super::{R,fail,norm,no_links,valid_hash,LIMIT};
use serde::Serialize;
use sha2::{Digest,Sha256};
use sevenz_rust2::{ArchiveReader,Password,Error};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,OpenOptions},io::{self,Read,Seek,SeekFrom,Write},path::{Path,PathBuf}};
use std::os::windows::fs::OpenOptionsExt;

const META_MAX:u64=64*1024;
const MAX_COUNT:usize=100_000;
#[derive(Debug,Serialize)]
pub struct NextPackageMetadata{
    pub build:String,pub version:String,pub company:String,pub publisher:String,
    pub anti_rollback:bool,pub image_files:usize,pub image_bytes:u64
}
fn as_7z(e:Box<dyn std::error::Error>)->Error { Error::Other(e.to_string().into()) }
fn field(map:&BTreeMap<String,String>,key:&str)->R<String>{map.get(key).cloned().filter(|s|!s.is_empty()).ok_or_else(||fail("missing required metadata key"))}
fn eq(a:&str,b:&str)->bool{a.eq_ignore_ascii_case(b)}
fn metadata_text(bytes:Vec<u8>)->R<String>{if bytes.len() as u64>META_MAX{return Err(fail("metadata exceeds limit"))}let s=String::from_utf8(bytes)?;if s.contains('\0'){return Err(fail("metadata contains null"))}Ok(s.trim_start_matches('\u{feff}').trim().to_string())}
fn parse_metadata(m:&BTreeMap<String,String>,image_files:usize,image_bytes:u64)->R<NextPackageMetadata>{
 let build=field(m,"_build")?;
 if !["global","stable","beta","obt","cbt_test","cbt1"].iter().any(|c|eq(c,&build)){return Err(fail("unsupported package build channel"))}
 let version=field(m,"_metadata/_version")?;
 if version.split('.').count()!=4||!version.split('.').all(|v|!v.is_empty()&&v.bytes().all(|b|b.is_ascii_digit())&&v.parse::<u32>().is_ok()){return Err(fail("invalid package version"))}
 let anti_rollback=match field(m,"_metadata/!anti_rollback")?.as_str(){"true"=>true,"false"=>false,_=>return Err(fail("invalid anti-rollback metadata"))};
 let info=field(m,"_metadata/_info")?;
 let mut tags=BTreeMap::new();
 for line in info.lines().filter(|l|!l.trim().is_empty()){
  let (name,value)=line.split_once('=').ok_or_else(||fail("invalid info line"))?;
  if tags.insert(name.trim().to_ascii_lowercase(),value.trim().to_string()).is_some(){return Err(fail("duplicate info key"))}
 }
 Ok(NextPackageMetadata{build,version,company:field(&tags,"company")?,publisher:field(&tags,"publisher")?,anti_rollback,image_files,image_bytes})
}
/// Read an authenticated full 7z archive. Metadata is kept in memory; only the
/// contents of image/ may be written to a NEW, explicitly named staging folder.
/// This function never installs to Program Files, stops services or launches payloads.
pub fn read_next_package(archive:&Path,expected:&str,stage:Option<&Path>)->R<NextPackageMetadata>{
 no_links(archive)?;if !valid_hash(expected){return Err(fail("expected a trusted 64-digit SHA-256"))}
 let mut file=OpenOptions::new().read(true).share_mode(1).open(archive)?;
 let mut h=Sha256::new();io::copy(&mut file,&mut h)?;
 if !format!("{:x}",h.finalize()).eq_ignore_ascii_case(expected){return Err(fail("archive SHA-256 mismatch"))}
 file.seek(SeekFrom::Start(0))?;
 let mut reader=ArchiveReader::new_with_memory_limit(file,Password::empty(),512*1024)?;
 reader.set_thread_count(1);
 let entries=&reader.archive().files;
 if entries.len()>MAX_COUNT{return Err(fail("too many package entries"))}
 let mut seen=BTreeSet::new();let mut files=BTreeSet::new();let mut dirs=BTreeSet::new();let mut metadata=Vec::<(String,String)>::new();let mut image_map=BTreeMap::<String,(PathBuf,u64)>::new();let mut total=0u64;
 for e in entries{
  let name=e.name.replace('\\',"/");let p=if name.eq_ignore_ascii_case("_Build"){PathBuf::from(&name)}else{norm(&name)?};
  let lower=name.to_ascii_lowercase();
  if !seen.insert(lower.clone())||e.is_anti_item||e.windows_attributes&0x400!=0||((e.windows_attributes>>16)&0o170000)==0o120000{return Err(fail("unsafe or duplicate archive entry"))}
  if e.is_directory{dirs.insert(lower.clone());if lower!="image"&&lower!="_metadata"&&!lower.starts_with("image/")&&!lower.starts_with("_metadata/"){return Err(fail("unexpected archive directory"))}continue}
  files.insert(lower.clone());
  if lower=="_build"||lower.starts_with("_metadata/"){
    if e.size>META_MAX||metadata.len()>=64{return Err(fail("metadata limit exceeded"))}
    metadata.push((e.name.clone(),lower));continue
  }
  if !lower.starts_with("image/"){return Err(fail("unexpected package entry"))}
  let relative=p.strip_prefix(p.components().next().ok_or_else(||fail("missing image root"))?.as_os_str())?.to_owned();
  total=total.checked_add(e.size).filter(|v|*v<=LIMIT).ok_or_else(||fail("unpacked image exceeds limit"))?;
  image_map.insert(lower,(relative,e.size));
 }
 for name in files.iter().chain(dirs.iter()){let mut parts=name.split('/').collect::<Vec<_>>();parts.pop();while !parts.is_empty(){if files.contains(&parts.join("/")){return Err(fail("file/directory collision"))}parts.pop();}}
 if image_map.is_empty(){return Err(fail("image empty"))}
 let mut meta=BTreeMap::new();
 for (original,key) in metadata{meta.insert(key,metadata_text(reader.read_file(&original)?)?);}
 let result=parse_metadata(&meta,image_map.len(),total)?;
 if let Some(root)=stage{
  // Require a fresh root; refuse any existing path including reparse points.
  no_links(root)?;let parent=root.parent().ok_or_else(||fail("staging root needs parent"))?;no_links(parent)?;
  if !parent.is_dir(){return Err(fail("staging parent absent"))}
  use std::os::windows::ffi::OsStrExt;let path:Vec<u16>=parent.as_os_str().encode_wide().chain(Some(0)).collect();let mut free=0u64;let ok=unsafe{windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(path.as_ptr(),&mut free,std::ptr::null_mut(),std::ptr::null_mut())};if ok==0{return Err(io::Error::last_os_error().into())}if free<total.saturating_add(16*1024*1024){return Err(fail("not enough free space to stage image"))}
  fs::create_dir(root)?;
  let mut remaining=image_map.clone();
  // Drain the archive once. Only members under image/ are persisted.
  reader.for_each_entries(|e,r|{
   if e.is_directory{return Ok(true)}
   let key=e.name.replace('\\',"/").to_ascii_lowercase();
   let Some((relative,size))=remaining.remove(&key) else{return Ok(true)};
   let dest=root.join(relative);no_links(&dest).map_err(as_7z)?;
   fs::create_dir_all(dest.parent().ok_or_else(||Error::Other("missing parent".into()))?)?;
   no_links(&dest).map_err(as_7z)?;
   let mut out=OpenOptions::new().write(true).create_new(true).open(&dest)?;
   let n=io::copy(&mut r.take(size+1),&mut out)?;
   if n!=size{return Err(Error::Other("image size mismatch".into()))}
   out.flush()?;out.sync_all()?;Ok(true)
  })?;
  if !remaining.is_empty(){return Err(fail("missing image entries during staging"))}
 }
 Ok(result)
}
