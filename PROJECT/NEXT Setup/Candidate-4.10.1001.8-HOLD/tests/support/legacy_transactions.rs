//! The file moves, ACL callbacks, exclusive locks, receipts and rollback run on real fixture files.
//! Only process observations use synthetic input. The Windows probe has a separate owned-process test.
use super::{migrate_checked, require_idle, LegacyMigrationReport, LegacyPin, OwnedProcess, R};
use crate::{
    component_package::{runtime_fingerprint, ShadowplayManifest},
    digest_file, Entry,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

include!("component_fixtures.rs");

fn migrate_fixture<Q, P, V, F>(
    root: &Path,
    old_pin: LegacyPin<'_>,
    base_archive: &Path,
    base_sha: &str,
    base_version: &str,
    build_archive: &Path,
    build_sha: &str,
    channel: &str,
    release: &str,
    mut quiescent: Q,
    protected: P,
    verify: V,
    postcheck: F,
) -> R<LegacyMigrationReport>
where
    Q: FnMut() -> R<()>,
    P: Fn(&Path) -> R<()>,
    V: Fn(&Path) -> R<()>,
    F: FnOnce(&Path) -> R<()>,
{
    let sandbox = root.parent().unwrap().canonicalize()?;
    assert!(sandbox.starts_with(std::env::temp_dir().canonicalize()?));
    migrate_checked(
        root,
        old_pin,
        base_archive,
        base_sha,
        base_version,
        build_archive,
        build_sha,
        channel,
        release,
        |_, owned| {
            require_idle(owned)?;
            quiescent()
        },
        protected,
        verify,
        postcheck,
        |at, _| {
            assert!(at.canonicalize()?.starts_with(&sandbox));
            Ok(vec![])
        },
    )
}
fn legacy_fixture(root: &Path) -> String {
    fs::create_dir(root).unwrap();
    let entries = vec![
        put(root, "LegacyOnly/old.txt", b"old data"),
        put(root, "Launcher.exe", b"old executable"),
        put(root, "NEXT Container/NEXT Container.exe", b"old service"),
    ];
    fs::write(
        root.join(".next-setup-owner"),
        b"Duluka Studios ShadowPlay NEXT Setup v1",
    )
    .unwrap();
    let raw=serde_json::to_vec(&json!({"schema":1,"channel":"CBT_TEST","archive_sha256":BASE_DIGEST,
      "manifest":{"schema_version":1,"product":"ShadowPlay NEXT","release":RELEASE,"entries":entries}})).unwrap();
    fs::write(root.join(".next-image-install.json"), &raw).unwrap();
    format!("{:x}", Sha256::digest(&raw))
}
#[test]
fn legacy_migration_success_preserves_verified_backup() {
    let (p, b, pkg, base, m) = setup();
    let (a, h) = global_archive(&p, &b);
    let product = p.join("product.7z");
    archive(&pkg, &product, &serde_json::to_value(&m).unwrap());
    let ph = digest_file(&product).unwrap();
    let root = p.join("legacy");
    let old = legacy_fixture(&root);
    let pin = LegacyPin {
        receipt_sha: &old,
        archive_sha: BASE_DIGEST,
        channel: "CBT_TEST",
        version: RELEASE,
        files: 3,
    };
    let r = migrate_fixture(
        &root,
        pin,
        &a,
        &h,
        RELEASE,
        &product,
        &ph,
        "CBTTEST",
        RELEASE,
        || Ok(()),
        |_| Ok(()),
        |_| Ok(()),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(r.base_files, base.len());
    assert_eq!(r.product_files, m.entries.len());
    assert_eq!(r.previous_files, 3);
    assert_eq!(
        digest_file(&r.backup.join(".next-image-install.json")).unwrap(),
        old
    );
    assert_eq!(
        fs::read(r.backup.join("LegacyOnly/old.txt")).unwrap(),
        b"old data"
    );
    assert!(!root.join("LegacyOnly").exists());
    assert!(!p.join(".next-image-install.lock").exists());
    let nr: Value =
        serde_json::from_slice(&fs::read(root.join(".next-build-install.json")).unwrap()).unwrap();
    assert_eq!(nr["archive_sha256"], ph);
    assert_eq!(nr["base_archive_sha256"], h);
    for e in base.iter().chain(&m.entries) {
        assert_eq!(digest_file(&root.join(&e.path)).unwrap(), e.sha256);
    }
}
#[test]
fn legacy_migration_rolls_back_when_postcheck_fails() {
    let (p, b, pkg, _, m) = setup();
    let (a, h) = global_archive(&p, &b);
    let product = p.join("product.7z");
    archive(&pkg, &product, &serde_json::to_value(&m).unwrap());
    let ph = digest_file(&product).unwrap();
    let root = p.join("legacy");
    let old = legacy_fixture(&root);
    let pin = LegacyPin {
        receipt_sha: &old,
        archive_sha: BASE_DIGEST,
        channel: "CBT_TEST",
        version: RELEASE,
        files: 3,
    };
    let r = migrate_fixture(
        &root,
        pin,
        &a,
        &h,
        RELEASE,
        &product,
        &ph,
        "CBTTEST",
        RELEASE,
        || Ok(()),
        |_| Ok(()),
        |_| Ok(()),
        |_| Err(io::Error::other("injected postcheck failure").into()),
    );
    assert_eq!(r.unwrap_err().to_string(), "injected postcheck failure");
    assert_eq!(
        digest_file(&root.join(".next-image-install.json")).unwrap(),
        old
    );
    assert_eq!(
        fs::read(root.join("LegacyOnly/old.txt")).unwrap(),
        b"old data"
    );
    assert!(!root.join(".next-build-install.json").exists());
    assert!(!p.join(".next-image-install.lock").exists());
    let journal = fs::read_dir(&p)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".next-legacy-migration-")
        })
        .unwrap()
        .join("transaction.log");
    assert!(fs::read_to_string(journal)
        .unwrap()
        .ends_with("ROLLED_BACK\n"));
}
#[test]
fn legacy_migration_refuses_untrusted_receipt_tamper_and_active_guard() {
    let (p, b, pkg, _, m) = setup();
    let (a, h) = global_archive(&p, &b);
    let product = p.join("product.7z");
    archive(&pkg, &product, &serde_json::to_value(&m).unwrap());
    let ph = digest_file(&product).unwrap();
    let root = p.join("legacy");
    let old = legacy_fixture(&root);
    let pin = LegacyPin {
        receipt_sha: &old,
        archive_sha: BASE_DIGEST,
        channel: "CBT_TEST",
        version: RELEASE,
        files: 3,
    };
    assert!(migrate_fixture(
        &root,
        pin,
        &a,
        &h,
        RELEASE,
        &product,
        &ph,
        "CBTTEST",
        RELEASE,
        || Err(io::Error::other("active/unknown Product").into()),
        |_| Ok(()),
        |_| Ok(()),
        |_| Ok(())
    )
    .is_err());
    let impostor = LegacyPin {
        receipt_sha: &"0".repeat(64),
        ..pin
    };
    assert!(migrate_fixture(
        &root,
        impostor,
        &a,
        &h,
        RELEASE,
        &product,
        &ph,
        "CBTTEST",
        RELEASE,
        || Ok(()),
        |_| Ok(()),
        |_| Ok(()),
        |_| Ok(())
    )
    .is_err());
    fs::write(root.join("LegacyOnly/old.txt"), b"tampered").unwrap();
    assert!(migrate_fixture(
        &root,
        pin,
        &a,
        &h,
        RELEASE,
        &product,
        &ph,
        "CBTTEST",
        RELEASE,
        || Ok(()),
        |_| Ok(()),
        |_| Ok(()),
        |_| Ok(())
    )
    .is_err());
    assert_eq!(
        digest_file(&root.join(".next-image-install.json")).unwrap(),
        old
    );
    assert!(!root.join(".next-build-install.json").exists());
}

#[test]
fn windows_probe_recognizes_only_this_test_image_in_its_own_root() {
    let exe = std::env::current_exe().unwrap();
    let names = [exe.file_name().unwrap().to_str().unwrap().to_lowercase()]
        .into_iter()
        .collect();
    let matching = super::scan_owned(exe.parent().unwrap(), &names).unwrap();
    assert!(matching.iter().any(|p| p.pid == std::process::id()));
    assert!(require_idle(&matching).is_err());
    let different = fixture();
    assert!(super::scan_owned(&different, &names).unwrap().is_empty());
}

#[test]
fn inaccessible_or_active_process_blocks_each_migration_boundary() {
    use std::cell::Cell;
    let (p, b, pkg, _, m) = setup();
    let (a, h) = global_archive(&p, &b);
    let product = p.join("product.7z");
    archive(&pkg, &product, &serde_json::to_value(&m).unwrap());
    let ph = digest_file(&product).unwrap();
    let root = p.join("legacy");
    let old = legacy_fixture(&root);
    let pin = LegacyPin {
        receipt_sha: &old,
        archive_sha: BASE_DIGEST,
        channel: "CBT_TEST",
        version: RELEASE,
        files: 3,
    };
    for failure in 1..=4 {
        for unavailable in [true, false] {
            let calls = Cell::new(0);
            let result = migrate_checked(
                &root,
                pin,
                &a,
                &h,
                RELEASE,
                &product,
                &ph,
                "CBTTEST",
                RELEASE,
                |_, owned| require_idle(owned),
                |_| Ok(()),
                |_| Ok(()),
                |_| panic!("promotion forbidden"),
                |at, _| {
                    calls.set(calls.get() + 1);
                    if calls.get() != failure {
                        return Ok(vec![]);
                    }
                    if unavailable {
                        return Err(super::fail("identity unavailable"));
                    }
                    Ok(vec![OwnedProcess {
                        pid: 7,
                        image: at.join("Launcher.exe"),
                    }])
                },
            );
            assert_eq!(calls.get(), failure);
            assert!(result.unwrap_err().to_string().contains(if unavailable {
                "identity unavailable"
            } else {
                "still running"
            }));
            assert_eq!(
                digest_file(&root.join(".next-image-install.json")).unwrap(),
                old
            );
            assert_eq!(
                fs::read(root.join("LegacyOnly/old.txt")).unwrap(),
                b"old data"
            );
            assert!(!p.join(".next-image-install.lock").exists());
        }
    }
}
