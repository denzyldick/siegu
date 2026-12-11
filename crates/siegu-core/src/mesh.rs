use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;

use crate::database::{Database, ImportedPhoto, PersonSharePush, PhotoSyncInfo};
use crate::sync_transport::{
    cleanup_sync_temp, resolve_sync_target_dir, sanitize_filename, sync_temp_dir,
};

/// Shared view-only session state. One mesh session can be active at a
/// time, so a process-global registry is sufficient.
fn view_state() -> &'static crate::view_only::ViewOnlyState {
    crate::view_only::state()
}

pub const PROTOCOL_VERSION: u8 = 2;
pub const MAX_MESH_DEVICES: usize = 5;

/// Max raw file bytes carried in a single `FileChunk` payload. Base64 inflates
/// 4/3, so a chunk this size serializes to ~43.8 KB — safely under the SCTP max
/// message size. (When chunks were a JSON number array they inflated ~4 chars/
/// byte, which forced 14 KB; doubling the payload now cuts message count ~2.3x.)
pub const FILE_CHUNK_PAYLOAD: usize = 32768;

/// Serialized-byte budget for a single sync message. The WebRTC data channel
/// rejects messages larger than the negotiated SCTP max message size (65536 by
/// default), so anything that could grow past that — like a photo manifest for a
/// large library — must be split into chunks below this budget.
pub const SYNC_MESSAGE_BUDGET: usize = 48000;
/// Hard ceiling for a single message on the wire. The receiver's read buffer is
/// `u16::MAX` bytes; a message at or above that makes the peer error out and
/// close the data channel, aborting the whole sync. Keep well below it.
pub const MAX_DATA_CHANNEL_MSG_SIZE: usize = 60000;
pub const MAX_BUFFERED_BYTES: usize = 1_000_000;
pub const MAX_RETRY_ATTEMPTS: u32 = 3;
pub const RETRY_BACKOFF_MS: u64 = 500;
pub const BACKPRESSURE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SyncPhase {
    #[default]
    Idle,
    Syncing,
    /// Browsing a peer's library without writing anything.
    ViewOnly,
    Completed,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyncProgress {
    pub device_id: String,
    pub status: String,
    #[serde(default)]
    pub phase: SyncPhase,
    pub progress: f32,
    pub bytes_per_second: u64,
    pub items_completed: usize,
    pub items_total: usize,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SyncMessage {
    /// Transport liveness probe (#heartbeat). The receiver answers with
    /// `Pong` so a stale-but-"connected" link can be detected and torn down
    /// instead of appearing alive for minutes.
    Ping,
    /// Reply to `Ping`. Carries no payload; its arrival resets the sender's
    /// link-liveness watchdog.
    Pong,
    ManifestRequest,
    ManifestResponse {
        photos: Vec<PhotoSyncInfo>,
        #[serde(default)]
        more: bool,
    },
    FileRequest {
        id: String,
    },
    FileHeader {
        id: String,
        filename: String,
        relative_path: String,
        size: u64,
        checksum: String,
        created: String,
        latitude: Option<f64>,
        longitude: Option<f64>,
        objects: String,
        faces: String,
        caption: Option<String>,
        aesthetics_score: Option<f64>,
        #[serde(default)]
        encoded: String,
        /// Receiver hint: this transfer re-materializes an evicted
        /// original, so the quota gate is bypassed and view_only is cleared.
        #[serde(default)]
        restore: bool,
    },
    FileChunk {
        id: String,
        index: u32,
        /// Base64 on the wire, exactly like `ViewMedia.data`: the Vec<u8> as a
        /// serde_json number array would inflate ~3.9x and, for the bulk of
        /// every library transfer, cost the peer ~4x the real file bytes.
        #[serde(with = "base64_bytes")]
        data: Vec<u8>,
    },
    FileEnd {
        id: String,
        checksum: String,
    },
    SyncFile {
        photo: PhotoSyncInfo,
    },
    StartSync,
    CatchUp,
    PeerProgress {
        status: String,
        #[serde(default)]
        phase: SyncPhase,
        progress: f32,
        items_completed: usize,
        items_total: usize,
    },
    /// One-shot announcement of this device's full library size so the peer's
    /// linked-devices page can show real totals instead of per-session counts.
    PeerLibraryStats {
        photo_count: i64,
        video_count: i64,
        /// This device's own storage usage/cap (bytes) so each peer can show
        /// real free-space numbers for the other device (#storage). Defaults
        /// keep old peers interoperable when these fields are absent.
        #[serde(default)]
        storage_used: u64,
        #[serde(default)]
        storage_capacity: u64,
    },
    MetadataUpdate {
        photo_id: String,
        caption: Option<String>,
        aesthetics_score: Option<f64>,
        indexed: i32,
        #[serde(default)]
        deleted_at: Option<String>,
    },
    VersionNegotiate {
        version: u8,
        device_id: String,
        device_name: String,
        os: String,
        models_enabled: Vec<String>,
    },
    VersionReject {
        reason: String,
    },
    /// Viewer asks to browse the peer's library without any writes.
    EnterViewOnly,
    /// Guest asks to browse one shared album only. The manifest is
    /// scoped to album members and every media request is membership-checked.
    EnterAlbumShare {
        #[serde(default)]
        album_id: String,
    },
    /// Chunked manifest of the sharer's library, sent to a view-only client.
    ViewOnlyManifest {
        photos: Vec<PhotoSyncInfo>,
        #[serde(default)]
        more: bool,
    },
    /// View-only client requests media for one photo. Thumbnails stream back
    /// as a direct `ViewMedia` reply; originals reuse FileHeader/Chunk/End.
    FetchMediaRequest {
        id: String,
        #[serde(default)]
        thumbnail: bool,
        ///: the requester wants the original re-materialized locally
        /// (quota gate bypassed on their side, view_only cleared).
        #[serde(default)]
        restore: bool,
    },
    /// Sharer replies with directly-served bytes (thumbnails) for one photo.
    /// `data` is base64 on the wire: a JSON number array would inflate ~3.9x
    /// and blow the data-channel message limit for even modest thumbnails.
    ViewMedia {
        id: String,
        mime: String,
        #[serde(with = "base64_bytes")]
        data: Vec<u8>,
    },
    /// Generic RPC envelope: the browser guest invokes the same
    /// `do_*` business functions the Tauri app calls, without a local
    /// backend. One variant covers every command; results come back as
    /// JSON values so the payload schema stays owned by the command.
    CommandRequest {
        id: u64,
        name: String,
        #[serde(default)]
        payload: serde_json::Value,
    },
    /// Reply to a CommandRequest. Exactly one of `result`/`error` is set.
    /// Errors are plain strings: safe to log, cheap to render.
    CommandResponse {
        id: u64,
        ok: bool,
        #[serde(default)]
        result: Option<serde_json::Value>,
        #[serde(default)]
        error: Option<String>,
    },
}

/// Serde adapter: `Vec<u8>` <-> base64 string.
mod base64_bytes {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &Vec<u8>, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(deserializer)?;
        STANDARD
            .decode(s.as_bytes())
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone)]
pub struct OutgoingFile {
    pub id: String,
    pub path: String,
    pub relative_path: String,
    pub created: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub objects: String,
    pub faces: String,
    pub caption: Option<String>,
    pub aesthetics_score: Option<f64>,
    pub encoded: String,
    /// hint carried in FileHeader so the receiver can bypass its quota
    /// gate and clear the view_only flag once the bytes land.
    pub restore: bool,
}

pub struct IncomingFile {
    pub id: String,
    pub filename: String,
    pub relative_path: String,
    pub size: u64,
    pub received: u64,
    pub checksum: String,
    pub created: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub objects: String,
    pub faces: String,
    pub caption: Option<String>,
    pub aesthetics_score: Option<f64>,
    pub encoded: String,
    /// None when receiving in metadata-only mode: the device is over
    /// its storage cap, so chunks are discarded and only the DB row (with
    /// thumbnail) is kept, marked view_only.
    pub file: Option<tokio::fs::File>,
    /// True for on-demand re-fetches of an evicted item: bypasses the
    /// quota gate and clears view_only once materialized.
    pub restore: bool,
}

pub trait SyncEvent: Send + Sync {
    fn on_state_change(&self, state: &str);
    fn on_log(&self, message: &str);
    fn on_sync_progress(&self, progress: SyncProgress);
    fn on_photo_received(&self, photo_id: String, path: String);
    fn on_sync_error(&self, error: String);
    fn on_peer_connected(
        &self,
        peer_id: String,
        peer_name: String,
        peer_os: String,
        models_enabled: Vec<String>,
        protocol_version: u8,
    );
    fn on_peer_disconnected(&self, peer_id: String);
    /// Called when the connected peer drops off (transport failure / explicit leave).
    fn on_peer_offline(&self) {}
    /// Called when the peer announces its full library size (photo, video).
    fn on_peer_library_stats(
        &self,
        _photo_count: i64,
        _video_count: i64,
        _storage_used: u64,
        _storage_capacity: u64,
    ) {
    }
    /// Called once when a view-only peer finishes receiving our manifest
    /// chunks: the UI builds an ephemeral read-only gallery from it.
    fn on_view_manifest(&self, _photos: &[PhotoSyncInfo]) {}
    /// Called when a guest enters an album share (#share). Lets the host
    /// notify the sharer and record a per-album view.
    fn on_album_viewed(&self, _album_id: &str, _album_name: &str) {}
    /// Called when the connected peer answers one of our CommandRequests
    ///. Default no-op; drivers/clients override to await results.
    fn on_command_response(
        &self,
        _id: u64,
        _ok: bool,
        _result: Option<&serde_json::Value>,
        _error: Option<&str>,
    ) {
    }
    fn on_device_registered(&self, db: &Database);
    fn on_metadata_updated(
        &self,
        photo_id: &str,
        caption: Option<&str>,
        aesthetics_score: Option<f64>,
    );
    fn get_config_path(&self) -> String;
    fn get_sync_path(&self) -> Option<String>;
    fn get_directories(&self) -> Vec<String>;
}

pub struct MeshManager {
    pub room_id: String,
    pub is_initiator: bool,
    pub signaling_url: String,
    pub config_path: String,
    pub sync_tx: Arc<Mutex<Option<tokio::sync::mpsc::UnboundedSender<SyncMessage>>>>,
}

impl MeshManager {
    pub fn new(
        room_id: String,
        is_initiator: bool,
        signaling_url: String,
        config_path: String,
    ) -> Self {
        Self {
            room_id,
            is_initiator,
            signaling_url,
            config_path,
            sync_tx: Arc::new(Mutex::new(None)),
        }
    }

    pub fn compute_relative_path(absolute_path: &str, known_dirs: &[String]) -> String {
        let path = Path::new(absolute_path);
        for dir in known_dirs {
            if let Ok(relative) = path.strip_prefix(dir) {
                return relative.to_string_lossy().to_string();
            }
        }
        path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unknown".to_string())
    }

    pub async fn compute_file_checksum(
        path: &Path,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        use sha2::{Digest, Sha256};
        let mut file = tokio::fs::File::open(path).await?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let n = file.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }

    pub fn compute_data_checksum(data: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(data);
        format!("{:x}", hasher.finalize())
    }

    pub async fn send_sync_message(
        dc: &Arc<webrtc::data_channel::RTCDataChannel>,
        msg: &SyncMessage,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let json = serde_json::to_string(msg)?;
        dc.send(&bytes::Bytes::from(json)).await?;
        Ok(())
    }

    /// Serialized size of a message, or `usize::MAX` if serialization fails.
    fn serialized_len(msg: &SyncMessage) -> usize {
        serde_json::to_string(msg)
            .map(|s| s.len())
            .unwrap_or(usize::MAX)
    }

    /// Build a `FileHeader` message whose serialized size stays under the data
    /// channel ceiling. Face crops (`faces` entries carry base64 JPEGs that can
    /// exceed 64KiB on their own) are trimmed first, then the thumbnail, so a
    /// single oversized header can never take the whole channel down. Returns
    /// the message and whether anything was trimmed.
    #[allow(clippy::too_many_arguments)]
    fn fit_file_header(
        id: String,
        filename: String,
        relative_path: String,
        size: u64,
        checksum: String,
        created: String,
        latitude: Option<f64>,
        longitude: Option<f64>,
        objects: String,
        mut faces: String,
        caption: Option<String>,
        aesthetics_score: Option<f64>,
        encoded: String,
        restore: bool,
    ) -> (SyncMessage, bool) {
        let build = |faces: &str, encoded: &str| SyncMessage::FileHeader {
            id: id.clone(),
            filename: filename.clone(),
            relative_path: relative_path.clone(),
            size,
            checksum: checksum.clone(),
            created: created.clone(),
            latitude,
            longitude,
            objects: objects.clone(),
            faces: faces.to_string(),
            caption: caption.clone(),
            aesthetics_score,
            encoded: encoded.to_string(),
            restore,
        };

        let msg = build(&faces, &encoded);
        if Self::serialized_len(&msg) < MAX_DATA_CHANNEL_MSG_SIZE {
            return (msg, false);
        }

        // Trim the bulky face crops first (they are the largest field).
        faces = Self::strip_face_crops(&faces);
        let msg = build(&faces, &encoded);
        if Self::serialized_len(&msg) < MAX_DATA_CHANNEL_MSG_SIZE {
            return (msg, true);
        }

        // Still too big (e.g. a large thumbnail): drop it too.
        (build(&faces, ""), true)
    }

    /// Re-serialize a `faces` JSON array, blanking the `encoded` field (the
    /// base64 face crop) while keeping face ids, crop paths and person ids.
    fn strip_face_crops(faces_json: &str) -> String {
        let trimmed: Vec<serde_json::Value> = serde_json::from_str(faces_json)
            .ok()
            .and_then(|v: serde_json::Value| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|mut face| {
                face["encoded"] = serde_json::Value::String(String::new());
                face
            })
            .collect();
        serde_json::to_string(&trimmed).unwrap_or_else(|_| "[]".to_string())
    }

    /// Split a manifest into chunks, each serializing to less than the data
    /// channel's max message size. Returns (chunk, more).
    pub fn split_manifest_chunks(photos: Vec<PhotoSyncInfo>) -> Vec<(Vec<PhotoSyncInfo>, bool)> {
        let mut chunks = Vec::new();
        let mut remaining = photos.into_iter().peekable();
        loop {
            let mut chunk = Vec::new();
            let mut bytes = 0usize;
            while let Some(photo) = remaining.peek() {
                let approx = serde_json::to_string(photo).map(|s| s.len()).unwrap_or(256);
                if !chunk.is_empty() && bytes + approx > SYNC_MESSAGE_BUDGET {
                    break;
                }
                bytes += approx;
                chunk.push(photo.clone());
                remaining.next();
            }
            let more = remaining.peek().is_some();
            chunks.push((chunk, more));
            if !more {
                return chunks;
            }
        }
    }

    /// Send a photo manifest as a series of `ManifestResponse` messages, each
    /// staying below the data channel's max message size. The last message has
    /// `more: false` so the receiver knows the manifest is complete.
    pub async fn send_manifest_response(
        dc: &Arc<webrtc::data_channel::RTCDataChannel>,
        photos: Vec<PhotoSyncInfo>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        for (chunk, more) in Self::split_manifest_chunks(photos) {
            Self::send_sync_message(
                dc,
                &SyncMessage::ManifestResponse {
                    photos: chunk,
                    more,
                },
            )
            .await?;
        }
        Ok(())
    }

    /// Chunked manifest for a view-only client: metadata only, no
    /// counters or sync state involved.
    pub async fn send_manifest_view_only(
        dc: &Arc<webrtc::data_channel::RTCDataChannel>,
        photos: Vec<PhotoSyncInfo>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Guests never render face crops; blank the base64 `encoded` on every
        // face to avoid shipping megabytes of useless JPEG data per album.
        let photos: Vec<PhotoSyncInfo> = photos
            .into_iter()
            .map(|mut p| {
                p.faces = Self::strip_face_crops(&p.faces);
                p
            })
            .collect();
        for (chunk, more) in Self::split_manifest_chunks(photos) {
            Self::send_sync_message(
                dc,
                &SyncMessage::ViewOnlyManifest {
                    photos: chunk,
                    more,
                },
            )
            .await?;
        }
        Ok(())
    }

    pub async fn send_file_with_retry(
        dc: Arc<webrtc::data_channel::RTCDataChannel>,
        outgoing: OutgoingFile,
        event: Arc<dyn SyncEvent>,
        items_completed: &Arc<std::sync::atomic::AtomicUsize>,
        items_total: &Arc<std::sync::atomic::AtomicUsize>,
        mirror_completed: &Arc<std::sync::atomic::AtomicUsize>,
        mirror_total: &Arc<std::sync::atomic::AtomicUsize>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut last_err = None;
        for attempt in 0..MAX_RETRY_ATTEMPTS {
            match Self::send_file_inner(
                &dc,
                &outgoing,
                event.as_ref(),
                items_completed,
                items_total,
                mirror_completed,
                mirror_total,
                true,
            )
            .await
            {
                Ok(()) => return Ok(()),
                Err(e) => {
                    event.on_log(&format!(
                        "File send attempt {}/{} failed for {}: {}",
                        attempt + 1,
                        MAX_RETRY_ATTEMPTS,
                        outgoing.id,
                        e
                    ));
                    last_err = Some(e);
                    if attempt < MAX_RETRY_ATTEMPTS - 1 {
                        tokio::time::sleep(std::time::Duration::from_millis(
                            RETRY_BACKOFF_MS * (attempt as u64 + 1),
                        ))
                        .await;
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| "Send failed after retries".into()))
    }

    /// Stream one file over the data channel. `track_progress` gates batch
    /// counter emissions: sync transfers report progress; on-demand view-only
    /// reads must stay silent (a friend browsing should not move our k/N).
    #[allow(clippy::too_many_arguments)]
    async fn send_file_inner(
        dc: &Arc<webrtc::data_channel::RTCDataChannel>,
        outgoing: &OutgoingFile,
        event: &dyn SyncEvent,
        items_completed: &Arc<std::sync::atomic::AtomicUsize>,
        items_total: &Arc<std::sync::atomic::AtomicUsize>,
        mirror_completed: &Arc<std::sync::atomic::AtomicUsize>,
        mirror_total: &Arc<std::sync::atomic::AtomicUsize>,
        track_progress: bool,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let photo_id = outgoing.id.clone();
        let path = Path::new(&outgoing.path);
        if !path.exists() {
            return Err(format!("File not found: {}", outgoing.path).into());
        }

        // Batch counters are per-direction: the local pair tracks files this
        // side pulls from the peer, the mirror pair mirrors the batch the peer
        // pulls from us (arriving via PeerProgress). The UI shows their sum so
        // concurrent opposite-direction transfers compose into one k/N.
        let counters = || {
            (
                items_completed.load(std::sync::atomic::Ordering::SeqCst)
                    + mirror_completed.load(std::sync::atomic::Ordering::SeqCst),
                items_total.load(std::sync::atomic::Ordering::SeqCst)
                    + mirror_total.load(std::sync::atomic::Ordering::SeqCst),
            )
        };

        let mut file = tokio::fs::File::open(path).await?;
        let metadata = file.metadata().await?;
        let size = metadata.len();
        let filename = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        // Surface the per-file start event immediately (before the thumbnail
        // pass) so the UI shows the next file without waiting on a decode.
        // Counters ride along so batch progress in the UI never resets to 0/0.
        if track_progress {
            let (completed, total) = counters();
            event.on_sync_progress(SyncProgress {
                device_id: "peer".to_string(),
                status: format!("Sending {filename}"),
                phase: SyncPhase::Syncing,
                progress: 0.0,
                bytes_per_second: 0,
                items_completed: completed,
                items_total: total,
                filename: Some(filename.clone()),
                thumbnail: None,
            });
        }

        // Generate a missing thumbnail here (on the send path) so the peer's
        // FileHeader always carries one, then surface it to the local UI and
        // cache it in the DB so later transfers of the same photo are instant.
        let encoded = if outgoing.encoded.is_empty() {
            let thumb = crate::thumbnail::generate_thumbnail(&outgoing.path).unwrap_or_default();
            if !thumb.is_empty() {
                if track_progress {
                    let (completed, total) = counters();
                    event.on_sync_progress(SyncProgress {
                        device_id: "peer".to_string(),
                        status: format!("Sending {filename}"),
                        phase: SyncPhase::Syncing,
                        progress: 0.0,
                        bytes_per_second: 0,
                        items_completed: completed,
                        items_total: total,
                        filename: Some(filename.clone()),
                        thumbnail: Some(thumb.clone()),
                    });
                }
                // Thumbnail caching is best-effort: a corrupt library
                // must not abort the file transfer.
                match Database::open(&event.get_config_path()) {
                    Ok(db) => {
                        db.update_photo_thumbnail(&photo_id, &thumb);
                    }
                    Err(e) => event.on_log(&format!(
                        "WARN could not open database to cache thumbnail for {filename}: {e}"
                    )),
                }
            }
            thumb
        } else {
            outgoing.encoded.clone()
        };

        let checksum = Self::compute_file_checksum(path).await?;

        let (header, trimmed) = Self::fit_file_header(
            photo_id.clone(),
            filename.clone(),
            outgoing.relative_path.clone(),
            size,
            checksum.clone(),
            outgoing.created.clone(),
            outgoing.latitude,
            outgoing.longitude,
            outgoing.objects.clone(),
            outgoing.faces.clone(),
            outgoing.caption.clone(),
            outgoing.aesthetics_score,
            encoded.clone(),
            outgoing.restore,
        );
        if trimmed {
            event.on_log(&format!(
                "WARN trimmed oversized FileHeader for {filename} (face crops/thumbnail dropped)"
            ));
        }
        Self::send_sync_message(dc, &header).await?;

        let mut buffer = vec![0u8; FILE_CHUNK_PAYLOAD];
        let mut total_sent = 0u64;
        let mut chunk_index = 0u32;
        loop {
            let n = file.read(&mut buffer).await?;
            if n == 0 {
                break;
            }

            Self::send_sync_message(
                dc,
                &SyncMessage::FileChunk {
                    id: photo_id.clone(),
                    index: chunk_index,
                    data: buffer[..n].to_vec(),
                },
            )
            .await?;

            chunk_index += 1;
            total_sent += n as u64;

            // `progress` carries the overall batch percentage so every UI
            // surface moves monotonically; per-file byte detail lives only in
            // the status text.
            if track_progress {
                let (completed, total) = counters();
                let batch_progress = if total > 0 {
                    (completed as f32 / total as f32) * 100.0
                } else {
                    (total_sent as f32 / size as f32) * 100.0
                };
                event.on_sync_progress(SyncProgress {
                    device_id: "peer".to_string(),
                    status: format!("Sending {filename}"),
                    phase: SyncPhase::Syncing,
                    progress: batch_progress,
                    bytes_per_second: 0,
                    items_completed: completed,
                    items_total: total,
                    filename: None,
                    thumbnail: None,
                });
            }

            let buffer_wait_start = std::time::Instant::now();
            while dc.buffered_amount().await > MAX_BUFFERED_BYTES {
                if buffer_wait_start.elapsed() > BACKPRESSURE_TIMEOUT {
                    return Err(format!(
                        "Peer stopped reading data channel after {}",
                        BACKPRESSURE_TIMEOUT.as_secs_f32()
                    )
                    .into());
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }

        if let Err(e) = Self::send_sync_message(
            dc,
            &SyncMessage::FileEnd {
                id: photo_id.clone(),
                checksum: checksum.clone(),
            },
        )
        .await
        {
            event.on_log(&format!("Error sending FileEnd: {e}"));
            return Err(e);
        }

        if track_progress {
            event.on_sync_progress(SyncProgress {
                device_id: "peer".to_string(),
                status: format!("Finished sending {filename}"),
                phase: SyncPhase::Syncing,
                progress: {
                    let (completed, total) = counters();
                    if total > 0 {
                        (completed as f32 / total as f32) * 100.0
                    } else {
                        100.0
                    }
                },
                bytes_per_second: 0,
                items_completed: counters().0,
                items_total: counters().1,
                filename: Some(filename.clone()),
                thumbnail: Some(encoded.clone()),
            });
        }

        event.on_log(&format!("File {filename} sent over"));

        Ok(())
    }
}

/// The shared state for one sync session (one data channel = one peer).
/// Bundling the handles `handle_sync_message` needs lets the inbound
/// dispatcher own them in a worker task instead of threading seventeen
/// parameters through every call site.
pub struct SyncSession {
    pub dc: Arc<webrtc::data_channel::RTCDataChannel>,
    pub incoming_files: Arc<Mutex<HashMap<String, IncomingFile>>>,
    pub pending_manifest: Arc<tokio::sync::Mutex<Vec<PhotoSyncInfo>>>,
    pub transfer_semaphore: Arc<tokio::sync::Semaphore>,
    pub config_path: String,
    pub event: Arc<dyn SyncEvent>,
    pub items_completed: Arc<std::sync::atomic::AtomicUsize>,
    pub items_total: Arc<std::sync::atomic::AtomicUsize>,
    pub mirror_completed: Arc<std::sync::atomic::AtomicUsize>,
    pub mirror_total: Arc<std::sync::atomic::AtomicUsize>,
    pub pending_view_manifest: Arc<tokio::sync::Mutex<Vec<PhotoSyncInfo>>>,
    pub share_mode: Option<crate::rpc::ShareMode>,
    pub session_scope: Arc<tokio::sync::Mutex<Option<crate::view_only::AlbumScope>>>,
    pub items_failed: Arc<std::sync::atomic::AtomicUsize>,
    pub retries: Arc<tokio::sync::Mutex<HashMap<String, u32>>>,
    pub peer_device_id: Arc<tokio::sync::Mutex<Option<String>>>,
    pub storage_cache: Arc<tokio::sync::Mutex<StorageQuotaCache>>,
}

impl SyncSession {
    /// How many inbound messages may wait for the worker. Past that the
    /// data-channel read loop backpressures (see `spawn_dispatcher`)
    /// instead of growing memory without bound.
    const DISPATCH_QUEUE_LEN: usize = 256;

    /// Spawn the inbound dispatcher worker for this session and return the
    /// sender the data-channel `on_message` closure enqueues into.
    ///
    /// webrtc-rs awaits each `on_message` handler inline in its read loop,
    /// so a heavy arm (manifest compare, file import) used to block every
    /// later message on the channel — including Ping/Pong liveness — until
    /// it returned. The dispatcher keeps the read loop free: the closure
    /// only parses and enqueues (Ping/Pong are answered inline there), and
    /// one worker task drains the queue in arrival order. A single FIFO
    /// worker preserves the ordering the arms rely on (manifest chunks
    /// accumulate in order, file chunks append in order, FileEnd follows
    /// its chunks); spawning one task per message would break all three.
    /// When the data channel is dropped its closure (and this sender with
    /// it) is dropped, the receiver closes, and the worker exits.
    pub fn spawn_dispatcher(self: &Arc<Self>) -> tokio::sync::mpsc::Sender<SyncMessage> {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<SyncMessage>(Self::DISPATCH_QUEUE_LEN);
        let session = Arc::clone(self);
        tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                MeshManager::handle_sync_message(&session, msg).await;
            }
        });
        tx
    }
}

/// Per-session cache for the storage quota check.
///
/// `check_storage_quota` used to re-open the database, walk the sync and
/// temp directories, and `canonicalize` + `stat` every photo in the
/// library — once per incoming file. On a 50k-photo library that is 50k
/// syscalls per file header. One data channel = one session, so one cache
/// per session is enough: the first check does the full walk, later checks
/// reuse it, and received files / evictions adjust the cached total
/// directly. The cache refreshes from disk at most once every
/// `REFRESH_INTERVAL`, so outside changes (deletes, other sessions) are
/// picked up with bounded staleness. Quota enforcement is a soft guard
/// against filling the disk; a slightly stale total is acceptable, and a
/// real write still fails loudly if the disk is actually full.
pub struct StorageQuotaCache {
    used_bytes: u64,
    quota_bytes: u64,
    refreshed_at: Option<std::time::Instant>,
    refreshes: u64,
}

impl StorageQuotaCache {
    /// How often the cached total is re-measured from disk.
    const REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

    pub fn new() -> Self {
        Self {
            used_bytes: 0,
            quota_bytes: 0,
            refreshed_at: None,
            refreshes: 0,
        }
    }

    /// Check whether adding `additional_bytes` would exceed the quota,
    /// refreshing the cached total from disk when it is stale.
    pub fn check_exceeded(&mut self, config_path: &str, additional_bytes: u64) -> bool {
        self.refresh_if_stale(config_path);
        self.used_bytes.saturating_add(additional_bytes) > self.quota_bytes
    }

    /// Account for a file that just landed on disk, without a disk walk.
    /// A refresh replaces (never adds to) the cached total, so this can
    /// only overcount briefly when a refresh lands mid-transfer — the safe
    /// direction for a quota guard — and the next refresh corrects it.
    pub fn note_received(&mut self, bytes: u64) {
        self.used_bytes = self.used_bytes.saturating_add(bytes);
    }

    /// Account for bytes freed by eviction, without a disk walk.
    pub fn note_freed(&mut self, bytes: u64) {
        self.used_bytes = self.used_bytes.saturating_sub(bytes);
    }

    /// How many disk walks this cache has done (one per refresh). Used by
    /// tests to prove the per-session walk happens once.
    pub fn refresh_count(&self) -> u64 {
        self.refreshes
    }

    fn refresh_if_stale(&mut self, config_path: &str) {
        let stale = match self.refreshed_at {
            None => true,
            Some(at) => at.elapsed() >= Self::REFRESH_INTERVAL,
        };
        if !stale {
            return;
        }
        // Fail closed like check_storage_quota: with no readable database
        // the usage is unknown, so report the quota as exceeded.
        match Self::measure(config_path) {
            Some((used, quota)) => {
                self.used_bytes = used;
                self.quota_bytes = quota;
            }
            None => {
                self.used_bytes = u64::MAX;
                self.quota_bytes = 0;
            }
        }
        self.refreshed_at = Some(std::time::Instant::now());
        self.refreshes += 1;
    }

    /// Measure (used, quota) from disk, or `None` when the database cannot
    /// be opened. The probe open is once per refresh, not once per file;
    /// the two measurements re-open internally, which is acceptable at
    /// that rate.
    fn measure(config_path: &str) -> Option<(u64, u64)> {
        Database::open(config_path).ok()?;
        Some((
            MeshManager::get_total_storage_used(config_path),
            MeshManager::get_storage_quota(config_path),
        ))
    }
}

impl MeshManager {
    pub async fn handle_sync_message(session: &SyncSession, msg: SyncMessage) {
        // Bind the session's shared state to the names the arms use, so the
        // body below is unchanged from the seventeen-parameter version.
        let dc = &session.dc;
        let incoming_files = &session.incoming_files;
        let pending_manifest = &session.pending_manifest;
        let transfer_semaphore = &session.transfer_semaphore;
        let config_path = session.config_path.as_str();
        let event = Arc::clone(&session.event);
        let items_completed = &session.items_completed;
        let items_total = &session.items_total;
        let mirror_completed = &session.mirror_completed;
        let mirror_total = &session.mirror_total;
        let pending_view_manifest = &session.pending_view_manifest;
        let share_mode = session.share_mode;
        let session_scope = &session.session_scope;
        let items_failed = &session.items_failed;
        let retries = &session.retries;
        let peer_device_id = &session.peer_device_id;
        let storage_cache = &session.storage_cache;
        match msg {
            // Liveness probes never enter the sync pipeline: a Ping is
            // answered immediately, a Pong just keeps the link warm.
            SyncMessage::Ping => {
                let _ = Self::send_sync_message(dc, &SyncMessage::Pong).await;
            }
            SyncMessage::Pong => {}
            SyncMessage::ManifestRequest => {
                event.on_log("DEBUG handle ManifestRequest");
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_sync_error(format!(
                            "Could not open database to answer manifest request: {e}"
                        ));
                        return;
                    }
                };
                // Announce our full library size so the peer's linked-devices
                // page can show real totals for this device.
                let (photo_count, video_count) = db.get_media_counts();
                let storage_used = Self::get_total_storage_used(config_path);
                let storage_capacity = Self::get_storage_quota(config_path);
                let _ = Self::send_sync_message(
                    dc,
                    &SyncMessage::PeerLibraryStats {
                        photo_count,
                        video_count,
                        storage_used,
                        storage_capacity,
                    },
                )
                .await;
                let photos = db.get_photo_sync_info();
                if let Err(e) = Self::send_manifest_response(dc, photos).await {
                    event.on_log(&format!("ERROR sending manifest response: {e}"));
                }
                event.on_log("DEBUG sent ManifestResponse (chunked)");
                // Person-based live sharing (#17): the manifest exchange
                // just completed — drain again so photos queued while the
                // recipient was offline (or indexed during the exchange)
                // flow on this connect instead of waiting for the next one.
                if let Some(recipient) = peer_device_id.lock().await.clone() {
                    Self::drain_person_shares(dc, config_path, &recipient, share_mode, &event)
                        .await;
                }
            }
            SyncMessage::ManifestResponse { photos, more } => {
                if view_state()
                    .serving_view_only
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    // A view-only guest feeding us a manifest would turn this
                    // side into a puller that writes files. Never.
                    event.on_log("DEBUG ignoring ManifestResponse from view-only peer");
                    return;
                }
                let chunk_len = photos.len();
                let mut pending = pending_manifest.lock().await;

                // Cap manifest accumulation to prevent OOM on large libraries.
                const MAX_MANIFEST_ENTRIES: usize = 1_000_000;
                if pending.len() + photos.len() > MAX_MANIFEST_ENTRIES {
                    event.on_sync_error(format!(
                        "Manifest exceeded {} entries ({}+{}), aborting sync",
                        MAX_MANIFEST_ENTRIES,
                        pending.len(),
                        photos.len()
                    ));
                    pending.clear();
                    return;
                }

                pending.extend(photos);
                event.on_log(&format!(
                    "DEBUG handle ManifestResponse chunk with {} photos (more={more}, total={})",
                    chunk_len,
                    pending.len()
                ));
                if more {
                    return;
                }
                let photos = std::mem::take(&mut *pending);
                drop(pending);
                event.on_log(&format!(
                    "DEBUG manifest complete, comparing {} photos",
                    photos.len()
                ));
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_sync_error(format!(
                            "Could not open database to compare manifest: {e}"
                        ));
                        return;
                    }
                };
                let my_manifest = db.get_photo_sync_info();
                // Membership-check against a HashSet instead of an O(n) scan per
                // peer photo: a large library would otherwise do n*m id
                // comparisons on every sync/reconnect.
                let local_ids: HashSet<&str> = my_manifest.iter().map(|p| p.id.as_str()).collect();
                let mut to_request = Vec::new();
                for peer_photo in &photos {
                    if !local_ids.contains(peer_photo.id.as_str()) {
                        to_request.push(peer_photo.id.clone());
                    }
                }

                if !to_request.is_empty() {
                    let total = to_request.len();
                    items_total.store(total, std::sync::atomic::Ordering::SeqCst);
                    items_completed.store(0, std::sync::atomic::Ordering::SeqCst);

                    // Numeric fields carry the combined k/N (local batch plus
                    // whatever the peer's batch already reports) so the UI
                    // never regresses while both directions run concurrently.
                    let combined_completed = items_completed
                        .load(std::sync::atomic::Ordering::SeqCst)
                        + mirror_completed.load(std::sync::atomic::Ordering::SeqCst);
                    let combined_total =
                        total + mirror_total.load(std::sync::atomic::Ordering::SeqCst);

                    event.on_sync_progress(SyncProgress {
                        device_id: "peer".to_string(),
                        status: format!("Syncing {total} new files"),
                        phase: SyncPhase::Syncing,
                        progress: 0.0,
                        bytes_per_second: 0,
                        items_completed: combined_completed,
                        items_total: combined_total,
                        filename: None,
                        thumbnail: None,
                    });

                    let _ = Self::send_sync_message(
                        dc,
                        &SyncMessage::PeerProgress {
                            status: format!("Peer needs {total} files"),
                            phase: SyncPhase::Syncing,
                            progress: 0.0,
                            items_completed: 0,
                            items_total: total,
                        },
                    )
                    .await;

                    for id in to_request {
                        let _ = Self::send_sync_message(dc, &SyncMessage::FileRequest { id }).await;
                    }
                } else {
                    // Only declare "Up to date" when the peer's own pull batch
                    // (mirrored here) is not still in flight.
                    let mirror_done = {
                        let (mc, mt) = (
                            mirror_completed.load(std::sync::atomic::Ordering::SeqCst),
                            mirror_total.load(std::sync::atomic::Ordering::SeqCst),
                        );
                        mt == 0 || mc >= mt
                    };
                    if mirror_done {
                        event.on_sync_progress(SyncProgress {
                            device_id: "peer".to_string(),
                            status: "Up to date".to_string(),
                            phase: SyncPhase::Completed,
                            progress: 100.0,
                            bytes_per_second: 0,
                            items_completed: mirror_completed
                                .load(std::sync::atomic::Ordering::SeqCst),
                            items_total: mirror_total.load(std::sync::atomic::Ordering::SeqCst),
                            filename: None,
                            thumbnail: None,
                        });
                    }
                }
            }
            SyncMessage::FileRequest { id } => {
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_log(&format!(
                            "ERROR FileRequest {id}: could not open database: {e}"
                        ));
                        return;
                    }
                };
                match db.connection.query_row(
                    "SELECT p.location, p.created, p.latitude, p.longitude,
                     (SELECT json_group_array(json_object('class', t.name, 'probability', CAST(pt.probability AS TEXT))) FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id WHERE pt.photo_id = p.id),
                     (SELECT json_group_array(json_object('face_id', face_id, 'crop_path', crop_path, 'encoded', encoded, 'person_id', person_id)) FROM faces WHERE photo_id = p.id),
                     p.caption, p.aesthetics_score, p.encoded
                     FROM photo p WHERE p.id = ?1",
                    [&id],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<f64>>(2)?, row.get::<_, Option<f64>>(3)?, row.get::<_, String>(4).unwrap_or("[]".to_string()), row.get::<_, String>(5).unwrap_or("[]".to_string()), row.get::<_, Option<String>>(6)?, row.get::<_, Option<f64>>(7)?, row.get::<_, String>(8).unwrap_or_default())),
                ) {
                    Ok((path, created, lat, lon, objects, faces, caption, aesthetics_score, encoded)) => {
                        let dirs = event.get_directories();
                        let relative_path = Self::compute_relative_path(&path, &dirs);
                        let dc_send = Arc::clone(dc);
                        let event_arc = Arc::clone(&event);
                        let config_path_clone = config_path.to_string();
                        let id_clone = id.clone();
                        let semaphore = Arc::clone(transfer_semaphore);
                        let completed_task = Arc::clone(items_completed);
                        let total_task = Arc::clone(items_total);
                        let mirror_completed_task = Arc::clone(mirror_completed);
                        let mirror_total_task = Arc::clone(mirror_total);
                        tokio::spawn(async move {
                            let _permit = match semaphore.acquire_owned().await {
                                Ok(p) => {
                                    // Combined k/N: this side serves the
                                    // peer's pull batch, whose canonical
                                    // counters live in the mirror pair.
                                    let (completed, total) = (
                                        completed_task
                                            .load(std::sync::atomic::Ordering::SeqCst)
                                            + mirror_completed_task
                                                .load(std::sync::atomic::Ordering::SeqCst),
                                        total_task.load(std::sync::atomic::Ordering::SeqCst)
                                            + mirror_total_task
                                                .load(std::sync::atomic::Ordering::SeqCst),
                                    );
                                    event_arc.on_sync_progress(SyncProgress {
                                        device_id: "peer".to_string(),
                                        status: "Preparing to send files".to_string(),
                                        phase: SyncPhase::Syncing,
                                        progress: if total > 0 {
                                            (completed as f32 / total as f32) * 100.0
                                        } else {
                                            0.0
                                        },
                                        bytes_per_second: 0,
                                        items_completed: completed,
                                        items_total: total,
                                        filename: None,
                                        thumbnail: None,
                                    });
                                    p
                                }
                                Err(e) => {
                                    event_arc.on_log(&format!(
                                        "DEBUG transfer semaphore closed, skipping {id_clone}: {e}"
                                    ));
                                    return;
                                }
                            };
                            let result = Self::send_file_with_retry(
                                dc_send,
                                OutgoingFile {
                                    id: id_clone.clone(),
                                    path,
                                    relative_path,
                                    created,
                                    latitude: lat,
                                    longitude: lon,
                                    objects,
                                    faces,
                                    caption,
                                    aesthetics_score,
                                    encoded,
                                    restore: false,
                                },
                                Arc::clone(&event_arc),
                                &completed_task,
                                &total_task,
                                &mirror_completed_task,
                                &mirror_total_task,
                            )
                            .await;
                            if result.is_ok() {
                                match Database::open(&config_path_clone) {
                                    Ok(db) => db.clear_sync_needed(&id_clone),
                                    Err(e) => event_arc.on_log(&format!(
                                        "ERROR could not open database to clear sync flag for {id_clone}: {e}"
                                    )),
                                }
                                // No local counter bump here: the requesting
                                // side owns the canonical batch counters and
                                // mirrors them to us via PeerProgress, so both
                                // screens display the exact same k/N.
                            }
                        });
                    }
                    Err(e) => {
                        event.on_log(&format!("ERROR FileRequest {id}: photo lookup failed: {e}"));
                    }
                }
            }
            SyncMessage::FileHeader {
                id,
                filename,
                relative_path,
                size,
                checksum,
                created,
                latitude,
                longitude,
                objects,
                faces,
                caption,
                aesthetics_score,
                encoded,
                restore,
            } => {
                if view_state()
                    .viewing
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    // View-only session: stage an in-memory buffer keyed by
                    // photo id; chunks append and FileEnd verifies+caches.
                    view_state().insert_partial(&id, checksum, sanitize_filename(&filename));
                    return;
                }

                // Storage cap. A restore pull always gets through (the
                // user explicitly asked for this file back); everything else
                // first tries to make room by evicting least-recently-opened
                // peer-received originals. If the cap still can't fit the
                // incoming file, fall back to metadata-only receive: chunks
                // are discarded, but the DB row + thumbnail land so the
                // library stays fully browsable and the item is marked
                // view_only for later on-demand pulls.
                //
                // The quota check runs against the per-session cache
                // (StorageQuotaCache): the direct check re-opened the
                // database and walked the whole library per file header.
                // The lock is held across the check and any eviction so the
                // accounting stays exact; the refresh inside the check
                // already does its walk under it.
                let mut metadata_only = false;
                if !restore {
                    let mut cache = storage_cache.lock().await;
                    if cache.check_exceeded(config_path, size) {
                        let freed = Self::evict_originals(config_path, size);
                        if freed < size {
                            metadata_only = true;
                            event.on_log(&format!(
                                "Storage cap reached: receiving {filename} as view-only metadata"
                            ));
                        } else {
                            cache.note_freed(freed);
                            event.on_log(&format!(
                                "Storage cap: evicted {freed} bytes of older files to fit {filename}"
                            ));
                        }
                    }
                }

                let sanitized = sanitize_filename(&filename);
                let temp_dir = sync_temp_dir(config_path);
                // Key the temp file by photo id (not basename): concurrent
                // transfers (semaphore-limited) can share a basename, and a
                // shared temp path would interleave chunks and fail checksums.
                let save_path = temp_dir.join(sanitize_filename(&id));
                let created_file = if metadata_only {
                    None
                } else {
                    if let Some(parent) = save_path.parent() {
                        if let Err(e) = tokio::fs::create_dir_all(parent).await {
                            event.on_log(&format!(
                                "ERROR could not create sync_temp dir {parent:?} for {filename}: {e}"
                            ));
                        }
                    }
                    match tokio::fs::File::create(&save_path).await {
                        Ok(f) => Some(f),
                        Err(e) => {
                            event.on_sync_error(format!(
                                "Failed to create temp file for {filename}: {e}"
                            ));
                            return;
                        }
                    }
                };
                {
                    let mut incoming = incoming_files.lock().await;
                    incoming.insert(
                        id.clone(),
                        IncomingFile {
                            id,
                            filename: sanitized.clone(),
                            relative_path,
                            size,
                            received: 0,
                            checksum,
                            created,
                            latitude,
                            longitude,
                            objects,
                            faces,
                            caption,
                            aesthetics_score,
                            encoded: encoded.clone(),
                            file: created_file,
                            restore,
                        },
                    );
                }
                if !metadata_only {
                    event.on_sync_progress(SyncProgress {
                        device_id: "peer".to_string(),
                        status: format!("Receiving {sanitized}"),
                        phase: SyncPhase::Syncing,
                        progress: 0.0,
                        bytes_per_second: 0,
                        items_completed: items_completed.load(std::sync::atomic::Ordering::SeqCst)
                            + mirror_completed.load(std::sync::atomic::Ordering::SeqCst),
                        items_total: items_total.load(std::sync::atomic::Ordering::SeqCst)
                            + mirror_total.load(std::sync::atomic::Ordering::SeqCst),
                        filename: Some(sanitized.clone()),
                        thumbnail: Some(encoded),
                    });
                }
            }
            SyncMessage::FileChunk { id, index: _, data } => {
                if view_state()
                    .viewing
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    // View-only session: buffer in memory, never touch disk.
                    view_state().append_chunk(&id, &data);
                    return;
                }
                let mut incoming = incoming_files.lock().await;
                if let Some(file_state) = incoming.get_mut(&id) {
                    // Metadata-only receive: drop the bytes.
                    let Some(file) = file_state.file.as_mut() else {
                        return;
                    };
                    if let Err(e) = file.write_all(&data).await {
                        event.on_log(&format!("ERROR write to temp file failed for {id}: {e}"));
                    }
                    file_state.received += data.len() as u64;

                    // Overall batch percentage keeps the UI monotonic; the
                    // per-file byte fraction is not useful across files.
                    let completed = items_completed.load(std::sync::atomic::Ordering::SeqCst);
                    let total = items_total.load(std::sync::atomic::Ordering::SeqCst);
                    let progress = if total > 0 {
                        (completed as f32 / total as f32) * 100.0
                    } else {
                        (file_state.received as f32 / file_state.size as f32) * 100.0
                    };
                    event.on_sync_progress(SyncProgress {
                        device_id: "peer".to_string(),
                        status: format!("Receiving {}", file_state.filename),
                        phase: SyncPhase::Syncing,
                        progress,
                        bytes_per_second: 0,
                        items_completed: completed,
                        items_total: total,
                        filename: None,
                        thumbnail: None,
                    });
                }
            }
            SyncMessage::FileEnd { id, checksum } => {
                if view_state()
                    .viewing
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    // Verify and cache in memory; nothing is persisted.
                    let ok = view_state().complete(&id, Self::compute_data_checksum);
                    if !ok {
                        event.on_sync_error(format!("Checksum mismatch for view-only media {id}"));
                    }
                    return;
                }
                let mut incoming = incoming_files.lock().await;
                if let Some(mut file_state) = incoming.remove(&id) {
                    // Metadata-only receive: nothing was written to
                    // disk. Persist the row + thumbnail and flag it as
                    // view_only so the UI can pull the original on demand.
                    let Some(file) = file_state.file.as_mut() else {
                        drop(incoming);
                        let config_clone = config_path.to_string();
                        let id_clone = file_state.id.clone();
                        tokio::task::spawn_blocking(move || {
                            let mut db = match Database::open(&config_clone) {
                                Ok(db) => db,
                                Err(e) => {
                                    tracing::error!(
                                        "could not open database to store {id_clone} as view-only: {e}"
                                    );
                                    return;
                                }
                            };
                            db.import_photo(ImportedPhoto {
                                id: &id_clone,
                                location: "",
                                created: &file_state.created,
                                latitude: file_state.latitude,
                                longitude: file_state.longitude,
                                objects_json: &file_state.objects,
                                faces_json: &file_state.faces,
                                encoded: &file_state.encoded,
                                caption: file_state.caption.as_deref(),
                                aesthetics_score: file_state.aesthetics_score,
                                received: true,
                            });
                            db.mark_view_only(&id_clone);
                            db.clear_sync_needed(&id_clone);
                        });
                        event.on_log(&format!(
                            "Stored {} as view-only (storage cap)",
                            file_state.filename
                        ));
                        return;
                    };
                    if let Err(e) = file.sync_all().await {
                        event.on_sync_error(format!(
                            "fsync failed for {}: {e}",
                            file_state.filename
                        ));
                        return;
                    }

                    let temp_path =
                        sync_temp_dir(config_path).join(sanitize_filename(&file_state.id));

                    let received_checksum = Self::compute_file_checksum(&temp_path)
                        .await
                        .unwrap_or_default();

                    if !checksum.is_empty() && received_checksum != checksum {
                        event.on_sync_error(format!(
                            "Checksum mismatch for {}: expected {}, got {}",
                            file_state.filename, checksum, received_checksum
                        ));
                        let _ = tokio::fs::remove_file(&temp_path).await;

                        // Retry the whole transfer a bounded number of times
                        // (the sender re-serves on a fresh FileRequest). A
                        // dropped byte on a flaky link shouldn't silently drop
                        // a photo; if retries run out the file is counted as
                        // failed so the sync ends honestly and a re-sync
                        // catches it via the manifest compare.
                        let attempts = {
                            let mut retries = retries.lock().await;
                            let entry = retries.entry(file_state.id.clone()).or_insert(0);
                            *entry += 1;
                            *entry
                        };
                        drop(incoming);
                        if attempts <= MAX_RETRY_ATTEMPTS {
                            event.on_log(&format!(
                                "Retrying {} (checksum mismatch, attempt {attempts}/{MAX_RETRY_ATTEMPTS})",
                                file_state.filename
                            ));
                            tokio::time::sleep(std::time::Duration::from_millis(
                                RETRY_BACKOFF_MS * attempts as u64,
                            ))
                            .await;
                            let _ = Self::send_sync_message(
                                dc,
                                &SyncMessage::FileRequest { id: file_state.id },
                            )
                            .await;
                        } else {
                            items_failed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            event.on_sync_error(format!(
                                "Giving up on {} after {MAX_RETRY_ATTEMPTS} checksum failures",
                                file_state.filename
                            ));
                        }
                        return;
                    }

                    let db = match Database::open(config_path) {
                        Ok(db) => db,
                        Err(e) => {
                            event.on_sync_error(format!(
                                "Could not open database to store {}: {e}",
                                file_state.filename
                            ));
                            let _ = tokio::fs::remove_file(&temp_path).await;
                            return;
                        }
                    };
                    let state = db.get_state();
                    let sync_path_str = state.get("sync_path");
                    let dirs = db.list_directories();

                    let target_dir = resolve_sync_target_dir(
                        config_path,
                        sync_path_str.map(|s| s.as_str()),
                        &dirs,
                    );

                    let final_path = crate::sync_transport::resolve_receive_target(
                        &target_dir,
                        &file_state.relative_path,
                        &file_state.filename,
                    );
                    if let Some(parent) = final_path.parent() {
                        let _ = tokio::fs::create_dir_all(parent).await;
                    }

                    if let Err(e) = tokio::fs::rename(&temp_path, &final_path).await {
                        event.on_sync_error(format!(
                            "Failed to move file to {final_path:?}. Error: {e}"
                        ));
                    } else if file_state.restore {
                        // The file landed on disk: account for it in the
                        // per-session quota cache (see StorageQuotaCache).
                        storage_cache.lock().await.note_received(file_state.size);
                        // On-demand restore of an evicted item: persist
                        // silently — no batch counters, and clear the
                        // view_only flag so the UI stops showing the pull
                        // icon. Budget headroom was already secured at
                        // FileHeader time.
                        let path_str = final_path.to_string_lossy().to_string();
                        let id_clone = file_state.id.clone();
                        let created_clone = file_state.created.clone();
                        let lat_clone = file_state.latitude.unwrap_or(0.0);
                        let lon_clone = file_state.longitude.unwrap_or(0.0);
                        let objects_clone = file_state.objects.clone();
                        let faces_clone = file_state.faces.clone();
                        let caption_clone = file_state.caption.clone();
                        let aesthetics_clone = file_state.aesthetics_score;
                        let encoded_clone = file_state.encoded.clone();
                        let config_clone = config_path.to_string();
                        let id_for_event = id_clone.clone();
                        let path_for_event = path_str.clone();
                        tokio::task::spawn_blocking(move || {
                            let thumb = if encoded_clone.is_empty() {
                                crate::thumbnail::generate_thumbnail(&path_str).unwrap_or_default()
                            } else {
                                encoded_clone
                            };
                            let mut db = match Database::open(&config_clone) {
                                Ok(db) => db,
                                Err(e) => {
                                    tracing::error!(
                                        "could not open database to store {id_clone}: {e}"
                                    );
                                    return;
                                }
                            };
                            db.import_photo(ImportedPhoto {
                                id: &id_clone,
                                location: &path_str,
                                created: &created_clone,
                                latitude: Some(lat_clone),
                                longitude: Some(lon_clone),
                                objects_json: &objects_clone,
                                faces_json: &faces_clone,
                                encoded: &thumb,
                                caption: caption_clone.as_deref(),
                                aesthetics_score: aesthetics_clone,
                                received: true,
                            });
                            db.clear_view_only(&id_clone);
                            db.clear_sync_needed(&id_clone);
                        });
                        event.on_photo_received(id_for_event, path_for_event);
                    } else {
                        // The file landed on disk: account for it in the
                        // per-session quota cache (see StorageQuotaCache).
                        storage_cache.lock().await.note_received(file_state.size);
                        // Count into the LOCAL pair: this side pulled the
                        // file. Display the combined k/N so concurrent
                        // opposite-direction transfers stay coherent.
                        let completed =
                            items_completed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                        let total = items_total.load(std::sync::atomic::Ordering::SeqCst);
                        let (display_completed, display_total) = (
                            completed + mirror_completed.load(std::sync::atomic::Ordering::SeqCst),
                            total + mirror_total.load(std::sync::atomic::Ordering::SeqCst),
                        );

                        let path_str = final_path.to_string_lossy().to_string();
                        let id_clone = file_state.id.clone();
                        let created_clone = file_state.created.clone();
                        let lat_clone = file_state.latitude.unwrap_or(0.0);
                        let lon_clone = file_state.longitude.unwrap_or(0.0);
                        let objects_clone = file_state.objects.clone();
                        let faces_clone = file_state.faces.clone();
                        let config_clone = config_path.to_string();

                        let id_for_event = id_clone.clone();
                        let path_for_event = path_str.clone();

                        let caption_clone = file_state.caption.clone();
                        let aesthetics_clone = file_state.aesthetics_score;
                        let encoded_clone = file_state.encoded.clone();
                        tokio::task::spawn_blocking(move || {
                            let thumb = if encoded_clone.is_empty() {
                                crate::thumbnail::generate_thumbnail(&path_str).unwrap_or_default()
                            } else {
                                encoded_clone
                            };
                            let mut db = match Database::open(&config_clone) {
                                Ok(db) => db,
                                Err(e) => {
                                    tracing::error!(
                                        "could not open database to store {id_clone}: {e}"
                                    );
                                    return;
                                }
                            };
                            db.import_photo(ImportedPhoto {
                                id: &id_clone,
                                location: &path_str,
                                created: &created_clone,
                                latitude: Some(lat_clone),
                                longitude: Some(lon_clone),
                                objects_json: &objects_clone,
                                faces_json: &faces_clone,
                                encoded: &thumb,
                                caption: caption_clone.as_deref(),
                                aesthetics_score: aesthetics_clone,
                                received: true,
                            });
                            db.clear_sync_needed(&id_clone);
                        });

                        event.on_photo_received(id_for_event, path_for_event);

                        let status = format!("Received {display_completed}/{display_total}");
                        let progress = if display_total > 0 {
                            (display_completed as f32 / display_total as f32) * 100.0
                        } else {
                            100.0
                        };

                        event.on_sync_progress(SyncProgress {
                            device_id: "peer".to_string(),
                            status,
                            phase: SyncPhase::Syncing,
                            progress,
                            bytes_per_second: 0,
                            items_completed: display_completed,
                            items_total: display_total,
                            filename: None,
                            thumbnail: None,
                        });

                        if display_total > 0
                            && (display_completed
                                + items_failed.load(std::sync::atomic::Ordering::SeqCst))
                                >= display_total
                        {
                            let failed = items_failed.load(std::sync::atomic::Ordering::SeqCst);
                            let status = if failed > 0 {
                                format!("Synced {display_completed} files, {failed} failed (retry on next sync)")
                            } else {
                                "All files synced".to_string()
                            };
                            event.on_sync_progress(SyncProgress {
                                device_id: "peer".to_string(),
                                status,
                                phase: SyncPhase::Completed,
                                progress: 100.0,
                                bytes_per_second: 0,
                                items_completed: display_completed,
                                items_total: display_total,
                                filename: None,
                                thumbnail: None,
                            });
                        }

                        // The PeerProgress payload carries only THIS side's
                        // local pull batch; the peer stores it into its own
                        // mirror pair and adds it to whatever it counts
                        // locally.
                        let _ = Self::send_sync_message(
                            dc,
                            &SyncMessage::PeerProgress {
                                status: format!("Peer received {completed}/{total}"),
                                phase: SyncPhase::Syncing,
                                progress: if total > 0 {
                                    (completed as f32 / total as f32) * 100.0
                                } else {
                                    100.0
                                },
                                items_completed: completed,
                                items_total: total,
                            },
                        )
                        .await;
                    }
                } else {
                    event.on_log(&format!(
                        "ERROR FileEnd for {id}: no matching incoming file (FileHeader was never received or temp file creation failed)"
                    ));
                }
            }
            SyncMessage::SyncFile { photo } => {
                let _ =
                    Self::send_sync_message(dc, &SyncMessage::FileRequest { id: photo.id }).await;
            }
            SyncMessage::StartSync => {
                if view_state()
                    .serving_view_only
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    // A view-only guest cannot trigger a pull that would make
                    // us write anything to our library.
                    event.on_log("DEBUG ignoring StartSync from view-only peer");
                    return;
                }
                event.on_log("DEBUG handle StartSync");
                event.on_state_change("Sync started");
                let _ = Self::send_sync_message(dc, &SyncMessage::ManifestRequest).await;
            }
            SyncMessage::CatchUp => {
                // No-op. Both peers already send `ManifestRequest` immediately
                // before `CatchUp` when the data channel opens, and that
                // comparison pulls anything this side is missing. Re-triggering
                // the comparison here duplicated requests (files transferred
                // twice), and the earlier "request my local `sync_needed`
                // photos" implementation flooded the joiner with FileRequests
                // for files it can't have.
                event.on_log("DEBUG handle CatchUp (no-op; manifest compare already runs)");
            }
            SyncMessage::PeerProgress {
                status,
                phase,
                progress: _,
                items_completed: peer_completed,
                items_total: peer_total,
            } => {
                // The requesting side owns its batch ("Peer needs N files",
                // then "Peer received k/N" per file). Store into the MIRROR
                // pair — never the local pair, which counts this side's own
                // concurrent pull. UI emissions report both pairs summed so
                // opposite-direction batches compose into one k/N.
                mirror_completed.store(peer_completed, std::sync::atomic::Ordering::SeqCst);
                mirror_total.store(peer_total, std::sync::atomic::Ordering::SeqCst);
                let combined_completed =
                    peer_completed + items_completed.load(std::sync::atomic::Ordering::SeqCst);
                let combined_total =
                    peer_total + items_total.load(std::sync::atomic::Ordering::SeqCst);
                event.on_sync_progress(SyncProgress {
                    device_id: "peer".to_string(),
                    status,
                    phase,
                    progress: if combined_total > 0 {
                        (combined_completed as f32 / combined_total as f32) * 100.0
                    } else {
                        100.0
                    },
                    bytes_per_second: 0,
                    items_completed: combined_completed,
                    items_total: combined_total,
                    filename: None,
                    thumbnail: None,
                });
                if combined_total > 0 && combined_completed >= combined_total {
                    event.on_sync_progress(SyncProgress {
                        device_id: "peer".to_string(),
                        status: "All files synced".to_string(),
                        phase: SyncPhase::Completed,
                        progress: 100.0,
                        bytes_per_second: 0,
                        items_completed: combined_completed,
                        items_total: combined_total,
                        filename: None,
                        thumbnail: None,
                    });
                }
            }
            SyncMessage::PeerLibraryStats {
                photo_count,
                video_count,
                storage_used,
                storage_capacity,
            } => {
                event.on_log(&format!(
                    "Peer library: {photo_count} photos, {video_count} videos, \
                     {storage_used}/{storage_capacity} B used"
                ));
                event.on_peer_library_stats(
                    photo_count,
                    video_count,
                    storage_used,
                    storage_capacity,
                );
            }
            SyncMessage::MetadataUpdate {
                photo_id,
                caption,
                aesthetics_score,
                indexed,
                deleted_at,
            } => {
                if view_state()
                    .serving_view_only
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    event.on_log("DEBUG ignoring MetadataUpdate from view-only peer");
                    return;
                }
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_log(&format!(
                            "ERROR MetadataUpdate {photo_id}: could not open database: {e}"
                        ));
                        return;
                    }
                };
                if let Some(ref dt) = deleted_at {
                    if !dt.is_empty() {
                        let _ = db.trash_photo(&photo_id);
                        event.on_log(&format!("Photo {photo_id} trashed by peer"));
                    }
                } else {
                    db.update_photo_metadata(
                        &photo_id,
                        caption.as_deref(),
                        aesthetics_score,
                        indexed,
                    );
                    event.on_log(&format!("Metadata updated for {photo_id}"));
                }
            }
            SyncMessage::VersionNegotiate {
                version,
                device_id,
                device_name,
                os,
                models_enabled,
            } => {
                if version != PROTOCOL_VERSION {
                    let _ = Self::send_sync_message(
                        dc,
                        &SyncMessage::VersionReject {
                            reason: format!(
                                "Protocol version mismatch: peer={}, local={}",
                                version, PROTOCOL_VERSION
                            ),
                        },
                    )
                    .await;
                    return;
                }
                event.on_log(&format!(
                    "Peer connected with {} models: {:?}",
                    models_enabled.len(),
                    models_enabled
                ));
                event.on_peer_connected(
                    device_id.clone(),
                    device_name,
                    os,
                    models_enabled,
                    version,
                );
                // Person-based live sharing (#17): the session is
                // established and the peer's linked device id is known —
                // push any photos queued for it (e.g. indexed while it
                // was offline). Record the id first so the manifest
                // exchange below can drain for the same peer.
                {
                    let mut guard = peer_device_id.lock().await;
                    *guard = Some(device_id.clone());
                }
                Self::drain_person_shares(dc, config_path, &device_id, share_mode, &event).await;
            }
            SyncMessage::VersionReject { reason } => {
                event.on_sync_error(format!("Peer rejected connection: {reason}"));
            }
            SyncMessage::EnterViewOnly => {
                // Open the database first: if it is corrupt the session
                // must not flip to view-only serving with no manifest.
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_log(&format!(
                            "ERROR EnterViewOnly: could not open database: {e}"
                        ));
                        return;
                    }
                };
                // Serve our manifest as read-only metadata. Nothing on this
                // device may mutate from here on until the session ends.
                view_state()
                    .serving_view_only
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                event.on_log("DEBUG peer entered view-only mode; serving manifest");
                let photos = db.get_photo_sync_info();
                if let Err(e) = Self::send_manifest_view_only(dc, photos).await {
                    event.on_log(&format!("ERROR sending view-only manifest: {e}"));
                }
            }
            SyncMessage::EnterAlbumShare { album_id } => {
                // Album-scoped share: the guest only ever learns about
                // (and can only fetch) photos that belong to this album.
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_log(&format!(
                            "WARN album share rejected: could not open database: {e}"
                        ));
                        // Do NOT set serving_view_only — same as an
                        // unknown album, a DB failure must not change
                        // session state.
                        return;
                    }
                };
                let Some(album) = db.get_album(&album_id) else {
                    event.on_log(&format!(
                        "WARN album share rejected: unknown album {album_id}"
                    ));
                    // Do NOT set serving_view_only — an invalid album
                    // should not permanently change session state.
                    return;
                };
                view_state()
                    .serving_view_only
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                let album_name = album.name.clone();
                event.on_album_viewed(&album_id, &album_name);

                // Move the heavy DB query + manifest send into a spawned
                // task so it doesn't block the message handler loop. A
                // large album with N+1 sync_info queries (objects, faces)
                // can take seconds; keeping the loop free prevents the
                // guest's timeout from firing with "Access denied".
                let dc = Arc::clone(dc);
                let config_path = config_path.to_string();
                let session_scope = Arc::clone(session_scope);
                let album_id = album_id.clone();
                tokio::spawn(async move {
                    let db = match Database::open(&config_path) {
                        Ok(db) => db,
                        Err(e) => {
                            event.on_log(&format!(
                                "ERROR album share {album_id}: could not open database: {e}"
                            ));
                            return;
                        }
                    };
                    let photos = db.get_album_photo_sync_info(&album_id);
                    let members: std::collections::HashSet<String> =
                        photos.iter().map(|p| p.id.clone()).collect();
                    // Scope is PER SESSION so concurrent guests don't grant
                    // or deny each other's fetches.
                    *session_scope.lock().await = Some(crate::view_only::AlbumScope {
                        members,
                        album_id: album_id.clone(),
                    });
                    event.on_log(&format!(
                        "DEBUG peer entered album share '{album_id}' ({} items)",
                        photos.len()
                    ));
                    if let Err(e) = Self::send_manifest_view_only(&dc, photos).await {
                        event.on_log(&format!("ERROR sending album-share manifest: {e}"));
                    }
                });
            }
            SyncMessage::ViewOnlyManifest { photos, more } => {
                let mut pending = pending_view_manifest.lock().await;

                // Cap view-only manifest accumulation to prevent OOM on very
                // large shared albums (mirrors the sync manifest cap).
                const MAX_VIEW_MANIFEST_ENTRIES: usize = 1_000_000;
                if pending.len() + photos.len() > MAX_VIEW_MANIFEST_ENTRIES {
                    event.on_log("WARN view-only manifest exceeded cap, dropping");
                    pending.clear();
                    return;
                }

                pending.extend(photos);
                if more {
                    return;
                }
                let photos = std::mem::take(&mut *pending);
                drop(pending);
                event.on_log(&format!(
                    "DEBUG view-only manifest complete ({} items)",
                    photos.len()
                ));
                event.on_view_manifest(&photos);
            }
            SyncMessage::FetchMediaRequest {
                id,
                thumbnail,
                restore,
            } => {
                // Album-scoped share: refuse anything outside the
                // shared album, or the link would leak the whole library to
                // anyone guessing photo ids. Borrow instead of clone: the
                // membership set can be large, and each request used to
                // allocate a full copy.
                if let Some(scope) = session_scope.lock().await.as_ref() {
                    if !scope.members.contains(&id) {
                        event.on_log(&format!(
                            "DENIED FetchMediaRequest {id}: not in shared album '{}'",
                            scope.album_id
                        ));
                        return;
                    }
                }
                if thumbnail {
                    // Small direct reply: DB-cached thumbnail or generate.
                    // A photo that was scanned but never analyzed stores an
                    // empty `encoded`, which decodes to a zero-byte vec —
                    // treat that as "no cached thumbnail" and generate.
                    let db = match Database::open(config_path) {
                        Ok(db) => db,
                        Err(e) => {
                            event.on_log(&format!(
                                "WARN no thumbnail available for view-only request {id}: could not open database: {e}"
                            ));
                            return;
                        }
                    };
                    let bytes = match db.get_photo_thumbnail_bytes(&id) {
                        Some(b) if !b.is_empty() => Some(b),
                        _ => db
                            .get_photo_location(&id)
                            .and_then(|loc| crate::thumbnail::generate_thumbnail_bytes(&loc)),
                    };
                    match bytes {
                        // Base64 inflates 4/3; 40 KB raw stays under the
                        // 60 KB data-channel message budget after encoding.
                        Some(data) if data.len() <= 40_000 => {
                            let _ = Self::send_sync_message(
                                dc,
                                &SyncMessage::ViewMedia {
                                    id,
                                    mime: "image/jpeg".to_string(),
                                    data,
                                },
                            )
                            .await;
                        }
                        _ => event.on_log(&format!(
                            "WARN no thumbnail available for view-only request {id}"
                        )),
                    }
                    return;
                }

                // Original: stream via the normal header/chunk/end protocol.
                let db = match Database::open(config_path) {
                    Ok(db) => db,
                    Err(e) => {
                        event.on_log(&format!(
                            "ERROR FetchMediaRequest {id}: could not open database: {e}"
                        ));
                        return;
                    }
                };
                let Ok((path, created, lat, lon, objects, faces, caption, aesthetics_score, encoded)) =
                    db.connection.query_row(
                        "SELECT p.location, p.created, p.latitude, p.longitude,
                         (SELECT json_group_array(json_object('class', t.name, 'probability', CAST(pt.probability AS TEXT))) FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id WHERE pt.photo_id = p.id),
                         (SELECT json_group_array(json_object('face_id', face_id, 'crop_path', crop_path, 'encoded', encoded, 'person_id', person_id)) FROM faces WHERE photo_id = p.id),
                         p.caption, p.aesthetics_score, p.encoded
                         FROM photo p WHERE p.id = ?1",
                        [&id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<f64>>(2)?, row.get::<_, Option<f64>>(3)?, row.get::<_, String>(4).unwrap_or("[]".to_string()), row.get::<_, String>(5).unwrap_or("[]".to_string()), row.get::<_, Option<String>>(6)?, row.get::<_, Option<f64>>(7)?, row.get::<_, String>(8).unwrap_or_default())),
                    )
                else {
                    event.on_log(&format!("ERROR FetchMediaRequest {id}: photo not found"));
                    return;
                };
                let relative_path = Self::compute_relative_path(&path, &event.get_directories());
                let outgoing = OutgoingFile {
                    id,
                    path,
                    relative_path,
                    created,
                    latitude: lat,
                    longitude: lon,
                    objects,
                    faces,
                    caption,
                    aesthetics_score,
                    encoded,
                    restore,
                };
                // Untracked: no counters, no batch progress — this is an
                // on-demand read for a viewer, not a sync transfer.
                if let Err(e) = Self::send_file_inner(
                    dc,
                    &outgoing,
                    event.as_ref(),
                    items_completed,
                    items_total,
                    mirror_completed,
                    mirror_total,
                    false,
                )
                .await
                {
                    event.on_log(&format!("ERROR serving view-only media: {e}"));
                }
            }
            SyncMessage::ViewMedia { id, mime, data } => {
                view_state().insert_completed(
                    format!("thumb:{id}"),
                    crate::view_only::RemoteMedia {
                        bytes: Arc::new(data),
                        mime,
                    },
                );
            }
            SyncMessage::CommandRequest { id, name, payload } => {
                // RPC from a browser guest. Disabled unless the host
                // session was created with an explicit share mode; the reply
                // is generated off the message loop so slow SQLite work never
                // blocks sync traffic.
                let Some(mode) = share_mode else {
                    let _ = Self::send_sync_message(
                        dc,
                        &SyncMessage::CommandResponse {
                            id,
                            ok: false,
                            result: None,
                            error: Some("RPC not enabled on this session".to_string()),
                        },
                    )
                    .await;
                    return;
                };
                event.on_log(&format!("DEBUG rpc request #{id} {name}"));
                let dc = Arc::clone(dc);
                let config_path = config_path.to_string();
                tokio::spawn(async move {
                    let ctx = crate::rpc::RpcContext {
                        config_path: &config_path,
                        mode,
                        ml: None,
                    };
                    let response = match crate::rpc::dispatch(&ctx, &name, &payload) {
                        Ok(result) => SyncMessage::CommandResponse {
                            id,
                            ok: true,
                            result: Some(result),
                            error: None,
                        },
                        Err(error) => {
                            event.on_log(&format!("ERROR rpc #{id} {name}: {error}"));
                            SyncMessage::CommandResponse {
                                id,
                                ok: false,
                                result: None,
                                error: Some(error),
                            }
                        }
                    };
                    if let Err(e) = Self::send_sync_message(&dc, &response).await {
                        event.on_log(&format!("ERROR sending CommandResponse #{id}: {e}"));
                    }
                });
            }
            // Guests consume these via on_command_response (default: ignore).
            SyncMessage::CommandResponse {
                id,
                ok,
                result,
                error,
            } => {
                event.on_command_response(id, ok, result.as_ref(), error.as_deref());
            }
        }
    }

    pub async fn start_lan_server(
        signaling_port: u16,
    ) -> Result<u16, Box<dyn std::error::Error + Send + Sync>> {
        let port = if signaling_port > 0 {
            signaling_port
        } else {
            crate::lan_server::start(0).await.port
        };
        Ok(port)
    }

    pub async fn cleanup_temp_files(config_path: &str) {
        cleanup_sync_temp(config_path, 3600).await;
    }
}

impl MeshManager {
    /// Free at least `need_bytes` by evicting least-recently-opened
    /// peer-received originals. Returns the number of bytes actually
    /// freed. Only `received` rows are ever candidates — user-imported
    /// originals exist nowhere else and are never deleted.
    pub fn evict_originals(config_path: &str, need_bytes: u64) -> u64 {
        if need_bytes == 0 {
            return 0;
        }
        // No database, no eviction candidates: report nothing freed so
        // the caller falls back to metadata-only receive.
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(e) => {
                tracing::warn!("storage cap: could not open database to evict originals: {e}");
                return 0;
            }
        };
        let mut freed: u64 = 0;
        for (id, location) in db.list_eviction_candidates() {
            if freed >= need_bytes {
                break;
            }
            match std::fs::metadata(&location) {
                Ok(meta) => {
                    let size = meta.len();
                    match std::fs::remove_file(&location) {
                        Ok(()) => {
                            db.mark_view_only(&id);
                            freed += size;
                            tracing::info!("storage cap: evicted original {id} ({size} bytes)");
                        }
                        Err(e) => {
                            // File already gone or undeletable: still mark the
                            // row view_only so we stop treating it as local.
                            tracing::warn!("storage cap: could not delete {location}: {e}");
                            db.mark_view_only(&id);
                        }
                    }
                }
                Err(_) => {
                    // Location missing on disk: mark as evicted so it shows
                    // the pull icon instead of a broken file entry.
                    db.mark_view_only(&id);
                }
            }
        }
        freed
    }

    /// Check if adding `additional_bytes` would exceed the configured storage quota.
    /// Returns true if quota would be exceeded.
    pub fn check_storage_quota(config_path: &str, additional_bytes: u64) -> bool {
        // Fail closed: with no database the quota and usage are unknown,
        // so treat the quota as exceeded and let the caller receive
        // metadata-only instead of writing files it cannot account for.
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(e) => {
                tracing::warn!("storage cap: could not open database to check quota: {e}");
                return true;
            }
        };
        let state = db.get_state();
        let max_mb = state
            .get("max_storage_mb")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(10240);
        let max_bytes = max_mb * 1024 * 1024;

        let used = Self::get_total_storage_used(config_path);
        used + additional_bytes > max_bytes
    }

    /// Get the configured storage quota in bytes.
    pub fn get_storage_quota(config_path: &str) -> u64 {
        // Default quota (10 GiB) when the database cannot be opened.
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(e) => {
                tracing::warn!("could not open database to read storage quota: {e}");
                return 10240 * 1024 * 1024;
            }
        };
        let state = db.get_state();
        let max_mb = state
            .get("max_storage_mb")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(10240);
        max_mb * 1024 * 1024
    }

    /// Get the actual storage used in bytes by walking the sync directory and sync_temp.
    pub fn get_storage_used(config_path: &str) -> u64 {
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(e) => {
                tracing::warn!("could not open database to measure storage used: {e}");
                return 0;
            }
        };
        let state = db.get_state();
        let sync_path = state.get("sync_path");
        let dirs = db.list_directories();

        let target_dir = resolve_sync_target_dir(config_path, sync_path.map(|s| s.as_str()), &dirs);

        let mut total = 0u64;
        let temp_dir = sync_temp_dir(config_path);
        total += Self::dir_size(&temp_dir);
        total += Self::dir_size(&target_dir);
        total
    }

    /// Total bytes the storage cap counts against: peer-received/synced files
    /// PLUS this device's own imported library. Files that landed inside the
    /// sync/temp dirs are deduped so a synced file already counted by
    /// `get_storage_used` isn't added again (#storage).
    pub fn get_total_storage_used(config_path: &str) -> u64 {
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(e) => {
                tracing::warn!("could not open database to measure total storage used: {e}");
                return 0;
            }
        };
        let state = db.get_state();
        let sync_path = state.get("sync_path");
        let dirs = db.list_directories();
        let target_dir = resolve_sync_target_dir(config_path, sync_path.map(|s| s.as_str()), &dirs);
        let temp_dir = sync_temp_dir(config_path);

        let target_canon = std::fs::canonicalize(&target_dir).unwrap_or(target_dir);
        let temp_canon = std::fs::canonicalize(&temp_dir).unwrap_or(temp_dir);

        let mut total = Self::get_storage_used(config_path);
        for photo in db.get_photo_sync_info() {
            let path = Path::new(&photo.location);
            let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            if canon.starts_with(&target_canon) || canon.starts_with(&temp_canon) {
                continue;
            }
            if let Ok(meta) = std::fs::metadata(&canon) {
                if meta.is_file() {
                    total += meta.len();
                }
            }
        }
        total
    }

    fn dir_size(path: &Path) -> u64 {
        let mut total = 0u64;
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_dir() {
                        total += Self::dir_size(&entry.path());
                    } else {
                        total += meta.len();
                    }
                }
            }
        }
        total
    }

    /// Whether this device is a verified Pro subscriber. Read from the `tier`
    /// config, which is set to `paid` only after the email-link verification
    /// flow completes (see ProSection + license worker). An active 14-day
    /// trial (see [`Self::trial_active`]) also counts as Pro, so the trial
    /// unlocks every Pro feature and the fallback to Free on expiry is
    /// automatic: the same check that gates a share or a hosted syncer
    /// starts returning false the moment the window closes.
    pub fn is_pro(config_path: &str) -> bool {
        // Fail closed to the free tier when the database cannot be opened.
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(e) => {
                tracing::warn!("could not open database to check Pro tier: {e}");
                return false;
            }
        };
        let state = db.get_state();
        state.get("tier").is_some_and(|v| v == "paid") || Self::trial_active_in(&state)
    }

    /// Length of the free Pro trial: 14 days from the moment it is started.
    pub const TRIAL_DAYS: u64 = 14;

    /// Trial window in milliseconds (14 days).
    pub const TRIAL_WINDOW_MS: u64 = Self::TRIAL_DAYS * 24 * 60 * 60 * 1000;

    /// Whether a 14-day Pro trial is currently running on this device. The
    /// trial starts when `trial_started_at` (epoch millis) is first written
    /// to the config and ends exactly 14 days later; there is no second
    /// trial, no card and no account involved, so the start timestamp is
    /// write-once by the UI and never cleared by the app. Fail closed on a
    /// missing, unparsable or future timestamp, and when the database cannot
    /// be opened.
    pub fn trial_active(config_path: &str) -> bool {
        let db = match Database::open(config_path) {
            Ok(db) => db,
            Err(_) => return false,
        };
        Self::trial_active_in(&db.get_state())
    }

    /// Trial-window check against an already-loaded config state map, so
    /// [`Self::is_pro`] pays for one database open instead of two.
    fn trial_active_in(state: &std::collections::HashMap<String, String>) -> bool {
        let Some(started) = state.get("trial_started_at") else {
            return false;
        };
        let Ok(started_ms) = started.parse::<u64>() else {
            return false;
        };
        let Ok(now_ms) = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
        else {
            return false;
        };
        now_ms >= started_ms && now_ms - started_ms < Self::TRIAL_WINDOW_MS
    }

    /// A signalling URL is "hosted/remote" (requiring Pro) when it points at a
    /// server that is NOT a loopback or private-LAN address — i.e. a signaler
    /// reachable when the devices are on different networks. Free tier may only
    /// sync over a same-network (LAN/localhost) signaler; communicating with a
    /// hosted signaler to sync across networks is a Pro capability.
    pub fn signalling_requires_pro(url: &str) -> bool {
        let url = url.trim().trim_end_matches('/');
        if url.is_empty() {
            return false; // empty -> embedded LAN signaler
        }
        let rest = url
            .strip_prefix("wss://")
            .or_else(|| url.strip_prefix("ws://"))
            .or_else(|| url.strip_prefix("https://"))
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or(url);
        let hostport = rest.split('/').next().unwrap_or("");
        let host = hostport.split(':').next().unwrap_or("").to_lowercase();
        let host = host.trim();
        if host.is_empty() {
            return false;
        }
        // Loopback and private ranges can only be reached on the same network.
        if host == "localhost" || host == "127.0.0.1" || host == "[::1]" {
            return false;
        }
        if host.starts_with("192.168.")
            || host.starts_with("10.")
            || host.starts_with("172.") && is_private_172(&host)
        {
            return false;
        }
        true
    }

    /// Person-based live sharing (issue #17, paid tier): the queued
    /// auto-pushes waiting for `recipient_device_id`, as (queue row, photo)
    /// pairs. Scoped to one recipient on purpose — a push queue row belongs
    /// to exactly one share, and a data channel belongs to exactly one
    /// peer, so draining "everything pending" over the wrong channel would
    /// send Grandma's photos to the wrong device.
    ///
    /// Pro is checked here as well as at share creation, so a share stops
    /// pushing the moment the tier lapses (free tier gets an empty list).
    /// Photos that no longer exist in the library are dropped from the
    /// queue instead of being sent.
    pub fn person_share_push_photos(
        config_path: &str,
        recipient_device_id: &str,
    ) -> Result<Vec<(PersonSharePush, PhotoSyncInfo)>, String> {
        if !Self::is_pro(config_path) {
            return Ok(Vec::new());
        }
        let db = Database::open(config_path).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for push in db.list_pending_person_pushes() {
            if push.recipient_device_id != recipient_device_id {
                continue;
            }
            match db.get_photo_sync_info_by_id(&push.photo_id) {
                Ok(info) => out.push((push, info)),
                Err(_) => db.clear_pending_person_push(push.share_id, &push.photo_id),
            }
        }
        Ok(out)
    }

    /// Best-effort drain of the person-share push queue (#17) for one peer,
    /// used by the session-established and manifest-exchange call sites in
    /// `handle_sync_message`. Never fails the session: free tier, an empty
    /// queue, or a push error are all logged and ignored — the queue is
    /// durable, so the next drain (or the next connect) retries. View-only
    /// guests never receive pushes: they only get the manifest they asked
    /// for.
    async fn drain_person_shares(
        dc: &Arc<webrtc::data_channel::RTCDataChannel>,
        config_path: &str,
        recipient_device_id: &str,
        share_mode: Option<crate::rpc::ShareMode>,
        event: &Arc<dyn SyncEvent>,
    ) {
        if matches!(share_mode, Some(crate::rpc::ShareMode::ReadOnly)) {
            return;
        }
        match Self::push_pending_person_shares(dc, config_path, recipient_device_id).await {
            Ok(0) => {}
            Ok(pushed) => event.on_log(&format!(
                "Pushed {pushed} person-share photo(s) to {recipient_device_id}"
            )),
            Err(e) => event.on_log(&format!("DEBUG person-share push skipped: {e}")),
        }
    }

    /// Drain the person-share push queue for `recipient_device_id` over an
    /// open data channel, using the existing `SyncMessage::SyncFile` path:
    /// the recipient answers with `FileRequest`, the host streams the file
    /// with the usual chunk/retry machinery, and the recipient imports it
    /// as a normal synced backup (persistent, not ephemeral). Each pending
    /// row is cleared after its `SyncFile` is sent; a failed transfer stays
    /// recoverable because the photo's `sync_needed` flag still brings it
    /// back on the next manifest exchange.
    ///
    /// Pro is enforced at push time, not just at share creation: when the
    /// tier has lapsed this returns an error and nothing is sent. A share
    /// revoked since the queue was read is skipped (and its pending rows
    /// dropped). Returns the number of photos pushed.
    ///
    /// Call sites: after a mesh session is established with a known device
    /// id, and again after a manifest exchange, so a photo indexed while
    /// the recipient was offline flows on the next connect. The recipient
    /// needs no changes — it sees ordinary `SyncFile` traffic.
    pub async fn push_pending_person_shares(
        dc: &Arc<webrtc::data_channel::RTCDataChannel>,
        config_path: &str,
        recipient_device_id: &str,
    ) -> Result<usize, String> {
        if !Self::is_pro(config_path) {
            return Err(
                "person sharing requires Pro — upgrade to Pro to share photos of a person automatically"
                    .to_string(),
            );
        }
        let db = Database::open(config_path).map_err(|e| e.to_string())?;
        let mut pushed = 0usize;
        for (push, photo) in Self::person_share_push_photos(config_path, recipient_device_id)? {
            // Re-check before every send: the share may have been revoked
            // (or the tier lapsed) since the queue was read.
            if !Self::is_pro(config_path) {
                return Err(
                    "person sharing requires Pro — upgrade to Pro to share photos of a person automatically"
                        .to_string(),
                );
            }
            let still_active = db
                .list_active_person_shares()
                .iter()
                .any(|s| s.id == push.share_id);
            if !still_active {
                db.clear_pending_person_push(push.share_id, &push.photo_id);
                continue;
            }
            Self::send_sync_message(dc, &SyncMessage::SyncFile { photo })
                .await
                .map_err(|e| e.to_string())?;
            db.clear_pending_person_push(push.share_id, &push.photo_id);
            pushed += 1;
        }
        Ok(pushed)
    }
}

/// 172.16.0.0/12 -> 172.31.255.255 is RFC1918 private.
fn is_private_172(host: &str) -> bool {
    let octet: u8 = host
        .strip_prefix("172.")
        .and_then(|rest| rest.split('.').next())
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    (16..=31).contains(&octet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protocol_version() {
        assert_eq!(PROTOCOL_VERSION, 2);
    }

    #[test]
    fn test_file_header_restore_defaults_false_for_old_peers() {
        // Peers running the earlier protocol send neither restore field;
        // both must deserialize with restore=false.
        let json = r#"{"type":"FileHeader","id":"x","filename":"a.jpg","relative_path":"a.jpg","size":1,"checksum":"c","created":"2024-01-01","latitude":null,"longitude":null,"objects":"[]","faces":"[]","caption":null,"aesthetics_score":null,"encoded":""}"#;
        let decoded: SyncMessage = serde_json::from_str(json).unwrap();
        match decoded {
            SyncMessage::FileHeader { restore, .. } => assert!(!restore),
            _ => panic!("expected FileHeader"),
        }

        let json = r#"{"type":"FetchMediaRequest","id":"x","thumbnail":true}"#;
        let decoded: SyncMessage = serde_json::from_str(json).unwrap();
        match decoded {
            SyncMessage::FetchMediaRequest { restore, .. } => assert!(!restore),
            _ => panic!("expected FetchMediaRequest"),
        }
    }

    #[test]
    fn test_evict_originals_spares_user_imports() {
        let dir = std::env::temp_dir().join(format!(
            "siegu_evict_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.display().to_string();
        let db = Database::new(&config_path);

        // Two peer-received files plus one user import; only peers are
        // evictable. The older peer file sorts first (LRU).
        for (name, received) in [("peer_a.jpg", 1i64), ("peer_b.jpg", 1), ("own.jpg", 0)] {
            let path = dir.join(name);
            std::fs::write(&path, vec![0u8; 100]).unwrap();
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, received) VALUES (?1, ?2, '2024-01-01', '', ?3)",
                    (name.trim_end_matches(".jpg"), path.to_string_lossy().to_string(), received),
                )
                .unwrap();
        }
        db.touch_photo_opened("peer_b");

        let freed = MeshManager::evict_originals(&config_path, 150);
        assert_eq!(freed, 200, "both peer files evicted, own file spared");
        assert!(!dir.join("peer_a.jpg").exists());
        assert!(!dir.join("peer_b.jpg").exists());
        assert!(
            dir.join("own.jpg").exists(),
            "user imports are never evicted"
        );

        let photo = db
            .list_photos("", 0, 10, false, false)
            .into_iter()
            .find(|p| p.id == "peer_a")
            .unwrap();
        assert!(photo.view_only, "evicted row becomes view_only");
        let own = db
            .list_photos("", 0, 10, false, false)
            .into_iter()
            .find(|p| p.id == "own")
            .unwrap();
        assert!(!own.view_only);

        // Asking for more than remains available frees nothing extra and
        // leaves already-evicted rows alone.
        let freed_again = MeshManager::evict_originals(&config_path, 500);
        assert_eq!(freed_again, 0);
        assert!(dir.join("own.jpg").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_total_storage_used_counts_own_imports() {
        let dir = std::env::temp_dir().join(format!(
            "siegu_total_used_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.display().to_string();
        let db = Database::new(&config_path);

        // Own imports live outside the sync dir: sync-used stays 0 because
        // they are not peer-received, but the unified total must count them.
        for (name, size) in [("own_a.jpg", 100usize), ("own_b.jpg", 250usize)] {
            let path = dir.join(name);
            std::fs::write(&path, vec![0u8; size]).unwrap();
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, received) VALUES (?1, ?2, '2024-01-01', '', 0)",
                    (name.trim_end_matches(".jpg"), path.to_string_lossy().to_string()),
                )
                .unwrap();
        }

        assert_eq!(MeshManager::get_storage_used(&config_path), 0);
        assert_eq!(
            MeshManager::get_total_storage_used(&config_path),
            350,
            "unified cap counts own imports too"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_storage_quota_cache_walks_once_per_session() {
        let dir = std::env::temp_dir().join(format!(
            "siegu_quota_cache_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.display().to_string();
        let db = Database::new(&config_path);

        // Two own photos on disk, 100 + 250 bytes.
        for (name, size) in [("own_a.jpg", 100usize), ("own_b.jpg", 250usize)] {
            let path = dir.join(name);
            std::fs::write(&path, vec![0u8; size]).unwrap();
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, received) VALUES (?1, ?2, '2024-01-01', '', 0)",
                    (name.trim_end_matches(".jpg"), path.to_string_lossy().to_string()),
                )
                .unwrap();
        }

        let mut cache = StorageQuotaCache::new();
        // First check does the one disk walk; a 1-byte file fits the 10 GiB
        // default quota.
        assert!(!cache.check_exceeded(&config_path, 1));
        assert_eq!(cache.refresh_count(), 1);
        assert_eq!(cache.used_bytes, 350);
        // Second check reuses the cache: no second walk.
        assert!(!cache.check_exceeded(&config_path, 1));
        assert_eq!(cache.refresh_count(), 1);
        // A received file and an eviction are accounted for without a walk.
        cache.note_received(100);
        assert_eq!(cache.used_bytes, 450);
        cache.note_freed(50);
        assert_eq!(cache.used_bytes, 400);
        assert_eq!(cache.refresh_count(), 1);
        // A file bigger than the remaining quota is refused.
        assert!(cache.check_exceeded(&config_path, 10240 * 1024 * 1024));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_storage_quota_cache_fails_closed_on_corrupt_database() {
        let dir = std::env::temp_dir().join(format!(
            "siegu_quota_cache_corrupt_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("siegu.db"), b"this is not a sqlite database").unwrap();
        let config_path = dir.display().to_string();

        // Unknown usage means the quota is treated as exceeded, like the
        // direct check.
        let mut cache = StorageQuotaCache::new();
        assert!(cache.check_exceeded(&config_path, 1));
        assert_eq!(cache.refresh_count(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_signalling_requires_pro() {
        // Same-network / loopback / private-LAN signalers are free.
        assert!(!MeshManager::signalling_requires_pro(""));
        assert!(!MeshManager::signalling_requires_pro("ws://localhost:8080"));
        assert!(!MeshManager::signalling_requires_pro("ws://127.0.0.1:8080"));
        assert!(!MeshManager::signalling_requires_pro(
            "ws://192.168.1.10:8080"
        ));
        assert!(!MeshManager::signalling_requires_pro("ws://10.0.0.5:8080"));
        assert!(!MeshManager::signalling_requires_pro(
            "ws://172.20.0.3:8080"
        ));

        // Hosted / remote signalers (cross-network) require Pro.
        assert!(MeshManager::signalling_requires_pro("wss://siegu.io/ws"));
        assert!(MeshManager::signalling_requires_pro("ws://siegu.io/ws"));
        assert!(MeshManager::signalling_requires_pro(
            "https://signalling.example.com"
        ));
        assert!(MeshManager::signalling_requires_pro("wss://8.8.8.8:443"));
        assert!(MeshManager::signalling_requires_pro("172.32.0.1:8080")); // outside 172.16/12

        // Non-private public address.
        assert!(MeshManager::signalling_requires_pro("192.169.1.1"));
    }

    #[test]
    fn test_is_pro_reflects_tier() {
        let dir = std::env::temp_dir().join(format!(
            "siegu_is_pro_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.display().to_string();

        // No tier set / free -> not Pro.
        assert!(!MeshManager::is_pro(&config_path));
        let db = Database::new(&config_path);
        db.set_state(std::collections::HashMap::from([(
            "tier".into(),
            "free".into(),
        )]));
        assert!(!MeshManager::is_pro(&config_path));

        // Paid tier -> Pro.
        db.set_state(std::collections::HashMap::from([(
            "tier".into(),
            "paid".into(),
        )]));
        assert!(MeshManager::is_pro(&config_path));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_trial_unlocks_pro_for_14_days_then_lapses() {
        let dir = std::env::temp_dir().join(format!(
            "siegu_trial_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.display().to_string();
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        // Free tier, no trial -> not Pro.
        let db = Database::new(&config_path);
        assert!(!MeshManager::is_pro(&config_path));
        assert!(!MeshManager::trial_active(&config_path));

        // Trial started just now -> Pro, without any paid tier.
        db.set_state(std::collections::HashMap::from([(
            "trial_started_at".into(),
            now_ms.to_string(),
        )]));
        assert!(MeshManager::trial_active(&config_path));
        assert!(MeshManager::is_pro(&config_path));

        // Trial started 13 days ago -> still active.
        db.set_state(std::collections::HashMap::from([(
            "trial_started_at".into(),
            (now_ms - 13 * 24 * 60 * 60 * 1000).to_string(),
        )]));
        assert!(MeshManager::trial_active(&config_path));
        assert!(MeshManager::is_pro(&config_path));

        // Trial started 14 days ago -> lapsed, back to Free.
        db.set_state(std::collections::HashMap::from([(
            "trial_started_at".into(),
            (now_ms - 14 * 24 * 60 * 60 * 1000).to_string(),
        )]));
        assert!(!MeshManager::trial_active(&config_path));
        assert!(!MeshManager::is_pro(&config_path));

        // Garbage timestamp -> fail closed, never Pro.
        db.set_state(std::collections::HashMap::from([(
            "trial_started_at".into(),
            "not-a-timestamp".into(),
        )]));
        assert!(!MeshManager::trial_active(&config_path));
        assert!(!MeshManager::is_pro(&config_path));

        // Future timestamp -> fail closed.
        db.set_state(std::collections::HashMap::from([(
            "trial_started_at".into(),
            (now_ms + 60_000).to_string(),
        )]));
        assert!(!MeshManager::trial_active(&config_path));
        assert!(!MeshManager::is_pro(&config_path));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_storage_helpers_fail_safe_on_corrupt_database() {
        // The sync helpers must return safe defaults instead of panicking
        // when the library cannot be opened (corrupt siegu.db).
        let dir = std::env::temp_dir().join(format!(
            "siegu_corrupt_db_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("siegu.db"), b"this is not a sqlite database").unwrap();
        let config_path = dir.display().to_string();

        assert!(
            !MeshManager::is_pro(&config_path),
            "free tier on corrupt DB"
        );
        assert_eq!(
            MeshManager::get_storage_quota(&config_path),
            10240 * 1024 * 1024,
            "default quota on corrupt DB"
        );
        assert!(
            MeshManager::check_storage_quota(&config_path, 1),
            "quota treated as exceeded on corrupt DB"
        );
        assert_eq!(MeshManager::evict_originals(&config_path, 100), 0);
        assert_eq!(MeshManager::get_storage_used(&config_path), 0);
        assert_eq!(MeshManager::get_total_storage_used(&config_path), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_split_manifest_chunks_fit_data_channel_limit() {
        let photos: Vec<PhotoSyncInfo> = (0..1000)
            .map(|i| PhotoSyncInfo {
                id: format!("photo_{i}"),
                location: format!("/home/user/pictures/{}/image_{i}.jpg", i % 10),
                created: "2024-01-01".to_string(),
                latitude: Some(52.0),
                longitude: Some(4.9),
                objects: "[]".to_string(),
                faces: "[]".to_string(),
                caption: None,
                aesthetics_score: None,
            })
            .collect();

        // Sanity: the full manifest serialized in one message would be rejected.
        let single = serde_json::to_string(&SyncMessage::ManifestResponse {
            photos: photos.clone(),
            more: false,
        })
        .unwrap();
        assert!(
            single.len() > 65536,
            "sanity: full manifest must exceed the SCTP max message size"
        );

        let chunks = MeshManager::split_manifest_chunks(photos.clone());
        assert!(
            chunks.len() >= 2,
            "expected multiple chunks, got {}",
            chunks.len()
        );

        let mut all: Vec<PhotoSyncInfo> = Vec::new();
        for (i, (chunk, more)) in chunks.iter().enumerate() {
            let msg = SyncMessage::ManifestResponse {
                photos: chunk.clone(),
                more: *more,
            };
            let json = serde_json::to_string(&msg).unwrap();
            assert!(
                json.len() < 65536,
                "chunk {} must fit in the data channel max message size, got {} bytes",
                i,
                json.len()
            );
            assert_eq!(
                *more,
                i < chunks.len() - 1,
                "only the last chunk ends the manifest"
            );
            assert!(!chunk.is_empty(), "no empty chunks");
            all.extend(chunk.iter().cloned());
        }

        assert_eq!(all.len(), photos.len());
        assert_eq!(all[0].id, "photo_0");
        assert_eq!(all[all.len() - 1].id, "photo_999");
    }

    #[test]
    fn test_split_manifest_chunks_single_chunk_when_small() {
        let photos: Vec<PhotoSyncInfo> = (0..3)
            .map(|i| PhotoSyncInfo {
                id: format!("photo_{i}"),
                location: format!("/tmp/photo_{i}.jpg"),
                created: "2024-01-01".to_string(),
                latitude: None,
                longitude: None,
                objects: "[]".to_string(),
                faces: "[]".to_string(),
                caption: None,
                aesthetics_score: None,
            })
            .collect();

        let chunks = MeshManager::split_manifest_chunks(photos);
        assert_eq!(chunks.len(), 1);
        assert!(!chunks[0].1, "single chunk must be the final chunk");
    }

    #[test]
    fn test_strip_face_crops_keeps_ids_drops_encoded() {
        let faces =
            r#"[{"face_id":"f1","crop_path":"crop.jpg","encoded":"AAAA","person_id":"p1"}]"#;
        let stripped = MeshManager::strip_face_crops(faces);
        assert!(stripped.contains("f1"), "face id must survive: {stripped}");
        assert!(
            stripped.contains("crop.jpg"),
            "crop path must survive: {stripped}"
        );
        assert!(
            !stripped.contains("AAAA"),
            "encoded crop must be dropped: {stripped}"
        );
    }

    #[test]
    fn test_fit_file_header_trims_oversized_face_crops() {
        // A single face crop can exceed the data channel message limit; the
        // header must be trimmed so the receiver never errors and closes the
        // channel (which would abort the whole sync session).
        let big = "data:image/jpeg;base64,".to_string() + &"A".repeat(120_000);
        let faces = format!(
            r#"[{{"face_id":"f1","crop_path":"crop.jpg","encoded":"{big}","person_id":"p1"}}]"#
        );

        let (msg, trimmed) = MeshManager::fit_file_header(
            "id-1".into(),
            "photo.jpg".into(),
            String::new(),
            100,
            "checksum".into(),
            "2024-01-01".into(),
            None,
            None,
            "[]".into(),
            faces,
            None,
            None,
            String::new(),
            false,
        );

        assert!(trimmed, "oversized header must be flagged as trimmed");
        match &msg {
            SyncMessage::FileHeader { faces, .. } => {
                assert!(!faces.contains("AAAA"), "face crops must be trimmed");
            }
            _ => panic!("expected FileHeader"),
        }
        let json = serde_json::to_string(&msg).unwrap();
        assert!(
            json.len() < MAX_DATA_CHANNEL_MSG_SIZE,
            "trimmed header must fit in the channel, got {} bytes",
            json.len()
        );
    }

    #[test]
    fn test_fit_file_header_keeps_small_headers_untouched() {
        let (msg, trimmed) = MeshManager::fit_file_header(
            "id-1".into(),
            "photo.jpg".into(),
            String::new(),
            100,
            "checksum".into(),
            "2024-01-01".into(),
            None,
            None,
            "[]".into(),
            "[]".into(),
            None,
            None,
            String::new(),
            false,
        );
        assert!(!trimmed, "small header must not be trimmed");
        match &msg {
            SyncMessage::FileHeader { faces, encoded, .. } => {
                assert_eq!(faces, "[]");
                assert_eq!(encoded, "");
            }
            _ => panic!("expected FileHeader"),
        }
    }

    #[test]
    fn test_max_mesh_devices() {
        assert_eq!(MAX_MESH_DEVICES, 5);
    }

    #[test]
    fn test_file_chunk_fits_data_channel_limit() {
        let data = vec![255u8; FILE_CHUNK_PAYLOAD];
        let msg = SyncMessage::FileChunk {
            id: "photo_0".to_string(),
            index: 42,
            data,
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(
            json.len() < 65536,
            "FileChunk must fit in the SCTP max message size, got {} bytes",
            json.len()
        );

        let parsed: SyncMessage = serde_json::from_str(&json).unwrap();
        match parsed {
            SyncMessage::FileChunk { id, index, data } => {
                assert_eq!(id, "photo_0");
                assert_eq!(index, 42);
                assert_eq!(data.len(), FILE_CHUNK_PAYLOAD);
                assert!(
                    data.iter().all(|b| *b == 255),
                    "base64 round-trip must preserve the chunk bytes"
                );
                assert_eq!(data[0], 255);
            }
            other => panic!("unexpected message variant: {:?}", other),
        }
    }

    #[test]
    fn test_compute_relative_path() {
        let dirs = vec!["/home/user/pictures".to_string()];
        let result =
            MeshManager::compute_relative_path("/home/user/pictures/2024/photo.jpg", &dirs);
        assert_eq!(result, "2024/photo.jpg");
    }

    #[test]
    fn test_compute_relative_path_no_match() {
        let dirs = vec!["/other/dir".to_string()];
        let result = MeshManager::compute_relative_path("/home/user/photo.jpg", &dirs);
        assert_eq!(result, "photo.jpg");
    }

    #[test]
    fn test_compute_data_checksum() {
        let data = b"hello world";
        let checksum = MeshManager::compute_data_checksum(data);
        assert!(!checksum.is_empty());
        assert_eq!(checksum.len(), 64);
    }

    #[test]
    fn test_sync_message_roundtrip() {
        let msg = SyncMessage::ManifestRequest;
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: SyncMessage = serde_json::from_str(&json).unwrap();
        assert!(matches!(decoded, SyncMessage::ManifestRequest));
    }

    #[test]
    fn test_sync_message_ping_pong_roundtrip() {
        let json = serde_json::to_string(&SyncMessage::Ping).unwrap();
        let decoded: SyncMessage = serde_json::from_str(&json).unwrap();
        assert!(matches!(decoded, SyncMessage::Ping));

        let json = serde_json::to_string(&SyncMessage::Pong).unwrap();
        let decoded: SyncMessage = serde_json::from_str(&json).unwrap();
        assert!(matches!(decoded, SyncMessage::Pong));
    }

    #[test]
    fn test_sync_message_file_header() {
        let msg = SyncMessage::FileHeader {
            id: "test-id".to_string(),
            filename: "photo.jpg".to_string(),
            relative_path: "2024/photo.jpg".to_string(),
            size: 1024,
            checksum: "abc123".to_string(),
            created: "2024-01-01".to_string(),
            latitude: Some(40.7128),
            longitude: Some(-74.0060),
            objects: "[]".to_string(),
            faces: "[]".to_string(),
            caption: None,
            aesthetics_score: None,
            encoded: String::new(),
            restore: false,
        };
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: SyncMessage = serde_json::from_str(&json).unwrap();
        match decoded {
            SyncMessage::FileHeader {
                id,
                filename,
                relative_path,
                size,
                checksum,
                ..
            } => {
                assert_eq!(id, "test-id");
                assert_eq!(filename, "photo.jpg");
                assert_eq!(relative_path, "2024/photo.jpg");
                assert_eq!(size, 1024);
                assert_eq!(checksum, "abc123");
            }
            _ => panic!("Expected FileHeader"),
        }
    }

    #[test]
    fn test_sync_message_version_negotiate() {
        let msg = SyncMessage::VersionNegotiate {
            version: 1,
            device_id: "device-1".to_string(),
            device_name: "Phone".to_string(),
            os: "android".to_string(),
            models_enabled: vec!["caption".to_string(), "face".to_string()],
        };
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: SyncMessage = serde_json::from_str(&json).unwrap();
        match decoded {
            SyncMessage::VersionNegotiate {
                version,
                device_id,
                device_name,
                os,
                models_enabled,
            } => {
                assert_eq!(version, 1);
                assert_eq!(device_id, "device-1");
                assert_eq!(device_name, "Phone");
                assert_eq!(os, "android");
                assert_eq!(models_enabled.len(), 2);
            }
            _ => panic!("Expected VersionNegotiate"),
        }
    }

    #[test]
    fn test_sync_message_metadata_update() {
        let msg = SyncMessage::MetadataUpdate {
            photo_id: "photo-1".to_string(),
            caption: Some("A beautiful sunset".to_string()),
            aesthetics_score: Some(0.95),
            indexed: 2,
            deleted_at: None,
        };
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: SyncMessage = serde_json::from_str(&json).unwrap();
        match decoded {
            SyncMessage::MetadataUpdate {
                photo_id,
                caption,
                aesthetics_score,
                indexed,
                deleted_at,
            } => {
                assert_eq!(photo_id, "photo-1");
                assert_eq!(caption, Some("A beautiful sunset".to_string()));
                assert_eq!(aesthetics_score, Some(0.95));
                assert_eq!(indexed, 2);
                assert_eq!(deleted_at, None);
            }
            _ => panic!("Expected MetadataUpdate"),
        }
    }

    #[test]
    fn test_sync_progress_struct() {
        let progress = SyncProgress {
            device_id: "peer".to_string(),
            status: "Syncing".to_string(),
            phase: SyncPhase::Syncing,
            progress: 50.0,
            bytes_per_second: 1024,
            items_completed: 5,
            items_total: 10,
            filename: None,
            thumbnail: None,
        };
        let json = serde_json::to_string(&progress).unwrap();
        assert!(json.contains("50.0"));
        assert!(json.contains("Syncing"));
        assert!(json.contains("\"phase\":\"syncing\""));
        let parsed: SyncProgress = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.filename, None);
        assert_eq!(parsed.thumbnail, None);
    }

    // ── Person-based live sharing (issue #17, paid tier) ──────────────────

    fn person_share_mesh_db() -> (std::path::PathBuf, String, String, String) {
        let dir = std::env::temp_dir().join(format!(
            "siegu_person_share_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.display().to_string();
        let db = Database::new(&config_path);
        let person = db.create_anonymous_person(&[0.1; 128]);
        db.upsert_peer_device(&crate::database::PeerDevice {
            device_id: "grandma-device".to_string(),
            name: "Grandma".to_string(),
            ip: "192.168.1.50".to_string(),
            port: 35225,
            device_type: "desktop".to_string(),
            os: "macOS".to_string(),
            models_enabled: vec![],
            protocol_version: 2,
            storage_used: 0,
            storage_capacity: 0,
            last_seen: "2026-01-01".to_string(),
            photo_count: 0,
            video_count: 0,
            remote_photo_count: 0,
            remote_video_count: 0,
        });
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded, received) VALUES ('photo_a', '/tmp/photo_a.jpg', '2026-01-01', '', 0)",
                [],
            )
            .unwrap();
        db.store_face(crate::database::Face {
            photo_id: "photo_a".to_string(),
            face_id: "face_a".to_string(),
            crop_path: String::new(),
            encoded: String::new(),
            embedding: vec![0.0; 128],
            person_id: Some(person.clone()),
        });
        (dir, config_path, person, "grandma-device".to_string())
    }

    fn set_tier(db: &Database, tier: &str) {
        let mut state = std::collections::HashMap::new();
        state.insert("tier".to_string(), tier.to_string());
        db.set_state(state);
    }

    #[test]
    fn test_person_share_push_photos_requires_pro() {
        let (dir, config_path, person, device) = person_share_mesh_db();
        let db = Database::open(&config_path).unwrap();
        let share_id = db.create_person_share(&person, &device).unwrap();
        assert_eq!(db.list_pending_person_pushes().len(), 1);

        // Free tier: nothing to push, even though a share and a queued photo exist.
        assert!(!MeshManager::is_pro(&config_path));
        assert!(MeshManager::person_share_push_photos(&config_path, &device)
            .unwrap()
            .is_empty());

        // Pro tier: the queued photo is selected for this recipient only.
        set_tier(&db, "paid");
        assert!(MeshManager::is_pro(&config_path));
        let pushes = MeshManager::person_share_push_photos(&config_path, &device).unwrap();
        assert_eq!(pushes.len(), 1);
        assert_eq!(pushes[0].0.share_id, share_id);
        assert_eq!(pushes[0].1.id, "photo_a");

        // A different recipient's channel gets nothing — pushes are scoped
        // to one recipient so photos never leak to the wrong device.
        assert!(
            MeshManager::person_share_push_photos(&config_path, "someone-else")
                .unwrap()
                .is_empty()
        );

        // Tier lapses again: pushes stop immediately.
        set_tier(&db, "free");
        assert!(MeshManager::person_share_push_photos(&config_path, &device)
            .unwrap()
            .is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_person_share_push_photos_drops_stale_photos() {
        let (dir, config_path, person, device) = person_share_mesh_db();
        let db = Database::open(&config_path).unwrap();
        db.create_person_share(&person, &device).unwrap();
        set_tier(&db, "paid");

        // The photo is deleted from the library but its queue row remains.
        db.connection
            .execute("DELETE FROM photo WHERE id = 'photo_a'", [])
            .unwrap();
        assert_eq!(
            MeshManager::person_share_push_photos(&config_path, &device)
                .unwrap()
                .len(),
            0,
            "deleted photo must not be pushed"
        );
        assert!(
            db.list_pending_person_pushes().is_empty(),
            "stale queue row is dropped instead of retried forever"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
