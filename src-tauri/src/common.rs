use std::sync::OnceLock;

use tauri::Emitter;
use tauri::Manager;

/// The resolved config directory, cached after the first successful lookup.
///
/// On Android `app_config_dir()` is a mobile-plugin round trip into Kotlin
/// (`activity.dataDir`). Resolving it fresh on every command, from many
/// threads, meant a single failed or empty resolution silently turned into
/// "no folders, not initialized, scan does nothing" — the app looked like a
/// fresh install with an empty library. Resolve once, cache it, and log it
/// so the storage location is always visible in the debug log.
static CONFIG_PATH: OnceLock<String> = OnceLock::new();

pub fn get_config_path(app: &tauri::AppHandle) -> String {
    if let Some(path) = CONFIG_PATH.get() {
        return path.clone();
    }
    match app.path().app_config_dir() {
        Ok(dir) => {
            let path = dir.to_string_lossy().to_string();
            if path.is_empty() {
                crate::log::persist_log(
                    "error",
                    "app_config_dir resolved to an empty path; storage is unavailable",
                );
                return path;
            }
            let _ = CONFIG_PATH.set(path.clone());
            crate::log::persist_log("info", &format!("Config directory: {path}"));
            path
        }
        Err(error) => {
            crate::log::persist_log(
                "error",
                &format!("app_config_dir failed, storage is unavailable: {error}"),
            );
            String::new()
        }
    }
}

pub fn emit_log(app: &tauri::AppHandle, message: String) {
    crate::log::persist_log(crate::log::infer_level(&message), &message);
    let _ = app.emit("scan-log", message);
}

/// Log for developers only (persisted log file) without showing it to the
/// user in the scan activity feed. Use for internal/technical messages.
pub fn debug_log(message: String) {
    crate::log::persist_log(crate::log::infer_level(&message), &message);
}

/// Current UNIX time in milliseconds since the epoch.
pub fn unix_now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
