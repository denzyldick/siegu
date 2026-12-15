use crate::common::{debug_log, get_config_path};
use siegu_runtime::Services;

#[cfg(test)]
use crate::database::Database;

fn log_failure(context: &str, error: impl std::fmt::Display) {
    debug_log(format!("{context}: {error}"));
}

/// Legacy pure helpers, retained for the command tests. Production writes go
/// through `DirectoryService`, so folder semantics live in the runtime.
#[cfg(test)]
pub fn do_add_directory(db: &Database, path: &str) {
    db.add_directory(path);
}

#[cfg(test)]
pub fn do_list_directories(db: &Database) -> Vec<String> {
    db.list_directories()
}

#[cfg(test)]
pub fn do_remove_directory(db: &Database, path: &str) {
    db.remove_directory(path.to_string());
}

#[cfg(test)]
pub fn do_remove_directory_full(db: &mut Database, path: &str) {
    db.remove_directory_full(path);
}

#[cfg(test)]
pub fn do_is_initialized(db: &Database) -> bool {
    !db.list_directories().is_empty() || db.is_onboarding_complete() || db.has_any_photos()
}

#[tauri::command]
pub async fn add_directory(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let config_path = get_config_path(&app);
    if config_path.is_empty() {
        return Err(
            "Siegu's storage location could not be found, so the folder was not saved.".to_string(),
        );
    }
    let dirs = Services::with_config_dir(config_path).directories();
    match tauri::async_runtime::spawn_blocking(move || dirs.add(&path)).await {
        Ok(Ok(())) => {
            crate::file::refresh_watcher(&app);
            Ok(())
        }
        Ok(Err(error)) => {
            log_failure("add_directory", &error);
            Err(format!("The folder could not be saved: {error}"))
        }
        Err(error) => {
            log_failure("add_directory task", &error);
            Err(format!("The folder could not be saved: {error}"))
        }
    }
}

#[tauri::command]
pub async fn list_directories(app: tauri::AppHandle) -> Result<String, String> {
    let config_path = get_config_path(&app);
    if config_path.is_empty() {
        return Err("Siegu's storage location could not be found.".to_string());
    }
    let dirs = Services::with_config_dir(config_path).directories();
    match tauri::async_runtime::spawn_blocking(move || dirs.list()).await {
        Ok(Ok(dirs)) => Ok(serde_json::to_string(&dirs).unwrap_or_else(|_| "[]".to_string())),
        Ok(Err(error)) => {
            log_failure("list_directories", &error);
            Err(format!("Your library could not be opened: {error}"))
        }
        Err(error) => {
            log_failure("list_directories task", &error);
            Err(format!("Your library could not be opened: {error}"))
        }
    }
}

#[tauri::command]
pub async fn remove_directory(app: tauri::AppHandle, path: String) {
    let config_path = get_config_path(&app);
    if config_path.is_empty() {
        return;
    }
    let dirs = Services::with_config_dir(config_path).directories();
    match tauri::async_runtime::spawn_blocking(move || dirs.remove(&path)).await {
        Ok(Ok(())) => crate::file::refresh_watcher(&app),
        Ok(Err(error)) => log_failure("remove_directory", error),
        Err(error) => log_failure("remove_directory task", error),
    }
}

#[tauri::command]
pub async fn remove_directory_full(app: tauri::AppHandle, path: String) {
    let config_path = get_config_path(&app);
    if config_path.is_empty() {
        return;
    }
    let dirs = Services::with_config_dir(config_path).directories();
    match tauri::async_runtime::spawn_blocking(move || dirs.remove_full(&path)).await {
        Ok(Ok(())) => crate::file::refresh_watcher(&app),
        Ok(Err(error)) => log_failure("remove_directory_full", error),
        Err(error) => log_failure("remove_directory_full task", error),
    }
}

/// Whether setup already happened. Errors are returned, never collapsed to
/// `false`: a storage failure must not look like a fresh install (that is
/// exactly how a broken library presented as "started fresh" on Android).
#[tauri::command]
pub async fn is_initialized(app: tauri::AppHandle) -> Result<bool, String> {
    let config_path = get_config_path(&app);
    if config_path.is_empty() {
        return Err("Siegu's storage location could not be found.".to_string());
    }
    let dirs = Services::with_config_dir(config_path).directories();
    match tauri::async_runtime::spawn_blocking(move || dirs.is_initialized()).await {
        Ok(Ok(initialized)) => Ok(initialized),
        Ok(Err(error)) => {
            log_failure("is_initialized", &error);
            Err(format!("Your library could not be opened: {error}"))
        }
        Err(error) => {
            log_failure("is_initialized task", &error);
            Err(format!("Your library could not be opened: {error}"))
        }
    }
}

#[tauri::command]
pub async fn mark_onboarding_complete(app: tauri::AppHandle) -> Result<(), String> {
    let config_path = get_config_path(&app);
    if config_path.is_empty() {
        return Err("Siegu's storage location could not be found.".to_string());
    }
    let dirs = Services::with_config_dir(config_path).directories();
    match tauri::async_runtime::spawn_blocking(move || dirs.mark_onboarding_complete()).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => {
            log_failure("mark_onboarding_complete", &error);
            Err(format!("Setup state could not be saved: {error}"))
        }
        Err(error) => {
            log_failure("mark_onboarding_complete task", &error);
            Err(format!("Setup state could not be saved: {error}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    #[test]
    fn add_directory_and_list() {
        let (db, _dir) = test_db();
        do_add_directory(&db, "/home/photos");
        do_add_directory(&db, "/home/videos");
        let dirs = do_list_directories(&db);
        assert!(dirs.contains(&"/home/photos".to_string()));
        assert!(dirs.contains(&"/home/videos".to_string()));
    }

    #[test]
    fn list_directories_empty() {
        let (db, _dir) = test_db();
        assert!(do_list_directories(&db).is_empty());
    }

    #[test]
    fn remove_directory() {
        let (db, _dir) = test_db();
        do_add_directory(&db, "/tmp/photos");
        do_remove_directory(&db, "/tmp/photos");
        assert!(do_list_directories(&db).is_empty());
    }

    #[test]
    fn remove_nonexistent_directory_no_panic() {
        let (db, _dir) = test_db();
        do_remove_directory(&db, "/does/not/exist");
    }

    #[test]
    fn is_initialized_false() {
        let (db, _dir) = test_db();
        assert!(!do_is_initialized(&db));
    }

    #[test]
    fn is_initialized_true() {
        let (db, _dir) = test_db();
        do_add_directory(&db, "/photos");
        assert!(do_is_initialized(&db));
    }

    #[test]
    fn is_initialized_true_when_onboarding_complete() {
        let (db, _dir) = test_db();
        db.set_onboarding_complete();
        assert!(do_is_initialized(&db));
    }

    #[test]
    fn is_initialized_true_when_photos_exist() {
        let (mut db, _dir) = test_db();
        db.store_photo_batch(&[make_photo("p1", "/tmp/p1.jpg")])
            .unwrap();
        assert!(do_is_initialized(&db));
    }

    #[test]
    fn add_directory_duplicate_not_deduped() {
        let (db, _dir) = test_db();
        do_add_directory(&db, "/photos");
        do_add_directory(&db, "/photos");
        let dirs = do_list_directories(&db);
        assert_eq!(dirs.len(), 2);
    }

    #[test]
    fn remove_directory_full_removes_photos() {
        let (mut db, _dir) = test_db();
        do_add_directory(&db, "/photos");
        db.store_photo_batch(&[make_photo("ph1", "/photos/a.jpg")])
            .unwrap();
        do_remove_directory_full(&mut db, "/photos");
        assert!(do_list_directories(&db).is_empty());
        assert!(do_list_files(&db, "", 0, 10, false, false).is_empty());
    }

    #[test]
    fn remove_directory_does_not_remove_photos() {
        let (mut db, _dir) = test_db();
        do_add_directory(&db, "/photos");
        db.store_photo_batch(&[make_photo("ph1", "/photos/a.jpg")])
            .unwrap();
        do_remove_directory(&db, "/photos");
        assert!(do_list_directories(&db).is_empty());
        assert!(!do_list_files(&db, "", 0, 10, false, false).is_empty());
    }

    fn do_list_files(
        db: &crate::database::Database,
        query: &str,
        offset: usize,
        limit: usize,
        favorites_only: bool,
        videos_only: bool,
    ) -> Vec<crate::database::Photo> {
        db.list_photos(query, offset, limit, favorites_only, videos_only)
    }
}
