//! UI-agnostic library scan orchestration.
//!
//! This module owns the walk → extract → batch → persist pipeline that used to
//! live in `src-tauri/src/commands/scan.rs` and, in a smaller form, in the GPUI
//! desktop client. Adapters receive typed [`ScanEvent`]s and map them to their
//! native event system. [`ScanEvent::tauri_events`] produces the exact event
//! names and JSON payloads the legacy Vue client expects, so moving the loop
//! here does not change a single wire-format byte.
//!
//! Call [`scan_library`] on a background thread or task: it is deliberately
//! synchronous so there is exactly one code path for discovery, persistence,
//! pruning and trip syncing in every client.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use siegu_core::scanner::{extract_photo_metadata, is_media_file, photo_from_metadata, ScanGuard};
use siegu_core::thumbnail;
use siegu_core::Database;

use crate::error::{RuntimeError, RuntimeResult};

/// Paths are extracted in bounded chunks so peak memory stays flat while a
/// very large library is walked. Mirrors the legacy `file::SCAN_CHUNK_SIZE`.
const SCAN_CHUNK_SIZE: usize = 2048;
/// Rows are committed in batches so newly discovered photos reach the library
/// before the whole walk finishes. Mirrors the legacy batch writer's 500 rows.
const DB_BATCH_SIZE: usize = 500;
/// HEIC decode is CPU- and memory-heavy; keep it bounded like the legacy
/// semaphore permitted two decodes at once.
const THUMBNAIL_THREADS: usize = 2;
/// Progress events are throttled to one per 200 ms per folder.
const DISCOVERY_EMIT_INTERVAL_MS: u64 = 200;
const PAUSE_POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Typed progress and side effects emitted during a scan.
///
/// The variants mirror the legacy `scan-progress` payloads one-for-one. UIs
/// that do not speak Tauri events can match on these directly instead of
/// parsing JSON.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ScanEvent {
    /// A memory preflight refused to start the scan.
    MemoryBlocked { message: String },
    /// The scan is waiting for the host to unpause.
    Paused {
        progress: u32,
        current: usize,
        total: usize,
    },
    /// A configured folder is being walked.
    Discovering {
        progress: u32,
        current: usize,
        total: usize,
        directory: String,
    },
    /// Throttled within-folder counter, matching `file::emit_discovery_progress`.
    DiscoveryCount { directory: String, found: usize },
    /// Discovery is done and AI analysis is about to start.
    Indexing { message: String },
    /// The whole scan finished with no analysis backlog.
    Complete { message: String },
    /// Committed rows changed; the grid should reload page one.
    PhotosRefreshed,
    /// The scan could not run (no folders, unreadable folders, storage
    /// failure). Must be visible in the UI: a scan that fails silently looks
    /// exactly like an empty library.
    Failed { message: String },
    /// Desktop notification. `critical` maps to `notify_critical` in Tauri.
    Notification { critical: bool, message: String },
    /// Human-readable log line for the host application.
    Log { message: String },
}

impl ScanEvent {
    /// Exact Tauri events for this progress step. Most variants emit one
    /// `scan-progress` payload; memory blocking also emits the dedicated
    /// `scan-memory-blocked` event, exactly as the legacy command did.
    pub fn tauri_events(&self) -> Vec<(&'static str, serde_json::Value)> {
        match self {
            Self::MemoryBlocked { message } => vec![
                (
                    "scan-progress",
                    serde_json::json!({ "status": "blocked", "message": message }),
                ),
                (
                    "scan-memory-blocked",
                    serde_json::json!({ "message": message }),
                ),
            ],
            Self::Paused {
                progress,
                current,
                total,
            } => vec![(
                "scan-progress",
                serde_json::json!({
                    "status": "paused",
                    "progress": progress,
                    "current": current,
                    "total": total,
                }),
            )],
            Self::Discovering {
                progress,
                current,
                total,
                directory,
            } => vec![(
                "scan-progress",
                serde_json::json!({
                    "status": "discovering",
                    "progress": progress,
                    "current": current,
                    "total": total,
                    "current_directory": directory,
                }),
            )],
            Self::DiscoveryCount { directory, found } => vec![(
                "scan-progress",
                serde_json::json!({
                    "status": "discovering",
                    "files_found": found,
                    "current_directory": directory,
                }),
            )],
            Self::Indexing { message } => vec![(
                "scan-progress",
                serde_json::json!({
                    "status": "indexing",
                    "progress": 100,
                    "message": message,
                }),
            )],
            Self::Complete { message } => vec![(
                "scan-progress",
                serde_json::json!({
                    "status": "complete",
                    "progress": 100,
                    "message": message,
                }),
            )],
            Self::PhotosRefreshed => vec![("photos-refreshed", serde_json::Value::Null)],
            Self::Failed { message } => vec![(
                "scan-progress",
                serde_json::json!({ "status": "error", "message": message }),
            )],
            // Notifications and logs are handled natively by each adapter.
            Self::Notification { .. } | Self::Log { .. } => Vec::new(),
        }
    }
}

/// Receives progress from [`scan_library`]. Implement this in a UI shell to
/// forward events to its native channel (Tauri events, GPUI messages, ...).
pub trait ScanEventSink: Send + Sync {
    fn emit(&self, event: ScanEvent);
}

/// Convenience sink used by adapters that already have a typed sender.
impl<F> ScanEventSink for F
where
    F: Fn(ScanEvent) + Send + Sync,
{
    fn emit(&self, event: ScanEvent) {
        self(event);
    }
}

/// In-memory sink for tests and for callers that only need the summary.
#[derive(Default)]
pub struct CollectingScanSink {
    events: std::sync::Mutex<Vec<ScanEvent>>,
}

impl CollectingScanSink {
    pub fn events(&self) -> Vec<ScanEvent> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl ScanEventSink for CollectingScanSink {
    fn emit(&self, event: ScanEvent) {
        if let Ok(mut events) = self.events.lock() {
            events.push(event);
        }
    }
}

/// Inputs to a library scan. Flags are shared with the host so a scan can be
/// paused or aborted without reaching into UI state from this crate.
pub struct ScanRequest {
    pub config_path: PathBuf,
    pub folders: Vec<String>,
    /// Shared guard so only one scan walks the library at a time.
    pub guard: Arc<ScanGuard>,
    pub abort: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    /// Test-only escape hatch: unit tests exercise scan orchestration on hosts
    /// that may be under real memory pressure (e.g. while another library job
    /// is running). Production callers keep the guard enabled.
    pub skip_headroom_guard: bool,
}

impl ScanRequest {
    pub fn new(
        config_path: impl Into<PathBuf>,
        folders: Vec<String>,
        guard: Arc<ScanGuard>,
    ) -> Self {
        Self {
            config_path: config_path.into(),
            folders,
            guard,
            abort: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            skip_headroom_guard: false,
        }
    }

    pub fn with_abort(mut self, flag: Arc<AtomicBool>) -> Self {
        self.abort = flag;
        self
    }

    pub fn with_paused(mut self, flag: Arc<AtomicBool>) -> Self {
        self.paused = flag;
        self
    }

    /// Bypass the host-memory guard. Intended for deterministic unit tests only.
    #[cfg(test)]
    pub fn with_skip_headroom_guard(mut self) -> Self {
        self.skip_headroom_guard = true;
        self
    }
}

/// What the scan actually did. Adapters can use this for final UI messages
/// and for deciding whether to kick off analysis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub folders_scanned: usize,
    /// Configured folders that could not be read at all (missing, or the OS
    /// denied access, e.g. Android scoped storage without permission).
    pub folders_failed: usize,
    pub discovered: usize,
    pub stored: usize,
    pub pruned: usize,
    pub thumbnails: usize,
    pub trips: usize,
    /// Photos still awaiting analysis once discovery finished.
    pub pending_analysis: usize,
    /// True when at least one AI model is enabled in settings.
    pub any_model_enabled: bool,
}

impl ScanSummary {
    /// Whether the host should now queue an ML `ProcessAll` job.
    pub fn should_analyze(&self) -> bool {
        self.any_model_enabled && self.pending_analysis > 0
    }
}

fn config_path_str(path: &Path) -> RuntimeResult<&str> {
    path.to_str()
        .ok_or_else(|| RuntimeError::InvalidConfigPath(path.display().to_string()))
}

fn now_secs() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn emit_discovery_progress(
    sink: &dyn ScanEventSink,
    last_emit_ms: &AtomicU64,
    directory: &str,
    found: usize,
    force: bool,
) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let last = last_emit_ms.load(Ordering::Relaxed);
    if force
        || now.saturating_sub(last) >= DISCOVERY_EMIT_INTERVAL_MS
            && last_emit_ms
                .compare_exchange(last, now, Ordering::SeqCst, Ordering::Relaxed)
                .is_ok()
    {
        sink.emit(ScanEvent::DiscoveryCount {
            directory: directory.to_string(),
            found,
        });
    }
}

fn flush_batch(
    db: &mut Database,
    batch: &mut Vec<siegu_core::Photo>,
    summary: &mut ScanSummary,
    sink: &dyn ScanEventSink,
) {
    if batch.is_empty() {
        return;
    }
    match db.store_photo_batch(batch) {
        Ok(()) => summary.stored += batch.len(),
        Err(e) => sink.emit(ScanEvent::Log {
            message: format!("Couldn't save some photos: {e}"),
        }),
    }
    batch.clear();
}

/// Generate HEIC thumbnails for the batch, bounded to two decodes at a time.
/// Returns the number of thumbnails actually written.
fn generate_thumbnails(config_path: &Path, photos: &[siegu_core::Photo]) -> usize {
    if photos.is_empty() {
        return 0;
    }
    let path = match config_path_str(config_path) {
        Ok(path) => path.to_string(),
        Err(_) => return 0,
    };
    let pool = match rayon::ThreadPoolBuilder::new()
        .num_threads(THUMBNAIL_THREADS)
        .thread_name(|i| format!("siegu-thumb-{i}"))
        .build()
    {
        Ok(pool) => pool,
        Err(_) => return 0,
    };
    let generated = AtomicUsize::new(0);
    pool.install(|| {
        photos.par_iter().for_each(|photo| {
            if !thumbnail::needs_thumbnail(&photo.encoded)
                || !thumbnail::is_heic_file(&photo.location)
            {
                return;
            }
            // Fallible open: if the library cannot be opened, this photo
            // simply gets no recorded thumbnail instead of panicking the
            // rayon worker thread.
            let Ok(db) = Database::open(&path) else {
                return;
            };
            if db.has_thumbnail(&photo.id) {
                return;
            }
            if let Some(data_url) = thumbnail::generate_thumbnail(&photo.location) {
                if db.update_photo_thumbnail(&photo.id, &data_url) {
                    generated.fetch_add(1, Ordering::SeqCst);
                }
            }
        });
    });
    generated.load(Ordering::SeqCst)
}

/// Run a full library scan. Blocks until every folder has been walked and
/// every batch has been committed, emitting progress through `sink`.
///
/// Returns [`RuntimeError::ScanAlreadyRunning`] (after emitting a log line)
/// when another scan holds the shared guard.
pub fn scan_library(request: ScanRequest, sink: &dyn ScanEventSink) -> RuntimeResult<ScanSummary> {
    if !request.skip_headroom_guard {
        if let Some(reason) = siegu_core::memory_pressure::headroom_block_reason() {
            sink.emit(ScanEvent::Log {
                message: format!("Aborting scan: system memory too low ({reason})"),
            });
            sink.emit(ScanEvent::Notification {
                critical: true,
                message: reason.clone(),
            });
            sink.emit(ScanEvent::MemoryBlocked { message: reason });
            return Ok(ScanSummary::default());
        }
    }

    let session = request.guard.try_start().ok_or_else(|| {
        sink.emit(ScanEvent::Log {
            message: "A scan is already running.".to_string(),
        });
        RuntimeError::other("A scan is already running.")
    })?;
    // Held for the whole function so the guard clears on every return path.
    let _session = session;

    if request.folders.is_empty() {
        let message = "No folders to scan yet. Add a folder in Settings first.".to_string();
        sink.emit(ScanEvent::Log {
            message: message.clone(),
        });
        sink.emit(ScanEvent::Failed { message });
        return Ok(ScanSummary::default());
    }

    let path = config_path_str(&request.config_path)?;
    let message = format!("Scanning {} folders…", request.folders.len());
    sink.emit(ScanEvent::Notification {
        critical: false,
        message: message.clone(),
    });
    sink.emit(ScanEvent::Log { message });

    let mut db = Database::open(path)?;
    let mut existing: HashSet<String> = db.existing_locations();
    let mut summary = ScanSummary::default();
    let mut batch: Vec<siegu_core::Photo> = Vec::with_capacity(DB_BATCH_SIZE);
    let mut thumbnail_candidates: Vec<siegu_core::Photo> = Vec::new();
    let total = request.folders.len();

    for (index, folder) in request.folders.iter().enumerate() {
        if request.abort.load(Ordering::SeqCst) {
            sink.emit(ScanEvent::Log {
                message: "Scan stopped.".to_string(),
            });
            break;
        }
        let progress = (index as f32 / total as f32 * 100.0) as u32;
        while request.paused.load(Ordering::SeqCst) && !request.abort.load(Ordering::SeqCst) {
            sink.emit(ScanEvent::Paused {
                progress,
                current: index + 1,
                total,
            });
            std::thread::sleep(PAUSE_POLL_INTERVAL);
        }
        if request.abort.load(Ordering::SeqCst) {
            sink.emit(ScanEvent::Log {
                message: "Scan stopped.".to_string(),
            });
            break;
        }

        sink.emit(ScanEvent::Discovering {
            progress,
            current: index + 1,
            total,
            directory: folder.clone(),
        });
        sink.emit(ScanEvent::Log {
            message: format!("Scanning folder {} of {}…", index + 1, total),
        });

        // Preflight: a folder the OS will not let us read (Android scoped
        // storage without the media/all-files permission is the classic
        // case) must fail loudly. Walking it anyway yields zero entries and
        // used to look exactly like an empty folder.
        if let Err(error) = std::fs::read_dir(folder) {
            summary.folders_failed += 1;
            sink.emit(ScanEvent::Log {
                message: format!("Couldn't read folder {folder}: {error}"),
            });
            continue;
        }

        // jwalk gets its own rayon pool so directory traversal is never
        // starved by metadata extraction saturating the global pool.
        let walk_errors = AtomicUsize::new(0);
        let paths: Vec<PathBuf> = jwalk::WalkDir::new(folder)
            .follow_links(false)
            .parallelism(jwalk::Parallelism::RayonNewPool(4))
            .into_iter()
            .filter_map(|entry| match entry {
                Ok(entry) => Some(entry.path()),
                Err(error) => {
                    walk_errors.fetch_add(1, Ordering::SeqCst);
                    sink.emit(ScanEvent::Log {
                        message: format!("Couldn't read part of {folder}: {error}"),
                    });
                    None
                }
            })
            .filter(|path| is_media_file(path))
            .collect();
        if paths.is_empty() && walk_errors.load(Ordering::SeqCst) > 0 {
            summary.folders_failed += 1;
            continue;
        }

        let last_emit_ms = AtomicU64::new(0);
        let found_counter = AtomicUsize::new(0);
        let mut aborted = false;

        'chunks: for chunk in paths.chunks(SCAN_CHUNK_SIZE) {
            if request.abort.load(Ordering::SeqCst) {
                aborted = true;
                break;
            }
            let extracted: Vec<Option<siegu_core::Photo>> = chunk
                .par_iter()
                .map(|path| {
                    if request.abort.load(Ordering::SeqCst) {
                        return None;
                    }
                    let location = path.display().to_string();
                    if existing.contains(&location) {
                        return None;
                    }
                    let found = found_counter.fetch_add(1, Ordering::SeqCst) + 1;
                    emit_discovery_progress(&*sink, &last_emit_ms, folder, found, false);

                    let meta = extract_photo_metadata(path);
                    Some(photo_from_metadata(&location, &meta))
                })
                .collect();

            for photo in extracted.into_iter().flatten() {
                existing.insert(photo.location.clone());
                if thumbnail::needs_thumbnail(&photo.encoded)
                    && thumbnail::is_heic_file(&photo.location)
                {
                    thumbnail_candidates.push(photo.clone());
                }
                batch.push(photo);
                summary.discovered += 1;
                if batch.len() >= DB_BATCH_SIZE {
                    flush_batch(&mut db, &mut batch, &mut summary, sink);
                }
            }
            if request.abort.load(Ordering::SeqCst) {
                aborted = true;
                break 'chunks;
            }
        }

        let found = found_counter.load(Ordering::SeqCst);
        if aborted {
            sink.emit(ScanEvent::Log {
                message: "Scan stopped.".to_string(),
            });
            break;
        }
        if found == 0 {
            sink.emit(ScanEvent::Log {
                message: "No new photos found.".to_string(),
            });
        } else {
            emit_discovery_progress(&*sink, &last_emit_ms, folder, found, true);
            sink.emit(ScanEvent::Log {
                message: format!("Found {found} new photos."),
            });
        }

        // Drop rows whose original file no longer exists on disk. A later
        // manifest exchange can restore them from any peer holding a copy.
        let pruned = db.prune_missing_files(folder);
        if pruned > 0 {
            summary.pruned += pruned;
            sink.emit(ScanEvent::Log {
                message: format!("Removed {pruned} missing photos."),
            });
        }
        summary.folders_scanned += 1;
    }

    flush_batch(&mut db, &mut batch, &mut summary, sink);

    let thumbnails = generate_thumbnails(&request.config_path, &thumbnail_candidates);
    summary.thumbnails = thumbnails;

    if summary.stored > 0 {
        sink.emit(ScanEvent::Log {
            message: format!("Added {} new photos to your library.", summary.stored),
        });
        // One event for the whole scan: the grid reloads page one and infinite
        // scroll pulls the rest. No per-photo streaming.
        sink.emit(ScanEvent::PhotosRefreshed);

        let t0 = Instant::now();
        summary.trips = db.sync_trips() as usize;
        tracing::info!(
            "[perf] sync_trips after scan: {} trips in {:?}",
            summary.trips,
            t0.elapsed()
        );
    }

    db.set_last_scan_time(now_secs());

    // Mirror the ML worker settings and its ProcessAll filter so the UI is
    // never told "complete" while a large analysis backlog is starting.
    let config = db.get_state();
    summary.any_model_enabled = siegu_core::ml_worker::any_model_enabled(&config);
    let cutoff_rowid = if config
        .get("analysis_skip_existing")
        .is_some_and(|value| value == "true")
    {
        config
            .get("analysis_cutoff_rowid")
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0)
    } else {
        0
    };
    summary.pending_analysis = db.count_unindexed_after(cutoff_rowid) as usize;

    if summary.folders_failed > 0 && summary.folders_scanned == 0 {
        // Every configured folder was unreadable: this is a permission or
        // storage problem, not an empty library. Say so, with the fix.
        let message = "Siegu couldn't read your photo folders. On Android,                        allow Siegu access to photos and videos (or All files                        access) in system Settings, then scan again."
            .to_string();
        sink.emit(ScanEvent::Log {
            message: message.clone(),
        });
        sink.emit(ScanEvent::Failed { message });
        return Ok(summary);
    }

    if summary.should_analyze() {
        sink.emit(ScanEvent::Indexing {
            message: "Analyzing photos with AI...".to_string(),
        });
        sink.emit(ScanEvent::Notification {
            critical: false,
            message: "Files discovered, analyzing with AI...".to_string(),
        });
    } else {
        let message = if summary.discovered == 0 {
            "Scan complete. No photos or videos were found in your folders.              If the folder should contain photos, check Siegu's photo              permission in system Settings."
                .to_string()
        } else if summary.folders_failed > 0 {
            format!(
                "Scan complete. Added {} photos, but {} folder(s) could not be read.",
                summary.stored, summary.folders_failed
            )
        } else {
            "Scan complete".to_string()
        };
        sink.emit(ScanEvent::Complete { message });
    }

    sink.emit(ScanEvent::Log {
        message: "Finished scanning your folders.".to_string(),
    });
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(event: &ScanEvent) -> serde_json::Value {
        let events = event.tauri_events();
        assert!(!events.is_empty(), "{event:?} must emit a Tauri event");
        assert_eq!(events[0].0, "scan-progress");
        events[0].1.clone()
    }

    #[test]
    fn progress_events_match_the_legacy_vue_payloads() {
        assert_eq!(
            payload(&ScanEvent::MemoryBlocked {
                message: "low memory".to_string()
            }),
            serde_json::json!({ "status": "blocked", "message": "low memory" })
        );
        assert_eq!(
            payload(&ScanEvent::Paused {
                progress: 25,
                current: 1,
                total: 4
            }),
            serde_json::json!({ "status": "paused", "progress": 25, "current": 1, "total": 4 })
        );
        assert_eq!(
            payload(&ScanEvent::Discovering {
                progress: 50,
                current: 2,
                total: 4,
                directory: "/photos".to_string()
            }),
            serde_json::json!({
                "status": "discovering",
                "progress": 50,
                "current": 2,
                "total": 4,
                "current_directory": "/photos"
            })
        );
        assert_eq!(
            payload(&ScanEvent::DiscoveryCount {
                directory: "/photos".to_string(),
                found: 12
            }),
            serde_json::json!({
                "status": "discovering",
                "files_found": 12,
                "current_directory": "/photos"
            })
        );
        assert_eq!(
            payload(&ScanEvent::Indexing {
                message: "Analyzing photos with AI...".to_string()
            }),
            serde_json::json!({
                "status": "indexing",
                "progress": 100,
                "message": "Analyzing photos with AI..."
            })
        );
        assert_eq!(
            payload(&ScanEvent::Complete {
                message: "Scan complete".to_string()
            }),
            serde_json::json!({
                "status": "complete",
                "progress": 100,
                "message": "Scan complete"
            })
        );
    }

    #[test]
    fn memory_blocked_also_emits_the_dedicated_event() {
        let events = ScanEvent::MemoryBlocked {
            message: "low memory".to_string(),
        }
        .tauri_events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].0, "scan-memory-blocked");
        assert_eq!(events[1].1, serde_json::json!({ "message": "low memory" }));
    }

    #[test]
    fn photos_refreshed_uses_the_null_payload() {
        let events = ScanEvent::PhotosRefreshed.tauri_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, "photos-refreshed");
        assert_eq!(events[0].1, serde_json::Value::Null);
    }

    fn temp_library(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("siegu-runtime-scan-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn scan_with_no_folders_is_a_no_op() {
        let dir = temp_library("empty");
        let sink = CollectingScanSink::default();
        let request = ScanRequest::new(&dir, Vec::<String>::new(), Arc::new(ScanGuard::new()))
            .with_skip_headroom_guard();

        let summary = scan_library(request, &sink).expect("empty scan succeeds");

        assert_eq!(summary, ScanSummary::default());
        assert!(sink.events().iter().any(|event| matches!(
            event,
            ScanEvent::Failed { message } if message.contains("No folders to scan yet")
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_concurrent_scan_is_rejected() {
        let dir = temp_library("guard");
        let guard = Arc::new(ScanGuard::new());
        let _session = guard.try_start().expect("first session starts");
        let sink = CollectingScanSink::default();
        let request = ScanRequest::new(&dir, Vec::<String>::new(), Arc::clone(&guard))
            .with_skip_headroom_guard();

        let result = scan_library(request, &sink);

        assert!(
            matches!(result, Err(RuntimeError::Other(message)) if message.contains("already running"))
        );
        assert!(sink.events().iter().any(|event| matches!(
            event,
            ScanEvent::Log { message } if message == "A scan is already running."
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_discovers_a_photo_and_emits_completion() {
        let dir = temp_library("discover");
        let photos_dir = dir.join("photos");
        std::fs::create_dir_all(&photos_dir).expect("photos dir");
        std::fs::write(photos_dir.join("one.jpg"), b"not a real jpeg").expect("photo file");

        let sink = CollectingScanSink::default();
        let request = ScanRequest::new(
            &dir,
            vec![photos_dir.to_string_lossy().to_string()],
            Arc::new(ScanGuard::new()),
        )
        .with_skip_headroom_guard();

        let summary = scan_library(request, &sink).expect("scan succeeds");

        assert_eq!(summary.folders_scanned, 1);
        assert_eq!(summary.discovered, 1);
        assert_eq!(summary.stored, 1);
        let events = sink.events();
        assert!(events.iter().any(|event| matches!(
            event,
            ScanEvent::Discovering { directory, .. } if directory.contains("photos")
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            ScanEvent::DiscoveryCount { found, .. } if *found == 1
        )));
        assert!(events.contains(&ScanEvent::PhotosRefreshed));
        assert!(events.iter().any(|event| matches!(
            event,
            ScanEvent::Complete { .. } | ScanEvent::Indexing { .. }
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_folder_fails_loudly_instead_of_looking_empty() {
        let dir = temp_library("unreadable");
        let missing = dir.join("does-not-exist");
        let sink = CollectingScanSink::default();
        let request = ScanRequest::new(
            &dir,
            vec![missing.to_string_lossy().to_string()],
            Arc::new(ScanGuard::new()),
        )
        .with_skip_headroom_guard();

        let summary = scan_library(request, &sink).expect("scan returns summary");

        assert_eq!(summary.folders_scanned, 0);
        assert_eq!(summary.folders_failed, 1);
        assert!(sink.events().iter().any(|event| matches!(
            event,
            ScanEvent::Failed { message } if message.contains("couldn't read your photo folders")
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn abort_stops_before_walking_a_folder() {
        let dir = temp_library("abort");
        let abort = Arc::new(AtomicBool::new(true));
        let sink = CollectingScanSink::default();
        let request = ScanRequest::new(
            &dir,
            vec![dir.to_string_lossy().to_string()],
            Arc::new(ScanGuard::new()),
        )
        .with_abort(Arc::clone(&abort))
        .with_skip_headroom_guard();

        let summary = scan_library(request, &sink).expect("aborted scan succeeds");

        assert_eq!(summary.folders_scanned, 0);
        assert_eq!(summary.discovered, 0);
        assert!(sink.events().iter().any(|event| matches!(
            event,
            ScanEvent::Log { message } if message == "Scan stopped."
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
