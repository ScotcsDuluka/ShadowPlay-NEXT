const RELEASE: &str = "4.10.1001.1";
const BASE_DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const BASE_FILES: &[&str] = &[
    "Launcher.exe",
    "ROOT_Package",
    "NEXT Launcher/Launcher.dll",
    "NEXT Container/NEXT Container.exe",
    "NEXT Container/NEXT Container User.exe",
    "NEXT Container/NEXT Setup Provisioner.exe",
    "NEXT Container/user_startup.ps1",
    "Runtime/CEF/libcef.dll",
    "Runtime/CEF128/libcef.dll",
];
const PRODUCT_FILES: &[&str] = &[
    "Load Broker/load.dll",
    "NEXT Adapter/adapter.dll",
    "NEXT Capture/capture.exe",
    "NEXT Graphics/graphics.exe",
    "Overlay On-Screen Control/osc.dll",
    "Overlay On-Screen Control/เอกสาร UI.md",
    "NEXT Container/NEXT SPHelper.exe",
];
fn fixture() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "next-component-package-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&p).unwrap();
    p
}
fn entry(path: &str, bytes: &[u8]) -> Entry {
    Entry {
        path: path.into(),
        size: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    }
}
fn put(root: &Path, path: &str, bytes: &[u8]) -> Entry {
    let f = root.join(path);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(&f, bytes).unwrap();
    entry(path, bytes)
}
fn make_base(root: &Path) -> Vec<Entry> {
    fs::create_dir(root).unwrap();
    let entries: Vec<Entry> = BASE_FILES
        .iter()
        .map(|p| put(root, p, p.as_bytes()))
        .collect();
    fs::write(
        root.join(".next-setup-owner"),
        b"Duluka Studios ShadowPlay NEXT Setup v1",
    )
    .unwrap();
    fs::write(root.join(".next-image-install.json"),serde_json::to_vec(&json!({
        "schema":1,"channel":"GLOBAL","archive_sha256":BASE_DIGEST,
        "manifest":{"schema_version":1,"product":"ShadowPlay NEXT","release":RELEASE,"entries":entries}
    })).unwrap()).unwrap();
    entries
}
fn prepare(root: &Path, base: &[Entry]) -> ShadowplayManifest {
    fs::create_dir(root).unwrap();
    let entries: Vec<Entry> = PRODUCT_FILES
        .iter()
        .map(|p| put(&root.join("payload"), p, p.as_bytes()))
        .collect();
    ShadowplayManifest {
        schema_version: 1,
        package_kind: "shadowplay".into(),
        product: "ShadowPlay NEXT".into(),
        channel: "CBTTEST".into(),
        release: RELEASE.into(),
        required_base_version: RELEASE.into(),
        runtime_fingerprint: runtime_fingerprint(base).unwrap(),
        entries,
    }
}
fn archive(dir: &Path, path: &Path, m: &Value) {
    fs::write(dir.join("manifest.json"), serde_json::to_vec(m).unwrap()).unwrap();
    let seven = PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");
    let status = Command::new(seven)
        .current_dir(dir)
        .args(["a", "-t7z", "-mx=1"])
        .arg(path)
        .args(["manifest.json", "payload"])
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "7z failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}
fn setup() -> (PathBuf, PathBuf, PathBuf, Vec<Entry>, ShadowplayManifest) {
    let p = fixture();
    let b = p.join("base");
    let pkg = p.join("pkg");
    let entries = make_base(&b);
    let m = prepare(&pkg, &entries);
    (p, b, pkg, entries, m)
}
fn global_archive(p: &Path, b: &Path) -> (PathBuf, String) {
    let dir = p.join("global-archive");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("_Build"), b"GLOBAL").unwrap();
    fs::create_dir(dir.join("_metadata")).unwrap();
    fs::write(dir.join("_metadata/_version"), RELEASE).unwrap();
    fs::write(
        dir.join("_metadata/_info"),
        b"Company=Duluka Studios\nPublisher=Duluka Studios\n",
    )
    .unwrap();
    fs::write(dir.join("_metadata/!anti_rollback"), b"true").unwrap();
    for path in BASE_FILES {
        put(&dir.join("image"), path, &fs::read(b.join(path)).unwrap());
    }
    let a = p.join("global.7z");
    let seven = PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join("7-Zip/7z.exe");
    let result = Command::new(seven)
        .current_dir(&dir)
        .args(["a", "-t7z", "-mx=1"])
        .arg(&a)
        .args(["_Build", "_metadata", "image"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "7z failed:{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let h = digest_file(&a).unwrap();
    (a, h)
}
