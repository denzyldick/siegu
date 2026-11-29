use std::sync::Arc;

use crate::database;
use siegu_core::mesh_transport::MeshTransport;

pub use siegu_core::mesh::SyncMessage;
pub use siegu_runtime::{MediaServer, RuntimeResult};

/// Thin Tauri adapter around the shared runtime media server. Keeping the
/// handle alive here owns the listening socket; adapting the port into a Tauri
/// command stays in `commands::sync`.
pub struct MediaServerState {
    pub port: u16,
    _server: MediaServer,
}

impl MediaServerState {
    pub fn start(config_path: &str) -> RuntimeResult<Self> {
        let server = MediaServer::start(config_path)?;
        Ok(Self {
            port: server.port(),
            _server: server,
        })
    }
}

pub fn get_or_create_device_id(config_path: &str) -> String {
    let db = database::Database::new(config_path);
    let state = db.get_state();
    if let Some(id) = state.get("device_id") {
        return id.clone();
    }
    let id = uuid::Uuid::new_v4().to_string();
    let mut new_state = std::collections::HashMap::new();
    new_state.insert("device_id".to_string(), id.clone());
    db.set_state(new_state);
    id
}

pub fn create_transport(
    room_id: String,
    is_initiator: bool,
    signaling_url: String,
    config_path: String,
    app: tauri::AppHandle,
    external_tx: Option<
        Arc<tokio::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<SyncMessage>>>>,
    >,
    connected: Option<Arc<std::sync::atomic::AtomicBool>>,
    rpc_pending: Option<super::tauri_sync_event::RpcPending>,
) -> MeshTransport {
    create_transport_with_one_time(
        room_id,
        is_initiator,
        signaling_url,
        config_path,
        app,
        external_tx,
        connected,
        None,
        rpc_pending,
    )
}

/// Variant of [`create_transport`] that also accepts a one-time-share flag.
/// The flag is set on the created event so that `on_peer_offline` closes the
/// share when its single guest's session ends (one-time view).
pub fn create_transport_with_one_time(
    room_id: String,
    is_initiator: bool,
    signaling_url: String,
    config_path: String,
    app: tauri::AppHandle,
    external_tx: Option<
        Arc<tokio::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<SyncMessage>>>>,
    >,
    connected: Option<Arc<std::sync::atomic::AtomicBool>>,
    one_time_share: Option<Arc<std::sync::atomic::AtomicBool>>,
    rpc_pending: Option<super::tauri_sync_event::RpcPending>,
) -> MeshTransport {
    let device_id = get_or_create_device_id(&config_path);
    let db = database::Database::new(&config_path);
    let state = db.get_state();
    let device_name = state
        .get("device_name")
        .cloned()
        .or_else(|| {
            std::env::var("HOSTNAME")
                .or_else(|_| std::env::var("COMPUTERNAME"))
                .ok()
        })
        .unwrap_or_else(|| "siegu-device".to_string());
    let models_enabled = Vec::new();

    let sync_tx = external_tx
        .clone()
        .unwrap_or_else(|| Arc::new(tokio::sync::Mutex::new(None)));
    let event = Arc::new(super::tauri_sync_event::TauriSyncEvent {
        app: app.clone(),
        config_path: config_path.clone(),
        sync_tx,
        offline_notified: std::sync::atomic::AtomicBool::new(false),
        connected: connected.unwrap_or_default(),
        active_peer: Arc::new(tokio::sync::Mutex::new(None)),
        bridge: super::tauri_sync_event::TauriSyncEvent::bridge_for(&app),
        one_time_share: one_time_share
            .unwrap_or_else(|| Arc::new(std::sync::atomic::AtomicBool::new(false))),
        rpc_pending: rpc_pending
            .unwrap_or_else(|| Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new()))),
    });

    let mut transport = MeshTransport::new(
        room_id,
        is_initiator,
        signaling_url,
        config_path,
        device_id,
        device_name,
        models_enabled,
        event,
    );

    // Let any connected peer issue read-only RPC (list_files etc.) so a paired
    // device can mirror/stream the host library. Mutations stay blocked by the
    // ReadOnly tier. (#mirror)
    transport = transport.with_share_mode(siegu_core::rpc::ShareMode::ReadOnly);

    if let Some(ext) = external_tx {
        transport = transport.with_external_tx(ext);
    }

    transport
}
