use std::path::{Path, PathBuf};
use std::time::Duration;

use siegu_core::config::default_config_dir;

/// Data needed to bring up a runtime. UIs must not reach into `siegu-core` for
/// paths or thread counts; they build one of these instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    /// Directory holding `siegu.db`, model state and face crops.
    pub config_path: PathBuf,
    /// Tokio worker threads. Zero means "let Tokio decide".
    pub worker_threads: usize,
    /// Start the shared ML worker at boot. Turn off for read-only guests and
    /// tests that do not need analysis.
    pub start_ml_worker: bool,
    /// Photos handed to the ML worker per bulk batch.
    pub ml_batch_size: usize,
    /// How long `shutdown` waits for outstanding Tokio work.
    pub shutdown_timeout: Duration,
}

impl RuntimeConfig {
    pub fn new(config_path: impl Into<PathBuf>) -> Self {
        Self {
            config_path: config_path.into(),
            worker_threads: 0,
            start_ml_worker: true,
            ml_batch_size: 32,
            shutdown_timeout: Duration::from_secs(5),
        }
    }

    pub fn with_config_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.config_path = path.into();
        self
    }

    pub fn with_worker_threads(mut self, threads: usize) -> Self {
        self.worker_threads = threads;
        self
    }

    pub fn with_ml_batch_size(mut self, size: usize) -> Self {
        self.ml_batch_size = size.max(1);
        self
    }

    pub fn without_ml_worker(mut self) -> Self {
        self.start_ml_worker = false;
        self
    }

    pub fn with_shutdown_timeout(mut self, timeout: Duration) -> Self {
        self.shutdown_timeout = timeout;
        self
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self::new(default_config_dir())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_use_the_app_config_dir() {
        let config = RuntimeConfig::default();
        assert_eq!(config.config_path, default_config_dir());
        assert!(config.start_ml_worker);
        assert_eq!(config.ml_batch_size, 32);
        assert_eq!(config.shutdown_timeout, Duration::from_secs(5));
    }

    #[test]
    fn builders_are_chainable_and_validate_sizes() {
        let config = RuntimeConfig::new("/tmp/siegu-runtime-config")
            .with_worker_threads(4)
            .with_ml_batch_size(0)
            .without_ml_worker()
            .with_shutdown_timeout(Duration::from_millis(250));
        assert_eq!(config.worker_threads, 4);
        assert_eq!(config.ml_batch_size, 1);
        assert!(!config.start_ml_worker);
        assert_eq!(config.shutdown_timeout, Duration::from_millis(250));
    }
}
