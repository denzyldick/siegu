use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::Emitter;

use siegu_core::event_bus::{ArcEventBus, EventBus, Level};
use siegu_core::{Database, PeerDevice, SyncEvent, SyncMessage, SyncProgress};
use siegu_runtime::{Services, SyncBridge};

fn log_service_error(context: &str, error: impl std::fmt::Display) {
    crate::common::debug_log(format!("{context}: {error}"));
}

/// Reply to an outbound RPC (`CommandRequest`) from a peer's `CommandResponse`.
/// `(ok, result, error)`.
pub type RpcReply = (bool, Option<serde_json::Value>, Option<String>);
/// Registry of in-flight RPC requests: request id -> completion channel.
pub type RpcPending = Arc<tokio::sync::Mutex<HashMap<u64, tokio::sync::oneshot::Sender<RpcReply>>>>;

/// The Tauri side of the runtime event bus: legacy Vue event names go straight
/// to the webview, logs go through the shared log emitter.
pub struct TauriRuntimeBus {
    pub app: tauri::AppHandle,
}

impl EventBus for TauriRuntimeBus {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        let _ = self.app.emit(event, payload);
    }

    fn log(&self, _level: Level, message: &str) {
        crate::common::emit_log(&self.app, message.to_string());
    }
}

pub struct TauriSyncEvent {
    pub app: tauri::AppHandle,
    pub config_path: String,
    pub sync_tx: Arc<tokio::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<SyncMessage>>>>,
    /// Tracks whether we already surfaced the "peer offline" notification for the current session.
    pub offline_notified: AtomicBool,
    /// Shared "a live peer connection exists" flag used to protect sessions from auto-reconnect.
    pub connected: Arc<AtomicBool>,
    /// The device_id of the currently connected peer, used to attribute received files.
    pub active_peer: Arc<tokio::sync::Mutex<Option<String>>>,
    /// Shared throttling and event-name policy from `siegu-runtime`.
    pub bridge: SyncBridge,
    /// When set, the share is a one-time view: close it as soon as the last
    /// guest's session ends so the link can't be opened again.
    pub one_time_share: Arc<std::sync::atomic::AtomicBool>,
    /// In-flight outbound RPC requests awaiting a peer `CommandResponse`.
    pub rpc_pending: RpcPending,
}

impl TauriSyncEvent {
    pub fn bridge_for(app: &tauri::AppHandle) -> SyncBridge {
        SyncBridge::from_bus(ArcEventBus::new(TauriRuntimeBus { app: app.clone() }))
    }
}

impl SyncEvent for TauriSyncEvent {
    fn on_state_change(&self, state: &str) {
        self.bridge.state(state);
    }

    fn on_log(&self, message: &str) {
        self.bridge.log(message);
    }

    fn on_sync_progress(&self, progress: SyncProgress) {
        // The runtime bridge decides whether this update is emitted and emits
        // it with the exact legacy `sync-progress` payload.
        if self.bridge.progress(&progress) {
            crate::notify::mark_sync_activity();
        }
    }

    fn on_photo_received(&self, photo_id: String, path: String) {
        use crate::database::Photo;
        use std::collections::HashMap;

        // Attribute the received file to the active peer so its card shows live counts.
        let is_video = crate::database::is_video_path(&path);
        if let Ok(peer) = self.active_peer.try_lock() {
            if let Some(peer_id) = peer.as_ref() {
                let devices = Services::with_config_dir(&self.config_path).devices();
                let result = if is_video {
                    devices.increment_peer_media(peer_id, 0, 1)
                } else {
                    devices.increment_peer_media(peer_id, 1, 0)
                };
                if let Err(error) = result {
                    log_service_error("photo-received peer count", error);
                }
            }
        }
        let _ = self.app.emit("refresh-devices", ());

        let _ = self.app.emit(
            "photo-received",
            Photo {
                id: photo_id,
                encoded: String::new(),
                location: path,
                created: String::new(),
                objects: HashMap::new(),
                properties: HashMap::new(),
                latitude: 0.0,
                longitude: 0.0,
                favorite: false,
                indexed: 2,
                caption: None,
                aesthetics_score: None,
                ai_status: crate::database::AiStatus::default(),
                sync_needed: false,
                received: true,
                view_only: false,
                last_opened: 0,
            },
        );
    }

    fn on_sync_error(&self, error: String) {
        // Keep the explicit error-level log line the Vue activity feed expects.
        crate::log::persist_log("error", &error);
        self.bridge.emit("sync-error", serde_json::json!(error));
    }

    fn on_peer_connected(
        &self,
        device_id: String,
        device_name: String,
        peer_os: String,
        models_enabled: Vec<String>,
        protocol_version: u8,
    ) {
        let device = PeerDevice {
            device_id: device_id.clone(),
            name: device_name,
            ip: String::new(),
            port: 0,
            device_type: String::new(),
            os: peer_os,
            models_enabled,
            protocol_version,
            storage_used: 0,
            storage_capacity: 0,
            last_seen: String::new(),
            photo_count: 0,
            video_count: 0,
            remote_photo_count: 0,
            remote_video_count: 0,
        };
        if let Err(error) = Services::with_config_dir(&self.config_path)
            .devices()
            .register_peer(&device)
        {
            log_service_error("peer-connected register", error);
        }
        if let Ok(mut peer) = self.active_peer.try_lock() {
            *peer = Some(device_id.clone());
        }
        self.on_log(&format!("Peer registered: {device_id}"));
        self.offline_notified.store(false, Ordering::SeqCst);
        self.connected.store(true, Ordering::SeqCst);
        cancel_sync_paused(&self.app);
        let _ = self.app.emit("webrtc-state", "Peer Connected");
        let _ = self.app.emit("peer-connected", &device);
        let _ = self.app.emit("refresh-devices", ());
    }

    fn on_peer_offline(&self) {
        self.connected.store(false, Ordering::SeqCst);
        // Cancel all in-flight RPC requests so callers get an immediate error
        // instead of hanging for 60s. (#mirror)
        if let Ok(mut pending) = self.rpc_pending.try_lock() {
            for (_, tx) in pending.drain() {
                let _ = tx.send((false, None, Some("Peer disconnected".into())));
            }
        }
        if let Ok(mut peer) = self.active_peer.try_lock() {
            *peer = None;
        }
        if !self.offline_notified.swap(true, Ordering::SeqCst) {
            self.on_log("Peer offline: sync paused until device reconnects");
            notify_sync_paused(&self.app, &self.config_path);
        }
        // One-time share: the guest's session ended, so the link can't be
        // opened again. Signal the frontend to close the whole share.
        if self.one_time_share.swap(false, Ordering::SeqCst) {
            self.on_log("One-time share: guest session ended — closing share");
            let _ = self.app.emit("share-one-time-done", ());
        }
    }

    fn on_peer_library_stats(
        &self,
        photo_count: i64,
        video_count: i64,
        storage_used: u64,
        storage_capacity: u64,
    ) {
        let peer_id = self.active_peer.try_lock().ok().and_then(|p| p.clone());
        if let Some(peer_id) = peer_id {
            let devices = Services::with_config_dir(&self.config_path).devices();
            if let Err(error) = devices.set_peer_library_stats(
                &peer_id,
                photo_count,
                video_count,
                storage_used,
                storage_capacity,
            ) {
                log_service_error("peer-library stats", error);
            }
            self.on_log(&format!(
                "Peer library: {photo_count} photos, {video_count} videos, \
                 {storage_used}/{storage_capacity} B used"
            ));
            let _ = self.app.emit("refresh-devices", ());
        }
    }

    /// Peer sent us a read-only manifest: hand it to the frontend so the
    /// guest gallery can render without any data being written locally.
    fn on_view_manifest(&self, photos: &[siegu_core::PhotoSyncInfo]) {
        match serde_json::to_string(&photos) {
            Ok(json) => {
                let _ = self.app.emit("view-manifest", json);
            }
            Err(e) => self.on_log(&format!("Failed to serialize view manifest: {e}")),
        }
    }

    /// A peer answered one of our outbound RPC requests (#mirror): resolve the
    /// awaiting `remote_*` command via the pending registry.
    fn on_command_response(
        &self,
        id: u64,
        ok: bool,
        result: Option<&serde_json::Value>,
        error: Option<&str>,
    ) {
        let tx = {
            let mut g = match self.rpc_pending.try_lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            g.remove(&id)
        };
        if let Some(tx) = tx {
            let _ = tx.send((ok, result.cloned(), error.map(|s| s.to_string())));
        }
    }

    fn on_peer_disconnected(&self, peer_id: String) {
        if let Err(error) = Services::with_config_dir(&self.config_path)
            .devices()
            .mark_peer_seen(&peer_id)
        {
            log_service_error("peer-disconnected seen", error);
        }
        self.on_log(&format!("Peer disconnected: {peer_id}"));
        let _ = self.app.emit("webrtc-state", "Peer Disconnected");
        let _ = self.app.emit("peer-disconnected", &peer_id);
    }

    fn on_album_viewed(&self, album_id: &str, album_name: &str) {
        let count = match Services::with_config_dir(&self.config_path)
            .albums()
            .share_view(album_id)
        {
            Ok(count) => count,
            Err(error) => {
                log_service_error("album-share viewed", error);
                0
            }
        };
        self.on_log(&format!(
            "Album share viewed: '{album_name}' ({count} total view{})",
            if count == 1 { "" } else { "s" }
        ));
        let _ = self.app.emit(
            "album-share-viewed",
            serde_json::json!({ "albumId": album_id, "count": count }),
        );
        let _ = self.app.emit("refresh-albums", ());
        crate::notify::notify_routine(
            &self.app,
            format!("Someone is viewing your collection '{album_name}'"),
        );
    }

    fn on_device_registered(&self, db: &Database) {
        let _ = self.app.emit("refresh-devices", ());
        let _ = db;
    }

    fn get_config_path(&self) -> String {
        self.config_path.clone()
    }

    fn get_sync_path(&self) -> Option<String> {
        match Services::with_config_dir(&self.config_path)
            .config()
            .get("sync_path")
        {
            Ok(path) => path,
            Err(error) => {
                log_service_error("sync path", error);
                None
            }
        }
    }

    fn get_directories(&self) -> Vec<String> {
        match Services::with_config_dir(&self.config_path)
            .storage()
            .folders()
        {
            Ok(folders) => folders,
            Err(error) => {
                log_service_error("sync directories", error);
                Vec::new()
            }
        }
    }

    fn on_metadata_updated(
        &self,
        photo_id: &str,
        caption: Option<&str>,
        aesthetics_score: Option<f64>,
    ) {
        self.on_log(&format!("Metadata updated for {photo_id}"));
        if let Ok(g) = self.sync_tx.try_lock() {
            if let Some(tx) = g.as_ref() {
                let _ = tx.send(SyncMessage::MetadataUpdate {
                    photo_id: photo_id.to_string(),
                    caption: caption.map(|c| c.to_string()),
                    aesthetics_score,
                    indexed: 2,
                    deleted_at: None,
                });
            }
        }
    }
}
pub const SYNC_PAUSED_NOTIFICATION_ID: i32 = 4201;
pub const SYNC_PAUSED_CHANNEL_ID: &str = "sync_paused";

pub fn notify_sync_paused(app: &tauri::AppHandle, config_path: &str) {
    let (pending_photos, pending_videos) = match Services::with_config_dir(config_path)
        .devices()
        .pending_sync_counts()
    {
        Ok(counts) => counts,
        Err(error) => {
            log_service_error("sync paused counts", error);
            (0, 0)
        }
    };
    let mut parts = Vec::new();
    if pending_photos > 0 {
        parts.push(format!("{pending_photos} photo(s)"));
    }
    if pending_videos > 0 {
        parts.push(format!("{pending_videos} video(s)"));
    }
    let body = if parts.is_empty() {
        "Sync paused — device went offline. It will resume when it reconnects.".to_string()
    } else {
        format!(
            "{} not synced. Reconnect a device to back them up.",
            parts.join(" · ")
        )
    };

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        use tauri_plugin_notification::NotificationExt;
        #[cfg(target_os = "android")]
        {
            let channel =
                tauri_plugin_notification::Channel::builder(SYNC_PAUSED_CHANNEL_ID, "Sync status")
                    .description("Ongoing sync progress and not-synced items")
                    .importance(tauri_plugin_notification::Importance::High)
                    .build();
            let _ = app.notification().create_channel(channel);
        }
        let _ = app
            .notification()
            .builder()
            .id(SYNC_PAUSED_NOTIFICATION_ID)
            .channel_id(SYNC_PAUSED_CHANNEL_ID)
            .title("Siegu")
            .body(body)
            .ongoing()
            .show();
    });
}

pub fn cancel_sync_paused(app: &tauri::AppHandle) {
    #[cfg(mobile)]
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            use tauri_plugin_notification::NotificationExt;
            let _ = app.notification().cancel(vec![SYNC_PAUSED_NOTIFICATION_ID]);
        });
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
    }
}

pub fn notify_photos_ready(app: &tauri::AppHandle, pending: i64) {
    crate::notify::notify_critical(
        app,
        format!("Scan complete — {pending} photo(s) ready to sync. Connect a device to sync them."),
    );
}
