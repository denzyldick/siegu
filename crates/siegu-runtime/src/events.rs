use siegu_core::event_bus::{ArcEventBus, EventBus, Level};
use siegu_core::ml_engine::pipeline::PhotoResult;
use siegu_core::ml_engine::worker::AnalysisCallbacks;
use siegu_core::shutdown::ShutdownCoordinator;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::error::{RuntimeError, RuntimeResult};

/// Typed events emitted by the runtime. UIs subscribe to the receiver returned
/// by [`crate::Runtime::start`] instead of parsing Tauri event payloads.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RuntimeEvent {
    Started {
        config_path: String,
    },
    Log {
        level: Level,
        message: String,
    },
    AnalysisProgress {
        completed: usize,
        total: usize,
        avg_ms: f64,
    },
    AnalysisComplete {
        photo_id: String,
        model: Option<String>,
    },
    MetadataUpdated {
        photo_id: String,
    },
    ModelStatus {
        model: String,
        status: String,
        pending: usize,
        total: usize,
    },
    ScanComplete,
    /// WebRTC connection state as reported by `SyncEvent::on_state_change`.
    SyncState {
        state: String,
    },
    SyncProgress {
        phase: String,
        percent: f64,
    },
    /// Untyped core/Tauri bridge events, preserved so adapters can forward
    /// existing event names without changing the Vue client.
    Custom {
        name: String,
        payload: serde_json::Value,
    },
    Shutdown,
}

/// Bridges `EventBus::emit`/`log` into the typed runtime channel.
struct ChannelEventBus {
    tx: UnboundedSender<RuntimeEvent>,
}

impl EventBus for ChannelEventBus {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        let _ = self.tx.send(RuntimeEvent::Custom {
            name: event.to_string(),
            payload,
        });
    }

    fn log(&self, level: Level, message: &str) {
        let _ = self.tx.send(RuntimeEvent::Log {
            level,
            message: message.to_string(),
        });
    }
}

/// Cloneable handle used by the runtime and by adapters to publish events.
#[derive(Clone)]
pub struct RuntimeEvents {
    tx: UnboundedSender<RuntimeEvent>,
    bus: ArcEventBus,
}

impl RuntimeEvents {
    /// Use an existing bus for events but discard the typed stream. Adapters
    /// that only forward legacy event names (Tauri) use this to avoid holding
    /// an unbounded receiver they never drain.
    pub fn from_bus(bus: ArcEventBus) -> Self {
        let (tx, receiver) = mpsc::unbounded_channel();
        drop(receiver);
        Self { tx, bus }
    }

    pub fn send(&self, event: RuntimeEvent) -> RuntimeResult<()> {
        self.tx
            .send(event)
            .map_err(|_| RuntimeError::EventChannelClosed)
    }

    pub fn bus(&self) -> ArcEventBus {
        self.bus.clone()
    }

    pub fn emit(&self, name: &str, payload: serde_json::Value) {
        self.bus.emit(name, payload);
    }

    pub fn log(&self, level: Level, message: &str) {
        self.bus.log(level, message);
    }
}

/// A fresh event channel: a cloneable sender plus the single consumer receiver.
pub struct RuntimeEventChannel {
    pub events: RuntimeEvents,
    pub receiver: UnboundedReceiver<RuntimeEvent>,
}

impl RuntimeEventChannel {
    pub fn new() -> Self {
        let (tx, receiver) = mpsc::unbounded_channel();
        let bus = ArcEventBus::new(ChannelEventBus { tx: tx.clone() });
        Self::from_parts(tx, receiver, bus)
    }

    /// Build a channel whose bus forwards into an already-configured event
    /// bus (e.g. Tauri's app emitter) while keeping a typed stream for the UI.
    pub fn with_bus(bus: ArcEventBus) -> Self {
        let (tx, receiver) = mpsc::unbounded_channel();
        Self::from_parts(tx, receiver, bus)
    }

    fn from_parts(
        tx: UnboundedSender<RuntimeEvent>,
        receiver: UnboundedReceiver<RuntimeEvent>,
        bus: ArcEventBus,
    ) -> Self {
        Self {
            events: RuntimeEvents { tx, bus },
            receiver,
        }
    }
}

impl Default for RuntimeEventChannel {
    fn default() -> Self {
        Self::new()
    }
}

/// Adapts siegu-core ML callbacks into runtime events. Shared by GPUI and the
/// Tauri bridge so both UIs see the same progress and model status updates.
#[derive(Clone)]
pub struct RuntimeAnalysisCallbacks {
    events: RuntimeEvents,
    shutdown: ShutdownCoordinator,
}

impl RuntimeAnalysisCallbacks {
    pub fn new(events: RuntimeEvents, shutdown: ShutdownCoordinator) -> Self {
        Self { events, shutdown }
    }
}

impl AnalysisCallbacks for RuntimeAnalysisCallbacks {
    fn on_photo_complete(
        &self,
        photo_id: &str,
        _location: &str,
        _result: &PhotoResult,
        _remaining: usize,
        progress_model: Option<&str>,
        _is_bulk: bool,
    ) {
        let _ = self.events.send(RuntimeEvent::AnalysisComplete {
            photo_id: photo_id.to_string(),
            model: progress_model.map(str::to_string),
        });
    }

    fn on_metadata_updated(
        &self,
        photo_id: &str,
        _caption: Option<&str>,
        _aesthetics_score: Option<f64>,
    ) {
        let _ = self.events.send(RuntimeEvent::MetadataUpdated {
            photo_id: photo_id.to_string(),
        });
    }

    fn on_scan_complete(&self) {
        let _ = self.events.send(RuntimeEvent::ScanComplete);
    }

    fn on_progress(&self, completed: usize, total: usize, avg_ms: f64) {
        let _ = self.events.send(RuntimeEvent::AnalysisProgress {
            completed,
            total,
            avg_ms,
        });
    }

    fn on_model_status(&self, model: &str, status: &str, pending: usize, total: usize) {
        let _ = self.events.send(RuntimeEvent::ModelStatus {
            model: model.to_string(),
            status: status.to_string(),
            pending,
            total,
        });
    }

    fn on_ep_selected(&self, ep: &str) {
        self.events
            .log(Level::Info, &format!("ONNX execution provider: {ep}"));
    }

    fn on_log(&self, message: &str) {
        self.events.log(Level::Info, message);
    }

    fn should_abort(&self) -> bool {
        self.shutdown.is_shutdown()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(channel: &mut RuntimeEventChannel) -> Vec<RuntimeEvent> {
        let mut events = Vec::new();
        while let Ok(event) = channel.receiver.try_recv() {
            events.push(event);
        }
        events
    }

    #[test]
    fn event_bus_forwards_to_the_typed_receiver() {
        let mut channel = RuntimeEventChannel::new();
        channel
            .events
            .emit("scan.progress", serde_json::json!({"scanned": 2}));
        channel.events.log(Level::Warn, "watch your step");

        let events = drain(&mut channel);
        assert!(events.contains(&RuntimeEvent::Custom {
            name: "scan.progress".to_string(),
            payload: serde_json::json!({"scanned": 2}),
        }));
        assert!(events.contains(&RuntimeEvent::Log {
            level: Level::Warn,
            message: "watch your step".to_string(),
        }));
    }

    #[test]
    fn analysis_callbacks_emit_typed_events() {
        let mut channel = RuntimeEventChannel::new();
        let shutdown = ShutdownCoordinator::new();
        let callbacks = RuntimeAnalysisCallbacks::new(channel.events.clone(), shutdown.clone());

        callbacks.on_progress(3, 10, 12.5);
        callbacks.on_model_status("clip", "loading", 1, 10);
        callbacks.on_scan_complete();
        assert!(!callbacks.should_abort());

        let events = drain(&mut channel);
        assert!(events.contains(&RuntimeEvent::AnalysisProgress {
            completed: 3,
            total: 10,
            avg_ms: 12.5,
        }));
        assert!(events.contains(&RuntimeEvent::ModelStatus {
            model: "clip".to_string(),
            status: "loading".to_string(),
            pending: 1,
            total: 10,
        }));
        assert!(events.contains(&RuntimeEvent::ScanComplete));

        shutdown.signal();
        assert!(callbacks.should_abort());
    }
}
