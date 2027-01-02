//! Test-only release data. Keys are ephemeral CNG handles. The exporter writes
//! only public material and synthetic archives into an unused V: lab directory.
use crate::{
    dynamic_catalog::{self as catalog, sha, Base, Feed, Package, Pin, VERSION},
    dynamic_plan::{Binding, Channel, Grant, Intent, Version},
    identity_descriptor::fixture_with_signer,
    split_release::{check_layout, dynamic_role, fixtures::packages_for},
    unique,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const LAUNCHER: &str = "4.10.1001.2";
const RUNTIME: &str = "4.10.1001.1";
const BUILD: &str = "4.10.1001.2";

fn compact(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}
fn json_value(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
fn pin(p: &Package) -> Pin {
    Pin {
        version: p.version.clone(),
        sha256: p.sha256.clone(),
        size_bytes: p.size_bytes,
    }
}
fn detached(v: Value, sign: &dyn Fn(&[u8]) -> Vec<u8>) -> Value {
    let raw = compact(&v);
    json!({"descriptor_b64":B64.encode(&raw),"signature_b64":B64.encode(sign(&raw))})
}
fn envelope(raw: &[u8], sign: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    compact(&json!({"catalog_b64":B64.encode(raw),
        "signature_b64":B64.encode(sign(&catalog::domain(raw)))}))
}
fn fixture_url(hash: &str) -> String {
    format!(
        "https://drive.usercontent.google.com/download?id={}&export=download",
        &hash[..32]
    )
}
pub(crate) fn feed(
    setup: &Pin,
    launcher: &str,
    build: &str,
    envelope: &[u8],
    sign: &dyn Fn(&[u8]) -> Vec<u8>,
) -> Vec<u8> {
    let catalog_sha = sha(envelope);
    let setup_url = fixture_url(&setup.sha256);
    let raw = catalog::setup_domain(
        &setup.version,
        &setup.sha256,
        setup.size_bytes,
        &setup_url,
        &catalog_sha,
    );
    let signature: String = sign(&raw)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let status = |v: &str| json!({"server_status":"online","maintenance":false,"version":v});
    compact(&json!({
        "schema_version":2,
        "dynamic_setup":{"version":setup.version,"download_url":setup_url,
            "sha256":setup.sha256,"size_bytes":setup.size_bytes,"signature":signature},
        "dynamic_catalog":{"download_url":fixture_url(&catalog_sha),"sha256":catalog_sha},
        "launcher":status(launcher),
        "channels":{"cbt_test":status(build)}
    }))
}

/// Build a complete V2 document and independent signed envelope. Return the
/// authenticated base identity to include in a future catalog's previous_bases.
pub fn make(
    dir: &Path,
    sign: &dyn Fn(&[u8]) -> Vec<u8>,
    launcher: &str,
    runtime: &str,
    build: &str,
    previous: Vec<Base>,
    setup: Pin,
) -> (Vec<u8>, Vec<u8>, Base) {
    make_for(
        dir, sign, launcher, runtime, build, previous, setup, "CBTTEST", "cbt_test",
    )
}
pub fn make_for(
    dir: &Path,
    sign: &dyn Fn(&[u8]) -> Vec<u8>,
    launcher: &str,
    runtime: &str,
    build: &str,
    previous: Vec<Base>,
    setup: Pin,
    channel: &str,
    feed_key: &str,
) -> (Vec<u8>, Vec<u8>, Base) {
    make_with_minimum(
        dir, sign, launcher, runtime, build, previous, setup, channel, feed_key, launcher,
    )
}
pub fn make_with_minimum(
    dir: &Path,
    sign: &dyn Fn(&[u8]) -> Vec<u8>,
    launcher: &str,
    runtime: &str,
    build: &str,
    previous: Vec<Base>,
    setup: Pin,
    channel: &str,
    feed_key: &str,
    minimum: &str,
) -> (Vec<u8>, Vec<u8>, Base) {
    let (l, r, b, fp) = packages_for(dir, launcher, runtime, build, channel, minimum);
    let inventory = |p: &Package| dynamic_role(&p.path(dir), p, &fp, None).unwrap();
    let mut base_entries = inventory(&l);
    base_entries.extend(inventory(&r));
    base_entries.sort_by(|x, y| x.path.cmp(&y.path));
    let product = inventory(&b);
    check_layout(&base_entries, &product, &fp).unwrap();
    let base_manifest = json!({
        "schema_version":1,"product":"ShadowPlay NEXT","release":l.version,"entries":base_entries
    });
    let build_manifest = json!({
        "schema_version":1,"product":"ShadowPlay NEXT","package_kind":"shadowplay",
        "channel":b.channel,"release":b.version,"required_base_version":l.version,
        "runtime_fingerprint":fp,"entries":product
    });
    let base = Base {
        launcher: pin(&l),
        runtime: pin(&r),
        package_sha256: sha(&compact(&json!({"launcher":l.sha256,"runtime":r.sha256}))),
        manifest_sha256: sha(&compact(&base_manifest)),
    };
    let global = detached(
        json!({
            "schema":1,"product":"ShadowPlay NEXT","kind":"global","channel":"GLOBAL",
            "version":l.version,"package_sha256":base.package_sha256,
            "manifest_sha256":base.manifest_sha256,"base_sha256":null,
            "base_manifest_sha256":null,"runtime_sha256":fp
        }),
        sign,
    );
    let build_manifest_sha = sha(&compact(&build_manifest));
    assert_eq!(b.manifest_sha256 == build_manifest_sha, minimum == launcher);
    let descriptor = detached(
        json!({
            "schema":1,"product":"ShadowPlay NEXT","kind":"build","channel":b.channel,
            "version":b.version,"package_sha256":b.sha256,"manifest_sha256":build_manifest_sha,
            "base_sha256":base.package_sha256,"base_manifest_sha256":base.manifest_sha256,
            "runtime_sha256":fp
        }),
        sign,
    );
    let body = compact(&json!({
        "schema_version":1,"product":"ShadowPlay NEXT","setup":setup,
        "launcher":l,"runtime":r,"runtime_fingerprint":fp,"global":global,
        "builds":[{"package":b,"descriptor":descriptor}],"previous_bases":previous
    }));
    let catalog = envelope(&body, sign);
    let mut v = json_value(&feed(&setup, launcher, build, &catalog, sign));
    let status = |p: &Package, tag: &str| json!({"version_stats":tag,"server_status":"online","maintenance":false,"version":p.version,"update":{"required":false,"minimum_version":p.version,"download_url":p.download_url,"sha256":p.sha256},"package":{"size_bytes":p.size_bytes}});
    v["launcher"] = status(&l, "Global");
    v["channels"] = json!({(feed_key):status(&b,channel)});
    (compact(&v), catalog, base)
}

fn unpack(bytes: &[u8]) -> Vec<u8> {
    B64.decode(json_value(bytes)["catalog_b64"].as_str().unwrap())
        .unwrap()
}

fn fixture(op: impl FnOnce(&str, &dyn Fn(&[u8]) -> Vec<u8>, &Pin, &[u8], &[u8])) {
    let dir = unique(&env::temp_dir(), "signed-catalog").unwrap();
    fixture_with_signer(|key, sign| {
        let data = b"test-only setup";
        let setup = Pin {
            version: VERSION.into(),
            sha256: sha(data),
            size_bytes: data.len() as u64,
        };
        let (v2, signed, _) = make(&dir, sign, LAUNCHER, RUNTIME, BUILD, vec![], setup.clone());
        op(key, sign, &setup, &v2, &signed);
    });
    fs::remove_dir_all(dir).unwrap();
}

fn grant(setup: &Pin, signed: &[u8]) -> Grant {
    Grant {
        intent: Intent {
            channel: Channel::CbtTest,
            version: Version::parse(BUILD).unwrap(),
            catalog_sha256: sha(signed),
        },
        setup_sha256: setup.sha256.clone(),
        expires: 120,
        binding: Binding {
            account: "test".to_owned(),
            session: 1,
        },
    }
}

#[test]
fn fixture_only_key_accepted_by_test_path_and_rejected_by_production_path() {
    fixture(|key, _, setup, v2, signed| {
        let grant = grant(setup, signed);
        let v = Feed::parse(v2, &setup.sha256, setup.size_bytes, Some(&grant)).unwrap();
        let verified = v.verify_with(signed, key).unwrap();
        assert_eq!(verified.digest, grant.intent.catalog_sha256);
        assert_eq!(verified.body.builds.len(), 1);
        assert_eq!(verified.body.builds[0].package.channel, "CBTTEST");
        assert_ne!(key, catalog::KEY);
        assert!(v.authenticate().is_err());
        assert!(v.verify(signed).is_err());
    });
}

#[test]
fn changed_feed_setup_catalog_grant_and_maintenance_rejected() {
    fixture(|key, _, setup, v2, signed| {
        let grant = grant(setup, signed);
        let parse =
            |bytes: &[u8], g: &Grant| Feed::parse(bytes, &setup.sha256, setup.size_bytes, Some(g));
        assert!(Feed::parse(v2, &"f".repeat(64), setup.size_bytes, None).is_err());
        assert!(Feed::parse(v2, &setup.sha256, setup.size_bytes + 1, None).is_err());
        for case in ["channel", "version", "setup", "catalog"] {
            let mut wrong = grant.clone();
            match case {
                "channel" => wrong.intent.channel = Channel::Stable,
                "version" => wrong.intent.version = Version::parse("4.10.1001.1").unwrap(),
                "setup" => wrong.setup_sha256 = "a".repeat(64),
                _ => wrong.intent.catalog_sha256 = "b".repeat(64),
            }
            assert!(parse(v2, &wrong).is_err(), "{case}");
        }
        for (path, value) in [
            ("/dynamic_setup/signature", json!("0".repeat(128))),
            ("/dynamic_setup/signature", json!("A".repeat(128))),
            (
                "/dynamic_setup/download_url",
                json!(fixture_url(&"a".repeat(64))),
            ),
            ("/dynamic_catalog/sha256", json!("d".repeat(64))),
            (
                "/dynamic_catalog/download_url",
                json!("https://other.invalid/x"),
            ),
            ("/launcher/maintenance", json!(true)),
            ("/channels/cbt_test/maintenance", json!(true)),
            ("/channels/cbt_test/server_status", json!("offline")),
            ("/channels/cbt_test/version", json!("4.10.1001.9")),
        ] {
            let mut changed = json_value(v2);
            *changed.pointer_mut(path).unwrap() = value;
            assert!(
                parse(&compact(&changed), &grant)
                    .and_then(|f| f.verify_with(signed, key))
                    .is_err(),
                "{path}"
            );
        }
        let mut changed = json_value(v2);
        changed["dynamic_setup"]
            .as_object_mut()
            .unwrap()
            .remove("signature");
        assert!(parse(&compact(&changed), &grant).is_err());
    });
}

#[test]
fn envelope_hash_and_signatures_are_independent_checks() {
    fixture(|key, sign, setup, v2, signed| {
        let verify = |v: &[u8], catalog: &[u8]| {
            Feed::parse(v, &setup.sha256, setup.size_bytes, None)
                .unwrap()
                .verify_with(catalog, key)
                .err()
                .expect("fixture must fail")
                .to_string()
        };
        let mut changed = signed.to_owned();
        changed.push(b'\n');
        assert!(verify(v2, &changed).contains("catalog SHA-256"));
        // Update and sign the metadata of each malformed envelope so that
        // successful outer checks cannot conceal a missing inner check.
        let reject = |bytes: &[u8], reason: &str| {
            let message = verify(&feed(setup, LAUNCHER, BUILD, bytes, sign), bytes);
            assert!(message.contains(reason), "expected {reason}, got {message}");
        };
        let mut env = json_value(signed);
        env["signature_b64"] = json!(B64.encode([0u8; 64]));
        reject(&compact(&env), "catalog signature");
        let mut raw = unpack(signed);
        raw.push(b'\n');
        reject(&envelope(&raw, sign), "noncanonical");
        for field in [
            "/global/signature_b64",
            "/builds/0/descriptor/signature_b64",
        ] {
            let mut body = json_value(&unpack(signed));
            *body.pointer_mut(field).unwrap() = json!(B64.encode([0u8; 64]));
            reject(&envelope(&compact(&body), sign), "descriptor signature");
        }
    });
}

#[test]
fn signed_rc100_and_predecessor_identities_bind_both_pins() {
    use crate::split_release::{EMBEDDED_PROFILE, RC100_ID, RC100_MANIFEST};
    fixture(|key, sign, setup, _, signed| {
        let valid = json_value(&unpack(signed));
        let profile = json_value(EMBEDDED_PROFILE);
        let verify = |body: &Value, launcher: &str| {
            let bytes = envelope(&compact(body), sign);
            let v2 = feed(setup, launcher, BUILD, &bytes, sign);
            Feed::parse(&v2, &setup.sha256, setup.size_bytes, None)
                .unwrap()
                .verify_with(&bytes, key)
        };
        let mut legacy = valid.clone();
        legacy["builds"] = json!([]);
        legacy["runtime_fingerprint"] = profile["runtime_fingerprint"].clone();
        for (role, revision) in [("launcher", "100"), ("runtime", "097")] {
            for field in ["files", "sha256", "size_bytes", "manifest_sha256"] {
                legacy[role][field] = profile["roles"][role][field].clone();
            }
            legacy[role]["version"] = profile["release"].clone();
            legacy[role]["revision"] = json!(revision);
        }
        let mut g = json_value(
            &B64.decode(valid["global"]["descriptor_b64"].as_str().unwrap())
                .unwrap(),
        );
        g["version"] = profile["release"].clone();
        g["package_sha256"] = json!(RC100_ID);
        g["manifest_sha256"] = json!(RC100_MANIFEST);
        g["runtime_sha256"] = profile["runtime_fingerprint"].clone();
        legacy["global"] = detached(g, sign);
        verify(&legacy, RUNTIME).unwrap();
        for (field, value) in [
            ("/launcher/sha256", json!("e".repeat(64))),
            ("/runtime/size_bytes", json!(42)),
            ("/runtime/version", json!(LAUNCHER)),
            ("/launcher/manifest_sha256", json!("f".repeat(64))),
            ("/runtime/files", json!(1)),
            ("/runtime/revision", json!("100")),
        ] {
            let mut altered = legacy.clone();
            *altered.pointer_mut(field).unwrap() = value;
            assert!(verify(&altered, RUNTIME).is_err(), "{field}");
        }
        let pin = |role: &str| {
            json!({"sha256":legacy[role]["sha256"],
            "version":legacy[role]["version"], "size_bytes":legacy[role]["size_bytes"]})
        };
        let mut forward = valid.clone();
        forward["previous_bases"] = json!([{"launcher":pin("launcher"), "runtime":pin("runtime"),
            "package_sha256":RC100_ID, "manifest_sha256":RC100_MANIFEST}]);
        verify(&forward, LAUNCHER).unwrap();
        for (field, value) in [
            ("/launcher/sha256", json!("e".repeat(64))),
            ("/previous_bases/0/package_sha256", json!("1".repeat(64))),
            ("/previous_bases/0/manifest_sha256", json!("2".repeat(64))),
            ("/previous_bases/0/launcher/version", json!(LAUNCHER)),
            ("/previous_bases/0/runtime/sha256", json!("3".repeat(64))),
        ] {
            let mut altered = forward.clone();
            *altered.pointer_mut(field).unwrap() = value;
            assert!(verify(&altered, LAUNCHER).is_err(), "{field}");
        }
    });
}

#[test]
fn even_correctly_signed_inconsistent_catalogs_fail() {
    fixture(|key, sign, setup, _, signed| {
        let valid = json_value(&unpack(signed));
        let reject = |body: &Value| {
            let changed = envelope(&compact(body), sign);
            let v2 = feed(setup, LAUNCHER, BUILD, &changed, sign);
            let parsed = Feed::parse(&v2, &setup.sha256, setup.size_bytes, None).unwrap();
            assert!(parsed.verify_with(&changed, key).is_err());
        };
        for (path, value) in [
            ("/setup/sha256", json!("a".repeat(64))),
            ("/launcher/size_bytes", json!(0)),
            (
                "/runtime/download_url",
                json!("https://other.invalid/package.7z"),
            ),
            ("/runtime_fingerprint", json!("f".repeat(64))),
            ("/builds/0/package/channel", json!("CBT1")),
            ("/builds/0/package/required_launcher", json!("5.0.0.0")),
            ("/builds/0/package/runtime_sha256", json!("a".repeat(64))),
            ("/builds/0/package/sha256", json!("b".repeat(64))),
            ("/builds/0/package/version", json!("4.10.1001.3")),
        ] {
            let mut body = valid.clone();
            *body.pointer_mut(path).unwrap() = value;
            reject(&body);
        }
        let mut body = valid.clone();
        body["builds"]
            .as_array_mut()
            .unwrap()
            .push(valid["builds"][0].clone());
        reject(&body);
        let mut body = valid.clone();
        let raw = B64
            .decode(
                valid["builds"][0]["descriptor"]["descriptor_b64"]
                    .as_str()
                    .unwrap(),
            )
            .unwrap();
        let mut descriptor = json_value(&raw);
        descriptor["base_sha256"] = json!("f".repeat(64));
        body["builds"][0]["descriptor"] = detached(descriptor, sign);
        reject(&body);
    });
}

#[test]
#[ignore = "explicit V: candidate and new test-only fixture directory required"]
fn export_candidate_fixture() {
    use sha2::{Digest, Sha256};
    use std::os::windows::fs::OpenOptionsExt;
    let lab = Path::new(r"V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Astra-lab");
    let output = PathBuf::from(env::var_os("NEXT_FIXTURE_DIR").expect("NEXT_FIXTURE_DIR"));
    let exe = PathBuf::from(env::var_os("NEXT_FIXTURE_CANDIDATE").expect("NEXT_FIXTURE_CANDIDATE"));
    let parent = output.parent().unwrap();
    assert!(output.starts_with(lab) && output != lab);
    assert!(output
        .components()
        .all(|c| !matches!(c, std::path::Component::ParentDir)));
    assert!(output
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b' ')));
    crate::no_links(parent).unwrap();
    assert!(parent
        .canonicalize()
        .unwrap()
        .starts_with(lab.canonicalize().unwrap()));
    let workspace = lab.parent().unwrap();
    assert!(
        exe.starts_with(workspace)
            && exe
                .canonicalize()
                .unwrap()
                .starts_with(workspace.canonicalize().unwrap())
    );
    crate::no_links(&exe).unwrap();
    let mut candidate = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&exe)
        .unwrap();
    assert!(candidate.metadata().unwrap().is_file());
    let mut h = Sha256::new();
    let size_bytes = std::io::copy(&mut candidate, &mut h).unwrap();
    assert!((1..=32 * 1024 * 1024).contains(&size_bytes));
    let setup = Pin {
        version: VERSION.to_owned(),
        sha256: format!("{:x}", h.finalize()),
        size_bytes,
    };
    fs::create_dir(&output).expect("new fixture directory only");
    fixture_with_signer(|key, sign| {
        let (v2, signed, _) = make(
            &output,
            sign,
            LAUNCHER,
            RUNTIME,
            BUILD,
            vec![],
            setup.clone(),
        );
        let v = Feed::parse(
            &v2,
            &setup.sha256,
            size_bytes,
            Some(&grant(&setup, &signed)),
        )
        .unwrap();
        let verified = v.verify_with(&signed, key).unwrap();
        assert!(v.verify(&signed).is_err());
        fs::write(output.join("V2.json"), &v2).unwrap();
        fs::write(output.join("dynamic_catalog.json"), &signed).unwrap();
        fs::write(output.join("catalog-body.json"), unpack(&signed)).unwrap();
        fs::write(output.join("fixture-public-key-xy.hex"), key).unwrap();
        for (kind, d) in [
            ("global", &verified.global),
            ("build", &verified.descriptors[&Channel::CbtTest]),
        ] {
            fs::write(output.join(format!("{kind}-descriptor.json")), &d.raw).unwrap();
            fs::write(output.join(format!("{kind}-descriptor.sig")), &d.sig).unwrap();
        }
        println!(
            "fixture verified with ephemeral public key only: setup={} bytes={} catalog={}",
            setup.sha256, setup.size_bytes, verified.digest
        );
    });
}

#[test]
#[ignore = "explicit private integrated candidate and real role archives required; offline verification only"]
fn integrated_real_role_archives_and_receipt_signatures() {
    let lab_path=std::env::var_os("NEXT_ROLE_FIXTURE_ROOT").map(PathBuf::from).unwrap_or_else(||PathBuf::from(r"V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Ajaw-RC104")); let lab=lab_path.as_path();
    let inputs=lab.join("unsigned-release");
    let read=|n:&str|fs::read(inputs.join(n)).unwrap();
    let doc=json_value(&read("roles.UNSIGNED.json"));
    let mut actual=Vec::new();
    let mut pins=Vec::new();
    let fp=doc["runtime_fingerprint"].as_str().unwrap();
    for role in ["launcher","runtime","build"] {
        let mut val=doc[role].clone();
        // Fixture-only URL, never fetched and never production-signed.
        if val["download_url"].is_null(){val["download_url"]=json!(fixture_url(val["sha256"].as_str().unwrap()));}
        let p:Package=serde_json::from_value(val).unwrap();
        let file=PathBuf::from(doc["source_paths"][role].as_str().unwrap());
        crate::no_links(&file).unwrap();
        let entries=dynamic_role(&file,&p,fp,None).unwrap();
        assert_eq!(entries.len(),p.files);actual.push(entries);pins.push(p);
    }
    let mut base=actual[0].clone();base.extend_from_slice(&actual[1]);check_layout(&base,&actual[2],fp).unwrap();
    base.sort_by(|a,b|a.path.cmp(&b.path));
    let base_receipt=json_value(&read("global-receipt.fixture-input.json"));
    let build_receipt=json_value(&read("build-receipt.fixture-input.json"));
    assert_eq!(json!(base),base_receipt["manifest"]["entries"]);
    assert_eq!(json!(actual[2]),build_receipt["manifest"]["entries"]);
    let candidate=if lab.join("candidate-HOLD-r2/NEXT Setup.exe").is_file(){lab.join("candidate-HOLD-r2/NEXT Setup.exe")}else{lab.join("candidate-HOLD/NEXT Setup.exe")};
    crate::no_links(&candidate).unwrap();let exe=fs::read(candidate).unwrap();
    let setup=Pin{version:VERSION.into(),sha256:sha(&exe),size_bytes:exe.len() as u64};
    fixture_with_signer(|key,sign|{
        let global=read("Global.descriptor.UNSIGNED.json");
        let build=read("CBTTEST.descriptor.UNSIGNED.json");
        let (_,files)=crate::identity_descriptor::verify_descriptor(&global,&sign(&global),key,&base_receipt,None).unwrap();assert_eq!(files.len(),445);
        let (_,files)=crate::identity_descriptor::verify_descriptor(&build,&sign(&build),key,&base_receipt,Some(&build_receipt)).unwrap();assert_eq!(files.len(),1164);
        let raw=compact(&json!({"schema_version":1,"product":"ShadowPlay NEXT","setup":setup,"launcher":pins[0],"runtime":pins[1],"runtime_fingerprint":fp,
            "global":detached(json_value(&global),sign),"builds":[{"package":pins[2],"descriptor":detached(json_value(&build),sign)}],"previous_bases":[]}));
        let signed=envelope(&raw,sign);
        let v2=feed(&setup,&pins[0].version,&pins[2].version,&signed,sign);
        let mut g=grant(&setup,&signed);g.intent.version=Version::parse(&pins[2].version).unwrap();let selected=Feed::parse(&v2,&setup.sha256,setup.size_bytes,Some(&g)).unwrap();
        assert!(selected.verify_with(&signed,key).is_ok());
        assert!(selected.verify(&signed).is_err());
    });
    println!("PASS real 306 Launcher + 139 Runtime + 719 CBTTEST payloads, normalized receipts, ephemeral signatures, and pinned catalog; no install.");
}
#[test]
#[ignore = "explicit owner-approved signed test-only feed, never a live installation"]
fn integrated_production_signatures_private_feed() {
    let lab_path=std::env::var_os("NEXT_ROLE_FIXTURE_ROOT").map(PathBuf::from).unwrap_or_else(||PathBuf::from(r"V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Ajaw-RC104")); let lab=lab_path.as_path();
    let dir=lab.join("signed-test");
    let setup=fs::read(if lab.join("candidate-HOLD/NEXT Setup.exe").is_file(){lab.join("candidate-HOLD/NEXT Setup.exe")}else{lab.join("candidate/NEXT Setup.exe")}).unwrap();
    let pin=Pin{version:VERSION.into(),sha256:sha(&setup),size_bytes:setup.len() as u64};
    let v2=fs::read(if dir.join("versionv2-CBTTEST-Intel-TEST.json").is_file(){dir.join("versionv2-CBTTEST-Intel-TEST.json")}else{dir.join("versionv2-RC104-TEST.json")}).unwrap();
    let envelope=fs::read(if dir.join("dynamic_catalog-CBTTEST-Intel.json").is_file(){dir.join("dynamic_catalog-CBTTEST-Intel.json")}else{dir.join("dynamic_catalog-RC104.json")}).unwrap();
    let mut g=grant(&pin,&envelope);g.intent.version=Version::parse("4.10.1001.1").unwrap();
    let h=Feed::parse(&v2,&pin.sha256,pin.size_bytes,Some(&g)).unwrap();
    h.authenticate().unwrap();let v=h.verify(&envelope).unwrap();assert_eq!(v.global.desc.version,"4.10.1001.3");assert_eq!(v.descriptors[&Channel::CbtTest].desc.version,"4.10.1001.1");
    let virgin=Feed::parse(&v2,&pin.sha256,pin.size_bytes,None).unwrap();virgin.authenticate().unwrap();assert!(virgin.verify(&envelope).is_ok());
    let mut bad=envelope.clone();let last=bad.len()-3;bad[last]^=1;assert!(h.verify(&bad).is_err());
    println!("PASS actual production pinned P256 signatures, test V2 Global and CBTTEST, modified catalog rejected; no install.");
}