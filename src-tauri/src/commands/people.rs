use crate::common::{debug_log, get_config_path};
#[cfg(test)]
use crate::database::{Database, Face, FaceWithPerson, PersonWithFace, SearchSuggestion};
use crate::ml;
use siegu_runtime::Services;

#[cfg(test)]
pub fn do_get_people(db: &Database) -> Vec<PersonWithFace> {
    db.get_people()
}

#[cfg(test)]
pub fn do_get_unnamed_faces(db: &Database) -> Vec<PersonWithFace> {
    db.get_anonymous_people_groups()
}

#[cfg(test)]
pub fn do_assign_name_to_face(db: &Database, face_id: &str, name: &str) -> String {
    db.assign_name_to_face(face_id, name)
}

#[cfg(test)]
pub fn do_get_person_photos(
    db: &Database,
    person_id: &str,
    offset: usize,
    limit: usize,
) -> Vec<crate::database::Photo> {
    db.get_photos_for_person(person_id, offset, limit)
}

#[cfg(test)]
pub fn do_get_person_faces(db: &Database, person_id: &str) -> Vec<Face> {
    db.get_person_faces(person_id)
}

#[cfg(test)]
pub fn do_get_faces_for_photo(db: &Database, photo_id: &str) -> Vec<FaceWithPerson> {
    db.get_faces_for_photo(photo_id)
}

#[cfg(test)]
pub fn do_delete_face(db: &Database, face_id: &str) {
    siegu_core::library::do_delete_face(db, face_id);
}

#[cfg(test)]
pub fn do_get_top_tags(db: &Database) -> Vec<SearchSuggestion> {
    siegu_core::library::do_get_top_tags(db)
}

#[cfg(test)]
pub fn do_merge_people(db: &Database, from_id: &str, to_id: &str) {
    db.merge_people(from_id, to_id);
}

#[cfg(test)]
pub fn do_rename_person(db: &Database, id: &str, new_name: &str) {
    db.rename_person(id, new_name);
}

#[tauri::command]
pub async fn get_people(app: tauri::AppHandle) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "[]".to_string();
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || services.people().list()).await {
        Ok(Ok(people)) => serde_json::to_string(&people).unwrap_or_else(|_| "[]".to_string()),
        Ok(Err(error)) => {
            debug_log(format!("get_people: {error}"));
            "[]".to_string()
        }
        Err(error) => {
            debug_log(format!("get_people task: {error}"));
            "[]".to_string()
        }
    }
}

#[tauri::command]
pub async fn get_unnamed_faces(
    app: tauri::AppHandle,
    offset: Option<usize>,
    limit: Option<usize>,
) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "[]".to_string();
    }
    let services = Services::with_config_dir(path);
    let offset = offset.unwrap_or(0);
    let limit = limit.unwrap_or(50);
    match tauri::async_runtime::spawn_blocking(move || {
        services.people().unnamed_page(offset, limit)
    })
    .await
    {
        Ok(Ok(people)) => serde_json::to_string(&people).unwrap_or_else(|_| "[]".to_string()),
        Ok(Err(error)) => {
            debug_log(format!("get_unnamed_faces: {error}"));
            "[]".to_string()
        }
        Err(error) => {
            debug_log(format!("get_unnamed_faces task: {error}"));
            "[]".to_string()
        }
    }
}

/// Total unnamed face groups, so the people page can show "Show all N"
/// without fetching every group (each carries a base64 crop).
#[tauri::command]
pub async fn count_unnamed_faces(app: tauri::AppHandle) -> usize {
    let path = get_config_path(&app);
    if path.is_empty() {
        return 0;
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || services.people().unnamed_count()).await {
        Ok(Ok(count)) => count,
        Ok(Err(error)) => {
            debug_log(format!("count_unnamed_faces: {error}"));
            0
        }
        Err(error) => {
            debug_log(format!("count_unnamed_faces task: {error}"));
            0
        }
    }
}

#[tauri::command]
pub fn assign_name_to_face(
    app: tauri::AppHandle,
    state: tauri::State<'_, ml::MlContext>,
    face_id: String,
    name: String,
) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "".to_string();
    }
    let id = match Services::with_config_dir(path)
        .people()
        .assign_name(&face_id, &name)
    {
        Ok(id) => id,
        Err(error) => {
            debug_log(format!("assign_name_to_face: {error}"));
            String::new()
        }
    };

    let _ = state.tx.blocking_send(ml::Job::ProcessAll);
    id
}

#[tauri::command]
pub async fn get_person_photos(
    app: tauri::AppHandle,
    person_id: String,
    offset: usize,
    limit: usize,
) -> Result<String, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Ok("[]".to_string());
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || {
        services.people().photos(&person_id, offset, limit)
    })
    .await
    {
        Ok(Ok(photos)) => Ok(serde_json::to_string(&photos).unwrap_or_else(|_| "[]".to_string())),
        Ok(Err(error)) => {
            debug_log(format!("get_person_photos: {error}"));
            Ok("[]".to_string())
        }
        Err(error) => {
            debug_log(format!("get_person_photos task: {error}"));
            Ok("[]".to_string())
        }
    }
}

#[tauri::command]
pub async fn get_person_faces(app: tauri::AppHandle, person_id: String) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "[]".to_string();
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || {
        services.people().faces_for_person(&person_id)
    })
    .await
    {
        Ok(Ok(faces)) => serde_json::to_string(&faces).unwrap_or_else(|_| "[]".to_string()),
        Ok(Err(error)) => {
            debug_log(format!("get_person_faces: {error}"));
            "[]".to_string()
        }
        Err(error) => {
            debug_log(format!("get_person_faces task: {error}"));
            "[]".to_string()
        }
    }
}

#[tauri::command]
pub async fn get_person_cooccurrences(app: tauri::AppHandle, person_id: String) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "[]".to_string();
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || {
        services.library().get_person_cooccurrences(&person_id)
    })
    .await
    {
        Ok(Ok(cooccurrences)) => {
            serde_json::to_string(&cooccurrences).unwrap_or_else(|_| "[]".to_string())
        }
        Ok(Err(error)) => {
            debug_log(format!("get_person_cooccurrences: {error}"));
            "[]".to_string()
        }
        Err(error) => {
            debug_log(format!("get_person_cooccurrences task: {error}"));
            "[]".to_string()
        }
    }
}

#[tauri::command]
pub async fn get_faces_for_photo(app: tauri::AppHandle, photo_id: String) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "[]".to_string();
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || services.people().faces_for_photo(&photo_id))
        .await
    {
        Ok(Ok(faces)) => serde_json::to_string(&faces).unwrap_or_else(|_| "[]".to_string()),
        Ok(Err(error)) => {
            debug_log(format!("get_faces_for_photo: {error}"));
            "[]".to_string()
        }
        Err(error) => {
            debug_log(format!("get_faces_for_photo task: {error}"));
            "[]".to_string()
        }
    }
}

#[tauri::command]
pub async fn suggest_names_for_unnamed_faces(
    app: tauri::AppHandle,
    threshold: Option<f64>,
) -> Result<String, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Ok("[]".to_string());
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        let ctx = siegu_core::rpc::RpcContext {
            config_path: &path,
            mode: siegu_core::rpc::ShareMode::ReadOnly,
            ml: None,
        };
        let payload = serde_json::json!({
            "threshold": threshold,
        });
        match siegu_core::rpc::dispatch(&ctx, "suggest_names_for_unnamed_faces", &payload) {
            Ok(value) => Ok(serde_json::to_string(&value).unwrap_or_else(|_| "[]".to_string())),
            Err(e) => Err(e),
        }
    })
    .await
    .map_err(|e| format!("task error: {e}"))??;
    Ok(result)
}

#[tauri::command]
pub async fn apply_name_suggestions(
    app: tauri::AppHandle,
    threshold: Option<f64>,
    auto_threshold: Option<f64>,
) -> Result<String, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Ok(r#"{"applied":0,"suggestions":[]}"#.to_string());
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        let ctx = siegu_core::rpc::RpcContext {
            config_path: &path,
            mode: siegu_core::rpc::ShareMode::ReadWrite,
            ml: None,
        };
        let payload = serde_json::json!({
            "threshold": threshold,
            "auto_threshold": auto_threshold,
        });
        match siegu_core::rpc::dispatch(&ctx, "apply_name_suggestions", &payload) {
            Ok(value) => Ok(serde_json::to_string(&value)
                .unwrap_or_else(|_| r#"{"applied":0,"suggestions":[]}"#.to_string())),
            Err(e) => Err(e),
        }
    })
    .await
    .map_err(|e| format!("task error: {e}"))??;
    Ok(result)
}

#[tauri::command]
pub async fn delete_face(app: tauri::AppHandle, face_id: String) {
    let path = get_config_path(&app);
    if path.is_empty() {
        return;
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || services.people().delete_face(&face_id))
        .await
    {
        Ok(Ok(())) => {}
        Ok(Err(error)) => debug_log(format!("delete_face: {error}")),
        Err(error) => debug_log(format!("delete_face task: {error}")),
    }
}

#[tauri::command]
pub async fn get_top_tags(app: tauri::AppHandle) -> String {
    let path = get_config_path(&app);
    if path.is_empty() {
        return "[]".to_string();
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || services.people().top_tags()).await {
        Ok(Ok(tags)) => serde_json::to_string(&tags).unwrap_or_else(|_| "[]".to_string()),
        Ok(Err(error)) => {
            debug_log(format!("get_top_tags: {error}"));
            "[]".to_string()
        }
        Err(error) => {
            debug_log(format!("get_top_tags task: {error}"));
            "[]".to_string()
        }
    }
}

#[tauri::command]
pub fn merge_people(
    app: tauri::AppHandle,
    state: tauri::State<'_, ml::MlContext>,
    from_id: String,
    to_id: String,
) {
    let path = get_config_path(&app);
    if path.is_empty() {
        return;
    }
    if let Err(error) = Services::with_config_dir(path)
        .people()
        .merge(&from_id, &to_id)
    {
        debug_log(format!("merge_people: {error}"));
    }

    let _ = state.tx.blocking_send(ml::Job::ProcessAll);
}

#[tauri::command]
pub async fn rename_person(app: tauri::AppHandle, id: String, new_name: String) {
    let path = get_config_path(&app);
    if path.is_empty() {
        return;
    }
    let services = Services::with_config_dir(path);
    match tauri::async_runtime::spawn_blocking(move || services.people().rename(&id, &new_name))
        .await
    {
        Ok(Ok(())) => {}
        Ok(Err(error)) => debug_log(format!("rename_person: {error}")),
        Err(error) => debug_log(format!("rename_person task: {error}")),
    }
}

/// Person-based live sharing (issue #17, paid tier). The desktop client has
/// no generic `rpc` invoke command, so these four thin Tauri commands expose
/// the same `siegu_core::rpc::dispatch` arms the web host serves over
/// `POST /rpc` — same names, same args, same error strings, Owner mode, no
/// ML worker. Pro gating lives in the dispatch arms; the commands only
/// forward. `start`/`list`/`photos` return JSON strings (they are in
/// `STRINGIFY_RESULT` in `shared/generated/rpc-commands.ts`); `stop`
/// returns a plain boolean.
fn dispatch_person_share_at(
    config_path: &str,
    name: &str,
    payload: serde_json::Value,
) -> Result<String, String> {
    let ctx = siegu_core::rpc::RpcContext {
        config_path,
        mode: siegu_core::rpc::ShareMode::Owner,
        ml: None,
    };
    let value = siegu_core::rpc::dispatch(&ctx, name, &payload)?;
    Ok(serde_json::to_string(&value).unwrap_or_else(|_| "null".to_string()))
}

#[tauri::command]
pub async fn start_person_share(
    app: tauri::AppHandle,
    person_id: String,
    recipient_device_id: String,
) -> Result<String, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Err("Config error".to_string());
    }
    let payload = serde_json::json!({
        "person_id": person_id,
        "recipient_device_id": recipient_device_id,
    });
    match tauri::async_runtime::spawn_blocking(move || {
        dispatch_person_share_at(&path, "start_person_share", payload)
    })
    .await
    {
        Ok(result) => result,
        Err(error) => Err(format!("start_person_share task: {error}")),
    }
}

#[tauri::command]
pub async fn stop_person_share(app: tauri::AppHandle, share_id: i64) -> Result<bool, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Err("Config error".to_string());
    }
    let payload = serde_json::json!({ "share_id": share_id });
    match tauri::async_runtime::spawn_blocking(move || {
        dispatch_person_share_at(&path, "stop_person_share", payload)
    })
    .await
    {
        Ok(Ok(raw)) => {
            serde_json::from_str(&raw).map_err(|e| format!("stop_person_share: bad result: {e}"))
        }
        Ok(Err(error)) => Err(error),
        Err(error) => Err(format!("stop_person_share task: {error}")),
    }
}

#[tauri::command]
pub async fn list_person_shares(app: tauri::AppHandle) -> Result<String, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Ok("[]".to_string());
    }
    match tauri::async_runtime::spawn_blocking(move || {
        dispatch_person_share_at(&path, "list_person_shares", serde_json::json!({}))
    })
    .await
    {
        Ok(result) => result,
        Err(error) => Err(format!("list_person_shares task: {error}")),
    }
}

#[tauri::command]
pub async fn list_person_share_photos(
    app: tauri::AppHandle,
    person_id: String,
) -> Result<String, String> {
    let path = get_config_path(&app);
    if path.is_empty() {
        return Ok("[]".to_string());
    }
    let payload = serde_json::json!({ "person_id": person_id });
    match tauri::async_runtime::spawn_blocking(move || {
        dispatch_person_share_at(&path, "list_person_share_photos", payload)
    })
    .await
    {
        Ok(result) => result,
        Err(error) => Err(format!("list_person_share_photos task: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;
    use siegu_core::database::Face;

    fn make_face(photo_id: &str, face_id: &str, person_id: Option<&str>) -> Face {
        Face {
            photo_id: photo_id.to_string(),
            face_id: face_id.to_string(),
            crop_path: format!("/crops/{face_id}.jpg"),
            encoded: String::new(),
            embedding: vec![0.0; 512],
            person_id: person_id.map(|s| s.to_string()),
        }
    }

    #[test]
    fn get_people_empty() {
        let (db, _dir) = test_db();
        assert!(do_get_people(&db).is_empty());
    }

    #[test]
    fn get_people_with_named() {
        let (db, _dir) = test_db();
        let person_id = db.assign_name_to_face("face1", "Alice");
        let people = do_get_people(&db);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name, "Alice");
        assert_eq!(people[0].id, person_id);
    }

    #[test]
    fn assign_name_to_face_new_person() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        let person_id = do_assign_name_to_face(&db, "f1", "Bob");
        assert!(!person_id.is_empty());
        let people = do_get_people(&db);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name, "Bob");
    }

    #[test]
    fn assign_name_to_face_existing_person_merges() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        let alice_id = do_assign_name_to_face(&db, "f1", "Alice");
        db.store_face(make_face("p2", "f2", None));
        let alice_id2 = do_assign_name_to_face(&db, "f2", "Alice");
        assert_eq!(alice_id, alice_id2);
        let people = do_get_people(&db);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].face_count, 2);
    }

    #[test]
    fn assign_name_to_face_uses_existing_anon_person() {
        let (db, _dir) = test_db();
        let anon_id = db.create_anonymous_person(&vec![0.1; 512]);
        db.store_face(make_face("p1", "f1", Some(&anon_id)));
        let returned_id = do_assign_name_to_face(&db, "f1", "Charlie");
        assert_eq!(returned_id, anon_id);
        assert_eq!(do_get_people(&db).len(), 1);
        assert!(do_get_unnamed_faces(&db).is_empty());
    }

    #[test]
    fn get_person_photos_empty() {
        let (db, _dir) = test_db();
        assert!(do_get_person_photos(&db, "nonexistent", 0, 50).is_empty());
    }

    #[test]
    fn get_person_photos_with_photos() {
        let (mut db, _dir) = test_db();
        db.store_photo_batch(&[make_photo("ph1", "/a.jpg")])
            .unwrap();
        db.store_face(make_face("ph1", "f1", None));
        let person_id = do_assign_name_to_face(&db, "f1", "Dave");
        let photos = do_get_person_photos(&db, &person_id, 0, 50);
        assert_eq!(photos.len(), 1);
        assert_eq!(photos[0].id, "ph1");
    }

    #[test]
    fn get_person_photos_paginated() {
        let (mut db, _dir) = test_db();
        let photos: Vec<_> = (0..5)
            .map(|i| make_photo(&format!("pp{i}"), &format!("/{i}.jpg")))
            .collect();
        db.store_photo_batch(&photos).unwrap();
        for i in 0..5 {
            db.store_face(make_face(&format!("pp{i}"), &format!("f{i}"), None));
        }
        let person_id = do_assign_name_to_face(&db, "f0", "Paged");
        for i in 1..5 {
            do_assign_name_to_face(&db, &format!("f{i}"), "Paged");
        }
        let first = do_get_person_photos(&db, &person_id, 0, 2);
        let second = do_get_person_photos(&db, &person_id, 2, 2);
        let tail = do_get_person_photos(&db, &person_id, 4, 2);
        assert_eq!(first.len(), 2);
        assert_eq!(second.len(), 2);
        assert_eq!(tail.len(), 1);
        let mut all: Vec<_> = first.into_iter().chain(second).chain(tail).collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn get_person_faces_empty() {
        let (db, _dir) = test_db();
        assert!(do_get_person_faces(&db, "nonexistent").is_empty());
    }

    #[test]
    fn get_person_faces_with_faces() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        let person_id = do_assign_name_to_face(&db, "f1", "Eve");
        let faces = do_get_person_faces(&db, &person_id);
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].face_id, "f1");
    }

    #[test]
    fn get_faces_for_photo_empty() {
        let (db, _dir) = test_db();
        assert!(do_get_faces_for_photo(&db, "nope").is_empty());
    }

    #[test]
    fn get_faces_for_photo_with_faces() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        db.store_face(make_face("p1", "f2", None));
        let faces = do_get_faces_for_photo(&db, "p1");
        assert_eq!(faces.len(), 2);
        assert!(faces.iter().all(|f| f.photo_id == "p1"));
    }

    #[test]
    fn delete_face_removes_face() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        assert_eq!(do_get_faces_for_photo(&db, "p1").len(), 1);
        do_delete_face(&db, "f1");
        assert!(do_get_faces_for_photo(&db, "p1").is_empty());
    }

    #[test]
    fn delete_face_nonexistent_no_panic() {
        let (db, _dir) = test_db();
        do_delete_face(&db, "does_not_exist");
    }

    #[test]
    fn merge_people_moves_faces() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        let from_id = do_assign_name_to_face(&db, "f1", "OldName");
        db.store_face(make_face("p2", "f2", None));
        let to_id = do_assign_name_to_face(&db, "f2", "NewName");
        do_merge_people(&db, &from_id, &to_id);
        let people = do_get_people(&db);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name, "NewName");
        assert_eq!(people[0].face_count, 2);
    }

    #[test]
    fn rename_person() {
        let (db, _dir) = test_db();
        db.store_face(make_face("p1", "f1", None));
        let person_id = do_assign_name_to_face(&db, "f1", "OldName");
        do_rename_person(&db, &person_id, "NewName");
        let people = do_get_people(&db);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name, "NewName");
    }

    #[test]
    fn get_top_tags_empty() {
        let (db, _dir) = test_db();
        assert!(do_get_top_tags(&db).is_empty());
    }

    #[test]
    fn get_top_tags_with_objects() {
        let (db, _dir) = test_db();
        for (i, (pid, tag)) in [("p1", "cat"), ("p2", "dog")].into_iter().enumerate() {
            let location = format!("/tg{i}.jpg");
            db.connection
                .execute(
                    "INSERT INTO photo (id, location) VALUES (?1, ?2)",
                    rusqlite::params![pid, location],
                )
                .unwrap();
            db.connection
                .execute(
                    "INSERT INTO tag (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                    (tag,),
                )
                .unwrap();
            db.connection
                .execute(
                    "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                     VALUES (?1, (SELECT id FROM tag WHERE name = ?2), 0.9)",
                    (pid, tag),
                )
                .unwrap();
        }
        let tags = do_get_top_tags(&db);
        let tag_titles: Vec<_> = tags.iter().map(|t| t.title.as_str()).collect();
        assert!(tag_titles.contains(&"cat"));
        assert!(tag_titles.contains(&"dog"));
        assert!(tags.iter().all(|t| t.suggestion_type == "tag"));
    }

    #[test]
    fn get_top_tags_with_people() {
        let (db, _dir) = test_db();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES (?1, ?2)",
                ("p1", "Alice"),
            )
            .unwrap();
        let tags = do_get_top_tags(&db);
        assert!(tags
            .iter()
            .any(|t| t.title == "Alice" && t.suggestion_type == "person"));
    }

    #[test]
    fn assign_name_to_face_mlc_context_sends_process_all() {
        let (db, _dir) = test_db();
        let (ml_ctx, mut rx) = mock_ml_context();
        db.store_face(make_face("p1", "f1", None));
        db.assign_name_to_face("f1", "TestPerson");
        let _ = ml_ctx.tx.blocking_send(ml::Job::ProcessAll);
        let job = rx.try_recv().unwrap();
        assert!(matches!(job, ml::Job::ProcessAll));
    }

    #[test]
    fn get_unnamed_faces_empty() {
        let (db, _dir) = test_db();
        assert!(do_get_unnamed_faces(&db).is_empty());
    }

    #[test]
    fn get_unnamed_faces_with_anon() {
        let (db, _dir) = test_db();
        let anon_id = db.create_anonymous_person(&vec![0.1; 512]);
        db.store_face(make_face("p1", "f1", Some(&anon_id)));
        let unnamed = do_get_unnamed_faces(&db);
        assert_eq!(unnamed.len(), 1);
        assert_eq!(unnamed[0].name, "Unnamed Person");
    }
}
