//! Signed-only RB04 build metadata. This does not grant product or account entitlement.
#![allow(dead_code)]
use serde_json::Value;

const PIN: &str = include_str!("ro-build-v2-public.xy");
const DOMAIN: &[u8] = b"Duluka-RoBuild-v4";
const MAGIC: &[u8;4] = b"RB04";

#[derive(Debug,PartialEq,Eq)]
pub(super) struct VerifiedMetadata { pub build: String, pub version: String, pub metadata_sha256: String, pub files: Vec<ProgramFile> }

#[derive(Debug,PartialEq,Eq)]
pub(super) struct ProgramFile { pub path: String, pub sha256: String, pub size: u64 }

fn valid_path(p: &str) -> bool {
    !p.is_empty() && p.len() <= 512 && p.ends_with(".exe") && !p.contains('\\') &&
    !p.contains(':') && !p.starts_with('/') &&
    p.split('/').all(|s| !s.is_empty() && s != "." && s != ".." && !s.ends_with('.') && !s.ends_with(' '))
}

fn program_files(m: &Value) -> Option<Vec<ProgramFile>> {
    let list=m["files"].as_array()?;
    if list.is_empty() || list.len()>512{return None}
    let mut seen=std::collections::BTreeSet::new();
    let mut files=Vec::new();
    for v in list {
        if v.as_object()?.len()!=3{return None}
        let p=v["path"].as_str()?;
        let h=v["sha256"].as_str()?;
        let size=v["size"].as_u64()?;
        if !valid_path(p) || !seen.insert(p.to_ascii_lowercase()) || size==0 || h.len()!=64 ||
            !h.bytes().all(|b|b.is_ascii_digit() || matches!(b,b'a'..=b'f')){return None}
        files.push(ProgramFile{path:p.into(),sha256:h.into(),size});
    }
    Some(files)
}

fn version(s: &str) -> bool {
    let parts: Vec<_> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|c| c.is_ascii_digit()) && p.parse::<u16>().is_ok())
}

pub(super) fn read_authenticated_metadata(file: &[u8]) -> Option<VerifiedMetadata> {
    if file.len() < 70 || file.len() > 65604 || file.get(..4)? != MAGIC { return None; }
    let end = file.len() - 64;
    let mut signed = DOMAIN.to_vec();
    signed.extend_from_slice(&file[..end]);
    if !super::verify_key(PIN.trim(), &signed, &file[end..]) { return None; }
    let m: Value = serde_json::from_slice(&file[4..end]).ok()?;
    let fields = m.as_object()?;
    if fields.len() != 4 || m["schema"] != 2 { return None; }
    let build = m["build"].as_str()?;
    let ver = m["version"].as_str()?;
    if build.is_empty() || build.len() > 24 || !build.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) || !version(ver) { return None; }
    Some(VerifiedMetadata { build: build.into(), version: ver.into(), metadata_sha256: { use sha2::{Digest,Sha256}; format!("{:x}",Sha256::digest(&file[4..end])) }, files: program_files(&m)? })
}

/// Verify the signed program inventory against files under a fixed build root.
/// This is read-only and does not grant an entitlement.
pub(super) fn verify_program_files(root: &std::path::Path, metadata: &VerifiedMetadata) -> bool {
    use sha2::{Digest, Sha256};
    use std::{fs, io::Read, os::windows::fs::MetadataExt};
    let Ok(root)=root.canonicalize() else{return false};
    for expected in &metadata.files {
        let mut path=root.clone();
        for part in expected.path.split('/') {
            path.push(part);
            let Ok(m)=fs::symlink_metadata(&path) else{return false};
            if m.file_attributes() & 0x400 != 0{return false}
        }
        let Ok(mut f)=fs::File::open(&path) else{return false};
        let Ok(before)=f.metadata() else{return false};
        if !before.is_file() || before.len()!=expected.size{return false}
        let mut h=Sha256::new();
        let mut buf=[0u8;65536];
        loop {
            let Ok(n)=f.read(&mut buf) else{return false};
            if n==0{break}
            h.update(&buf[..n]);
        }
        let Ok(after)=f.metadata() else{return false};
        if before.len()!=after.len() || before.last_write_time()!=after.last_write_time() ||
            format!("{:x}",h.finalize())!=expected.sha256{return false}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsigned_and_old_formats() {
        assert!(read_authenticated_metadata(b"RB02").is_none());
        assert!(read_authenticated_metadata(b"RB04{\"schema\":1,\"build\":\"CBT1\",\"version\":\"4.10.1004.1\"}").is_none());
        assert!(read_authenticated_metadata(&[0;128]).is_none());
    }
    #[test]
    #[ignore = "Explicit read-only verification of staged signed build metadata"]
    fn local_rb04_actual_readback() {
        let path = std::env::var_os("NEXT_RB04_VERIFY_FILE").expect("explicit file path");
        let data = std::fs::read(path).expect("signed file");
        let md = read_authenticated_metadata(&data).expect("metadata signature failed");
        println!("Verified metadata: {} {} ({} EXEs)", md.build, md.version, md.files.len());
        let root=std::env::var_os("NEXT_RB04_VERIFY_ROOT").expect("explicit build root");
        assert!(verify_program_files(std::path::Path::new(&root), &md), "signed EXE inventory mismatch");
        for i in 0..data.len() {
            let mut changed = data.clone();
            changed[i] ^= 1;
            assert!(read_authenticated_metadata(&changed).is_none(), "modified byte accepted at {i}");
        }
        let mut appended = data.clone();
        appended.push(0);
        assert!(read_authenticated_metadata(&appended).is_none());
        assert!(read_authenticated_metadata(&data[..data.len()-1]).is_none());
        println!("Rejected one-bit modification at all {} byte positions, truncation and append", data.len());
    }
}