use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let build = root
        .ancestors()
        .map(|path| path.join("Build"))
        .find(|path| path.is_dir())
        .expect("repository Build folder");
    println!("cargo:rerun-if-changed={}", build.display());
    let icon = root.join("src/Resources/NV.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-env-changed=SPN_BUILD_VERSION");
    println!("cargo:rerun-if-env-changed=SPN_RC");
    let stage_path=build.parent().expect("repo root").join("Common/release-stage.txt");
    println!("cargo:rerun-if-changed={}",stage_path.display());
    println!("cargo:rerun-if-env-changed=SPN_RELEASE_STAGE");
    let stage=env::var("SPN_RELEASE_STAGE").unwrap_or_else(|_|fs::read_to_string(&stage_path).expect("release stage").trim().to_owned());
    assert!(matches!(stage.as_str(),"CBTTEST"|"CBT1"),"unsupported CBT release stage");
    println!("cargo:rustc-env=SPN_RELEASE_STAGE={stage}");

    let version = env::var("SPN_BUILD_VERSION").unwrap_or_else(|_| {
        let markers: Vec<_> = fs::read_dir(&build)
            .expect("Build marker folder")
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let (version, suffix) = name.split_once("-[")?;
                (suffix.ends_with(']') && valid_version(version)).then(|| version.to_owned())
            })
            .collect();
        assert_eq!(
            markers.len(),
            1,
            "expected one central build version marker"
        );
        markers[0].clone()
    });
    assert!(valid_version(&version), "invalid Windows version");
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    assert!(icon.is_file(), "missing NV.ico");
    let icon = icon.to_string_lossy().replace('\\', "\\\\");
    let numeric = version.replace('.', ",");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = out.join("NEXT-Backend.rc");
    let resource = out.join("NEXT-Backend.res");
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
   VALUE "FileDescription", "ShadowPlay NEXT Overlay Backend\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "InternalName", "NEXT Backend\0"
   VALUE "OriginalFilename", "NEXT Backend.exe\0"
   VALUE "ProductName", "ShadowPlay NEXT\0"
   VALUE "ProductVersion", "{version}\0"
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
    let rc = env::var_os("SPN_RC").unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&source)
        .status()
        .expect("Windows resource compiler");
    assert!(status.success(), "NEXT Backend resource compilation failed");
    println!(
        "cargo:rustc-link-arg-bin=NEXT-Backend={}",
        resource.display()
    );
}

fn valid_version(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && part.parse::<u16>().is_ok()
        })
}
