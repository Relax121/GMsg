use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/native/gmsg.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        let root =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo project directory"));
        println!("cargo:rustc-link-arg-bin=gmsg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=gmsg=/MANIFESTINPUT:{}",
            root.join("src/native/gmsg.manifest").display()
        );
    }
    if env::var_os("CARGO_FEATURE_INSTALLER").is_none() {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    for (key, file) in [
        ("GMSG_SETUP_PACKAGE", "setup.msix"),
        ("GMSG_SETUP_CERTIFICATE", "publisher.cer"),
    ] {
        println!("cargo:rerun-if-env-changed={key}");
        if let Some(path) = env::var_os(key).map(PathBuf::from) {
            println!("cargo:rerun-if-changed={}", path.display());
            fs::copy(path, output.join(file)).expect("copy installer payload");
        } else {
            // Check and test the launcher without generating or trusting a certificate.
            fs::write(output.join(file), []).expect("create empty installer payload");
        }
    }
    println!("cargo:rerun-if-env-changed=GMSG_SETUP_PUBLISHER");
}
