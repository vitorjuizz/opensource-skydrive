//! Icon, version and manifest of the program, when it is built for Windows.
use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=instalador/assistente.rc");
    println!("cargo:rerun-if-changed=instalador/assistente.manifest");
    println!("cargo:rerun-if-changed=instalador/assistente.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        return;
    }
    let object = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("assistente.o");
    let built = ["x86_64-w64-mingw32-windres", "windres"]
        .iter()
        .any(|tool| Command::new(tool).args(["-O", "coff", "assistente.rc", "-o"]).arg(&object).current_dir("instalador").status().is_ok_and(|status| status.success()));
    assert!(built, "windres is needed for the icon and the manifest");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
