use crate::common::{emit_log, get_config_path};
use base64::{engine::general_purpose, Engine as _};

use notify::event::{CreateKind, ModifyKind};
use notify::{EventKind, RecursiveMode, Watcher};

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Watcher-triggered rescans wait at least this long after the previous one so
/// bulk imports (thousands of files landing over minutes) don't restart a full
/// walk after every 10-second lull.
const WATCHER_RESCAN_MIN_INTERVAL_MS: u64 = 60_000;

fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Timestamp (unix ms) of the last watcher-initiated rescan.
static LAST_WATCHER_SCAN_MS: AtomicU64 = AtomicU64::new(0);

pub async fn start_watcher(app: tauri::AppHandle) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let app_clone = app.clone();

    let mut watcher = match notify::recommended_watcher(move |res| {
        if let Ok(event) = res {
            let _ = tx.send(event);
        }
    }) {
        Ok(w) => w,
        Err(_) => return,
    };

    let config_path = get_config_path(&app);
    if !config_path.is_empty() {
        let database = crate::database::Database::new(&config_path);
        let folders = database.list_directories();
        for folder in folders {
            if Path::new(&folder).exists() {
                let _ = watcher.watch(Path::new(&folder), RecursiveMode::Recursive);
            }
        }
    }

    tokio::spawn(async move {
        // Keep watcher alive in this task
        let _watcher = watcher;

        while let Some(event) = rx.recv().await {
            match event.kind {
                EventKind::Create(CreateKind::File)
                | EventKind::Modify(ModifyKind::Name(_))
                | EventKind::Modify(ModifyKind::Data(_)) => {
                    let needs_scan = event
                        .paths
                        .iter()
                        .any(|p| siegu_core::scanner::is_media_file(p));
                    if needs_scan {
                        let now_ms = unix_now_ms();
                        let last = LAST_WATCHER_SCAN_MS.load(Ordering::Relaxed);
                        if now_ms.saturating_sub(last) < WATCHER_RESCAN_MIN_INTERVAL_MS {
                            continue;
                        }
                        if LAST_WATCHER_SCAN_MS
                            .compare_exchange(last, now_ms, Ordering::SeqCst, Ordering::Relaxed)
                            .is_err()
                        {
                            continue;
                        }

                        crate::notify::notify_routine(
                            &app_clone,
                            "New media detected, scanning...".to_string(),
                        );

                        crate::commands::scan::scan_files(app_clone.clone());
                    }
                }
                _ => {}
            }
        }
    });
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
