use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/Reclip.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/app.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("resources.o");
    let tool = env::var("WINDRES").unwrap_or("windres".into());
    let ok = Command::new(tool)
        .current_dir("assets")
        .args(["-i", "app.rc", "-O", "coff", "-o"])
        .arg(&out)
        .status()
        .expect("windres missing");
    assert!(ok.success());
    println!("cargo:rustc-link-arg={}", out.display());
}
