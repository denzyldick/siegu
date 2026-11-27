use std::fmt::Debug;
use std::path::{Path, PathBuf};

use siegu_core::Database;

use crate::error::{RuntimeError, RuntimeResult};

/// Owns how a runtime obtains a database handle. Tests and future in-memory
/// implementations can supply their own factory without changing the runtime.
pub trait DatabaseFactory: Send + Sync + Debug {
    fn config_path(&self) -> &Path;
    fn open(&self) -> RuntimeResult<Database>;
}

/// The production factory: one SQLite library under the config directory.
#[derive(Debug, Clone)]
pub struct FileDatabaseFactory {
    config_path: PathBuf,
}

impl FileDatabaseFactory {
    pub fn new(config_path: impl Into<PathBuf>) -> Self {
        Self {
            config_path: config_path.into(),
        }
    }
}

impl DatabaseFactory for FileDatabaseFactory {
    fn config_path(&self) -> &Path {
        &self.config_path
    }

    fn open(&self) -> RuntimeResult<Database> {
        let path = self.config_path.to_str().ok_or_else(|| {
            RuntimeError::InvalidConfigPath(self.config_path.display().to_string())
        })?;
        std::fs::create_dir_all(&self.config_path)?;
        // `Database::new` still panics on a corrupt library; issue #78 moves
        // this to a fallible `Database::open`. Until then, surface the obvious
        // filesystem failures here instead of hiding them behind a panic.
        Ok(Database::new(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_creates_the_config_directory_and_database() {
        let dir = std::env::temp_dir().join(format!(
            "siegu-runtime-factory-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!dir.exists());

        let factory = FileDatabaseFactory::new(&dir);
        assert_eq!(factory.config_path(), dir.as_path());
        let db = factory.open().expect("database opens");
        assert!(db.connection.execute_batch("SELECT 1").is_ok());
        assert!(dir.join("siegu.db").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
