// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// On desktop the app runs on the Chromium Embedded Framework runtime, which
// re-launches the same executable as its renderer/GPU/utility processes. The
// attribute dispatches those helper invocations before the app is built.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri_runtime_cef::cef_entry_point]
fn main() {
    siegu_lib::run()
}

// Mobile targets keep the system webview (wry) runtime.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn main() {
    siegu_lib::run()
}
