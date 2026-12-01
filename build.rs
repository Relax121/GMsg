use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_INSTALLER").is_none() {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    for (key, file) in [
        ("GLANCE_SETUP_PACKAGE", "setup.msix"),
        ("GLANCE_SETUP_CERTIFICATE", "publisher.cer"),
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
    println!("cargo:rerun-if-env-changed=GLANCE_SETUP_PUBLISHER");
}
