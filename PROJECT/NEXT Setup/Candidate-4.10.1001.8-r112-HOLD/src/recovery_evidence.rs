//! A journal is evidence of a selected transaction, never a source of new
//! release authority. Reconstruct the inventory from the *signed* receipts,
//! even when the files are distributed over root, stage and backup. The
//! transaction scanner must then match *all* entries and their directories.
use super::{d, fail, no_links, w, Entry, Signed, BASE, BUILD, MAX, OWNER, OWNER_BYTES, R};
use crate::{
    component_package::BuildReceipt,
    dynamic_catalog::{decode, sha, Detached},
    split_release, Manifest,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};

const SIDECAR_LIMIT: u64 = 65536;

// The journal containing these bytes must have restricted access. Keep the
// exact spelling/serialization, e.g. older Global receipts have a different
// object key order. Re-serializing to derive on-disk SHA would lose this.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Evidence {
    base_b64: String,
    build_b64: Option<String>,
    cipher_b64: String,
    proof_b64: Option<String>,
    // Rollback bytes only. Omitted for existing RC107 journals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_b64: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GlobalReceipt {
    schema: u32,
    channel: String,
    archive_sha256: String,
    manifest: Manifest,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    schema: u32,
    descriptor_b64: String,
    signature_b64: String,
}

/// Named streams are invisible to read_dir. Enumerate them while the main
/// file is held against replacement. A normal file has only ::$DATA; a
/// directory has no data streams. An unsupported query must block recovery.
pub(super) fn reject_streams(path: &Path, directory: bool) -> R<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{ERROR_HANDLE_EOF, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{
            FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard,
            WIN32_FIND_STREAM_DATA,
        },
    };
    // A long transaction path can be opened by std::fs but rejected by
    // FindFirstStreamW unless it uses the extended-length drive syntax.
    // Do not resolve links or retry a failed enumeration as "no streams".
    let mut wide: Vec<_> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(fail("Invalid recovery path"));
    }
    const EXTENDED: &str = r"\\?\";
    if wide.len() >= 260 && !path.to_str().is_some_and(|p| p.starts_with(EXTENDED)) {
        let name = path.to_str().ok_or("Non-Unicode recovery path")?;
        let bytes = name.as_bytes();
        if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || &bytes[1..3] != b":\\"
            || name[3..].split('\\').any(|p| {
                p.is_empty() || p.ends_with(['.', ' ']) || p.contains(['/', ':'])
            })
        {
            return Err(fail("Ambiguous long recovery path"));
        }
        wide = EXTENDED.encode_utf16().chain(wide).collect();
    }
    wide.push(0);
    let mut info = WIN32_FIND_STREAM_DATA::default();
    let data = (&mut info as *mut WIN32_FIND_STREAM_DATA).cast();
    let handle = unsafe { FindFirstStreamW(wide.as_ptr(), FindStreamInfoStandard, data, 0) };
    if handle == INVALID_HANDLE_VALUE {
        let error = io::Error::last_os_error();
        if directory && error.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) {
            return Ok(());
        }
        return Err(error.into());
    }
    let unnamed = info
        .cStreamName
        .iter()
        .copied()
        .take_while(|&u| u != 0)
        .eq("::$DATA".encode_utf16());
    let extra = unsafe { FindNextStreamW(handle, data) } != 0;
    let error = io::Error::last_os_error();
    unsafe { FindClose(handle) };
    if directory || !unnamed || extra {
        return Err(fail("Foreign data stream on recovery member"));
    }
    if error.raw_os_error() != Some(ERROR_HANDLE_EOF as i32) {
        return Err(error.into());
    }
    Ok(())
}

/// Hold this handle for the entire read/hash. Refuse alternate hard-link
/// names, directories and reparse points on the opened file itself.
pub(super) fn open_single(path: &Path) -> R<File> {
    no_links(path)?;
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let info = unsafe { info.assume_init() };
    if info.nNumberOfLinks != 1
        || info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || !file.metadata()?.is_file()
    {
        return Err(fail("Recovery requires a regular single-link file"));
    }
    reject_streams(path, false)?;
    Ok(file)
}

fn read(at: &Path, name: &str, limit: u64, protect: bool) -> R<Vec<u8>> {
    let path = at.join(name);
    let file = open_single(&path)?;
    if protect {
        w::protected(&path, matches!(name, w::BUILD_FILE | w::GLOBAL_PROOF))?;
    }
    let size = file.metadata()?.len();
    if size == 0 || size > limit {
        return Err(fail("Invalid recovery metadata length"));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != size {
        return Err(fail("Recovery metadata changed during read"));
    }
    Ok(bytes)
}

fn present(at: &Path, name: &str) -> R<bool> {
    let path = at.join(name);
    no_links(&path)?;
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn bytes(encoded: &str, limit: u64) -> R<Vec<u8>> {
    if encoded.is_empty() || encoded.len() as u64 > (limit * 4).div_ceil(3) {
        return Err(fail("Invalid encoded recovery metadata length"));
    }
    let value = decode(encoded)?;
    if value.len() as u64 > limit {
        return Err(fail("Recovery metadata exceeds size limit"));
    }
    Ok(value)
}

fn metadata(name: &str, data: &[u8]) -> Entry {
    Entry {
        path: name.to_owned(),
        size: data.len() as u64,
        sha256: sha(data),
    }
}

impl Evidence {
    pub(super) fn is_global_only(&self)->bool { self.build_b64.is_none() }
    // Verify the signed payload role boundaries once; the inventory returned
    // also contains authenticated transaction metadata. Repair must never
    // treat those sidecars as ordinary Launcher or Build payload entries.
    pub(super) fn verify_global_repair(&self, root:&Path, key:&str)->R<Vec<Entry>> {
        if !self.is_global_only(){return Err(fail("Old signed target contains a Build receipt"))}
        self.verify(root,key,true)
    }
    /// Selective stage holds complete receipts, but reuses the owner marker
    /// and unchanged payload in root. Their expected hashes are also returned.
    pub(super) fn capture(
        at: &Path,
        root: &Path,
        signed: &Signed<'_>,
        cipher: &[u8],
        key: &str,
        protect: bool,
        require_proof: bool,
    ) -> R<Self> {
        #[cfg(not(test))]
        if !protect {
            return Err(fail("Unprotected transaction evidence is disabled"));
        }
        if protect {
            w::production_root(root)?;
            w::protected(at, false)?;
        }
        let owner = if present(at, OWNER)? { at } else { root };
        if read(owner, OWNER, 512, protect)? != OWNER_BYTES {
            return Err(fail("Unknown transaction owner"));
        }
        if read(at, w::BUILD_FILE, SIDECAR_LIMIT, protect)? != cipher {
            return Err(fail("Sealed identity differs from transaction selection"));
        }
        let optional = |name: &str, limit: u64| -> R<Option<String>> {
            if present(at, name)? {
                Ok(Some(B64.encode(read(at, name, limit, protect)?)))
            } else {
                Ok(None)
            }
        };
        let evidence = Self {
            base_b64: B64.encode(read(at, BASE, MAX, protect)?),
            build_b64: optional(BUILD, MAX)?,
            cipher_b64: B64.encode(cipher),
            proof_b64: optional(w::GLOBAL_PROOF, SIDECAR_LIMIT)?,
            display_b64: optional(super::DISPLAY, 8191)?,
        };
        evidence.inventory(root, key, require_proof, Some(signed))?;
        Ok(evidence)
    }

    /// For activation after verifying this same immutable evidence.
    // Called only after verify() binds these exact receipt bytes to the signed descriptor.
    pub(super) fn public_stable(&self)->R<bool>{
        let Some(raw)=&self.build_b64 else{return Ok(false)};
        let receipt:BuildReceipt=serde_json::from_slice(&bytes(raw,MAX)?)?;
        Ok(receipt.channel=="STABLE")
    }
    pub(super) fn global_version(&self) -> R<String> {
        let base: GlobalReceipt = serde_json::from_slice(&bytes(&self.base_b64, MAX)?)?;
        Ok(base.manifest.release)
    }

    pub(super) fn verify(&self, root: &Path, key: &str, require_proof: bool) -> R<Vec<Entry>> {
        self.inventory(root, key, require_proof, None)
    }

    fn inventory(
        &self,
        root: &Path,
        key: &str,
        require_proof: bool,
        expected: Option<&Signed<'_>>,
    ) -> R<Vec<Entry>> {
        #[cfg(not(test))]
        if key != crate::dynamic_catalog::KEY {
            return Err(fail("Unexpected recovery authority"));
        }
        let cipher = bytes(&self.cipher_b64, SIDECAR_LIMIT)?;
        let envelope = w::unseal(&cipher)?;
        // final_root_identity resolves the existing parent even while the
        // old image has been retired and the target has not been promoted.
        if !matches!(envelope.schema, 1 | 2)
            || envelope.root.to_lowercase() != w::final_root_identity(root)?.to_lowercase()
            || envelope.install_id.len() != 32
            || !envelope
                .install_id
                .bytes()
                .all(|x| x.is_ascii_digit() || matches!(x, b'a'..=b'f'))
        {
            return Err(fail("Invalid recovery root or installation identity"));
        }
        let selected = Detached {
            descriptor_b64: envelope.descriptor_b64,
            signature_b64: envelope.signature_b64,
        }
        .verify(key)?;
        if expected.is_some_and(|s| s.raw != selected.raw || s.sig != selected.sig) {
            return Err(fail("Recovery image differs from authorized descriptor"));
        }

        // Typed deserialization rejects duplicate keys and unknown fields.
        // The signed descriptor binds the complete Global and Build manifests.
        let base_data = bytes(&self.base_b64, MAX)?;
        let base: GlobalReceipt = serde_json::from_slice(&base_data)?;
        let base_len = base.manifest.entries.len();
        let base = serde_json::to_value(base)?;
        let build_data = self
            .build_b64
            .as_deref()
            .map(|s| bytes(s, MAX))
            .transpose()?;
        let build = build_data
            .as_deref()
            .map(serde_json::from_slice::<BuildReceipt>)
            .transpose()?
            .map(serde_json::to_value)
            .transpose()?;
        let (desc, mut entries) =
            d::verify_dynamic(&selected.raw, &selected.sig, key, &base, build.as_ref())?;
        let (global, product) = entries.split_at(base_len);
        split_release::check_layout(global, product, &desc.runtime_sha256)?;
        if let Some(display) = &self.display_b64 {
            entries.push(metadata(super::DISPLAY, &bytes(display, 8191)?));
        }
        entries.push(metadata(OWNER, OWNER_BYTES));
        entries.push(metadata(BASE, &base_data));
        if let Some(data) = build_data {
            entries.push(metadata(BUILD, &data));
        }
        entries.push(metadata(w::BUILD_FILE, &cipher));
        if let Some(encoded) = &self.proof_b64 {
            let data = bytes(encoded, SIDECAR_LIMIT)?;
            let proof: Proof = serde_json::from_slice(&data)?;
            if proof.schema != 1 || serde_json::to_vec(&serde_json::to_value(&proof)?)? != data {
                return Err(fail("Invalid recovery Global proof"));
            }
            let global = Detached {
                descriptor_b64: proof.descriptor_b64,
                signature_b64: proof.signature_b64,
            }
            .verify(key)?;
            d::verify_descriptor(&global.raw, &global.sig, key, &base, None)?;
            entries.push(metadata(w::GLOBAL_PROOF, &data));
        } else if require_proof || desc.schema == 2 {
            // Only pre-proof predecessors may lack this sidecar. A staged
            // RC107 image must carry it even on a Global-only fresh install.
            return Err(fail("Target Global proof missing"));
        }
        Ok(entries)
    }
}

#[test]
#[ignore = "disposable V: RC107 lab with pre-signed synthetic payload"]
fn rc107_signed_evidence_tamper() -> R<()> {
    use super::recovery_tests::fresh_for_evidence;
    let parent =
        Path::new(r"V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101");
    no_links(parent)?;
    let lab = crate::unique(parent, "signed-evidence")?;
    let root = lab.join("Image");
    let key = fresh_for_evidence(&root)?;
    let cipher = read(&root, w::BUILD_FILE, SIDECAR_LIMIT, false)?;
    let env = w::unseal(&cipher)?;
    let raw = decode(&env.descriptor_b64)?;
    let mut signature = decode(&env.signature_b64)?;
    let signed = Signed {
        raw: &raw,
        sig: &signature,
    };
    let evidence = Evidence::capture(&root, &root, &signed, &cipher, key, false, true)?;
    let restored: Evidence = serde_json::from_slice(&serde_json::to_vec(&evidence)?)?;
    let entries = restored.verify(&root, key, true)?;
    assert!(entries.iter().all(|e| e.path != BUILD));
    let repair_entries=restored.verify_global_repair(&root,key)?;
    assert_eq!(serde_json::to_vec(&repair_entries)?,serde_json::to_vec(&entries)?);
    assert!(repair_entries.iter().any(|e|e.path==OWNER));
    assert!(repair_entries.iter().any(|e|e.path==w::BUILD_FILE));
    for e in &entries {
        let file = root.join(&e.path);
        assert_eq!(file.metadata()?.len(), e.size);
        assert_eq!(crate::digest_file(&file)?, e.sha256);
    }
    let rejects = |which: &str, subject: &Evidence, at: &Path, authority: &str, reason: &str| {
        let error = subject
            .verify(at, authority, true)
            .expect_err(which)
            .to_string();
        assert!(error.contains(reason), "{which}: {error}");
        println!("REJECT {which}: {error}");
    };
    rejects("foreign root", &restored, &lab.join("Other"), key, "root");
    rejects(
        "foreign key",
        &restored,
        &root,
        crate::dynamic_catalog::KEY,
        "signature",
    );

    // Change the signature and wrap it in a valid fixture DPAPI envelope.
    // No signing or substitute signature verification is used in this test.
    signature[0] ^= 1;
    let wrong = Signed {
        raw: &raw,
        sig: &signature,
    };
    assert!(Evidence::capture(&root, &root, &wrong, &cipher, key, false, true).is_err());
    let mut altered = restored.clone();
    altered.cipher_b64 = B64.encode(w::encode_for_root(&root, &raw, &signature)?.1);
    rejects("bad detached signature", &altered, &root, key, "signature");

    let mut altered = restored.clone();
    let mut base: GlobalReceipt = serde_json::from_slice(&decode(&altered.base_b64)?)?;
    base.manifest.entries[0].sha256 = "1".repeat(64);
    altered.base_b64 = B64.encode(serde_json::to_vec(&base)?);
    rejects(
        "same release different file digest",
        &altered,
        &root,
        key,
        "mismatch",
    );

    let mut altered = restored.clone();
    let mut proof: Proof = serde_json::from_slice(&decode(altered.proof_b64.as_ref().unwrap())?)?;
    proof.signature_b64 = B64.encode([0u8; 64]);
    altered.proof_b64 = Some(B64.encode(serde_json::to_vec(&serde_json::to_value(proof)?)?));
    rejects("foreign Global proof", &altered, &root, key, "signature");
    altered.proof_b64 = None;
    rejects("absent target proof", &altered, &root, key, "missing");
    assert_eq!(restored.verify(&root, key, true)?.len(), entries.len());
    assert_eq!(read(&root, w::BUILD_FILE, SIDECAR_LIMIT, false)?, cipher);
    println!(
        "PASS signed evidence, {} exact entries, fixture {}",
        entries.len(),
        lab.display()
    );
    Ok(())
}

#[test]
#[ignore = "disposable V: RC107 lab with pre-signed synthetic payload"]
fn rc107_reject_alternate_streams() -> R<()> {
    use super::{layout::Layout, recovery_tests::fresh_for_evidence};
    let parent =
        Path::new(r"V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101");
    no_links(parent)?;
    for leaf in ["Launcher.exe:AstraUnknown", "Runtime:AstraUnknown"] {
        let lab = crate::unique(parent, "foreign-stream")?;
        let tx = lab.join("probe");
        fs::create_dir(&tx)?;
        let root = lab.join("Image");
        let key = fresh_for_evidence(&root)?;
        let cipher = read(&root, w::BUILD_FILE, SIDECAR_LIMIT, false)?;
        let env = w::unseal(&cipher)?;
        let signed = Signed {
            raw: &decode(&env.descriptor_b64)?,
            sig: &decode(&env.signature_b64)?,
        };
        let ev = Evidence::capture(&root, &root, &signed, &cipher, key, false, true)?;
        let layout = Layout::new(
            vec![],
            ev.verify(&root, key, true)?,
            false,
            true,
            true,
            false,
        )?;
        assert_eq!(layout.inspect(&root, &tx, false)?, layout.len());
        let stream = root.join(leaf);
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&stream)?;
        std::io::Write::write_all(&mut file, b"preserve this stream")?;
        file.sync_all()?;
        drop(file);
        for _ in 0..2 {
            let error = layout
                .inspect(&root, &tx, false)
                .expect_err("foreign stream accepted");
            assert!(error.to_string().contains("Foreign data stream"), "{error}");
            assert_eq!(fs::read(&stream)?, b"preserve this stream");
        }
        println!("PASS {leaf} blocked and retained in {}", lab.display());
    }
    Ok(())
}
