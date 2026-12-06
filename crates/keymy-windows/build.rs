use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/keyamar-icon.ico");
    println!("cargo:rerun-if-changed=../../assets/keyamar-icon-64.png");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };

    let ico_path = PathBuf::from(&manifest_dir)
        .join("..")
        .join("..")
        .join("assets")
        .join("keyamar-icon.ico");
    if !ico_path.exists() {
        return;
    }

    let out_path = PathBuf::from(&out_dir);
    let rc_path = out_path.join("keyamar.rc");
    let res_path = out_path.join("keyamar.res");
    let escaped_ico = ico_path.to_string_lossy().replace('\\', "\\\\");
    let rc_contents = format!("1 ICON \"{escaped_ico}\"\n");

    if fs::write(&rc_path, rc_contents).is_err() {
        return;
    }

    let ok = Command::new("rc.exe")
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .is_ok_and(|s| s.success());

    if ok && res_path.exists() {
        println!("cargo:rustc-link-arg-bin=keymy-portable={}", res_path.display());
    }
}
