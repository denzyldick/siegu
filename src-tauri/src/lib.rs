pub use common::{emit_log, get_config_path};

mod commands;
pub mod common;
mod file;
mod log;
mod mdns_plugin;
mod ml;
mod notify;
mod permission_plugin;
mod startup;
mod tauri_sync_event;
#[cfg(test)]
mod test;
#[cfg(test)]
pub mod test_helpers;
mod transport;
mod wallpaper_plugin;

pub use siegu_core::database;

use std::sync::Arc;
use tauri::Emitter;
use tauri::Manager;

struct WebRtcState {
    active_session: std::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    sync_tx:
        Arc<tokio::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<transport::SyncMessage>>>>,
    connected: Arc<std::sync::atomic::AtomicBool>,
    lan_server: std::sync::Mutex<Option<siegu_core::lan_server::LanServer>>,
    /// Abort handle for the running share's expiry timer (timed mode). Cleared
    /// when the share stops or the timer fires.
    share_expiry: std::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    /// One-time-share flag shared with the transport event; set true for a
    /// one-time view so the host closes the share when its guest leaves.
    one_time_share: Arc<std::sync::atomic::AtomicBool>,
    /// In-flight outbound RPC requests awaiting a peer `CommandResponse`.
    rpc_pending: crate::tauri_sync_event::RpcPending,
    /// Monotonic id counter for outbound RPC requests.
    rpc_next_id: std::sync::atomic::AtomicU64,
}

struct ScanState {
    guard: Arc<siegu_core::ScanGuard>,
}

struct MdnsState {
    daemon: std::sync::Mutex<Option<siegu_core::mdns::DaemonHandle>>,
}

struct ShutdownState {
    coordinator: siegu_core::shutdown::ShutdownCoordinator,
}

impl Default for ShutdownState {
    fn default() -> Self {
        Self {
            coordinator: siegu_core::shutdown::ShutdownCoordinator::new(),
        }
    }
}

#[cfg(desktop)]
use tauri::{};

/// Best-effort config dir resolution for the panic hook (no AppHandle available there).
pub(crate) fn config_dir_fallback() -> Option<std::path::PathBuf> {
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(std::path::PathBuf::from(x));
    }
    let home = std::env::var_os("HOME")?;
    #[cfg(target_os = "macos")]
    let base = std::path::PathBuf::from(&home).join("Library/Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = std::path::PathBuf::from(&home).join(".config");
    Some(base)
}

const OPEN_WITH_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic", "heif", "avif", "mp4", "webm",
    "mov", "avi", "mkv", "m4v",
];

/// Find a media file passed on the command line when the OS opens the app
/// "with" a file (double-click, "Open with… Siegu", etc.).
fn extract_opened_file(args: Vec<String>) -> Option<String> {
    for arg in args {
        let path = std::path::Path::new(&arg);
        if !path.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str());
        if let Some(ext) = ext {
            let ext = ext.to_ascii_lowercase();
            if OPEN_WITH_EXTENSIONS.contains(&ext.as_str()) {
                return Some(arg);
            }
        }
    }
    None
}

fn notify_opened_file(app: &tauri::AppHandle, path: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit("file-opened", path);
    }
    crate::common::debug_log(format!("Opened file: {path}"));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    crate::log::init_tracing();

    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}", info);
        crate::log::persist_log("error", &msg);
        if std::env::var("RUST_BACKTRACE")
            .map(|v| v != "0")
            .unwrap_or(false)
        {
            eprintln!("[siegu] {}", std::backtrace::Backtrace::force_capture());
        }
    }));

    let builder = tauri::Builder::default();

    // Desktop ships Chromium (CEF); mobile keeps the system webview (wry).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.runtime({
        let cef = tauri_runtime_cef::Cef::default()
            // A photo manager has no use for spellcheck squiggles in search fields.
            .profile_preference("spellcheck.enabled", false)
            // Disable CEF sandbox: required in containerized/dev environments
            // where unprivileged user namespaces or setuid sandbox are unavailable.
            .command_line_arg("no-sandbox", None::<String>);
        // TEMP(verification): opt-in CDP endpoint for driving the native window.
        match std::env::var("SIEGU_CEF_DEBUG_PORT")
            .ok()
            .and_then(|port| port.parse::<u16>().ok())
        {
            Some(port) => cef.remote_debugging(tauri_runtime_cef::RemoteDebugging::Port {
                port,
                allowed_origins: Vec::new(),
            }),
            None => cef,
        }
    });
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let builder = builder.runtime(tauri_runtime_wry::Wry::default());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.set_focus();
            if let Some(path) = extract_opened_file(args) {
                notify_opened_file(app, &path);
            }
        }
    }));

    #[allow(clippy::expect_used)] // Fatal: a Tauri app that fails to launch cannot function
    let result = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(wallpaper_plugin::init())
        .plugin(mdns_plugin::init())
        .plugin(permission_plugin::init())
        .setup(|app| {
            crate::log::set_app_handle(app.handle().clone());
            if let Err(e) = ffmpeg_next::init() {
                crate::common::debug_log(format!(
                    "WARNING: ffmpeg init failed (thumbnails for videos disabled): {e}"
                ));
            }

            #[cfg(desktop)]
            {
                crate::common::debug_log("App is setting up background tasks...".to_string());
            }
            startup::spawn_background_notification(app.handle());
            startup::spawn_startup_temp_cleanup(app.handle());

            let config_path = get_config_path(app.handle());

            // Storage probe: open the library database once at startup and
            // log where it lives and whether it opened. If storage is ever
            // broken (the Android "started fresh" bug), the debug log now
            // says so instead of the app silently behaving like a new
            // install, and is_initialized surfaces the error in the UI.
            if config_path.is_empty() {
                crate::common::debug_log(
                    "Storage unavailable: config directory could not be resolved.".to_string(),
                );
            } else {
                let probe_path = config_path.clone();
                std::thread::spawn(move || {
                    let db_file = std::path::Path::new(&probe_path).join("siegu.db");
                    let size = std::fs::metadata(&db_file).map(|m| m.len()).unwrap_or(0);
                    match siegu_core::database::Database::open(&probe_path) {
                        Ok(db) => crate::common::debug_log(format!(
                            "Storage OK: {} ({} bytes, {} folders, onboarding {})",
                            db_file.display(),
                            size,
                            db.list_directories().len(),
                            db.is_onboarding_complete()
                        )),
                        Err(error) => crate::common::debug_log(format!(
                            "Storage FAILED to open {}: {error}",
                            db_file.display()
                        )),
                    }
                });
            }

            // Start the built-in TURN relay when enabled (settings). It
            // publishes SIEGU_TURN_* so the host advertises the relay to
            // guests and the served guest page picks it up.
            {
                let config_path = config_path.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = siegu_core::turn_embedded::ensure_started(&config_path).await {
                        crate::common::debug_log(format!("embedded TURN relay start failed: {e}"));
                    }
                });
            }

            let sync_tx = Arc::new(tokio::sync::Mutex::new(None));
            let ml_context = ml::start_background_worker(
                app.handle(),
                config_path.clone(),
                Arc::clone(&sync_tx),
            );
            app.manage(ml_context);

            let connected = Arc::new(std::sync::atomic::AtomicBool::new(false));

            match transport::MediaServerState::start(&config_path) {
                Ok(state) => {
                    let _ = app.manage(state);
                }
                Err(error) => tracing::error!("media server did not start: {error}"),
            }

            app.manage(WebRtcState {
                active_session: std::sync::Mutex::new(None),
                sync_tx,
                connected: Arc::clone(&connected),
                lan_server: std::sync::Mutex::new(None),
                share_expiry: std::sync::Mutex::new(None),
                one_time_share: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                rpc_pending: Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
                rpc_next_id: std::sync::atomic::AtomicU64::new(1),
            });

            app.manage(notify::FocusState::default());
            notify::spawn_backup_stall_monitor(app.handle(), connected);

            app.manage(ScanState {
                guard: Arc::new(siegu_core::ScanGuard::new()),
            });

            app.manage(file::WatcherState::default());

            app.manage(MdnsState {
                daemon: std::sync::Mutex::new(None),
            });

            app.manage(ShutdownState::default());

            if let Some(path) = extract_opened_file(std::env::args().collect()) {
                notify_opened_file(app.handle(), &path);
            }

            startup::spawn_interval_rescan(app.handle());
            startup::spawn_periodic_temp_cleanup(app.handle());
            startup::spawn_file_watcher(app.handle());
            startup::spawn_background_thumbnail_warmup(app.handle());

            Ok(())
        })
        .on_window_event(|window, event| match event {
            #[cfg(desktop)]
            tauri::WindowEvent::Focused(focused) => {
                if let Some(state) = window.try_state::<notify::FocusState>() {
                    state
                        .0
                        .store(*focused, std::sync::atomic::Ordering::Relaxed);
                }
            }
            #[cfg(desktop)]
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if let Err(e) = window.hide() {
                    tracing::error!("failed to hide window on close requested: {e}");
                }
                api.prevent_close();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            // Scan
            commands::scan::scan_files,
            // Models
            commands::models::check_models,
            commands::models::download_models,
            commands::models::get_model_capabilities,
            // Photos
            commands::photos::list_files,
            commands::photos::remote_list_files,
            commands::photos::toggle_favorite,
            commands::photos::set_favorites,
            commands::photos::get_photo_by_id,
            commands::photos::get_photo_ocr,
            commands::photos::get_photo_transcript,
            commands::photos::get_model_timings,
            commands::photos::get_model_timing_averages,
            commands::photos::get_photo_encoded_batch,
            commands::photos::get_photos_by_ids,
            commands::photos::get_heatmap_data,
            commands::photos::trash_photo,
            commands::photos::restore_photo,
            commands::photos::empty_trash,
            commands::photos::count_trash,
            commands::photos::list_trash,
            // Duplicates
            commands::duplicates::start_duplicate_scan,
            commands::duplicates::find_duplicates,
            commands::duplicates::duplicate_stats,
            commands::duplicates::trash_duplicate_members,
            // Albums
            commands::albums::create_album,
            commands::albums::create_smart_album,
            commands::albums::update_smart_album_rule,
            commands::albums::get_album_sections,
            commands::albums::rename_album,
            commands::albums::delete_album,
            commands::albums::clear_dismissed_trips,
            commands::albums::sync_trips,
            commands::albums::list_albums,
            commands::albums::get_album,
            commands::albums::add_album_items,
            commands::albums::remove_album_items,
            commands::albums::reorder_album,
            commands::albums::get_album_contents,
            commands::albums::get_clip_categories,
            // Directories
            commands::directories::add_directory,
            commands::directories::list_directories,
            commands::directories::remove_directory,
            commands::directories::remove_directory_full,
            commands::directories::is_initialized,
            commands::directories::mark_onboarding_complete,
            // People
            commands::people::get_people,
            commands::people::get_unnamed_faces,
            commands::people::count_unnamed_faces,
            commands::people::assign_name_to_face,
            commands::people::get_person_photos,
            commands::people::get_person_faces,
            commands::people::get_person_cooccurrences,
            commands::people::get_faces_for_photo,
            commands::people::suggest_names_for_unnamed_faces,
            commands::people::apply_name_suggestions,
            commands::people::delete_face,
            commands::people::get_top_tags,
            commands::people::merge_people,
            commands::people::rename_person,
            commands::people::start_person_share,
            commands::people::stop_person_share,
            commands::people::list_person_shares,
            commands::people::list_person_share_photos,
            // Config
            commands::config::save_config,
            commands::config::get_config,
            commands::config::get_os,
            commands::config::get_system_dark_mode,
            commands::signalling::ping_signaling,
            commands::license::verify_pro_email,
            commands::license::send_pro_verification,
            // Sync
            commands::sync::start_webrtc_session,
            commands::sync::start_lan_host,
            commands::sync::stop_webrtc_session,
            commands::sync::discover_lan_devices,
            commands::sync::join_network,
            commands::sync::remove_device,
            commands::sync::rename_device,
            commands::sync::list_devices,
            commands::sync::request_start_sync,
            commands::sync::enter_view_only,
            commands::sync::fetch_original,
            commands::sync::storage_usage,
            commands::sync::initialize_sync_folder,
            commands::sync::get_media_server_port,
            commands::sync::generate_pairing_codes,
            commands::sync::hash_pairing_code,
            commands::sync::start_album_share,
            commands::sync::stop_album_share,
            commands::sync::auto_reconnect,
            commands::sync::clear_saved_session,
            commands::sync::list_peer_devices,
            // Indexing
            commands::indexing::get_indexing_status,
            commands::indexing::get_unindexed_count,
            commands::indexing::get_max_photo_rowid,
            commands::indexing::index_faces,
            commands::indexing::analyze_photo,
            commands::indexing::analyze_photo_model,
            commands::indexing::analyze_model,
            commands::indexing::abort_indexing,
            commands::indexing::pause_indexing,
            commands::indexing::resume_indexing,
            commands::indexing::unload_models,
            commands::indexing::reload_models,
            commands::indexing::get_models_loaded,
            // Geocode
            commands::geocode::list_objects,
            commands::search::search_facets,
            commands::search::find_stories,
            commands::search::day_counts,
            commands::logging::resolve_photo_locations,
            commands::logging::get_location_names,
            // Wallpaper
            commands::wallpaper::set_wallpaper,
            // Logging
            commands::logging::get_logs,
            commands::logging::clear_logs,
            commands::logging::get_last_scan_time,
            commands::logging::cleanup_database,
            // File
            file::read_file_base64,
        ])
        .run(tauri::generate_context!());
    // Graceful shutdown: `run` returns only after the app really quits
    // (the window close is a hide-to-tray). Flush the WAL into the main
    // database and refresh query-planner statistics before we exit, so a
    // multi-GB WAL never survives a clean quit — that steals space on
    // tight filesystems and leaves a large replay for next boot.
    checkpoint_on_exit();
    result.expect("fatal: error while running the tauri application");
}

/// Flush the WAL into the main database and run `PRAGMA optimize` via a fresh
/// short-lived connection, mirroring the app's normal pattern. Best-effort by
/// design: shutdown should never be blocked by a slow flush.
fn checkpoint_on_exit() {
    let Some(dir) = crate::log::app_config_dir() else {
        return;
    };
    let db_path = dir.join("siegu.db");
    if !db_path.exists() {
        return;
    }
    if let Ok(flushed) = checkpoint_db(&db_path) {
        tracing::debug!("checkpointed db on exit frames={flushed}");
    }
}

/// `PRAGMA wal_checkpoint(TRUNCATE)` then `PRAGMA optimize`. Returns the number
/// of WAL frames checkpointed (0 when there was nothing to flush).
fn checkpoint_db(db_path: &std::path::Path) -> rusqlite::Result<usize> {
    let conn = rusqlite::Connection::open(db_path)?;
    let flushed: usize = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
        row.get::<_, i64>(2).map(|v| v as usize)
    })?;
    let _ = conn.execute_batch("PRAGMA optimize;");
    conn.close().ok();
    Ok(flushed)
}

#[cfg(test)]
mod tests {
    use super::checkpoint_db;

    #[test]
    fn checkpoint_db_truncates_the_wal() {
        let dir = std::env::temp_dir().join(format!("siegu_ckpt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("siegu.db");
        // Keep the writer open so nothing checkpoints the WAL behind our back
        // (closing the last connection auto-checkpoints on close).
        let mut writer = rusqlite::Connection::open(&path).unwrap();
        writer
            .execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
            .unwrap();
        writer
            .execute_batch("CREATE TABLE probe (x INTEGER);")
            .unwrap();
        let tx = writer.transaction().unwrap();
        for i in 0..200_000i64 {
            tx.execute("INSERT INTO probe VALUES (?1)", [i]).unwrap();
        }
        tx.commit().unwrap();
        let wal = std::path::PathBuf::from(format!("{}-wal", path.display()));
        let wal_before = wal.metadata().map(|m| m.len()).unwrap_or(0);
        assert!(wal_before > 0, "expected a non-empty WAL before checkpoint");
        let _flushed = checkpoint_db(&path).unwrap();
        let wal_after = wal.metadata().map(|m| m.len()).unwrap_or(0);
        assert_eq!(
            wal_after, 0,
            "TRUNCATE checkpoint must leave an empty WAL ({wal_before} -> {wal_after})"
        );
        // The durable guarantee at exit: all committed rows survived.
        let check = rusqlite::Connection::open(&path).unwrap();
        let count: i64 = check
            .query_row("SELECT COUNT(*) FROM probe", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 200_000);
        drop(writer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
