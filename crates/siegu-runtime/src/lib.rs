//! UI-agnostic runtime for Siegu.
//!
//! `siegu-runtime` is the seam between any UI (GPUI desktop, Tauri, web guest)
//! and `siegu-core`. It owns the Tokio executor, config path, database factory,
//! ML worker and shutdown coordinator, and publishes typed [`RuntimeEvent`]s on
//! a channel instead of depending on Tauri events.
//!
//! ```no_run
//! use siegu_runtime::{Runtime, RuntimeConfig};
//!
//! let (runtime, mut events) = Runtime::start(RuntimeConfig::default())?;
//! while let Ok(event) = events.try_recv() {
//!     println!("{event:?}");
//! }
//! runtime.shutdown();
//! # Ok::<(), siegu_runtime::RuntimeError>(())
//! ```
//!
//! See `README.md` in this crate for the public API and the migration plan.

pub mod config;
pub mod database;
pub mod error;
pub mod events;
pub mod ml_bridge;
pub mod runtime;
pub mod scan;
pub mod services;
pub mod watch;

pub use config::RuntimeConfig;
pub use database::{DatabaseFactory, FileDatabaseFactory};
pub use error::{RuntimeError, RuntimeResult};
pub use events::{RuntimeAnalysisCallbacks, RuntimeEvent, RuntimeEventChannel, RuntimeEvents};
pub use ml_bridge::{MetadataUpdate, MlBridgeHooks, MlEventBridge, MlEventSink};
pub use runtime::Runtime;
pub use scan::{
    scan_library, CollectingScanSink, ScanEvent, ScanEventSink, ScanRequest, ScanSummary,
};
pub use services::{
    AlbumService, ConfigService, DuplicatesService, LibraryBrowse, LibraryService, PeopleService,
    Services, StorageService,
};
pub use watch::{
    folder_diff, is_media_change, MediaWatcher, RescanDebounce, WatchSink,
    DEFAULT_RESCAN_MIN_INTERVAL,
};
