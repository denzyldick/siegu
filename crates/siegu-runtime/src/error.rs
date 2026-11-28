use thiserror::Error;

/// Errors produced while starting, configuring or shutting down a runtime.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// `Runtime::start` owns its Tokio runtime, so it cannot be called from a
    /// thread that is already inside one.
    #[error("cannot start a siegu runtime inside another Tokio runtime")]
    NestedRuntime,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("file watcher error: {0}")]
    Watcher(#[from] notify::Error),

    #[error("core error: {0}")]
    Core(#[from] siegu_core::error::SieguError),

    #[error("invalid config path: {0}")]
    InvalidConfigPath(String),

    /// The event receiver was dropped by the consumer.
    #[error("runtime event channel is closed")]
    EventChannelClosed,

    #[error("{0}")]
    Other(String),
}

impl RuntimeError {
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }
}

pub type RuntimeResult<T> = std::result::Result<T, RuntimeError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_readable_messages() {
        let err = RuntimeError::NestedRuntime;
        assert!(err.to_string().contains("another Tokio runtime"));

        let err = RuntimeError::InvalidConfigPath("nope".to_string());
        assert_eq!(err.to_string(), "invalid config path: nope");
    }
}
