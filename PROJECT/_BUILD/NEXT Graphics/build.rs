use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let build = root.ancestors().find(|ancestor| ancestor.join("PROJECT").is_dir() && ancestor.join("Build").is_dir()).expect("repository root with PROJECT and Build").join("Build");
    let icon = root.join("../NEXT Container/src/Resources/NV.ico");
    println!("cargo:rerun-if-changed={}", build.display());
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-env-changed=SPN_BUILD_VERSION");
    println!("cargo:rerun-if-env-changed=SPN_RC");
    let version = env::var("SPN_BUILD_VERSION").unwrap_or_else(|_| {
        let markers: Vec<_> = fs::read_dir(&build)
            .expect("Build marker folder")
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let (version, tag) = name.split_once("-[")?;
                if !tag.ends_with(']') || !valid(version) {
                    return None;
                }
                Some(version.to_owned())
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
    assert!(icon.is_file(), "missing shared NEXT application icon");
    let rc = env::var_os("SPN_RC").unwrap_or_else(|| "rc.exe".into());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = icon.to_string_lossy().replace('\\', "\\\\");
    let numeric = version.replace('.', ",");
    let source = out.join("NEXT-Graphics.rc");
    let resource = out.join("NEXT-Graphics.res");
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
   VALUE "FileDescription", "ShadowPlay NEXT Graphics Manager\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "InternalName", "NEXT Graphics\0"
   VALUE "OriginalFilename", "NEXT Graphics.exe\0"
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
    let status = Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&source)
        .status()
        .expect("Windows resource compiler");
    assert!(status.success(), "resource compilation failed");
    println!(
        "cargo:rustc-link-arg-bin=NEXT-Graphics={}",
        resource.display()
    );
}

fn valid(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && part.parse::<u16>().is_ok()
        })
}
