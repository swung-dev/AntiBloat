use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=catalog");
    println!("cargo:rerun-if-changed=look/src");
    println!("cargo:rerun-if-changed=look/rules.txt");
    println!("cargo:rerun-if-changed=look/Cargo.toml");
    embed_resource::compile_for("assets/antibloat.rc", ["AntiBloat"], embed_resource::NONE).manifest_required().unwrap();
    // The library for Explorer is a program of its own, and travels inside of this one. It is built with the same flags, which cargo hands on
    let to = PathBuf::from(env::var("OUT_DIR").unwrap()).join("look");
    let ok = Command::new(env::var("CARGO").unwrap()).args(["build", "--release", "--manifest-path", "look/Cargo.toml", "--target-dir"]).arg(&to).status().is_ok_and(|s| s.success());
    assert!(ok, "the library in the folder look does not build");
    println!("cargo:rustc-env=AB_LOOK={}", to.join("release/antibloat_look.dll").display());
}
