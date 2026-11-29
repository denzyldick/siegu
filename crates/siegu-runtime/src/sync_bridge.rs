//! UI-agnostic forwarding of WebRTC/sync events.
//!
//! `MeshTransport` reports progress and state through `siegu_core::SyncEvent`.
//! Adapters used to each reimplement the throttling and the event names, which
//! made it easy for the GPUI and Tauri clients to drift apart. This bridge owns
//! the shared policy and emits the same names/payloads onto the runtime event
//! bus; adapters only supply their own bus implementation and side effects.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use siegu_core::event_bus::{ArcEventBus, Level};
use siegu_core::{SyncPhase, SyncProgress};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::events::{RuntimeEvent, RuntimeEventChannel, RuntimeEvents};

/// Per-chunk progress arrives hundreds of times per second. File start events
/// and completion always pass through; plain chunk updates are rate limited.
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone)]
pub struct SyncBridge {
    events: RuntimeEvents,
    last_progress: Arc<Mutex<Option<Instant>>>,
}

use std::sync::Arc;

impl SyncBridge {
    pub fn new(events: RuntimeEvents) -> Self {
        Self {
            events,
            last_progress: Arc::new(Mutex::new(None)),
        }
    }

    /// For adapters that only forward legacy event names and do not consume
    /// the typed stream (Tauri). The typed sender is a no-op.
    pub fn from_bus(bus: ArcEventBus) -> Self {
        Self::new(RuntimeEvents::from_bus(bus))
    }

    /// Convenience for adapters that only have a bus: creates a typed channel
    /// and returns its receiver so the UI can consume `RuntimeEvent`s too.
    pub fn with_bus(bus: ArcEventBus) -> (Self, UnboundedReceiver<RuntimeEvent>) {
        let channel = RuntimeEventChannel::with_bus(bus);
        let receiver = channel.receiver;
        (Self::new(channel.events), receiver)
    }

    /// `webrtc-state` keeps its legacy string payload for the Vue client.
    pub fn state(&self, state: &str) {
        let _ = self.events.send(RuntimeEvent::SyncState {
            state: state.to_string(),
        });
        self.events.emit("webrtc-state", serde_json::json!(state));
    }

    pub fn log(&self, message: &str) {
        self.events.log(Level::Info, message);
    }

    pub fn error(&self, error: &str) {
        self.events.log(Level::Error, error);
        self.emit("sync-error", serde_json::json!(error));
    }

    /// Forward a legacy event name/payload without an extra typed log event.
    pub fn emit(&self, name: &str, payload: serde_json::Value) {
        self.events.emit(name, payload);
    }

    /// Emit `sync-progress` when the throttle allows it. Returns `true` when a
    /// payload was emitted, so adapters can run side effects (activity pings)
    /// at exactly the same cadence.
    pub fn progress(&self, progress: &SyncProgress) -> bool {
        let always_emit = progress.filename.is_some()
            || progress.phase == SyncPhase::Completed
            || progress.progress >= 100.0;
        let now = Instant::now();
        let allowed = match self.last_progress.lock() {
            Ok(mut last) => {
                let ok = last
                    .as_ref()
                    .map(|t| now.duration_since(*t) >= PROGRESS_EMIT_INTERVAL)
                    .unwrap_or(true);
                if ok {
                    *last = Some(now);
                }
                ok
            }
            Err(_) => true,
        };
        if !always_emit && !allowed {
            return false;
        }
        let _ = self.events.send(RuntimeEvent::SyncProgress {
            phase: format!("{:?}", progress.phase),
            percent: progress.progress as f64,
        });
        match serde_json::to_value(progress) {
            Ok(payload) => self.events.emit("sync-progress", payload),
            Err(error) => tracing::warn!("could not serialize sync progress: {error}"),
        }
        true
    }

    pub fn events(&self) -> &RuntimeEvents {
        &self.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::RuntimeEventChannel;

    fn progress(percent: f32, filename: Option<&str>) -> SyncProgress {
        SyncProgress {
            device_id: "peer".to_string(),
            status: "transfer".to_string(),
            phase: SyncPhase::Syncing,
            progress: percent,
            bytes_per_second: 0,
            items_completed: 1,
            items_total: 2,
            filename: filename.map(str::to_string),
            thumbnail: None,
        }
    }

    fn drain(channel: &mut RuntimeEventChannel) -> Vec<RuntimeEvent> {
        let mut events = Vec::new();
        while let Ok(event) = channel.receiver.try_recv() {
            events.push(event);
        }
        events
    }

    #[test]
    fn state_and_log_reach_the_typed_channel_and_bus() {
        let mut channel = RuntimeEventChannel::new();
        let bridge = SyncBridge::new(channel.events.clone());
        bridge.state("connected");
        bridge.log("peer announced");
        bridge.error("sync failed");

        let events = drain(&mut channel);
        assert!(events.contains(&RuntimeEvent::SyncState {
            state: "connected".to_string(),
        }));
        assert!(events.contains(&RuntimeEvent::Log {
            level: Level::Info,
            message: "peer announced".to_string(),
        }));
        assert!(events.contains(&RuntimeEvent::Custom {
            name: "webrtc-state".to_string(),
            payload: serde_json::json!("connected"),
        }));
        assert!(events.contains(&RuntimeEvent::Custom {
            name: "sync-error".to_string(),
            payload: serde_json::json!("sync failed"),
        }));
    }

    #[test]
    fn progress_is_throttled_but_file_starts_and_completion_pass_through() {
        let mut channel = RuntimeEventChannel::new();
        let bridge = SyncBridge::new(channel.events.clone());

        assert!(bridge.progress(&progress(10.0, None)));
        assert!(!bridge.progress(&progress(11.0, None)));
        assert!(bridge.progress(&progress(12.0, Some("IMG_1.jpg"))));
        let events = drain(&mut channel);
        let progress_events: Vec<_> = events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    RuntimeEvent::Custom { name, .. } if name == "sync-progress"
                )
            })
            .collect();
        assert_eq!(progress_events.len(), 2);
        assert!(events.iter().any(|event| matches!(
            event,
            RuntimeEvent::SyncProgress { percent, .. } if *percent == 10.0
        )));
    }
}
