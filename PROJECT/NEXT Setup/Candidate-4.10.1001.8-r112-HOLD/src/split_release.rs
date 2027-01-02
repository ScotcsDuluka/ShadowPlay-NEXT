//! RC097 candidate transport preflight. Verification only; never changes an installed root.
use super::{fail, no_links, validate, Entry, Manifest, R, LIMIT, MANIFEST_LIMIT};
use super::component_package::{runtime_fingerprint,verify_shadowplay_package};
use serde::Deserialize;
use sha2::{Sha256,Digest};
use sevenz_rust2::{ArchiveReader,Password,Error};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,OpenOptions},io::{self,Read,Seek,SeekFrom},path::Path,os::windows::fs::{MetadataExt,OpenOptionsExt}};
const PIN:&str="7c16aca8da7792bdec6eed0d5163eb7dc07dfd56fb29163b0631e621b5a12218";
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Pin {channel:String,filename:String,size_bytes:u64,sha256:String,manifest_sha256:String,files:usize}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Set{schema_version:u32,product:String,release:String,revision:String,runtime_fingerprint:String,roles:BTreeMap<String,Pin>,source_revision:String,source_global_sha256:String,allowed_modes:BTreeMap<String,Vec<String>>}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct RoleManifest{schema_version:u32,package_kind:String,product:String,channel:String,release:String,revision:String,runtime_fingerprint:String,entries:Vec<Entry>}
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn okhash(h:&str)->bool{h.len()==64&&h.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn file(p:&Path)->R<File>{no_links(p)?;let f=OpenOptions::new().read(true).share_mode(1).open(p)?;let m=f.metadata()?;if !m.is_file()||m.file_attributes()&0x400!=0{return Err(fail("nonregular release input"))}Ok(f)}
fn locked_reader(p:&Path,pin:&Pin)->R<ArchiveReader<File>>{
 let mut f=file(p)?;if f.metadata()?.len()!=pin.size_bytes{return Err(fail("role size mismatch"))}let mut h=Sha256::new();io::copy(&mut f,&mut h)?;
 if format!("{:x}",h.finalize())!=pin.sha256{return Err(fail("role SHA-256 mismatch"))}
 f.seek(SeekFrom::Start(0))?;let mut r=ArchiveReader::new_with_memory_limit(f,Password::empty(),512*1024)?;r.set_thread_count(1);Ok(r)
}
fn role_ok(role:&str,path:&str)->bool{
 let p=path.to_ascii_lowercase();
 match role{
 "runtime"=>p.starts_with("runtime/cef/")||p.starts_with("runtime/cef128/"),
 "launcher"=>["launcher.exe","root_package","next container/next container.exe","next container/next container user.exe","next container/next setup provisioner.exe","next container/user_startup.ps1","next container/next container user bootstrap.exe","next container/startup_task_policy.ps1"].contains(&p.as_str())||p.starts_with("next launcher/"),
 _=>false
 }
}
fn verify_base_role(p:&Path,pin:&Pin,role:&str,release:&str,revision:&str,fingerprint:&str,stage:Option<&Path>)->R<Vec<Entry>>{
 let mut r=locked_reader(p,pin)?;let mut paths=BTreeSet::new();let mut members=BTreeMap::new();let mut dirs=BTreeSet::new();let mut nam=None;let mut total=0u64;
 if r.archive().files.len()>100000{return Err(fail("too many role members"))}
 for e in &r.archive().files{
  let name=e.name.replace('\\',"/");super::component_package::canonical_path(&name)?;
  if name.contains('~')||!paths.insert(name.to_ascii_lowercase())||e.is_anti_item||e.windows_attributes&0x400!=0{return Err(fail("duplicate, alias or linked role member"))}
  let typ=(e.windows_attributes>>16)&0o170000;
  if typ!=0&&typ!=if e.is_directory{0o040000}else{0o100000}{return Err(fail("nonregular archive member"))}
  if name=="manifest.json"{if e.is_directory||e.size>MANIFEST_LIMIT{return Err(fail("invalid role manifest"))}nam=Some(e.name.clone());continue}
  if e.is_directory{if name!="payload"&&!name.starts_with("payload/"){return Err(fail("invalid role directory"))}dirs.insert(name);continue}
  let rel=name.strip_prefix("payload/").ok_or_else(||fail("unexpected role member"))?;
  if !role_ok(role,rel){return Err(fail("file outside declared role"))}
  total=total.checked_add(e.size).filter(|x|*x<=LIMIT).ok_or_else(||fail("role payload too large"))?;
  members.insert(rel.to_owned(),e.size);
 }
 let b=r.read_file(&nam.ok_or_else(||fail("missing role manifest"))?)?;
 if sha(&b)!=pin.manifest_sha256{return Err(fail("role manifest hash mismatch"))}
 let m:RoleManifest=serde_json::from_slice(&b)?;
 if m.schema_version!=1||m.package_kind!=role||m.product!="ShadowPlay NEXT"||m.channel!=pin.channel||m.release!=release||m.revision!=revision||m.runtime_fingerprint!=fingerprint||m.entries.len()!=pin.files||members.len()!=pin.files{return Err(fail("role manifest identity mismatch"))}
 validate(&Manifest{schema_version:1,product:m.product,release:m.release,entries:m.entries.clone()})?;
 let mut expected=BTreeMap::new();for e in &m.entries{
 if !okhash(&e.sha256)||!role_ok(role,&e.path)||members.get(&e.path)!=Some(&e.size)||expected.insert(format!("payload/{}",e.path),e).is_some(){return Err(fail("bad role inventory"))}
 }
 check_role_inventory(role,&m.entries,dirs,fingerprint)?;
 r.for_each_entries(|e,input|{
 if e.is_directory||e.name=="manifest.json"{return Ok(true)}
 let n=e.name.replace('\\',"/");let item=expected.remove(&n).ok_or_else(||Error::Other("unexpected role entry".into()))?;
 let mut output=if let Some(root)=stage {let dst=root.join(super::norm(&item.path).map_err(|x|Error::Other(x.to_string().into()))?);no_links(&dst).map_err(|x|Error::Other(x.to_string().into()))?;fs::create_dir_all(dst.parent().ok_or_else(||Error::Other("missing role parent".into()))?)?;no_links(&dst).map_err(|x|Error::Other(x.to_string().into()))?;Some(OpenOptions::new().create_new(true).write(true).share_mode(0).open(dst)?)}else{None};
 let mut h=Sha256::new();let mut count=0u64;let mut b=[0u8;65536];loop{let k=input.read(&mut b)?;if k==0{break}count+=k as u64;if count>item.size{return Err(Error::Other("role oversized".into()))}h.update(&b[..k]);if let Some(ref mut o)=output{std::io::Write::write_all(o,&b[..k])?;}} if let Some(o)=output{o.sync_all()?;}
 if count!=item.size||format!("{:x}",h.finalize())!=item.sha256{return Err(Error::Other("role per-file hash mismatch".into()))}Ok(true)
 })?;
 if !expected.is_empty(){return Err(fail("missing role payload"))}Ok(m.entries)
}
fn set_from(b:&[u8],trusted:&str)->R<Set>{
 if !okhash(trusted)||sha(b)!=trusted{return Err(fail("release-set pin mismatch"))}
 let s:Set=serde_json::from_slice(b)?;
 if s.schema_version!=1||s.product!="ShadowPlay NEXT"||s.release!="4.10.1001.1"||s.revision!="100"||s.source_revision!="100"||!okhash(&s.source_global_sha256)||!okhash(&s.runtime_fingerprint)||s.roles.len()!=2||s.allowed_modes.get("launcher")!=Some(&vec!["launcher".to_string(),"runtime".to_string()])||s.allowed_modes.len()!=1{return Err(fail("release-set identity mismatch"))}
 for (role,channel) in [("launcher","GLOBAL"),("runtime","GLOBAL")]{
 let p=s.roles.get(role).ok_or_else(||fail("missing role pin"))?;
 if p.channel!=channel||p.filename.contains(['/', '\\', ':'])||!p.filename.ends_with(".7z")||!okhash(&p.sha256)||!okhash(&p.manifest_sha256)||p.size_bytes==0||p.files==0{return Err(fail("invalid role pin"))}
 }Ok(s)
}
/// The trusted pin must be embedded in the Setup or authenticated via its verified signature.
/// This candidate verifies only. It never uses a mutable JSON to authorize writes.
fn verify_or_stage(profile:&Path,dir:&Path,mode:&str,stage:Option<&Path>)->R<Vec<Entry>>{
 let mut f=file(profile)?;if f.metadata()?.len()>65536{return Err(fail("profile too large"))}let mut bytes=vec![];f.read_to_end(&mut bytes)?;
 let s=set_from(&bytes,PIN)?;let roles=s.allowed_modes.get(mode).ok_or_else(||fail("unrecognized setup mode"))?;
 // Verify all required sizes / SHA before any decompression or installation.
 for role in roles{
 let p=&s.roles[role];let path=dir.join(&p.filename);
 locked_reader(&path,p).map_err(|e|fail(&format!("{role}: {e}")))?;
 }
 if let Some(root)=stage{no_links(root)?;if root.exists(){return Err(fail("stage already exists"))}fs::create_dir(root)?;} let mut all=vec![];for role in roles{
 let pin=&s.roles[role];let p=dir.join(&pin.filename);
 let entries=if role=="build"{let mut r=locked_reader(&p,pin)?;let b=r.read_file("manifest.json")?;if sha(&b)!=pin.manifest_sha256{return Err(fail("build manifest hash mismatch"))}let m=match stage {Some(root)=>super::component_package::stage_split_product(&p,&pin.sha256,&pin.channel,&s.release,root)?,None=>verify_shadowplay_package(&p,&pin.sha256,&pin.channel,&s.release)?};if m.runtime_fingerprint!=s.runtime_fingerprint||m.required_base_version!=s.release||m.entries.len()!=pin.files{return Err(fail("build runtime incompatibility"))}m.entries}else{verify_base_role(&p,pin,role,&s.release,if role=="runtime"{"097"}else{&s.revision},&s.runtime_fingerprint,stage).map_err(|e|fail(&format!("{role}: {e}")))?};all.extend(entries);
 }
 if runtime_fingerprint(&all)?!=s.runtime_fingerprint{return Err(fail("runtime fingerprint mismatch"))}
 let mut seen=BTreeSet::new();for e in &all{if !seen.insert(e.path.to_ascii_lowercase()){return Err(fail("role overlap"))}}
 for req in ["launcher.exe","next container/next container.exe","next container/next container user.exe","next container/next setup provisioner.exe","next container/user_startup.ps1","root_package","next launcher/launcher.dll","runtime/cef/libcef.dll","runtime/cef128/libcef.dll"]{if !seen.contains(req){return Err(fail("mandatory Global file missing"))}}
 Ok(all)
}

pub fn preflight(profile:&Path,dir:&Path,mode:&str)->R<usize>{Ok(verify_or_stage(profile,dir,mode,None)?.len())}
/// Only a new, test-owned staging directory is accepted by this prototype.
pub fn stage_candidate(profile:&Path,dir:&Path,mode:&str,stage:&Path)->R<usize>{
 let entries=verify_or_stage(profile,dir,mode,Some(stage))?;
 for e in &entries{if !super::file_matches(stage,e)?{return Err(fail("staged role changed"))}}
 Ok(entries.len())
}
pub const EMBEDDED_PROFILE:&[u8]=include_bytes!("../assets/split097/release-set.json");
pub const PROFILE_SHA:&str=PIN;
#[derive(Clone)] pub struct TransportPin{pub role:String,pub filename:String,pub size:u64,pub sha:String}
pub fn transport_pins(mode:&str,reuse_base:bool)->R<Vec<TransportPin>>{
 let s=set_from(EMBEDDED_PROFILE,PIN)?;let rs=s.allowed_modes.get(mode).ok_or_else(||fail("unknown split mode"))?;
 if reuse_base&&mode!="cbttest"{return Err(fail("unsupported reuse"))}
 Ok(rs.iter().filter(|r|!reuse_base||r.as_str()=="build").map(|role|{let p=&s.roles[role];TransportPin{role:role.clone(),filename:p.filename.clone(),size:p.size_bytes,sha:p.sha256.clone()}}).collect())
}

use crate::component_package::{
    canonical_path, drain_product, read_pinned_product_manifest, validate_product_paths, REQUIRED_BASE,
};
use crate::dynamic_catalog::Package;

pub(crate) const RC100_ID: &str =
    "b76d6ed8c8dd8543233f3376fb5a30384e181e96814573a28cc2e20f5f1d4bc8";
pub(crate) const RC100_MANIFEST: &str =
    "98c75eba279c627f92493360b9c0a90ca63df948462b389e8a14de99ff303438";

/// The legacy Global archive predates the two-role identity scheme. Only the
/// exact embedded release set may resolve that ID, even in previous_bases.
pub(crate) fn rc100_roles() -> R<(crate::dynamic_plan::Artifact, crate::dynamic_plan::Artifact)> {
    let set = set_from(EMBEDDED_PROFILE, PIN)?;
    if set.source_global_sha256 != RC100_ID {
        return Err(fail("Legacy base ID differs from embedded release set"));
    }
    let version = crate::dynamic_plan::Version::parse(&set.release)?;
    let artifact = |name: &str| {
        let p = &set.roles[name];
        crate::dynamic_plan::Artifact { version, sha256: p.sha256.clone(), size: p.size_bytes }
    };
    Ok((artifact("launcher"), artifact("runtime")))
}

pub(crate) fn check_rc100_packages(launcher: &Package, runtime: &Package, fp: &str) -> R<()> {
    let set = set_from(EMBEDDED_PROFILE, PIN)?;
    for (p, role, revision) in [(launcher, "launcher", "100"), (runtime, "runtime", "097")] {
        let pin = &set.roles[role];
        if fp != set.runtime_fingerprint || p.revision != revision ||
            p.files != pin.files || p.manifest_sha256 != pin.manifest_sha256 {
            return Err(fail("RC100 role metadata mismatch"));
        }
    }
    Ok(())
}

pub fn is_runtime(path: &str) -> bool {
    role_ok("runtime", path)
}

// The same checks apply to downloaded and locally reused files. Reject mixed
// case ancestor aliases even when no directory records are present in the 7z.
fn inventory<'a>(entries: impl Iterator<Item = &'a Entry>) -> R<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    let mut dirs = BTreeMap::new();
    let mut total = 0u64;
    for e in entries {
        let key = canonical_path(&e.path)?;
        if !okhash(&e.sha256) || !files.insert(key) || files.len() > 100_000 {
            return Err(fail("duplicate or invalid component entry"));
        }
        total = total.checked_add(e.size).filter(|n| *n <= LIMIT)
            .ok_or_else(|| fail("combined component payload too large"))?;
        let mut path = e.path.as_str();
        while let Some((parent, _)) = path.rsplit_once('/') {
            if dirs.insert(parent.to_ascii_lowercase(), parent).is_some_and(|p| p != parent) {
                return Err(fail("conflicting component directory spelling"));
            }
            path = parent;
        }
    }
    if dirs.keys().any(|dir| files.contains(dir)) {
        return Err(fail("component file and directory conflict"));
    }
    Ok(files)
}

fn check_role_inventory(
    role: &str,
    entries: &[Entry],
    dirs: BTreeSet<String>,
    fingerprint: &str,
) -> R<()> {
    let files = inventory(entries.iter())?;
    if role != "build" && REQUIRED_BASE.iter().any(|required| {
        role_ok(role, required) && !files.contains(*required)
    }) {
        return Err(fail("required Global role file absent"));
    }
    if role=="launcher" && (files.contains("next container/next container user bootstrap.exe") != files.contains("next container/startup_task_policy.ps1")) {
        return Err(fail("Incomplete restricted worker role pair"));
    }
    if role == "runtime" && runtime_fingerprint(entries)? != fingerprint {
        return Err(fail("Runtime files differ from catalog fingerprint"));
    }

    // Every directory must be an exact parent of a declared file. Empty,
    // misspelled and extraneous directory records are not part of the image.
    let mut expected = BTreeSet::from(["payload".to_owned()]);
    for e in entries {
        let mut path = e.path.as_str();
        while let Some((parent, _)) = path.rsplit_once('/') {
            expected.insert(format!("payload/{parent}"));
            path = parent;
        }
    }
    if !dirs.is_subset(&expected) {
        return Err(fail("unexpected role directory"));
    }
    Ok(())
}

/// Validate the entire image across role boundaries before staging or promotion.
pub fn check_layout(base: &[Entry], build: &[Entry], fingerprint: &str) -> R<()> {
    if base.iter().any(|e| !role_ok("launcher", &e.path) && !is_runtime(&e.path)) {
        return Err(fail("unexpected file outside Global partitions"));
    }
    if !build.is_empty() {
        validate_product_paths(build)?;
    }
    let files = inventory(base.iter().chain(build.iter()))?;
    if REQUIRED_BASE.iter().any(|required| !files.contains(*required)) {
        return Err(fail("mandatory Global file missing"));
    }
    if files.contains("next container/next container user bootstrap.exe") != files.contains("next container/startup_task_policy.ps1") {
        return Err(fail("Incomplete restricted worker Global role pair"));
    }
    if runtime_fingerprint(base)? != fingerprint {
        return Err(fail("combined image Runtime fingerprint mismatch"));
    }
    Ok(())
}

/// Verify one role from the authenticated catalog. With no stage this reads
/// and hashes all payload files without writing anything. Staging repeats the
/// checks on the same locked file handle used for extraction.
pub fn dynamic_role(
    archive: &Path,
    pin: &Package,
    fingerprint: &str,
    stage: Option<&Path>,
) -> R<Vec<Entry>> {
    if !okhash(&pin.sha256) || !okhash(&pin.manifest_sha256) || !okhash(fingerprint)
        || !(1..=2 * 1024 * 1024 * 1024).contains(&pin.size_bytes)
        || !(1..=100_000).contains(&pin.files)
    {
        return Err(fail("invalid dynamic role pin"));
    }
    if let Some(root) = stage {
        no_links(root)?;
        if !root.is_dir() {
            return Err(fail("missing protected stage directory"));
        }
    }
    // The destination and source are chosen by Setup. No path in the catalog
    // or archive can specify the directory used to store the download.
    let expected = Pin {
        channel: pin.channel.clone(),
        filename: String::new(),
        size_bytes: pin.size_bytes,
        sha256: pin.sha256.clone(),
        manifest_sha256: pin.manifest_sha256.clone(),
        files: pin.files,
    };
    match pin.role.as_str() {
        "launcher" | "runtime" if pin.channel == "GLOBAL" => verify_base_role(
            archive, &expected, &pin.role, &pin.version, &pin.revision, fingerprint, stage,
        ),
        "build" => {
            let mut reader = locked_reader(archive, &expected)?;
            // Schema 1 ShadowPlay manifests carry required_base_version
            // instead of a transport revision. Bind the exact bytes by hash.
            let m = read_pinned_product_manifest(
                &mut reader, &pin.channel, &pin.version, Some(&pin.manifest_sha256),
            )?;
            if m.runtime_fingerprint != fingerprint || m.entries.len() != pin.files
                || pin.required_launcher.as_deref() != Some(m.required_base_version.as_str())
                || !pin.runtime_sha256.as_deref().is_some_and(okhash)
            {
                return Err(fail("Build compatibility or inventory mismatch"));
            }
            let dirs = reader.archive().files.iter().filter(|e| e.is_directory)
                .map(|e| e.name.replace('\\', "/")).collect();
            check_role_inventory("build", &m.entries, dirs, fingerprint)?;
            drain_product(&mut reader, &m, stage)?;
            Ok(m.entries)
        }
        _ => Err(fail("invalid dynamic role or channel")),
    }
}

#[cfg(test)]
pub mod fixtures;

#[cfg(test)]
mod restricted_role_tests {
    use super::*;
    #[test] fn only_exact_new_startup_files_are_launcher_members(){
        for p in ["NEXT Container/NEXT Container User Bootstrap.exe","NEXT Container/startup_task_policy.ps1"] {
            assert!(role_ok("launcher",p));assert!(!role_ok("runtime",p));assert!(!role_ok("build",p));
        }
        for p in ["NEXT Container/Other Bootstrap.exe","NEXT Container/startup_task_policy.ps1.backup","NEXT Container/other.ps1"] {assert!(!role_ok("launcher",p));}
    }
}
