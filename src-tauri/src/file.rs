use crate::common::{emit_log, get_config_path};
use base64::{engine::general_purpose, Engine as _};

use siegu_runtime::{MediaWatcher, WatchSink};
use tauri::Manager as _;

use std::path::Path;
use std::sync::{Arc, Mutex};

/// Keeps the runtime watcher alive for the lifetime of the app. The notify
/// backend unwatches everything when the last handle is dropped.
#[derive(Default)]
pub struct WatcherState(pub Mutex<Option<Arc<MediaWatcher>>>);

/// Bridges runtime watch events back to Tauri. The runtime owns event
/// classification, debounce and folder bookkeeping; this adapter only performs
/// the two platform side effects.
struct AppWatchSink {
    app: tauri::AppHandle,
}

impl WatchSink for AppWatchSink {
    fn notify(&self, message: &str) {
        crate::notify::notify_routine(&self.app, message.to_string());
    }

    fn trigger_scan(&self) {
        crate::commands::scan::scan_files(self.app.clone());
    }
}

/// Start watching every configured media folder with the runtime's 60-second
/// debounce. This is a thin adapter; all watch logic lives in `siegu-runtime`.
pub fn start_watcher(app: &tauri::AppHandle) {
    let config_path = get_config_path(app);
    if config_path.is_empty() {
        crate::common::debug_log("Cannot start file watcher: config path is empty".to_string());
        return;
    }
    let watcher = match MediaWatcher::with_defaults(
        Path::new(&config_path),
        AppWatchSink { app: app.clone() },
    ) {
        Ok(watcher) => Arc::new(watcher),
        Err(error) => {
            crate::common::debug_log(format!("Could not start file watcher: {error}"));
            return;
        }
    };
    if let Some(state) = app.try_state::<WatcherState>() {
        *state.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(watcher);
    }
}

/// Call after a media folder is added or removed so OS watches follow the
/// library's current folder list instead of only the startup snapshot.
pub fn refresh_watcher(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<WatcherState>() else {
        return;
    };
    let guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    let Some(watcher) = guard.as_ref() else {
        return;
    };
    if let Err(error) = watcher.refresh_folders() {
        crate::common::debug_log(format!("Could not refresh file watcher: {error}"));
    }
}

#[tauri::command]
pub async fn read_file_base64(app: tauri::AppHandle, path: String) -> String {
    read_file_base64_inner(&app, path)
}

/// Decide whether a canonicalized path may be read. `canonical` is the output
/// of `std::fs::canonicalize`; an empty value means resolution FAILED, which
/// must be denied (we cannot trust a path we could not resolve). Otherwise the
/// path is allowed only when it lives under one of the allowed directories.
/// `Path::starts_with` enforces component-boundary matching, so `/home/user`
/// does not accidentally match `/home/user2`.
fn path_is_allowed(canonical: &Path, allowed: &[&str]) -> bool {
    if canonical.as_os_str().is_empty() {
        return false;
    }
    allowed
        .iter()
        .any(|dir| !dir.is_empty() && canonical.starts_with(dir))
}

fn read_file_base64_inner(app: &tauri::AppHandle, path: String) -> String {
    let canonical = std::fs::canonicalize(&path);
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    let config = std::env::var("XDG_CONFIG_HOME")
        .or_else(|_| std::env::var("APPDATA"))
        .unwrap_or_default();
    let temp = std::env::temp_dir();
    let allowed = [home.as_str(), config.as_str(), temp.to_str().unwrap_or("")];
    // On canonicalize failure, `canonicalize` returns Err and `path_is_allowed`
    // denies (unlike the previous `unwrap_or_default()` which yielded an empty
    // path that the allowlist then treated as "anywhere allowed"). Symlinks are
    // resolved here too, so a link inside an allowed dir pointing outside is
    // rejected.
    let is_allowed = match &canonical {
        Ok(p) => path_is_allowed(p, &allowed),
        Err(_) => false,
    };
    if !is_allowed {
        crate::common::debug_log(format!(
            "Access denied: {path} is outside allowed directories"
        ));
        return String::new();
    }
    match std::fs::read(&path) {
        Ok(bytes) => {
            crate::common::debug_log(format!(
                "Reading original file: {} ({} bytes)",
                path,
                bytes.len()
            ));
            let encoded = general_purpose::STANDARD.encode(bytes);
            let ext = Path::new(&path)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "heic" | "heif" => "image/heic",
                "mp4" => "video/mp4",
                "webm" => "video/webm",
                "mov" => "video/quicktime",
                "avi" => "video/x-msvideo",
                "mkv" => "video/x-matroska",
                _ => "image/jpeg",
            };
            format!("data:{mime};base64,{encoded}")
        }
        Err(e) => {
            emit_log(app, format!("Couldn't read file {path}: {e}"));
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn allowlist_denies_a_path_that_failed_to_canonicalize() {
        // Regression: `canonicalize(...).unwrap_or_default()` produced an empty
        // path, and the old allowlist treated empty as "allow anywhere". An
        // unresolved path must be denied.
        let empty = Path::new("");
        let allowed = ["/home/denzyl", "/tmp"];
        assert!(!super::path_is_allowed(empty, &allowed));
    }

    #[test]
    fn allowlist_permits_paths_under_an_allowed_dir() {
        let allowed = ["/home/denzyl", "/tmp"];
        assert!(super::path_is_allowed(
            Path::new("/home/denzyl/photos/a.jpg"),
            &allowed
        ));
        assert!(super::path_is_allowed(
            Path::new("/tmp/cache.bin"),
            &allowed
        ));
    }

    #[test]
    fn allowlist_rejects_paths_outside_allowed_dirs() {
        let allowed = ["/home/denzyl", "/tmp"];
        assert!(!super::path_is_allowed(Path::new("/etc/passwd"), &allowed));
        assert!(!super::path_is_allowed(Path::new("/usr/bin/sh"), &allowed));
    }

    #[test]
    fn allowlist_uses_component_boundary_not_string_prefix() {
        // /home/denzyl2 must NOT be treated as inside /home/denzyl.
        let allowed = ["/home/denzyl"];
        assert!(!super::path_is_allowed(
            Path::new("/home/denzyl2/secret"),
            &allowed
        ));
    }
}
