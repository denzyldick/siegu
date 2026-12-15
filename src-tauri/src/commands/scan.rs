//! Thin Tauri adapter around `siegu_runtime::scan_library`.
//!
//! All discovery, batching, thumbnail, pruning and trip-sync logic lives in
//! `siegu-runtime`. This module only builds the request, forwards typed scan
//! events to the legacy Vue event names, and queues the ML `ProcessAll` job
//! once analysis is actually needed.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use siegu_runtime::{scan_library, ScanEvent, ScanEventSink, ScanRequest, Services};
use tauri::Emitter;
use tauri::Manager;

use crate::common::{debug_log, emit_log, get_config_path};
use crate::ml;

/// Translates runtime scan events into the exact events the Vue client listens
/// for. Nothing else in this crate builds `scan-progress` payloads any more.
struct TauriScanSink {
    app: tauri::AppHandle,
}

impl ScanEventSink for TauriScanSink {
    fn emit(&self, event: ScanEvent) {
        match &event {
            ScanEvent::Notification { critical, message } => {
                if *critical {
                    crate::notify::notify_critical(&self.app, message.clone());
                } else {
                    crate::notify::notify_routine(&self.app, message.clone());
                }
                return;
            }
            ScanEvent::Log { message } => {
                emit_log(&self.app, message.clone());
                return;
            }
            _ => {}
        }

        for (name, payload) in event.tauri_events() {
            let _ = self.app.emit(name, payload);
        }
    }
}

/// Surface a scan failure in the UI (scan store error state + banner), not
/// just the log feed. A silent failure looks exactly like an empty library.
fn emit_scan_error(app: &tauri::AppHandle, message: &str) {
    emit_log(app, message.to_string());
    let _ = app.emit(
        "scan-progress",
        serde_json::json!({ "status": "error", "message": message }),
    );
}

#[tauri::command]
pub fn scan_files(app: tauri::AppHandle) {
    // Preflight lives in the runtime; the adapter still needs the config path
    // and the shared ML flags before it can build a request.
    let path = get_config_path(&app);
    if path.is_empty() {
        crate::common::debug_log("Error: Config path is empty, cannot scan.".to_string());
        emit_scan_error(
            &app,
            "Couldn't start the scan: Siegu's storage location could not be found.",
        );
        return;
    }

    let folders = match Services::with_config_dir(&path).storage().folders() {
        Ok(folders) => folders,
        Err(error) => {
            debug_log(format!("scan folders: {error}"));
            emit_scan_error(
                &app,
                &format!("Couldn't start the scan: your library could not be opened ({error})."),
            );
            return;
        }
    };
    debug_log(format!(
        "Found {} folders to scan in database.",
        folders.len()
    ));

    let state = app.state::<ml::MlContext>();
    state.abort.store(false, Ordering::SeqCst);

    let guard = Arc::clone(&app.state::<crate::ScanState>().guard);
    let request = ScanRequest::new(path, folders, guard)
        .with_abort(Arc::clone(&state.abort))
        .with_paused(Arc::clone(&state.paused));
    let sink = TauriScanSink { app: app.clone() };
    let ml_tx = state.tx.clone();

    std::thread::spawn(move || {
        let summary = match scan_library(request, &sink) {
            Ok(summary) => summary,
            Err(error) => {
                emit_scan_error(&app, &format!("Scan failed: {error}"));
                return;
            }
        };
        if summary.should_analyze() {
            let _ = ml_tx.blocking_send(ml::Job::ProcessAll);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_adapter_forwards_runtime_events_to_the_vue_payloads() {
        // The JSON contract itself is owned by `siegu_runtime::ScanEvent`; this
        // assertion keeps the adapter honest if that helper is ever changed.
        assert_eq!(
            ScanEvent::DiscoveryCount {
                directory: "/photos".to_string(),
                found: 7,
            }
            .tauri_events(),
            vec![(
                "scan-progress",
                serde_json::json!({
                    "status": "discovering",
                    "files_found": 7,
                    "current_directory": "/photos"
                }),
            )]
        );
        assert_eq!(
            ScanEvent::PhotosRefreshed.tauri_events(),
            vec![("photos-refreshed", serde_json::Value::Null)]
        );
    }
}
