use std::{env, fs, path::PathBuf};

fn main() {
    let source = PathBuf::from("assets").join("ThermalrightMiniDisplay.exe");
    println!("cargo:rerun-if-changed={}", source.display());

    if !source.is_file() {
        panic!(
            "Missing {}. Build the native C++ app first, then copy publish\\ThermalrightMiniDisplay.exe to installer\\assets\\ThermalrightMiniDisplay.exe.",
            source.display()
        );
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
    let embedded = out_dir.join("ThermalrightMiniDisplay.exe");
    fs::copy(&source, &embedded).expect("Could not copy the native display payload into the installer build");
}
