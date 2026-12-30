use std::{env, path::PathBuf};

fn main() {
    let native = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../native");
    println!("cargo:rerun-if-changed={}", native.display());
    println!("cargo:rerun-if-env-changed=DULUKA_NVENC_INCLUDE");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .warnings_into_errors(true)
        .include(native.join("common"))
        .file(native.join("nvidia/version.cpp"));
    if cfg!(feature = "mock-nvenc") {
        build.file(native.join("nvidia/mock.cpp"));
    }
    if cfg!(feature = "nvenc-headers") {
        let include = env::var_os("DULUKA_NVENC_INCLUDE")
            .unwrap_or_else(|| native.join("nvidia/sdk13").into_os_string());
        build.include(include).define("DULUKA_CHECK_SDK", None);
    }
    if cfg!(feature = "nvenc") {
        build.file(native.join("nvidia/encoder.cpp"));
    }
    if cfg!(feature = "qsv") {
        for key in ["DULUKA_VPL_INCLUDE", "DULUKA_VPL_LIB"] {
            println!("cargo:rerun-if-env-changed={key}");
        }
        let include = env::var_os("DULUKA_VPL_INCLUDE").expect("oneVPL api directory");
        let lib = PathBuf::from(env::var_os("DULUKA_VPL_LIB").expect("oneVPL static lib directory"));
        build.include(include).file(native.join("intel/encoder.cpp")).flag_if_supported("/EHsc");
        println!("cargo:rerun-if-changed={}", lib.join("vpl.lib").display());
        println!("cargo:rustc-link-search=native={}", lib.display());
        println!("cargo:rustc-link-lib=static=vpl");
        for lib in ["dxgi", "d3d11", "advapi32", "cfgmgr32", "ole32", "setupapi"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
    build.compile("duluka_nvenc");
}
