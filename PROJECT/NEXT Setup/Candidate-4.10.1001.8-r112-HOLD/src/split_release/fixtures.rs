//! Tiny real 7z archives. Each payload is just its UTF-8 relative path.
//! Keep timestamps out so equal inputs have reproducible archive digests.
use super::*;
use crate::{digest_file, unique};
use serde_json::json;
use std::{env, path::PathBuf, process::Command};

const BASE: &[&str] = &[
    "Launcher.exe",
    "NEXT Container/NEXT Container User.exe",
    "NEXT Container/NEXT Container.exe",
    "NEXT Container/NEXT Setup Provisioner.exe",
    "NEXT Container/user_startup.ps1",
    "NEXT Launcher/Launcher.dll",
    "ROOT_Package",
];
const RUNTIME: &[&str] = &["Runtime/CEF/libcef.dll", "Runtime/CEF128/libcef.dll"];
const BUILD: &[&str] = &[
    "Load Broker/load.dll",
    "NEXT Adapter/adapter.dll",
    "NEXT Capture/capture.exe",
    "NEXT Container/NEXT SPHelper.exe",
    "NEXT Graphics/graphics.exe",
    "Overlay On-Screen Control/osc.dll",
];

fn entries(paths: &[&str]) -> Vec<Entry> {
    paths
        .iter()
        .map(|&path| Entry {
            path: path.to_owned(),
            size: path.len() as u64,
            sha256: sha(path.as_bytes()),
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Damage {
    None,
    SameSizeCorruption,
    UnexpectedDirectory,
    UnlistedPayload,
    WrongPartition,
    MissingRequired,
}

fn create(
    dir: &Path,
    role: &str,
    version: &str,
    fingerprint: &str,
    build_deps: Option<(&str, &str)>,
    damage: Damage,
) -> Package {
    create_for(
        dir,
        role,
        version,
        fingerprint,
        build_deps,
        damage,
        "CBTTEST",
    )
}
fn create_for(
    dir: &Path,
    role: &str,
    version: &str,
    fingerprint: &str,
    build_deps: Option<(&str, &str)>,
    damage: Damage,
    build_channel: &str,
) -> Package {
    let (paths, revision, channel) = match role {
        "launcher" => (BASE, "101", "GLOBAL"),
        "runtime" => (RUNTIME, "097", "GLOBAL"),
        "build" => (BUILD, "101", build_channel),
        _ => unreachable!(),
    };
    let mut files = entries(paths);
    match damage {
        Damage::WrongPartition => files.push(entries(&["Runtime/CEF/extra.dll"]).remove(0)),
        Damage::MissingRequired => {
            files.remove(0);
        }
        _ => (),
    }
    let tmp = unique(dir, "fixture-input").unwrap();
    let payload = tmp.join("payload");
    for e in &files {
        let p = payload.join(&e.path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, e.path.as_bytes()).unwrap();
    }
    match damage {
        Damage::SameSizeCorruption => {
            fs::write(payload.join(paths[0]), vec![b'!'; paths[0].len()]).unwrap();
        }
        Damage::UnexpectedDirectory => {
            let extra = if role == "build" {
                "NEXT Capture/empty"
            } else {
                "NEXT Launcher/empty"
            };
            fs::create_dir_all(payload.join(extra)).unwrap();
        }
        Damage::UnlistedPayload => {
            fs::write(payload.join("NEXT Launcher/extra.dll"), b"extra").unwrap()
        }
        _ => (),
    }
    let mut manifest = json!({
        "schema_version": 1, "package_kind": role, "product":"ShadowPlay NEXT",
        "channel":channel, "release":version, "runtime_fingerprint":fingerprint,
        "entries": files
    });
    if let Some((launcher, _)) = build_deps {
        manifest["package_kind"] = json!("shadowplay");
        manifest["required_base_version"] = json!(launcher);
    } else {
        manifest["revision"] = json!(revision);
    }
    let bytes = serde_json::to_vec(&manifest).unwrap();
    fs::write(tmp.join("manifest.json"), &bytes).unwrap();
    let out = tmp.join("role.7z");
    let exe = PathBuf::from(env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");
    let result = Command::new(exe)
        .current_dir(&tmp)
        .args([
            "a",
            "-t7z",
            "-mx=1",
            "-mtm=off",
            "-mta=off",
            "-mtc=off",
            "role.7z",
            "manifest.json",
            "payload",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "7z failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let sha256 = digest_file(&out).unwrap();
    let size_bytes = fs::metadata(&out).unwrap().len();
    let path = dir.join(format!("{sha256}.7z"));
    fs::rename(&out, path).unwrap();
    fs::remove_dir_all(tmp).unwrap();
    Package {
        role: role.to_owned(),
        channel: channel.to_owned(),
        version: version.to_owned(),
        revision: revision.to_owned(),
        download_url: format!(
            "https://drive.usercontent.google.com/download?id={}&export=download",
            &sha256[..32]
        ),
        sha256,
        size_bytes,
        manifest_sha256: sha(&bytes),
        files: files.len(),
        required_launcher: build_deps.map(|(l, _)| l.to_owned()),
        runtime_sha256: build_deps.map(|(_, r)| r.to_owned()),
    }
}

pub fn packages_at(
    dir: &Path,
    launcher_version: &str,
    runtime_version: &str,
    build_version: &str,
) -> (Package, Package, Package, String) {
    packages_for(
        dir,
        launcher_version,
        runtime_version,
        build_version,
        "CBTTEST",
        launcher_version,
    )
}
pub fn packages_for(
    dir: &Path,
    launcher_version: &str,
    runtime_version: &str,
    build_version: &str,
    channel: &str,
    minimum: &str,
) -> (Package, Package, Package, String) {
    let fingerprint = runtime_fingerprint(&entries(RUNTIME)).unwrap();
    let launcher = create(
        dir,
        "launcher",
        launcher_version,
        &fingerprint,
        None,
        Damage::None,
    );
    let runtime = create(
        dir,
        "runtime",
        runtime_version,
        &fingerprint,
        None,
        Damage::None,
    );
    let build = create_for(
        dir,
        "build",
        build_version,
        &fingerprint,
        Some((minimum, &runtime.sha256)),
        Damage::None,
        channel,
    );
    (launcher, runtime, build, fingerprint)
}

pub fn packages(dir: &Path) -> (Package, Package, Package, String) {
    packages_at(dir, "4.10.1001.2", "4.10.1001.1", "4.10.1001.2")
}

fn fixture() -> PathBuf {
    unique(&env::temp_dir(), "dynamic-roles").unwrap()
}

fn archive(dir: &Path, pin: &Package) -> PathBuf {
    dir.join(format!("{}.7z", pin.sha256))
}

#[test]
fn three_archives_preflight_without_writes_then_stage_and_read_back() {
    let root = fixture();
    let (launcher, runtime, build, fp) = packages(&root);
    let stage = root.join("image");
    let mut base = Vec::new();
    let mut product = Vec::new();
    for pin in [&launcher, &runtime, &build] {
        let entries = dynamic_role(&archive(&root, pin), pin, &fp, None).unwrap();
        assert_eq!(entries.len(), pin.files);
        if pin.role == "build" {
            product = entries;
        } else {
            base.extend(entries);
        }
    }
    assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
    check_layout(&base, &[], &fp).unwrap();
    check_layout(&base, &product, &fp).unwrap();
    fs::create_dir(&stage).unwrap();
    for pin in [&runtime, &launcher, &build] {
        let entries = dynamic_role(&archive(&root, pin), pin, &fp, Some(&stage)).unwrap();
        for e in entries {
            assert_eq!(fs::read(stage.join(&e.path)).unwrap(), e.path.as_bytes());
        }
    }
    assert!(dynamic_role(&archive(&root, &build), &build, &fp, Some(&stage)).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn authentic_archive_hash_cannot_mask_inventory_or_payload_errors() {
    let root = fixture();
    let fp = runtime_fingerprint(&entries(RUNTIME)).unwrap();
    for damage in [
        Damage::SameSizeCorruption,
        Damage::UnexpectedDirectory,
        Damage::UnlistedPayload,
        Damage::WrongPartition,
        Damage::MissingRequired,
    ] {
        let pin = create(&root, "launcher", "4.10.1001.2", &fp, None, damage);
        assert!(dynamic_role(&archive(&root, &pin), &pin, &fp, None).is_err());
    }
    let runtime = "b".repeat(64);
    for damage in [
        Damage::SameSizeCorruption,
        Damage::UnexpectedDirectory,
        Damage::MissingRequired,
    ] {
        let pin = create(
            &root,
            "build",
            "4.10.1001.2",
            &fp,
            Some(("4.10.1001.2", &runtime)),
            damage,
        );
        assert!(dynamic_role(&archive(&root, &pin), &pin, &fp, None).is_err());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn role_pin_or_compatibility_mismatch_fails() {
    let root = fixture();
    let (mut launcher, mut runtime, mut build, fp) = packages(&root);
    for pin in [&mut launcher, &mut runtime, &mut build] {
        let path = archive(&root, pin);
        pin.size_bytes += 1;
        assert!(dynamic_role(&path, pin, &fp, None).is_err());
        pin.size_bytes -= 1;
        pin.files += 1;
        assert!(dynamic_role(&path, pin, &fp, None).is_err());
        pin.files -= 1;
        let old = std::mem::replace(&mut pin.sha256, "d".repeat(64));
        assert!(dynamic_role(&path, pin, &fp, None).is_err());
        pin.sha256 = old;
        let old = std::mem::replace(&mut pin.manifest_sha256, "c".repeat(64));
        assert!(dynamic_role(&path, pin, &fp, None).is_err());
        pin.manifest_sha256 = old;
        assert!(dynamic_role(&path, pin, &"e".repeat(64), None).is_err());
    }
    launcher.revision = "999".into();
    assert!(dynamic_role(&archive(&root, &launcher), &launcher, &fp, None).is_err());
    runtime.version = "4.10.1001.9".into();
    assert!(dynamic_role(&archive(&root, &runtime), &runtime, &fp, None).is_err());
    build.channel = "CBT1".into();
    assert!(dynamic_role(&archive(&root, &build), &build, &fp, None).is_err());
    build.channel = "CBTTEST".into();
    build.required_launcher = Some("4.10.1001.1".into());
    assert!(dynamic_role(&archive(&root, &build), &build, &fp, None).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn combined_inventory_rejects_alias_overlap_and_missing_files() {
    let mut base = entries(BASE);
    base.extend(entries(RUNTIME));
    let fp = runtime_fingerprint(&base).unwrap();
    let mut build = entries(BUILD);
    check_layout(&base, &build, &fp).unwrap();
    assert!(check_layout(&base[1..], &build, &fp).is_err());
    assert!(check_layout(&base, &build[1..], &fp).is_err());
    assert!(check_layout(&base, &build, &"f".repeat(64)).is_err());
    for path in [
        "NEXT Launcher/CON .txt",
        "NEXT Launcher/short~1.dll",
        "NEXT Launcher/_Build",
        "NEXT Launcher/Launcher.dll/child",
        "next launcher/alias.dll",
        "NEXT Capture/capture.exe",
    ] {
        let mut foreign = base.clone();
        foreign.extend(entries(&[path]));
        assert!(check_layout(&foreign, &build, &fp).is_err(), "{path}");
    }
    build.extend(entries(&["Launcher.exe"]));
    assert!(check_layout(&base, &build, &fp).is_err());
}

#[test]
fn fixture_hashes_stable_when_only_build_changes() {
    let first = fixture();
    let second = fixture();
    let (l1, r1, b1, _) = packages(&first);
    let (l2, r2, b2, _) = packages_at(&second, "4.10.1001.2", "4.10.1001.1", "4.10.1001.3");
    assert_eq!(l1.sha256, l2.sha256);
    assert_eq!(r1.sha256, r2.sha256);
    assert_ne!(b1.sha256, b2.sha256);
    fs::remove_dir_all(first).unwrap();
    fs::remove_dir_all(second).unwrap();
}

#[test]
fn rc100_receipt_layout_matches_the_same_partition_rules() {
    // Check the shape only. Neither bundled receipt is authority to install.
    let base: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../assets/split097/base-receipt.json")).unwrap();
    let build: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../assets/split097/build-receipt.json")).unwrap();
    let base: Vec<Entry> = serde_json::from_value(base["manifest"]["entries"].clone()).unwrap();
    let product: Vec<Entry> = serde_json::from_value(build["manifest"]["entries"].clone()).unwrap();
    let fp = build["manifest"]["runtime_fingerprint"].as_str().unwrap();
    assert_eq!(base.iter().filter(|e| is_runtime(&e.path)).count(), 139);
    assert_eq!(base.iter().filter(|e| !is_runtime(&e.path)).count(), 304);
    check_layout(&base, &[], fp).unwrap();
    check_layout(&base, &product, fp).unwrap();
}

#[test]
fn runtime_fingerprint_recomputed_even_when_manifest_claims_expected_value() {
    let root = fixture();
    let wrong = "f".repeat(64);
    let runtime = create(&root, "runtime", "4.10.1001.1", &wrong, None, Damage::None);
    let err = dynamic_role(&archive(&root, &runtime), &runtime, &wrong, None).unwrap_err();
    assert!(err.to_string().contains("Runtime files differ"));
    fs::remove_dir_all(root).unwrap();
}
