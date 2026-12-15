//! Typed, UI-agnostic services over `siegu-core`.
//!
//! Tauri commands, the GPUI desktop and future clients all read the same
//! library. These wrappers give them Rust values and recoverable
//! [`RuntimeError`]s instead of JSON strings and panicking `Database::new`
//! calls. Every method opens the library through a [`DatabaseFactory`], so a
//! corrupt database is reported to the caller rather than taking down a UI
//! thread.
//!
//! The wire format used by `rpc::dispatch` is untouched: these services are
//! new callers, not a replacement for the legacy JSON command surface.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use siegu_core::database::{
    Album, AlbumKind, AlbumSection, ClipCategory, DayCount, DeviceInfo, Face, FaceWithPerson,
    MapPoint, PeerDevice, PersonCooccurrence, PersonWithFace, Photo, PhotoDateGroup, PhotoFilter,
    SearchSuggestion, StoryCard,
};
use siegu_core::devices::{self as devices};
use siegu_core::duplicates::{self, DuplicateGroupView, DuplicateStats, LibraryOverview};
use siegu_core::library::{
    do_delete_face, do_get_heatmap_data, do_get_location_names, do_get_photo_by_id,
    do_get_photo_encoded_batch, do_get_photos_by_ids, do_get_search_facets, do_get_top_tags,
    do_get_unindexed_count, do_list_files_filtered, do_resolve_photo_locations, do_set_favorites,
    do_toggle_favorite, SearchFacets,
};
use siegu_core::ml_engine::models::{model_feasibility, FEASIBILITY_MODELS};
use siegu_core::model_manager::{check_models_downloaded, MODEL_REGISTRY};
use siegu_core::SavedSession;

use crate::database::{DatabaseFactory, FileDatabaseFactory};
use crate::error::{RuntimeError, RuntimeResult};

/// One shared factory; cloning an aggregator never clones a SQLite handle.
#[derive(Clone)]
pub struct Services {
    factory: Arc<dyn DatabaseFactory>,
}

impl Services {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    /// Convenience constructor for a library under `config_dir`.
    pub fn with_config_dir(config_dir: impl Into<PathBuf>) -> Self {
        Self::new(Arc::new(FileDatabaseFactory::new(config_dir)))
    }

    pub fn library(&self) -> LibraryService {
        LibraryService::new(Arc::clone(&self.factory))
    }

    pub fn albums(&self) -> AlbumService {
        AlbumService::new(Arc::clone(&self.factory))
    }

    pub fn people(&self) -> PeopleService {
        PeopleService::new(Arc::clone(&self.factory))
    }

    pub fn duplicates(&self) -> DuplicatesService {
        DuplicatesService::new(Arc::clone(&self.factory))
    }

    pub fn config(&self) -> ConfigService {
        ConfigService::new(Arc::clone(&self.factory))
    }

    pub fn storage(&self) -> StorageService {
        StorageService::new(Arc::clone(&self.factory))
    }

    pub fn devices(&self) -> DeviceService {
        DeviceService::new(Arc::clone(&self.factory))
    }

    pub fn directories(&self) -> DirectoryService {
        DirectoryService::new(Arc::clone(&self.factory))
    }

    pub fn suggestions(&self) -> SuggestionService {
        SuggestionService::new(Arc::clone(&self.factory))
    }

    pub fn search(&self) -> SearchService {
        SearchService::new(Arc::clone(&self.factory))
    }

    pub fn models(&self) -> ModelService {
        ModelService::new(Arc::clone(&self.factory))
    }

    pub fn maintenance(&self) -> MaintenanceService {
        MaintenanceService::new(Arc::clone(&self.factory))
    }
}

/// Metadata for one page of the date-grouped library grid: the bucket list is
/// bounded by day count, not by the number of photos in the library.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryBrowse {
    pub total: usize,
    pub groups: Vec<PhotoDateGroup>,
}

#[derive(Clone)]
pub struct LibraryService {
    factory: Arc<dyn DatabaseFactory>,
}

impl LibraryService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    /// Count and date buckets for the current filter. Used by the virtualised
    /// grid so it can build headers before any thumbnail row is loaded.
    pub fn browse(
        &self,
        query: &str,
        favorites_only: bool,
        videos_only: bool,
        filter: &PhotoFilter,
    ) -> RuntimeResult<LibraryBrowse> {
        let db = self.factory.open()?;
        Ok(LibraryBrowse {
            total: db
                .count_photos_filtered(query, favorites_only, videos_only, filter)
                .max(0) as usize,
            groups: db.list_photo_date_groups(query, favorites_only, videos_only, filter),
        })
    }

    pub fn photos(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        favorites_only: bool,
        videos_only: bool,
        filter: &PhotoFilter,
    ) -> RuntimeResult<Vec<Photo>> {
        let db = self.factory.open()?;
        Ok(db.list_photos_filtered(
            query,
            offset,
            limit,
            favorites_only,
            videos_only,
            filter,
            false,
        ))
    }

    /// Full filter surface of the legacy `list_files` command. Keeping the
    /// argument list in one service call prevents the Tauri adapter from
    /// drifting away from the shared `siegu-core` helper.
    #[allow(clippy::too_many_arguments)]
    pub fn list_files_filtered(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        favorites_only: bool,
        videos_only: bool,
        person_ids: Vec<String>,
        person_exclude_ids: Vec<String>,
        person_match: Option<String>,
        person_alone: bool,
        location: Option<String>,
        tag: Option<String>,
        date_from: Option<String>,
        date_to: Option<String>,
        has_faces: bool,
        aesthetics_min: Option<f64>,
        camera: Option<String>,
        papers: bool,
        nsfw_only: bool,
        stored_only: bool,
        not_stored_only: bool,
        random: bool,
        order_by: Option<String>,
        album_id: Option<String>,
    ) -> RuntimeResult<Vec<Photo>> {
        Ok(do_list_files_filtered(
            &self.factory.open()?,
            query,
            offset,
            limit,
            favorites_only,
            videos_only,
            person_ids,
            person_exclude_ids,
            person_match,
            person_alone,
            location,
            tag,
            date_from,
            date_to,
            has_faces,
            aesthetics_min,
            camera,
            papers,
            nsfw_only,
            stored_only,
            not_stored_only,
            random,
            order_by,
            album_id,
        ))
    }

    /// Other people who co-occur in photos with `person_id`, ranked by shared
    /// photo count. Used for the "filter by these people too" chips.
    pub fn get_person_cooccurrences(
        &self,
        person_id: &str,
    ) -> RuntimeResult<Vec<PersonCooccurrence>> {
        let db = self.factory.open()?;
        Ok(db.get_person_cooccurrences(person_id))
    }

    pub fn photo(&self, id: &str) -> RuntimeResult<Option<Photo>> {
        Ok(do_get_photo_by_id(&self.factory.open()?, id))
    }

    /// Resolve a file path opened from the OS back to its indexed photo row.
    pub fn photo_id_by_location(&self, location: &str) -> RuntimeResult<Option<String>> {
        Ok(self.factory.open()?.find_photo_id_by_location(location))
    }

    /// Whether the ML worker already captioned this photo.
    pub fn has_caption(&self, id: &str) -> RuntimeResult<bool> {
        Ok(self
            .factory
            .open()?
            .get_photo_by_id(id)
            .and_then(|photo| photo.caption)
            .is_some())
    }

    /// Visually similar photos paired with their CLIP score. Candidates whose
    /// row has disappeared are skipped exactly like the legacy viewer did.
    pub fn similar(&self, id: &str, limit: usize) -> RuntimeResult<Vec<(Photo, f32)>> {
        let db = self.factory.open()?;
        Ok(db
            .find_similar_photos(id, limit)
            .into_iter()
            .filter_map(|candidate| {
                let photo = do_get_photo_by_id(&db, &candidate.id)?;
                Some((photo, candidate.score))
            })
            .collect())
    }

    pub fn stories(&self, query: &str, limit: usize) -> RuntimeResult<Vec<StoryCard>> {
        let db = self.factory.open()?;
        Ok(db.find_stories(query, limit))
    }

    pub fn toggle_favorite(&self, id: &str) -> RuntimeResult<bool> {
        Ok(do_toggle_favorite(&self.factory.open()?, id))
    }

    pub fn set_favorites(&self, ids: &[String], favorite: bool) -> RuntimeResult<usize> {
        Ok(do_set_favorites(&self.factory.open()?, ids, favorite))
    }

    pub fn by_ids(&self, ids: &[String]) -> RuntimeResult<Vec<Photo>> {
        Ok(do_get_photos_by_ids(&self.factory.open()?, ids))
    }

    pub fn encoded_batch(&self, ids: &[String]) -> RuntimeResult<HashMap<String, String>> {
        Ok(do_get_photo_encoded_batch(&self.factory.open()?, ids))
    }

    pub fn ocr(&self, id: &str) -> RuntimeResult<String> {
        Ok(self.factory.open()?.get_photo_ocr(id))
    }

    pub fn transcript(&self, id: &str) -> RuntimeResult<String> {
        Ok(self.factory.open()?.get_photo_transcript(id))
    }

    pub fn model_timings(&self, id: &str) -> RuntimeResult<HashMap<String, f64>> {
        Ok(self.factory.open()?.get_model_timings(id))
    }

    pub fn model_timing_averages(&self) -> RuntimeResult<Vec<(String, f64, i64)>> {
        Ok(self.factory.open()?.get_model_timing_averages())
    }

    pub fn heatmap_points(&self) -> RuntimeResult<Vec<MapPoint>> {
        Ok(do_get_heatmap_data(&self.factory.open()?))
    }

    pub fn trash(&self, id: &str) -> RuntimeResult<bool> {
        Ok(self.factory.open()?.trash_photo(id).is_ok())
    }

    pub fn restore(&self, id: &str) -> RuntimeResult<bool> {
        Ok(self.factory.open()?.restore_photo(id).is_ok())
    }

    /// Permanently removes one trashed photo, matching `delete_photo_permanently`
    /// in the legacy RPC surface.
    pub fn delete_permanently(&self, id: &str) -> RuntimeResult<bool> {
        Ok(self.factory.open()?.purge_photo(id).is_ok())
    }

    pub fn empty_trash(&self) -> RuntimeResult<i64> {
        Ok(self.factory.open()?.empty_trash())
    }

    pub fn trash_count(&self) -> RuntimeResult<i64> {
        Ok(self.factory.open()?.count_trash())
    }

    pub fn trash_list(&self, limit: i64) -> RuntimeResult<Vec<Photo>> {
        Ok(self.factory.open()?.list_trash(limit))
    }
}

#[derive(Clone)]
pub struct AlbumService {
    factory: Arc<dyn DatabaseFactory>,
}

impl AlbumService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn list(&self) -> RuntimeResult<Vec<Album>> {
        Ok(self.factory.open()?.list_albums())
    }

    pub fn by_kind(&self, kind: AlbumKind) -> RuntimeResult<Vec<Album>> {
        Ok(self.factory.open()?.list_albums_by_kind(kind))
    }

    pub fn by_id(&self, id: &str) -> RuntimeResult<Option<Album>> {
        Ok(self.factory.open()?.get_album(id))
    }

    pub fn sections(&self) -> RuntimeResult<Vec<AlbumSection>> {
        Ok(self.factory.open()?.get_album_sections())
    }

    pub fn contents(&self, id: &str, offset: usize, limit: usize) -> RuntimeResult<Vec<Photo>> {
        Ok(self.factory.open()?.get_album_contents(id, offset, limit))
    }

    pub fn create(&self, name: &str) -> RuntimeResult<Album> {
        self.factory
            .open()?
            .create_album(name)
            .map_err(RuntimeError::other)
    }

    pub fn create_smart(&self, name: &str, rule: &PhotoFilter, kind: &str) -> RuntimeResult<Album> {
        self.factory
            .open()?
            .create_smart_album(name, rule, AlbumKind::parse(kind))
            .map_err(RuntimeError::other)
    }

    pub fn update_rule(&self, id: &str, rule: &PhotoFilter) -> RuntimeResult<()> {
        self.factory
            .open()?
            .update_smart_album_rule(id, rule)
            .map_err(RuntimeError::other)
    }

    /// Parse the JSON rule persisted on a smart album. Keeping the serde
    /// dependency inside the runtime lets UI adapters stay JSON-free.
    pub fn parse_rule(&self, rule: &str) -> RuntimeResult<PhotoFilter> {
        serde_json::from_str(rule).map_err(|error| RuntimeError::other(error.to_string()))
    }

    pub fn rename(&self, id: &str, name: &str) -> RuntimeResult<()> {
        self.factory
            .open()?
            .rename_album(id, name)
            .map_err(RuntimeError::other)
    }

    pub fn delete(&self, id: &str) -> RuntimeResult<()> {
        self.factory
            .open()?
            .delete_album(id)
            .map_err(RuntimeError::other)
    }

    pub fn clear_dismissed_trips(&self) -> RuntimeResult<i64> {
        Ok(self.factory.open()?.clear_dismissed_trips())
    }

    pub fn sync_trips(&self) -> RuntimeResult<i64> {
        Ok(self.factory.open()?.sync_trips())
    }

    pub fn clip_categories(&self) -> RuntimeResult<Vec<ClipCategory>> {
        Ok(self.factory.open()?.get_clip_auto_categories())
    }

    pub fn share_view(&self, id: &str) -> RuntimeResult<i64> {
        Ok(self.factory.open()?.increment_album_share_count(id))
    }

    pub fn add_items(&self, id: &str, photo_ids: &[String]) -> RuntimeResult<()> {
        self.factory
            .open()?
            .add_album_items(id, photo_ids)
            .map_err(RuntimeError::other)
    }

    pub fn remove_items(&self, id: &str, photo_ids: &[String]) -> RuntimeResult<()> {
        self.factory
            .open()?
            .remove_album_items(id, photo_ids)
            .map_err(RuntimeError::other)
    }

    pub fn reorder(&self, id: &str, ordered_ids: &[String]) -> RuntimeResult<()> {
        self.factory
            .open()?
            .reorder_album(id, ordered_ids)
            .map_err(RuntimeError::other)
    }
}

#[derive(Clone)]
pub struct PeopleService {
    factory: Arc<dyn DatabaseFactory>,
}

impl PeopleService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn list(&self) -> RuntimeResult<Vec<PersonWithFace>> {
        Ok(self.factory.open()?.get_people())
    }

    pub fn photos(&self, id: &str, offset: usize, limit: usize) -> RuntimeResult<Vec<Photo>> {
        Ok(self
            .factory
            .open()?
            .get_photos_for_person(id, offset, limit))
    }

    pub fn best_of(&self, id: &str, limit: usize) -> RuntimeResult<Vec<Photo>> {
        Ok(self.factory.open()?.get_best_of_person(id, limit))
    }

    pub fn solo(&self, id: &str, offset: usize, limit: usize) -> RuntimeResult<Vec<Photo>> {
        Ok(self
            .factory
            .open()?
            .get_solo_photos_for_person(id, offset, limit))
    }

    pub fn unnamed(&self) -> RuntimeResult<Vec<PersonWithFace>> {
        Ok(self.factory.open()?.get_anonymous_people_groups())
    }

    /// One page of unnamed people groups. Every group carries a base64 crop,
    /// so UIs page through them instead of loading the whole library.
    pub fn unnamed_page(&self, offset: usize, limit: usize) -> RuntimeResult<Vec<PersonWithFace>> {
        Ok(self
            .factory
            .open()?
            .get_anonymous_people_groups_page(offset, limit))
    }

    pub fn unnamed_count(&self) -> RuntimeResult<usize> {
        Ok(self.factory.open()?.count_anonymous_people_groups())
    }

    pub fn faces_for_person(&self, id: &str) -> RuntimeResult<Vec<Face>> {
        Ok(self.factory.open()?.get_person_faces(id))
    }

    pub fn faces_for_photo(&self, id: &str) -> RuntimeResult<Vec<FaceWithPerson>> {
        Ok(self.factory.open()?.get_faces_for_photo(id))
    }

    pub fn assign_name(&self, face_id: &str, name: &str) -> RuntimeResult<String> {
        Ok(self.factory.open()?.assign_name_to_face(face_id, name))
    }

    pub fn delete_face(&self, face_id: &str) -> RuntimeResult<()> {
        do_delete_face(&self.factory.open()?, face_id);
        Ok(())
    }

    pub fn top_tags(&self) -> RuntimeResult<Vec<SearchSuggestion>> {
        Ok(do_get_top_tags(&self.factory.open()?))
    }

    pub fn merge(&self, from_id: &str, to_id: &str) -> RuntimeResult<()> {
        self.factory.open()?.merge_people(from_id, to_id);
        Ok(())
    }

    pub fn rename(&self, id: &str, name: &str) -> RuntimeResult<()> {
        self.factory.open()?.rename_person(id, name);
        Ok(())
    }
}

/// Result of a full Space Saver scan, including the optional CLIP stage.
/// `LibraryOverview` intentionally has no derives; callers read its fields.
pub struct DuplicateScanOutcome {
    pub views: Vec<DuplicateGroupView>,
    pub stats: DuplicateStats,
    pub overview: LibraryOverview,
    /// Number of CLIP embeddings computed during this scan.
    pub computed: usize,
}

#[derive(Clone)]
pub struct DuplicatesService {
    factory: Arc<dyn DatabaseFactory>,
}

impl DuplicatesService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn overview(&self) -> RuntimeResult<LibraryOverview> {
        Ok(duplicates::library_overview(&self.factory.open()?))
    }

    pub fn groups(
        &self,
        include_clip: bool,
        include_videos: bool,
    ) -> RuntimeResult<Vec<DuplicateGroupView>> {
        Ok(duplicates::detect_all_view(
            &self.factory.open()?,
            include_clip,
            include_videos,
        ))
    }

    pub fn stats(&self, include_clip: bool, include_videos: bool) -> RuntimeResult<DuplicateStats> {
        Ok(duplicates::duplicate_stats(
            &self.factory.open()?,
            include_clip,
            include_videos,
        ))
    }

    /// Full Space Saver scan: the cheap exact/perceptual pass plus the optional
    /// on-demand CLIP stage. Progress stays a caller callback so each UI shell
    /// emits its own events without duplicating the scan logic.
    pub fn scan_all(
        &self,
        include_clip: bool,
        include_videos: bool,
        progress: &mut dyn FnMut(&str, usize, usize),
    ) -> RuntimeResult<DuplicateScanOutcome> {
        let db = self.factory.open()?;
        let mut views =
            duplicates::detect_all_view_progress(&db, false, false, &mut |done, total| {
                progress("hashing", done, total);
            });
        let mut include_videos = include_videos;
        let mut computed = 0usize;
        if include_clip {
            let config = db.get_state();
            if config.get("dup_scan_videos").is_some_and(|v| v == "false") {
                include_videos = false;
            }
            let config_path = self.factory.config_path();
            let config_path = config_path.to_str().ok_or_else(|| {
                RuntimeError::InvalidConfigPath(config_path.display().to_string())
            })?;
            if let Some(model) =
                siegu_core::ml_engine::models::load_clip_visual_only(config_path, &config)
            {
                let (clip_views, newly_computed) =
                    duplicates::detect_clip_with_backfill(&db, &model, include_videos, progress);
                views.extend(clip_views);
                computed = newly_computed;
            } else {
                // Match the legacy command's terminal progress event when the
                // CLIP model is disabled or missing.
                progress("clip-stills", 0, 0);
            }
        }
        let stats = duplicates::duplicate_stats_from_views(&views);
        let overview = duplicates::library_overview(&db);
        Ok(DuplicateScanOutcome {
            views,
            stats,
            overview,
            computed,
        })
    }

    /// CLIP-only groups for `find_duplicates`. An unavailable model yields an
    /// empty result, matching the legacy command's `None` branch.
    pub fn clip_groups(
        &self,
        include_videos: bool,
    ) -> RuntimeResult<(Vec<DuplicateGroupView>, usize)> {
        let db = self.factory.open()?;
        let config = db.get_state();
        let config_path = self.factory.config_path();
        let config_path = config_path
            .to_str()
            .ok_or_else(|| RuntimeError::InvalidConfigPath(config_path.display().to_string()))?;
        let Some(model) =
            siegu_core::ml_engine::models::load_clip_visual_only(config_path, &config)
        else {
            return Ok((Vec::new(), 0));
        };
        Ok(duplicates::detect_clip_with_backfill(
            &db,
            &model,
            include_videos,
            &mut |_, _, _| {},
        ))
    }

    /// Trash every non-best member of one duplicate group and report the count.
    pub fn trash_group(&self, group: &DuplicateGroupView) -> RuntimeResult<usize> {
        Ok(duplicates::trash_group_non_best(
            &self.factory.open()?,
            group,
        ))
    }

    /// Trash explicitly selected photo ids and report which ones succeeded.
    pub fn trash_members(&self, ids: &[String]) -> RuntimeResult<Vec<String>> {
        let db = self.factory.open()?;
        Ok(ids
            .iter()
            .filter(|id| db.trash_photo(id).is_ok())
            .cloned()
            .collect())
    }
}

#[derive(Clone)]
pub struct ConfigService {
    factory: Arc<dyn DatabaseFactory>,
}

impl ConfigService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn all(&self) -> RuntimeResult<std::collections::HashMap<String, String>> {
        Ok(self.factory.open()?.get_state())
    }

    pub fn get(&self, key: &str) -> RuntimeResult<Option<String>> {
        Ok(self.factory.open()?.get_state().get(key).cloned())
    }

    /// Validated write used by both UI shells. The error text is identical to
    /// the legacy Tauri command's `Invalid config: …` log message.
    pub fn save(&self, key: &str, value: &str) -> RuntimeResult<()> {
        siegu_core::config::validate_config_value(key, value)
            .map_err(|e| crate::error::RuntimeError::Other(format!("Invalid config: {e}")))?;
        self.factory.open()?.set_state_value(key, value);
        Ok(())
    }

    /// Internal, unvalidated write for runtime-owned state keys.
    pub fn set(&self, key: &str, value: &str) -> RuntimeResult<()> {
        self.factory.open()?.set_state_value(key, value);
        Ok(())
    }
}

#[derive(Clone)]
pub struct StorageService {
    factory: Arc<dyn DatabaseFactory>,
}

impl StorageService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn folders(&self) -> RuntimeResult<Vec<String>> {
        Ok(self.factory.open()?.list_directories())
    }

    pub fn overview(&self) -> RuntimeResult<LibraryOverview> {
        Ok(duplicates::library_overview(&self.factory.open()?))
    }
}

/// Local device inventory and saved session bookkeeping. Network transports
/// stay in the host app; these are the SQLite reads/writes behind the device
/// commands and the UI's peer list.
#[derive(Clone)]
pub struct DeviceService {
    factory: Arc<dyn DatabaseFactory>,
}

impl DeviceService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn join(&self, ip: &str, name: &str) -> RuntimeResult<()> {
        devices::join_network(&self.factory.open()?, ip, name);
        Ok(())
    }

    /// Peers plus the synthetic host card, with storage/media counts filled in.
    pub fn list(&self) -> RuntimeResult<Vec<DeviceInfo>> {
        let db = self.factory.open()?;
        let config_path = self.factory.config_path().to_string_lossy().into_owned();
        Ok(devices::list_devices(&db, &config_path))
    }

    pub fn list_peers(&self) -> RuntimeResult<Vec<PeerDevice>> {
        Ok(self.factory.open()?.list_peer_devices())
    }

    pub fn rename(&self, id: &str, name: &str) -> RuntimeResult<()> {
        devices::rename_device(&self.factory.open()?, id, name).map_err(RuntimeError::other)
    }

    pub fn remove(&self, id: &str) -> RuntimeResult<()> {
        devices::remove_device(&self.factory.open()?, id).map_err(RuntimeError::other)
    }

    pub fn clear_session(&self) -> RuntimeResult<()> {
        self.factory.open()?.clear_session();
        Ok(())
    }

    /// Persist a session for auto-reconnect. The host app still owns room ID
    /// generation and signalling details.
    pub fn save_session(&self, session: &SavedSession) -> RuntimeResult<()> {
        self.factory.open()?.save_session(session);
        Ok(())
    }

    pub fn load_session(&self) -> RuntimeResult<Option<SavedSession>> {
        Ok(self.factory.open()?.load_session())
    }

    /// Register a peer announced by the signalling plane. The caller supplies
    /// the device payload because only the transport knows its OS/models.
    pub fn register_peer(&self, device: &PeerDevice) -> RuntimeResult<()> {
        self.factory.open()?.upsert_peer_device(device);
        Ok(())
    }

    pub fn increment_peer_media(
        &self,
        peer_id: &str,
        photos: i64,
        videos: i64,
    ) -> RuntimeResult<()> {
        self.factory
            .open()?
            .increment_peer_device_counts(peer_id, photos, videos);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_peer_library_stats(
        &self,
        peer_id: &str,
        photo_count: i64,
        video_count: i64,
        storage_used: u64,
        storage_capacity: u64,
    ) -> RuntimeResult<()> {
        let db = self.factory.open()?;
        db.set_peer_remote_counts(peer_id, photo_count, video_count);
        db.update_peer_device_storage(peer_id, storage_used as i64, storage_capacity as i64);
        Ok(())
    }

    pub fn mark_peer_seen(&self, peer_id: &str) -> RuntimeResult<()> {
        self.factory.open()?.update_peer_device_seen(peer_id);
        Ok(())
    }

    pub fn pending_sync_counts(&self) -> RuntimeResult<(i64, i64)> {
        Ok(self.factory.open()?.get_pending_sync_counts())
    }
}

/// Watched-folder and onboarding state. Tauri and GPUI both need the same
/// semantics: removing a folder keeps its photos, while `remove_full` deletes
/// them as well.
#[derive(Clone)]
pub struct DirectoryService {
    factory: Arc<dyn DatabaseFactory>,
}

impl DirectoryService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn add(&self, path: &str) -> RuntimeResult<()> {
        self.factory
            .open()?
            .add_directory_checked(path)
            .map_err(|e| RuntimeError::other(format!("could not store folder {path}: {e}")))?;
        Ok(())
    }

    pub fn list(&self) -> RuntimeResult<Vec<String>> {
        Ok(self.factory.open()?.list_directories())
    }

    pub fn remove(&self, path: &str) -> RuntimeResult<()> {
        self.factory.open()?.remove_directory(path.to_string());
        Ok(())
    }

    pub fn remove_full(&self, path: &str) -> RuntimeResult<()> {
        let mut db = self.factory.open()?;
        db.remove_directory_full(path);
        Ok(())
    }

    pub fn is_initialized(&self) -> RuntimeResult<bool> {
        let db = self.factory.open()?;
        Ok(!db.list_directories().is_empty() || db.is_onboarding_complete() || db.has_any_photos())
    }

    pub fn mark_onboarding_complete(&self) -> RuntimeResult<()> {
        self.factory
            .open()?
            .set_onboarding_complete_checked()
            .map_err(|e| RuntimeError::other(format!("could not store onboarding state: {e}")))?;
        Ok(())
    }
}

/// Search-dropdown suggestions. The Vue client expects a JSON string, but the
/// runtime exposes typed values so every client resolves tags, places, people
/// and month names through the same code.
#[derive(Clone)]
pub struct SuggestionService {
    factory: Arc<dyn DatabaseFactory>,
}

impl SuggestionService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn objects(&self, query: &str) -> RuntimeResult<Vec<SearchSuggestion>> {
        Ok(self.factory.open()?.list_objects(query))
    }
}

/// Search-page reads. `find_stories` and facets are also exposed through
/// `LibraryService`; this service groups the whole search surface so Tauri and
/// GPUI can share one implementation without returning JSON strings.
#[derive(Clone)]
pub struct SearchService {
    factory: Arc<dyn DatabaseFactory>,
}

impl SearchService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn stories(&self, query: &str, limit: usize) -> RuntimeResult<Vec<StoryCard>> {
        Ok(self.factory.open()?.find_stories(query, limit))
    }

    pub fn facets(&self) -> RuntimeResult<SearchFacets> {
        Ok(do_get_search_facets(&self.factory.open()?))
    }

    pub fn day_counts(&self, from: &str, to: &str) -> RuntimeResult<Vec<DayCount>> {
        Ok(self.factory.open()?.get_day_counts(from, to))
    }
}

/// One user-facing model as the settings UI needs to see it.
#[derive(Debug, Clone)]
pub struct ModelCatalogEntry {
    pub id: String,
    /// Missing config keys mean enabled, matching the legacy Vue client.
    pub enabled: bool,
    pub downloaded: bool,
    pub runnable: bool,
    /// One of the `REASON_*` codes when the model cannot run here.
    pub reason: Option<String>,
    /// Sum of the pinned files for this model, used for size/RAM estimates.
    pub bytes: u64,
}

/// Read-only ML bookkeeping shared by the Tauri status commands and the GPUI
/// model manager. Job dispatch stays in each client because it owns the worker
/// channel and lifecycle.
#[derive(Clone)]
pub struct ModelService {
    factory: Arc<dyn DatabaseFactory>,
}

impl ModelService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    /// All nine user-facing models with download and feasibility state.
    pub fn catalog(&self) -> RuntimeResult<Vec<ModelCatalogEntry>> {
        let dir = self.factory.config_path().join("models");
        // A missing library must not erase the model manager. Model files live
        // on disk independently of the database; treat absent config as the
        // defaults (every model enabled) instead of returning no catalog at all.
        let config = ConfigService::new(Arc::clone(&self.factory))
            .all()
            .unwrap_or_default();
        let downloaded = check_models_downloaded(&dir);
        let verdicts = model_feasibility(&dir, &config, &|_| {});

        Ok(FEASIBILITY_MODELS
            .iter()
            .map(|id| {
                let key = format!("model_enabled_{id}");
                let enabled = config.get(&key).is_none_or(|value| value == "true");
                let verdict = verdicts.iter().find(|item| item.model == *id);
                ModelCatalogEntry {
                    id: (*id).to_string(),
                    enabled,
                    downloaded: downloaded.iter().any(|model| model == *id),
                    runnable: verdict.is_some_and(|item| item.runnable),
                    reason: verdict.and_then(|item| item.reason.clone()),
                    bytes: MODEL_REGISTRY
                        .iter()
                        .filter(|file| file.model_name == *id)
                        .map(|file| file.expected_size)
                        .sum(),
                }
            })
            .collect())
    }

    /// Persist an enable/disable toggle. `face` also gates `arcface`, exactly
    /// as the Vue settings store does.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> RuntimeResult<()> {
        let config = ConfigService::new(Arc::clone(&self.factory));
        let value = if enabled { "true" } else { "false" };
        config.save(&format!("model_enabled_{id}"), value)?;
        if id == "face" {
            config.save("model_enabled_arcface", value)?;
        }
        Ok(())
    }

    pub fn unindexed_count(&self) -> RuntimeResult<usize> {
        Ok(do_get_unindexed_count(&self.factory.open()?))
    }

    pub fn max_photo_rowid(&self) -> RuntimeResult<i64> {
        Ok(self.factory.open()?.max_photo_rowid())
    }

    /// Mark the library for immediate ML analysis. The worker-queue job is
    /// dispatched by the client that owns the channel.
    pub fn start_face_indexing(&self) -> RuntimeResult<()> {
        ConfigService::new(Arc::clone(&self.factory)).set("indexing_mode", "immediate")
    }
}

/// Library maintenance helpers that used to be Tauri-only. UI concerns such as
/// the scan guard and user-facing log lines stay in the client.
#[derive(Clone)]
pub struct MaintenanceService {
    factory: Arc<dyn DatabaseFactory>,
}

impl MaintenanceService {
    pub fn new(factory: Arc<dyn DatabaseFactory>) -> Self {
        Self { factory }
    }

    pub fn last_scan_time(&self) -> RuntimeResult<String> {
        Ok(self
            .factory
            .open()?
            .get_last_scan_time()
            .unwrap_or_else(|| "Never".to_string()))
    }

    pub fn cleanup_database(&self, confirm: bool) -> RuntimeResult<bool> {
        if !confirm {
            return Ok(false);
        }
        Ok(self.factory.open()?.wipe_all_data().is_ok())
    }

    pub fn location_names(&self) -> RuntimeResult<Vec<String>> {
        Ok(do_get_location_names(&self.factory.open()?))
    }

    pub fn resolve_photo_locations(&self) -> RuntimeResult<usize> {
        Ok(do_resolve_photo_locations(&self.factory.open()?))
    }

    /// Locations still lacking a generated thumbnail, used to calibrate the
    /// startup warm-up pass on this machine.
    pub fn missing_thumbnail_locations(&self) -> RuntimeResult<Vec<String>> {
        Ok(self.factory.open()?.missing_thumbnail_locations())
    }

    /// One bounded batch of `(photo id, source path)` pairs for warm-up.
    pub fn photos_missing_thumbnails(&self, limit: i64) -> RuntimeResult<Vec<(String, String)>> {
        Ok(self.factory.open()?.photos_missing_thumbnails(limit))
    }

    /// Persist a generated thumbnail and report whether the row was updated.
    pub fn update_photo_thumbnail(&self, id: &str, encoded: &str) -> RuntimeResult<bool> {
        Ok(self.factory.open()?.update_photo_thumbnail(id, encoded))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use siegu_core::{Database, SavedSession};

    fn test_services(tag: &str) -> (Services, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "siegu-services-{}-{tag}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let services = Services::with_config_dir(&dir);
        // Force the library to exist before the first query.
        services.config().get("missing").unwrap();
        (services, dir)
    }

    fn seed_photos(factory: &Arc<dyn DatabaseFactory>, count: usize) {
        let db: Database = factory.open().unwrap();
        for i in 0..count {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (
                        format!("p{i}"),
                        format!("/p{i}.jpg"),
                        format!("2026-05-{:02} 10:00:00", i + 1),
                    ),
                )
                .unwrap();
        }
    }

    #[test]
    fn library_service_covers_photo_details_and_trash() {
        let (services, dir) = test_services("photo-details");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 2);
        let ids = vec!["p0".to_string(), "p1".to_string()];
        let library = services.library();

        assert!(library.photo("p0").unwrap().is_some());
        let _ = library.toggle_favorite("p0").unwrap();
        // p0 is already favorite, so only p1 is newly changed.
        assert_eq!(library.set_favorites(&ids, true).unwrap(), 1);
        assert_eq!(library.by_ids(&ids).unwrap().len(), 2);
        assert_eq!(library.encoded_batch(&ids).unwrap().len(), 2);
        assert_eq!(
            library.photo_id_by_location("/p0.jpg").unwrap().as_deref(),
            Some("p0")
        );
        assert!(library.similar("p0", 8).unwrap().is_empty());
        assert!(!library.has_caption("p0").unwrap());
        assert!(library.ocr("p0").unwrap().is_empty());
        assert!(library.transcript("p0").unwrap().is_empty());
        assert!(library.model_timings("p0").unwrap().is_empty());
        assert!(library.model_timing_averages().unwrap().is_empty());
        assert!(library.heatmap_points().unwrap().is_empty());

        assert!(library.trash("p0").unwrap());
        assert_eq!(library.trash_count().unwrap(), 1);
        assert_eq!(library.trash_list(10).unwrap().len(), 1);
        assert!(library.restore("p0").unwrap());
        assert_eq!(library.trash_count().unwrap(), 0);
        assert!(library.trash("p1").unwrap());
        assert!(library.delete_permanently("p1").unwrap());
        assert!(library.photo("p1").unwrap().is_none());
        assert_eq!(library.empty_trash().unwrap(), 0);
    }

    #[test]
    fn library_service_returns_typed_browse_metadata() {
        let (services, dir) = test_services("browse");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 3);

        let browse = services
            .library()
            .browse("", false, false, &PhotoFilter::default())
            .unwrap();
        assert_eq!(browse.total, 3);
        assert_eq!(browse.groups.len(), 3);
        assert_eq!(browse.groups[0].key, "2026-05-03");
    }

    #[test]
    fn library_service_returns_photos_and_single_photo() {
        let (services, dir) = test_services("photos");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 2);

        let photos = services
            .library()
            .photos("", 0, 10, false, false, &PhotoFilter::default())
            .unwrap();
        assert_eq!(photos.len(), 2);
        let filtered = services
            .library()
            .list_files_filtered(
                "",
                0,
                10,
                false,
                false,
                vec![],
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
                false,
                None,
                None,
                false,
                false,
                false,
                false,
                false,
                None,
                None,
            )
            .unwrap();
        assert_eq!(filtered.len(), 2);
        assert_eq!(services.library().photo("p1").unwrap().unwrap().id, "p1");
        assert!(services.library().photo("missing").unwrap().is_none());
        assert!(services.library().stories("", 5).unwrap().is_empty());
    }

    #[test]
    fn people_service_covers_faces_tags_and_name_writes() {
        let (services, dir) = test_services("people-faces");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 1);
        let db = factory.open().unwrap();
        db.connection
            .execute("INSERT INTO people (id, name) VALUES ('p1', 'Alice')", ())
            .unwrap();
        db.connection
            .execute("INSERT INTO people (id, name) VALUES ('p2', 'Bob')", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, crop_path, encoded, person_id) \
                 VALUES ('p0', 'f1', '', '', 'p1')",
                (),
            )
            .unwrap();
        db.connection
            .execute("INSERT INTO tag (name) VALUES ('beach')", ())
            .unwrap();
        drop(db);

        let people = services.people();
        assert_eq!(people.list().unwrap().len(), 2);
        assert!(people.unnamed().unwrap().is_empty());
        assert_eq!(people.faces_for_person("p1").unwrap().len(), 1);
        assert_eq!(people.faces_for_photo("p0").unwrap().len(), 1);
        assert_eq!(people.photos("p1", 0, 10).unwrap().len(), 1);
        assert_eq!(people.best_of("p1", 10).unwrap().len(), 1);
        assert_eq!(people.solo("p1", 0, 10).unwrap().len(), 1);
        assert_eq!(people.top_tags().unwrap()[0].title, "beach");

        // Assigning to an existing person reassigns the face and removes the
        // old person, matching the legacy command semantics.
        assert_eq!(people.assign_name("f1", "Bob").unwrap(), "p2");
        assert_eq!(people.faces_for_person("p2").unwrap().len(), 1);
        people.rename("p2", "Bobby").unwrap();
        assert!(people
            .list()
            .unwrap()
            .iter()
            .any(|person| person.name == "Bobby"));
        people.merge("p1", "p2").unwrap();
        assert_eq!(people.list().unwrap().len(), 1);

        people.delete_face("f1").unwrap();
        assert!(people.faces_for_photo("p0").unwrap().is_empty());
    }

    #[test]
    fn album_service_keeps_write_and_trip_semantics() {
        let (services, dir) = test_services("album-writes");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 2);

        let albums = services.albums();
        let album = albums.create("Manual").unwrap();
        assert_eq!(albums.by_id(&album.id).unwrap().unwrap().name, "Manual");

        let ids = vec!["p0".to_string(), "p1".to_string()];
        albums.add_items(&album.id, &ids).unwrap();
        assert_eq!(albums.contents(&album.id, 0, 10).unwrap().len(), 2);
        albums
            .reorder(&album.id, &["p1".to_string(), "p0".to_string()])
            .unwrap();
        albums.remove_items(&album.id, &["p1".to_string()]).unwrap();
        assert_eq!(albums.contents(&album.id, 0, 10).unwrap().len(), 1);

        albums.rename(&album.id, "Renamed").unwrap();
        assert_eq!(albums.by_id(&album.id).unwrap().unwrap().name, "Renamed");

        let smart = albums
            .create_smart("Smart", &PhotoFilter::default(), "smart")
            .unwrap();
        assert_eq!(smart.kind, AlbumKind::Smart);
        albums
            .update_rule(&smart.id, &PhotoFilter::default())
            .unwrap();

        assert_eq!(albums.clear_dismissed_trips().unwrap(), 0);
        assert_eq!(albums.sync_trips().unwrap(), 0);
        assert!(albums.clip_categories().unwrap().is_empty());
        assert_eq!(albums.share_view(&album.id).unwrap(), 1);

        albums.delete(&album.id).unwrap();
        assert!(albums.by_id(&album.id).unwrap().is_none());
    }

    #[test]
    fn album_and_people_services_are_typed() {
        let (services, dir) = test_services("albums");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 1);
        let db = factory.open().unwrap();
        let album = db.create_album("Trip").unwrap();
        db.add_album_items(&album.id, &["p0".to_string()]).unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Alice')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, person_id) VALUES ('p0', 'f1', 'person-1')",
                (),
            )
            .unwrap();

        assert_eq!(services.albums().list().unwrap().len(), 1);
        assert_eq!(
            services.albums().by_kind(AlbumKind::Manual).unwrap().len(),
            1
        );
        assert_eq!(
            services.albums().contents(&album.id, 0, 10).unwrap().len(),
            1
        );
        assert!(!services.albums().sections().unwrap().is_empty());
        assert_eq!(services.people().list().unwrap().len(), 1);
        assert_eq!(
            services.people().photos("person-1", 0, 10).unwrap().len(),
            1
        );
        assert_eq!(services.people().best_of("person-1", 10).unwrap().len(), 1);
    }

    #[test]
    fn config_storage_and_duplicates_services_are_typed() {
        let (services, dir) = test_services("config");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 1);
        let db = factory.open().unwrap();
        db.add_directory("/photos");

        assert!(services.config().get("absent").unwrap().is_none());
        services.config().set("theme", "dark").unwrap();
        assert_eq!(
            services.config().get("theme").unwrap().as_deref(),
            Some("dark")
        );
        assert_eq!(services.config().all().unwrap().len(), 1);
        services.config().save("tier", "paid").unwrap();
        assert_eq!(
            services.config().get("tier").unwrap().as_deref(),
            Some("paid")
        );
        assert!(services.config().save("invalid_key_xyz", "x").is_err());
        assert_eq!(services.storage().folders().unwrap(), vec!["/photos"]);
        assert_eq!(services.storage().overview().unwrap().photo_count, 1);
        assert_eq!(services.duplicates().overview().unwrap().video_count, 0);
        assert!(services
            .duplicates()
            .groups(false, false)
            .unwrap()
            .is_empty());
        assert_eq!(
            services
                .duplicates()
                .stats(false, false)
                .unwrap()
                .group_count,
            0
        );
        let mut stages = Vec::new();
        let scan = services
            .duplicates()
            .scan_all(false, false, &mut |stage, _, _| {
                stages.push(stage.to_string())
            })
            .unwrap();
        assert!(scan.views.is_empty());
        assert_eq!(scan.computed, 0);
        assert_eq!(scan.overview.photo_count, 1);
        assert!(stages.contains(&"hashing".to_string()));
        // No model files in the test config dir, so CLIP yields no groups.
        assert!(services
            .duplicates()
            .clip_groups(false)
            .unwrap()
            .0
            .is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn device_service_keeps_legacy_inventory_and_session_writes() {
        let (services, _dir) = test_services("devices");
        let devices = services.devices();

        devices.join("192.168.1.10", "Phone").unwrap();
        assert_eq!(devices.list_peers().unwrap().len(), 1);
        let listed = devices.list().unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed[0].host);
        let phone = listed
            .iter()
            .find(|device| device.title == "Phone")
            .expect("phone listed");
        assert_eq!(phone.id, devices.list_peers().unwrap()[0].device_id);

        let id = devices.list_peers().unwrap()[0].device_id.clone();
        let peer = devices.list_peers().unwrap().remove(0);
        devices.register_peer(&peer).unwrap();
        devices.increment_peer_media(&id, 2, 1).unwrap();
        devices
            .set_peer_library_stats(&id, 10, 3, 100, 200)
            .unwrap();
        devices.mark_peer_seen(&id).unwrap();
        let updated = devices.list_peers().unwrap().remove(0);
        assert_eq!(updated.photo_count, 2);
        assert_eq!(updated.video_count, 1);
        assert_eq!(updated.remote_photo_count, 10);
        assert_eq!(updated.remote_video_count, 3);
        assert_eq!(updated.storage_used, 100);
        assert_eq!(updated.storage_capacity, 200);
        assert!(!updated.last_seen.is_empty());
        let _ = devices.pending_sync_counts().unwrap();

        devices.rename(&id, "Galaxy").unwrap();
        assert_eq!(devices.list_peers().unwrap()[0].name, "Galaxy");
        devices.rename("host", "Living Room PC").unwrap();
        assert_eq!(devices.list().unwrap()[0].title, "Living Room PC");
        assert!(devices.rename("host", "   ").is_err());

        devices.remove(&id).unwrap();
        assert!(devices.list_peers().unwrap().is_empty());

        devices
            .save_session(&SavedSession {
                room_id: "room-1".to_string(),
                signaling_url: "https://signal.example".to_string(),
                port: 0,
                is_initiator: true,
                passphrase: "secret".to_string(),
            })
            .unwrap();
        assert!(devices.load_session().unwrap().is_some());
        devices.clear_session().unwrap();
        assert!(devices.load_session().unwrap().is_none());
    }

    #[test]
    fn duplicates_service_keeps_legacy_trash_result() {
        let (services, dir) = test_services("dup-trash");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 2);

        let trashed = services
            .duplicates()
            .trash_members(&["p0".to_string(), "missing".to_string()])
            .unwrap();
        // `trash_photo` treats a missing id as success; keep that legacy shape.
        assert_eq!(trashed, vec!["p0", "missing"]);
        let db = factory.open().unwrap();
        let trashed_p0: bool = db
            .connection
            .query_row(
                "SELECT deleted_at IS NOT NULL FROM photo WHERE id = 'p0'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let trashed_p1: bool = db
            .connection
            .query_row(
                "SELECT deleted_at IS NOT NULL FROM photo WHERE id = 'p1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(trashed_p0);
        assert!(!trashed_p1);
    }

    #[test]
    fn maintenance_service_resolves_places_and_cleans_up() {
        let (services, dir) = test_services("maintenance");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        let db = factory.open().unwrap();
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded, latitude, longitude) \
                 VALUES ('geo', '/geo.jpg', '2026-01-01', '', 40.7128, -74.0060)",
                (),
            )
            .unwrap();
        drop(db);

        let maintenance = services.maintenance();
        assert_eq!(maintenance.last_scan_time().unwrap(), "Never");
        assert_eq!(
            maintenance.missing_thumbnail_locations().unwrap(),
            vec!["/geo.jpg"]
        );
        assert_eq!(maintenance.photos_missing_thumbnails(10).unwrap().len(), 1);
        assert!(maintenance
            .update_photo_thumbnail("geo", "data:image/png;base64,AA")
            .unwrap());
        assert!(maintenance
            .missing_thumbnail_locations()
            .unwrap()
            .is_empty());
        assert!(!maintenance.cleanup_database(false).unwrap());
        assert_eq!(maintenance.resolve_photo_locations().unwrap(), 1);
        let names = maintenance.location_names().unwrap();
        assert_eq!(names.len(), 1);
        assert!(names[0].contains("New York"));

        assert!(maintenance.cleanup_database(true).unwrap());
        assert!(maintenance.location_names().unwrap().is_empty());
    }

    #[test]
    fn model_service_reports_unindexed_count_and_rowid_cutoff() {
        let (services, dir) = test_services("models");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 3);
        let db = factory.open().unwrap();
        db.connection
            .execute("UPDATE photo SET indexed = 2 WHERE id = 'p0'", ())
            .unwrap();
        drop(db);

        assert_eq!(services.models().unindexed_count().unwrap(), 2);
        assert!(services.models().max_photo_rowid().unwrap() >= 3);
        services.models().start_face_indexing().unwrap();
        assert_eq!(
            services.config().get("indexing_mode").unwrap().as_deref(),
            Some("immediate")
        );
    }

    #[test]
    fn model_service_catalog_defaults_to_nine_enabled_models() {
        let (services, _dir) = test_services("model-catalog");
        let catalog = services.models().catalog().unwrap();
        assert_eq!(catalog.len(), FEASIBILITY_MODELS.len());
        assert!(catalog
            .iter()
            .all(|model| model.enabled && !model.downloaded));
        assert!(catalog.iter().all(|model| model.bytes > 0));

        services.models().set_enabled("face", false).unwrap();
        let catalog = services.models().catalog().unwrap();
        let face = catalog.iter().find(|model| model.id == "face").unwrap();
        assert!(!face.enabled);
        assert_eq!(
            services
                .config()
                .get("model_enabled_arcface")
                .unwrap()
                .as_deref(),
            Some("false")
        );
    }

    #[test]
    fn model_catalog_survives_a_missing_library() {
        let dir = std::env::temp_dir().join(format!(
            "siegu-services-no-db-model-catalog-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("models")).unwrap();

        let services = Services::with_config_dir(&dir);
        assert!(!dir.join("siegu.db").exists());
        let catalog = services.models().catalog().unwrap();
        assert_eq!(catalog.len(), FEASIBILITY_MODELS.len());
        assert!(catalog
            .iter()
            .all(|model| model.enabled && !model.downloaded));
    }

    #[test]
    fn search_service_returns_typed_stories_facets_and_day_counts() {
        let (services, dir) = test_services("search");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&dir));
        seed_photos(&factory, 2);

        let search = services.search();
        assert!(search.stories("", 5).unwrap().is_empty());
        let facets = search.facets().unwrap();
        assert_eq!(facets.stats.photos, 2);
        let counts = search.day_counts("2026-05-01", "2026-05-31").unwrap();
        assert_eq!(counts.len(), 2);
        assert_eq!(counts[0].photos, 1);
    }

    #[test]
    fn suggestion_service_returns_typed_search_objects() {
        let (services, _dir) = test_services("suggestions");
        let factory: Arc<dyn DatabaseFactory> = Arc::new(FileDatabaseFactory::new(&_dir));
        let db = factory.open().unwrap();
        db.connection
            .execute("INSERT INTO tag (name) VALUES ('cat')", ())
            .unwrap();
        db.connection
            .execute("INSERT INTO place (name) VALUES ('Paris, France')", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Alice')",
                (),
            )
            .unwrap();
        drop(db);

        let suggestions = services.suggestions().objects("a").unwrap();
        assert!(suggestions
            .iter()
            .any(|item| item.title == "cat" && item.suggestion_type == "tag"));
        assert!(suggestions
            .iter()
            .any(|item| { item.title == "Paris, France" && item.suggestion_type == "location" }));
        assert!(suggestions
            .iter()
            .any(|item| item.title == "Alice" && item.suggestion_type == "person"));
    }

    #[test]
    fn directory_service_keeps_legacy_folder_and_onboarding_semantics() {
        let (services, _dir) = test_services("directories");
        let dirs = services.directories();
        assert!(!dirs.is_initialized().unwrap());

        dirs.add("/photos").unwrap();
        dirs.add("/videos").unwrap();
        assert_eq!(dirs.list().unwrap(), vec!["/photos", "/videos"]);
        assert!(dirs.is_initialized().unwrap());

        dirs.remove("/photos").unwrap();
        assert_eq!(dirs.list().unwrap(), vec!["/videos"]);
        dirs.remove_full("/videos").unwrap();
        assert!(dirs.list().unwrap().is_empty());

        dirs.mark_onboarding_complete().unwrap();
        assert!(dirs.is_initialized().unwrap());
    }

    #[test]
    fn an_unopenable_library_is_a_recoverable_error() {
        let dir = std::env::temp_dir().join(format!(
            "siegu-services-invalid-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::write(&dir, b"not a directory");
        let services = Services::with_config_dir(&dir);
        assert!(services
            .library()
            .browse("", false, false, &PhotoFilter::default())
            .is_err());
        assert!(services.config().get("theme").is_err());
        let _ = std::fs::remove_file(&dir);
    }
}
