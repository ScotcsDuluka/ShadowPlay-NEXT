//! Offline read-only QA with a frozen split snapshot, previously signed .8
//! identity and exact Global archives. No signer, installation or service calls.
use next_rust_setup::{
    dynamic_catalog::Verified,
    dynamic_plan::{Binding, Channel, Grant, Intent, Role, Version},
    global_v2::{resolve, Snapshot, CHANNEL_ID, LAUNCHER_ID, RUNTIME_ID},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
type R<T> = Result<T, Box<dyn std::error::Error>>;
const OUTER: &str = "e4b48b7ad5a420d6dcb1cbc932147a538d4f4d1a97beab2017422a58300499ac";
const CATALOG: &str = "41a4726f3328103050b836fc624f1d3d2b590c19971154b4bacb4b365abc4604";
const CATALOG_ID: &str = "1TgE8QB1hHrhl92Q_agggQaOXL6O_2aWf";
fn dir() -> PathBuf {
    std::env::var_os("ASTRA_INPUTS")
        .expect("frozen .8 evidence")
        .into()
}
fn bytes(name: &str) -> Vec<u8> {
    fs::read(dir().join(name)).unwrap()
}
fn document(name: &str) -> Value {
    serde_json::from_slice(&bytes(name)).unwrap()
}
fn auth(ch: Channel, version: &str) -> Grant {
    Grant {
        binding: Binding {
            account: "test-desktop".into(),
            session: 1,
        },
        expires: 120,
        setup_sha256: OUTER.into(),
        intent: Intent {
            channel: ch,
            version: Version::parse(version).unwrap(),
            catalog_sha256: CATALOG.into(),
        },
    }
}
fn check(g: Option<&Grant>, mut change: impl FnMut(&str, &mut Vec<u8>)) -> R<(Verified, Snapshot)> {
    let mut source = bytes("V2.8-PRIVATE-TEST.signed.json");
    change("source", &mut source);
    resolve(
        OUTER,
        3099648,
        g,
        1,
        |id| {
            let mut b = bytes(match id {
                LAUNCHER_ID => "launcher.json",
                RUNTIME_ID => "runtime.json",
                CHANNEL_ID => {
                    assert!(g.is_some_and(|x| x.intent.channel != Channel::Global));
                    "channel.json"
                }
                CATALOG_ID => "dynamic_catalog.8-PRIVATE-TEST.json",
                _ => panic!("unexpected metadata source"),
            });
            change(id, &mut b);
            Ok(b)
        },
        || Ok(source),
    )
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn real_global_preflight_without_login_or_channel_download() -> R<()> {
    let exe = bytes("NEXT Setup.8-HOLD.exe");
    assert_eq!(exe.len(), 3099648);
    assert_eq!(format!("{:x}", Sha256::digest(exe)), OUTER);
    let (c, _) = check(None, |_, _| {})?;
    let root = dir().join("absent-setup-target");
    assert!(!root.try_exists()?);
    let s = c.select(&root, None, 1)?;
    assert_eq!(s.roles(), [Role::Launcher, Role::Runtime]);
    assert_eq!(s.digest(), CATALOG);
    let mut total = 0;
    for p in s.packages() {
        println!(
            "VERIFIED {} {} {} {} {} {}",
            p.role, p.version, p.sha256, p.size_bytes, p.manifest_sha256, p.files
        );
        total += p.files
    }
    assert_eq!(total, 445);
    s.preflight(&dir())?;
    assert!(!root.try_exists()?);
    println!("Global receipt and inventory pass, files={total}");
    Ok(())
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn signed_pointers_only_and_independent_versions() -> R<()> {
    let g = auth(Channel::Global, "4.10.1001.3");
    let (_, first) = check(Some(&g), |_, _| {})?;
    let (_, next) = check(Some(&g), |id, b| {
        if id == "source" {
            let mut v: Value = serde_json::from_slice(b).unwrap();
            v.as_object_mut().unwrap().retain(|k, _| {
                matches!(
                    k.as_str(),
                    "dynamic_setup" | "schema_version" | "dynamic_catalog"
                )
            });
            *b = serde_json::to_vec(&v).unwrap()
        }
    })?;
    assert_eq!(first, next);
    let (_, changed) = check(Some(&g), |id, b| {
        if id == RUNTIME_ID {
            b.push(b' ')
        }
    })?;
    assert_ne!(first, changed);
    assert!(check(Some(&auth(Channel::Global, "4.10.1001.1")), |_, _| {}).is_err());
    Ok(())
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn channel_policy_rejects_disabled_rollback_maintenance_and_ambiguity() {
    let g = auth(Channel::Cbt1, "4.10.1004.1");
    for (key, value) in [
        ("visible", json!("")),
        ("maintenance", json!(true)),
        ("anti_rollback", json!(false)),
        ("anti_rollback", json!(null)),
        ("server_status", json!("offline")),
    ] {
        let failure = check(Some(&g), |id, b| {
            if id == CHANNEL_ID {
                let mut v: Value = serde_json::from_slice(b).unwrap();
                v["package"][0]["GLOBAL"][1]["CBT1"][0][key] = value.clone();
                *b = serde_json::to_vec(&v).unwrap();
            }
        })
        .err()
        .unwrap()
        .to_string();
        assert!(failure.contains("channel policy"), "{key} {failure}");
    }
    let duplicate = check(Some(&g), |id, b| {
        if id == CHANNEL_ID {
            let mut v: Value = serde_json::from_slice(b).unwrap();
            let entries = v["package"][0]["GLOBAL"].as_array_mut().unwrap();
            entries.push(entries[1].clone());
            *b = serde_json::to_vec(&v).unwrap();
        }
    })
    .err()
    .unwrap()
    .to_string();
    assert!(duplicate.contains("Ambiguous"));
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn no_package_no_build_even_with_legacy_signed_row() {
    for (ch, v) in [
        (Channel::Cbt1, "4.10.1004.1"),
        (Channel::CbtTest, "4.10.1001.1"),
    ] {
        let g = auth(ch, v);
        let e = check(Some(&g), |id, _| assert_ne!(id, CATALOG_ID))
            .err()
            .unwrap()
            .to_string();
        assert!(e.contains("incomplete package metadata"), "{e}");
        println!("{ch:?} {v}: {e}");
    }
    for ch in [Channel::Stable, Channel::Beta, Channel::Obt] {
        assert!(check(Some(&auth(ch, "4.10.1001.1")), |_, _| {}).is_err());
    }
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn package_and_manifest_fields_must_match_signature() {
    for role in [LAUNCHER_ID, RUNTIME_ID] {
        for (key,change) in [("version",json!("4.10.1001.4")),("download_url",json!("https://drive.usercontent.google.com/download?id=1PFLhspXTi5Ora--bRs0LoJCLMwc4IPQ3&export=download")),("files",json!(2)),("size_bytes",json!(123456)),("manifest_sha256",json!(CATALOG)),("sha256",json!(OUTER))]{
            let result=check(None,|id,b|if id==role{
                let mut v:Value=serde_json::from_slice(b).unwrap();
                let row=&mut v["package"][0]["GLOBAL"][0]["Stable"][0];
                if matches!(key,"version"|"download_url"){row[key]=change.clone()}
                else{row["package_info"][0][key]=change.clone()}
                *b=serde_json::to_vec(&v).unwrap();
            });
            assert!(result.is_err(),"accepted {role} {key}");
        }
    }
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn malformed_ambiguous_or_wrong_role_rejected() {
    let original = String::from_utf8(bytes("launcher.json")).unwrap();
    let mut v = document("launcher.json");
    let g = v["package"][0]["GLOBAL"].as_array_mut().unwrap();
    g.push(g[0].clone());
    for bad in [
        bytes("runtime.json"),
        vec![b' '; 65537],
        vec![],
        serde_json::to_vec(&v).unwrap(),
        original
            .replacen("\"Stable\":", "\"Stable\":[],\"Stable\":", 1)
            .into_bytes(),
        original
            .replacen("\"files\":", "\"files\":1,\"files\":", 1)
            .into_bytes(),
        original.replace("GLOBAL", "TESTER").into_bytes(),
        original.replace("4.10.1001.3", "4.10.1001.03").into_bytes(),
        original.replace("https://", "http://").into_bytes(),
    ] {
        assert!(check(None, |id, b| if id == LAUNCHER_ID {
            *b = bad.clone()
        })
        .is_err());
    }
}
#[test]
#[ignore = "requires frozen .8 evidence"]
fn wrong_exe_stale_grant_changed_signature_or_catalog_rejected() {
    let mut grant = auth(Channel::Global, "4.10.1001.3");
    grant.expires = 1;
    assert!(check(Some(&grant), |_, _| {}).is_err());
    grant.expires = 100;
    grant.intent.catalog_sha256 = OUTER.into();
    assert!(check(Some(&grant), |_, _| {}).is_err());
    for (id, key) in [
        ("source", "signature"),
        ("source", "sha256"),
        (CATALOG_ID, "signature_b64"),
    ] {
        assert!(check(None, |s, b| if s == id {
            let mut v: Value = serde_json::from_slice(b).unwrap();
            if id == "source" {
                v["dynamic_setup"][key] = json!(CATALOG)
            } else {
                v[key] = json!(OUTER)
            }
            *b = serde_json::to_vec(&v).unwrap();
        })
        .is_err());
    }
}
#[test]
#[ignore = "requires newly built unsigned EXE and previous signed .8 evidence"]
fn old_metadata_never_authorizes_new_candidate() {
    let exe = fs::read(std::env::var_os("ASTRA_NEW_EXE").unwrap()).unwrap();
    let hash = format!("{:x}", Sha256::digest(&exe));
    assert_ne!(hash, OUTER);
    let e = resolve(
        &hash,
        exe.len() as u64,
        None,
        1,
        |id| {
            Ok(bytes(match id {
                LAUNCHER_ID => "launcher.json",
                RUNTIME_ID => "runtime.json",
                _ => panic!("old pin accepted"),
            }))
        },
        || Ok(bytes("V2.8-PRIVATE-TEST.signed.json")),
    )
    .err()
    .unwrap()
    .to_string();
    println!("EXE {hash} {} rejected: {e}", exe.len());
    assert!(e.contains("Setup identity differs"));
}
