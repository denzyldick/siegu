use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use siegu_core::event_bus::Level;
use siegu_core::ml_engine::worker::start_worker;
use siegu_core::shutdown::ShutdownCoordinator;
use siegu_core::{Database, MlContext};
use tokio::runtime::{Builder, Handle};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::config::RuntimeConfig;
use crate::database::{DatabaseFactory, FileDatabaseFactory};
use crate::error::{RuntimeError, RuntimeResult};
use crate::events::{RuntimeAnalysisCallbacks, RuntimeEvent, RuntimeEventChannel, RuntimeEvents};

/// The UI-agnostic process runtime. Owns the Tokio executor, the database, the
/// ML worker, the event bus and the shutdown coordinator. Neither Tauri nor any
/// UI framework appears in this type.
pub struct Runtime {
    config: RuntimeConfig,
    database_factory: Arc<dyn DatabaseFactory>,
    database: Arc<Mutex<Database>>,
    ml: Option<MlContext>,
    events: RuntimeEvents,
    shutdown_coordinator: ShutdownCoordinator,
    tokio: tokio::runtime::Runtime,
}

impl Runtime {
    /// Bring up a runtime and hand the caller the single typed event receiver.
    /// Must be called outside an existing Tokio runtime: this type owns its
    /// executor so that UIs and the Tauri shell can share the same lifecycle.
    pub fn start(config: RuntimeConfig) -> RuntimeResult<(Self, UnboundedReceiver<RuntimeEvent>)> {
        if Handle::try_current().is_ok() {
            return Err(RuntimeError::NestedRuntime);
        }

        let factory: Arc<dyn DatabaseFactory> =
            Arc::new(FileDatabaseFactory::new(config.config_path.clone()));
        let database = factory.open()?;

        let channel = RuntimeEventChannel::new();
        let receiver = channel.receiver;
        let events = channel.events;
        let shutdown_coordinator = ShutdownCoordinator::new();

        let mut builder = Builder::new_multi_thread();
        builder.thread_name("siegu-runtime").enable_all();
        if config.worker_threads > 0 {
            builder.worker_threads(config.worker_threads);
        }
        let tokio = builder.build()?;

        let config_path = config.config_path.to_str().ok_or_else(|| {
            RuntimeError::InvalidConfigPath(config.config_path.display().to_string())
        })?;
        events.send(RuntimeEvent::Started {
            config_path: config_path.to_string(),
        })?;
        events.log(
            Level::Info,
            &format!("siegu runtime started at {config_path}"),
        );

        let ml = config.start_ml_worker.then(|| {
            let callbacks =
                RuntimeAnalysisCallbacks::new(events.clone(), shutdown_coordinator.clone());
            start_worker(callbacks, config_path.to_string(), config.ml_batch_size)
        });

        Ok((
            Self {
                config,
                database_factory: factory,
                database: Arc::new(Mutex::new(database)),
                ml,
                events,
                shutdown_coordinator,
                tokio,
            },
            receiver,
        ))
    }

    /// Signal shutdown, emit the terminal event and wait for outstanding Tokio
    /// work. Consuming `self` drops the ML sender, which lets the worker thread
    /// drain and exit before this call returns.
    pub fn shutdown(self) {
        let timeout = self.config.shutdown_timeout;
        self.shutdown_coordinator.signal();
        let _ = self.events.send(RuntimeEvent::Shutdown);
        self.events.log(Level::Info, "siegu runtime shutting down");
        self.tokio.shutdown_timeout(timeout);
    }

    pub fn config(&self) -> &RuntimeConfig {
        &self.config
    }

    pub fn config_path(&self) -> &PathBuf {
        &self.config.config_path
    }

    pub fn database(&self) -> Arc<Mutex<Database>> {
        self.database.clone()
    }

    pub fn database_factory(&self) -> &Arc<dyn DatabaseFactory> {
        &self.database_factory
    }

    pub fn ml(&self) -> Option<&MlContext> {
        self.ml.as_ref()
    }

    pub fn events(&self) -> &RuntimeEvents {
        &self.events
    }

    pub fn tokio_handle(&self) -> Handle {
        self.tokio.handle().clone()
    }

    pub fn shutdown_coordinator(&self) -> ShutdownCoordinator {
        self.shutdown_coordinator.clone()
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown_coordinator.is_shutdown()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("siegu-runtime-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn start_test_runtime(tag: &str) -> (Runtime, UnboundedReceiver<RuntimeEvent>) {
        let config = RuntimeConfig::new(temp_config(tag)).without_ml_worker();
        Runtime::start(config).expect("runtime starts")
    }

    #[test]
    fn start_returns_runtime_and_event_receiver() {
        let path = temp_config("start");
        let (runtime, mut receiver) = start_test_runtime("start");

        assert_eq!(runtime.config_path(), &path);
        assert!(path.join("siegu.db").exists());
        assert!(runtime.ml().is_none());
        assert!(!runtime.is_shutdown());

        match receiver.try_recv() {
            Ok(RuntimeEvent::Started { config_path }) => {
                assert_eq!(config_path, path.to_string_lossy());
            }
            other => panic!("expected Started event, got {other:?}"),
        }

        let coordinator = runtime.shutdown_coordinator();
        runtime.shutdown();
        assert!(coordinator.is_shutdown());

        let mut saw_shutdown = false;
        while let Ok(event) = receiver.try_recv() {
            if matches!(event, RuntimeEvent::Shutdown) {
                saw_shutdown = true;
            }
        }
        assert!(saw_shutdown, "shutdown must emit a terminal event");
    }

    #[test]
    fn shutdown_reaches_every_cloned_coordinator() {
        let (runtime, _receiver) = start_test_runtime("coordinator");
        let coordinator = runtime.shutdown_coordinator();
        let observer = runtime.shutdown_coordinator();
        runtime.shutdown();
        assert!(coordinator.is_shutdown());
        assert!(observer.is_shutdown());
    }

    #[test]
    fn start_rejects_nested_tokio_runtimes() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let config = RuntimeConfig::new(temp_config("nested")).without_ml_worker();
            let result = Runtime::start(config);
            assert!(matches!(result, Err(RuntimeError::NestedRuntime)));
        });
    }

    #[test]
    fn runtime_can_own_an_ml_context() {
        let config = RuntimeConfig::new(temp_config("ml"));
        assert!(config.start_ml_worker);
        let (runtime, _receiver) = Runtime::start(config).expect("runtime with ML starts");
        assert!(runtime.ml().is_some());
        runtime.shutdown();
    }
}
