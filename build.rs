use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    println!("cargo:rerun-if-changed=assets/app-icon.rc");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = manifest_dir.join("assets").join("app-icon.rc");
    let res_path = out_dir.join("app-icon.res");

    let compiler = if Command::new("llvm-rc").arg("/?").output().is_ok() {
        "llvm-rc"
    } else if Command::new("rc").arg("/?").output().is_ok() {
        "rc"
    } else {
        panic!("Neither llvm-rc nor rc was found in PATH to compile Windows icon resources");
    };

    let status = Command::new(compiler)
        .arg("/FO")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .expect("Failed to execute Windows resource compiler");

    assert!(
        status.success(),
        "{compiler} failed with status {status} while compiling {}",
        rc_path.display()
    );

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
