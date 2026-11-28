//! UI-agnostic media watcher.
//!
//! Owns the `notify` backend, the 60-second rescan debounce and the set of
//! watched folders. A host supplies a [`WatchSink`] to show a notification and
//! trigger a scan; Tauri's adapter forwards those to `AppHandle` and
//! `scan_files`, but no UI type appears in this module.
//!
//! `MediaWatcher` also supports refreshing the watched set when a library
//! folder is added or removed — the old Tauri watcher only watched the folders
//! present at startup.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use notify::event::{CreateKind, ModifyKind};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use siegu_core::scanner::is_media_file;
use siegu_core::Database;

use crate::error::RuntimeResult;

/// Minimum gap between watcher-triggered rescans. Bulk imports can last for
/// minutes; without this gate every lull would restart a full library walk.
pub const DEFAULT_RESCAN_MIN_INTERVAL: Duration = Duration::from_secs(60);
const RESCAN_NOTICE: &str = "New media detected, scanning...";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// What the host does when the watcher sees new media.
pub trait WatchSink: Send + Sync + 'static {
    /// Show a routine, non-blocking notification.
    fn notify(&self, message: &str);
    /// Start a library scan (the same entry point used by manual scans).
    fn trigger_scan(&self);
}

/// CAS-based debounce gate shared by the notify callback and tests.
pub struct RescanDebounce {
    last_ms: AtomicU64,
    min_interval_ms: u64,
}

impl RescanDebounce {
    pub fn new(min_interval: Duration) -> Self {
        Self {
            last_ms: AtomicU64::new(0),
            min_interval_ms: min_interval.as_millis() as u64,
        }
    }

    /// True when enough time has elapsed. The CAS makes concurrent callbacks
    /// safe: only one event in a burst claims a given time window.
    pub fn allow(&self, now_ms: u64) -> bool {
        let last = self.last_ms.load(Ordering::Relaxed);
        // Zero means "never fired"; the very first media event must not be
        // swallowed by the debounce window.
        if last != 0 && now_ms.saturating_sub(last) < self.min_interval_ms {
            return false;
        }
        self.last_ms
            .compare_exchange(last, now_ms, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
    }

    pub fn last_ms(&self) -> u64 {
        self.last_ms.load(Ordering::Relaxed)
    }
}

impl Default for RescanDebounce {
    fn default() -> Self {
        Self::new(DEFAULT_RESCAN_MIN_INTERVAL)
    }
}

/// True when a notify event should kick off a rescan. Deletions and changes to
/// non-media files are ignored: pruning happens during the next real scan.
pub fn is_media_change(event: &Event) -> bool {
    let relevant_kind = matches!(
        event.kind,
        EventKind::Create(CreateKind::File)
            | EventKind::Modify(ModifyKind::Name(_))
            | EventKind::Modify(ModifyKind::Data(_))
    );
    relevant_kind && event.paths.iter().any(|path| is_media_file(path))
}

/// Compute which paths need watching and which need unwatching after the
/// configured folder list changes. Kept pure so directory changes are testable
/// without starting a real OS watcher.
pub fn folder_diff(
    current: &HashSet<PathBuf>,
    desired: &[PathBuf],
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let desired_set: HashSet<PathBuf> = desired.iter().cloned().collect();
    let to_watch = desired_set.difference(current).cloned().collect();
    let to_unwatch = current.difference(&desired_set).cloned().collect();
    (to_watch, to_unwatch)
}

/// Read the configured media folders with the fallible database handle. An
/// invalid config path or corrupt library is an error, never a panic.
fn configured_folders(config_path: &Path) -> RuntimeResult<Vec<PathBuf>> {
    let Some(path) = config_path.to_str() else {
        return Err(crate::error::RuntimeError::InvalidConfigPath(
            config_path.display().to_string(),
        ));
    };
    let db = Database::open(path)?;
    Ok(db
        .list_directories()
        .into_iter()
        .map(PathBuf::from)
        .filter(|folder| folder.exists())
        .collect())
}

/// A live media watcher. Keep the handle alive for as long as watching is
/// wanted; dropping it unwatches everything and stops callbacks.
pub struct MediaWatcher {
    config_path: PathBuf,
    watcher: Mutex<RecommendedWatcher>,
    watched: Mutex<HashSet<PathBuf>>,
    debounce: Arc<RescanDebounce>,
    stopped: Arc<AtomicBool>,
}

impl MediaWatcher {
    /// Start watching every media folder currently stored in the library.
    pub fn start<S: WatchSink>(
        config_path: &Path,
        sink: S,
        min_interval: Duration,
    ) -> RuntimeResult<Self> {
        let folders = configured_folders(config_path)?;
        let debounce = Arc::new(RescanDebounce::new(min_interval));
        let stopped = Arc::new(AtomicBool::new(false));

        let callback_debounce = Arc::clone(&debounce);
        let callback_stopped = Arc::clone(&stopped);
        let sink = Arc::new(sink);
        let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
            let Ok(event) = result else {
                return;
            };
            if callback_stopped.load(Ordering::Relaxed)
                || !is_media_change(&event)
                || !callback_debounce.allow(now_ms())
            {
                return;
            }
            sink.notify(RESCAN_NOTICE);
            sink.trigger_scan();
        })?;

        let mut watched = HashSet::new();
        for folder in folders {
            if watcher.watch(&folder, RecursiveMode::Recursive).is_ok() {
                watched.insert(folder);
            }
        }

        Ok(Self {
            config_path: config_path.to_path_buf(),
            watcher: Mutex::new(watcher),
            watched: Mutex::new(watched),
            debounce,
            stopped,
        })
    }

    /// Start with the default 60-second debounce.
    pub fn with_defaults<S: WatchSink>(config_path: &Path, sink: S) -> RuntimeResult<Self> {
        Self::start(config_path, sink, DEFAULT_RESCAN_MIN_INTERVAL)
    }

    /// Re-read the configured folders and update OS watches. Call this after a
    /// folder is added or removed so new libraries are covered immediately.
    pub fn refresh_folders(&self) -> RuntimeResult<()> {
        let desired = configured_folders(&self.config_path)?;

        let mut watched = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        let (to_watch, to_unwatch) = folder_diff(&watched, &desired);
        let mut watcher = self.watcher.lock().unwrap_or_else(|e| e.into_inner());
        for folder in to_unwatch {
            let _ = watcher.unwatch(&folder);
            watched.remove(&folder);
        }
        for folder in to_watch {
            if watcher.watch(&folder, RecursiveMode::Recursive).is_ok() {
                watched.insert(folder);
            }
        }
        Ok(())
    }

    pub fn watched_folders(&self) -> Vec<PathBuf> {
        self.watched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    pub fn debounce(&self) -> &RescanDebounce {
        &self.debounce
    }

    /// Stop callbacks. The OS watch is released when the handle is dropped.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{DataChange, MetadataKind, ModifyKind, RenameMode};
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn debounce_allows_the_first_burst_event_only() {
        let gate = RescanDebounce::new(Duration::from_secs(60));
        assert!(gate.allow(10_000));
        assert_eq!(gate.last_ms(), 10_000);
        assert!(!gate.allow(10_001));
        assert!(!gate.allow(69_999));
        assert!(gate.allow(70_000));
    }

    #[test]
    fn debounce_handles_clock_jumps_without_panicking() {
        let gate = RescanDebounce::default();
        assert!(gate.allow(500_000));
        assert!(!gate.allow(100)); // clock moved backwards: saturating_sub -> 0
    }

    #[test]
    fn media_change_detection_covers_create_and_modify() {
        let photo = PathBuf::from("/photos/one.jpg");
        assert!(is_media_change(
            &Event::new(EventKind::Create(CreateKind::File)).add_path(photo.clone())
        ));
        assert!(is_media_change(
            &Event::new(EventKind::Modify(ModifyKind::Data(DataChange::Any)))
                .add_path(photo.clone())
        ));
        assert!(is_media_change(
            &Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::To))).add_path(photo)
        ));
    }

    #[test]
    fn media_change_detection_ignores_deletes_and_non_media() {
        assert!(!is_media_change(
            &Event::new(EventKind::Remove(notify::event::RemoveKind::File))
                .add_path(PathBuf::from("/photos/one.jpg"))
        ));
        assert!(!is_media_change(
            &Event::new(EventKind::Create(CreateKind::File))
                .add_path(PathBuf::from("/photos/notes.txt"))
        ));
        assert!(!is_media_change(
            &Event::new(EventKind::Other).add_path(PathBuf::from("/photos/one.jpg"))
        ));
        assert!(!is_media_change(
            &Event::new(EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)))
                .add_path(PathBuf::from("/photos/one.jpg"))
        ));
    }

    #[test]
    fn folder_diff_tracks_added_and_removed_directories() {
        let home = PathBuf::from("/photos/home");
        let trip = PathBuf::from("/photos/trip");
        let gone = PathBuf::from("/photos/gone");
        let current: HashSet<PathBuf> = [home.clone(), gone.clone()].into_iter().collect();

        let (to_watch, to_unwatch) = folder_diff(&current, &[home.clone(), trip.clone()]);

        assert_eq!(to_watch, vec![trip]);
        assert_eq!(to_unwatch, vec![gone]);
    }

    #[test]
    fn folder_diff_is_empty_when_nothing_changed() {
        let folders = vec![PathBuf::from("/photos")];
        let current: HashSet<PathBuf> = folders.iter().cloned().collect();
        assert_eq!(folder_diff(&current, &folders), (Vec::new(), Vec::new()));
    }

    struct RecordingSink {
        notices: Arc<Mutex<Vec<String>>>,
        scans: Arc<AtomicUsize>,
    }

    impl WatchSink for RecordingSink {
        fn notify(&self, message: &str) {
            self.notices
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(message.to_string());
        }

        fn trigger_scan(&self) {
            self.scans.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_sink_receives_notifications_and_scan_triggers() {
        let notices = Arc::new(Mutex::new(Vec::new()));
        let scans = Arc::new(AtomicUsize::new(0));
        let sink = RecordingSink {
            notices: Arc::clone(&notices),
            scans: Arc::clone(&scans),
        };
        sink.notify(RESCAN_NOTICE);
        sink.trigger_scan();

        assert_eq!(notices.lock().unwrap().as_slice(), &[RESCAN_NOTICE]);
        assert_eq!(scans.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_watcher_starts_with_no_folders_and_can_be_stopped() {
        let dir = std::env::temp_dir().join(format!("siegu-runtime-watch-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sink = RecordingSink {
            notices: Arc::new(Mutex::new(Vec::new())),
            scans: Arc::new(AtomicUsize::new(0)),
        };
        let watcher = MediaWatcher::with_defaults(&dir, sink).expect("watcher starts");
        assert!(watcher.watched_folders().is_empty());
        watcher.stop();
        assert!(watcher.stopped.load(Ordering::Relaxed));
    }

    #[test]
    fn a_bad_config_path_is_an_error_not_a_panic() {
        let sink = RecordingSink {
            notices: Arc::new(Mutex::new(Vec::new())),
            scans: Arc::new(AtomicUsize::new(0)),
        };
        // A config path that is a file cannot hold a database directory.
        let dir =
            std::env::temp_dir().join(format!("siegu-runtime-watch-notdir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::write(&dir, b"not a directory");
        assert!(MediaWatcher::with_defaults(&dir, sink).is_err());
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn refresh_folders_adds_and_removes_os_watches() {
        let root = std::env::temp_dir().join(format!(
            "siegu-runtime-watch-refresh-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let first = root.join("first");
        let second = root.join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();

        let config = root.to_str().unwrap();
        let db = Database::open(config).unwrap();
        db.add_directory(first.to_str().unwrap());

        let sink = RecordingSink {
            notices: Arc::new(Mutex::new(Vec::new())),
            scans: Arc::new(AtomicUsize::new(0)),
        };
        let watcher = MediaWatcher::with_defaults(&root, sink).unwrap();
        assert_eq!(watcher.watched_folders(), vec![first.clone()]);

        db.add_directory(second.to_str().unwrap());
        watcher.refresh_folders().unwrap();
        let watched = watcher.watched_folders();
        assert_eq!(watched.len(), 2);
        assert!(watched.contains(&first));
        assert!(watched.contains(&second));

        db.remove_directory(first.to_str().unwrap().to_string());
        watcher.refresh_folders().unwrap();
        assert_eq!(watcher.watched_folders(), vec![second.clone()]);

        watcher.stop();
        let _ = std::fs::remove_dir_all(&root);
    }
}
