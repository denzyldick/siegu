pub mod config;
pub mod database;
pub mod devices;
pub mod duplicates;
pub mod error;
pub mod event_bus;
pub mod face_detector;
pub mod geocode;
pub mod lan_server;
pub mod library;
pub mod logfmt;
pub mod map;
pub mod mdns;
pub mod memory_pressure;
pub mod mesh;
pub mod mesh_transport;
#[cfg(feature = "ml")]
pub mod ml_commands;
#[cfg(feature = "ml")]
pub mod ml_engine;
#[cfg(feature = "ml")]
pub mod ml_worker;
pub mod model_manager;
pub mod rpc;
pub mod rpc_catalog;
pub mod scanner;
pub mod server;
pub mod shutdown;
pub mod signal;
pub mod signalling;
pub mod sync_transport;
pub mod thumbnail;
pub mod turn_embedded;
pub mod view_only;

pub use database::{
    AiStatus, Database, DeviceInfo, Face, ImportedPhoto, MapPoint, PeerDevice, PersonWithFace,
    Photo, PhotoSyncInfo, SavedSession, SearchSuggestion, StoryCard,
};
pub use devices::{list_devices, os_icon, remove_device, rename_device, storage_percent};
pub use error::{Result, SieguError};
pub use event_bus::{ArcEventBus, CallbackEventBus, EventBus, Level, LogCollector, NullEventBus};
pub use map::{cluster_map_points, frame_map_points, MapCluster, MapFraming, MAX_CLUSTER_PHOTOS};
pub use mesh::{MeshManager, SyncEvent, SyncMessage, SyncPhase, SyncProgress};
#[cfg(feature = "ml")]
pub use ml_worker::MlContext;
pub use rpc::ShareMode;
pub use scanner::{extract_photo_metadata, is_media_file, ScanGuard};
pub use server::{generate_pairing_codes, hash_pairing_code, PairingCodes};
pub use shutdown::{check_shutdown, ShutdownCoordinator};
pub use signal::SignalMessage;
pub use signalling::{normalize_signaling_url, ping_signaling, PingOutcome};
