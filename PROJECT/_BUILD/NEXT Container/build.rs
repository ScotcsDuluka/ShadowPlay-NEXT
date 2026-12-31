use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let build = root.ancestors().find(|ancestor| ancestor.join("PROJECT").is_dir() && ancestor.join("Build").is_dir()).expect("repository root with PROJECT and Build").join("Build");
    println!("cargo:rerun-if-changed={}", build.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("src/Resources/NV.ico").display()
    );
    println!("cargo:rerun-if-env-changed=SPN_BUILD_VERSION");
    println!("cargo:rerun-if-env-changed=SPN_RC");
    let version = env::var("SPN_BUILD_VERSION").unwrap_or_else(|_| {
        let markers: Vec<_> = fs::read_dir(&build)
            .expect("Build marker folder")
            .filter_map(Result::ok)
            .filter(|e| e.path().is_file())
            .filter_map(|e| {
                let n = e.file_name().into_string().ok()?;
                let (v, t) = n.split_once("-[")?;
                if !t.ends_with(']') || !valid(v) {
                    return None;
                }
                Some(v.to_owned())
            })
            .collect();
        assert_eq!(
            markers.len(),
            1,
            "expected one central build version marker"
        );
        markers[0].clone()
    });
    assert!(valid(&version), "invalid Windows version");
    println!("cargo:rustc-env=SPN_BUILD_VERSION={version}");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let rc = env::var_os("SPN_RC").unwrap_or_else(|| "rc.exe".into());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = root.join("src/Resources/NV.ico");
    assert!(icon.is_file(), "missing NV.ico");
    let icon = icon.to_string_lossy().replace('\\', "\\\\");
    let numeric = version.replace('.', ",");
    // (bin target, description, deployed file name without ".exe")
    for (name, desc, deployed) in [
        (
            "NEXT-Container",
            "ShadowPlay NEXT Container Service",
            "NEXT Container",
        ),
        (
            "NEXT-Container-User",
            "ShadowPlay NEXT Container User",
            "NEXT Container User",
        ),
    ] {
        let source = out.join(format!("{name}.rc"));
        let res = out.join(format!("{name}.res"));
        let script = format!(
            r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 1
FILESUBTYPE 0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", "Duluka Studios\0"
   VALUE "FileDescription", "{desc}\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "InternalName", "{deployed}\0"
   VALUE "OriginalFilename", "{deployed}.exe\0"
   VALUE "ProductName", "ShadowPlay NEXT\0"
   VALUE "ProductVersion", "{version}\0"
   VALUE "LegalCopyright", "Copyright (C) 2026 Duluka Studios\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
        );
        fs::write(&source, script).unwrap();
        let status = Command::new(&rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(&source)
            .status()
            .expect("Windows resource compiler");
        assert!(status.success(), "resource compilation failed");
        println!("cargo:rustc-link-arg-bin={name}={}", res.display());
    }
}
fn valid(v: &str) -> bool {
    let n: Vec<_> = v.split('.').collect();
    n.len() == 4
        && n.iter().all(|x| {
            !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()) && x.parse::<u16>().is_ok()
        })
}
