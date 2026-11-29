use std::{fs, process::Command};

/// The GPUI shell ships beside the Tauri app, so keep the user-facing version
/// and commit marker in sync with tauri.conf.json and Vite's APP_COMMIT_SHA.
fn main() {
    println!("cargo:rerun-if-changed=../../src-tauri/tauri.conf.json");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs");
    println!("cargo:rerun-if-changed=../../.git/packed-refs");

    let config = fs::read_to_string("../../src-tauri/tauri.conf.json")
        .expect("read src-tauri/tauri.conf.json");
    let parsed: serde_json::Value =
        serde_json::from_str(&config).expect("parse src-tauri/tauri.conf.json");
    let version = parsed
        .get("version")
        .and_then(|value| value.as_str())
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    println!("cargo:rustc-env=SIEGU_APP_VERSION={version}");

    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir("../..")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default();
    println!("cargo:rustc-env=SIEGU_APP_COMMIT_SHA={commit}");
}
