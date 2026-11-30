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
pub mod media_server;
pub mod ml_bridge;
pub mod model_download;
pub mod runtime;
pub mod scan;
pub mod services;
pub mod sync_bridge;
pub mod sync_session;
pub mod watch;

pub use config::RuntimeConfig;
pub use database::{DatabaseFactory, FileDatabaseFactory};
pub use error::{RuntimeError, RuntimeResult};
pub use events::{RuntimeAnalysisCallbacks, RuntimeEvent, RuntimeEventChannel, RuntimeEvents};
pub use media_server::{
    load_allowed_roots, parse_single_range, path_within_roots, serve_media_file, serve_thumbnail,
    thumb_cache_key, MediaServer,
};
pub use ml_bridge::{MetadataUpdate, MlBridgeHooks, MlEventBridge, MlEventSink};
pub use runtime::Runtime;
pub use scan::{
    scan_library, CollectingScanSink, ScanEvent, ScanEventSink, ScanRequest, ScanSummary,
};
pub use services::{
    AlbumService, ConfigService, DirectoryService, DuplicatesService, LibraryBrowse,
    LibraryService, MaintenanceService, ModelService, PeopleService, SearchService, Services,
    StorageService, SuggestionService,
};
pub use sync_bridge::SyncBridge;
pub use sync_session::{DiscoveredHost, LanHostInfo, RpcPending, RpcReply, SyncSession};
pub use watch::{
    folder_diff, is_media_change, MediaWatcher, RescanDebounce, WatchSink,
    DEFAULT_RESCAN_MIN_INTERVAL,
};
