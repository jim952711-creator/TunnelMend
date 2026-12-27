use std::{env, path::PathBuf, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        println!("cargo:rerun-if-changed=src/mac-control.c");
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("vpn-control");
        let arch = if env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "aarch64" {
            "arm64"
        } else {
            "x86_64"
        };
        let status = Command::new("/usr/bin/clang")
            .args([
                "-arch",
                arch,
                "-mmacosx-version-min=12.0",
                "-Oz",
                "-Wall",
                "-Werror",
                "src/mac-control.c",
                "-framework",
                "Security",
                "-framework",
                "CoreFoundation",
                "-o",
            ])
            .arg(out)
            .status()
            .expect("macOS helper compiler");
        assert!(status.success());
        return;
    }
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    for name in ["app.manifest", "app.rc", "app.ico"] {
        println!("cargo:rerun-if-changed=assets/{name}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let obj = out.join(if msvc { "app.res" } else { "app.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&obj)
            .arg("assets/app.rc")
            .status()
    } else {
        Command::new("x86_64-w64-mingw32-windres")
            .args(["-i", "assets/app.rc", "-O", "coff", "-o"])
            .arg(&obj)
            .status()
    };
    assert!(
        status
            .expect("Windows resource compiler required")
            .success()
    );
    println!("cargo:rustc-link-arg-bin=tunnelmend={}", obj.display());
}
