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
    build.compile("duluka_nvenc");
}
