//! UI-agnostic ML callback bridge.
//!
//! `siegu-core`'s ML worker reports progress through [`AnalysisCallbacks`].
//! Historically each client rebuilt the same event payloads, throttles and
//! ETA maths in its own callback implementation. This module moves that bridge
//! into `siegu-runtime`: it turns callbacks into named events with stable
//! payloads, throttles the high-frequency ones, and delegates the few
//! platform-specific side effects (caption lookups, metadata sync, shutdown)
//! to small hooks.
//!
//! The names and payloads match the existing Tauri events exactly, so the Vue
//! client keeps working while the GPUI client can use the same bridge with a
//! different [`MlEventSink`].

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use siegu_core::ml_engine::pipeline::PhotoResult;
use siegu_core::ml_engine::worker::AnalysisCallbacks;

/// Where bridge events go. Tauri forwards them to `AppHandle::emit`; GPUI can
/// forward them to its own event bus. The bridge never names a UI framework.
pub trait MlEventSink: Send + Sync {
    /// User-visible event, e.g. the scan activity feed.
    fn emit(&self, name: &str, payload: serde_json::Value);
    /// User-visible log line.
    fn log(&self, message: String);
    /// Developer-only log line; no UI event is emitted.
    fn debug(&self, message: String);
}

/// Metadata written back by the ML worker. The host can forward it to sync.
#[derive(Debug, Clone, PartialEq)]
pub struct MetadataUpdate {
    pub photo_id: String,
    pub caption: Option<String>,
    pub aesthetics_score: Option<f64>,
}

/// Platform-specific side effects the bridge cannot perform on its own.
pub struct MlBridgeHooks {
    /// Whether a photo already has a caption. Used for the "analysis result"
    /// event so the UI can distinguish a fresh caption from a cached one.
    pub has_caption: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    pub on_metadata: Option<Arc<dyn Fn(MetadataUpdate) + Send + Sync>>,
    pub on_scan_complete: Option<Arc<dyn Fn() + Send + Sync>>,
    pub should_abort: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

impl Default for MlBridgeHooks {
    fn default() -> Self {
        Self {
            has_caption: Arc::new(|_| false),
            on_metadata: None,
            on_scan_complete: None,
            should_abort: None,
        }
    }
}

/// Turns ML worker callbacks into throttled, named events.
pub struct MlEventBridge {
    sink: Arc<dyn MlEventSink>,
    hooks: MlBridgeHooks,
    /// EWMA of per-photo wall time in milliseconds, stored as `f64` bits so it
    /// can live in an `AtomicU64`. Starts conservatively at one second. Used
    /// only for the completion log; the ETA is derived from measured
    /// throughput (see [`Self::observe_eta`]).
    progress_avg_ms: AtomicU64,
    last_progress_emit: Mutex<Instant>,
    last_activity_emit: Mutex<Instant>,
    /// Throughput tracker backing the ETA.
    eta: Mutex<EtaState>,
}

/// Measures how fast `remaining` is actually falling so the ETA reflects real
/// end-to-end throughput (including serialized video decodes and slow media),
/// rather than multiplying a per-photo average by an unreliable job count.
#[derive(Default)]
struct EtaState {
    last_remaining: Option<usize>,
    last_observed_at: Option<Instant>,
    /// Photos completed per second, exponentially smoothed.
    rate: f64,
}

impl MlEventBridge {
    pub fn new(sink: Arc<dyn MlEventSink>, hooks: MlBridgeHooks) -> Self {
        Self {
            sink,
            hooks,
            progress_avg_ms: AtomicU64::new(1000f64.to_bits()),
            last_progress_emit: Mutex::new(Instant::now()),
            last_activity_emit: Mutex::new(Instant::now()),
            eta: Mutex::new(EtaState::default()),
        }
    }

    /// Folds a `remaining` observation into the throughput EMA and returns the
    /// estimated **seconds** left, or `None` while there isn't enough
    /// measurement to be honest about it.
    ///
    /// A rise in `remaining` means a new job started, so the tracker
    /// re-baselines instead of treating the jump as negative progress.
    fn observe_eta(&self, remaining: usize) -> Option<f64> {
        let now = Instant::now();
        let mut state = self.eta.lock().unwrap_or_else(|e| e.into_inner());

        if remaining == 0 {
            *state = EtaState::default();
            return Some(0.0);
        }

        if state.last_remaining.is_some_and(|prev| remaining > prev) {
            *state = EtaState {
                last_remaining: Some(remaining),
                last_observed_at: Some(now),
                rate: 0.0,
            };
            return None;
        }

        match (state.last_remaining, state.last_observed_at) {
            (Some(prev), Some(at)) => {
                let dt = now.duration_since(at).as_secs_f64();
                // Ignore sub-quarter-second samples; the next observation folds
                // their progress into a longer, steadier interval.
                if dt >= 0.25 {
                    let done = prev.saturating_sub(remaining);
                    if done > 0 {
                        let instant = done as f64 / dt;
                        state.rate = if state.rate > 0.0 {
                            state.rate * 0.75 + instant * 0.25
                        } else {
                            instant
                        };
                    } else if dt >= 2.0 && state.rate > 0.0 {
                        // Stalled: decay so a wedged run stops promising speed
                        // it isn't delivering.
                        state.rate *= 0.5;
                    }
                    state.last_remaining = Some(remaining);
                    state.last_observed_at = Some(now);
                }
            }
            _ => {
                state.last_remaining = Some(remaining);
                state.last_observed_at = Some(now);
            }
        }

        (state.rate > 0.0).then(|| remaining as f64 / state.rate)
    }

    fn emit_progress(&self, remaining: usize) {
        self.sink.emit(
            "indexing-progress",
            serde_json::json!({ "remaining": remaining }),
        );
        if let Some(eta_seconds) = self.observe_eta(remaining) {
            self.sink
                .emit("indexing-eta", serde_json::json!({ "eta": eta_seconds }));
        }
    }

    fn emit_model_status(
        &self,
        model: &str,
        status: &str,
        pending: usize,
        total: usize,
        reason: Option<&str>,
    ) {
        let mut payload = serde_json::json!({
            "model": model,
            "pending": pending,
            "total": total,
            "status": status,
        });
        if let Some(reason) = reason {
            payload["message"] = serde_json::Value::String(reason.to_string());
        }
        self.sink.emit("model-progress", payload);
    }
}

impl AnalysisCallbacks for MlEventBridge {
    fn on_photo_complete(
        &self,
        photo_id: &str,
        location: &str,
        result: &PhotoResult,
        remaining: usize,
        progress_model: Option<&str>,
        is_bulk: bool,
    ) {
        let now = Instant::now();

        if is_bulk {
            // Bulk indexing never streams per-photo results. Throttle progress
            // to ~1/sec and emit one refresh when the job drains so the grid
            // reloads once instead of once per photo.
            {
                let mut last = self
                    .last_progress_emit
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if now.duration_since(*last) >= Duration::from_secs(1) || remaining == 0 {
                    *last = now;
                    self.emit_progress(remaining);
                }
            }
            // Live "what is being analyzed right now" feed for the scan UI,
            // throttled to ~10 Hz so a 50k backlog cannot flood the IPC.
            {
                let mut last = self
                    .last_activity_emit
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if now.duration_since(*last) >= Duration::from_millis(100) || remaining == 0 {
                    *last = now;
                    self.sink.emit(
                        "analysis-activity",
                        serde_json::json!({
                            "id": photo_id,
                            "location": location,
                            "models": result.completed_models,
                            "remaining": remaining,
                        }),
                    );
                }
            }
        } else {
            let has_caption = (self.hooks.has_caption)(photo_id);
            self.sink.emit(
                "photo-analysis-result",
                serde_json::json!({
                    "id": photo_id,
                    "object_count": result.objects.len(),
                    "face_count": result.face_count,
                    "has_caption": has_caption,
                    "indexed": true,
                    "model_timings": result.model_timings,
                }),
            );
            self.emit_progress(remaining);
        }

        if let Some(model) = progress_model {
            if !is_bulk || remaining == 0 {
                // The per-photo progress event intentionally has no `total`:
                // the Vue client expects the original three-field payload.
                self.sink.emit(
                    "model-progress",
                    serde_json::json!({
                        "model": model,
                        "pending": remaining,
                        "status": if remaining == 0 { "completed" } else { "running" },
                    }),
                );
            }
        }

        if remaining == 0 {
            self.sink
                .emit("indexing-job", serde_json::json!({ "status": "idle" }));
            if is_bulk {
                self.sink.emit("photos-refreshed", serde_json::Value::Null);
            }
        }
    }

    fn on_metadata_updated(
        &self,
        photo_id: &str,
        caption: Option<&str>,
        aesthetics_score: Option<f64>,
    ) {
        self.sink.debug(format!("Metadata updated for {photo_id}"));
        if let Some(hook) = &self.hooks.on_metadata {
            hook(MetadataUpdate {
                photo_id: photo_id.to_string(),
                caption: caption.map(str::to_string),
                aesthetics_score,
            });
        }
    }

    fn on_scan_complete(&self) {
        let avg_ms = f64::from_bits(self.progress_avg_ms.load(Ordering::Relaxed));
        self.sink.log(if avg_ms.is_finite() && avg_ms > 0.0 {
            format!("Indexing finished (avg {avg_ms:.0} ms per photo).")
        } else {
            "Indexing finished.".to_string()
        });
        if let Some(hook) = &self.hooks.on_scan_complete {
            hook();
        }
    }

    fn on_progress(&self, completed: usize, total: usize, avg_ms: f64) {
        if avg_ms.is_finite() && avg_ms > 0.0 {
            self.progress_avg_ms
                .store(avg_ms.to_bits(), Ordering::Relaxed);
        }
        self.sink.emit(
            "indexing-job",
            serde_json::json!({
                "status": "running",
                "completed": completed,
                "total": total,
            }),
        );
        let remaining = total.saturating_sub(completed);
        if remaining > 0 {
            if let Some(eta_seconds) = self.observe_eta(remaining) {
                self.sink
                    .emit("indexing-eta", serde_json::json!({ "eta": eta_seconds }));
            }
        } else {
            self.observe_eta(0);
        }
    }

    fn on_model_status(&self, model: &str, status: &str, pending: usize, total: usize) {
        self.emit_model_status(model, status, pending, total, None);
    }

    fn on_model_status_with_reason(
        &self,
        model: &str,
        status: &str,
        pending: usize,
        total: usize,
        reason: Option<&str>,
    ) {
        self.emit_model_status(model, status, pending, total, reason);
    }

    fn on_ep_selected(&self, ep: &str) {
        self.sink
            .debug(format!("ML Worker: Using {ep} execution provider"));
    }

    fn on_log(&self, message: &str) {
        self.sink.log(message.to_string());
    }

    fn should_abort(&self) -> bool {
        self.hooks
            .should_abort
            .as_ref()
            .map(|hook| hook())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct RecordingSink {
        events: StdMutex<Vec<(String, serde_json::Value)>>,
        logs: StdMutex<Vec<String>>,
    }

    impl MlEventSink for RecordingSink {
        fn emit(&self, name: &str, payload: serde_json::Value) {
            self.events
                .lock()
                .unwrap()
                .push((name.to_string(), payload));
        }

        fn log(&self, message: String) {
            self.logs.lock().unwrap().push(message);
        }

        fn debug(&self, message: String) {
            self.logs.lock().unwrap().push(message);
        }
    }

    fn names(sink: &RecordingSink) -> Vec<String> {
        sink.events
            .lock()
            .unwrap()
            .iter()
            .map(|e| e.0.clone())
            .collect()
    }

    fn payload(sink: &RecordingSink, name: &str) -> serde_json::Value {
        sink.events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|e| e.0 == name)
            .map(|e| e.1.clone())
            .unwrap_or(serde_json::Value::Null)
    }

    fn result() -> PhotoResult {
        let mut result = PhotoResult::default();
        result.objects.push(("cat".into(), "animal".into()));
        result.face_count = 2;
        result.completed_models = vec!["clip"];
        result.model_timings.insert("clip".into(), 12.5);
        result
    }

    #[test]
    fn single_photo_result_keeps_the_vue_payload_shape() {
        let sink = Arc::new(RecordingSink::default());
        let bridge = MlEventBridge::new(sink.clone(), MlBridgeHooks::default());

        bridge.on_photo_complete("p1", "/photos/p1.jpg", &result(), 0, None, false);

        assert_eq!(
            payload(&sink, "photo-analysis-result"),
            serde_json::json!({
                "id": "p1",
                "object_count": 1,
                "face_count": 2,
                "has_caption": false,
                "indexed": true,
                "model_timings": {"clip": 12.5},
            })
        );
        assert_eq!(
            payload(&sink, "indexing-progress"),
            serde_json::json!({"remaining": 0})
        );
        assert_eq!(
            payload(&sink, "indexing-job"),
            serde_json::json!({"status": "idle"})
        );
    }

    #[test]
    fn bulk_completion_uses_one_refresh_and_no_per_photo_result() {
        let sink = Arc::new(RecordingSink::default());
        let bridge = MlEventBridge::new(sink.clone(), MlBridgeHooks::default());

        bridge.on_photo_complete("p1", "/photos/p1.jpg", &result(), 0, Some("clip"), true);

        let emitted = names(&sink);
        assert!(!emitted.contains(&"photo-analysis-result".to_string()));
        assert!(emitted.contains(&"photos-refreshed".to_string()));
        assert!(emitted.contains(&"analysis-activity".to_string()));
        assert_eq!(
            payload(&sink, "analysis-activity"),
            serde_json::json!({
                "id": "p1",
                "location": "/photos/p1.jpg",
                "models": ["clip"],
                "remaining": 0,
            })
        );
        assert_eq!(
            payload(&sink, "model-progress"),
            serde_json::json!({
                "model": "clip",
                "pending": 0,
                "status": "completed",
            })
        );
    }

    #[test]
    fn per_photo_model_progress_keeps_its_three_field_payload() {
        let sink = Arc::new(RecordingSink::default());
        let bridge = MlEventBridge::new(sink.clone(), MlBridgeHooks::default());

        bridge.on_photo_complete("p1", "/p.jpg", &result(), 4, Some("clip"), false);
        assert_eq!(
            payload(&sink, "model-progress"),
            serde_json::json!({
                "model": "clip",
                "pending": 4,
                "status": "running",
            })
        );
    }

    #[test]
    fn bulk_progress_is_throttled_until_the_job_drains() {
        let sink = Arc::new(RecordingSink::default());
        let bridge = MlEventBridge::new(sink.clone(), MlBridgeHooks::default());

        for remaining in [50, 49, 48] {
            bridge.on_photo_complete("p", "/p.jpg", &result(), remaining, None, true);
        }
        assert!(!names(&sink).contains(&"indexing-progress".to_string()));

        bridge.on_photo_complete("p", "/p.jpg", &result(), 0, None, true);
        assert_eq!(
            payload(&sink, "indexing-progress"),
            serde_json::json!({"remaining": 0})
        );
    }

    #[test]
    fn eta_uses_measured_throughput_not_a_constant() {
        let sink = Arc::new(RecordingSink::default());
        let bridge = MlEventBridge::new(sink.clone(), MlBridgeHooks::default());

        // First observation just baselines: no rate yet, so no ETA is emitted.
        bridge.on_progress(0, 10, 250.0);
        assert!(payload(&sink, "indexing-eta").is_null());
        assert_eq!(
            payload(&sink, "indexing-job"),
            serde_json::json!({"status": "running", "completed": 0, "total": 10})
        );

        // After one photo completes in a measurable time, the ETA reflects the
        // measured throughput in seconds — not remaining * a fixed average.
        std::thread::sleep(Duration::from_millis(500));
        bridge.on_progress(1, 10, 250.0);
        // ~1 photo per 0.5s = 2 photos/sec → ~4.5s for 9 remaining
        let eta_s = payload(&sink, "indexing-eta")
            .get("eta")
            .and_then(|v| v.as_f64())
            .unwrap();
        assert!(eta_s > 0.5, "eta should be positive, got {eta_s}");
        assert!(eta_s < 30.0, "eta should be sane, got {eta_s}s");
        assert_eq!(
            payload(&sink, "indexing-job"),
            serde_json::json!({"status": "running", "completed": 1, "total": 10})
        );
    }

    #[test]
    fn reason_and_hooks_are_forwarded_unchanged() {
        let sink = Arc::new(RecordingSink::default());
        let metadata = Arc::new(StdMutex::new(Vec::new()));
        let metadata_hook = metadata.clone();
        let scanned = Arc::new(AtomicU64::new(0));
        let scanned_hook = scanned.clone();
        let hooks = MlBridgeHooks {
            has_caption: Arc::new(|id| id == "captioned"),
            on_metadata: Some(Arc::new(move |update| {
                metadata_hook.lock().unwrap().push(update);
            })),
            on_scan_complete: Some(Arc::new(move || {
                scanned_hook.fetch_add(1, Ordering::Relaxed);
            })),
            should_abort: Some(Arc::new(|| true)),
        };
        let bridge = MlEventBridge::new(sink.clone(), hooks);

        bridge.on_model_status_with_reason("clip", "skipped", 3, 10, Some("low_ram"));
        assert_eq!(
            payload(&sink, "model-progress"),
            serde_json::json!({
                "model": "clip", "pending": 3, "total": 10,
                "status": "skipped", "message": "low_ram",
            })
        );

        bridge.on_metadata_updated("p1", Some("a caption"), Some(0.8));
        assert_eq!(
            *metadata.lock().unwrap(),
            vec![MetadataUpdate {
                photo_id: "p1".into(),
                caption: Some("a caption".into()),
                aesthetics_score: Some(0.8),
            }]
        );

        bridge.on_scan_complete();
        assert_eq!(scanned.load(Ordering::Relaxed), 1);
        assert!(bridge.should_abort());
        assert!(sink
            .logs
            .lock()
            .unwrap()
            .iter()
            .any(|m| m.contains("Indexing finished")));

        bridge.on_photo_complete("captioned", "/p.jpg", &result(), 0, None, false);
        assert_eq!(payload(&sink, "photo-analysis-result")["has_caption"], true);
    }
}
