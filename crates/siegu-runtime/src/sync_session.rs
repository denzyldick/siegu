//! UI-agnostic owner of a device-to-device sync session.
//!
//! Tauri used to keep room state, the signalling listener and the WebRTC task
//! in a webview-specific `State`. This module puts that lifecycle in the
//! runtime so the GPUI shell (and any future adapter) only needs to start,
//! observe and stop a session. Legacy event names and payload shapes are
//! emitted through [`SyncBridge`]; no Tauri types are involved.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use siegu_core::database::is_video_path;
use siegu_core::event_bus::Level;
use siegu_core::lan_server::{self, LanServer};
use siegu_core::mesh_transport::MeshTransport;
use siegu_core::rpc::ShareMode;
use siegu_core::{
    generate_pairing_codes, hash_pairing_code, mdns, Database, PeerDevice, SavedSession, SyncEvent,
    SyncMessage, SyncProgress,
};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;
use uuid::Uuid;

use crate::error::{RuntimeError, RuntimeResult};
use crate::events::RuntimeEvents;
use crate::services::Services;
use crate::sync_bridge::SyncBridge;

/// Reply to an outbound RPC: `(ok, result, error)`.
pub type RpcReply = (bool, Option<serde_json::Value>, Option<String>);
/// In-flight outbound RPC requests awaiting a peer response.
pub type RpcPending = Arc<Mutex<HashMap<u64, oneshot::Sender<RpcReply>>>>;

/// What a GPUI host needs to show its pairing phrase and LAN address.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LanHostInfo {
    pub ip: String,
    pub port: u16,
    pub room_id: String,
    /// Six BIP-39 words; joiners type them separated by spaces.
    pub passphrase: Vec<String>,
    pub signaling_url: String,
}

struct RuntimeSyncEvent {
    config_path: String,
    sync_tx: Arc<tokio::sync::Mutex<Option<mpsc::UnboundedSender<SyncMessage>>>>,
    connected: Arc<AtomicBool>,
    active_peer: Arc<Mutex<Option<String>>>,
    rpc_pending: RpcPending,
    bridge: SyncBridge,
}

impl RuntimeSyncEvent {
    fn services(&self) -> Services {
        Services::with_config_dir(PathBuf::from(&self.config_path))
    }

    fn log_error(&self, context: &str, error: impl std::fmt::Display) {
        self.bridge
            .events()
            .log(Level::Error, &format!("{context}: {error}"));
    }
}

impl SyncEvent for RuntimeSyncEvent {
    fn on_state_change(&self, state: &str) {
        self.bridge.state(state);
    }

    fn on_log(&self, message: &str) {
        self.bridge.log(message);
    }

    fn on_sync_progress(&self, progress: SyncProgress) {
        self.bridge.progress(&progress);
    }

    fn on_photo_received(&self, photo_id: String, path: String) {
        let peer_id = self
            .active_peer
            .lock()
            .ok()
            .and_then(|peer| peer.clone())
            .unwrap_or_default();
        if !peer_id.is_empty() {
            let devices = self.services().devices();
            let result = if is_video_path(&path) {
                devices.increment_peer_media(&peer_id, 0, 1)
            } else {
                devices.increment_peer_media(&peer_id, 1, 0)
            };
            if let Err(error) = result {
                self.log_error("photo-received peer count", error);
            }
        }
        self.bridge.emit("refresh-devices", serde_json::Value::Null);
        self.bridge.emit(
            "photo-received",
            serde_json::json!({
                "id": photo_id,
                "location": path,
                "indexed": 2,
                "received": true,
            }),
        );
    }

    fn on_sync_error(&self, error: String) {
        self.bridge.error(&error);
    }

    fn on_peer_connected(
        &self,
        peer_id: String,
        peer_name: String,
        peer_os: String,
        models_enabled: Vec<String>,
        protocol_version: u8,
    ) {
        let device = PeerDevice {
            device_id: peer_id.clone(),
            name: peer_name,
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
        if let Err(error) = self.services().devices().register_peer(&device) {
            self.log_error("peer-connected register", error);
        }
        if let Ok(mut active) = self.active_peer.lock() {
            *active = Some(peer_id);
        }
        self.connected.store(true, Ordering::SeqCst);
        self.bridge.state("Peer Connected");
        if let Ok(payload) = serde_json::to_value(&device) {
            self.bridge.emit("peer-connected", payload);
        }
        self.bridge.emit("refresh-devices", serde_json::Value::Null);
    }

    fn on_peer_disconnected(&self, peer_id: String) {
        if let Err(error) = self.services().devices().mark_peer_seen(&peer_id) {
            self.log_error("peer-disconnected seen", error);
        }
        self.connected.store(false, Ordering::SeqCst);
        if let Ok(mut active) = self.active_peer.lock() {
            *active = None;
        }
        self.bridge.state("Peer Disconnected");
        self.bridge
            .emit("peer-disconnected", serde_json::json!(peer_id));
        self.bridge.emit("refresh-devices", serde_json::Value::Null);
    }

    fn on_peer_offline(&self) {
        self.connected.store(false, Ordering::SeqCst);
        if let Ok(mut active) = self.active_peer.lock() {
            *active = None;
        }
        if let Ok(mut pending) = self.rpc_pending.lock() {
            for (_, tx) in pending.drain() {
                let _ = tx.send((false, None, Some("Peer disconnected".into())));
            }
        }
        self.bridge.state("Peer Offline");
        self.bridge.emit("refresh-devices", serde_json::Value::Null);
    }

    fn on_peer_library_stats(
        &self,
        photo_count: i64,
        video_count: i64,
        storage_used: u64,
        storage_capacity: u64,
    ) {
        let peer_id = self
            .active_peer
            .lock()
            .ok()
            .and_then(|peer| peer.clone())
            .unwrap_or_default();
        if !peer_id.is_empty() {
            if let Err(error) = self.services().devices().set_peer_library_stats(
                &peer_id,
                photo_count,
                video_count,
                storage_used,
                storage_capacity,
            ) {
                self.log_error("peer-library stats", error);
            }
        }
        self.bridge.emit("refresh-devices", serde_json::Value::Null);
    }

    fn on_view_manifest(&self, photos: &[siegu_core::PhotoSyncInfo]) {
        match serde_json::to_string(photos) {
            // Preserve the legacy string payload: the Vue guest parses it.
            Ok(json) => self.bridge.emit("view-manifest", serde_json::json!(json)),
            Err(error) => self.log_error("view manifest", error),
        }
    }

    fn on_album_viewed(&self, album_id: &str, album_name: &str) {
        let count = self.services().albums().share_view(album_id).unwrap_or(0);
        self.bridge.log(&format!(
            "Album share viewed: '{album_name}' ({count} total view{})",
            if count == 1 { "" } else { "s" }
        ));
        self.bridge.emit(
            "album-share-viewed",
            serde_json::json!({ "albumId": album_id, "count": count }),
        );
        self.bridge.emit("refresh-albums", serde_json::Value::Null);
    }

    fn on_command_response(
        &self,
        id: u64,
        ok: bool,
        result: Option<&serde_json::Value>,
        error: Option<&str>,
    ) {
        let tx = self
            .rpc_pending
            .lock()
            .ok()
            .and_then(|mut pending| pending.remove(&id));
        if let Some(tx) = tx {
            let _ = tx.send((ok, result.cloned(), error.map(str::to_string)));
        }
    }

    fn on_device_registered(&self, db: &Database) {
        let _ = db;
        self.bridge.emit("refresh-devices", serde_json::Value::Null);
    }

    fn on_metadata_updated(
        &self,
        photo_id: &str,
        caption: Option<&str>,
        aesthetics_score: Option<f64>,
    ) {
        if let Ok(guard) = self.sync_tx.try_lock() {
            if let Some(tx) = guard.as_ref() {
                let _ = tx.send(SyncMessage::MetadataUpdate {
                    photo_id: photo_id.to_string(),
                    caption: caption.map(str::to_string),
                    aesthetics_score,
                    indexed: 2,
                    deleted_at: None,
                });
            }
        }
    }

    fn get_config_path(&self) -> String {
        self.config_path.clone()
    }

    fn get_sync_path(&self) -> Option<String> {
        self.services().config().get("sync_path").ok().flatten()
    }

    fn get_directories(&self) -> Vec<String> {
        self.services().storage().folders().unwrap_or_default()
    }
}

struct SessionInner {
    config_path: PathBuf,
    handle: Handle,
    events: RuntimeEvents,
    bridge: SyncBridge,
    task: Mutex<Option<AbortHandle>>,
    sync_tx: Arc<tokio::sync::Mutex<Option<mpsc::UnboundedSender<SyncMessage>>>>,
    connected: Arc<AtomicBool>,
    active_peer: Arc<Mutex<Option<String>>>,
    lan_server: Mutex<Option<LanServer>>,
    mdns: Mutex<Option<mdns::DaemonHandle>>,
    registered_hostname: Mutex<Option<String>>,
}

pub struct DiscoveredHost {
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub room_id: String,
}

/// Cloneable handle to the active session. Dropping it does not tear down the
/// WebRTC task; callers must use [`SyncSession::stop`] for an explicit leave.
#[derive(Clone)]
pub struct SyncSession {
    inner: Arc<SessionInner>,
}

impl SyncSession {
    pub fn new(config_path: impl Into<PathBuf>, handle: Handle, events: RuntimeEvents) -> Self {
        let bridge = SyncBridge::new(events.clone());
        Self {
            inner: Arc::new(SessionInner {
                config_path: config_path.into(),
                handle,
                events,
                bridge,
                task: Mutex::new(None),
                sync_tx: Arc::new(tokio::sync::Mutex::new(None)),
                connected: Arc::new(AtomicBool::new(false)),
                active_peer: Arc::new(Mutex::new(None)),
                lan_server: Mutex::new(None),
                mdns: Mutex::new(None),
                registered_hostname: Mutex::new(None),
            }),
        }
    }

    pub fn events(&self) -> &RuntimeEvents {
        &self.inner.events
    }

    pub fn is_connected(&self) -> bool {
        self.inner.connected.load(Ordering::SeqCst)
    }

    fn services(&self) -> Services {
        Services::with_config_dir(self.inner.config_path.clone())
    }

    fn config_value(&self, key: &str) -> Option<String> {
        self.services()
            .config()
            .get(key)
            .ok()
            .flatten()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    fn device_id(&self) -> String {
        if let Some(id) = self.config_value("device_id") {
            return id;
        }
        let id = Uuid::new_v4().to_string();
        let _ = self.services().config().set("device_id", &id);
        id
    }

    fn device_name(&self) -> String {
        self.config_value("device_name")
            .or_else(|| {
                std::env::var("HOSTNAME")
                    .or_else(|_| std::env::var("COMPUTERNAME"))
                    .ok()
            })
            .unwrap_or_else(|| "siegu-device".to_string())
    }

    fn abort_task(&self) {
        if let Ok(mut task) = self.inner.task.lock() {
            if let Some(handle) = task.take() {
                handle.abort();
            }
        }
    }

    fn stop_lan_server(&self) {
        if let Ok(mut server) = self.inner.lan_server.lock() {
            if let Some(previous) = server.take() {
                previous.stop();
            }
        }
    }

    fn unregister_mdns(&self) {
        let hostname = self
            .inner
            .registered_hostname
            .lock()
            .ok()
            .and_then(|name| name.clone());
        if let (Some(hostname), Some(daemon)) = (
            hostname,
            self.inner
                .mdns
                .lock()
                .ok()
                .and_then(|daemon| daemon.clone()),
        ) {
            mdns::unregister_service(&daemon, &hostname);
        }
        if let Ok(mut name) = self.inner.registered_hostname.lock() {
            *name = None;
        }
    }

    fn local_ip(&self) -> Option<String> {
        mdns::local_ip().ok().map(|ip| ip.to_string())
    }

    /// Discover LAN hosts (blocking mDNS scan) in a background task.
    pub async fn discover_lan_hosts(
        &self,
        timeout_secs: u64,
    ) -> RuntimeResult<Vec<DiscoveredHost>> {
        let local_ip = self.local_ip();
        self.inner
            .handle
            .spawn_blocking(move || {
                let daemon = mdns::create_daemon()
                    .map_err(|error| RuntimeError::other(error.to_string()))?;
                let hosts = mdns::discover_hosts(&daemon, timeout_secs)
                    .map_err(|error| RuntimeError::other(error.to_string()))?;
                let _ = daemon.shutdown();
                let filtered = hosts
                    .into_iter()
                    .filter(|host| {
                        if let Some(ref ip) = local_ip {
                            host.ip != *ip
                        } else {
                            true
                        }
                    })
                    .map(|host| DiscoveredHost {
                        name: {
                            let mut name = host.name;
                            if let Some(pos) = name.find("._siegu") {
                                name = name[..pos].to_string();
                            }
                            name
                        },
                        ip: host.ip,
                        port: host.port,
                        room_id: host.room_id,
                    })
                    .collect();
                Ok(filtered)
            })
            .await
            .map_err(|error| RuntimeError::other(error.to_string()))?
    }

    fn join_with_room(
        &self,
        room_id: String,
        signaling_url: String,
        passphrase: Option<String>,
    ) -> RuntimeResult<()> {
        self.abort_task();
        self.stop_lan_server();
        self.unregister_mdns();

        let config_path = self.inner.config_path.to_string_lossy().into_owned();
        let event = Arc::new(RuntimeSyncEvent {
            config_path: config_path.clone(),
            sync_tx: self.inner.sync_tx.clone(),
            connected: self.inner.connected.clone(),
            active_peer: self.inner.active_peer.clone(),
            rpc_pending: Arc::new(Mutex::new(HashMap::new())),
            bridge: self.inner.bridge.clone(),
        });
        let transport = MeshTransport::new(
            room_id.clone(),
            true,
            signaling_url.clone(),
            config_path,
            self.device_id(),
            self.device_name(),
            Vec::new(),
            event,
        )
        .with_share_mode(ShareMode::ReadOnly)
        .with_external_tx(self.inner.sync_tx.clone());

        let bridge = self.inner.bridge.clone();
        let url_for_log = signaling_url.clone();
        let task = self.inner.handle.spawn(async move {
            bridge.state("Connecting to signaling...");
            if let Err(error) = transport.start().await {
                bridge.error(&format!("WebRTC start failed for {url_for_log}: {error}"));
            }
        });
        *self
            .inner
            .task
            .lock()
            .map_err(|_| RuntimeError::other("session task lock poisoned"))? =
            Some(task.abort_handle());

        let services = self.services();
        services.devices().save_session(&SavedSession {
            room_id,
            signaling_url,
            port: 0,
            is_initiator: true,
            passphrase: passphrase.unwrap_or_default(),
        })?;
        Ok(())
    }

    pub fn join_with_passphrase(&self, phrase: &str, signaling_url: &str) -> RuntimeResult<()> {
        let room_id = hash_pairing_code(phrase.to_string()).map_err(RuntimeError::other)?;
        self.join_with_room(room_id, signaling_url.to_string(), Some(phrase.to_string()))
    }

    pub fn join_with_room_id(&self, room_id: &str, signaling_url: &str) -> RuntimeResult<()> {
        self.join_with_room(room_id.to_string(), signaling_url.to_string(), None)
    }

    /// Start a same-network host: local signalling server, mDNS registration
    /// and a WebRTC transport. Pairing words are returned for the UI; the room
    /// id is their hash, exactly as in the Vue/Tauri host flow.
    pub async fn start_lan_host(&self) -> RuntimeResult<LanHostInfo> {
        let codes = generate_pairing_codes().map_err(RuntimeError::other)?;
        let room_id = hash_pairing_code(codes.uuid.clone()).map_err(RuntimeError::other)?;

        self.abort_task();
        self.stop_lan_server();
        self.unregister_mdns();

        let daemon = {
            let mut existing = self
                .inner
                .mdns
                .lock()
                .map_err(|_| RuntimeError::other("mDNS state lock poisoned"))?;
            match existing.as_ref() {
                Some(daemon) => daemon.clone(),
                None => {
                    let daemon = mdns::create_daemon()
                        .map_err(|error| RuntimeError::other(error.to_string()))?;
                    *existing = Some(daemon.clone());
                    daemon
                }
            }
        };

        let server = lan_server::start(lan_server::DEFAULT_LAN_SIGNALING_PORT).await;
        let port = server.port;
        *self
            .inner
            .lan_server
            .lock()
            .map_err(|_| RuntimeError::other("LAN server lock poisoned"))? = Some(server);

        let ip = mdns::local_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|_| "127.0.0.1".to_string());

        let hostname = self.device_name();
        mdns::unregister_service(&daemon, &hostname);
        if let Err(error) = mdns::register_service(&daemon, &hostname, port) {
            self.inner
                .events
                .log(Level::Error, &format!("mDNS registration failed: {error}"));
        } else {
            self.inner
                .bridge
                .log(&format!("mDNS registered: {hostname} on port {port}"));
        }
        *self
            .inner
            .registered_hostname
            .lock()
            .map_err(|_| RuntimeError::other("mDNS hostname lock poisoned"))? = Some(hostname);

        let config_path = self.inner.config_path.to_string_lossy().into_owned();
        let signaling_url = format!("ws://127.0.0.1:{port}");
        let event = Arc::new(RuntimeSyncEvent {
            config_path: config_path.clone(),
            sync_tx: self.inner.sync_tx.clone(),
            connected: self.inner.connected.clone(),
            active_peer: self.inner.active_peer.clone(),
            rpc_pending: Arc::new(Mutex::new(HashMap::new())),
            bridge: self.inner.bridge.clone(),
        });
        let mut transport = MeshTransport::new(
            room_id.clone(),
            true,
            signaling_url.clone(),
            config_path,
            self.device_id(),
            self.device_name(),
            Vec::new(),
            event,
        );
        transport.signaling_url = signaling_url.clone();
        transport = transport
            .with_share_mode(ShareMode::ReadOnly)
            .with_external_tx(self.inner.sync_tx.clone());

        let bridge = self.inner.bridge.clone();
        let task = self.inner.handle.spawn(async move {
            bridge.state("Waiting for peer");
            if let Err(error) = transport.start().await {
                bridge.error(&format!("WebRTC start failed: {error}"));
            }
        });
        *self
            .inner
            .task
            .lock()
            .map_err(|_| RuntimeError::other("session task lock poisoned"))? =
            Some(task.abort_handle());

        let services = self.services();
        services.devices().save_session(&SavedSession {
            room_id: room_id.clone(),
            signaling_url: signaling_url.clone(),
            port,
            is_initiator: true,
            passphrase: String::new(),
        })?;

        Ok(LanHostInfo {
            ip,
            port,
            room_id,
            passphrase: codes.passphrase,
            signaling_url,
        })
    }

    /// Send the same `StartSync` message the Tauri command sends. A host with
    /// no peer must report the legacy "Not connected to a device" error.
    pub fn request_start_sync(&self) -> RuntimeResult<()> {
        let tx = self
            .inner
            .sync_tx
            .try_lock()
            .map_err(|_| RuntimeError::other("sync sender lock busy"))?
            .clone()
            .ok_or_else(|| RuntimeError::other("Not connected to a device"))?;
        tx.send(SyncMessage::StartSync)
            .map_err(|_| RuntimeError::other("Not connected to a device"))
    }

    /// Enter view-only mode: ask the peer for a read-only manifest. Binds the
    /// local view-only cache to this session (mirrors Tauri `enter_view_only`).
    pub fn enter_view_only(&self) -> RuntimeResult<()> {
        let tx = self
            .inner
            .sync_tx
            .try_lock()
            .map_err(|_| RuntimeError::other("sync sender lock busy"))?
            .clone()
            .ok_or_else(|| RuntimeError::other("Not connected to a device"))?;
        siegu_core::view_only::state()
            .viewing
            .store(true, std::sync::atomic::Ordering::SeqCst);
        siegu_core::view_only::state().bind_session(tx.clone());
        tx.send(SyncMessage::EnterViewOnly)
            .map_err(|_| RuntimeError::other("Not connected to a device"))
    }

    /// Request the original bytes for an evicted/view-only photo from the peer.
    pub fn fetch_original(&self, id: &str) -> RuntimeResult<()> {
        let tx = self
            .inner
            .sync_tx
            .try_lock()
            .map_err(|_| RuntimeError::other("sync sender lock busy"))?
            .clone()
            .ok_or_else(|| RuntimeError::other("Not connected to a device"))?;
        tx.send(SyncMessage::FetchMediaRequest {
            id: id.to_string(),
            thumbnail: false,
            restore: true,
        })
        .map_err(|_| RuntimeError::other("Not connected to a device"))
    }

    /// Explicit disconnect is the only path that tears down the session;
    /// closing a dialog or leaving the page must not call this.
    pub fn stop(&self) {
        self.abort_task();
        self.stop_lan_server();
        self.unregister_mdns();
        if let Ok(mut tx) = self.inner.sync_tx.try_lock() {
            *tx = None;
        }
        if let Ok(mut active) = self.inner.active_peer.lock() {
            *active = None;
        }
        self.inner.connected.store(false, Ordering::SeqCst);
        let _ = self.services().devices().clear_session();
        self.inner.bridge.state("Disconnected");
        self.inner
            .bridge
            .emit("refresh-devices", serde_json::Value::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::RuntimeEventChannel;

    #[tokio::test]
    async fn request_start_sync_without_a_peer_uses_the_legacy_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let channel = RuntimeEventChannel::new();
        let session = SyncSession::new(dir.path(), Handle::current(), channel.events.clone());
        let error = session.request_start_sync().unwrap_err().to_string();
        assert_eq!(error, "Not connected to a device");
        assert!(!session.is_connected());
        // The sender side keeps the typed stream open for the session lifetime.
        drop(channel.receiver);
    }
}
