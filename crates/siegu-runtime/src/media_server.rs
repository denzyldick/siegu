//! Local HTTP surface used by the webview and by view-only peers.
//!
//! `/media` serves original files from the watched folders, `/thumb` serves
//! cached thumbnails and `/remote` serves bytes received from a peer. All three
//! are UI-agnostic: Tauri and the GPUI desktop start the same server and expose
//! the resulting port through their own state.
//!
//! Security is enforced at the handler boundary: every path is canonicalized
//! and must resolve to a regular file inside an allowed root (the monitored
//! photo folders plus the resolved sync target). Symlinks that escape a root
//! are rejected.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use hex::ToHex;
use sha2::{Digest, Sha256};
use warp::Filter;

use crate::error::{RuntimeError, RuntimeResult};

/// Cache of the monitored photo directories, refreshed on a short TTL so newly
/// added folders become servable without re-opening the database per request.
type DirCache = Arc<std::sync::Mutex<(std::time::Instant, Vec<String>)>>;

const ROOT_CACHE_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(5);
const THUMB_CONCURRENCY: usize = 4;
/// How many distinct videos may transcode at once. Transcodes are CPU/GPU
/// heavy; the server stays responsive for thumbnails and images while one or
/// two run in the background.
const VIDEO_TRANSCODE_CONCURRENCY: usize = 2;
/// VP9 in WebM is decodable by the CEF runtime shipped with the desktop app,
/// unlike the H.264/AAC files most cameras produce.
const TRANSCODE_MAX_WIDTH: u32 = 1920;

/// Refresh the allowlist from the library. Received sync files land under the
/// resolved sync target dir, which is not always one of the monitored photo
/// directories, so it is included or every transferred photo would 404.
pub fn load_allowed_roots(config_path: &str, cache: &DirCache) -> Vec<PathBuf> {
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if guard.0.elapsed() > ROOT_CACHE_MAX_AGE {
        let mut roots = Vec::new();
        match siegu_core::Database::open(config_path) {
            Ok(db) => {
                roots = db.list_directories();
                let state = db.get_state();
                let target = siegu_core::sync_transport::resolve_sync_target_dir(
                    config_path,
                    state.get("sync_path").map(String::as_str),
                    &roots,
                );
                roots.push(target.to_string_lossy().to_string());
            }
            Err(error) => {
                // A corrupt library must not bring down the HTTP server; it
                // simply has no allowed roots until the library is repaired.
                tracing::warn!("media server: could not refresh allowed roots: {error}");
            }
        }
        guard.1 = roots;
        guard.0 = std::time::Instant::now();
    }
    guard.1.iter().map(PathBuf::from).collect()
}

/// The requested file must resolve (after symlink resolution) to a regular file
/// inside one of the monitored photo directories. `Path::starts_with` compares
/// component-wise, so a sibling like `/a/bc` cannot pass the `/a/b` check.
pub fn path_within_roots(roots: &[PathBuf], candidate: &Path) -> bool {
    let canon = match std::fs::canonicalize(candidate) {
        Ok(c) => c,
        Err(_) => return false,
    };
    if !canon.is_file() {
        return false;
    }
    roots.iter().any(|root| {
        std::fs::canonicalize(root)
            .map(|root_canon| canon.starts_with(root_canon))
            .unwrap_or(false)
    })
}

/// Content-addressable key for the on-disk thumbnail cache (hash of the media
/// path). Immutable and stable across restarts, so browsers can cache forever.
pub fn thumb_cache_key(path: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.as_os_str().to_string_lossy().as_bytes());
    hasher.finalize().encode_hex()
}

fn thumb_response(
    bytes: Vec<u8>,
    etag: String,
    is_head: bool,
) -> Result<warp::http::Response<Vec<u8>>, warp::Rejection> {
    warp::http::Response::builder()
        .header("Content-Type", "image/jpeg")
        .header("Cache-Control", "public, max-age=31536000, immutable")
        .header("ETag", format!("\"{etag}\""))
        .header("Content-Length", bytes.len().to_string())
        .body(if is_head { Vec::new() } else { bytes })
        .map_err(|_| warp::reject::not_found())
}

/// Serve a cached or freshly generated 320px thumbnail for a validated media
/// file. Generation runs on the blocking pool behind a semaphore so a page of
/// missing thumbs cannot saturate it.
pub async fn serve_thumbnail(
    path: &Path,
    cache_dir: PathBuf,
    semaphore: Arc<tokio::sync::Semaphore>,
    config_path: &str,
    is_head: bool,
) -> Result<warp::http::Response<Vec<u8>>, warp::Rejection> {
    let key = thumb_cache_key(path);
    let cached = cache_dir.join(format!("{key}.jpg"));
    if let Ok(bytes) = tokio::fs::read(&cached).await {
        return thumb_response(bytes, key, is_head);
    }

    // Serve the 320px JPEG already stored in the library database during
    // import instead of decoding the original file on every cold cache miss.
    if let Ok(db) = siegu_core::Database::open(config_path) {
        let path_lossy = path.to_string_lossy().into_owned();
        if let Ok(Some(bytes)) = tokio::task::spawn_blocking(move || {
            db.get_photo_thumbnail_bytes_by_location(&path_lossy)
        })
        .await
        {
            let _ = tokio::fs::create_dir_all(&cache_dir).await;
            let tmp = cache_dir.join(format!("{key}.tmp"));
            let _ = tokio::fs::write(&tmp, &bytes).await;
            let _ = tokio::fs::rename(&tmp, &cached).await;
            return thumb_response(bytes, key, is_head);
        }
    }

    let _permit = semaphore
        .acquire_owned()
        .await
        .map_err(|_| warp::reject::not_found())?;
    let path_owned = path.to_path_buf();
    let generated = tokio::task::spawn_blocking(move || {
        path_owned
            .to_str()
            .and_then(siegu_core::thumbnail::generate_thumbnail_bytes)
    })
    .await
    .unwrap_or(None);

    match generated {
        Some(bytes) => {
            let _ = tokio::fs::create_dir_all(&cache_dir).await;
            let tmp = cache_dir.join(format!("{key}.tmp"));
            let _ = tokio::fs::write(&tmp, &bytes).await;
            let _ = tokio::fs::rename(&tmp, &cached).await;
            thumb_response(bytes, key, is_head)
        }
        None => Err(warp::reject::not_found()),
    }
}

/// Parse a single HTTP byte-range. Supports `a-b`, `a-` and suffix `-n` forms,
/// clamps an oversized end to the file length and rejects inverted ranges.
pub fn parse_single_range(range: &str, len: u64) -> Option<(u64, u64)> {
    let spec = range.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let a = a.trim().parse::<u64>().ok();
    let b = b.trim().parse::<u64>().ok();
    if a.is_none() && b.is_none() {
        return None;
    }
    let (start, end) = match (a, b) {
        (Some(s), Some(e)) => (s, e.min(len.saturating_sub(1))),
        (Some(s), None) => (s, len.saturating_sub(1)),
        (None, Some(suffix)) => (len.saturating_sub(suffix), len.saturating_sub(1)),
        (None, None) => return None,
    };
    if start > end || start >= len {
        return None;
    }
    Some((start, end))
}

/// Serve one already-validated media file with optional single-range support so
/// the webview can seek in videos.
pub async fn serve_media_file(
    path: &Path,
    range: Option<String>,
    is_head: bool,
) -> Result<warp::http::Response<bytes::Bytes>, warp::Rejection> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let meta = match tokio::fs::metadata(path).await {
        Ok(m) if m.is_file() => m,
        _ => return Err(warp::reject::not_found()),
    };
    let len = meta.len();
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let etag = format!("\"{modified:x}-{len:x}\"");
    let mut builder = warp::http::Response::builder()
        .header("Content-Type", mime.as_ref())
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "public, max-age=3600")
        .header("ETag", &etag);

    let bytes = if let Some(range) = range {
        match parse_single_range(&range, len) {
            Some((start, end)) => {
                let mut file = tokio::fs::File::open(path)
                    .await
                    .map_err(|_| warp::reject::not_found())?;
                file.seek(std::io::SeekFrom::Start(start))
                    .await
                    .map_err(|_| warp::reject::not_found())?;
                let count = (end - start + 1) as usize;
                let mut buf = Vec::with_capacity(count);
                file.take(end - start + 1)
                    .read_to_end(&mut buf)
                    .await
                    .map_err(|_| warp::reject::not_found())?;
                builder = builder
                    .status(warp::http::StatusCode::PARTIAL_CONTENT)
                    .header("Content-Range", format!("bytes {start}-{end}/{len}"))
                    .header("Content-Length", buf.len().to_string());
                Some(bytes::Bytes::from(buf))
            }
            None => {
                builder = builder
                    .status(warp::http::StatusCode::RANGE_NOT_SATISFIABLE)
                    .header("Content-Range", format!("bytes */{len}"))
                    .header("Content-Length", "0");
                Some(bytes::Bytes::new())
            }
        }
    } else {
        let data = tokio::fs::read(path)
            .await
            .map_err(|_| warp::reject::not_found())?;
        builder = builder.header("Content-Length", data.len().to_string());
        Some(bytes::Bytes::from(data))
    };

    let body = if is_head {
        bytes::Bytes::new()
    } else {
        bytes.unwrap_or_default()
    };
    builder.body(body).map_err(|_| warp::reject::not_found())
}

/// Content-addressable key for a transcoded video. The source size and mtime
/// are part of the key so editing or replacing a file invalidates its cache.
pub fn transcode_cache_key(path: &Path, len: u64, modified: u64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.as_os_str().to_string_lossy().as_bytes());
    hasher.update(b"\0");
    hasher.update(len.to_le_bytes());
    hasher.update(modified.to_le_bytes());
    hasher.finalize().encode_hex()
}

fn transcode_output_ok(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > 1024)
        .unwrap_or(false)
}

fn ffmpeg_succeeded(mut command: std::process::Command) -> bool {
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Hardware-accelerated VP9 transcode through VAAPI. Used first because it is
/// several times faster than software encoding on machines with an Intel/AMD
/// iGPU. Returns `false` on any failure so the caller can fall back.
fn transcode_video_vaapi(input: &Path, output: &Path) -> bool {
    let filter = format!("scale='min({TRANSCODE_MAX_WIDTH},iw)':-2,format=nv12,hwupload");
    let mut command = std::process::Command::new("ffmpeg");
    command
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-vaapi_device",
            "/dev/dri/renderD128",
            "-i",
        ])
        .arg(input)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-sn",
            "-dn",
            "-vf",
            &filter,
            "-c:v",
            "vp9_vaapi",
            "-b:v",
            "2200k",
            "-c:a",
            "libopus",
            "-b:a",
            "96k",
            "-f",
            "webm",
        ])
        .arg(output);
    ffmpeg_succeeded(command)
}

/// Portable software fallback (VP8 in WebM). `deadline=realtime` keeps encoding
/// near real time, which matters because the viewer waits for the response.
fn transcode_video_software(input: &Path, output: &Path) -> bool {
    let filter = format!("scale='min({TRANSCODE_MAX_WIDTH},iw)':-2");
    let mut command = std::process::Command::new("ffmpeg");
    command
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(input)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-sn",
            "-dn",
            "-vf",
            &filter,
            "-c:v",
            "libvpx",
            "-deadline",
            "realtime",
            "-cpu-used",
            "8",
            "-b:v",
            "1400k",
            "-c:a",
            "libopus",
            "-b:a",
            "96k",
            "-f",
            "webm",
        ])
        .arg(output);
    ffmpeg_succeeded(command)
}

/// Unique scratch path per transcode. Two requests for the same video can
/// arrive together (a second window, a range retry), and they must not write
/// the same `.tmp` file while ffmpeg runs.
fn transcode_temp_path(output: &Path) -> std::path::PathBuf {
    static NEXT_TMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nonce = NEXT_TMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    output.with_extension(format!("webm.{}-{nonce}.tmp", std::process::id()))
}

/// Transcode `input` to a cache file at `output`, preferring VAAPI and falling
/// back to software VP8. Writes to a temp file first so a cancelled or failed
/// run can never leave a half-written WebM that later looks cacheable.
fn transcode_to_webm(input: &Path, output: &Path) -> bool {
    let Some(parent) = output.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let tmp = transcode_temp_path(output);
    let _ = std::fs::remove_file(&tmp);

    let mut ok = transcode_video_vaapi(input, &tmp) && transcode_output_ok(&tmp);
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        ok = transcode_video_software(input, &tmp) && transcode_output_ok(&tmp);
    }
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    // Another request may have finished the same transcode while this one ran.
    if output.exists() {
        let _ = std::fs::remove_file(&tmp);
        return true;
    }
    if std::fs::rename(&tmp, output).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&tmp);
    output.exists()
}

/// Serve a video as WebM, transcoding and caching it on first request. The
/// webview's Chromium build has no proprietary codecs, so H.264/AAC originals
/// play only after this conversion.
pub async fn serve_transcoded_video(
    path: &Path,
    range: Option<String>,
    is_head: bool,
    cache_dir: PathBuf,
    semaphore: Arc<tokio::sync::Semaphore>,
) -> Result<warp::http::Response<bytes::Bytes>, warp::Rejection> {
    let meta = match tokio::fs::metadata(path).await {
        Ok(meta) if meta.is_file() => meta,
        _ => return Err(warp::reject::not_found()),
    };
    let len = meta.len();
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = transcode_cache_key(path, len, modified);
    let cached = cache_dir.join(format!("{key}.webm"));

    let cache_hit = |path: &Path| {
        std::fs::metadata(path)
            .map(|meta| meta.is_file())
            .unwrap_or(false)
    };

    if !cache_hit(&cached) {
        // Serialise duplicate requests for the same/different videos so a page
        // full of thumbnails cannot spawn an unbounded number of ffmpeg jobs.
        let _permit = semaphore
            .acquire_owned()
            .await
            .map_err(|_| warp::reject::not_found())?;
        if !cache_hit(&cached) {
            let input = path.to_path_buf();
            let output = cached.clone();
            let transcoded =
                tokio::task::spawn_blocking(move || transcode_to_webm(&input, &output))
                    .await
                    .unwrap_or(false);
            if !transcoded {
                tracing::warn!("media server: could not transcode video {}", path.display());
                return Err(warp::reject::not_found());
            }
        }
    }

    serve_media_file(&cached, range, is_head).await
}

/// Serve an in-memory media item fetched over the view-only data channel.
/// Key format: `<photo_id>` for originals, `thumb:<photo_id>` for thumbnails.
async fn serve_remote_media(
    key: String,
    is_head: bool,
    config_path: &str,
) -> Result<warp::http::Response<Vec<u8>>, warp::Rejection> {
    let state = siegu_core::view_only::state();
    let (id, thumbnail) = match key.strip_prefix("thumb:") {
        Some(id) => (id.to_string(), true),
        None => (key.clone(), false),
    };
    let media = match state.get(&key) {
        Some(m) => {
            // Recently viewed originals are evicted last by the storage-cap LRU.
            if !thumbnail {
                if let Ok(db) = siegu_core::Database::open(config_path) {
                    db.touch_photo_opened(&id);
                }
            }
            m
        }
        None => {
            if !state.request_media(&id, thumbnail) {
                return Err(warp::reject::not_found());
            }
            let timeout = if thumbnail {
                std::time::Duration::from_secs(15)
            } else {
                std::time::Duration::from_secs(60)
            };
            state
                .wait_for(&key, timeout)
                .await
                .ok_or_else(warp::reject::not_found)?
        }
    };
    warp::http::Response::builder()
        .header("Content-Type", media.mime)
        .header("Cache-Control", "no-store")
        .header("Content-Length", media.bytes.len())
        .body(if is_head {
            Vec::new()
        } else {
            (*media.bytes).clone()
        })
        .map_err(|_| warp::reject::not_found())
}

/// Owns the background server thread. Dropping the handle gracefully stops
/// the server; [`MediaServer::shutdown`] does the same explicitly.
pub struct MediaServer {
    port: u16,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Drop for MediaServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

impl MediaServer {
    /// Start the server on an ephemeral loopback port and wait until it is
    /// listening. Errors from runtime creation or binding are reported to the
    /// caller instead of leaving a dead port in UI state.
    pub fn start(config_path: impl Into<String>) -> RuntimeResult<Self> {
        let config_path = config_path.into();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let runtime = tokio::runtime::Runtime::new()
            .map_err(|e| RuntimeError::Other(format!("failed to create tokio runtime: {e}")))?;
        let handle = runtime.handle().clone();
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();

        std::thread::Builder::new()
            .name("siegu-media-server".to_string())
            .spawn(move || {
                handle.block_on(async move {
                    if let Err(error) = serve_forever(config_path, tx, shutdown_rx).await {
                        tracing::error!("media server stopped: {error}");
                    }
                });
                drop(runtime);
            })
            .map_err(|error| {
                RuntimeError::Other(format!("failed to spawn media server: {error}"))
            })?;

        match rx.recv() {
            Ok(port) => Ok(Self {
                port,
                shutdown: Some(shutdown_tx),
            }),
            Err(error) => Err(RuntimeError::Other(format!(
                "media server thread stopped: {error}"
            ))),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Stop the server thread and release the listening socket.
    pub fn shutdown(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

async fn serve_forever(
    config_path: String,
    ready: std::sync::mpsc::SyncSender<u16>,
    shutdown: tokio::sync::oneshot::Receiver<()>,
) -> Result<(), String> {
    let cache: DirCache = Arc::new(std::sync::Mutex::new((
        std::time::Instant::now(),
        Vec::new(),
    )));
    let thumb_semaphore: Arc<tokio::sync::Semaphore> =
        Arc::new(tokio::sync::Semaphore::new(THUMB_CONCURRENCY));
    let thumb_cache_dir = Path::new(&config_path).join("thumbs");
    let remote_config = config_path.clone();

    let media_config = config_path.clone();
    let media_cache = Arc::clone(&cache);
    let media = warp::get()
        .or(warp::head())
        .unify()
        .and(warp::path("media"))
        .and(warp::path::tail())
        .and(warp::header::optional::<String>("range"))
        .and(warp::method())
        .and_then(
            move |tail: warp::path::Tail, range: Option<String>, method| {
                let cache = Arc::clone(&media_cache);
                let config = media_config.clone();
                async move {
                    // The frontend encodes the absolute file path as
                    // `/media/<percent-encoded path>`; anything outside the
                    // monitored photo directories is rejected.
                    let decoded = percent_encoding::percent_decode_str(tail.as_str())
                        .decode_utf8_lossy()
                        .into_owned();
                    let roots = load_allowed_roots(&config, &cache);
                    let path = PathBuf::from(decoded);
                    if !path_within_roots(&roots, &path) {
                        return Err(warp::reject::not_found());
                    }
                    let is_head = method == warp::http::Method::HEAD;
                    serve_media_file(&path, range, is_head).await
                }
            },
        )
        .boxed();

    let thumb_config = config_path.clone();
    let thumb_cache = Arc::clone(&cache);
    let thumb = warp::get()
        .or(warp::head())
        .unify()
        .and(warp::path("thumb"))
        .and(warp::path::tail())
        .and(warp::method())
        .and_then(move |tail: warp::path::Tail, method| {
            let cache = Arc::clone(&thumb_cache);
            let config = thumb_config.clone();
            let cache_dir = thumb_cache_dir.clone();
            let semaphore = Arc::clone(&thumb_semaphore);
            async move {
                let decoded = percent_encoding::percent_decode_str(tail.as_str())
                    .decode_utf8_lossy()
                    .into_owned();
                let roots = load_allowed_roots(&config, &cache);
                let path = PathBuf::from(decoded);
                if !path_within_roots(&roots, &path) {
                    return Err(warp::reject::not_found());
                }
                let is_head = method == warp::http::Method::HEAD;
                serve_thumbnail(&path, cache_dir, semaphore, &config, is_head).await
            }
        })
        .boxed();

    let remote = warp::get()
        .or(warp::head())
        .unify()
        .and(warp::path!("remote" / String))
        .and(warp::method())
        .and_then(move |key: String, method| {
            let config_path = remote_config.clone();
            async move {
                let is_head = method == warp::http::Method::HEAD;
                serve_remote_media(key, is_head, &config_path).await
            }
        })
        .boxed();

    // `/video` mirrors `/media` but returns a WebM the embedded CEF build can
    // actually decode (no proprietary H.264/AAC support there). Transcodes are
    // cached by source path + size + mtime under `<config>/video_cache`.
    let video_config = config_path.clone();
    let video_roots = Arc::clone(&cache);
    let video_cache_dir = Path::new(&config_path).join("video_cache");
    let video_semaphore: Arc<tokio::sync::Semaphore> =
        Arc::new(tokio::sync::Semaphore::new(VIDEO_TRANSCODE_CONCURRENCY));
    let video = warp::get()
        .or(warp::head())
        .unify()
        .and(warp::path("video"))
        .and(warp::path::tail())
        .and(warp::header::optional::<String>("range"))
        .and(warp::method())
        .and_then(
            move |tail: warp::path::Tail, range: Option<String>, method| {
                let cache = Arc::clone(&video_roots);
                let config = video_config.clone();
                let cache_dir = video_cache_dir.clone();
                let semaphore = Arc::clone(&video_semaphore);
                async move {
                    let decoded = percent_encoding::percent_decode_str(tail.as_str())
                        .decode_utf8_lossy()
                        .into_owned();
                    let roots = load_allowed_roots(&config, &cache);
                    let path = PathBuf::from(decoded);
                    if !path_within_roots(&roots, &path) {
                        return Err(warp::reject::not_found());
                    }
                    let is_head = method == warp::http::Method::HEAD;
                    serve_transcoded_video(&path, range, is_head, cache_dir, semaphore).await
                }
            },
        )
        .boxed();

    let addr: std::net::SocketAddr = ([127, 0, 0, 1], 0).into();
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("failed to bind to {addr}: {e}"))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("failed to read local address: {e}"))?;
    // Report the port before entering `run`, so `start` only returns once the
    // socket is live. The caller holds the same runtime we block on and can
    // stop the server with `MediaServer::shutdown`.
    let _ = ready.send(addr.port());
    warp::serve(media.or(thumb).or(remote).or(video))
        .incoming(listener)
        .graceful(async {
            let _ = shutdown.await;
        })
        .run()
        .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn path_within_roots_accepts_file_inside_photo_dir() {
        let root = tempfile::tempdir().unwrap();
        let photo_dir = root.path().join("photos");
        std::fs::create_dir(&photo_dir).unwrap();
        let file = photo_dir.join("IMG_0001.jpg");
        std::fs::write(&file, b"jpeg").unwrap();

        assert!(path_within_roots(&[photo_dir], &file));
    }

    #[test]
    fn path_within_roots_rejects_outside_file_and_sibling_prefix() {
        let root = tempfile::tempdir().unwrap();
        let photo_dir = root.path().join("photo");
        let sibling = root.path().join("photo2");
        std::fs::create_dir(&photo_dir).unwrap();
        std::fs::create_dir(&sibling).unwrap();
        let outside = sibling.join("a.jpg");
        std::fs::write(&outside, b"jpeg").unwrap();

        assert!(!path_within_roots(&[photo_dir], &outside));
    }

    #[cfg(unix)]
    #[test]
    fn path_within_roots_rejects_symlink_escape() {
        let root = tempfile::tempdir().unwrap();
        let photo_dir = root.path().join("photos");
        std::fs::create_dir(&photo_dir).unwrap();
        let secret = root.path().join("secret.txt");
        std::fs::write(&secret, b"secret").unwrap();
        let link = photo_dir.join("link.jpg");
        std::os::unix::fs::symlink(&secret, &link).unwrap();

        assert!(!path_within_roots(&[photo_dir], &link));
    }

    #[test]
    fn transcode_cache_key_tracks_source_metadata() {
        let path = Path::new("/photos/a.mp4");
        assert_eq!(
            transcode_cache_key(path, 100, 200),
            transcode_cache_key(path, 100, 200)
        );
        assert_ne!(
            transcode_cache_key(path, 100, 200),
            transcode_cache_key(path, 101, 200)
        );
        assert_ne!(
            transcode_cache_key(path, 100, 200),
            transcode_cache_key(path, 100, 201)
        );
    }

    #[test]
    fn parse_single_range_handles_all_forms_and_invalid_input() {
        assert_eq!(parse_single_range("bytes=10-", 100), Some((10, 99)));
        assert_eq!(parse_single_range("bytes=10-20", 100), Some((10, 20)));
        assert_eq!(parse_single_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(parse_single_range("bytes=90-", 100), Some((90, 99)));
        assert_eq!(parse_single_range("bytes=50-10", 100), None);
        assert_eq!(parse_single_range("bytes=200-", 100), None);
        assert_eq!(parse_single_range("bananas", 100), None);
    }

    #[test]
    fn media_handler_serves_ranges_and_rejects_outside_paths() {
        let root = tempfile::tempdir().unwrap();
        let photo_dir = root.path().join("photos");
        std::fs::create_dir(&photo_dir).unwrap();
        let file = photo_dir.join("a.bin");
        {
            let mut f = std::fs::File::create(&file).unwrap();
            let data: Vec<u8> = (0..=255).collect();
            f.write_all(&data).unwrap();
        }

        let cache: DirCache = Arc::new(std::sync::Mutex::new((
            std::time::Instant::now(),
            vec![photo_dir.display().to_string()],
        )));
        let rt = tokio::runtime::Runtime::new().unwrap();
        let port = rt.block_on(async {
            let media = warp::get()
                .and(warp::path("media"))
                .and(warp::path::tail())
                .and(warp::header::optional::<String>("range"))
                .and_then(move |tail: warp::path::Tail, range: Option<String>| {
                    let cache = Arc::clone(&cache);
                    async move {
                        let decoded = percent_encoding::percent_decode_str(tail.as_str())
                            .decode_utf8_lossy()
                            .into_owned();
                        let roots: Vec<PathBuf> =
                            cache.lock().unwrap().1.iter().map(PathBuf::from).collect();
                        let path = PathBuf::from(decoded);
                        if !path_within_roots(&roots, &path) {
                            return Err(warp::reject::not_found());
                        }
                        serve_media_file(&path, range, false).await
                    }
                });
            let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
                .await
                .unwrap();
            let addr = listener.local_addr().unwrap();
            tokio::spawn(async move { warp::serve(media.boxed()).incoming(listener).run().await });
            addr.port()
        });

        rt.block_on(async move {
            use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};

            let encoded = utf8_percent_encode(file.to_str().unwrap(), NON_ALPHANUMERIC).to_string();
            let url = format!("http://127.0.0.1:{port}/media/{encoded}");
            let client = reqwest::Client::new();

            let full = client.get(&url).send().await.unwrap();
            assert_eq!(full.status(), reqwest::StatusCode::OK);
            assert_eq!(full.bytes().await.unwrap().len(), 256);

            let ranged = client
                .get(&url)
                .header("Range", "bytes=10-19")
                .send()
                .await
                .unwrap();
            assert_eq!(ranged.status(), reqwest::StatusCode::PARTIAL_CONTENT);
            assert_eq!(
                ranged
                    .headers()
                    .get("content-range")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                "bytes 10-19/256"
            );
            let body = ranged.bytes().await.unwrap();
            assert_eq!(body.len(), 10);
            assert_eq!(body[0], 10);
            assert_eq!(body[9], 19);

            let unsatisfiable = client
                .get(&url)
                .header("Range", "bytes=500-")
                .send()
                .await
                .unwrap();
            assert_eq!(
                unsatisfiable.status(),
                reqwest::StatusCode::RANGE_NOT_SATISFIABLE
            );

            let outside = format!("http://127.0.0.1:{port}/media/etc%2Fpasswd");
            assert_eq!(
                client.get(&outside).send().await.unwrap().status(),
                reqwest::StatusCode::NOT_FOUND
            );
        });
    }

    #[test]
    fn thumbnail_handler_generates_then_reads_the_disk_cache() {
        let root = tempfile::tempdir().unwrap();
        let photo_dir = root.path().join("photos");
        std::fs::create_dir(&photo_dir).unwrap();
        let file = photo_dir.join("a.jpg");
        {
            let mut out = std::fs::File::create(&file).unwrap();
            let img = image::RgbImage::from_pixel(16, 16, image::Rgb([200, 100, 50]));
            image::codecs::jpeg::JpegEncoder::new(&mut out)
                .encode_image(&img)
                .unwrap();
        }
        let cache_dir = root.path().join("config").join("thumbs");
        let config = root.path().to_str().unwrap().to_string();
        let cache: DirCache = Arc::new(std::sync::Mutex::new((
            std::time::Instant::now(),
            vec![photo_dir.display().to_string()],
        )));
        let semaphore: Arc<tokio::sync::Semaphore> =
            Arc::new(tokio::sync::Semaphore::new(THUMB_CONCURRENCY));
        let cache_dir_check = cache_dir.clone();
        let file_check = file.clone();

        let rt = tokio::runtime::Runtime::new().unwrap();
        let port = rt.block_on(async {
            let thumb = warp::get()
                .and(warp::path("thumb"))
                .and(warp::path::tail())
                .and_then(move |tail: warp::path::Tail| {
                    let cache = Arc::clone(&cache);
                    let cache_dir = cache_dir.clone();
                    let semaphore = Arc::clone(&semaphore);
                    let config = config.clone();
                    async move {
                        let decoded = percent_encoding::percent_decode_str(tail.as_str())
                            .decode_utf8_lossy()
                            .into_owned();
                        let roots: Vec<PathBuf> =
                            cache.lock().unwrap().1.iter().map(PathBuf::from).collect();
                        let path = PathBuf::from(decoded);
                        if !path_within_roots(&roots, &path) {
                            return Err(warp::reject::not_found());
                        }
                        serve_thumbnail(&path, cache_dir, semaphore, &config, false).await
                    }
                });
            let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
                .await
                .unwrap();
            let addr = listener.local_addr().unwrap();
            tokio::spawn(async move { warp::serve(thumb.boxed()).incoming(listener).run().await });
            addr.port()
        });

        rt.block_on(async move {
            use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
            let encoded =
                utf8_percent_encode(file_check.to_str().unwrap(), NON_ALPHANUMERIC).to_string();
            let url = format!("http://127.0.0.1:{port}/thumb/{encoded}");
            let client = reqwest::Client::new();
            let first = client.get(&url).send().await.unwrap();
            assert_eq!(first.status(), reqwest::StatusCode::OK);
            assert_eq!(
                first
                    .headers()
                    .get("content-type")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                "image/jpeg"
            );
            let etag = first
                .headers()
                .get("etag")
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            assert!(cache_dir_check
                .join(format!("{}.jpg", thumb_cache_key(&file_check)))
                .exists());
            let second = client.get(&url).send().await.unwrap();
            assert_eq!(
                second.headers().get("etag").unwrap().to_str().unwrap(),
                etag
            );
        });
    }
}
