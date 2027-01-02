//! Independent ShadowPlay product-component archive verification and staging.
//!
//! This module does not authorize accounts, alter services, elevate, launch package
//! files, or replace an installed root. The caller must authenticate the release
//! authorization and BOTH archive digests through a trusted channel, not merely
//! public feed JSON. The installed Global receipt is trusted only under the
//! caller-validated protected product root/ACL and exclusive update lock.
//! On error a partial stage may remain; never promote a failed/incomplete stage.
use super::{fail,no_links,norm,v_ok,validate,Entry,Manifest,R,LIMIT,MANIFEST_LIMIT};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use sevenz_rust2::{ArchiveReader,Password,Error};
use std::{
    collections::{BTreeMap,BTreeSet},
    fs::{self,File,OpenOptions},
    io::{self,Read,Write,Seek,SeekFrom},
    os::windows::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt}},
    path::{Path,PathBuf},
};

const OWNER:&str=".next-setup-owner";
const OWNER_TEXT:&[u8]=b"Duluka Studios ShadowPlay NEXT Setup v1";
const RECORD:&str=".next-image-install.json";
pub(crate) const REQUIRED_BASE:&[&str]=&[
    "launcher.exe","next container/next container.exe",
    "next container/next container user.exe",
    "next container/next setup provisioner.exe",
    "next container/user_startup.ps1","root_package",
    "next launcher/launcher.dll","runtime/cef/libcef.dll",
    "runtime/cef128/libcef.dll",
];
const PRODUCT_DIRS:&[&str]=&[
    "load broker","next adapter","next capture","next graphics",
    "overlay on-screen control",
];
const MAX_COUNT:usize=100_000;
const MAX_RECEIPT:u64=16*1024*1024;

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowplayManifest {
    pub schema_version:u32,
    pub package_kind:String,
    pub product:String,
    pub channel:String,
    pub release:String,
    pub required_base_version:String,
    pub runtime_fingerprint:String,
    pub entries:Vec<Entry>,
}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct GlobalReceipt {
    schema:u32,
    channel:String,
    archive_sha256:String,
    manifest:Manifest,
}
#[derive(Debug,Serialize)]
pub struct CompositeStageReport {
    pub stage:PathBuf,
    pub base_archive_sha256:String,
    pub base_manifest:Manifest,
    pub product_archive_sha256:String,
    pub product_manifest:ShadowplayManifest,
    pub runtime_files_reused:usize,
    pub base_files_reused:usize,
    pub product_files:usize,
    pub bytes:u64,
}

fn lowerhash(s:&str)->bool {
    s.len()==64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn valid_digest(s:&str)->bool {
    s.len()==64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
pub(crate) fn canonical_path(s:&str)->R<String> {
    // ASCII plus the uncased Thai block avoids Unicode case-fold aliases. Don't
    // permit "~" short-name aliases; manifest path separators must be '/'.
    if !s.chars().all(|c| c.is_ascii() || ('\u{0E00}'..='\u{0E7F}').contains(&c)) || s.contains('~') {return Err(fail("noncanonical Windows package path"))}
    norm(s)?;
    if s.split('/').any(|p| {
        let stem=p.split('.').next().unwrap_or("").trim_end_matches(' ').to_ascii_uppercase();
        // Win32 device names ignore trailing spaces before extensions.
        matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CLOCK$"|"CONIN$"|"CONOUT$")
         || (stem.len()==4 && (stem.starts_with("COM")||stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit())
         || [OWNER,RECORD,".next-image-install.lock",".next-rust-install.json",".next-shadowplay-install.json",".next-build-install.json",".next-patch-lock","_Build","ro.build"].iter().any(|n|p.eq_ignore_ascii_case(n))
    }) {return Err(fail("reserved Windows package path"))}
    Ok(s.to_ascii_lowercase())
}
fn product_file(p:&str)->bool {
    p=="next container/next sphelper.exe" ||
        PRODUCT_DIRS.iter().any(|d|p.strip_prefix(d).is_some_and(|tail| tail.starts_with('/')&&tail.len()>1))
}
fn product_dir(p:&str)->bool {
    p=="next container" || PRODUCT_DIRS.iter().any(|d|p==*d||p.strip_prefix(d).is_some_and(|tail|tail.starts_with('/')))
}
fn base_file(p:&str)->bool {
    REQUIRED_BASE.contains(&p) || ["next container/next container user bootstrap.exe","next container/startup_task_policy.ps1"].contains(&p) ||
    p.starts_with("next launcher/") || p.starts_with("runtime/cef/") || p.starts_with("runtime/cef128/")
}
fn channel_ok(c:&str)->bool {matches!(c,"CBTTEST"|"CBT1"|"STABLE"|"BETA"|"OBT")}
fn validate_product(m:&ShadowplayManifest,channel:&str,release:&str)->R<u64>{
    if !channel_ok(channel) || !v_ok(release) || m.schema_version!=1 ||
       m.package_kind!="shadowplay" || m.product!="ShadowPlay NEXT" ||
       m.channel!=channel || m.release!=release || !v_ok(&m.required_base_version) ||
       !lowerhash(&m.runtime_fingerprint) {
        return Err(fail("product package identity does not match trusted channel/release"));
    }
    let common=Manifest{schema_version:1,product:m.product.clone(),release:m.release.clone(),entries:m.entries.clone()};
    let bytes=validate(&common)?;
    validate_product_paths(&m.entries)?;
    Ok(bytes)
}
pub(crate) fn validate_product_paths(entries:&[Entry])->R<()>{
    let mut roots=BTreeSet::new();
    for e in entries {
        let p=canonical_path(&e.path)?;
        if !lowerhash(&e.sha256)||!product_file(&p) {return Err(fail("product manifest path outside ShadowPlay partition"))}
        roots.insert(p.split('/').next().unwrap().to_string());
    }
    // Partial/empty feature images are not complete channel packages.
    if PRODUCT_DIRS.iter().any(|d|!roots.contains(*d)) ||
       !entries.iter().any(|e|e.path.eq_ignore_ascii_case("NEXT Container/NEXT SPHelper.exe")){
        return Err(fail("required ShadowPlay component absent"));
    }
    Ok(())
}

/// Hash sorted, ordinal, lowercase canonical Runtime paths. UTF-8 records:
/// path + NUL + decimal size + NUL + lowercase SHA-256 + LF.
/// No file content enters this fingerprint directly; every file is separately
/// content-verified before being reused. Both CEF variants must be present.
pub fn runtime_fingerprint(entries:&[Entry])->R<String>{
    let mut sorted=BTreeMap::new();
    for e in entries {
        if e.path.to_ascii_lowercase().starts_with("runtime/") {
            let path=canonical_path(&e.path)?;
            if !path.is_ascii()||!base_file(&path)||!valid_digest(&e.sha256) || sorted.insert(path,(e.size,e.sha256.to_ascii_lowercase())).is_some() {
                return Err(fail("invalid or duplicate Runtime entry"));
            }
        }
    }
    if !sorted.contains_key("runtime/cef/libcef.dll") || !sorted.contains_key("runtime/cef128/libcef.dll"){
        return Err(fail("required CEF Runtime variants absent"));
    }
    let mut sha=Sha256::new();
    for(path,(size,digest)) in sorted{
        sha.update(path.as_bytes());sha.update([0]);sha.update(size.to_string().as_bytes());sha.update([0]);sha.update(digest.as_bytes());sha.update(b"\n");
    }
    Ok(format!("{:x}",sha.finalize()))
}
fn as_7z(e:Box<dyn std::error::Error>)->Error{Error::Other(e.to_string().into())}
fn read_file_locked(path:&Path)->R<File>{
    no_links(path)?;
    let file=OpenOptions::new().read(true).share_mode(1).open(path)?;
    let metadata=file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes()&0x400!=0{
        return Err(fail("package/receipt input must be a regular file"));
    }
    Ok(file)
}
fn bounded(file:&mut File,limit:u64)->R<Vec<u8>>{
    if file.metadata()?.len()>limit {return Err(fail("metadata too large"))}
    let mut bytes=Vec::new();
    file.take(limit+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64>limit{return Err(fail("metadata too large"))}
    Ok(bytes)
}
fn product_reader(archive:&Path,digest:&str)->R<ArchiveReader<File>>{
    if !valid_digest(digest){return Err(fail("trusted archive SHA-256 required"))}
    let mut file=read_file_locked(archive)?;
    let mut sha=Sha256::new();
    io::copy(&mut file,&mut sha)?;
    if !format!("{:x}",sha.finalize()).eq_ignore_ascii_case(digest){return Err(fail("product archive SHA-256 mismatch"))}
    file.seek(SeekFrom::Start(0))?;
    let mut reader=ArchiveReader::new_with_memory_limit(file,Password::empty(),512*1024)?;
    reader.set_thread_count(1);
    Ok(reader)
}
fn read_product_manifest(reader:&mut ArchiveReader<File>,channel:&str,release:&str)->R<ShadowplayManifest>{
    read_pinned_product_manifest(reader,channel,release,None)
}
pub(crate) fn read_pinned_product_manifest(reader:&mut ArchiveReader<File>,channel:&str,release:&str,expected_hash:Option<&str>)->R<ShadowplayManifest>{
    let entries=&reader.archive().files;
    if entries.len()>MAX_COUNT{return Err(fail("archive member limit exceeded"))}
    let mut members=BTreeMap::new();
    let mut parents=BTreeSet::new();
    let mut seen=BTreeSet::new();
    let mut manifest_name=None;
    let mut declared_total=0u64;
    for e in entries{
        // 7z on Windows may serialize separators as backslashes. A normalized
        // member must still have an exact manifest spelling and unique key.
        let raw=e.name.replace('\\',"/");
        let key=canonical_path(&raw)?;
        if !seen.insert(key.clone())||e.is_anti_item||e.windows_attributes&0x400!=0 {
            return Err(fail("duplicate or link archive member"));
        }
        let typ=(e.windows_attributes>>16)&0o170000;
        if typ!=0 && typ!=if e.is_directory{0o040000}else{0o100000}{
            return Err(fail("nonregular archive member"));
        }
        if raw=="manifest.json"{
            if e.is_directory||e.size>MANIFEST_LIMIT{return Err(fail("invalid archive manifest"))}
            manifest_name=Some(e.name.clone());continue
        }
        if e.is_directory{
            if raw!="payload" && !raw.strip_prefix("payload/").is_some_and(|p|product_dir(&p.to_ascii_lowercase())){
                return Err(fail("archive directory outside product partition"));
            }
            parents.insert(raw);
        }else{
            let path=raw.strip_prefix("payload/").ok_or_else(||fail("unexpected product archive member"))?;
            if !product_file(&path.to_ascii_lowercase()) {return Err(fail("archive member outside product partition"))}
            declared_total=declared_total.checked_add(e.size).filter(|v|*v<=LIMIT).ok_or_else(||fail("archive declared payload exceeds size limit"))?;
            members.insert(path.to_owned(),e.size);
        }
    }
    let name=manifest_name.ok_or_else(||fail("required manifest missing"))?;
    let bytes=reader.read_file(&name)?;
    if bytes.len() as u64>MANIFEST_LIMIT{return Err(fail("manifest too large"))}
    if expected_hash.is_some_and(|hash|format!("{:x}",Sha256::digest(&bytes))!=hash){return Err(fail("Build manifest SHA-256 mismatch"))}
    let m:ShadowplayManifest=serde_json::from_slice(&bytes)?;
    validate_product(&m,channel,release)?;
    if members.len()!=m.entries.len(){return Err(fail("unexpected/missing product members"))}
    for e in &m.entries{
        if members.get(&e.path)!=Some(&e.size){return Err(fail("archive member missing or size mismatch"))}
    }
    // Reject case-conflicting spelling of directory and path ancestors, and
    // file/directory conflicts (including directory case aliases).
    let mut spelling:BTreeMap<String,String>=BTreeMap::new();
    for p in parents.iter().map(String::as_str).chain(members.keys().map(|p|p.as_str())){
        let p=if p=="payload"||p.starts_with("payload/"){p.to_owned()}else{format!("payload/{p}")};
        let mut current=Some(p.as_str());
        while let Some(q)=current{
            let key=q.to_ascii_lowercase();
            if spelling.insert(key,q.to_owned()).is_some_and(|old|old!=q){
                return Err(fail("conflicting case in package paths"));
            }
            current=q.rsplit_once('/').map(|(head,_)|head);
        }
    }
    let member_files:BTreeSet<String>=members.keys().map(|p|p.to_ascii_lowercase()).collect();
    for member in &seen{
        let mut path=member.as_str();
        while let Some((parent,_))=path.rsplit_once('/'){
            if parent=="manifest.json"||parent.strip_prefix("payload/").is_some_and(|parent|member_files.contains(parent)){
                return Err(fail("file/directory conflict"));
            }
            path=parent;
        }
    }
    Ok(m)
}
fn checked_copy(input:&mut (impl Read + ?Sized),mut output:Option<File>,entry:&Entry)->R<()>{
    let mut h=Sha256::new();let mut total=0u64;let mut buf=[0u8;65536];
    loop{
        let n=input.read(&mut buf)?;if n==0{break}
        total=total.checked_add(n as u64).filter(|v|*v<=entry.size).ok_or_else(||fail("entry length exceeded"))?;
        h.update(&buf[..n]);
        if let Some(o)=&mut output{o.write_all(&buf[..n])?}
    }
    if total!=entry.size||!format!("{:x}",h.finalize()).eq_ignore_ascii_case(&entry.sha256){
        return Err(fail("per-file SHA-256 mismatch"));
    }
    if let Some(o)=output{o.sync_all()?}
    Ok(())
}
fn output_file(root:&Path,path:&str)->R<File>{
    let target=root.join(norm(path)?);
    no_links(&target)?;
    fs::create_dir_all(target.parent().ok_or_else(||fail("missing stage parent"))?)?;
    no_links(&target)?;
    Ok(OpenOptions::new().create_new(true).write(true).share_mode(0).open(target)?)
}
pub(crate) fn drain_product(reader:&mut ArchiveReader<File>,m:&ShadowplayManifest,stage:Option<&Path>)->R<()>{
    let mut remaining:BTreeMap<String,&Entry>=m.entries.iter().map(|e|(format!("payload/{}",e.path),e)).collect();
    reader.for_each_entries(|entry,input|{
        if entry.is_directory{return Ok(true)}
        let name=entry.name.replace('\\',"/");
        if name=="manifest.json"{return Ok(true)}
        let e=remaining.remove(&name).ok_or_else(||Error::Other("unexpected product member".into()))?;
        let output=if let Some(root)=stage{Some(output_file(root,&e.path).map_err(as_7z)?)}else{None};
        checked_copy(input,output,e).map_err(as_7z)?;
        Ok(true)
    })?;
    if !remaining.is_empty(){return Err(fail("product archive incomplete"))}
    Ok(())
}

/// Verify a complete product archive against an independently authenticated
/// digest + requested channel/version. This does not establish account access.
pub fn verify_shadowplay_package(archive:&Path,trusted_archive_sha:&str,channel:&str,release:&str)->R<ShadowplayManifest>{
    let mut reader=product_reader(archive,trusted_archive_sha)?;
    let m=read_product_manifest(&mut reader,channel,release)?;
    drain_product(&mut reader,&m,None)?;
    Ok(m)
}

fn validate_base(receipt:&GlobalReceipt,product:&ShadowplayManifest,trusted_base_archive_sha:&str)->R<u64>{
    if !valid_digest(trusted_base_archive_sha)||receipt.schema!=1||
       receipt.channel!="GLOBAL"||!valid_digest(&receipt.archive_sha256)||
       !receipt.archive_sha256.eq_ignore_ascii_case(trusted_base_archive_sha)||
       receipt.manifest.release!=product.required_base_version {
        return Err(fail("trusted installed GLOBAL base does not match required version/digest"));
    }
    let bytes=validate(&receipt.manifest)?;
    let mut keys=BTreeSet::new();
    for e in &receipt.manifest.entries{
        let p=canonical_path(&e.path)?;
        if !p.is_ascii()||!base_file(&p)||!keys.insert(p){return Err(fail("GLOBAL receipt contains non-base or duplicate file"))}
    }
    if keys.contains("next container/next container user bootstrap.exe") != keys.contains("next container/startup_task_policy.ps1") {
        return Err(fail("Incomplete restricted worker base pair"));
    }
    if REQUIRED_BASE.iter().any(|r|!keys.contains(*r)){
        return Err(fail("GLOBAL base missing required Launcher/Runtime/account files"));
    }
    if runtime_fingerprint(&receipt.manifest.entries)?!=product.runtime_fingerprint{
        return Err(fail("installed Runtime fingerprint differs from product release"));
    }
    Ok(bytes)
}
fn expected_layout(entries:&[Entry],receipt:bool)->R<(BTreeSet<String>,BTreeSet<String>)>{
    let mut files=BTreeSet::new();let mut dirs=BTreeSet::new();
    for e in entries{
        let p=canonical_path(&e.path)?;
        if !files.insert(p.clone()){return Err(fail("component partitions overlap"))}
        let mut part=p.as_str();
        while let Some((parent,_))=part.rsplit_once('/'){dirs.insert(parent.to_string());part=parent}
    }
    if receipt{files.insert(OWNER.into());files.insert(RECORD.into());}
    if files.iter().any(|f|dirs.contains(f)){return Err(fail("partition file/directory collision"))}
    Ok((files,dirs))
}
fn inventory(root:&Path,at:&Path,files:&mut BTreeSet<String>,dirs:&mut BTreeSet<String>)->R<()>{
    no_links(at)?;
    for child in fs::read_dir(at)?{
        let child=child?;let path=child.path();no_links(&path)?;
        let m=fs::symlink_metadata(&path)?;
        let raw=path.strip_prefix(root)?.to_str().ok_or_else(||fail("non-Unicode installed path"))?.replace('\\',"/");
        let key=if raw.eq_ignore_ascii_case(OWNER)||raw.eq_ignore_ascii_case(RECORD)||raw.eq_ignore_ascii_case(BUILD_RECORD)||raw.eq_ignore_ascii_case("ro.build"){raw.to_ascii_lowercase()}else{canonical_path(&raw)?};
        if m.is_dir(){
            if !dirs.insert(key){return Err(fail("duplicate installed directory"))}
            inventory(root,&path,files,dirs)?;
        }else if m.is_file(){
            if !files.insert(key){return Err(fail("duplicate installed file"))}
        }else{return Err(fail("unsupported installed file type"))}
    }
    Ok(())
}
fn verify_layout(root:&Path,entries:&[Entry])->R<()>{
    let expected=expected_layout(entries,true)?;
    let mut actual=(BTreeSet::new(),BTreeSet::new());
    inventory(root,root,&mut actual.0,&mut actual.1)?;
    if actual!=expected{return Err(fail("unknown or missing files/directories in installed image"))}
    Ok(())
}
 fn verify_layout_with_identity(root:&Path,entries:&[Entry],sealed:bool)->R<()>{
 let mut expected=expected_layout(entries,true)?;if sealed{expected.0.insert("ro.build".into());}
 let mut actual=(BTreeSet::new(),BTreeSet::new());inventory(root,root,&mut actual.0,&mut actual.1)?;
 if actual!=expected{return Err(fail("unknown or missing files/directories in installed image"))}Ok(())
 }
 pub(crate) trait IdentityTransition {
 fn check_old(&self,base:&Path)->R<()>;
 fn prepare(&self,base:&Path,txn:&Path,base_record:&[u8],build_record:&[u8])->R<()>;
 fn check_new_stage(&self,txn:&Path)->R<()>;
 }
fn write_new(root:&Path,name:&str,bytes:&[u8])->R<()>{
    let path=root.join(name);no_links(&path)?;
    let mut file=OpenOptions::new().create_new(true).write(true).share_mode(0).open(path)?;
    file.write_all(bytes)?;file.sync_all()?;Ok(())
}
fn verify_file(root:&Path,e:&Entry)->R<()>{
    let mut f=read_file_locked(&root.join(norm(&e.path)?))?;
    if f.metadata()?.len()!=e.size{return Err(fail("component file size mismatch"))}
    checked_copy(&mut f,None,e)
}
fn canonical_stage_path(stage:&Path)->R<PathBuf>{
    if !stage.is_absolute()||stage.file_name().is_none(){return Err(fail("explicit absolute stage path required"))}
    no_links(stage)?;
    let parent=stage.parent().ok_or_else(||fail("staging parent required"))?.canonicalize()?;
    no_links(&parent)?;
    let dest=parent.join(stage.file_name().unwrap());
    if fs::symlink_metadata(&dest).is_ok(){return Err(fail("stage must not exist"))}
    Ok(dest)
}
fn enough_space(parent:&Path,bytes:u64)->R<()>{
    let path:Vec<u16>=parent.as_os_str().encode_wide().chain(Some(0)).collect();let mut free=0u64;
    let ok=unsafe{windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(path.as_ptr(),&mut free,std::ptr::null_mut(),std::ptr::null_mut())};
    if ok==0{return Err(io::Error::last_os_error().into())}
    if free<bytes.saturating_add(16*1024*1024){return Err(fail("insufficient space for composite stage"))}
    Ok(())
}

/// Assemble a new composite stage without fetching Runtime, copying every
/// trusted GLOBAL base entry through a held handle and verifying its SHA.
/// The exact GLOBAL receipt + owner marker are copied unchanged; this is NOT
/// a replacement of the installed root or a new committed install record.
/// The caller's later transaction must record the product receipt separately,
/// under the update lock, after authorization and independent revalidation.
/// Fails closed for legacy full image or existing product installations until
/// a separate, authenticated component migration/upgrade policy is implemented.
pub fn stage_shadowplay_package(
    archive:&Path,trusted_archive_sha:&str,channel:&str,release:&str,
    base_root:&Path,trusted_base_archive_sha:&str,stage:&Path,
)->R<CompositeStageReport>{
    let mut reader=product_reader(archive,trusted_archive_sha)?;
    let product=read_product_manifest(&mut reader,channel,release)?;
    if !base_root.is_absolute(){return Err(fail("explicit absolute base path required"))}
    no_links(base_root)?;
    let base=base_root.canonicalize()?;no_links(&base)?;
    let stage=canonical_stage_path(stage)?;
    let archive_path=archive.canonicalize()?;
    if stage.starts_with(&base)||base.starts_with(&stage)||archive_path.starts_with(&base)||archive_path.starts_with(&stage){
        return Err(fail("archive/stage overlaps installed GLOBAL base"));
    }
    let mut owner_handle=read_file_locked(&base.join(OWNER))?;
    let owner=bounded(&mut owner_handle,512)?;
    if owner!=OWNER_TEXT{return Err(fail("unverified GLOBAL owner marker"))}
    let mut receipt_handle=read_file_locked(&base.join(RECORD))?;
    let receipt_bytes=bounded(&mut receipt_handle,MAX_RECEIPT)?;
    let receipt:GlobalReceipt=serde_json::from_slice(&receipt_bytes)?;
    let base_bytes=validate_base(&receipt,&product,trusted_base_archive_sha)?;
    let product_bytes=validate_product(&product,channel,release)?;
    let bytes=base_bytes.checked_add(product_bytes).filter(|v|*v<=LIMIT).ok_or_else(||fail("composite stage exceeds size limit"))?;
    let mut all=receipt.manifest.entries.clone();all.extend_from_slice(&product.entries);
    expected_layout(&all,true)?;
    verify_layout(&base,&receipt.manifest.entries)?;
    enough_space(stage.parent().unwrap(),bytes)?;
    fs::create_dir(&stage)?;
    for e in &receipt.manifest.entries{
        let mut source=read_file_locked(&base.join(norm(&e.path)?))?;
        if source.metadata()?.len()!=e.size{return Err(fail("installed GLOBAL base file changed"))}
        checked_copy(&mut source,Some(output_file(&stage,&e.path)?),e)?;
    }
    drain_product(&mut reader,&product,Some(&stage))?;
    // The base receipt never becomes a product record and cannot be supplied by
    // a product archive. An external authorized installer must commit a separate
    // product receipt before considering the composite installation complete.
    write_new(&stage,OWNER,&owner)?;
    write_new(&stage,RECORD,&receipt_bytes)?;
    verify_layout(&stage,&all)?;
    for e in &all{verify_file(&stage,e)?}
    // Detect unowned additions/removals or base content changes during staging.
    verify_layout(&base,&receipt.manifest.entries)?;
    for e in &receipt.manifest.entries{verify_file(&base,e)?}
    let runtime_files_reused=receipt.manifest.entries.iter().filter(|e|e.path.to_ascii_lowercase().starts_with("runtime/")).count();
    Ok(CompositeStageReport{
        stage,base_archive_sha256:receipt.archive_sha256,base_files_reused:receipt.manifest.entries.len(),
        runtime_files_reused,base_manifest:receipt.manifest,product_archive_sha256:trusted_archive_sha.to_ascii_lowercase(),
        product_files:product.entries.len(),product_manifest:product,bytes,
    })
}


// Independent committed build record. Global ownership remains in RECORD.
const BUILD_RECORD:&str=".next-build-install.json";
const LOCK:&str=".next-image-install.lock";
const JOURNAL:&str="transaction.log";
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildReceipt {
    pub schema:u32,
    pub channel:String,
    pub archive_sha256:String,
    pub base_archive_sha256:String,
    pub manifest:ShadowplayManifest,
}
#[derive(Debug,Serialize)]
pub struct CombinedInstallReport {
    pub channel:String,
    pub release:String,
    pub base_archive_sha256:String,
    pub product_archive_sha256:String,
    pub base_files:usize,
    pub product_files:usize,
    pub bytes:u64,
    pub backup:Option<PathBuf>,
    pub transaction:PathBuf,
}
fn empty_root(root:&Path)->R<bool>{
    no_links(root)?;
    match fs::symlink_metadata(root){
        Ok(meta)=>{
            if !meta.is_dir()||meta.file_attributes()&0x400!=0||fs::read_dir(root)?.next().is_some(){
                return Err(fail("existing nonempty/unowned target requires authenticated updater"));
            }
            Ok(true)
        },
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),
        Err(e)=>Err(e.into()),
    }
}
fn log_state(journal:&mut File,state:&str)->R<()>{
    writeln!(journal,"{state}")?;journal.sync_all()?;Ok(())
}
fn composite_layout(root:&Path,entries:&[Entry])->R<()>{
    let mut expected=expected_layout(entries,true)?;
    expected.0.insert(BUILD_RECORD.into());
    let mut actual=(BTreeSet::new(),BTreeSet::new());
    inventory(root,root,&mut actual.0,&mut actual.1)?;
    if actual!=expected{return Err(fail("composite installed file/directory inventory mismatch"))}
    Ok(())
}
fn verify_record_exact(root:&Path,name:&str,expected:&[u8],cap:u64)->R<()>{
    let mut f=read_file_locked(&root.join(name))?;
    if bounded(&mut f,cap)?!=expected{return Err(fail("installed record changed"))}
    Ok(())
}
fn verify_committed_image(root:&Path,all:&[Entry],base_record:&[u8],build_record:&[u8])->R<()>{
    composite_layout(root,all)?;
    verify_record_exact(root,OWNER,OWNER_TEXT,512)?;
    verify_record_exact(root,RECORD,base_record,MAX_RECEIPT)?;
    verify_record_exact(root,BUILD_RECORD,build_record,MAX_RECEIPT)?;
    for e in all{verify_file(root,e)?}
    Ok(())
}
/// Install an independently pinned GLOBAL launcher archive and ShadowPlay
/// component archive as one CLEAN transaction. Both archive digests and channel
/// version pins must already be authenticated by the caller. This function
/// assembles files only; it never confers account entitlement, elevates, changes
/// SCM/process state, or launches payload executables. The caller must provide
/// a protected same-volume parent, ensure clean-install SCM safety, and perform
/// read-only compatibility checks in precheck/postcheck. A separate authenticated
/// updater is mandatory for every existing nonempty installation.
///
/// Failure before promotion leaves a new/empty root unchanged. Promotion or
/// postcheck failure rolls back, retaining a journal and any failed stage.
/// If rollback itself fails, the lock and journal remain for manual recovery.
pub fn install_combined_clean_checked<P,F>(
    base_archive:&Path,base_sha:&str,base_version:&str,
    build_archive:&Path,build_sha:&str,channel:&str,release:&str,root:&Path,
    precheck:P,postcheck:F,
)->R<CombinedInstallReport>
where P:FnOnce(&Path)->R<()>,F:FnOnce(&Path)->R<()> {
    if !root.is_absolute()||root.file_name().is_none()||!valid_digest(base_sha)||!valid_digest(build_sha)||!v_ok(base_version){
        return Err(fail("explicit clean destination and trusted release pins required"));
    }
    no_links(root)?;no_links(base_archive)?;no_links(build_archive)?;
    let parent=root.parent().ok_or_else(||fail("clean install parent required"))?.canonicalize()?;
    no_links(&parent)?;
    let root=parent.join(root.file_name().unwrap());
    let base_path=base_archive.canonicalize()?;let build_path=build_archive.canonicalize()?;
    if base_path.starts_with(&root)||build_path.starts_with(&root)||base_path==build_path{
        return Err(fail("archive/destination overlap"));
    }
    // Fail cheaply before locking/reading archives; revalidate after lock too.
    empty_root(&root)?;
    let lock_path=parent.join(LOCK);no_links(&lock_path)?;
    let lock=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&lock_path)?;
    let mut recovery_required=false;
    let result=(||->R<CombinedInstallReport>{
        let initially_exists=empty_root(&root)?;
        let mut reader=product_reader(&build_path,build_sha)?;
        let product=read_product_manifest(&mut reader,channel,release)?;
        if product.required_base_version!=base_version{
            return Err(fail("product requires another Launcher base release"));
        }
        let txn=super::unique(&parent,"image-transaction")?;
        let image=txn.join("image");
        let backup=txn.join("previous-empty");
        let mut journal=OpenOptions::new().create_new(true).append(true).share_mode(1).open(txn.join(JOURNAL))?;
        log_state(&mut journal,"STAGING")?;
        let staging=(||->R<(GlobalReceipt,Vec<Entry>,Vec<u8>,Vec<u8>,u64)>{
            let meta=super::package7z::read_next_package(&base_path,base_sha,Some(&image))?;
            if meta.build!="GLOBAL"||meta.version!=base_version{
                return Err(fail("base archive is not the pinned GLOBAL release"));
            }
            let mut base_entries=vec![];
            super::walk(&image,&image,&mut base_entries)?;
            base_entries.sort_by(|a,b|a.path.cmp(&b.path));
            if base_entries.len()!=meta.image_files || base_entries.iter().map(|e|e.size).sum::<u64>()!=meta.image_bytes{
                return Err(fail("GLOBAL extracted inventory mismatch"));
            }
            let base=GlobalReceipt{
                schema:1,channel:"GLOBAL".into(),archive_sha256:base_sha.to_ascii_lowercase(),
                manifest:Manifest{schema_version:1,product:"ShadowPlay NEXT".into(),release:base_version.into(),entries:base_entries},
            };
            let base_bytes=validate_base(&base,&product,base_sha)?;
            let product_bytes=validate_product(&product,channel,release)?;
            let bytes=base_bytes.checked_add(product_bytes).filter(|v|*v<=LIMIT).ok_or_else(||fail("combined image exceeds limit"))?;
            let mut all=base.manifest.entries.clone();all.extend_from_slice(&product.entries);
            expected_layout(&all,true)?;
            let base_record=serde_json::to_vec(&base)?;
            write_new(&image,OWNER,OWNER_TEXT)?;
            write_new(&image,RECORD,&base_record)?;
            verify_layout(&image,&base.manifest.entries)?;
            enough_space(&parent,product_bytes)?;
            log_state(&mut journal,"STAGING")?;
            drain_product(&mut reader,&product,Some(&image))?;
            // Build receipt is generated by the installer, never extracted
            // from a product archive. Verify full inventory and content first.
            verify_layout(&image,&all)?;
            for e in &all{verify_file(&image,e)?}
            let build_record=serde_json::to_vec(&BuildReceipt{
                schema:1,channel:channel.into(),archive_sha256:build_sha.to_ascii_lowercase(),
                base_archive_sha256:base_sha.to_ascii_lowercase(),manifest:product.clone(),
            })?;
            if base_record.len() as u64>MAX_RECEIPT||build_record.len() as u64>MAX_RECEIPT{
                return Err(fail("generated receipt exceeds size limit"));
            }
            write_new(&image,BUILD_RECORD,&build_record)?;
            precheck(&image)?;
            verify_committed_image(&image,&all,&base_record,&build_record)?;
            Ok((base,all,base_record,build_record,bytes))
        })();
        let (base,all,base_record,build_record,bytes)=match staging{
            Ok(v)=>v,
            Err(e)=>{let _=log_state(&mut journal,"PREPARE_FAILED");return Err(e)}
        };
        log_state(&mut journal,"PREPARED")?;
        if empty_root(&root)?!=initially_exists{
            let _=log_state(&mut journal,"TARGET_CHANGED");
            return Err(fail("clean destination changed during staging"));
        }
        if initially_exists{
            log_state(&mut journal,"MOVING_PREVIOUS")?;
            fs::rename(&root,&backup)?;
        }
        let promote=(||->R<()>{
            log_state(&mut journal,"PROMOTING")?;
            fs::rename(&image,&root)?;
            Ok(())
        })();
        if let Err(e)=promote{
            if initially_exists && fs::rename(&backup,&root).is_err(){
                recovery_required=true;let _=log_state(&mut journal,"RECOVERY_REQUIRED");return Err(e)
            }
            let _=log_state(&mut journal,"ROLLED_BACK");return Err(e)
        }
        let finish=(||->R<()>{
            log_state(&mut journal,"PROMOTED")?;
            verify_committed_image(&root,&all,&base_record,&build_record)?;
            postcheck(&root)?;
            // Callbacks are required read-only. Double-check receipts/layout
            // and every file after callback before reporting success.
            verify_committed_image(&root,&all,&base_record,&build_record)?;
            log_state(&mut journal,"VERIFIED")?;
            Ok(())
        })();
        if let Err(e)=finish{
            if fs::rename(&root,txn.join("failed-image")).is_err() || initially_exists && fs::rename(&backup,&root).is_err(){
                recovery_required=true;let _=log_state(&mut journal,"RECOVERY_REQUIRED");return Err(e)
            }
            let _=log_state(&mut journal,"ROLLED_BACK");return Err(e)
        }
        Ok(CombinedInstallReport{
            channel:channel.into(),release:release.into(),base_archive_sha256:base.archive_sha256,
            product_archive_sha256:build_sha.to_ascii_lowercase(),base_files:base.manifest.entries.len(),product_files:product.entries.len(),bytes,
            backup:if initially_exists{Some(backup)}else{None},transaction:txn,
        })
    })();
    drop(lock);
    if recovery_required{
        return Err(io::Error::other(format!("combined-install recovery required; retain lock and journal in {}",parent.display())).into());
    }
    fs::remove_file(&lock_path)?;
    result
}


#[derive(Debug,Serialize)]
pub struct BuildInstallReport {
    pub channel:String,
    pub release:String,
    pub base_archive_sha256:String,
    pub product_archive_sha256:String,
    pub base_files:usize,
    pub product_files:usize,
    pub runtime_files_reused:usize,
    pub bytes:u64,
    pub transaction:PathBuf,
}
pub(crate) const PRODUCT_MOVES:&[&str]=&[
    "Load Broker","NEXT Adapter","NEXT Capture","NEXT Graphics",
    "Overlay On-Screen Control","NEXT Container/NEXT SPHelper.exe",
];
fn unoccupied(path:&Path)->R<()>{
    no_links(path)?;
    match fs::symlink_metadata(path){
        Ok(_)=>Err(fail("product destination already exists")),
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e.into()),
    }
}
fn move_new(from:&Path,to:&Path)->R<()>{
    no_links(from)?;unoccupied(to)?;
    let a:Vec<u16>=from.as_os_str().encode_wide().chain(Some(0)).collect();
    let b:Vec<u16>=to.as_os_str().encode_wide().chain(Some(0)).collect();
    // No MOVEFILE_REPLACE_EXISTING or COPY_ALLOWED: same-volume rename, no
    // overwrite even if a conflicting destination appears after validation.
    let ok=unsafe{
        windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(),b.as_ptr(),0x8)
    };
    if ok==0{return Err(io::Error::last_os_error().into())}
    Ok(())
}
fn product_stage_layout(stage:&Path,entries:&[Entry])->R<()>{
    let expected=expected_layout(entries,false)?;
    let mut actual=(BTreeSet::new(),BTreeSet::new());
    inventory(stage,stage,&mut actual.0,&mut actual.1)?;
    if expected!=actual{return Err(fail("product-only stage inventory mismatch"))}
    Ok(())
}
/// Install the FIRST independently authenticated product component into an
/// existing verified GLOBAL-only install. No Launcher, Runtime, owner/base
/// receipt, core NEXT Container files or account data move or change. Reuses
/// installed Runtime without fetching or copying it; only product files are
/// staged, then promoted via same-volume no-replace renames.
///
/// The caller must authenticate BOTH archive pins and independently validate
/// account access / authorized release handoff. It must hold a trusted protected
/// parent/root and ensure the product runtime is not active on the GLOBAL base.
/// This function has no network, service/process operations or elevation.
/// Both callbacks receive the installed root and MUST be read-only: precheck is
/// before any product promotion, postcheck is after product promotion but
/// before writing the build receipt. No execution is authorized merely by
/// staged files or public feed metadata.
///
/// A successful build receipt is published last; earlier failures roll back
/// only exact newly moved paths. If rollback or post-commit journaling fails,
/// retain the lock/journal and require explicit recovery. Subsequent upgrades
/// of a previously installed product require a separate authenticated updater.
pub fn install_build_into_global_checked<P,F>(
    build_archive:&Path,build_sha:&str,channel:&str,release:&str,
    root:&Path,trusted_base_archive_sha:&str,precheck:P,postcheck:F,
)->R<BuildInstallReport>
where P:FnOnce(&Path)->R<()>,F:FnOnce(&Path)->R<()> {
    install_build_into_global_core(build_archive,build_sha,channel,release,root,trusted_base_archive_sha,precheck,postcheck,None)
}

pub(crate) fn install_build_into_global_core<P,F>(
    build_archive:&Path,build_sha:&str,channel:&str,release:&str,
    root:&Path,trusted_base_archive_sha:&str,precheck:P,postcheck:F,identity:Option<&dyn IdentityTransition>,
)->R<BuildInstallReport>
where P:FnOnce(&Path)->R<()>,F:FnOnce(&Path)->R<()> {
    if !root.is_absolute()||root.file_name().is_none()||!valid_digest(build_sha)||!valid_digest(trusted_base_archive_sha){
        return Err(fail("explicit GLOBAL destination and trusted archive pins required"));
    }
    no_links(root)?;no_links(build_archive)?;
    let base=root.canonicalize()?;no_links(&base)?;
    let parent=base.parent().ok_or_else(||fail("GLOBAL parent required"))?;
    let build_path=build_archive.canonicalize()?;
    if build_path.starts_with(&base){return Err(fail("archive must be outside GLOBAL install"))}
    let lock_path=parent.join(LOCK);no_links(&lock_path)?;
    let lock=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&lock_path)?;
    let mut recovery_required=false;
    let result=(||->R<BuildInstallReport>{
        let mut reader=product_reader(&build_path,build_sha)?;
        let product=read_product_manifest(&mut reader,channel,release)?;
        let mut owner_handle=read_file_locked(&base.join(OWNER))?;
        let owner=bounded(&mut owner_handle,512)?;
        if owner!=OWNER_TEXT{return Err(fail("unverified GLOBAL owner marker"))}
        let mut base_handle=read_file_locked(&base.join(RECORD))?;
        let base_record=bounded(&mut base_handle,MAX_RECEIPT)?;
        let receipt:GlobalReceipt=serde_json::from_slice(&base_record)?;
        let base_bytes=validate_base(&receipt,&product,trusted_base_archive_sha)?;
        let product_bytes=validate_product(&product,channel,release)?;
        base_bytes.checked_add(product_bytes).filter(|v|*v<=LIMIT).ok_or_else(||fail("installed combined image exceeds limit"))?;
        let mut all=receipt.manifest.entries.clone();all.extend_from_slice(&product.entries);
        expected_layout(&all,true)?;
        // A previous product receipt OR unowned product files causes fail-closed
        // refusal before creating or promoting any stage.
        unoccupied(&base.join(BUILD_RECORD))?;
        verify_layout_with_identity(&base,&receipt.manifest.entries,identity.is_some())?;if let Some(i)=identity{i.check_old(&base)?;}
        for e in &receipt.manifest.entries{verify_file(&base,e)?}
        for rel in PRODUCT_MOVES{unoccupied(&base.join(norm(rel)?))?}
        enough_space(parent,product_bytes)?;
        let txn=super::unique(parent,"image-transaction")?;
        let image=txn.join("image");
        let mut journal=OpenOptions::new().create_new(true).append(true).share_mode(1).open(txn.join(JOURNAL))?;
        log_state(&mut journal,"STAGING")?;
        let prepared=(||->R<Vec<u8>>{
            fs::create_dir(&image)?;
            drain_product(&mut reader,&product,Some(&image))?;
            product_stage_layout(&image,&product.entries)?;
            for e in &product.entries{verify_file(&image,e)?}
            let build_record=serde_json::to_vec(&BuildReceipt{
                schema:1,channel:channel.into(),archive_sha256:build_sha.to_ascii_lowercase(),
                base_archive_sha256:trusted_base_archive_sha.to_ascii_lowercase(),manifest:product.clone(),
            })?;
            if build_record.len() as u64>MAX_RECEIPT{return Err(fail("generated build receipt exceeds limit"))}
            write_new(&txn,BUILD_RECORD,&build_record)?;if let Some(i)=identity{i.prepare(&base,&txn,&base_record,&build_record)?;}
            precheck(&base)?;
            // Recheck base and staged product after callback. No state in
            // user-writable locations or different base roots is consulted.
            verify_layout_with_identity(&base,&receipt.manifest.entries,identity.is_some())?;if let Some(i)=identity{i.check_old(&base)?;}
            for e in &receipt.manifest.entries{verify_file(&base,e)?}
            product_stage_layout(&image,&product.entries)?;
            for e in &product.entries{verify_file(&image,e)?}
            for rel in PRODUCT_MOVES{unoccupied(&base.join(norm(rel)?))?}
            unoccupied(&base.join(BUILD_RECORD))?;
            Ok(build_record)
        })();
        let build_record=match prepared{
            Ok(b)=>b,Err(e)=>{let _=log_state(&mut journal,"PREPARE_FAILED");return Err(e)}
        };
        log_state(&mut journal,"PREPARED")?;
        let mut moved:Vec<(PathBuf,PathBuf)>=vec![];let mut retired=false;let mut build_committed=false;
        let promote=(||->R<()>{
            log_state(&mut journal,"PROMOTING")?;if let Some(i)=identity{i.check_old(&base)?;i.check_new_stage(&txn)?;log_state(&mut journal,"RETIRE_SEALED_IDENTITY_INTENT")?;move_new(&base.join("ro.build"),&txn.join("previous-ro.build"))?;retired=true;log_state(&mut journal,"OLD_IDENTITY_RETIRED")?;}
            for rel in PRODUCT_MOVES{
                let path=norm(rel)?;
                let from=image.join(&path);let to=base.join(&path);
                // Persist the intent, so a crash between move and completion
                // is recoverable using exact source/target paths in this journal.
                log_state(&mut journal,&format!("MOVE_INTENT {rel}"))?;
                move_new(&from,&to)?;
                moved.push((from,to));
                log_state(&mut journal,&format!("MOVED {rel}"))?;
            }
            log_state(&mut journal,"PROMOTED")?;
            verify_layout(&base,&all)?;
            for e in &all{verify_file(&base,e)?}
            verify_record_exact(&base,OWNER,&owner,512)?;
            verify_record_exact(&base,RECORD,&base_record,MAX_RECEIPT)?;
            postcheck(&base)?;
            // Callback may only inspect. A newly foreign file or a corrupted
            // managed file blocks receipt publication and triggers rollback.
            verify_layout(&base,&all)?;
            for e in &all{verify_file(&base,e)?}
            verify_record_exact(&base,OWNER,&owner,512)?;
            verify_record_exact(&base,RECORD,&base_record,MAX_RECEIPT)?;
            verify_record_exact(&txn,BUILD_RECORD,&build_record,MAX_RECEIPT)?;
            // Persist readiness BEFORE the single commit rename; this marker
            // plus the authenticated build receipt identifies a committed
            // image even if journaling fails after publication.
            log_state(&mut journal,"RECEIPT_READY")?;
            move_new(&txn.join(BUILD_RECORD),&base.join(BUILD_RECORD))?;build_committed=true;if let Some(i)=identity{i.check_new_stage(&txn)?;log_state(&mut journal,"SEALED_IDENTITY_READY")?;move_new(&txn.join("ro.build"),&base.join("ro.build"))?;}
            Ok(())
        })();
        if let Err(e)=promote{
            let mut restored=true;if build_committed&&(verify_record_exact(&base,BUILD_RECORD,&build_record,MAX_RECEIPT).is_err()||move_new(&base.join(BUILD_RECORD),&txn.join(BUILD_RECORD)).is_err()){restored=false;}
            for(from,to) in moved.iter().rev(){
                if move_new(to,from).is_err(){restored=false}
            }
            if retired&&restored&&move_new(&txn.join("previous-ro.build"),&base.join("ro.build")).is_err(){restored=false;}if !restored{
                recovery_required=true;let _=log_state(&mut journal,"RECOVERY_REQUIRED");return Err(e)
            }
            // The source GLOBAL receipt/marker are never moved or replaced.
            // If an external modification occurred, do not erase it.
            if verify_layout_with_identity(&base,&receipt.manifest.entries,identity.is_some()).is_err(){
                let _=log_state(&mut journal,"ROLLED_BACK_WITH_EXTERNAL_CHANGE");
            }else{let _=log_state(&mut journal,"ROLLED_BACK");}
            return Err(e)
        }
        // Receipt is the commit point and must remain last as far as installed
        // files are concerned. Never remove a committed receipt or product files
        // after it may permit a newly authorized runtime to start.
        if log_state(&mut journal,"VERIFIED").is_err(){
            recovery_required=true;
            return Err(fail("receipt committed but journal update failed; retain transaction lock"));
        }
        let runtime_files_reused=receipt.manifest.entries.iter().filter(|e|e.path.to_ascii_lowercase().starts_with("runtime/")).count();
        Ok(BuildInstallReport{
            channel:channel.into(),release:release.into(),base_archive_sha256:receipt.archive_sha256,
            product_archive_sha256:build_sha.to_ascii_lowercase(),base_files:receipt.manifest.entries.len(),
            product_files:product.entries.len(),runtime_files_reused,bytes:product_bytes,transaction:txn,
        })
    })();
    drop(lock);
    if recovery_required{
        return Err(io::Error::other(format!("component-install recovery required; retain lock and journal in {}",parent.display())).into());
    }
    fs::remove_file(&lock_path)?;
    result
}


/// Immutable authenticated predecessor identity. Receipt SHA is over the
/// exact canonical BuildReceipt bytes emitted by the predecessor installer.
/// It must come from a trusted release profile, not from the installed file.
#[derive(Clone,Debug)]
pub struct PreviousBuildPin<'a> {
    pub release: &'a str,
    pub archive_sha256: &'a str,
    pub receipt_sha256: &'a str,
}
fn version_tuple(v:&str)->R<[u16;4]>{
    if !v_ok(v){return Err(fail("invalid numeric build version"))}
    let parts=v.split('.').map(str::parse::<u16>).collect::<Result<Vec<_>,_>>()?;
    parts.try_into().map_err(|_|fail("invalid numeric build version"))
}
fn digest_matches(bytes:&[u8],expected:&str)->bool{
    valid_digest(expected)&&format!("{:x}",Sha256::digest(bytes)).eq_ignore_ascii_case(expected)
}

/// Replace an authenticated same-channel Build while preserving Global and
/// Runtime. Caller must authenticate both old/new pins and hold an exclusive
/// runtime launch/quiescence interlock throughout transaction and recovery.
/// Merely seeing a stopped service or idle process is insufficient. This
/// filesystem primitive never stops processes, launches files, or changes SCM.
/// All callbacks are read-only: quiescent is repeated at mutation boundaries;
/// precheck and postcheck check compatibility before receipt publication.
/// A crash leaves a durable lock/journal. Never continue an update against an
/// unresolved recovery root. A successful update preserves verified old Build
/// in a backup outside the installed root. No unowned files are removed.
pub fn update_existing_build_checked<Q,P,F>(
    build_archive:&Path,build_sha:&str,channel:&str,release:&str,
    root:&Path,trusted_base_archive_sha:&str,previous:PreviousBuildPin<'_>,
    mut quiescent:Q,precheck:P,postcheck:F,
)->R<BuildInstallReport>
where Q:FnMut(&Path)->R<()>,P:FnOnce(&Path)->R<()>,F:FnOnce(&Path)->R<()> {
    if !root.is_absolute()||root.file_name().is_none()||!valid_digest(build_sha)||
       !valid_digest(trusted_base_archive_sha)||!valid_digest(previous.receipt_sha256)||
       !valid_digest(previous.archive_sha256)||!channel_ok(channel)||
       version_tuple(release)?<version_tuple(previous.release)?||build_sha.eq_ignore_ascii_case(previous.archive_sha256){
        return Err(fail("same-channel update requires trusted distinct predecessor and release pins; downgrade refused"))
    }
    no_links(root)?;no_links(build_archive)?;
    let base=root.canonicalize()?;no_links(&base)?;
    let parent=base.parent().ok_or_else(||fail("GLOBAL parent required"))?;
    let build_path=build_archive.canonicalize()?;
    if build_path.starts_with(&base){return Err(fail("archive must be outside GLOBAL install"))}
    quiescent(&base)?;
    let lock_path=parent.join(LOCK);no_links(&lock_path)?;
    let lock=OpenOptions::new().create_new(true).write(true).share_mode(0).open(&lock_path)?;
    let mut recovery_required=false;
    let result=(||->R<BuildInstallReport>{
        let mut reader=product_reader(&build_path,build_sha)?;
        let product=read_product_manifest(&mut reader,channel,release)?;
        let mut owner_handle=read_file_locked(&base.join(OWNER))?;
        let owner=bounded(&mut owner_handle,512)?;
        if owner!=OWNER_TEXT{return Err(fail("unverified GLOBAL owner marker"))}
        let mut base_handle=read_file_locked(&base.join(RECORD))?;
        let base_record=bounded(&mut base_handle,MAX_RECEIPT)?;
        let receipt:GlobalReceipt=serde_json::from_slice(&base_record)?;
        let old_record={let mut h=read_file_locked(&base.join(BUILD_RECORD))?;bounded(&mut h,MAX_RECEIPT)?};
        if !digest_matches(&old_record,previous.receipt_sha256){return Err(fail("installed Build receipt does not match trusted predecessor"))}
        let old:BuildReceipt=serde_json::from_slice(&old_record)?;
        if old.schema!=1||old.channel!=channel||!old.archive_sha256.eq_ignore_ascii_case(previous.archive_sha256)||
           !old.base_archive_sha256.eq_ignore_ascii_case(trusted_base_archive_sha){return Err(fail("wrong predecessor channel or archive identity"))}
        validate_product(&old.manifest,channel,previous.release)?;
        let base_bytes=validate_base(&receipt,&product,trusted_base_archive_sha)?;
        validate_base(&receipt,&old.manifest,trusted_base_archive_sha)?;
        let product_bytes=validate_product(&product,channel,release)?;
        base_bytes.checked_add(product_bytes).filter(|v|*v<=LIMIT).ok_or_else(||fail("installed combined image exceeds limit"))?;
        let mut before=receipt.manifest.entries.clone();before.extend_from_slice(&old.manifest.entries);
        let mut after=receipt.manifest.entries.clone();after.extend_from_slice(&product.entries);
        expected_layout(&before,true)?;expected_layout(&after,true)?;
        // Exact layout rejects unknown files in managed partitions instead of
        // deleting saves/configs/caches. User data belongs outside image root.
        verify_committed_image(&base,&before,&base_record,&old_record)?;
        enough_space(parent,product_bytes)?;
        let txn=super::unique(parent,"image-transaction")?;
        let image=txn.join("image");let backup=txn.join("previous-build");
        let mut journal=OpenOptions::new().create_new(true).append(true).share_mode(1).open(txn.join(JOURNAL))?;
        log_state(&mut journal,"STAGING")?;
        let staged=(||->R<Vec<u8>>{
            fs::create_dir(&image)?;fs::create_dir(&backup)?;
            fs::create_dir(backup.join("NEXT Container"))?;
            drain_product(&mut reader,&product,Some(&image))?;
            product_stage_layout(&image,&product.entries)?;
            for e in &product.entries{verify_file(&image,e)?}
            let bytes=serde_json::to_vec(&BuildReceipt{schema:1,channel:channel.into(),archive_sha256:build_sha.to_ascii_lowercase(),base_archive_sha256:trusted_base_archive_sha.to_ascii_lowercase(),manifest:product.clone()})?;
            if bytes.len() as u64>MAX_RECEIPT{return Err(fail("new Build receipt exceeds limit"))}
            write_new(&txn,BUILD_RECORD,&bytes)?;
            precheck(&base)?;
            verify_committed_image(&base,&before,&base_record,&old_record)?;
            product_stage_layout(&image,&product.entries)?;
            for e in &product.entries{verify_file(&image,e)?}
            verify_record_exact(&txn,BUILD_RECORD,&bytes,MAX_RECEIPT)?;
            quiescent(&base)?;
            Ok(bytes)
        })();
        let new_record=match staged{Ok(v)=>v,Err(e)=>{let _=log_state(&mut journal,"PREPARE_FAILED");return Err(e)}};
        log_state(&mut journal,"PREPARED")?;
        let mut old_moved:Vec<(PathBuf,PathBuf)>=vec![];
        let mut new_moved:Vec<(PathBuf,PathBuf)>=vec![];
        let mut old_receipt_moved=false;
        let mut interlock_lost=false;
        let promote=(||->R<()>{
            let mut assert_lease=||->R<()>{match quiescent(&base){Ok(())=>Ok(()),Err(e)=>{interlock_lost=true;Err(e)}}};
            // Withdraw the old authorization receipt before changing payload.
            // Restore or publish a receipt only after exact image verification.
            assert_lease()?;
            log_state(&mut journal,"RETIRE_RECEIPT_INTENT")?;
            move_new(&base.join(BUILD_RECORD),&backup.join(BUILD_RECORD))?;
            old_receipt_moved=true;
            log_state(&mut journal,"OLD_RECEIPT_RETIRED")?;
            for rel in PRODUCT_MOVES{
                assert_lease()?;
                let p=norm(rel)?;let from=base.join(&p);let to=backup.join(&p);
                log_state(&mut journal,&format!("BACKUP_INTENT {rel}"))?;
                move_new(&from,&to)?;old_moved.push((from,to));
                log_state(&mut journal,&format!("BACKED_UP {rel}"))?;
            }
            for rel in PRODUCT_MOVES{
                assert_lease()?;
                let p=norm(rel)?;let from=image.join(&p);let to=base.join(&p);
                log_state(&mut journal,&format!("MOVE_INTENT {rel}"))?;
                move_new(&from,&to)?;new_moved.push((from,to));
                log_state(&mut journal,&format!("MOVED {rel}"))?;
            }
            log_state(&mut journal,"PROMOTED")?;
            verify_layout(&base,&after)?;
            for e in &after{verify_file(&base,e)?}
            verify_record_exact(&base,OWNER,&owner,512)?;
            verify_record_exact(&base,RECORD,&base_record,MAX_RECEIPT)?;
            postcheck(&base)?;
            verify_layout(&base,&after)?;
            for e in &after{verify_file(&base,e)?}
            verify_record_exact(&base,OWNER,&owner,512)?;
            verify_record_exact(&base,RECORD,&base_record,MAX_RECEIPT)?;
            verify_record_exact(&txn,BUILD_RECORD,&new_record,MAX_RECEIPT)?;
            assert_lease()?;
            log_state(&mut journal,"RECEIPT_READY")?;
            move_new(&txn.join(BUILD_RECORD),&base.join(BUILD_RECORD))?;
            Ok(())
        })();
        if let Err(e)=promote{
            // Lost interlock: never mutate more files beneath an active or
            // unknown process; recovery must reacquire the interlock.
            if old_receipt_moved&&interlock_lost{recovery_required=true;let _=log_state(&mut journal,"RECOVERY_REQUIRED");return Err(e)}
            if old_receipt_moved{
                let restored=(||->R<()>{
                    quiescent(&base)?;
                    log_state(&mut journal,"ROLLBACK_INTENT")?;
                    for (from,to) in new_moved.iter().rev(){quiescent(&base)?;move_new(to,from)?;}
                    for (from,to) in old_moved.iter().rev(){quiescent(&base)?;move_new(to,from)?;}
                    verify_layout(&base,&before)?;
                    for item in &before{verify_file(&base,item)?}
                    verify_record_exact(&base,OWNER,&owner,512)?;
                    verify_record_exact(&base,RECORD,&base_record,MAX_RECEIPT)?;
                    verify_record_exact(&backup,BUILD_RECORD,&old_record,MAX_RECEIPT)?;
                    quiescent(&base)?;
                    log_state(&mut journal,"OLD_RECEIPT_READY")?;
                    move_new(&backup.join(BUILD_RECORD),&base.join(BUILD_RECORD))?;
                    log_state(&mut journal,"ROLLED_BACK")?;
                    Ok(())
                })();
                if restored.is_err(){recovery_required=true;let _=log_state(&mut journal,"RECOVERY_REQUIRED");}
            }else{let _=log_state(&mut journal,"PREPARE_FAILED");}
            return Err(e)
        }
        if log_state(&mut journal,"VERIFIED").is_err(){recovery_required=true;return Err(fail("new receipt committed; journal update failed"))}
        Ok(BuildInstallReport{channel:channel.into(),release:release.into(),base_archive_sha256:receipt.archive_sha256,product_archive_sha256:build_sha.to_ascii_lowercase(),base_files:receipt.manifest.entries.len(),product_files:product.entries.len(),runtime_files_reused:receipt.manifest.entries.iter().filter(|e|e.path.to_ascii_lowercase().starts_with("runtime/")).count(),bytes:product_bytes,transaction:txn})
    })();
    drop(lock);
    if recovery_required{return Err(io::Error::other(format!("component update recovery required; retain lock and journal in {}",parent.display())).into())}
    fs::remove_file(&lock_path)?;
    result
}




pub(crate) fn stage_split_product(archive:&Path,sha:&str,channel:&str,release:&str,stage:&Path)->R<ShadowplayManifest>{
 let mut r=product_reader(archive,sha)?; let m=read_product_manifest(&mut r,channel,release)?;drain_product(&mut r,&m,Some(stage))?;Ok(m)
}
