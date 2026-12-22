use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

mod app_ipc;
mod tile_http;

use base64::Engine as _;
use serde_json::Value;
use siegu_core::database::{
    Album, AlbumKind, AlbumSection, AlbumSectionItem, DeviceInfo, PersonMatch, PhotoDateGroup,
    PhotoFilter,
};
use siegu_core::devices::{is_storage_over_quota, storage_percent};
use siegu_core::duplicates::{DuplicateGroupView, DuplicateStats};
use siegu_core::map::{
    build_heat_points, build_trip_routes, cluster_hue, cluster_map_points, frame_coordinates,
    frame_map_points, MapCluster, MapFraming, MapHeatPoint, MapRoute,
};
use siegu_core::ml_engine::models::{
    REASON_LOAD_FAILED, REASON_LOW_RAM, REASON_MEMORY_BUDGET, REASON_NOT_DOWNLOADED,
};
use siegu_core::{
    config::default_config_dir,
    memory_pressure,
    scanner::{extract_photo_metadata, photo_from_metadata, ScanGuard},
    PersonWithFace, Photo, StoryCard,
};
use siegu_runtime::{
    model_download, scan_library, services::ModelCatalogEntry, LanHostInfo, MediaServer,
    RuntimeEvent, RuntimeEventChannel, RuntimeResult, ScanEvent, ScanEventSink, ScanRequest,
    Services, SyncSession,
};
use siegu_ui::{
    ely::{
        self,
        buttons::{Button, ButtonVariant},
        data_display::Tone,
        feedback::Banner,
        forms::{Choice, InputEvent, MultiSelect, SearchInput, Select, Switch, TextInput},
        layout::{columns_for, ScrollArea},
        maps::{GeoHeatmap, LatLon, MapMarker, MapView, MapViewport, RouteLine, Tile, WorldMap},
        motion::{ProgressBar, Skeleton},
        overlays::{ConfirmDialog, Dialog, PromptDialog},
        primitives::{FocusScope, Icon, IconName, Image as ElyImage, Severity},
        theme::{ActiveTheme, IconSize, Mode, Radius, TextSize, Theme},
        typography::{EllipsisTooltip, Heading, Paragraph},
    },
    gpui::{
        black, canvas, div, list, px, relative, size, AnyElement, App, AppContext, AsyncApp,
        Bounds, Context, Entity, FocusHandle, FontWeight, Image, ImageFormat, ImageSource,
        InteractiveElement, IntoElement, KeyDownEvent, ListAlignment, ListOffset, ListState,
        ParentElement, PathPromptOptions, Pixels, Render, SharedString, StatefulInteractiveElement,
        Styled, Subscription, SystemNotification, TitlebarOptions, WeakEntity, Window,
        WindowAppearance, WindowBounds, WindowOptions,
    },
    gpui_platform, i18n, insight_percent, CollectionCard, InfoCard, MediaViewer, PhotoCard,
    PhotoGrid, SieguAppShell, ViewerField, ViewerInsight, ViewerMetadata, ViewerPerson,
    ViewerSimilarPhoto,
};
use tokio::sync::mpsc::{self, UnboundedSender};
use url::Url;

/// A top-level place in the app. Keep the ids in sync with `siegu_ui::nav`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    Library,
    Map,
    People,
    Collections,
    Devices,
    Duplicates,
    Settings,
}

impl Section {
    fn from_id(id: &str) -> Self {
        match id {
            "map" => Self::Map,
            "people" => Self::People,
            "collections" => Self::Collections,
            "devices" => Self::Devices,
            "duplicates" => Self::Duplicates,
            "settings" => Self::Settings,
            _ => Self::Library,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Library => "library",
            Self::Map => "map",
            Self::People => "people",
            Self::Collections => "collections",
            Self::Devices => "devices",
            Self::Duplicates => "duplicates",
            Self::Settings => "settings",
        }
    }

    fn subtitle(self, cx: &App) -> SharedString {
        match self {
            Self::Library => i18n::text(cx, "gpu.library_subtitle", &[]),
            Self::Map => i18n::text(cx, "map.desc", &[]),
            Self::People => i18n::text(cx, "people.desc", &[]),
            Self::Collections => i18n::text(cx, "albums.desc", &[]),
            Self::Devices => i18n::text(cx, "devices.desc", &[]),
            Self::Duplicates => i18n::text(cx, "duplicates.desc", &[]),
            Self::Settings => i18n::text(cx, "settings.desc", &[]),
        }
    }
}

/// How the desktop palette chooses light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ThemePreference {
    /// Follow the OS window appearance.
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    fn from_setting(value: &str) -> Self {
        if value.eq_ignore_ascii_case("light") {
            Self::Light
        } else if value.eq_ignore_ascii_case("dark") {
            Self::Dark
        } else {
            Self::System
        }
    }

    fn as_setting(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    fn appearance(self, system: WindowAppearance) -> WindowAppearance {
        match self {
            Self::System => system,
            Self::Light => WindowAppearance::Light,
            Self::Dark => WindowAppearance::Dark,
        }
    }

    fn mode(self, system: WindowAppearance) -> Mode {
        self.appearance(system).into()
    }
}

const PHOTO_WINDOW_SIZE: usize = 180;
const PHOTO_GAP: Pixels = px(16.0);
const PHOTO_CARD_WIDTH: Pixels = px(220.0);
const PHOTO_ROW_HEIGHT: Pixels = px(236.0);
const LIBRARY_MONTH_HEADER_HEIGHT: Pixels = px(64.0);
const LIBRARY_DAY_HEADER_HEIGHT: Pixels = px(40.0);
const MAP_CLUSTER_DECIMALS: u32 = 2;
const DEFAULT_MAP_TILE_URL: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";

/// A built-in online tile provider. OpenStreetMap is the safe default: it works
/// without an API key and is selected the first time online tiles are enabled.
/// Everything else is a user-supplied custom tile URL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MapTileProvider {
    #[default]
    Osm,
    Custom,
}

impl MapTileProvider {
    fn from_setting(value: &str) -> Self {
        match value {
            // Older builds offered CARTO presets. Treat their saved setting as
            // custom so the URL stays editable now that only OSM is built in.
            "custom" | "carto_light" | "carto_voyager" => Self::Custom,
            _ => Self::Osm,
        }
    }

    fn as_setting(self) -> &'static str {
        match self {
            Self::Osm => "osm",
            Self::Custom => "custom",
        }
    }

    fn from_url(url: &str) -> Self {
        match url.trim() {
            "" | DEFAULT_MAP_TILE_URL => Self::Osm,
            _ => Self::Custom,
        }
    }

    fn url(self) -> Option<&'static str> {
        match self {
            Self::Osm => Some(DEFAULT_MAP_TILE_URL),
            Self::Custom => None,
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Osm => "settings.map_provider_osm",
            Self::Custom => "settings.map_provider_custom",
        }
    }

    fn accepts_key(self) -> bool {
        self == Self::Custom
    }
}

/// A library photo paired with its pre-resolved thumbnail source.
#[derive(Clone)]
struct PhotoEntry {
    photo: Photo,
    thumbnail: Option<ImageSource>,
}

/// A video highlighted by the "worth watching" rail.
#[derive(Clone)]
struct VideoRailEntry {
    title: String,
    location: String,
    thumbnail: Option<ImageSource>,
}

/// A story card rendered above the search results.
#[derive(Clone)]
struct StoryCardEntry {
    card: StoryCard,
    thumbnail: Option<ImageSource>,
}

/// Thread-safe form of a video rail entry, resolved before the UI merge.
struct VideoRailLoad {
    title: String,
    location: String,
    thumbnail: Option<StoredImage>,
}

/// A bounded, contiguous slice of library photos. The virtual grid only needs
/// the rows in view, so we never hold the whole library in memory.
#[derive(Default)]
struct PhotoWindow {
    /// Debug rendering of the complete `PhotoFilter`, so any facet change
    /// invalidates cached thumbnails instead of showing rows from the old filter.
    filter_key: String,
    start: usize,
    photos: Vec<PhotoEntry>,
}

impl PhotoWindow {
    fn matches(&self, filter_key: &str) -> bool {
        self.filter_key == filter_key
    }

    fn contains(&self, index: usize) -> bool {
        index >= self.start && index - self.start < self.photos.len()
    }

    fn get(&self, index: usize) -> Option<&PhotoEntry> {
        self.contains(index)
            .then(|| &self.photos[index - self.start])
    }
}

/// What one virtual item in the date-grouped library represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LibraryItemKind {
    Month,
    Day,
    Photos,
}

/// One virtual item in the date-grouped library. Month/day headers and photo
/// rows have different heights, so they live in variable-height `ListState`.
#[derive(Clone, Copy, Debug)]
struct LibraryItem {
    kind: LibraryItemKind,
    group: usize,
    row: usize,
    group_start: usize,
    group_count: usize,
}

/// A person paired with their pre-resolved representative face thumbnail.
struct PersonEntry {
    person: PersonWithFace,
    thumbnail: Option<ImageSource>,
}

/// A thumbnail that can cross a thread boundary. `ImageSource` itself cannot,
/// but the decoded image or its local path can be resolved on the UI thread.
enum StoredImage {
    Image(Arc<Image>),
    Path(PathBuf),
}

impl StoredImage {
    fn into_source(self) -> ImageSource {
        match self {
            Self::Image(image) => ImageSource::Image(image),
            Self::Path(path) => ImageSource::from(path),
        }
    }
}

/// The requested thumbnail size is part of the cache key. The decoded data
/// URLs in the database are already generated at this size.
const THUMB_CACHE_SIZE: u32 = 320;
const THUMB_CACHE_CAPACITY: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ThumbCacheKey {
    id: String,
    size: u32,
    mtime: u64,
}

struct ThumbCache {
    images: HashMap<ThumbCacheKey, Arc<Image>>,
    lru: VecDeque<ThumbCacheKey>,
}

impl ThumbCache {
    fn new() -> Self {
        Self {
            images: HashMap::new(),
            lru: VecDeque::with_capacity(THUMB_CACHE_CAPACITY),
        }
    }

    fn get(&mut self, key: &ThumbCacheKey) -> Option<Arc<Image>> {
        let image = self.images.get(key)?.clone();
        if let Some(pos) = self.lru.iter().position(|entry| entry == key) {
            let hot = self.lru.remove(pos).unwrap();
            self.lru.push_back(hot);
        }
        Some(image)
    }

    fn insert(&mut self, key: ThumbCacheKey, image: Arc<Image>) {
        if self.images.contains_key(&key) {
            if let Some(pos) = self.lru.iter().position(|entry| entry == &key) {
                self.lru.remove(pos);
            }
        } else if self.images.len() >= THUMB_CACHE_CAPACITY {
            if let Some(oldest) = self.lru.pop_front() {
                self.images.remove(&oldest);
            }
        }
        self.images.insert(key.clone(), image);
        self.lru.push_back(key);
    }
}

fn thumbnail_cache() -> &'static Mutex<ThumbCache> {
    static CACHE: OnceLock<Mutex<ThumbCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ThumbCache::new()))
}

fn file_mtime(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// The heavy half of startup: local SQLite queries and thumbnail lookups.
#[derive(Default)]
struct LibraryLoad {
    total_photos: usize,
    date_groups: Vec<PhotoDateGroup>,
    people: Vec<(PersonWithFace, Option<StoredImage>)>,
    facets: SearchFacetsData,
    videos_worth_watching: Vec<VideoRailLoad>,
    map_point_count: usize,
    map_clusters: Vec<MapCluster>,
    map_framing: MapFraming,
    map_heat: Vec<MapHeatPoint>,
    map_routes: Vec<MapRoute>,
    albums: Vec<Album>,
    album_sections: Vec<AlbumSection>,
    trash_count: usize,
}

/// Facet values offered by the library filter panel. They come from the local
/// SQLite indexes; no network or second device is involved.
#[derive(Clone, Default)]
struct SearchFacetsData {
    /// `(person id, display name)`; an empty name is an unnamed face group.
    people: Vec<(String, String)>,
    locations: Vec<String>,
    tags: Vec<String>,
    cameras: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SearchSort {
    #[default]
    Newest,
    Best,
    Random,
}

impl SearchSort {
    /// The three orders the legacy toolbar offers.
    fn values() -> [Self; 3] {
        [Self::Newest, Self::Best, Self::Random]
    }

    fn from_setting(value: &str) -> Self {
        match value {
            "best" => Self::Best,
            "random" => Self::Random,
            _ => Self::Newest,
        }
    }

    fn as_setting(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Best => "best",
            Self::Random => "random",
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Newest => "search.sort_newest",
            Self::Best => "search.sort_best",
            Self::Random => "search.sort_random",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SearchStorageFilter {
    #[default]
    Any,
    Stored,
    NotStored,
}

impl SearchStorageFilter {
    fn from_setting(value: &str) -> Self {
        match value {
            "stored" => Self::Stored,
            "not_stored" => Self::NotStored,
            _ => Self::Any,
        }
    }

    fn as_setting(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Stored => "stored",
            Self::NotStored => "not_stored",
        }
    }
}

/// Desktop-side search state. The query, favorites and videos switches remain
/// separate for the existing toolbar; everything here maps to `PhotoFilter`
/// fields that the core database already knows how to apply.
#[derive(Clone, Debug, Default)]
struct SearchFilterState {
    person_ids: Vec<String>,
    person_exclude_ids: Vec<String>,
    person_match: PersonMatch,
    person_alone: bool,
    location: Option<String>,
    tag: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
    camera: Option<String>,
    aesthetics_min: Option<f64>,
    has_faces: bool,
    papers: bool,
    nsfw_only: bool,
    storage: SearchStorageFilter,
    sort: SearchSort,
}

impl SearchFilterState {
    /// Load a smart album rule into the visible filter controls. Free-text,
    /// favorites and videos live in separate toolbar state and are applied by
    /// the caller so the round-trip through `current_smart_album_rule` is exact.
    fn from_filter(filter: &PhotoFilter) -> Self {
        Self {
            person_ids: filter.person_ids.clone(),
            person_exclude_ids: filter.person_exclude_ids.clone(),
            person_match: filter.person_match,
            person_alone: filter.person_alone,
            location: filter.location.clone(),
            tag: filter.tag.clone(),
            date_from: filter.date_from.clone(),
            date_to: filter.date_to.clone(),
            camera: filter.camera.clone(),
            aesthetics_min: filter.aesthetics_min,
            has_faces: filter.has_faces,
            papers: filter.papers,
            nsfw_only: filter.nsfw_only,
            storage: if filter.stored_only {
                SearchStorageFilter::Stored
            } else if filter.not_stored_only {
                SearchStorageFilter::NotStored
            } else {
                SearchStorageFilter::Any
            },
            sort: if filter.random {
                SearchSort::Random
            } else {
                SearchSort::from_setting(filter.order_by.as_deref().unwrap_or("newest"))
            },
        }
    }

    fn to_photo_filter(&self) -> PhotoFilter {
        let (random, order_by) = match self.sort {
            SearchSort::Random => (true, None),
            sort => (false, Some(sort.as_setting().to_string())),
        };
        PhotoFilter {
            person_ids: self.person_ids.clone(),
            person_exclude_ids: self.person_exclude_ids.clone(),
            person_match: self.person_match,
            person_alone: self.person_alone,
            location: self.location.clone(),
            tag: self.tag.clone(),
            date_from: self.date_from.clone(),
            date_to: self.date_to.clone(),
            query: None,
            videos: None,
            favorite: false,
            has_faces: self.has_faces,
            aesthetics_min: self.aesthetics_min,
            camera: self.camera.clone(),
            papers: self.papers,
            nsfw_only: self.nsfw_only,
            stored_only: self.storage == SearchStorageFilter::Stored,
            not_stored_only: self.storage == SearchStorageFilter::NotStored,
            random,
            order_by,
            album_id: None,
        }
    }

    fn is_active(&self) -> bool {
        !self.person_ids.is_empty()
            || !self.person_exclude_ids.is_empty()
            || self.person_alone
            || self.location.is_some()
            || self.tag.is_some()
            || self.date_from.is_some()
            || self.date_to.is_some()
            || self.camera.is_some()
            || self.aesthetics_min.is_some()
            || self.has_faces
            || self.papers
            || self.nsfw_only
            || self.storage != SearchStorageFilter::Any
            || self.sort != SearchSort::Newest
    }

    fn clear_chip(&mut self, id: &str) {
        match id {
            "people" => {
                self.person_ids.clear();
                self.person_match = PersonMatch::And;
            }
            "person_alone" => self.person_alone = false,
            "location" => self.location = None,
            "tag" => self.tag = None,
            "date_range" => {
                self.date_from = None;
                self.date_to = None;
            }
            "camera" => self.camera = None,
            "quality" => self.aesthetics_min = None,
            "faces" => self.has_faces = false,
            "papers" => self.papers = false,
            "nsfw" => self.nsfw_only = false,
            "storage" => self.storage = SearchStorageFilter::Any,
            "sort" => self.sort = SearchSort::Newest,
            "all" => *self = Self::default(),
            _ => {}
        }
    }
}

/// Everything the desktop shell reads from the local library once at startup.
#[derive(Default)]
struct LibraryData {
    total_photos: usize,
    date_groups: Vec<PhotoDateGroup>,
    people: Vec<PersonEntry>,
    facets: SearchFacetsData,
    videos_worth_watching: Vec<VideoRailEntry>,
    stories: Vec<StoryCardEntry>,
    map_point_count: usize,
    map_clusters: Vec<MapCluster>,
    map_framing: MapFraming,
    map_heat: Vec<MapHeatPoint>,
    map_routes: Vec<MapRoute>,
    map_routes_visible: bool,
    map_tiles_enabled: bool,
    map_tile_provider: MapTileProvider,
    map_tile_url: String,
    map_tile_key: String,
    albums: Vec<Album>,
    album_sections: Vec<AlbumSection>,
    trash_count: usize,
    settings: Vec<(String, String)>,
    models: Vec<ModelCatalogEntry>,
    theme_preference: ThemePreference,
    auto_scan: bool,
    sync_enabled: bool,
    sidebar_collapsed: bool,
    language: String,
}

/// Config keys that are safe to show in the desktop settings view, paired with
/// the locale key used to label them. Tokens and passwords are excluded.
const DISPLAY_SETTINGS: &[(&str, &str)] = &[
    ("language", "language.label"),
    ("tier", "gpu.setting_tier"),
    ("indexing_mode", "gpu.setting_indexing_mode"),
    ("scan_threads", "gpu.setting_scan_threads"),
    ("ml_threads", "gpu.setting_ml_threads"),
    ("ml_memory_budget_mb", "gpu.setting_ml_memory"),
    ("max_storage_mb", "gpu.setting_max_storage"),
    ("last_scan_completed", "gpu.setting_last_scan"),
];

/// A filtered photo grid opened from a Map, People, or Collections card.
struct DrillDown {
    title: String,
    subtitle: String,
    /// Set immediately so the header and back button paint without waiting
    /// for the photo query. Cleared when the query returns.
    loading: bool,
    photos: Vec<PhotoEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScanPhase {
    Idle,
    Discovering,
    Complete,
    Cancelled,
    Blocked,
    Failed,
}

impl ScanPhase {
    fn banner_severity(self) -> Option<Severity> {
        match self {
            Self::Idle => None,
            Self::Discovering => Some(Severity::Info),
            Self::Complete => Some(Severity::Success),
            Self::Cancelled | Self::Blocked => Some(Severity::Warning),
            Self::Failed => Some(Severity::Danger),
        }
    }
}

#[derive(Clone, Debug)]
struct ScanStatus {
    phase: ScanPhase,
    message: String,
    current: usize,
    total: usize,
    files_found: usize,
}

impl Default for ScanStatus {
    fn default() -> Self {
        Self {
            phase: ScanPhase::Idle,
            message: String::new(),
            current: 0,
            total: 0,
            files_found: 0,
        }
    }
}

/// Progress reported by the background discovery thread.
enum ScanMessage {
    Discovering {
        current: usize,
        total: usize,
        directory: String,
        files_found: usize,
    },
    Complete {
        files_found: usize,
    },
    Cancelled,
    Failed(String),
}

/// Duplicate detection is lazy: the first visit to Space saver hashes files in
/// a background thread, and the result is cached until something changes it.
struct DuplicateData {
    groups: Vec<DuplicateGroupView>,
    stats: DuplicateStats,
    library_bytes: u64,
}

#[derive(Default)]
struct DuplicateStatus {
    running: bool,
    done: usize,
    total: usize,
    error: Option<String>,
}

enum DuplicateMessage {
    Progress { done: usize, total: usize },
    Complete(DuplicateData),
    Failed(String),
}

/// Live state for the single model download the settings view allows at once.
enum ModelDownloadState {
    Running {
        model: String,
        done: u64,
        total: u64,
    },
    Finished {
        model: String,
    },
    Failed {
        model: String,
        message: String,
    },
}

/// Only an in-flight download occupies the single download slot. A finished or
/// failed attempt keeps its status/notice visible but must not block the next
/// model from being downloaded.
fn model_download_busy(state: &Option<ModelDownloadState>) -> bool {
    matches!(state, Some(ModelDownloadState::Running { .. }))
}

#[derive(Debug)]
enum ModelDownloadMessage {
    Progress { done: u64, total: u64 },
    Complete,
    Failed(String),
}

/// Connection state mirrors `useSyncStore.connection` in the Vue app. The
/// desktop shell consumes the same runtime events instead of Tauri listeners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SyncConnection {
    #[default]
    Idle,
    Connected,
    Offline,
}

/// Progress fields forwarded by `sync-progress`. The bar deliberately uses
/// completed/total files, matching DeviceList.vue rather than per-file bytes.
#[derive(Clone, Debug, Default, PartialEq)]
struct SyncProgressUi {
    status: String,
    phase: String,
    items_completed: usize,
    items_total: usize,
    percent: f64,
}

/// UI-owned view of the runtime sync session. The session itself keeps running
/// while dialogs close or sections change; only an explicit disconnect stops it.
#[derive(Clone, Debug, Default)]
struct ViewOnlyPhoto {
    id: String,
    location: String,
    created: String,
}

#[derive(Default)]
struct SyncUiState {
    connection: SyncConnection,
    status: String,
    syncing: bool,
    hosting: bool,
    joining: bool,
    scanning: bool,
    progress: SyncProgressUi,
    error: Option<String>,
    host_info: Option<LanHostInfo>,
    discovered_hosts: Vec<(String, String)>,
    view_only_active: bool,
    view_only_loading: bool,
    view_only_fetching: Option<String>,
    view_only_photos: Vec<ViewOnlyPhoto>,
    media_server_port: u16,
}

impl SyncUiState {
    fn is_active(&self) -> bool {
        self.host_info.is_some() || self.connection != SyncConnection::Idle
    }

    fn apply_progress(&mut self, progress: SyncProgressUi) {
        self.syncing = if progress.status.is_empty() {
            progress.phase == "syncing"
        } else {
            is_syncing_status(&progress.status)
        };
        if !progress.status.is_empty() {
            self.status = progress.status.clone();
        }
        self.progress = progress;
    }
}

/// A pending device management dialog. The rename field is an entity so its
/// text and selection survive repaints while the dialog is open.
#[derive(Clone)]
enum DeviceDialog {
    Host {
        info: LanHostInfo,
    },
    Join {
        phrase: Entity<TextInput>,
        hosts: Vec<(String, String)>,
    },
    Rename {
        id: String,
        field: Entity<TextInput>,
    },
    Remove {
        id: String,
        title: String,
    },
}

/// A pending person management dialog. The rename field is an entity so its
/// text and selection survive repaints while the dialog is open.
#[derive(Clone)]
enum PersonDialog {
    Rename {
        id: String,
        field: Entity<TextInput>,
    },
    Merge {
        id: String,
        target_id: Option<String>,
    },
}

/// A pending collection dialog. Text inputs are entities so typed values
/// survive repaints while the dialog is open.
#[derive(Clone)]
enum AlbumDialog {
    Create {
        field: Entity<TextInput>,
    },
    CreateSmart {
        field: Entity<TextInput>,
        rule: PhotoFilter,
    },
    Rename {
        id: String,
        field: Entity<TextInput>,
    },
    Delete {
        id: String,
        name: String,
    },
    AddTo {
        photo_id: String,
        field: Entity<TextInput>,
    },
}

/// What the map is currently framed on. A single trip is much easier to read
/// when the map zooms to it; the whole library stays one click away.
#[derive(Clone, Copy, PartialEq)]
enum MapFrameMode {
    AllPhotos,
    Trip,
}

/// The desktop shell. Reads the local library and renders one section at a time.
struct Siegu {
    focus: FocusHandle,
    section: Section,
    sidebar_collapsed: bool,
    search_input: Entity<TextInput>,
    search_query: String,
    story_generation: usize,
    recent_searches: Vec<String>,
    date_from_input: Entity<TextInput>,
    date_to_input: Entity<TextInput>,
    camera_input: Entity<TextInput>,
    map_tile_url_input: Entity<TextInput>,
    map_tile_key_input: Entity<TextInput>,
    storage_cap_input: Entity<TextInput>,
    favorites_only: bool,
    videos_only: bool,
    search_filters: SearchFilterState,
    filters_open: bool,
    library_window: PhotoWindow,
    library_items: Vec<LibraryItem>,
    library_columns: usize,
    library_list: ListState,
    grid_width: Entity<Pixels>,
    /// True until the first background library query completes.
    data_loading: bool,
    /// Guards against a slow query overwriting a newer drill-down.
    drill_down_generation: u64,
    drill_down: Option<DrillDown>,
    /// Bumped when the framing target changes so the map view rebuilds.
    map_frame_nonce: u64,
    /// Whether the map is framed on all photos or the selected trip.
    map_frame_mode: MapFrameMode,
    /// The single trip route drawn on the map. `None` means there are no routes.
    map_route_index: Option<usize>,
    selected_photo: Option<usize>,
    viewer_override: Option<PhotoEntry>,
    /// Cached metadata for the open viewer, keyed by photo id. Opening a viewer
    /// reads a few linked SQLite tables once instead of on every repaint.
    viewer_metadata: Option<(String, ViewerMetadata)>,
    onboarding: bool,
    folders: Vec<String>,
    scan_status: ScanStatus,
    scan_running: bool,
    scan_abort: Option<Arc<AtomicBool>>,
    duplicates: Option<DuplicateData>,
    duplicate_status: DuplicateStatus,
    /// Per-group "keep" selection keyed by sorted member ids. Empty means the
    /// detected best member (or the first member) stays, matching the Vue app.
    duplicate_keep: HashMap<String, String>,
    /// Devices are read from SQLite on demand; sync state comes from the runtime.
    devices: Vec<DeviceInfo>,
    device_dialog: Option<DeviceDialog>,
    device_error: Option<String>,
    sync_session: SyncSession,
    sync_handle: tokio::runtime::Handle,
    sync_ui: SyncUiState,
    person_dialog: Option<PersonDialog>,
    album_dialog: Option<AlbumDialog>,
    album_error: Option<String>,
    album_notice: Option<String>,
    /// Id of the smart album whose rule is being edited from Collections.
    editing_smart_album: Option<String>,
    /// `None` is closed; `Some(false)` is the first confirmation step and
    /// `Some(true)` is the final destructive step.
    maintenance_confirm: Option<bool>,
    /// Trash is a temporary drill-down opened from the Collections toolbar.
    trash_open: bool,
    trash_loading: bool,
    trash_photos: Vec<PhotoEntry>,
    trash_error: Option<String>,
    model_download: Option<ModelDownloadState>,
    model_notice: Option<String>,
    data: LibraryData,
    _appearance: Subscription,
}

fn is_syncing_status(status: &str) -> bool {
    let status = status.trim();
    !status.is_empty()
        && status != "idle"
        && !status.contains("Finished")
        && !status.contains("Up to date")
        && !status.contains("All files synced")
}

fn sync_progress_from_payload(payload: &Value) -> SyncProgressUi {
    let status = payload
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let phase = payload
        .get("phase")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let items_completed = payload
        .get("items_completed")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let items_total = payload
        .get("items_total")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    // DeviceList.vue computes the bar from whole files, not transferred bytes.
    let percent = if items_total > 0 {
        (items_completed as f64 / items_total as f64) * 100.0
    } else {
        payload
            .get("progress")
            .and_then(Value::as_f64)
            .unwrap_or_default()
    };
    SyncProgressUi {
        status,
        phase,
        items_completed,
        items_total,
        percent,
    }
}

fn sync_error_message(payload: &Value) -> String {
    if let Some(message) = payload.as_str() {
        return message.to_string();
    }
    if let Some(message) = payload.get("message").and_then(Value::as_str) {
        return message.to_string();
    }
    payload.to_string()
}

fn sync_connection_from_state(state: &str) -> Option<SyncConnection> {
    let state = state.to_ascii_lowercase();
    if state == "connected" || state.contains("peer connected") {
        return Some(SyncConnection::Connected);
    }
    if state.contains("disconnect")
        || state.contains("failed")
        || state.contains("closed")
        || state.contains("error")
        || state.contains("offline")
    {
        return Some(SyncConnection::Offline);
    }
    if state.contains("waiting")
        || state.contains("awaiting")
        || state.contains("connecting")
        || state.contains("searching")
    {
        return Some(SyncConnection::Idle);
    }
    None
}

impl Siegu {
    fn section_title(&self, cx: &App) -> SharedString {
        match self.section {
            Section::Library => i18n::text(cx, "dock.home", &[]),
            Section::Map => i18n::text(cx, "dock.map", &[]),
            Section::People => i18n::text(cx, "search.people_section", &[]),
            Section::Collections => i18n::text(cx, "dock.collections", &[]),
            Section::Devices => i18n::text(cx, "dock.devices", &[]),
            Section::Duplicates => i18n::text(cx, "dock.duplicates", &[]),
            Section::Settings => i18n::text(cx, "dock.settings", &[]),
        }
    }

    fn active_count(&self) -> usize {
        self.drill_down
            .as_ref()
            .map(|dd| dd.photos.len())
            .unwrap_or(self.data.total_photos)
    }

    fn current_photo_filter(&self) -> PhotoFilter {
        self.search_filters.to_photo_filter()
    }

    /// The full rule used by "Save search as album". The live query uses the
    /// text box separately, so fold it and the toolbar switches back into the
    /// `PhotoFilter` before persisting a smart album.
    fn current_smart_album_rule(&self) -> PhotoFilter {
        let mut rule = self.current_photo_filter();
        let query = self.search_query.trim();
        rule.query = (!query.is_empty()).then(|| query.to_string());
        rule.videos = self.videos_only.then_some(true);
        rule.favorite = self.favorites_only;
        rule
    }

    fn filter_signature(&self) -> String {
        photo_filter_signature(
            &self.search_query,
            self.favorites_only,
            self.videos_only,
            &self.current_photo_filter(),
        )
    }

    /// Keep the text inputs in sync after a chip removal or a full reset.
    /// Their subscriptions see the same value and do not re-run the query.
    fn sync_filter_inputs(&mut self, cx: &mut Context<Self>) {
        let date_from = self.search_filters.date_from.clone().unwrap_or_default();
        let date_to = self.search_filters.date_to.clone().unwrap_or_default();
        let camera = self.search_filters.camera.clone().unwrap_or_default();
        let query = self.search_query.clone();
        self.date_from_input
            .update(cx, |input, cx| input.set_text(date_from, cx));
        self.date_to_input
            .update(cx, |input, cx| input.set_text(date_to, cx));
        self.camera_input
            .update(cx, |input, cx| input.set_text(camera, cx));
        self.search_input
            .update(cx, |input, cx| input.set_text(query, cx));
    }

    fn clear_filter(&mut self, id: &str, cx: &mut Context<Self>) {
        if id == "all" {
            self.search_query.clear();
            self.favorites_only = false;
            self.videos_only = false;
            self.search_filters = SearchFilterState::default();
            self.editing_smart_album = None;
        } else {
            match id {
                "query" => {
                    self.search_query.clear();
                    self.search_input
                        .update(cx, |input, cx| input.set_text(String::new(), cx));
                }
                "favorites" => self.favorites_only = false,
                "videos" => self.videos_only = false,
                other => self.search_filters.clear_chip(other),
            }
        }
        self.sync_filter_inputs(cx);
        self.reload_library_photos(cx);
        cx.notify();
    }

    fn filter_chips(&self, cx: &App) -> Vec<(String, SharedString)> {
        let mut chips = Vec::new();
        if !self.search_query.is_empty() {
            chips.push((
                "query".to_string(),
                i18n::text(
                    cx,
                    "search.results_for",
                    &[("query", clip(&self.search_query, 28).as_str())],
                ),
            ));
        }
        if self.favorites_only {
            chips.push((
                "favorites".to_string(),
                i18n::text(cx, "search.magic.favorites", &[]),
            ));
        }
        if self.videos_only {
            chips.push((
                "videos".to_string(),
                i18n::text(cx, "search.magic.videos", &[]),
            ));
        }
        if !self.search_filters.person_ids.is_empty() {
            let label = i18n::text(cx, "search.people", &[]);
            chips.push((
                "people".to_string(),
                format!("{} ({})", label, self.search_filters.person_ids.len()).into(),
            ));
        }
        if self.search_filters.person_alone {
            chips.push((
                "person_alone".to_string(),
                i18n::text(cx, "search.person_alone", &[]),
            ));
        }
        if let Some(value) = &self.search_filters.location {
            chips.push(("location".to_string(), value.clone().into()));
        }
        if let Some(value) = &self.search_filters.tag {
            chips.push(("tag".to_string(), value.clone().into()));
        }
        if self.search_filters.date_from.is_some() || self.search_filters.date_to.is_some() {
            let from = self.search_filters.date_from.as_deref().unwrap_or("…");
            let to = self.search_filters.date_to.as_deref().unwrap_or("…");
            chips.push(("date_range".to_string(), format!("{from} – {to}").into()));
        }
        if let Some(value) = &self.search_filters.camera {
            chips.push(("camera".to_string(), value.clone().into()));
        }
        if let Some(value) = self.search_filters.aesthetics_min {
            chips.push((
                "quality".to_string(),
                format!(
                    "{} {}",
                    i18n::text(cx, "search.advanced.quality", &[]),
                    value
                )
                .into(),
            ));
        }
        if self.search_filters.has_faces {
            chips.push((
                "faces".to_string(),
                i18n::text(cx, "search.magic.faces", &[]),
            ));
        }
        if self.search_filters.papers {
            chips.push((
                "papers".to_string(),
                i18n::text(cx, "search.magic.papers", &[]),
            ));
        }
        if self.search_filters.nsfw_only {
            chips.push(("nsfw".to_string(), i18n::text(cx, "search.magic.nsfw", &[])));
        }
        if self.search_filters.storage != SearchStorageFilter::Any {
            let key = match self.search_filters.storage {
                SearchStorageFilter::Stored => "search.magic.stored",
                SearchStorageFilter::NotStored => "search.magic.not_stored",
                SearchStorageFilter::Any => "filters.all",
            };
            chips.push(("storage".to_string(), i18n::text(cx, key, &[])));
        }
        if self.search_filters.sort != SearchSort::Newest {
            let label = i18n::text(cx, self.search_filters.sort.label_key(), &[]);
            chips.push(("sort".to_string(), label));
        }
        chips
    }

    /// Returns one absolute photo from the active grid, loading a small window
    /// from SQLite when the virtual list has not reached it yet.
    fn photo_at(&mut self, index: usize) -> Option<PhotoEntry> {
        if let Some(drill_down) = &self.drill_down {
            return drill_down.photos.get(index).cloned();
        }
        if index >= self.data.total_photos {
            return None;
        }
        if !self.library_window.contains(index) {
            self.ensure_library_window(index, index + 1);
        }
        self.library_window.get(index).cloned()
    }

    /// Opens a media file from "Open with…" or a second app launch.
    fn open_media_file(&mut self, path: PathBuf) {
        let Some(entry) = photo_entry_from_path(&path) else {
            return;
        };
        self.section = Section::Library;
        self.drill_down = None;
        self.selected_photo = None;
        self.viewer_override = Some(entry);
    }

    fn viewer_for(
        &mut self,
        idx: usize,
        entry: PhotoEntry,
        total: usize,
        cx: &Context<Self>,
    ) -> MediaViewer {
        let metadata = self.viewer_metadata_for(&entry.photo, cx);
        let weak_close = cx.entity().downgrade();
        let weak_fav = cx.entity().downgrade();
        let weak_album = cx.entity().downgrade();
        let weak_similar = cx.entity().downgrade();
        let photo_id = entry.photo.id.clone();
        let album_photo_id = photo_id.clone();
        let detail = format!(
            "{}  •  {} of {}",
            display_date(&entry.photo.created),
            idx + 1,
            total
        );

        let mut modal = MediaViewer::new(
            ("media-viewer", idx),
            display_name(&entry.photo),
            move |_, cx| {
                if let Some(entity) = weak_close.upgrade() {
                    entity.update(cx, |state, cx| {
                        state.selected_photo = None;
                        state.viewer_override = None;
                        cx.notify();
                    });
                }
            },
        )
        .detail(detail)
        .favorite(entry.photo.favorite)
        .metadata(metadata)
        .on_toggle_favorite(move |_, cx| {
            if let Some(entity) = weak_fav.upgrade() {
                let id = photo_id.clone();
                entity.update(cx, |state, cx| {
                    state.toggle_photo_favorite(&id, cx);
                    cx.notify();
                });
            }
        })
        .on_add_to_album(move |window, cx| {
            if let Some(entity) = weak_album.upgrade() {
                let photo_id = album_photo_id.clone();
                entity.update(cx, |state, cx| {
                    let field = cx.new(|cx| {
                        TextInput::new(window, cx).placeholder(i18n::text(
                            cx,
                            "albums.new_album_placeholder",
                            &[],
                        ))
                    });
                    state.album_error = None;
                    state.album_notice = None;
                    state.album_dialog = Some(AlbumDialog::AddTo { photo_id, field });
                    cx.notify();
                });
            }
        })
        .on_open_similar(move |id, _, cx| {
            if let Some(entity) = weak_similar.upgrade() {
                let id = id.to_string();
                entity.update(cx, |state, cx| {
                    let services = Services::with_config_dir(default_config_dir());
                    if let Some(photo) = services.library().photo(&id).unwrap_or(None) {
                        let thumbnail = resolve_image_source(
                            Some(photo.encoded.as_str()),
                            Some(photo.location.as_str()),
                        );
                        state.viewer_override = Some(PhotoEntry { photo, thumbnail });
                        cx.notify();
                    }
                });
            }
        });

        if idx > 0 {
            let weak_prev = cx.entity().downgrade();
            modal = modal.on_prev(move |_, cx| {
                if let Some(entity) = weak_prev.upgrade() {
                    entity.update(cx, |state, cx| {
                        state.selected_photo = Some(idx - 1);
                        cx.notify();
                    });
                }
            });
        }

        if idx + 1 < total {
            let weak_next = cx.entity().downgrade();
            modal = modal.on_next(move |_, cx| {
                if let Some(entity) = weak_next.upgrade() {
                    entity.update(cx, |state, cx| {
                        state.selected_photo = Some(idx + 1);
                        cx.notify();
                    });
                }
            });
        }

        if !entry.photo.view_only
            && !entry.photo.location.is_empty()
            && Path::new(&entry.photo.location).exists()
        {
            let location = PathBuf::from(&entry.photo.location);
            modal = modal.source(location.clone());
            let weak_explorer = cx.entity().downgrade();
            modal = modal.on_show_in_explorer(move |_, cx| {
                if let Some(entity) = weak_explorer.upgrade() {
                    entity.update(cx, |_, cx| reveal_in_file_manager(&location, cx));
                }
            });
            if !is_video_path(&entry.photo.location) {
                let wallpaper_location = PathBuf::from(&entry.photo.location);
                modal = modal.on_set_wallpaper(move |_, cx| {
                    set_wallpaper_for(&wallpaper_location, cx);
                });
            }
        }
        if let Some(thumb) = &entry.thumbnail {
            modal = modal.fallback(thumb.clone());
        }
        modal
    }

    /// Keeps a valid route selected as background loads replace map data.
    fn sync_map_route_selection(&mut self) {
        self.map_route_index = match self.map_route_index {
            Some(index) if index < self.data.map_routes.len() => Some(index),
            _ => self.data.map_routes.len().checked_sub(1),
        };
    }

    /// Steps through trips in chronological order, wrapping at either end.
    fn cycle_map_route(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.map_route_index =
            cycle_map_route_index(self.map_route_index, self.data.map_routes.len(), delta);
        // Stepping through trips is an intent to inspect one, so follow it
        // with the camera instead of leaving a tiny line on a world map.
        self.map_frame_mode = MapFrameMode::Trip;
        self.map_frame_nonce = self.map_frame_nonce.wrapping_add(1);
        cx.notify();
    }

    /// Frames the whole geotagged library again.
    fn reset_map_view(&mut self, cx: &mut Context<Self>) {
        self.map_frame_mode = MapFrameMode::AllPhotos;
        self.map_frame_nonce = self.map_frame_nonce.wrapping_add(1);
        cx.notify();
    }

    /// Zooms in on the trip currently selected in the timeline.
    fn zoom_map_to_route(&mut self, cx: &mut Context<Self>) {
        self.map_frame_mode = MapFrameMode::Trip;
        self.map_frame_nonce = self.map_frame_nonce.wrapping_add(1);
        cx.notify();
    }

    /// Routes are useful for some libraries and pure noise in others. Keep the
    /// choice local so the map can be enjoyed as a plain place browser.
    fn toggle_map_routes(&mut self, cx: &mut Context<Self>) {
        self.data.map_routes_visible = !self.data.map_routes_visible;
        self.map_frame_mode = if self.data.map_routes_visible {
            MapFrameMode::Trip
        } else {
            MapFrameMode::AllPhotos
        };
        self.map_frame_nonce = self.map_frame_nonce.wrapping_add(1);
        persist_setting(
            "map_routes_visible",
            if self.data.map_routes_visible {
                "true"
            } else {
                "false"
            },
        );
        cx.notify();
    }

    /// Opens a map marker's photos in the same local drill-down grid used by
    /// People and Collections. Only SQLite is involved; no map tile request.
    fn open_map_cluster(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(cluster) = self
            .data
            .map_clusters
            .iter()
            .find(|cluster| cluster.key == key)
            .cloned()
        else {
            return;
        };
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let services = Services::with_config_dir(dir);
        let photos = services
            .library()
            .by_ids(&cluster.photo_ids)
            .unwrap_or_default()
            .into_iter()
            .map(|photo| {
                let thumbnail = resolve_thumbnail(&photo);
                PhotoEntry { photo, thumbnail }
            })
            .collect::<Vec<_>>();
        let title = if cluster.label.is_empty() {
            i18n::text(cx, "dock.map", &[]).to_string()
        } else {
            cluster.label
        };
        let subtitle = i18n::text(
            cx,
            "media.items_count",
            &[("count", &cluster.count.to_string())],
        )
        .to_string();
        self.drill_down = Some(DrillDown {
            title,
            subtitle,
            loading: false,
            photos,
        });
        self.selected_photo = None;
        self.viewer_override = None;
        cx.notify();
    }

    /// Metadata for the open viewer, cached per photo id so repaints do not
    /// reopen SQLite. Faces and OCR live in linked tables, not on the photo row.
    fn viewer_metadata_for(&mut self, photo: &Photo, cx: &App) -> ViewerMetadata {
        if self
            .viewer_metadata
            .as_ref()
            .is_some_and(|(id, _)| id == &photo.id)
        {
            return self.viewer_metadata.as_ref().unwrap().1.clone();
        }

        let services = Services::with_config_dir(default_config_dir());
        let library = services.library();
        let is_video = is_video_path(&photo.location);
        let recognized_text = if is_video {
            String::new()
        } else {
            library.ocr(&photo.id).unwrap_or_default()
        };
        let transcript = photo
            .properties
            .get("transcript")
            .filter(|text| !text.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| library.transcript(&photo.id).unwrap_or_default());

        let unnamed = i18n::text(cx, "media_viewer.unnamed", &[]).to_string();
        let mut seen = HashSet::new();
        let people = services
            .people()
            .faces_for_photo(&photo.id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|face| {
                let key = face
                    .person_id
                    .clone()
                    .unwrap_or_else(|| face.face_id.clone());
                if !seen.insert(key) {
                    return None;
                }
                let name = face
                    .person_name
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| unnamed.clone());
                Some(ViewerPerson {
                    name,
                    thumbnail: resolve_image_source(
                        Some(face.encoded.as_str()),
                        Some(face.crop_path.as_str()),
                    ),
                })
            })
            .collect();

        let mut insights = photo
            .objects
            .iter()
            .map(|(name, score)| ViewerInsight {
                name: name.clone(),
                percent: insight_percent(*score),
            })
            .collect::<Vec<_>>();
        insights.sort_by(|a, b| b.percent.cmp(&a.percent).then_with(|| a.name.cmp(&b.name)));

        let similar = library
            .similar(&photo.id, 8)
            .unwrap_or_default()
            .into_iter()
            .map(|(found, score)| ViewerSimilarPhoto {
                id: found.id.clone(),
                title: display_name(&found),
                thumbnail: resolve_image_source(
                    Some(found.encoded.as_str()),
                    Some(found.location.as_str()),
                ),
                score,
            })
            .collect();

        let metadata = ViewerMetadata {
            file_path: photo.location.clone(),
            caption: photo
                .caption
                .as_deref()
                .map(str::trim)
                .filter(|caption| !caption.is_empty())
                .map(str::to_string),
            aesthetics_score: photo.aesthetics_score.filter(|score| score.is_finite()),
            recognized_text,
            transcript,
            is_video,
            camera: camera_fields(photo, cx),
            people,
            insights,
            similar,
        };
        self.viewer_metadata = Some((photo.id.clone(), metadata.clone()));
        metadata
    }

    /// Render one virtual item: a month header, day header, or photo row.
    fn library_item(
        &mut self,
        item_ix: usize,
        columns: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.library_items.get(item_ix).copied() else {
            return div().h(PHOTO_ROW_HEIGHT).into_any_element();
        };
        match item.kind {
            LibraryItemKind::Month => return self.library_month_header(item, cx),
            LibraryItemKind::Day => return self.library_day_header(item, cx),
            LibraryItemKind::Photos => {}
        }

        let (first, last) = row_bounds(item.row, columns, item.group_count);
        let first = item.group_start + first;
        let last = item.group_start + last;
        self.ensure_library_window(first, last);

        let mut row_view = div().flex().items_start().gap_4().h(PHOTO_ROW_HEIGHT);
        for index in first..last {
            let Some(entry) = self.library_window.get(index).cloned() else {
                continue;
            };
            let weak = cx.entity().downgrade();
            row_view = row_view.child(photo_card(index, &entry, move |_, app| {
                if let Some(entity) = weak.upgrade() {
                    entity.update(app, |state, cx| {
                        state.selected_photo = Some(index);
                        cx.notify();
                    });
                }
            }));
        }
        row_view.into_any_element()
    }

    fn library_month_header(&self, item: LibraryItem, cx: &Context<Self>) -> AnyElement {
        let Some(group) = self.data.date_groups.get(item.group) else {
            return div().h(LIBRARY_MONTH_HEADER_HEIGHT).into_any_element();
        };
        let title = month_label(&group.key, cx);
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(LIBRARY_MONTH_HEADER_HEIGHT)
            .px_1()
            .child(Heading::h3(title))
            .child(self.library_count_pill(item.group_count, cx))
            .into_any_element()
    }

    fn library_day_header(&self, item: LibraryItem, cx: &Context<Self>) -> AnyElement {
        let Some(group) = self.data.date_groups.get(item.group) else {
            return div().h(LIBRARY_DAY_HEADER_HEIGHT).into_any_element();
        };
        let title = day_label(&group.key, cx);
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(LIBRARY_DAY_HEADER_HEIGHT)
            .pl_4()
            .pr_1()
            .child(Heading::h4(title))
            .child(self.library_count_pill(item.group_count, cx))
            .into_any_element()
    }

    fn library_count_pill(&self, count: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let label = i18n::text(cx, "media.items_count", &[("count", &count.to_string())]);
        div()
            .rounded_full()
            .border_1()
            .border_color(theme.colors.border)
            .px_2()
            .py_1()
            .child(Paragraph::new(label))
            .into_any_element()
    }

    fn ensure_library_window(&mut self, first: usize, last: usize) {
        let last = last.min(self.data.total_photos);
        if last <= first {
            return;
        }
        let filter = self.current_photo_filter();
        let filter_key = self.filter_signature();
        if self.library_window.matches(&filter_key)
            && first >= self.library_window.start
            && last <= self.library_window.start + self.library_window.photos.len()
        {
            return;
        }

        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let start = first.saturating_sub(PHOTO_WINDOW_SIZE / 3);
        let end = (last + PHOTO_WINDOW_SIZE * 2 / 3).min(self.data.total_photos);
        if end <= start {
            return;
        }
        let library = Services::with_config_dir(dir).library();
        let mut photos = library
            .photos(
                &self.search_query,
                start,
                end - start,
                self.favorites_only,
                self.videos_only,
                &filter,
            )
            .unwrap_or_default();
        let ids: Vec<String> = photos.iter().map(|photo| photo.id.clone()).collect();
        let encoded = library.encoded_batch(&ids).unwrap_or_default();
        for photo in &mut photos {
            if let Some(value) = encoded.get(&photo.id) {
                photo.encoded = value.clone();
            }
        }
        let photos = photos
            .into_iter()
            .map(|photo| {
                let thumbnail = resolve_thumbnail(&photo);
                PhotoEntry { photo, thumbnail }
            })
            .collect();
        self.library_window = PhotoWindow {
            filter_key,
            start,
            photos,
        };
    }

    fn reset_library_grid(&mut self) {
        self.library_window = PhotoWindow {
            filter_key: self.filter_signature(),
            ..Default::default()
        };
        self.rebuild_library_items(self.library_columns);
        self.library_list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: Pixels::ZERO,
        });
        self.selected_photo = None;
        self.viewer_override = None;
    }

    /// Flatten day buckets into month/day virtual list items. The bucket counts
    /// come from SQLite, so this stays small even for a 100k-photo library.
    fn rebuild_library_items(&mut self, columns: usize) {
        let columns = columns.max(1);
        self.library_items = library_items_for_groups(&self.data.date_groups, columns);
        self.library_columns = columns;
        self.library_list.reset(self.library_items.len());
    }

    fn reload_library_photos(&mut self, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            self.data.total_photos = 0;
            self.data.date_groups.clear();
            self.data.stories.clear();
        } else {
            // The typed runtime service opens the library fallibly, so a
            // corrupt database leaves an empty grid instead of panicking the
            // UI thread.
            let filter = self.current_photo_filter();
            match Services::with_config_dir(default_config_dir())
                .library()
                .browse(
                    &self.search_query,
                    self.favorites_only,
                    self.videos_only,
                    &filter,
                ) {
                Ok(browse) => {
                    self.data.total_photos = browse.total;
                    self.data.date_groups = browse.groups;
                }
                Err(error) => {
                    eprintln!("failed to load library metadata: {error}");
                    self.data.total_photos = 0;
                    self.data.date_groups.clear();
                }
            }
        }
        self.reload_stories(cx);
        self.reset_library_grid();
    }

    /// Semantic stories are derived from the query on a background thread so
    /// typing stays responsive even on a large library. A generation counter
    /// drops results from queries the user has already replaced.
    fn reload_stories(&mut self, cx: &mut Context<Self>) {
        let generation = self.story_generation.wrapping_add(1);
        self.story_generation = generation;
        let query = self.search_query.trim().to_string();
        if query.chars().count() < 3 {
            self.data.stories.clear();
            cx.notify();
            return;
        }

        let task = cx.background_executor().spawn(async move {
            let dir = default_config_dir();
            if !dir.join("siegu.db").exists() {
                return Vec::new();
            }
            let services = Services::with_config_dir(dir);
            let Ok(cards) = services.library().stories(&query, 12) else {
                return Vec::new();
            };
            cards
                .into_iter()
                .map(|card| {
                    let thumbnail = card
                        .cover_photo_id
                        .as_deref()
                        .and_then(|id| services.library().photo(id).ok().flatten())
                        .and_then(|photo| resolve_stored_thumbnail(&photo));
                    (card, thumbnail)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |weak, cx| {
            let stories = task.await;
            let _ = cx.update(|cx| {
                if let Some(entity) = weak.upgrade() {
                    entity.update(cx, |state, cx| {
                        if state.story_generation != generation {
                            return;
                        }
                        state.data.stories = stories
                            .into_iter()
                            .map(|(card, thumbnail)| StoryCardEntry {
                                card,
                                thumbnail: thumbnail.map(StoredImage::into_source),
                            })
                            .collect();
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    fn refresh_data(&mut self) {
        self.data = load_library();
        self.sync_map_route_selection();
        self.library_window = PhotoWindow {
            filter_key: self.filter_signature(),
            ..Default::default()
        };
        self.rebuild_library_items(self.library_columns);
        self.library_list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: Pixels::ZERO,
        });
        self.selected_photo = None;
    }

    fn add_folders(
        &mut self,
        paths: Vec<PathBuf>,
        complete_onboarding: bool,
        cx: &mut Context<Self>,
    ) {
        let directories = Services::with_config_dir(default_config_dir()).directories();
        let mut added = Vec::new();
        for path in paths {
            let canonical = canonical_folder(&path);
            if !directories.list().unwrap_or_default().contains(&canonical) {
                let _ = directories.add(&canonical);
                added.push(canonical);
            }
        }
        self.folders = directories.list().unwrap_or_default();
        if complete_onboarding {
            let _ = directories.mark_onboarding_complete();
            self.onboarding = false;
            self.start_scan(cx);
        } else if !added.is_empty() {
            self.scan_status = ScanStatus {
                phase: ScanPhase::Complete,
                message: i18n::text(
                    cx,
                    if added.len() == 1 {
                        "gpu.folders_added_one"
                    } else {
                        "gpu.folders_added_many"
                    },
                    &[("count", &added.len().to_string())],
                )
                .to_string(),
                current: 0,
                total: 0,
                files_found: 0,
            };
            cx.notify();
        }
    }

    fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.scan_running {
            return;
        }
        if let Some(reason) = memory_pressure::headroom_block_reason() {
            self.scan_status = ScanStatus {
                phase: ScanPhase::Blocked,
                message: reason,
                current: 0,
                total: 0,
                files_found: 0,
            };
            cx.notify();
            return;
        }

        let config_dir = default_config_dir();
        let folders = Services::with_config_dir(config_dir.clone())
            .directories()
            .list()
            .unwrap_or_default();
        if folders.is_empty() {
            self.scan_status = ScanStatus {
                phase: ScanPhase::Failed,
                message: i18n::text(cx, "gpu.scan_no_folders", &[]).to_string(),
                current: 0,
                total: 0,
                files_found: 0,
            };
            cx.notify();
            return;
        }

        let (tx, mut rx) = mpsc::unbounded_channel();
        let abort = Arc::new(AtomicBool::new(false));
        self.scan_running = true;
        self.scan_abort = Some(abort.clone());
        self.scan_status = ScanStatus {
            phase: ScanPhase::Discovering,
            message: i18n::text(
                cx,
                if folders.len() == 1 {
                    "gpu.scanning_folders_one"
                } else {
                    "gpu.scanning_folders_many"
                },
                &[("count", &folders.len().to_string())],
            )
            .to_string(),
            current: 0,
            total: folders.len(),
            files_found: 0,
        };

        let worker_abort = abort.clone();
        let _ = std::thread::Builder::new()
            .name("siegu-scan".to_string())
            .spawn(move || run_scan(config_dir, folders, tx, worker_abort));

        cx.spawn(move |this: WeakEntity<Siegu>, cx: &mut AsyncApp| {
            let cx = cx.clone();
            async move {
                while let Some(message) = rx.recv().await {
                    let alive = cx.update(|app| match this.upgrade() {
                        Some(entity) => {
                            entity.update(app, |state, cx| {
                                state.apply_scan_message(message, cx);
                            });
                            true
                        }
                        None => false,
                    });
                    if !alive {
                        break;
                    }
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(abort) = &self.scan_abort {
            abort.store(true, Ordering::SeqCst);
        }
        self.scan_running = false;
        self.scan_abort = None;
        self.scan_status = ScanStatus {
            phase: ScanPhase::Cancelled,
            message: i18n::text(cx, "gpu.scan_stopping", &[]).to_string(),
            current: self.scan_status.current,
            total: self.scan_status.total,
            files_found: self.scan_status.files_found,
        };
        cx.notify();
    }

    fn apply_scan_message(&mut self, message: ScanMessage, cx: &mut Context<Self>) {
        let finished = matches!(
            message,
            ScanMessage::Complete { .. } | ScanMessage::Cancelled | ScanMessage::Failed(_)
        );
        match message {
            ScanMessage::Discovering {
                current,
                total,
                directory,
                files_found,
            } => {
                self.scan_status = ScanStatus {
                    phase: ScanPhase::Discovering,
                    message: i18n::text(
                        cx,
                        "gpu.scanning_folder",
                        &[("folder", &folder_name(&directory))],
                    )
                    .to_string(),
                    current,
                    total,
                    files_found,
                };
            }
            ScanMessage::Complete { files_found } => {
                let message = i18n::text(
                    cx,
                    if files_found == 1 {
                        "gpu.scan_complete_one"
                    } else {
                        "gpu.scan_complete_many"
                    },
                    &[("count", &files_found.to_string())],
                )
                .to_string();
                // The in-app banner is enough for a user-started scan. The
                // Vue client likewise shows completion inline instead of
                // firing an OS notification, so don't duplicate it here.
                self.scan_status = ScanStatus {
                    phase: ScanPhase::Complete,
                    message,
                    current: self.scan_status.total,
                    total: self.scan_status.total,
                    files_found,
                };
            }
            ScanMessage::Cancelled => {
                self.scan_status = ScanStatus {
                    phase: ScanPhase::Cancelled,
                    message: i18n::text(cx, "gpu.scan_stopped", &[]).to_string(),
                    current: self.scan_status.current,
                    total: self.scan_status.total,
                    files_found: self.scan_status.files_found,
                };
            }
            ScanMessage::Failed(message) => {
                let title = i18n::text(cx, "gpu.scan_failed_notification", &[]);
                notify_scan(&title, &message, cx);
                self.scan_status = ScanStatus {
                    phase: ScanPhase::Failed,
                    message,
                    current: 0,
                    total: 0,
                    files_found: 0,
                };
            }
        }
        if finished {
            self.scan_running = false;
            self.scan_abort = None;
            self.refresh_data();
        }
        cx.notify();
    }

    fn clear_scan_status(&mut self, cx: &mut Context<Self>) {
        self.scan_status = ScanStatus::default();
        cx.notify();
    }

    /// Kicks off duplicate detection the first time Space saver is opened, or
    /// when the user asks for a rescan after removing duplicates.
    fn ensure_duplicates(&mut self, cx: &mut Context<Self>) {
        if self.duplicates.is_none() && !self.duplicate_status.running {
            self.start_duplicates_scan(cx);
        }
    }

    fn start_duplicates_scan(&mut self, cx: &mut Context<Self>) {
        if self.duplicate_status.running {
            return;
        }
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let (tx, mut rx) = mpsc::unbounded_channel();
        self.duplicate_status = DuplicateStatus {
            running: true,
            ..Default::default()
        };
        // A fresh scan produces fresh group keys, so discard stale picks.
        self.duplicate_keep.clear();
        let failed_message = i18n::text(cx, "gpu.duplicates_failed", &[]).to_string();
        let _ = std::thread::Builder::new()
            .name("siegu-duplicates".to_string())
            .spawn(move || run_duplicate_scan(dir, tx, failed_message));

        cx.spawn(move |this: WeakEntity<Siegu>, cx: &mut AsyncApp| {
            let cx = cx.clone();
            async move {
                while let Some(message) = rx.recv().await {
                    let alive = cx.update(|app| match this.upgrade() {
                        Some(entity) => {
                            entity.update(app, |state, cx| {
                                state.apply_duplicate_message(message, cx);
                            });
                            true
                        }
                        None => false,
                    });
                    if !alive {
                        break;
                    }
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn apply_duplicate_message(&mut self, message: DuplicateMessage, cx: &mut Context<Self>) {
        match message {
            DuplicateMessage::Progress { done, total } => {
                self.duplicate_status.done = done;
                self.duplicate_status.total = total;
            }
            DuplicateMessage::Complete(data) => {
                self.duplicate_status = DuplicateStatus::default();
                self.duplicates = Some(data);
            }
            DuplicateMessage::Failed(message) => {
                self.duplicate_status = DuplicateStatus {
                    error: Some(message),
                    ..Default::default()
                };
            }
        }
        cx.notify();
    }

    /// Stable key for a group's transient keep selection. Member ids are sorted
    /// so a reordered hash/burst group still maps to the same user choice.
    fn duplicate_group_key(group: &DuplicateGroupView) -> String {
        let mut ids: Vec<&str> = group.members.iter().map(|m| m.id.as_str()).collect();
        ids.sort_unstable();
        ids.join("|")
    }

    /// The member the UI currently marks as Keep. Falls back to the detected
    /// best member, then to the first member, matching the Vue store.
    fn effective_duplicate_keep(&self, group: &DuplicateGroupView) -> Option<String> {
        let key = Self::duplicate_group_key(group);
        self.duplicate_keep
            .get(&key)
            .cloned()
            .or_else(|| group.best_id.clone())
            .or_else(|| group.members.first().map(|member| member.id.clone()))
    }

    fn select_duplicate_keep(
        &mut self,
        group: &DuplicateGroupView,
        id: String,
        cx: &mut Context<Self>,
    ) {
        let key = Self::duplicate_group_key(group);
        self.duplicate_keep.insert(key, id);
        cx.notify();
    }

    /// Trashes every member of one group except the one the user kept, then
    /// refreshes the library and recomputes the remaining groups in background.
    fn trash_duplicate_group(&mut self, idx: usize, keep_id: &str, cx: &mut Context<Self>) {
        let Some(group) = self
            .duplicates
            .as_ref()
            .and_then(|data| data.groups.get(idx))
            .cloned()
        else {
            return;
        };
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let ids: Vec<String> = group
            .members
            .iter()
            .filter(|member| member.id != keep_id)
            .map(|member| member.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        let trashed = Services::with_config_dir(dir)
            .duplicates()
            .trash_members(&ids)
            .unwrap_or_default();
        if trashed.is_empty() {
            return;
        }
        self.duplicate_keep
            .remove(&Self::duplicate_group_key(&group));
        self.duplicates = None;
        self.refresh_data();
        self.start_duplicates_scan(cx);
    }

    fn toggle_photo_favorite(&mut self, photo_id: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let new_fav = Services::with_config_dir(dir)
            .library()
            .toggle_favorite(photo_id)
            .unwrap_or(false);
        for entry in &mut self.library_window.photos {
            if entry.photo.id == photo_id {
                entry.photo.favorite = new_fav;
            }
        }
        if let Some(drill_down) = &mut self.drill_down {
            for entry in &mut drill_down.photos {
                if entry.photo.id == photo_id {
                    entry.photo.favorite = new_fav;
                }
            }
        }
        if self.drill_down.is_none() && self.favorites_only {
            self.reload_library_photos(cx);
        }
    }

    fn open_drill_down(
        &mut self,
        title: String,
        subtitle: String,
        query: impl FnOnce(&Services) -> RuntimeResult<Vec<Photo>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        // Paint the header, back button, and skeletons on this frame. The
        // SQLite query and thumbnail path resolution run on a background
        // thread so a large collection cannot stall the window.
        let generation = self.drill_down_generation.wrapping_add(1);
        self.drill_down_generation = generation;
        self.drill_down = Some(DrillDown {
            title,
            subtitle,
            loading: true,
            photos: Vec::new(),
        });
        self.selected_photo = None;
        self.viewer_override = None;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let dir = default_config_dir();
            if dir.join("siegu.db").exists() {
                let services = Services::with_config_dir(dir);
                query(&services)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|photo| {
                        let thumbnail = resolve_stored_thumbnail(&photo);
                        (photo, thumbnail)
                    })
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            }
        });
        cx.spawn(async move |weak, cx| {
            let photos = task.await;
            let _ = cx.update(|cx| {
                if let Some(entity) = weak.upgrade() {
                    entity.update(cx, |state, cx| {
                        if state.drill_down_generation != generation {
                            return;
                        }
                        if let Some(drill) = &mut state.drill_down {
                            drill.photos = photos
                                .into_iter()
                                .map(|(photo, thumbnail)| PhotoEntry {
                                    photo,
                                    thumbnail: thumbnail.map(StoredImage::into_source),
                                })
                                .collect();
                            drill.loading = false;
                        }
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    /// Open the trash drill-down. Like album contents, the SQLite query and
    /// thumbnail paths run off the UI thread so a full trash cannot stall paint.
    fn open_trash(&mut self, cx: &mut Context<Self>) {
        self.trash_open = true;
        self.trash_loading = true;
        self.trash_error = None;
        self.trash_photos.clear();
        self.selected_photo = None;
        self.viewer_override = None;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let dir = default_config_dir();
            if !dir.join("siegu.db").exists() {
                return Vec::new();
            }
            let services = Services::with_config_dir(dir);
            services
                .library()
                .trash_list(200)
                .unwrap_or_default()
                .into_iter()
                .map(|photo| {
                    let thumbnail = resolve_stored_thumbnail(&photo);
                    (photo, thumbnail)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |weak, cx| {
            let photos = task.await;
            let _ = cx.update(|cx| {
                if let Some(entity) = weak.upgrade() {
                    entity.update(cx, |state, cx| {
                        state.trash_photos = photos
                            .into_iter()
                            .map(|(photo, thumbnail)| PhotoEntry {
                                photo,
                                thumbnail: thumbnail.map(StoredImage::into_source),
                            })
                            .collect();
                        state.trash_loading = false;
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    fn close_trash(&mut self, cx: &mut Context<Self>) {
        self.trash_open = false;
        self.trash_loading = false;
        self.trash_photos.clear();
        self.trash_error = None;
        cx.notify();
    }

    /// Shared post-mutation work for restore / delete-forever / empty-trash.
    fn trash_changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_data();
        cx.notify();
    }

    fn restore_trash_photo(&mut self, id: &str, cx: &mut Context<Self>) {
        let services = Services::with_config_dir(default_config_dir());
        if let Err(error) = services.library().restore(id) {
            self.trash_error = Some(error.to_string());
            cx.notify();
            return;
        }
        self.trash_photos.retain(|entry| entry.photo.id != id);
        self.trash_changed(cx);
    }

    fn delete_trash_photo_forever(&mut self, id: &str, cx: &mut Context<Self>) {
        let services = Services::with_config_dir(default_config_dir());
        if let Err(error) = services.library().delete_permanently(id) {
            self.trash_error = Some(error.to_string());
            cx.notify();
            return;
        }
        self.trash_photos.retain(|entry| entry.photo.id != id);
        self.trash_changed(cx);
    }

    fn empty_trash(&mut self, cx: &mut Context<Self>) {
        let services = Services::with_config_dir(default_config_dir());
        if let Err(error) = services.library().empty_trash() {
            self.trash_error = Some(error.to_string());
            cx.notify();
            return;
        }
        self.trash_photos.clear();
        self.close_trash(cx);
        self.trash_changed(cx);
    }

    fn status_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let severity = self.scan_status.phase.banner_severity()?;
        let running = self.scan_status.phase == ScanPhase::Discovering;
        let weak = cx.entity().downgrade();
        let label = if running {
            i18n::text(cx, "common.cancel", &[]).to_string()
        } else {
            i18n::text(cx, "gpu.dismiss", &[]).to_string()
        };
        let banner = Banner::new("scan-status", severity, self.scan_status.message.clone()).action(
            label,
            move |_, cx| {
                if let Some(entity) = weak.upgrade() {
                    entity.update(cx, |state, cx| {
                        if running {
                            state.cancel_scan(cx);
                        } else {
                            state.clear_scan_status(cx);
                        }
                    });
                }
            },
        );
        let progress = running.then(|| {
            if self.scan_status.total > 0 {
                let fraction = self.scan_status.current as f32 / self.scan_status.total as f32;
                ProgressBar::new("scan-progress", fraction.clamp(0.0, 1.0))
            } else {
                ProgressBar::indeterminate("scan-progress")
            }
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(banner)
                .children(progress)
                .into_any_element(),
        )
    }

    fn onboarding_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let weak_close = cx.entity().downgrade();
        let weak_choose = cx.entity().downgrade();
        let folders = if self.folders.is_empty() {
            i18n::text(cx, "gpu.onboarding_no_folders", &[]).to_string()
        } else {
            i18n::text(
                cx,
                "gpu.onboarding_ready",
                &[("folders", &self.folders.join(", "))],
            )
            .to_string()
        };

        let title = i18n::text(cx, "gpu.onboarding_title", &[]);
        let detail = i18n::text(cx, "gpu.onboarding_detail", &[]);
        let desc = i18n::text(cx, "gpu.onboarding_desc", &[]);
        let choose_label = i18n::text(cx, "onboarding.choose_folder", &[]);
        let empty_label = i18n::text(cx, "gpu.onboarding_empty", &[]);

        Dialog::new("onboarding", title, move |_, app| {
            if let Some(entity) = weak_close.upgrade() {
                entity.update(app, |state, cx| {
                    let _ = Services::with_config_dir(default_config_dir())
                        .directories()
                        .mark_onboarding_complete();
                    state.onboarding = false;
                    cx.notify();
                });
            }
        })
        .detail(detail)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(Paragraph::new(desc))
                .child(Paragraph::new(folders)),
        )
        .action(move |_| {
            Button::new("onboarding-choose", choose_label)
                .primary()
                .icon(IconName::FolderPlus)
                .on_click(move |_, _, app| prompt_for_folders(weak_choose.clone(), app, true))
        })
        .action(|close| {
            Button::new("onboarding-skip", empty_label)
                .on_click(move |_, window, app| close(window, app))
        })
        .into_any_element()
    }

    fn body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(dd) = &self.drill_down {
            let weak = cx.entity().downgrade();
            let content = if dd.loading {
                let mut grid = PhotoGrid::new();
                for index in 0usize..12 {
                    grid = grid.child(
                        Skeleton::new(("collection-loading", index))
                            .w_full()
                            .h(px(184.0))
                            .rounded(px(12.0)),
                    );
                }
                grid.into_any_element()
            } else {
                let empty_title = i18n::text(cx, "gpu.no_photos_here", &[]);
                let empty_hint = i18n::text(cx, "gpu.no_photos_here_hint", &[]);
                self.photo_grid_view(&dd.photos, &empty_title, &empty_hint, cx)
            };
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            Button::new("drill-back", i18n::text(cx, "gpu.back", &[]))
                                .icon(IconName::ArrowLeft)
                                .on_click(move |_, _, cx| {
                                    if let Some(entity) = weak.upgrade() {
                                        entity.update(cx, |state, cx| {
                                            state.drill_down = None;
                                            state.selected_photo = None;
                                            state.viewer_override = None;
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(Heading::h2(dd.title.clone()))
                                .child(Paragraph::new(dd.subtitle.clone())),
                        ),
                )
                .child(content)
                .into_any_element();
        }

        let content: AnyElement = match self.section {
            Section::Library => self.library_view(cx),
            Section::Map => self.map_view(cx),
            Section::People => self.people_view(cx),
            Section::Collections => self.collections_view(cx),
            Section::Devices => self.devices_view(cx),
            Section::Duplicates => self.duplicates_view(cx),
            Section::Settings => self.settings_view(cx),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_4()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Heading::h2(self.section_title(cx)))
                    .child(Paragraph::new(self.section.subtitle(cx))),
            )
            .child(content)
            .into_any_element()
    }

    fn photo_grid_view(
        &self,
        photos: &[PhotoEntry],
        empty_title: &str,
        empty_hint: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if photos.is_empty() {
            return empty_state(empty_title, empty_hint);
        }
        let mut grid = PhotoGrid::new();
        for (idx, entry) in photos.iter().enumerate() {
            let weak = cx.entity().downgrade();
            grid = grid.child(photo_card(idx, entry, move |_, cx| {
                if let Some(entity) = weak.upgrade() {
                    entity.update(cx, |state, cx| {
                        state.selected_photo = Some(idx);
                        cx.notify();
                    });
                }
            }));
        }
        grid.into_any_element()
    }

    /// Local advanced filters. Every control writes straight into
    /// `SearchFilterState` and reloads the SQLite-backed library; facets are
    /// read from the local indexes when the library loads.
    fn advanced_filters_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let weak = cx.entity().downgrade();

        let people_choices: Vec<Choice> = self
            .data
            .facets
            .people
            .iter()
            .map(|(id, name)| {
                let label = if name.is_empty() {
                    i18n::text(cx, "search.unnamed_faces", &[])
                } else {
                    name.clone().into()
                };
                Choice::new(id.clone(), label)
            })
            .collect();
        let people_field: AnyElement = if people_choices.is_empty() {
            Paragraph::new(i18n::text(cx, "people.no_faces", &[])).into_any_element()
        } else {
            let weak_people = weak.clone();
            MultiSelect::new("filter-people", people_choices)
                .label(i18n::text(cx, "search.people", &[]))
                .placeholder(i18n::text(cx, "filters.all", &[]))
                .selected(self.search_filters.person_ids.clone())
                .on_change(move |values, _, app| {
                    if let Some(entity) = weak_people.upgrade() {
                        entity.update(app, |state, cx| {
                            state.search_filters.person_ids =
                                values.iter().map(|value| value.to_string()).collect();
                            state.reload_library_photos(cx);
                            cx.notify();
                        });
                    }
                })
                .into_any_element()
        };

        let any_label = i18n::text(cx, "filters.all", &[]);
        let location_choices = facet_select_choices(&self.data.facets.locations, any_label.clone());
        let tag_choices = facet_select_choices(&self.data.facets.tags, any_label.clone());
        let camera_choices = facet_select_choices(&self.data.facets.cameras, any_label.clone());
        let quality_choices = [
            Choice::new("", any_label.clone()),
            Choice::new("0.5", "0.5+"),
            Choice::new("0.7", "0.7+"),
            Choice::new("0.85", "0.85+"),
        ];
        let sort_choices = SearchSort::values()
            .map(|sort| Choice::new(sort.as_setting(), i18n::text(cx, sort.label_key(), &[])));
        let date_range_field = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Paragraph::new(i18n::text(cx, "filters.date_range", &[])))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(self.date_from_input.clone())
                    .child(self.date_to_input.clone()),
            );

        let weak_location = weak.clone();
        let weak_tag = weak.clone();
        let weak_camera = weak.clone();
        let weak_quality = weak.clone();
        let weak_person_match = weak.clone();
        let weak_alone = weak.clone();
        let weak_faces = weak.clone();
        let weak_papers = weak.clone();
        let weak_nsfw = weak.clone();
        let weak_storage = weak.clone();
        let weak_sort = weak.clone();
        let weak_clear_all = weak.clone();

        let chips = self.filter_chips(cx);
        let chip_buttons = chips
            .into_iter()
            .enumerate()
            .map(|(index, (id, label))| {
                let weak_chip = weak.clone();
                Button::new(("clear-filter", index), label)
                    .icon(IconName::X)
                    .variant(ButtonVariant::Subtle)
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_chip.upgrade() {
                            let id = id.clone();
                            entity.update(app, |state, cx| state.clear_filter(&id, cx));
                        }
                    })
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .rounded(px(12.0))
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.surface)
            .child(Heading::h4(i18n::text(cx, "search.advanced.title", &[])))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(people_field)
                    .child(
                        Select::new(
                            "filter-person-match",
                            [
                                Choice::new("and", i18n::text(cx, "search.person_match_and", &[])),
                                Choice::new("or", i18n::text(cx, "search.person_match_or", &[])),
                            ],
                        )
                        .label(i18n::text(cx, "search.people", &[]))
                        .selected(match self.search_filters.person_match {
                            PersonMatch::And => "and",
                            PersonMatch::Or => "or",
                        })
                        .on_change(move |value, _, app| {
                            if let Some(entity) = weak_person_match.upgrade() {
                                let match_mode = if value.as_ref() == "or" {
                                    PersonMatch::Or
                                } else {
                                    PersonMatch::And
                                };
                                entity.update(app, |state, cx| {
                                    state.search_filters.person_match = match_mode;
                                    state.reload_library_photos(cx);
                                    cx.notify();
                                });
                            }
                        }),
                    )
                    .child(
                        Switch::new("filter-person-alone", self.search_filters.person_alone)
                            .label(i18n::text(cx, "search.person_alone", &[]))
                            .on_change(move |on, _, app| {
                                if let Some(entity) = weak_alone.upgrade() {
                                    entity.update(app, |state, cx| {
                                        state.search_filters.person_alone = on;
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        Select::new("filter-location", location_choices)
                            .label(i18n::text(cx, "search.locations", &[]))
                            .selected(self.search_filters.location.clone().unwrap_or_default())
                            .on_change(move |value, _, app| {
                                if let Some(entity) = weak_location.upgrade() {
                                    let value = value.to_string();
                                    entity.update(app, |state, cx| {
                                        state.search_filters.location =
                                            (!value.is_empty()).then_some(value);
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        Select::new("filter-tag", tag_choices)
                            .label(i18n::text(cx, "search.tags", &[]))
                            .selected(self.search_filters.tag.clone().unwrap_or_default())
                            .on_change(move |value, _, app| {
                                if let Some(entity) = weak_tag.upgrade() {
                                    let value = value.to_string();
                                    entity.update(app, |state, cx| {
                                        state.search_filters.tag =
                                            (!value.is_empty()).then_some(value);
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        Select::new("filter-camera", camera_choices)
                            .label(i18n::text(cx, "search.cameras", &[]))
                            .selected(self.search_filters.camera.clone().unwrap_or_default())
                            .on_change(move |value, _, app| {
                                if let Some(entity) = weak_camera.upgrade() {
                                    let value = value.to_string();
                                    entity.update(app, |state, cx| {
                                        state.search_filters.camera =
                                            (!value.is_empty()).then_some(value);
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(date_range_field)
                    .child(
                        Select::new("filter-quality", quality_choices)
                            .label(i18n::text(cx, "search.advanced.quality", &[]))
                            .selected(
                                self.search_filters
                                    .aesthetics_min
                                    .map(|value| value.to_string())
                                    .unwrap_or_default(),
                            )
                            .on_change(move |value, _, app| {
                                if let Some(entity) = weak_quality.upgrade() {
                                    let value = value.parse::<f64>().ok();
                                    entity.update(app, |state, cx| {
                                        state.search_filters.aesthetics_min = value;
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        Switch::new("filter-faces", self.search_filters.has_faces)
                            .label(i18n::text(cx, "search.magic.faces", &[]))
                            .on_change(move |on, _, app| {
                                if let Some(entity) = weak_faces.upgrade() {
                                    entity.update(app, |state, cx| {
                                        state.search_filters.has_faces = on;
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        Switch::new("filter-papers", self.search_filters.papers)
                            .label(i18n::text(cx, "search.magic.papers", &[]))
                            .on_change(move |on, _, app| {
                                if let Some(entity) = weak_papers.upgrade() {
                                    entity.update(app, |state, cx| {
                                        state.search_filters.papers = on;
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        Switch::new("filter-nsfw", self.search_filters.nsfw_only)
                            .label(i18n::text(cx, "search.magic.nsfw", &[]))
                            .on_change(move |on, _, app| {
                                if let Some(entity) = weak_nsfw.upgrade() {
                                    entity.update(app, |state, cx| {
                                        state.search_filters.nsfw_only = on;
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        Select::new(
                            "filter-storage",
                            [
                                Choice::new("any", i18n::text(cx, "filters.all", &[])),
                                Choice::new("stored", i18n::text(cx, "search.magic.stored", &[])),
                                Choice::new(
                                    "not_stored",
                                    i18n::text(cx, "search.magic.not_stored", &[]),
                                ),
                            ],
                        )
                        .label(i18n::text(cx, "search.magic.storage", &[]))
                        .selected(self.search_filters.storage.as_setting())
                        .on_change(move |value, _, app| {
                            if let Some(entity) = weak_storage.upgrade() {
                                let storage = SearchStorageFilter::from_setting(value.as_ref());
                                entity.update(app, |state, cx| {
                                    state.search_filters.storage = storage;
                                    state.reload_library_photos(cx);
                                    cx.notify();
                                });
                            }
                        }),
                    )
                    .child(
                        Select::new("filter-sort", sort_choices)
                            .label(i18n::text(cx, "search.sort_label", &[]))
                            .selected(self.search_filters.sort.as_setting())
                            .on_change(move |value, _, app| {
                                if let Some(entity) = weak_sort.upgrade() {
                                    let sort = SearchSort::from_setting(value.as_ref());
                                    entity.update(app, |state, cx| {
                                        state.search_filters.sort = sort;
                                        state.reload_library_photos(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(chip_buttons)
                    .child(
                        Button::new("filter-clear-all", i18n::text(cx, "search.clear_all", &[]))
                            .icon(IconName::X)
                            .variant(ButtonVariant::Ghost)
                            .on_click(move |_, _, app| {
                                if let Some(entity) = weak_clear_all.upgrade() {
                                    entity.update(app, |state, cx| state.clear_filter("all", cx));
                                }
                            }),
                    ),
            )
            .into_any_element()
    }

    /// Story cards for the current semantic search: each card is one event
    /// found by combining place, date, people and quality in `siegu-core`.
    fn story_cards_rail(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.search_query.trim().is_empty() || self.data.stories.is_empty() {
            return None;
        }
        let mut grid = PhotoGrid::new().gap(px(8.0));
        for (index, entry) in self.data.stories.iter().enumerate() {
            let weak = cx.entity().downgrade();
            let title = entry.card.title.clone();
            let subtitle = format!(
                "{} · {}",
                entry.card.date_range,
                album_item_count_label(entry.card.count as i64, cx)
            );
            let ids = entry.card.photo_ids.clone();
            let mut card = CollectionCard::new(("story", index), title.clone())
                .detail(subtitle.clone())
                .badge(i18n::text(cx, "search.story_badge", &[]), Tone::Accent)
                .on_open(move |_, cx| {
                    if let Some(entity) = weak.upgrade() {
                        let ids = ids.clone();
                        let title = title.clone();
                        let subtitle = subtitle.clone();
                        entity.update(cx, |state, cx| {
                            state.open_drill_down(
                                title,
                                subtitle,
                                move |services| services.library().by_ids(&ids),
                                cx,
                            );
                        });
                    }
                });
            if let Some(thumbnail) = entry.thumbnail.clone() {
                card = card.source(thumbnail);
            }
            grid = grid.child(card);
        }

        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .mb_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(i18n::text(
                    cx,
                    "search.stories_title",
                    &[],
                )))
                .child(grid)
                .into_any_element(),
        )
    }

    /// Discovery rail for the highest-value videos in the local library.
    /// Clicking a card opens the original in the system player: the static
    /// viewer can show its metadata, but it cannot play video.
    fn videos_worth_watching_rail(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.data.videos_worth_watching.is_empty() {
            return None;
        }
        let mut rail = div().flex().flex_wrap().gap_3().pb_1();
        for (index, video) in self.data.videos_worth_watching.iter().enumerate() {
            let location = video.location.clone();
            let mut card = PhotoCard::new(("video-worth", index), video.title.clone())
                .image_only()
                .on_click(move |_, cx| {
                    open_video_external(&PathBuf::from(&location), cx);
                });
            if let Some(thumbnail) = &video.thumbnail {
                card = card.source(thumbnail.clone());
            }
            rail = rail.child(
                div().relative().child(card).child(
                    div()
                        .absolute()
                        .left_2()
                        .top_2()
                        .rounded(px(6.0))
                        .bg(black().alpha(0.65))
                        .px_1p5()
                        .py_0p5()
                        .child(Icon::new(IconName::Play).size(IconSize::Xs)),
                ),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Paragraph::new(i18n::text(
                    cx,
                    "search.videos_worth_watching",
                    &[],
                )))
                .child(rail)
                .into_any_element(),
        )
    }

    fn library_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let weak_fav = cx.entity().downgrade();
        let weak_vid = cx.entity().downgrade();
        let weak_add = cx.entity().downgrade();
        let weak_scan = cx.entity().downgrade();
        let weak_filters = cx.entity().downgrade();
        let weak_save_album = cx.entity().downgrade();

        let has_filters = !self.search_query.is_empty()
            || self.favorites_only
            || self.videos_only
            || self.search_filters.is_active();
        let (empty_title, empty_hint): (SharedString, SharedString) = if has_filters {
            (
                i18n::text(cx, "media.no_results", &[]),
                i18n::text(cx, "search.clear_all", &[]),
            )
        } else {
            (
                i18n::text(cx, "media.your_library_empty", &[]),
                i18n::text(cx, "media.add_folder_hint", &[]),
            )
        };

        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                div().flex_1().min_w(px(220.0)).max_w(px(420.0)).child(
                    SearchInput::new("library-search", &self.search_input)
                        .history(self.recent_searches.clone()),
                ),
            )
            .child(
                Button::new(
                    "library-filters",
                    i18n::text(cx, "search.advanced.title", &[]),
                )
                .icon(IconName::Filter)
                .variant(if self.filters_open {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_filters.upgrade() {
                        entity.update(app, |state, cx| {
                            state.filters_open = !state.filters_open;
                            cx.notify();
                        });
                    }
                }),
            )
            .children(has_filters.then(|| {
                let rule = self.current_smart_album_rule();
                let editing = self.editing_smart_album.clone();
                let label = if editing.is_some() {
                    i18n::text(cx, "search.update_album", &[])
                } else {
                    i18n::text(cx, "search.save_as_album", &[])
                };
                Button::new("library-save-album", label)
                    .icon(IconName::FolderPlus)
                    .on_click(move |_, window, app| {
                        if let Some(entity) = weak_save_album.upgrade() {
                            let rule = rule.clone();
                            let editing = editing.clone();
                            entity.update(app, |state, cx| {
                                if let Some(id) = editing {
                                    state.update_smart_album(&id, cx);
                                    return;
                                }
                                let field = cx.new(|cx| {
                                    TextInput::new(window, cx).placeholder(i18n::text(
                                        cx,
                                        "search.save_as_album_placeholder",
                                        &[],
                                    ))
                                });
                                state.album_error = None;
                                state.album_notice = None;
                                state.album_dialog = Some(AlbumDialog::CreateSmart { field, rule });
                                cx.notify();
                            });
                        }
                    })
                    .into_any_element()
            }))
            .child(
                Button::new(
                    "library-add-folder",
                    i18n::text(cx, "settings.add_folder", &[]),
                )
                .icon(IconName::FolderPlus)
                .on_click(move |_, _, app| prompt_for_folders(weak_add.clone(), app, false)),
            )
            .child(
                Button::new(
                    "library-scan",
                    if self.scan_running {
                        i18n::text(cx, "sync.scanning", &[])
                    } else {
                        i18n::text(cx, "scan.scan_button", &[])
                    },
                )
                .icon(IconName::RefreshCw)
                .loading(self.scan_running)
                .disabled(self.scan_running)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_scan.upgrade() {
                        entity.update(app, |state, cx| state.start_scan(cx));
                    }
                }),
            )
            .child(
                Switch::new("filter-favorites", self.favorites_only)
                    .label(i18n::text(cx, "search.magic.favorites", &[]))
                    .on_change(move |on, _, cx| {
                        if let Some(entity) = weak_fav.upgrade() {
                            entity.update(cx, |state, cx| {
                                state.favorites_only = on;
                                state.reload_library_photos(cx);
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                Switch::new("filter-videos", self.videos_only)
                    .label(i18n::text(cx, "search.magic.videos", &[]))
                    .on_change(move |on, _, cx| {
                        if let Some(entity) = weak_vid.upgrade() {
                            entity.update(cx, |state, cx| {
                                state.videos_only = on;
                                state.reload_library_photos(cx);
                                cx.notify();
                            });
                        }
                    }),
            )
            .children((self.data.total_photos > 0).then(|| {
                Paragraph::new(i18n::text(
                    cx,
                    "search.photos_count",
                    &[("count", &self.data.total_photos.to_string())],
                ))
            }));

        let chips = self.filter_chips(cx);
        let chip_row = (!chips.is_empty()).then(|| {
            let mut row = div().flex().flex_wrap().items_center().gap_2();
            for (index, (id, label)) in chips.into_iter().enumerate() {
                let weak_chip = cx.entity().downgrade();
                row = row.child(
                    Button::new(("active-filter", index), label)
                        .icon(IconName::X)
                        .variant(ButtonVariant::Subtle)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_chip.upgrade() {
                                let id = id.clone();
                                entity.update(app, |state, cx| state.clear_filter(&id, cx));
                            }
                        }),
                );
            }
            row
        });
        let filter_panel = self.filters_open.then(|| self.advanced_filters_view(cx));

        let width = self.grid_width.clone();
        let columns = columns_for(*width.read(cx), PHOTO_CARD_WIDTH, PHOTO_GAP).max(1) as usize;
        if self.library_columns != columns
            || (self.library_items.is_empty() && self.data.total_photos > 0)
        {
            self.rebuild_library_items(columns);
        }
        let grid = if self.data.total_photos == 0 {
            empty_state(&empty_title, &empty_hint)
        } else {
            list(
                self.library_list.clone(),
                cx.processor(move |state: &mut Siegu, ix: usize, _, cx| {
                    state.library_item(ix, columns, cx)
                }),
            )
            .flex_1()
            .min_h_0()
            .into_any_element()
        };

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_4()
            .child(toolbar)
            .children(chip_row)
            .children(filter_panel)
            .children(self.story_cards_rail(cx))
            .children(self.videos_worth_watching_rail(cx))
            .child(grid)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if *width.read(cx) != bounds.size.width {
                            width.update(cx, |value, cx| {
                                *value = bounds.size.width;
                                cx.notify();
                            });
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .into_any_element()
    }

    fn map_view(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.data.map_clusters.is_empty() {
            return empty_state(
                &i18n::text(cx, "map.no_photos", &[]),
                &i18n::text(cx, "map.no_photos_desc", &[]),
            );
        }

        let route_count = self.data.map_routes.len();
        let route_index = self
            .map_route_index
            .unwrap_or(route_count.saturating_sub(1));
        // A single trip is tiny on a world map. Default to zooming in on it and
        // keep the whole-library view one button away.
        let framing = if self.map_frame_mode == MapFrameMode::Trip && self.data.map_routes_visible {
            self.data
                .map_routes
                .get(route_index)
                .and_then(|route| frame_coordinates(&route.points))
                .unwrap_or(self.data.map_framing)
        } else {
            self.data.map_framing
        };
        let viewport = MapViewport::new(
            LatLon::new(
                framing.latitude.clamp(-85.0, 85.0),
                framing.longitude.clamp(-180.0, 180.0),
            ),
            framing.zoom,
        );
        let markers = self.data.map_clusters.iter().map(|cluster| {
            let at = LatLon::new(
                cluster.latitude.clamp(-85.0, 85.0),
                cluster.longitude.clamp(-180.0, 180.0),
            );
            // We already group nearby photos in core. Keeping Ely's own
            // clustering off means a press opens the photos directly instead of
            // only zooming into a bubble that never fires `on_marker`.
            let label = if cluster.label.is_empty() {
                cluster.count.to_string()
            } else {
                format!("{} · {}", cluster.label, cluster.count)
            };
            MapMarker::new(cluster.key.clone(), at)
                .hue(cluster_hue(cluster.count))
                .label(label)
        });
        let heat = self
            .data
            .map_heat
            .iter()
            .filter_map(|point| {
                if !point.latitude.is_finite() || !point.longitude.is_finite() {
                    return None;
                }
                let weight = if point.weight.is_finite() && point.weight >= 0.0 {
                    point.weight
                } else {
                    return None;
                };
                Some((
                    LatLon::new(
                        point.latitude.clamp(-85.0, 85.0),
                        point.longitude.clamp(-180.0, 180.0),
                    ),
                    weight,
                ))
            })
            .collect::<Vec<_>>();
        // Only one short trip is drawn at a time, and routes can be turned off
        // entirely. `build_trip_routes` already refuses implausible jumps, so
        // the line stays local instead of crossing the world.
        let routes = if self.data.map_routes_visible {
            self.data
                .map_routes
                .get(route_index)
                .into_iter()
                .filter_map(|route| {
                    let places = route
                        .points
                        .iter()
                        .filter_map(|(latitude, longitude)| {
                            (latitude.is_finite() && longitude.is_finite()).then(|| {
                                LatLon::new(
                                    latitude.clamp(-85.0, 85.0),
                                    longitude.clamp(-180.0, 180.0),
                                )
                            })
                        })
                        .collect::<Vec<_>>();
                    (places.len() >= 2).then(|| RouteLine::new(places).hue(route_index % 8))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        let weak = cx.entity().downgrade();
        let map_id = format!(
            "map-view:{}:{}",
            self.data.map_point_count, self.map_frame_nonce
        );
        let mut map = MapView::new(map_id, viewport).markers(markers).on_marker({
            let weak = weak.clone();
            move |key, _, app| {
                if let Some(entity) = weak.upgrade() {
                    let key = key.to_string();
                    entity.update(app, |state, cx| state.open_map_cluster(&key, cx));
                }
            }
        });
        if !heat.is_empty() {
            map = map.layer(GeoHeatmap::new(heat).hue(6));
        }
        for route in routes {
            map = map.layer(route);
        }

        let template = self
            .data
            .map_tiles_enabled
            .then(|| map_tile_template(&self.data.map_tile_url, &self.data.map_tile_key))
            .flatten();
        let online_tiles = template.is_some();
        if let Some(template) = template {
            let attribution = if template.contains("openstreetmap.org") {
                i18n::text(cx, "gpu.tiles_osm", &[])
            } else {
                i18n::text(cx, "gpu.tiles_custom", &[])
            };
            map = map
                .tiles(move |tile| ImageSource::from(render_map_tile_url(&template, tile)))
                .attribution(attribution);
        } else {
            map = map.attribution(i18n::text(cx, "gpu.tiles_offline", &[]));
        }

        let notice_key = if online_tiles {
            "map.online_notice"
        } else {
            "map.offline_notice"
        };
        // WorldMap paints every country with a "no data" wash. That is the
        // offline basemap, but it would hide real tiles, so online maps render
        // the tile view directly.
        let map_body = if online_tiles {
            div().flex_1().min_h_0().child(map).into_any_element()
        } else {
            let world_id = format!(
                "map-world:{}:{}",
                self.data.map_point_count, self.map_frame_nonce
            );
            let world = WorldMap::new(world_id, map, std::iter::empty::<(&str, f64)>());
            div().flex_1().min_h_0().child(world).into_any_element()
        };
        let theme = cx.theme();
        let weak_reset = weak.clone();
        let weak_routes = weak.clone();
        let weak_zoom = weak.clone();
        let route_toggle_label = if self.data.map_routes_visible {
            i18n::text(cx, "map.routes_hide", &[])
        } else {
            i18n::text(cx, "map.routes_show", &[])
        };
        let stats = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .child(Paragraph::new(i18n::text(
                cx,
                "search.photos_count",
                &[("count", &self.data.map_point_count.to_string())],
            )))
            .child(Paragraph::new(i18n::text(
                cx,
                "map.locations_count",
                &[("count", &self.data.map_clusters.len().to_string())],
            )))
            .child(
                Paragraph::new(i18n::text(cx, "map.marker_hint", &[]))
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(theme.colors.fg_muted),
            );
        let mut controls = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("map-reset", i18n::text(cx, "map.reset_view", &[]))
                    .icon(IconName::Crosshair)
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_reset.upgrade() {
                            entity.update(app, |state, cx| state.reset_map_view(cx));
                        }
                    }),
            )
            .child(
                Button::new("map-routes-toggle", route_toggle_label)
                    .icon(IconName::GitBranch)
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_routes.upgrade() {
                            entity.update(app, |state, cx| state.toggle_map_routes(cx));
                        }
                    }),
            );
        if self.data.map_routes_visible && route_count > 0 {
            let (frame_label, frame_icon) = if self.map_frame_mode == MapFrameMode::Trip {
                (i18n::text(cx, "map.show_all_photos", &[]), IconName::Globe)
            } else {
                (i18n::text(cx, "map.zoom_to_trip", &[]), IconName::Map)
            };
            controls = controls.child(
                Button::new("map-frame-toggle", frame_label)
                    .icon(frame_icon)
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_zoom.upgrade() {
                            entity.update(app, |state, cx| {
                                if state.map_frame_mode == MapFrameMode::Trip {
                                    state.reset_map_view(cx);
                                } else {
                                    state.zoom_map_to_route(cx);
                                }
                            });
                        }
                    }),
            );
        }
        let summary = div().flex().flex_col().gap_2().child(stats).child(controls);
        let timeline = if !self.data.map_routes_visible {
            div()
        } else if route_count == 0 {
            div().child(
                Paragraph::new(i18n::text(cx, "map.route_none", &[]))
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(theme.colors.fg_muted),
            )
        } else {
            let route = &self.data.map_routes[route_index];
            let index_text = (route_index + 1).to_string();
            let total_text = route_count.to_string();
            let label = if route.name.trim().is_empty() {
                i18n::text(
                    cx,
                    "map.route_label_unnamed",
                    &[
                        ("index", &index_text),
                        ("total", &total_text),
                        ("date", &route.date),
                    ],
                )
            } else {
                i18n::text(
                    cx,
                    "map.route_label",
                    &[
                        ("index", &index_text),
                        ("total", &total_text),
                        ("name", &route.name),
                        ("date", &route.date),
                    ],
                )
            };
            let weak_prev = weak.clone();
            let weak_next = weak.clone();
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Button::new("map-route-prev", i18n::text(cx, "map.route_prev", &[]))
                        .icon(IconName::ChevronLeft)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_prev.upgrade() {
                                entity.update(app, |state, cx| state.cycle_map_route(-1, cx));
                            }
                        }),
                )
                .child(Paragraph::new(label))
                .child(
                    Button::new("map-route-next", i18n::text(cx, "map.route_next", &[]))
                        .icon(IconName::ChevronRight)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_next.upgrade() {
                                entity.update(app, |state, cx| state.cycle_map_route(1, cx));
                            }
                        }),
                )
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(summary)
            .child(timeline)
            .child(Banner::new(
                "map-offline-notice",
                Severity::Info,
                i18n::text(cx, notice_key, &[]),
            ))
            .child(map_body)
            .into_any_element()
    }

    fn people_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.data.people.is_empty() {
            return empty_state(
                &i18n::text(cx, "people.no_faces", &[]),
                &i18n::text(cx, "people.no_faces_desc", &[]),
            );
        }
        let mut grid = PhotoGrid::new();
        for (idx, entry) in self.data.people.iter().enumerate() {
            let weak = cx.entity().downgrade();
            let person_id = entry.person.id.clone();
            let name = entry.person.name.clone();
            let unnamed = i18n::text(cx, "search.unnamed_faces", &[]);
            let display_name = person_display_name(&name, &unnamed);
            let detail = i18n::text(
                cx,
                "search.faces_count",
                &[("count", &entry.person.face_count.to_string())],
            );
            let card_title = display_name.clone();
            let card_detail = detail.clone();
            let mut card = InfoCard::new(("person", idx), IconName::Users, display_name.clone())
                .detail(detail.clone())
                .on_click(move |_, cx| {
                    if let Some(entity) = weak.upgrade() {
                        let id = person_id.clone();
                        let title = card_title.clone();
                        let subtitle = card_detail.clone();
                        entity.update(cx, |state, cx| {
                            state.open_drill_down(
                                title,
                                subtitle.to_string(),
                                move |services| services.people().photos(&id, 0, 60),
                                cx,
                            );
                        });
                    }
                });
            if let Some(thumb) = &entry.thumbnail {
                card = card.source(thumb.clone());
            }

            let weak_rename = cx.entity().downgrade();
            let rename_id = entry.person.id.clone();
            let rename_name = entry.person.name.clone();
            let rename = Button::new(("person-rename", idx), i18n::text(cx, "people.rename", &[]))
                .icon(IconName::Pencil)
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, window, app| {
                    if let Some(entity) = weak_rename.upgrade() {
                        let id = rename_id.clone();
                        let name = rename_name.clone();
                        entity.update(app, |state, cx| {
                            let field = cx.new(|cx| TextInput::new(window, cx));
                            field.update(cx, |input, cx| input.set_text(name, cx));
                            state.person_dialog = Some(PersonDialog::Rename { id, field });
                            cx.notify();
                        });
                    }
                });

            let weak_merge = cx.entity().downgrade();
            let merge_id = entry.person.id.clone();
            let merge = Button::new(("person-merge", idx), i18n::text(cx, "people.merge", &[]))
                .icon(IconName::Merge)
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_merge.upgrade() {
                        let id = merge_id.clone();
                        entity.update(app, |state, cx| {
                            state.person_dialog = Some(PersonDialog::Merge {
                                id,
                                target_id: None,
                            });
                            cx.notify();
                        });
                    }
                });

            let weak_best = cx.entity().downgrade();
            let best_id = entry.person.id.clone();
            let best_title = display_name.clone();
            let best_detail = detail.clone();
            let best = Button::new(
                ("person-best", idx),
                i18n::text(cx, "people.best_photos", &[]),
            )
            .icon(IconName::Star)
            .variant(ButtonVariant::Ghost)
            .on_click(move |_, _, app| {
                if let Some(entity) = weak_best.upgrade() {
                    let id = best_id.clone();
                    let title = best_title.clone();
                    let subtitle = best_detail.clone();
                    entity.update(app, |state, cx| {
                        state.open_drill_down(
                            title,
                            subtitle.to_string(),
                            move |services| services.people().best_of(&id, 60),
                            cx,
                        );
                    });
                }
            });

            let weak_solo = cx.entity().downgrade();
            let solo_id = entry.person.id.clone();
            let solo_title = display_name.clone();
            let solo_detail = detail.clone();
            let solo = Button::new(
                ("person-solo", idx),
                i18n::text(cx, "people.solo_portraits", &[]),
            )
            .icon(IconName::User)
            .variant(ButtonVariant::Ghost)
            .on_click(move |_, _, app| {
                if let Some(entity) = weak_solo.upgrade() {
                    let id = solo_id.clone();
                    let title = solo_title.clone();
                    let subtitle = solo_detail.clone();
                    entity.update(app, |state, cx| {
                        state.open_drill_down(
                            title,
                            subtitle.to_string(),
                            move |services| services.people().solo(&id, 0, 60),
                            cx,
                        );
                    });
                }
            });

            grid = grid.child(
                div().flex().flex_col().gap_1().child(card).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(rename)
                        .child(merge)
                        .child(best)
                        .child(solo),
                ),
            );
        }
        grid.into_any_element()
    }

    /// Trash lives inside Collections, like the Vue app: a chip opens this
    /// temporary drill-down with restore / delete-forever actions per photo.
    fn trash_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let weak_back = cx.entity().downgrade();
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div().flex().items_center().gap_3().child(
                    Button::new("trash-back", i18n::text(cx, "albums.back", &[]))
                        .icon(IconName::ArrowLeft)
                        .variant(ButtonVariant::Subtle)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_back.upgrade() {
                                entity.update(app, |state, cx| state.close_trash(cx));
                            }
                        }),
                ),
            )
            .child(
                div().flex().flex_col().gap_1().child(
                    Paragraph::new(i18n::text(
                        cx,
                        "albums.items_count",
                        &[("count", &self.trash_photos.len().to_string())],
                    ))
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(theme.colors.fg_muted),
                ),
            )
            .child({
                let weak_empty = cx.entity().downgrade();
                Button::new("trash-empty", i18n::text(cx, "albums.empty_trash", &[]))
                    .icon(IconName::Trash2)
                    .variant(ButtonVariant::Danger)
                    .disabled(self.trash_photos.is_empty())
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_empty.upgrade() {
                            entity.update(app, |state, cx| state.empty_trash(cx));
                        }
                    })
            });

        let error = self.trash_error.as_ref().map(|message| {
            Banner::new("trash-error", Severity::Danger, message.clone()).into_any_element()
        });

        let body = if self.trash_loading {
            let mut grid = PhotoGrid::new().gap(px(8.0));
            for index in 0usize..8 {
                grid = grid.child(
                    Skeleton::new(("trash-loading", index))
                        .w_full()
                        .h(px(184.0))
                        .rounded(px(12.0)),
                );
            }
            grid.into_any_element()
        } else if self.trash_photos.is_empty() {
            empty_state(
                &i18n::text(cx, "albums.trash_empty", &[]),
                &i18n::text(cx, "albums.trash_empty_hint", &[]),
            )
        } else {
            let mut grid = PhotoGrid::new().gap(px(8.0));
            for (idx, entry) in self.trash_photos.iter().enumerate() {
                let photo_id = entry.photo.id.clone();
                let weak_restore = cx.entity().downgrade();
                let restore_id = photo_id.clone();
                let restore = Button::new(
                    ("trash-restore", idx),
                    i18n::text(cx, "albums.restore_item", &[]),
                )
                .variant(ButtonVariant::Primary)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_restore.upgrade() {
                        let id = restore_id.clone();
                        entity.update(app, |state, cx| state.restore_trash_photo(&id, cx));
                    }
                });
                let weak_delete = cx.entity().downgrade();
                let delete_id = photo_id.clone();
                let delete = Button::new(
                    ("trash-delete", idx),
                    i18n::text(cx, "albums.delete_forever", &[]),
                )
                .variant(ButtonVariant::Danger)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_delete.upgrade() {
                        let id = delete_id.clone();
                        entity.update(app, |state, cx| state.delete_trash_photo_forever(&id, cx));
                    }
                });
                let card = photo_card(idx, entry, |_, _| {});
                grid = grid.child(
                    div()
                        .id(("trash-photo", idx))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(card)
                        .child(div().flex().gap_2().child(restore).child(delete)),
                );
            }
            grid.into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_3()
            .child(header)
            .children(error)
            .child(body)
            .into_any_element()
    }

    /// Build one Collections tile. Album-backed tiles keep the existing
    /// open/rename/delete flow; virtual people/place/favorites/document tiles
    /// open a read-only drill-down using the same `PhotoFilter` surface.
    fn section_item_card(
        &self,
        section_id: &str,
        idx: usize,
        item: &AlbumSectionItem,
        cx: &mut Context<Self>,
    ) -> CollectionCard {
        let weak = cx.entity().downgrade();
        let card_id = format!("section-{section_id}-{idx}-{}", item.id);
        let detail = if item.count > 0 {
            album_item_count_label(item.count, cx)
        } else {
            SharedString::from(String::new())
        };
        let (badge, tone) = section_item_badge(item, cx);
        let mut card = CollectionCard::new(card_id, item.name.clone())
            .detail(detail.clone())
            .badge(badge, tone);
        let cover_path = item
            .cover_crop
            .as_deref()
            .or(item.cover_location.as_deref());
        if let Some(source) = resolve_image_source(item.cover_encoded.as_deref(), cover_path) {
            card = card.source(source);
        }

        let open_item = item.clone();
        let open_section = section_id.to_string();
        card = card.on_open(move |_, app| {
            let Some(entity) = weak.upgrade() else {
                return;
            };
            entity.update(app, |state, cx| match open_section.as_str() {
                "trash" => state.open_trash(cx),
                "favorites" => {
                    let subtitle = album_item_count_label(0, cx);
                    state.open_drill_down(
                        i18n::text(cx, "albums.section_favorites", &[]).to_string(),
                        subtitle.to_string(),
                        |services| {
                            services.library().photos(
                                "",
                                0,
                                200,
                                true,
                                false,
                                &PhotoFilter::default(),
                            )
                        },
                        cx,
                    );
                }
                "documents" => {
                    let subtitle = album_item_count_label(0, cx);
                    state.open_drill_down(
                        i18n::text(cx, "albums.section_documents", &[]).to_string(),
                        subtitle.to_string(),
                        |services| {
                            services.library().photos(
                                "",
                                0,
                                200,
                                false,
                                false,
                                &PhotoFilter {
                                    papers: true,
                                    ..Default::default()
                                },
                            )
                        },
                        cx,
                    );
                }
                "people" => {
                    let person_id = open_item
                        .id
                        .strip_prefix("person:")
                        .unwrap_or_default()
                        .to_string();
                    let subtitle = album_item_count_label(open_item.count, cx);
                    state.open_drill_down(
                        open_item.name.clone(),
                        subtitle.to_string(),
                        move |services| {
                            services.library().photos(
                                "",
                                0,
                                200,
                                false,
                                false,
                                &PhotoFilter {
                                    person_ids: vec![person_id.to_string()],
                                    ..Default::default()
                                },
                            )
                        },
                        cx,
                    );
                }
                "places" => {
                    let place = open_item
                        .id
                        .strip_prefix("location:")
                        .unwrap_or(&open_item.name)
                        .to_string();
                    let subtitle = album_item_count_label(open_item.count, cx);
                    state.open_drill_down(
                        open_item.name.clone(),
                        subtitle.to_string(),
                        move |services| {
                            services.library().photos(
                                "",
                                0,
                                200,
                                false,
                                false,
                                &PhotoFilter {
                                    location: Some(place.to_string()),
                                    ..Default::default()
                                },
                            )
                        },
                        cx,
                    );
                }
                _ => {
                    if let Some(album) = open_item.album.clone() {
                        let id = album.id.clone();
                        let title = album.name.clone();
                        let subtitle = detail.to_string();
                        state.open_drill_down(
                            title,
                            subtitle,
                            move |services| services.albums().contents(&id, 0, 60),
                            cx,
                        );
                    }
                }
            });
        });

        let Some(album) = item.album.as_ref() else {
            return card;
        };
        let album_id = album.id.clone();
        let album_name = album.name.clone();
        card = card.action_labels(
            i18n::text(cx, "albums.rename_album", &[]),
            i18n::text(cx, "albums.delete_album", &[]),
        );

        if album.kind == AlbumKind::Smart {
            let weak_edit = cx.entity().downgrade();
            let edit_id = album_id.clone();
            card = card
                .edit_label(i18n::text(cx, "albums.edit_rules", &[]))
                .on_edit(move |_, app| {
                    if let Some(entity) = weak_edit.upgrade() {
                        let id = edit_id.clone();
                        entity.update(app, |state, cx| state.edit_smart_album_rule(&id, cx));
                    }
                });
        }

        let weak_rename = cx.entity().downgrade();
        let rename_id = album_id.clone();
        let rename_name = album_name.clone();
        let weak_delete = cx.entity().downgrade();
        let delete_id = album_id.clone();
        let delete_name = album_name.clone();
        card.on_rename(move |window, app| {
            if let Some(entity) = weak_rename.upgrade() {
                let id = rename_id.clone();
                let name = rename_name.clone();
                entity.update(app, |state, cx| {
                    let field = cx.new(|cx| {
                        TextInput::new(window, cx).placeholder(i18n::text(
                            cx,
                            "albums.rename_placeholder",
                            &[],
                        ))
                    });
                    field.update(cx, |input, cx| input.set_text(name, cx));
                    state.album_error = None;
                    state.album_notice = None;
                    state.album_dialog = Some(AlbumDialog::Rename { id, field });
                    cx.notify();
                });
            }
        })
        .on_delete(move |_, app| {
            if let Some(entity) = weak_delete.upgrade() {
                let id = delete_id.clone();
                let name = delete_name.clone();
                entity.update(app, |state, cx| {
                    state.album_error = None;
                    state.album_notice = None;
                    state.album_dialog = Some(AlbumDialog::Delete { id, name });
                    cx.notify();
                });
            }
        })
    }

    fn collections_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let create_label = i18n::text(cx, "albums.new_album", &[]);

        let weak_create = cx.entity().downgrade();
        let create_click = move |_: &_, window: &mut Window, app: &mut App| {
            if let Some(entity) = weak_create.upgrade() {
                entity.update(app, |state, cx| {
                    let field = cx.new(|cx| {
                        TextInput::new(window, cx).placeholder(i18n::text(
                            cx,
                            "albums.new_album_placeholder",
                            &[],
                        ))
                    });
                    state.album_error = None;
                    state.album_notice = None;
                    state.album_dialog = Some(AlbumDialog::Create { field });
                    cx.notify();
                });
            }
        };

        let weak_trash = cx.entity().downgrade();
        let trash_button = (self.data.trash_count > 0).then(|| {
            let label = SharedString::from(format!(
                "{} ({})",
                i18n::text(cx, "albums.section_trash", &[]),
                self.data.trash_count
            ));
            Button::new("collections-trash", label)
                .icon(IconName::Trash2)
                .variant(ButtonVariant::Subtle)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_trash.upgrade() {
                        entity.update(app, |state, cx| state.open_trash(cx));
                    }
                })
                .into_any_element()
        });

        let weak_restore = cx.entity().downgrade();
        let restore_trips_button = Button::new(
            "collections-restore-trips",
            i18n::text(cx, "albums.restore_trips", &[]),
        )
        .icon(IconName::RefreshCw)
        .variant(ButtonVariant::Subtle)
        .on_click(move |_, _, app| {
            if let Some(entity) = weak_restore.upgrade() {
                entity.update(app, |state, cx| state.restore_dismissed_trips(cx));
            }
        })
        .into_any_element();

        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div().flex().flex_col().gap_1().child(
                    Paragraph::new(i18n::text(
                        cx,
                        "albums.summary",
                        &[("count", &self.data.albums.len().to_string())],
                    ))
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(theme.colors.fg_muted),
                ),
            )
            .children(trash_button)
            .child(restore_trips_button)
            .child(
                Button::new("album-create", create_label.clone())
                    .icon(IconName::FolderPlus)
                    .variant(ButtonVariant::Primary)
                    .on_click(create_click),
            );

        let feedback = self
            .album_error
            .as_ref()
            .map(|message| ("albums-error", Severity::Danger, message.clone(), true))
            .or_else(|| {
                self.album_notice
                    .as_ref()
                    .map(|message| ("albums-notice", Severity::Success, message.clone(), false))
            })
            .map(|(id, severity, message, is_error)| {
                let weak_dismiss = cx.entity().downgrade();
                Banner::new(id, severity, message)
                    .action(i18n::text(cx, "common.close", &[]), move |_, cx| {
                        if let Some(entity) = weak_dismiss.upgrade() {
                            entity.update(cx, |state, cx| {
                                if is_error {
                                    state.album_error = None;
                                } else {
                                    state.album_notice = None;
                                }
                                cx.notify();
                            });
                        }
                    })
                    .into_any_element()
            });

        let body = if self.trash_open {
            self.trash_view(cx)
        } else if self.data_loading {
            let mut grid = PhotoGrid::new().gap(px(8.0));
            for index in 0usize..8 {
                grid = grid.child(
                    Skeleton::new(("collection-overview-loading", index))
                        .w_full()
                        .h(px(184.0))
                        .rounded(px(12.0)),
                );
            }
            grid.into_any_element()
        } else if self.data.album_sections.is_empty() {
            let weak_empty = cx.entity().downgrade();
            div()
                .flex()
                .flex_1()
                .min_h(px(300.0))
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(64.0))
                        .rounded_full()
                        .bg(theme.colors.hover)
                        .text_color(theme.colors.fg_muted)
                        .child(Icon::new(IconName::FolderPlus).size(IconSize::Xl)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            Paragraph::new(i18n::text(cx, "albums.no_albums", &[]))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            Paragraph::new(i18n::text(cx, "albums.no_albums_hint", &[]))
                                .text_size(theme.text_size(TextSize::Sm))
                                .text_color(theme.colors.fg_muted),
                        ),
                )
                .child(
                    Button::new("album-empty-create", create_label)
                        .icon(IconName::FolderPlus)
                        .variant(ButtonVariant::Primary)
                        .on_click(move |_, window, app| {
                            if let Some(entity) = weak_empty.upgrade() {
                                entity.update(app, |state, cx| {
                                    let field = cx.new(|cx| {
                                        TextInput::new(window, cx).placeholder(i18n::text(
                                            cx,
                                            "albums.new_album_placeholder",
                                            &[],
                                        ))
                                    });
                                    state.album_error = None;
                                    state.album_notice = None;
                                    state.album_dialog = Some(AlbumDialog::Create { field });
                                    cx.notify();
                                });
                            }
                        }),
                )
                .into_any_element()
        } else {
            let sections = self.data.album_sections.clone();
            let mut groups = div().flex().flex_col().gap_5();
            for section in sections {
                let mut grid = PhotoGrid::new().gap(px(8.0));
                for (idx, item) in section.items.iter().enumerate() {
                    grid = grid.child(self.section_item_card(&section.id, idx, item, cx));
                }
                groups = groups.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(Heading::h4(album_section_title(&section.id, cx)))
                        .child(grid),
                );
            }
            groups.into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_3()
            .child(toolbar)
            .children(feedback)
            .child(body)
            .into_any_element()
    }

    fn duplicates_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_duplicates(cx);
        let theme = cx.theme();

        let weak_scan = cx.entity().downgrade();
        let toolbar = div().flex().flex_wrap().items_center().gap_3().child(
            Button::new("duplicates-scan", i18n::text(cx, "duplicates.refresh", &[]))
                .icon(IconName::RefreshCw)
                .loading(self.duplicate_status.running)
                .disabled(self.duplicate_status.running)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_scan.upgrade() {
                        entity.update(app, |state, cx| state.start_duplicates_scan(cx));
                    }
                }),
        );

        let error = self.duplicate_status.error.as_ref().map(|message| {
            Banner::new("duplicates-error", Severity::Danger, message.clone()).into_any_element()
        });
        let progress = self.duplicate_status.running.then(|| {
            let done = self.duplicate_status.done;
            let total = self.duplicate_status.total;
            let bar = if total > 0 {
                ProgressBar::new(
                    "duplicates-progress",
                    (done as f32 / total as f32).clamp(0.0, 1.0),
                )
                .into_any_element()
            } else {
                ProgressBar::indeterminate("duplicates-progress").into_any_element()
            };
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Paragraph::new(i18n::text(cx, "duplicates.scanning", &[])))
                .child(bar)
                .child(Paragraph::new(i18n::text(
                    cx,
                    "duplicates.scanning_count",
                    &[("done", &done.to_string()), ("total", &total.to_string())],
                )))
                .into_any_element()
        });

        let Some(data) = self.duplicates.as_ref() else {
            let hint = if self.duplicate_status.running {
                i18n::text(cx, "duplicates.scanning_hint", &[])
            } else {
                i18n::text(cx, "gpu.duplicates_empty_hint", &[])
            };
            return div()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .gap_4()
                .child(toolbar)
                .children(error)
                .children(progress)
                .child(empty_state(&i18n::text(cx, "duplicates.title", &[]), &hint))
                .into_any_element();
        };

        let stats = div()
            .flex()
            .flex_wrap()
            .gap_3()
            .child(
                InfoCard::new(
                    "duplicate-library-size",
                    IconName::HardDrive,
                    i18n::text(cx, "duplicates.storage_total", &[]),
                )
                .detail(human_bytes(data.library_bytes)),
            )
            .child(
                InfoCard::new(
                    "duplicate-groups",
                    IconName::Copy,
                    i18n::text(cx, "duplicates.groups", &[]),
                )
                .detail(data.stats.group_count.to_string()),
            )
            .child(
                InfoCard::new(
                    "duplicate-count",
                    IconName::Layers,
                    i18n::text(cx, "duplicates.duplicates", &[]),
                )
                .detail(data.stats.duplicate_count.to_string()),
            )
            .child(
                InfoCard::new(
                    "duplicate-reclaimable",
                    IconName::Zap,
                    i18n::text(cx, "duplicates.reclaimable", &[]),
                )
                .detail(human_bytes(data.stats.reclaimable_bytes)),
            );

        let groups: AnyElement = if data.groups.is_empty() {
            empty_state(
                &i18n::text(cx, "duplicates.no_duplicates", &[]),
                &i18n::text(cx, "duplicates.no_duplicates_desc", &[]),
            )
        } else {
            let mut grid = div().flex().flex_wrap().gap_3();
            for (idx, group) in data.groups.iter().enumerate() {
                let kind = duplicate_kind_label(cx, &group.kind);
                let count = plural(group.members.len(), "photo");
                let reclaimable = human_bytes(group.reclaimable_bytes);
                let keep_id = self.effective_duplicate_keep(group).unwrap_or_default();

                let mut member_strip = div().flex().flex_wrap().gap_2();
                for (member_idx, member) in group.members.iter().enumerate() {
                    let is_keep = member.id == keep_id;
                    let weak_member = cx.entity().downgrade();
                    let member_group = group.clone();
                    let member_id = member.id.clone();
                    let tile = div()
                        .id(("duplicate-member", idx * 64 + member_idx))
                        .w(px(76.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(if is_keep {
                            theme.colors.fg
                        } else {
                            theme.colors.border
                        })
                        .bg(if is_keep {
                            theme.colors.hover
                        } else {
                            theme.colors.surface
                        })
                        .on_click(move |_, _, app| {
                            let Some(entity) = weak_member.upgrade() else {
                                return;
                            };
                            let group = member_group.clone();
                            let id = member_id.clone();
                            entity.update(app, |state, cx| {
                                state.select_duplicate_keep(&group, id, cx);
                            });
                        });
                    let tile = match resolve_image_source(None, Some(member.location.as_str())) {
                        Some(source) => tile.child(
                            ElyImage::new(
                                ("duplicate-member-image", idx * 64 + member_idx),
                                source,
                            )
                            .w(px(72.0))
                            .h(px(72.0))
                            .rounded(px(6.0)),
                        ),
                        None => tile.child(
                            div()
                                .w(px(72.0))
                                .h(px(72.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::new(IconName::Copy)),
                        ),
                    };
                    let label = if is_keep {
                        i18n::text(cx, "duplicates.keep", &[])
                    } else if let Some(aesthetics) = member.aesthetics {
                        SharedString::from(format!("{aesthetics:.1}"))
                    } else {
                        SharedString::from(
                            Path::new(&member.location)
                                .file_name()
                                .map(|name| {
                                    name.to_string_lossy().chars().take(12).collect::<String>()
                                })
                                .unwrap_or_default(),
                        )
                    };
                    member_strip = member_strip.child(
                        tile.child(
                            Paragraph::new(label)
                                .text_size(theme.text_size(TextSize::Sm))
                                .text_color(if is_keep {
                                    theme.colors.fg
                                } else {
                                    theme.colors.fg_muted
                                }),
                        ),
                    );
                }

                let ids: Vec<String> = group
                    .members
                    .iter()
                    .map(|member| member.id.clone())
                    .collect();
                let drill_title = kind.to_string();
                let drill_subtitle = format!("{} · {}", count, reclaimable);
                let weak_view = cx.entity().downgrade();
                let view_button = Button::new(
                    ("duplicate-view", idx),
                    i18n::text(cx, "duplicates.contents", &[]),
                )
                .icon(IconName::FolderOpen)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_view.upgrade() {
                        let ids = ids.clone();
                        let title = drill_title.clone();
                        let subtitle = drill_subtitle.clone();
                        entity.update(app, |state, cx| {
                            state.open_drill_down(
                                title,
                                subtitle,
                                move |services| {
                                    Ok(ids
                                        .iter()
                                        .filter_map(|id| {
                                            services.library().photo(id).unwrap_or(None)
                                        })
                                        .collect())
                                },
                                cx,
                            );
                        });
                    }
                });

                let remove_count = group.members.len().saturating_sub(1);
                let keep_for_trash = keep_id.clone();
                let weak_trash = cx.entity().downgrade();
                let trash_button = Button::new(
                    ("duplicate-trash", idx),
                    i18n::text(
                        cx,
                        "duplicates.trash_duplicates",
                        &[("count", &remove_count.to_string())],
                    ),
                )
                .variant(ButtonVariant::Danger)
                .icon(IconName::Trash2)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_trash.upgrade() {
                        let keep = keep_for_trash.clone();
                        entity.update(app, |state, cx| state.trash_duplicate_group(idx, &keep, cx));
                    }
                });

                grid = grid.child(
                    div()
                        .id(("duplicate-group", idx))
                        .w(px(320.0))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_3()
                        .child({
                            let mut header = div().flex().flex_col().gap_1();
                            header = header.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Paragraph::new(kind))
                                    .child(Paragraph::new(count)),
                            );
                            header = header.child(Paragraph::new(reclaimable));
                            if group.unknown_best {
                                header = header.child(
                                    Paragraph::new(i18n::text(cx, "duplicates.unknown_best", &[]))
                                        .text_size(theme.text_size(TextSize::Sm))
                                        .text_color(theme.colors.fg_muted),
                                );
                            }
                            header
                        })
                        .child(member_strip)
                        .child(div().flex().gap_2().child(view_button).child(trash_button)),
                );
            }
            grid.into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_4()
            .child(toolbar)
            .children(error)
            .children(progress)
            .child(stats)
            .child(groups)
            .into_any_element()
    }

    fn reload_models(&mut self, cx: &mut Context<Self>) {
        self.data.models = Services::with_config_dir(default_config_dir())
            .models()
            .catalog()
            .unwrap_or_default();
        cx.notify();
    }

    fn toggle_model(&mut self, id: String, enabled: bool, cx: &mut Context<Self>) {
        let title = i18n::text(cx, &format!("models.{id}.title"), &[]).to_string();
        match Services::with_config_dir(default_config_dir())
            .models()
            .set_enabled(&id, enabled)
        {
            Ok(()) => {
                self.model_notice = Some(
                    i18n::text(
                        cx,
                        if enabled {
                            "settings.model_enabled"
                        } else {
                            "settings.model_disabled"
                        },
                        &[("model", &title)],
                    )
                    .to_string(),
                );
            }
            Err(error) => self.model_notice = Some(error.to_string()),
        }
        if let Some(entry) = self.data.models.iter_mut().find(|model| model.id == id) {
            entry.enabled = enabled;
        }
        cx.notify();
    }

    fn start_model_download(&mut self, model: String, cx: &mut Context<Self>) {
        if model_download_busy(&self.model_download) {
            return;
        }
        let dir = default_config_dir();
        // Models live on disk independently of the library, so a fresh config
        // without siegu.db can still download them with default settings.
        let config = Services::with_config_dir(dir.clone())
            .config()
            .all()
            .unwrap_or_default();

        let (tx, mut rx) = mpsc::unbounded_channel::<ModelDownloadMessage>();
        self.model_download = Some(ModelDownloadState::Running {
            model: model.clone(),
            done: 0,
            total: 0,
        });
        self.model_notice = None;

        let models_dir = dir.join("models");
        let name = model.clone();
        if let Err(error) = spawn_model_download(models_dir, name, config, tx) {
            self.model_download = Some(ModelDownloadState::Failed {
                model: model.clone(),
                message: error.to_string(),
            });
            self.model_notice = Some(i18n::text(cx, "settings.download_failed", &[]).to_string());
            cx.notify();
            return;
        }

        cx.spawn(move |weak: WeakEntity<Siegu>, cx: &mut AsyncApp| {
            let cx = cx.clone();
            async move {
                while let Some(message) = rx.recv().await {
                    let alive = cx.update(|app| match weak.upgrade() {
                        Some(entity) => {
                            entity.update(app, |state, cx| {
                                state.apply_model_download_message(message, cx);
                            });
                            true
                        }
                        None => false,
                    });
                    if !alive {
                        break;
                    }
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn apply_model_download_message(
        &mut self,
        message: ModelDownloadMessage,
        cx: &mut Context<Self>,
    ) {
        match message {
            ModelDownloadMessage::Progress { done, total } => {
                if let Some(ModelDownloadState::Running { model, .. }) = &self.model_download {
                    self.model_download = Some(ModelDownloadState::Running {
                        model: model.clone(),
                        done,
                        total,
                    });
                }
            }
            ModelDownloadMessage::Complete => {
                let model = match &self.model_download {
                    Some(state) => match state {
                        ModelDownloadState::Running { model, .. }
                        | ModelDownloadState::Finished { model }
                        | ModelDownloadState::Failed { model, .. } => model.clone(),
                    },
                    None => String::new(),
                };
                self.model_download = Some(ModelDownloadState::Finished { model });
                self.reload_models(cx);
                self.model_notice =
                    Some(i18n::text(cx, "settings.model_status_up_to_date", &[]).to_string());
            }
            ModelDownloadMessage::Failed(error) => {
                let model = match &self.model_download {
                    Some(ModelDownloadState::Running { model, .. }) => model.clone(),
                    _ => String::new(),
                };
                self.model_download = Some(ModelDownloadState::Failed {
                    model,
                    message: error,
                });
                self.model_notice =
                    Some(i18n::text(cx, "settings.download_failed", &[]).to_string());
            }
        }
        cx.notify();
    }

    fn settings_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let weak_theme = cx.entity().downgrade();
        let weak_scan = cx.entity().downgrade();
        let weak_sync = cx.entity().downgrade();
        let weak_folder = cx.entity().downgrade();
        let weak_add_folder = cx.entity().downgrade();
        let weak_language = cx.entity().downgrade();
        let weak_map = cx.entity().downgrade();
        let weak_maintenance = cx.entity().downgrade();
        let weak_map_url_input = self.map_tile_url_input.downgrade();
        let theme = cx.theme();

        let section_card =
            |title: SharedString, description: Option<SharedString>, content: AnyElement| {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(theme.colors.border)
                    .bg(theme.colors.surface)
                    .child(Heading::h3(title))
                    .children(description.map(|d| {
                        Paragraph::new(d)
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(theme.colors.fg_muted)
                            .into_any_element()
                    }))
                    .child(content)
                    .into_any_element()
            };

        let mut folder_rows = div().flex().flex_col().gap_2();
        for (idx, folder) in self.folders.iter().enumerate() {
            let weak = weak_folder.clone();
            let path = folder.clone();
            folder_rows = folder_rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_2()
                    .rounded(px(8.0))
                    .bg(theme.colors.bg)
                    .child(div().flex_1().child(Paragraph::new(folder.clone())))
                    .child(
                        Button::new(("remove-folder", idx), i18n::text(cx, "common.remove", &[]))
                            .icon(IconName::Trash2)
                            .variant(ButtonVariant::Ghost)
                            .on_click(move |_, _, app| {
                                if let Some(entity) = weak.upgrade() {
                                    let path = path.clone();
                                    entity.update(app, move |state, cx| {
                                        let directories =
                                            Services::with_config_dir(default_config_dir())
                                                .directories();
                                        let _ = directories.remove(&path);
                                        state.folders = directories.list().unwrap_or_default();
                                        let message = i18n::text(
                                            cx,
                                            "gpu.folder_removed",
                                            &[("path", path.as_str())],
                                        );
                                        state.scan_status = ScanStatus {
                                            phase: ScanPhase::Complete,
                                            message: message.to_string(),
                                            current: 0,
                                            total: 0,
                                            files_found: 0,
                                        };
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            );
        }
        let folders_section = section_card(
            i18n::text(cx, "settings.folders", &[]),
            None,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div().flex().items_center().justify_end().child(
                        Button::new(
                            "settings-add-folder",
                            i18n::text(cx, "settings.add_folder", &[]),
                        )
                        .icon(IconName::FolderPlus)
                        .on_click(move |_, _, app| {
                            prompt_for_folders(weak_add_folder.clone(), app, false)
                        }),
                    ),
                )
                .children((!self.folders.is_empty()).then_some(folder_rows))
                .children(
                    self.folders
                        .is_empty()
                        .then(|| Paragraph::new(i18n::text(cx, "settings.no_folders", &[]))),
                )
                .into_any_element(),
        );

        let toggles = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                Switch::new("setting-auto-scan", self.data.auto_scan)
                    .label(i18n::text(cx, "gpu.auto_scan", &[]))
                    .on_change(move |on, _, cx| {
                        if let Some(entity) = weak_scan.upgrade() {
                            entity.update(cx, |state, cx| {
                                state.data.auto_scan = on;
                                persist_setting("auto_scan", if on { "true" } else { "false" });
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                Switch::new("setting-sync-enabled", self.data.sync_enabled)
                    .label(i18n::text(cx, "gpu.sync_enabled", &[]))
                    .on_change(move |on, _, cx| {
                        if let Some(entity) = weak_sync.upgrade() {
                            entity.update(cx, |state, cx| {
                                state.data.sync_enabled = on;
                                persist_setting("sync_enabled", if on { "true" } else { "false" });
                                cx.notify();
                            });
                        }
                    }),
            );

        let theme_choices = [
            Choice::new(
                ThemePreference::System.as_setting(),
                i18n::text(cx, "settings.theme_system", &[]),
            ),
            Choice::new(
                ThemePreference::Light.as_setting(),
                i18n::text(cx, "settings.theme_light", &[]),
            ),
            Choice::new(
                ThemePreference::Dark.as_setting(),
                i18n::text(cx, "settings.theme_dark", &[]),
            ),
        ];
        let appearance_section = section_card(
            i18n::text(cx, "settings.appearance", &[]),
            None,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    Select::new("setting-theme", theme_choices)
                        .label(i18n::text(cx, "settings.appearance", &[]))
                        .selected(self.data.theme_preference.as_setting())
                        .on_change(move |value, window, app| {
                            let preference = ThemePreference::from_setting(value.as_ref());
                            let appearance = preference.appearance(window.appearance());
                            app.set_window_appearance(match preference {
                                ThemePreference::System => None,
                                _ => Some(appearance),
                            });
                            Theme::set_mode_now(preference.mode(window.appearance()), app);
                            if let Some(entity) = weak_theme.upgrade() {
                                entity.update(app, |state, cx| {
                                    state.data.theme_preference = preference;
                                    persist_setting("theme", preference.as_setting());
                                    cx.notify();
                                });
                            }
                        }),
                )
                .child(toggles)
                .into_any_element(),
        );

        let weak_map_switch = weak_map.clone();
        let map_provider = self.data.map_tile_provider;
        let map_provider_choices =
            [MapTileProvider::Osm, MapTileProvider::Custom].map(|provider| {
                Choice::new(
                    provider.as_setting(),
                    i18n::text(cx, provider.label_key(), &[]),
                )
            });
        let weak_provider_url_input = weak_map_url_input;
        let map_section = section_card(
            i18n::text(cx, "settings.map", &[]),
            Some(i18n::text(cx, "settings.map_hint", &[])),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    Switch::new("setting-map-tiles", self.data.map_tiles_enabled)
                        .label(i18n::text(cx, "settings.map_tiles_enabled", &[]))
                        .on_change(move |on, _, app| {
                            if let Some(entity) = weak_map_switch.upgrade() {
                                entity.update(app, |state, cx| {
                                    state.data.map_tiles_enabled = on;
                                    persist_setting(
                                        "map_tiles_enabled",
                                        if on { "true" } else { "false" },
                                    );
                                    cx.notify();
                                });
                            }
                        }),
                )
                .child(
                    Select::new("setting-map-provider", map_provider_choices)
                        .label(i18n::text(cx, "settings.map_tile_provider", &[]))
                        .selected(map_provider.as_setting())
                        .on_change(move |value, _, app| {
                            let provider = MapTileProvider::from_setting(value.as_ref());
                            let url = provider.url().map(str::to_string).unwrap_or_else(|| {
                                weak_provider_url_input
                                    .upgrade()
                                    .map(|input| input.read(app).text().trim().to_string())
                                    .filter(|text| !text.is_empty())
                                    .unwrap_or_else(|| DEFAULT_MAP_TILE_URL.to_string())
                            });
                            if let Some(input) = weak_provider_url_input.upgrade() {
                                input.update(app, |input, cx| input.set_text(url.clone(), cx));
                            }
                            if let Some(entity) = weak_map.upgrade() {
                                entity.update(app, |state, cx| {
                                    state.data.map_tile_provider = provider;
                                    state.data.map_tile_url = url;
                                    persist_setting("map_tile_url", &state.data.map_tile_url);
                                    persist_setting("map_tile_provider", provider.as_setting());
                                    cx.notify();
                                });
                            }
                        }),
                )
                .children(
                    (map_provider == MapTileProvider::Custom)
                        .then(|| self.map_tile_url_input.clone()),
                )
                .children(
                    map_provider
                        .accepts_key()
                        .then(|| self.map_tile_key_input.clone()),
                )
                .into_any_element(),
        );

        let language_choices = i18n::CODES
            .iter()
            .map(|code| Choice::new(*code, i18n::language_label(cx, code)));
        let language_section = section_card(
            i18n::text(cx, "language.label", &[]),
            None,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    Select::new("setting-language", language_choices)
                        .label(i18n::text(cx, "language.label", &[]))
                        .selected(self.data.language.clone())
                        .on_change(move |value, _, cx| {
                            let code = value.to_string();
                            if let Some(entity) = weak_language.upgrade() {
                                entity.update(cx, |state, cx| {
                                    let code = i18n::normalize(&code);
                                    state.data.language = code.clone();
                                    for (label_key, value) in &mut state.data.settings {
                                        if label_key == "language.label" {
                                            *value = code.clone();
                                        }
                                    }
                                    persist_setting("language", &code);
                                    i18n::set_language(&code, cx);
                                    cx.notify();
                                });
                            }
                        }),
                )
                .into_any_element(),
        );

        let ready_count = self
            .data
            .models
            .iter()
            .filter(|model| model.downloaded && model.runnable)
            .count();
        let mut model_cards = div().flex().flex_col().gap_3();
        for (idx, entry) in self.data.models.iter().enumerate() {
            let weak_model = cx.entity().downgrade();
            let id = entry.id.clone();
            let downloading = matches!(
                &self.model_download,
                Some(ModelDownloadState::Running { model, .. }) if model == &entry.id
            );
            let blocked = entry
                .reason
                .as_deref()
                .is_some_and(|reason| reason != REASON_NOT_DOWNLOADED);

            let control = if entry.downloaded {
                Switch::new(("model-toggle", idx), entry.enabled)
                    .on_change(move |on, _, cx| {
                        if let Some(entity) = weak_model.upgrade() {
                            let id = id.clone();
                            entity.update(cx, |state, cx| state.toggle_model(id, on, cx));
                        }
                    })
                    .into_any_element()
            } else {
                let weak_download = cx.entity().downgrade();
                let id = id.clone();
                Button::new(
                    ("model-download", idx),
                    i18n::text(cx, "settings.download", &[]),
                )
                .icon(IconName::Sparkles)
                .disabled(blocked || model_download_busy(&self.model_download))
                .on_click(move |_, _, cx| {
                    if let Some(entity) = weak_download.upgrade() {
                        let id = id.clone();
                        entity.update(cx, |state, cx| state.start_model_download(id, cx));
                    }
                })
                .into_any_element()
            };

            let failure = match &self.model_download {
                Some(ModelDownloadState::Failed { model, message }) if model == &entry.id => {
                    Some(message.clone())
                }
                _ => None,
            };
            let status = if downloading {
                i18n::text(cx, "settings.downloading_models", &[])
            } else if let Some(message) = failure {
                SharedString::from(message)
            } else if entry.downloaded && entry.runnable {
                i18n::text(cx, "settings.model_status_ready_to_run", &[])
            } else if blocked {
                model_reason_text(cx, entry.reason.as_deref())
            } else {
                i18n::text(cx, "settings.model_status_not_downloaded", &[])
            };

            let mut card = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.colors.border)
                .bg(theme.colors.bg)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(Heading::h4(i18n::text(
                            cx,
                            &format!("models.{}.title", entry.id),
                            &[],
                        )))
                        .child(control),
                )
                .child(
                    Paragraph::new(i18n::text(cx, &format!("models.{}.desc", entry.id), &[]))
                        .text_size(theme.text_size(TextSize::Sm))
                        .text_color(theme.colors.fg_muted),
                )
                .child(div().text_color(theme.colors.fg_muted).child(status))
                .child(div().text_color(theme.colors.fg_muted).child(i18n::text(
                    cx,
                    "settings.file_size",
                    &[("size", &human_bytes(entry.bytes))],
                )));

            if downloading {
                if let Some(ModelDownloadState::Running { done, total, .. }) = &self.model_download
                {
                    let fraction = if *total > 0 {
                        (*done as f32 / *total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    card = card.child(ProgressBar::new(("model-download-progress", idx), fraction));
                    card = card.child(div().text_color(theme.colors.fg_muted).child(format!(
                        "{} / {}",
                        human_bytes(*done),
                        human_bytes(*total)
                    )));
                }
            }
            model_cards = model_cards.child(card);
        }

        let model_section = section_card(
            i18n::text(cx, "settings.ai_models", &[]),
            Some(i18n::text(
                cx,
                "settings.models_ready",
                &[
                    ("count", &ready_count.to_string()),
                    ("total", &self.data.models.len().to_string()),
                ],
            )),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .children(self.model_notice.as_ref().map(|notice| {
                    div()
                        .text_color(theme.colors.fg_muted)
                        .child(notice.clone())
                }))
                .child(model_cards)
                .into_any_element(),
        );

        // ... rest of settings sections (storage, maintenance, update, about) unchanged in structure but wrapped? Let’s wrap them too for consistency.
        let host_storage = self.devices.iter().find(|device| device.host);
        let cap_value = self.storage_cap_input.read(cx).text().trim().to_string();
        let cap_valid = cap_value.parse::<u64>().map(|v| v > 0).unwrap_or(false);
        let weak_save_cap = cx.entity().downgrade();
        let storage_section = section_card(
            i18n::text(cx, "settings.storage", &[]),
            Some(i18n::text(cx, "settings.storage_cap_desc", &[])),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.storage_cap_input.clone())
                .children(host_storage.map(|device| {
                    let fraction = if device.storage_capacity > 0 {
                        (device.storage_used as f64 / device.storage_capacity as f64)
                            .clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(Paragraph::new(i18n::text(cx, "settings.storage_used", &[])))
                                .child(Paragraph::new(format!(
                                    "{} / {}",
                                    human_bytes(device.storage_used),
                                    human_bytes(device.storage_capacity),
                                ))),
                        )
                        .child(ProgressBar::new("settings-storage-used", fraction))
                        .into_any_element()
                }))
                .child(
                    Button::new(
                        "settings-save-storage-cap",
                        i18n::text(cx, "common.save", &[]),
                    )
                    .icon(IconName::Check)
                    .disabled(!cap_valid)
                    .on_click(move |_, _, app| {
                        persist_setting("max_storage_mb", &cap_value);
                        if let Some(entity) = weak_save_cap.upgrade() {
                            entity.update(app, |state, cx| {
                                state.refresh_data();
                                cx.notify();
                            });
                        }
                    }),
                )
                .into_any_element(),
        );

        let maintenance_section = section_card(
            i18n::text(cx, "settings.maintenance", &[]),
            Some(i18n::text(cx, "settings.cleanup_db_desc", &[])),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    Button::new(
                        "settings-clear-library",
                        i18n::text(cx, "settings.clear", &[]),
                    )
                    .icon(IconName::Trash2)
                    .variant(ButtonVariant::Danger)
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_maintenance.upgrade() {
                            entity.update(app, |state, cx| {
                                state.maintenance_confirm = Some(false);
                                cx.notify();
                            });
                        }
                    }),
                )
                .into_any_element(),
        );

        let update_section = section_card(
            i18n::text(cx, "update_title", &[]),
            Some(i18n::text(cx, "update_desc", &[])),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            Paragraph::new(i18n::text(cx, "update_not_supported", &[]))
                                .text_size(theme.text_size(TextSize::Sm))
                                .text_color(theme.colors.fg_muted),
                        )
                        .child(
                            Button::new(
                                "settings-update-check",
                                i18n::text(cx, "check_for_updates", &[]),
                            )
                            .icon(IconName::RefreshCw)
                            .disabled(true),
                        ),
                )
                .into_any_element(),
        );

        let mut license_rows = div().flex().flex_col().gap_1();
        for (name, license) in [
            ("Vue.js", "MIT"),
            ("Vuetify", "MIT"),
            ("Vite", "MIT"),
            ("TypeScript", "Apache-2.0"),
            ("Tauri", "MIT OR Apache-2.0"),
            ("ONNX Runtime", "MIT"),
            ("Rust", "MIT OR Apache-2.0"),
            ("FFmpeg", "LGPL-2.1+"),
        ] {
            license_rows = license_rows.child(
                div()
                    .flex()
                    .justify_between()
                    .child(Paragraph::new(name))
                    .child(
                        Paragraph::new(license)
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(theme.colors.fg_muted),
                    ),
            );
        }
        let about_section = section_card(
            i18n::text(cx, "about_title", &[]),
            Some(i18n::text(cx, "settings_tour.about_desc", &[])),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Paragraph::new({
                    let commit = env!("SIEGU_APP_COMMIT_SHA");
                    if commit.is_empty() {
                        format!("Siegu v{}", env!("SIEGU_APP_VERSION"))
                    } else {
                        format!("Siegu v{} ({})", env!("SIEGU_APP_VERSION"), commit)
                    }
                }))
                .child(Heading::h4(i18n::text(
                    cx,
                    "about_open_source_licenses",
                    &[],
                )))
                .child(
                    Paragraph::new(i18n::text(cx, "about_licenses_intro", &[]))
                        .text_size(theme.text_size(TextSize::Sm))
                        .text_color(theme.colors.fg_muted),
                )
                .child(license_rows)
                .into_any_element(),
        );

        let mut grid = PhotoGrid::new();
        for (idx, (label_key, value)) in self.data.settings.iter().enumerate() {
            grid = grid.child(
                InfoCard::new(
                    ("setting", idx),
                    IconName::Settings,
                    i18n::text(cx, label_key, &[]),
                )
                .detail(clip(value, 42)),
            );
        }

        div()
            .id("settings-scroll")
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_5()
            .overflow_y_scroll()
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Heading::h2(i18n::text(cx, "dock.settings", &[])))
                    .child(
                        Paragraph::new(i18n::text(cx, "settings_tour.about_desc", &[]))
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(theme.colors.fg_muted),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .max_w(px(980.0))
                    .child(folders_section)
                    .child(appearance_section)
                    .child(map_section)
                    .child(language_section)
                    .child(model_section)
                    .child(storage_section)
                    .child(maintenance_section)
                    .child(update_section)
                    .child(about_section)
                    .children((!self.data.settings.is_empty()).then_some(grid)),
            )
            .into_any_element()
    }

    /// Wipe only indexed data. Original media files are never touched. The
    /// Vue app gates this behind a two-step confirmation, so the GPUI shell
    /// mirrors that flow instead of offering a one-click reset.
    fn clear_library_data(&mut self, cx: &mut Context<Self>) {
        let cleared = Services::with_config_dir(default_config_dir())
            .maintenance()
            .cleanup_database(true)
            .unwrap_or(false);
        self.maintenance_confirm = None;
        let message = if cleared {
            i18n::text(cx, "gpu.library_reset", &[]).to_string()
        } else {
            i18n::text(cx, "gpu.library_reset_failed", &[]).to_string()
        };
        self.refresh_data();
        self.scan_status = ScanStatus {
            phase: if cleared {
                ScanPhase::Complete
            } else {
                ScanPhase::Failed
            },
            message,
            current: 0,
            total: 0,
            files_found: 0,
        };
        cx.notify();
    }

    fn maintenance_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(confirming) = self.maintenance_confirm else {
            return Vec::new();
        };
        let weak_close = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut App| {
            if let Some(entity) = weak_close.upgrade() {
                entity.update(cx, |state, cx| {
                    state.maintenance_confirm = None;
                    cx.notify();
                });
            }
        };
        let weak_confirm = cx.entity().downgrade();
        let key = if confirming {
            "settings.clear_db_confirm"
        } else {
            "settings.clear_db_desc"
        };
        let action = if confirming {
            i18n::text(cx, "settings.clear_db_are_you_sure", &[])
        } else {
            i18n::text(cx, "settings.clear", &[])
        };
        vec![ConfirmDialog::new(
            "maintenance-clear-library",
            i18n::text(cx, "settings.clear_db_title", &[]),
            i18n::text(cx, key, &[]),
            close,
        )
        .confirm(action)
        .destructive()
        .on_confirm(move |_, app| {
            if let Some(entity) = weak_confirm.upgrade() {
                entity.update(app, |state, cx| {
                    if confirming {
                        state.clear_library_data(cx);
                    } else {
                        state.maintenance_confirm = Some(true);
                        cx.notify();
                    }
                });
            }
        })
        .into_any_element()]
    }

    fn sync_status_label(&self, cx: &mut Context<Self>) -> SharedString {
        let status = self.sync_ui.status.trim();
        if status.is_empty() {
            return i18n::text(cx, "sync.idle", &[]);
        }
        let lower = status.to_ascii_lowercase();
        if lower.contains("up to date") || lower.contains("all files synced") {
            return i18n::text(cx, "connect.all_up_to_date", &[]);
        }
        if lower.contains("finished") || lower.contains("sync complete") {
            return i18n::text(cx, "connect.sync_complete", &[]);
        }
        if self.sync_ui.syncing {
            if self.sync_ui.progress.items_total > 0 {
                let completed = self.sync_ui.progress.items_completed.to_string();
                let total = self.sync_ui.progress.items_total.to_string();
                return i18n::text(
                    cx,
                    "connect.syncing_files",
                    &[("completed", completed.as_str()), ("total", total.as_str())],
                );
            }
            return i18n::text(cx, "connect.syncing", &[]);
        }
        match lower.as_str() {
            "connected" => i18n::text(cx, "connect.status_connected", &[]),
            "peer connected" => i18n::text(cx, "connect.status_peer_connected", &[]),
            "peer joined" | "your device is connected" => {
                i18n::text(cx, "connect.status_peer_joined", &[])
            }
            "peer disconnected" => i18n::text(cx, "connect.status_peer_disconnected", &[]),
            "connection failed" => i18n::text(cx, "connect.status_connection_failed", &[]),
            "room closed" => i18n::text(cx, "connect.status_room_closed", &[]),
            "sync started" => i18n::text(cx, "connect.status_sync_started", &[]),
            "connecting..." => i18n::text(cx, "connect.status_connecting_webrtc", &[]),
            "establishing secure connection..." => {
                i18n::text(cx, "connect.status_connecting_webrtc", &[])
            }
            "waiting for the other device..." => {
                i18n::text(cx, "connect.status_awaiting_connection", &[])
            }
            "secure connection ready" => i18n::text(cx, "connect.status_secure_ready", &[]),
            "disconnected" => i18n::text(cx, "connect.disconnected", &[]),
            "waiting for peer" | "awaiting wrtc connection" => {
                i18n::text(cx, "connect.status_waiting_peer", &[])
            }
            _ => SharedString::from(status.to_string()),
        }
    }

    fn apply_sync_event(&mut self, event: RuntimeEvent, cx: &mut Context<Self>) {
        match event {
            RuntimeEvent::SyncState { state } => {
                self.sync_ui.status = state.clone();
                if let Some(connection) = sync_connection_from_state(&state) {
                    self.sync_ui.connection = connection;
                }
            }
            RuntimeEvent::SyncProgress { phase, percent } => {
                if self.sync_ui.progress.items_total == 0 {
                    self.sync_ui.progress.percent = percent;
                    self.sync_ui.progress.phase = phase.clone();
                    self.sync_ui.syncing = phase == "Syncing";
                }
                if phase == "Completed" {
                    self.sync_ui.syncing = false;
                }
            }
            RuntimeEvent::Custom { name, payload } => match name.as_str() {
                "refresh-devices" => self.reload_devices(cx),
                "sync-progress" => self
                    .sync_ui
                    .apply_progress(sync_progress_from_payload(&payload)),
                "sync-error" => {
                    self.sync_ui.error = Some(sync_error_message(&payload));
                    self.sync_ui.syncing = false;
                }
                "peer-connected" => self.sync_ui.connection = SyncConnection::Connected,
                "peer-disconnected" | "peer-offline" => {
                    self.sync_ui.connection = SyncConnection::Offline;
                    self.sync_ui.view_only_active = false;
                    self.sync_ui.view_only_loading = false;
                    self.sync_ui.view_only_fetching = None;
                    self.sync_ui.view_only_photos.clear();
                }
                "view-manifest" => {
                    self.sync_ui.view_only_loading = false;
                    if let Some(json) = payload.as_str() {
                        match serde_json::from_str::<Vec<serde_json::Value>>(json) {
                            Ok(arr) => {
                                let photos = arr
                                    .into_iter()
                                    .filter_map(|v| {
                                        let id = v.get("id")?.as_str()?.to_string();
                                        let location = v
                                            .get("location")
                                            .and_then(|x| x.as_str())
                                            .unwrap_or_default()
                                            .to_string();
                                        let created = v
                                            .get("created")
                                            .and_then(|x| x.as_str())
                                            .unwrap_or_default()
                                            .to_string();
                                        Some(ViewOnlyPhoto {
                                            id,
                                            location,
                                            created,
                                        })
                                    })
                                    .collect::<Vec<_>>();
                                self.sync_ui.view_only_photos = photos;
                                self.sync_ui.view_only_active = true;
                            }
                            Err(error) => {
                                self.sync_ui.error =
                                    Some(format!("Invalid view manifest: {error}"));
                            }
                        }
                    } else {
                        self.sync_ui.error = Some("Invalid view manifest payload".to_string());
                    }
                }
                "photo-received" => {
                    self.reload_devices(cx);
                    if let Some(id) = payload
                        .as_object()
                        .and_then(|o| o.get("id"))
                        .and_then(|v| v.as_str())
                    {
                        if self.sync_ui.view_only_fetching.as_deref() == Some(id) {
                            self.sync_ui.view_only_fetching = None;
                            self.sync_ui.status = format!("Received original for {id}");
                        }
                    }
                    self.reload_library_photos(cx);
                }
                // `webrtc-state` is handled by the typed SyncState event.
                _ => {}
            },
            _ => {}
        }
        cx.notify();
    }

    fn start_sync_host(&mut self, cx: &mut Context<Self>) {
        if self.sync_ui.hosting {
            return;
        }
        self.sync_ui.hosting = true;
        self.sync_ui.error = None;
        cx.notify();

        let weak = cx.entity().downgrade();
        let session = self.sync_session.clone();
        let handle = self.sync_handle.clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<RuntimeResult<LanHostInfo>>();
        handle.spawn(async move {
            let result = session.start_lan_host().await;
            let _ = tx.send(result);
        });

        cx.spawn(move |_, cx: &mut AsyncApp| {
            let cx = cx.clone();
            async move {
                let Some(result) = rx.recv().await else {
                    return;
                };
                let _ = cx.update(|app| {
                    if let Some(entity) = weak.upgrade() {
                        entity.update(app, |state, cx| {
                            state.sync_ui.hosting = false;
                            match result {
                                Ok(info) => {
                                    state.sync_ui.host_info = Some(info.clone());
                                    state.device_dialog = Some(DeviceDialog::Host { info });
                                    state.sync_ui.error = None;
                                }
                                Err(error) => {
                                    state.sync_ui.error = Some(error.to_string());
                                    state.device_dialog = None;
                                }
                            }
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    fn start_discovery(&mut self, cx: &mut Context<Self>) {
        if self.sync_ui.scanning {
            return;
        }
        self.sync_ui.scanning = true;
        self.sync_ui.error = None;
        cx.notify();

        let weak = cx.entity().downgrade();
        let session = self.sync_session.clone();
        let handle = self.sync_handle.clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<RuntimeResult<Vec<(String, String)>>>();
        handle.spawn(async move {
            let result = session.discover_lan_hosts(3).await.map(|hosts| {
                hosts
                    .into_iter()
                    .map(|host| {
                        let label = if host.name.trim().is_empty() {
                            host.ip.clone()
                        } else {
                            format!("{} ({})", host.name, host.ip)
                        };
                        (format!("ws://{}:{}", host.ip, host.port), label)
                    })
                    .collect::<Vec<_>>()
            });
            let _ = tx.send(result);
        });

        cx.spawn(move |_, cx: &mut AsyncApp| {
            let cx = cx.clone();
            async move {
                let Some(result) = rx.recv().await else {
                    return;
                };
                let _ = cx.update(|app| {
                    if let Some(entity) = weak.upgrade() {
                        entity.update(app, |state, cx| {
                            state.sync_ui.scanning = false;
                            match result {
                                Ok(hosts) => state.sync_ui.discovered_hosts = hosts,
                                Err(error) => state.sync_ui.error = Some(error.to_string()),
                            }
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    fn open_join_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| TextInput::new(window, cx));
        self.device_dialog = Some(DeviceDialog::Join {
            phrase: field,
            hosts: self.sync_ui.discovered_hosts.clone(),
        });
        self.sync_ui.error = None;
        self.start_discovery(cx);
        cx.notify();
    }

    fn join_with_passphrase(&mut self, phrase: &str, cx: &mut Context<Self>) {
        let phrase = phrase.trim();
        if phrase.is_empty() {
            self.sync_ui.error = Some(i18n::text(cx, "gpu.name_required", &[]).to_string());
            cx.notify();
            return;
        }
        // Prefer a discovered host URL if available; otherwise try the default LAN signaling port.
        let signaling_url = self
            .sync_ui
            .discovered_hosts
            .first()
            .map(|(url, _)| url.clone())
            .unwrap_or_else(|| "ws://127.0.0.1:34801".to_string());
        self.sync_ui.joining = true;
        self.sync_ui.error = None;
        cx.notify();

        let weak = cx.entity().downgrade();
        let session = self.sync_session.clone();
        let handle = self.sync_handle.clone();
        let phrase = phrase.to_string();
        let (tx, mut rx) = mpsc::unbounded_channel::<RuntimeResult<()>>();
        handle.spawn(async move {
            let result = session.join_with_passphrase(&phrase, &signaling_url);
            let _ = tx.send(result);
        });
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let cx = cx.clone();
            async move {
                let Some(result) = rx.recv().await else {
                    return;
                };
                let _ = cx.update(|app| {
                    if let Some(entity) = weak.upgrade() {
                        entity.update(app, |state, cx| {
                            state.sync_ui.joining = false;
                            if let Err(error) = result {
                                state.sync_ui.error = Some(error.to_string());
                            } else {
                                state.device_dialog = None;
                            }
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    fn request_sync_now(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.sync_session.request_start_sync() {
            self.sync_ui.error = Some(error.to_string());
        }
        cx.notify();
    }

    fn enter_view_only_mode(&mut self, cx: &mut Context<Self>) {
        self.sync_ui.error = None;
        self.sync_ui.view_only_loading = true;
        cx.notify();
        if let Err(error) = self.sync_session.enter_view_only() {
            self.sync_ui.error = Some(error.to_string());
            self.sync_ui.view_only_loading = false;
            cx.notify();
        }
    }

    fn exit_view_only_mode(&mut self, cx: &mut Context<Self>) {
        siegu_core::view_only::state().reset_session();
        self.sync_ui.view_only_active = false;
        self.sync_ui.view_only_loading = false;
        self.sync_ui.view_only_fetching = None;
        self.sync_ui.view_only_photos.clear();
        cx.notify();
    }

    fn fetch_view_only_original(&mut self, id: &str, cx: &mut Context<Self>) {
        self.sync_ui.error = None;
        self.sync_ui.view_only_fetching = Some(id.to_string());
        cx.notify();
        if let Err(error) = self.sync_session.fetch_original(id) {
            self.sync_ui.error = Some(error.to_string());
            self.sync_ui.view_only_fetching = None;
            cx.notify();
        }
    }

    fn stop_sync(&mut self, cx: &mut Context<Self>) {
        // Closing a dialog or navigating away must not do this: only this
        // explicit action tears down the runtime-owned WebRTC session.
        self.sync_session.stop();
        self.sync_ui = SyncUiState {
            connection: SyncConnection::Offline,
            status: "Disconnected".to_string(),
            ..SyncUiState::default()
        };
        self.device_dialog = None;
        cx.notify();
    }

    fn reload_devices(&mut self, cx: &mut Context<Self>) {
        match Services::with_config_dir(default_config_dir())
            .devices()
            .list()
        {
            Ok(devices) => {
                self.devices = devices;
                self.device_error = None;
            }
            Err(error) => self.device_error = Some(error.to_string()),
        }
        cx.notify();
    }

    fn rename_device(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        match Services::with_config_dir(default_config_dir())
            .devices()
            .rename(id, name)
        {
            Ok(()) => self.reload_devices(cx),
            Err(error) => {
                self.device_error = Some(error.to_string());
                cx.notify();
            }
        }
    }

    fn remove_device(&mut self, id: &str, cx: &mut Context<Self>) {
        match Services::with_config_dir(default_config_dir())
            .devices()
            .remove(id)
        {
            Ok(()) => self.reload_devices(cx),
            Err(error) => {
                self.device_error = Some(error.to_string());
                cx.notify();
            }
        }
    }

    /// Shared cleanup after a person rename or merge: reload every local view
    /// that can hold the old id and drop any open drill-down built from it.
    fn finish_person_change(&mut self, cx: &mut Context<Self>) {
        self.person_dialog = None;
        self.drill_down = None;
        self.selected_photo = None;
        self.viewer_override = None;
        self.refresh_data();
        cx.notify();
    }

    fn rename_person(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if dir.join("siegu.db").exists() {
            let _ = Services::with_config_dir(dir)
                .people()
                .rename(id, name.trim());
            self.finish_person_change(cx);
        }
    }

    fn merge_person(&mut self, from_id: &str, to_id: &str, cx: &mut Context<Self>) {
        if from_id == to_id {
            return;
        }
        let dir = default_config_dir();
        if dir.join("siegu.db").exists() {
            let _ = Services::with_config_dir(dir)
                .people()
                .merge(from_id, to_id);
            self.finish_person_change(cx);
        }
    }

    /// Apply a local collection write. `close_dialog` is false for the add
    /// picker so a photo can be filed into several collections in one pass;
    /// `reset_views` drops drill-downs that may still hold the old identity.
    fn apply_album_result(
        &mut self,
        result: Result<(), String>,
        notice: Option<String>,
        cx: &mut Context<Self>,
        close_dialog: bool,
        reset_views: bool,
    ) {
        match result {
            Ok(()) => {
                if reset_views {
                    self.drill_down = None;
                    self.selected_photo = None;
                    self.viewer_override = None;
                }
                if close_dialog {
                    self.album_dialog = None;
                }
                self.album_error = None;
                self.album_notice = notice;
                self.refresh_data();
            }
            Err(error) => {
                self.album_error = Some(error);
                self.album_notice = None;
            }
        }
        cx.notify();
    }

    fn create_album(&mut self, name: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let result = Services::with_config_dir(dir)
            .albums()
            .create(name)
            .map(|_| ())
            .map_err(|error| error.to_string());
        let notice = Some(i18n::text(cx, "albums.created", &[]).to_string());
        self.apply_album_result(result, notice, cx, true, true);
    }

    /// Persist the current search as a smart album. The rule is captured when
    /// the dialog opens, so changing filters while typing does not silently
    /// change what will be saved.
    fn save_smart_album(&mut self, name: &str, rule: &PhotoFilter, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let result = Services::with_config_dir(dir)
            .albums()
            .create_smart(name, rule, "smart")
            .map(|_| ())
            .map_err(|error| error.to_string());
        let notice = Some(i18n::text(cx, "albums.created", &[]).to_string());
        self.apply_album_result(result, notice, cx, true, true);
    }

    /// Save the current filters back to the rule of the smart album opened from
    /// Collections. The saved rule uses the same query/videos/favorite folding
    /// as the create flow so an edited album keeps the full search state.
    fn update_smart_album(&mut self, id: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let rule = self.current_smart_album_rule();
        let result = Services::with_config_dir(dir)
            .albums()
            .update_rule(id, &rule)
            .map_err(|error| error.to_string());
        let notice = Some(i18n::text(cx, "albums.rules_updated", &[]).to_string());
        self.editing_smart_album = None;
        self.apply_album_result(result, notice, cx, true, true);
    }

    /// Load a smart album's persisted rule into the Library filters and switch
    /// to it, mirroring the Vue "Edit rules" flow.
    fn edit_smart_album_rule(&mut self, id: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let albums = Services::with_config_dir(dir).albums();
        let Some(album) = albums.by_id(id).ok().flatten() else {
            return;
        };
        let Some(rule_json) = album.rule.clone() else {
            return;
        };
        let Ok(rule) = albums.parse_rule(&rule_json) else {
            self.album_error = Some(i18n::text(cx, "albums.rules_invalid", &[]).to_string());
            cx.notify();
            return;
        };
        self.search_filters = SearchFilterState::from_filter(&rule);
        self.search_query = rule.query.clone().unwrap_or_default();
        self.favorites_only = rule.favorite;
        self.videos_only = rule.videos.unwrap_or(false);
        self.editing_smart_album = Some(id.to_string());
        self.section = Section::Library;
        self.drill_down = None;
        self.viewer_override = None;
        self.trash_open = false;
        self.album_error = None;
        self.album_notice = None;
        self.sync_filter_inputs(cx);
        self.reload_library_photos(cx);
        cx.notify();
    }

    /// Re-show trips the user previously dismissed. This only clears the local
    /// dismissal markers; trip albums are recalculated from photo locations.
    fn restore_dismissed_trips(&mut self, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if dir.join("siegu.db").exists() {
            let _ = Services::with_config_dir(dir)
                .albums()
                .clear_dismissed_trips();
        }
        self.refresh_data();
        self.album_error = None;
        self.album_notice = Some(i18n::text(cx, "albums.trips_restored", &[]).to_string());
        cx.notify();
    }

    fn rename_album(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let result = Services::with_config_dir(dir)
            .albums()
            .rename(id, name)
            .map_err(|error| error.to_string());
        let notice = Some(i18n::text(cx, "albums.renamed", &[]).to_string());
        self.apply_album_result(result, notice, cx, true, true);
    }

    fn delete_album(&mut self, id: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let result = Services::with_config_dir(dir)
            .albums()
            .delete(id)
            .map_err(|error| error.to_string());
        let notice = Some(i18n::text(cx, "albums.deleted", &[]).to_string());
        self.apply_album_result(result, notice, cx, true, true);
    }

    fn add_photo_to_album(
        &mut self,
        album_id: &str,
        album_name: &str,
        photo_id: &str,
        cx: &mut Context<Self>,
    ) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let result = Services::with_config_dir(dir)
            .albums()
            .add_items(album_id, &[photo_id.to_string()])
            .map_err(|error| error.to_string());
        let notice =
            Some(i18n::text(cx, "albums.added_to_album", &[("album", album_name)]).to_string());
        self.apply_album_result(result, notice, cx, false, false);
    }

    fn create_album_and_add_photo(&mut self, name: &str, photo_id: &str, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        if !dir.join("siegu.db").exists() {
            return;
        }
        let albums = Services::with_config_dir(dir).albums();
        let result = albums
            .create(name)
            .and_then(|album| {
                albums.add_items(&album.id, &[photo_id.to_string()])?;
                Ok(())
            })
            .map_err(|error| error.to_string());
        let notice = Some(i18n::text(cx, "albums.added_to_album", &[("album", name)]).to_string());
        self.apply_album_result(result, notice, cx, true, false);
    }

    fn devices_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let weak_reload = cx.entity().downgrade();
        let weak_host = cx.entity().downgrade();
        let weak_join = cx.entity().downgrade();
        let weak_disconnect = cx.entity().downgrade();
        let host_label = if self.sync_ui.hosting {
            i18n::text(cx, "connect.joining", &[])
        } else {
            i18n::text(cx, "connect.host", &[])
        };
        let mut toolbar = div().flex().flex_wrap().items_center().gap_3().child(
            Button::new("devices-reload", i18n::text(cx, "sync.refresh", &[]))
                .icon(IconName::RefreshCw)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_reload.upgrade() {
                        entity.update(app, |state, cx| state.reload_devices(cx));
                    }
                }),
        );
        toolbar = toolbar.child(
            Button::new("devices-host", host_label)
                .icon(IconName::Globe)
                .primary()
                .disabled(self.sync_ui.hosting || self.sync_ui.joining)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_host.upgrade() {
                        entity.update(app, |state, cx| state.start_sync_host(cx));
                    }
                }),
        );
        toolbar = toolbar.child(
            Button::new("devices-join", i18n::text(cx, "connect.join", &[]))
                .icon(IconName::Link)
                .disabled(self.sync_ui.hosting || self.sync_ui.joining)
                .on_click(move |_, window, app| {
                    if let Some(entity) = weak_join.upgrade() {
                        entity.update(app, |state, cx| state.open_join_dialog(window, cx));
                    }
                }),
        );
        if self.sync_ui.is_active() {
            toolbar = toolbar.child(
                Button::new(
                    "devices-disconnect",
                    i18n::text(cx, "devices.disconnect", &[]),
                )
                .icon(IconName::X)
                .variant(ButtonVariant::Danger)
                .on_click(move |_, _, app| {
                    if let Some(entity) = weak_disconnect.upgrade() {
                        entity.update(app, |state, cx| state.stop_sync(cx));
                    }
                }),
            );
        }

        let weak_dismiss = cx.entity().downgrade();
        let device_error = self.device_error.as_ref().map(|message| {
            Banner::new("devices-error", Severity::Danger, message.clone())
                .action(i18n::text(cx, "common.close", &[]), move |_, cx| {
                    if let Some(entity) = weak_dismiss.upgrade() {
                        entity.update(cx, |state, cx| {
                            state.device_error = None;
                            cx.notify();
                        });
                    }
                })
                .into_any_element()
        });
        let weak_dismiss_sync = cx.entity().downgrade();
        let sync_error = self.sync_ui.error.as_ref().map(|message| {
            Banner::new("devices-sync-error", Severity::Danger, message.clone())
                .action(i18n::text(cx, "common.close", &[]), move |_, cx| {
                    if let Some(entity) = weak_dismiss_sync.upgrade() {
                        entity.update(cx, |state, cx| {
                            state.sync_ui.error = None;
                            cx.notify();
                        });
                    }
                })
                .into_any_element()
        });

        // View-only controls (when connected to a peer)
        let mut view_only_panel = div().flex().flex_col().gap_3();
        if self.sync_ui.connection == SyncConnection::Connected {
            let theme = cx.theme();
            if !self.sync_ui.view_only_active {
                let weak_view = cx.entity().downgrade();
                let label = if self.sync_ui.view_only_loading {
                    i18n::text(cx, "connect.view_only_loading", &[])
                } else {
                    i18n::text(cx, "connect.view_only", &[])
                };
                let mut panel = div()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(theme.colors.border)
                    .bg(theme.colors.surface)
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(Paragraph::new(i18n::text(
                        cx,
                        "devices.sync_description",
                        &[],
                    )))
                    .child(
                        Button::new("devices-view-only", label)
                            .icon(IconName::Eye)
                            .disabled(self.sync_ui.view_only_loading)
                            .on_click(move |_, _, app| {
                                if let Some(entity) = weak_view.upgrade() {
                                    entity.update(app, |state, cx| state.enter_view_only_mode(cx));
                                }
                            }),
                    );
                if self.sync_ui.media_server_port == 0 {
                    panel = panel.child(Paragraph::new(
                        "Media server not ready (thumbnails may be unavailable).",
                    ));
                }
                view_only_panel = view_only_panel.child(panel);
            } else {
                let weak_exit = cx.entity().downgrade();
                view_only_panel = view_only_panel.child(
                    div()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(theme.colors.border)
                        .bg(theme.colors.surface)
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(Heading::h3(i18n::text(cx, "connect.view_only", &[])))
                        .child(
                            Button::new(
                                "devices-exit-view-only",
                                i18n::text(cx, "connect.view_only_exit", &[]),
                            )
                            .on_click(move |_, _, app| {
                                if let Some(entity) = weak_exit.upgrade() {
                                    entity.update(app, |state, cx| state.exit_view_only_mode(cx));
                                }
                            }),
                        )
                        .child(Paragraph::new(i18n::text(
                            cx,
                            "connect.view_only_count",
                            &[("count", &self.sync_ui.view_only_photos.len().to_string())],
                        )))
                        .child(if self.sync_ui.view_only_photos.is_empty() {
                            Paragraph::new(i18n::text(cx, "connect.view_only_empty", &[]))
                                .into_any_element()
                        } else {
                            div().into_any_element()
                        })
                        .children(
                            (!self.sync_ui.status.is_empty())
                                .then(|| Paragraph::new(self.sync_ui.status.clone())),
                        ),
                );

                let port = self.sync_ui.media_server_port;
                for (idx, photo) in self
                    .sync_ui
                    .view_only_photos
                    .iter()
                    .take(80)
                    .cloned()
                    .enumerate()
                {
                    let weak_fetch = cx.entity().downgrade();
                    let id = photo.id.clone();
                    let created = if photo.created.is_empty() {
                        "—".to_string()
                    } else {
                        photo.created.clone()
                    };
                    let thumb_src = if port > 0 {
                        let url = format!(
                            "http://127.0.0.1:{port}/remote/thumb:{}",
                            urlencoding::encode(&photo.id)
                        );
                        Some(ImageSource::from(url.clone()))
                    } else {
                        None
                    };
                    let fetching = self.sync_ui.view_only_fetching.as_deref() == Some(id.as_str());
                    let btn_label = if fetching {
                        "Fetching…"
                    } else {
                        "Fetch original"
                    };
                    view_only_panel = view_only_panel.child(
                        div()
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(theme.colors.border)
                            .bg(theme.colors.surface)
                            .p_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(if let Some(src) = thumb_src {
                                div()
                                    .w(px(64.0))
                                    .h(px(64.0))
                                    .rounded(px(6.0))
                                    .overflow_hidden()
                                    .child(
                                        ElyImage::new(("view-only-thumb", idx), src).into_element(),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .w(px(64.0))
                                    .h(px(64.0))
                                    .rounded(px(6.0))
                                    .bg(theme.colors.hover)
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Paragraph::new(format!(
                                        "#{} {}",
                                        idx + 1,
                                        &id[..id.len().min(8)]
                                    )))
                                    .child(Paragraph::new(created)),
                            )
                            .child(
                                Button::new(("view-only-fetch", idx), btn_label)
                                    .disabled(fetching)
                                    .on_click(move |_, _, app| {
                                        if let Some(entity) = weak_fetch.upgrade() {
                                            entity.update(app, |state, cx| {
                                                state.fetch_view_only_original(&id, cx);
                                            });
                                        }
                                    }),
                            ),
                    );
                }
            }
        }

        if self.devices.is_empty() {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .gap_4()
                .child(toolbar)
                .children(device_error)
                .children(sync_error)
                .child(view_only_panel)
                .child(empty_state(
                    &i18n::text(cx, "devices.no_devices", &[]),
                    &i18n::text(cx, "devices.no_devices_desc", &[]),
                ))
                .into_any_element();
        }

        let mut cards = div().flex().flex_wrap().gap_3();
        for (idx, device) in self.devices.iter().enumerate() {
            cards = cards.child(self.device_card(device, idx, cx));
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap_4()
            .child(toolbar)
            .children(device_error)
            .children(sync_error)
            .child(view_only_panel)
            .child(cards)
            .into_any_element()
    }

    fn device_card(&self, device: &DeviceInfo, idx: usize, cx: &mut Context<Self>) -> AnyElement {
        let sync_status = self.sync_status_label(cx);
        let theme = cx.theme();
        let (status_severity, status_label) = if device.host {
            (
                Severity::Success,
                i18n::text(cx, "devices.this_device", &[]),
            )
        } else {
            match self.sync_ui.connection {
                SyncConnection::Connected => (
                    Severity::Success,
                    i18n::text(cx, "devices.status_connected", &[]),
                ),
                SyncConnection::Offline => (
                    Severity::Danger,
                    i18n::text(cx, "devices.status_offline", &[]),
                ),
                SyncConnection::Idle => {
                    (Severity::Info, i18n::text(cx, "devices.status_idle", &[]))
                }
            }
        };
        let system = if device.os.trim().is_empty() {
            "—".to_string()
        } else {
            device.os.clone()
        };
        let photos = effective_count(device.remote_photo_count, device.photo_count);
        let videos = effective_count(device.remote_video_count, device.video_count);
        let percent = storage_percent(device.storage_used, device.storage_capacity);
        let over_quota = is_storage_over_quota(device.storage_used, device.storage_capacity);
        let storage_severity = if over_quota {
            Severity::Danger
        } else {
            storage_severity(percent)
        };
        let percent_label = if over_quota {
            i18n::text(cx, "devices.storage_over_quota", &[])
        } else {
            SharedString::from(format!("{percent}%"))
        };
        let storage_label = if device.storage_capacity > 0 {
            format!(
                "{} / {}",
                human_bytes(device.storage_used),
                human_bytes(device.storage_capacity)
            )
        } else {
            "—".to_string()
        };

        let sync_actions = if device.host {
            div()
        } else if self.sync_ui.syncing {
            let fraction = (self.sync_ui.progress.percent / 100.0).clamp(0.0, 1.0);
            let count = (self.sync_ui.progress.items_total > 0).then(|| {
                Paragraph::new(format!(
                    "{}/{}",
                    self.sync_ui.progress.items_completed, self.sync_ui.progress.items_total
                ))
            });
            div()
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(Paragraph::new(sync_status))
                        .children(count),
                )
                .child(ProgressBar::new(
                    ("device-sync-progress", idx),
                    fraction as f32,
                ))
        } else {
            let weak_sync = cx.entity().downgrade();
            let weak_reconnect = cx.entity().downgrade();
            match self.sync_ui.connection {
                SyncConnection::Connected => div().child(
                    Button::new(
                        ("device-sync-now", idx),
                        i18n::text(cx, "devices.sync_now", &[]),
                    )
                    .icon(IconName::RefreshCw)
                    .primary()
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_sync.upgrade() {
                            entity.update(app, |state, cx| state.request_sync_now(cx));
                        }
                    }),
                ),
                SyncConnection::Offline => div().child(
                    Button::new(
                        ("device-reconnect", idx),
                        i18n::text(cx, "devices.reconnect", &[]),
                    )
                    .icon(IconName::RefreshCw)
                    .disabled(self.sync_ui.hosting)
                    .on_click(move |_, _, app| {
                        if let Some(entity) = weak_reconnect.upgrade() {
                            entity.update(app, |state, cx| state.start_sync_host(cx));
                        }
                    }),
                ),
                SyncConnection::Idle => div().child(
                    div()
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme.colors.success)
                        .px_2()
                        .py_1()
                        .child(Paragraph::new(i18n::text(cx, "devices.online", &[]))),
                ),
            }
        };

        let mut actions = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_full()
                    .border_1()
                    .border_color(theme.colors.border)
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .size(px(8.0))
                            .rounded_full()
                            .bg(status_severity.color(&theme.colors)),
                    )
                    .child(Paragraph::new(status_label)),
            )
            .child(sync_actions);

        if !device.host {
            let weak_rename = cx.entity().downgrade();
            let rename_id = device.id.clone();
            let rename_title = device.title.clone();
            let rename = Button::new(
                ("device-rename", idx),
                i18n::text(cx, "devices.rename_device", &[]),
            )
            .icon(IconName::Pencil)
            .on_click(move |_, window, app| {
                if let Some(entity) = weak_rename.upgrade() {
                    let id = rename_id.clone();
                    let title = rename_title.clone();
                    entity.update(app, |state, cx| {
                        let field = cx.new(|cx| TextInput::new(window, cx));
                        field.update(cx, |input, cx| input.set_text(title, cx));
                        state.device_dialog = Some(DeviceDialog::Rename { id, field });
                        state.device_error = None;
                        cx.notify();
                    });
                }
            });

            let weak_remove = cx.entity().downgrade();
            let remove_id = device.id.clone();
            let remove_title = device.title.clone();
            let remove = Button::new(
                ("device-remove", idx),
                i18n::text(cx, "devices.remove_device", &[]),
            )
            .icon(IconName::Trash2)
            .variant(ButtonVariant::Ghost)
            .on_click(move |_, _, app| {
                if let Some(entity) = weak_remove.upgrade() {
                    let id = remove_id.clone();
                    let title = remove_title.clone();
                    entity.update(app, |state, cx| {
                        state.device_dialog = Some(DeviceDialog::Remove { id, title });
                        state.device_error = None;
                        cx.notify();
                    });
                }
            });
            actions = actions.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(rename)
                    .child(remove),
            );
        }

        div()
            .id(("device-card", idx))
            .w(px(320.0))
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(12.0))
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(40.0))
                            .rounded(px(10.0))
                            .bg(theme.colors.hover)
                            .child(Icon::new(device_icon(device))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(Heading::h4(device.title.clone()))
                            .child(Paragraph::new(format!(
                                "{} {}",
                                i18n::text(cx, "devices.system", &[]),
                                system
                            ))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Paragraph::new(format!(
                        "{} {}",
                        i18n::text(cx, "media.label_photos", &[]),
                        photos
                    )))
                    .child(Paragraph::new(format!(
                        "{} {}",
                        i18n::text(cx, "media.label_videos", &[]),
                        videos
                    )))
                    .child(Paragraph::new(format!(
                        "{} {}",
                        i18n::text(cx, "devices.storage", &[]),
                        storage_label
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Paragraph::new(percent_label))
                    .child(
                        div()
                            .relative()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(theme.colors.sunken)
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(percent as f32 / 100.0))
                                    .bg(storage_severity.color(&theme.colors)),
                            ),
                    ),
            )
            .child(actions)
            .into_any_element()
    }

    fn device_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(dialog) = self.device_dialog.clone() else {
            return Vec::new();
        };
        let weak_close = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut App| {
            if let Some(entity) = weak_close.upgrade() {
                entity.update(cx, |state, cx| {
                    state.device_dialog = None;
                    state.device_error = None;
                    cx.notify();
                });
            }
        };

        match dialog {
            DeviceDialog::Host { info } => {
                let weak_stop = cx.entity().downgrade();
                let passphrase = info.passphrase.join(" ");
                let address = format!("{}:{}", info.ip, info.port);
                let disconnect_label = i18n::text(cx, "devices.disconnect", &[]);
                let close_label = i18n::text(cx, "common.close", &[]);
                vec![Dialog::new(
                    "device-host",
                    i18n::text(cx, "connect.link_device_title", &[]),
                    close,
                )
                .detail(i18n::text(cx, "connect.host_instructions", &[]))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(Paragraph::new(i18n::text(cx, "connect.manual_phrase", &[])))
                        .child(Paragraph::new(passphrase))
                        .child(Paragraph::new(i18n::text(
                            cx,
                            "connect.device_on_network",
                            &[],
                        )))
                        .child(Paragraph::new(address))
                        .child(Paragraph::new(i18n::text(
                            cx,
                            "connect.waiting_for_partner",
                            &[],
                        ))),
                )
                .action(move |_| {
                    Button::new("device-host-disconnect", disconnect_label)
                        .variant(ButtonVariant::Danger)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_stop.upgrade() {
                                entity.update(app, |state, cx| state.stop_sync(cx));
                            }
                        })
                })
                .action(|close| {
                    Button::new("device-host-close", close_label)
                        .on_click(move |_, window, app| close(window, app))
                })
                .into_any_element()]
            }
            DeviceDialog::Join { phrase, hosts } => {
                let weak_join = cx.entity().downgrade();
                let weak_refresh = cx.entity().downgrade();
                let label = i18n::text(cx, "connect.manual_phrase", &[]);
                let join_label = if self.sync_ui.joining {
                    i18n::text(cx, "connect.joining", &[])
                } else {
                    i18n::text(cx, "connect.link_device_button", &[])
                };
                let refresh_label = i18n::text(cx, "sync.refresh", &[]);
                let scanning = self.sync_ui.scanning;
                let joining = self.sync_ui.joining;
                let host_lines = if hosts.is_empty() {
                    vec![
                        Paragraph::new(i18n::text(cx, "connect.searching_network", &[]))
                            .into_any_element(),
                    ]
                } else {
                    hosts
                        .iter()
                        .map(|(_, host_label)| {
                            Paragraph::new(host_label.clone()).into_any_element()
                        })
                        .collect()
                };
                vec![Dialog::new(
                    "device-join",
                    i18n::text(cx, "connect.link_device_title", &[]),
                    close,
                )
                .detail(i18n::text(cx, "connect.join_desc", &[]))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(Paragraph::new(label))
                        .child(phrase.clone())
                        .child(Paragraph::new(i18n::text(cx, "connect.select_device", &[])))
                        .children(host_lines),
                )
                .action(move |_| {
                    Button::new("device-join-refresh", refresh_label)
                        .icon(IconName::RefreshCw)
                        .disabled(scanning)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_refresh.upgrade() {
                                entity.update(app, |state, cx| state.start_discovery(cx));
                            }
                        })
                })
                .action(move |_| {
                    let phrase = phrase.clone();
                    Button::new("device-join-submit", join_label)
                        .primary()
                        .disabled(joining)
                        .on_click(move |_, _, app| {
                            if let Some(entity) = weak_join.upgrade() {
                                entity.update(app, |state, cx| {
                                    let phrase_text = phrase.read(cx).text().to_string();
                                    state.join_with_passphrase(&phrase_text, cx);
                                });
                            }
                        })
                })
                .into_any_element()]
            }
            DeviceDialog::Rename { id, field } => {
                let weak_submit = cx.entity().downgrade();
                let submit_id = id.clone();
                let name_required = i18n::text(cx, "gpu.name_required", &[]);
                vec![PromptDialog::new(
                    format!("device-rename-{id}"),
                    i18n::text(cx, "devices.rename_device_title", &[]),
                    &field,
                    close,
                )
                .label(i18n::text(cx, "devices.device_name", &[]))
                .submit(i18n::text(cx, "common.save", &[]))
                .check(move |text| {
                    if text.trim().is_empty() {
                        Err(name_required.clone())
                    } else {
                        Ok(())
                    }
                })
                .on_submit(move |text, _, app| {
                    if let Some(entity) = weak_submit.upgrade() {
                        let id = submit_id.clone();
                        entity.update(app, |state, cx| state.rename_device(&id, text, cx));
                    }
                })
                .into_any_element()]
            }
            DeviceDialog::Remove { id, title } => {
                let weak_confirm = cx.entity().downgrade();
                let confirm_id = id.clone();
                let message = i18n::text(
                    cx,
                    "devices.remove_device_confirm",
                    &[("name", title.as_str())],
                );
                vec![ConfirmDialog::new(
                    format!("device-remove-{id}"),
                    i18n::text(cx, "devices.remove_device_title", &[]),
                    message,
                    close,
                )
                .confirm(i18n::text(cx, "common.remove", &[]))
                .destructive()
                .on_confirm(move |_, app| {
                    if let Some(entity) = weak_confirm.upgrade() {
                        let id = confirm_id.clone();
                        entity.update(app, |state, cx| state.remove_device(&id, cx));
                    }
                })
                .into_any_element()]
            }
        }
    }

    fn person_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(dialog) = self.person_dialog.clone() else {
            return Vec::new();
        };
        let weak_close = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut App| {
            if let Some(entity) = weak_close.upgrade() {
                entity.update(cx, |state, cx| {
                    state.person_dialog = None;
                    cx.notify();
                });
            }
        };

        match dialog {
            PersonDialog::Rename { id, field } => {
                let name = self
                    .data
                    .people
                    .iter()
                    .find(|entry| entry.person.id == id)
                    .map(|entry| entry.person.name.clone())
                    .unwrap_or_default();
                let unnamed = i18n::text(cx, "search.unnamed_faces", &[]);
                let display_name = person_display_name(&name, &unnamed);
                let name_required = i18n::text(cx, "gpu.name_required", &[]);
                let weak_submit = cx.entity().downgrade();
                let submit_id = id.clone();
                vec![PromptDialog::new(
                    format!("person-rename-{id}"),
                    i18n::text(cx, "people.rename", &[]),
                    &field,
                    close,
                )
                .label(i18n::text(
                    cx,
                    "people.new_name_for",
                    &[("name", display_name.as_str())],
                ))
                .submit(i18n::text(cx, "people.update_name", &[]))
                .check(move |text| {
                    if text.trim().is_empty() {
                        Err(name_required.clone())
                    } else {
                        Ok(())
                    }
                })
                .on_submit(move |text, _, app| {
                    if let Some(entity) = weak_submit.upgrade() {
                        let id = submit_id.clone();
                        let name = text.trim().to_string();
                        entity.update(app, |state, cx| state.rename_person(&id, &name, cx));
                    }
                })
                .into_any_element()]
            }
            PersonDialog::Merge { id, target_id } => {
                let name = self
                    .data
                    .people
                    .iter()
                    .find(|entry| entry.person.id == id)
                    .map(|entry| entry.person.name.clone())
                    .unwrap_or_default();
                let unnamed = i18n::text(cx, "search.unnamed_faces", &[]);
                let display_name = person_display_name(&name, &unnamed);
                let choices = person_option_rows(
                    self.data.people.iter().map(|entry| &entry.person),
                    &id,
                    &unnamed,
                )
                .into_iter()
                .map(|(value, label)| Choice::new(value, label))
                .collect::<Vec<_>>();
                let weak_target = cx.entity().downgrade();
                let select = Select::new("person-merge-target", choices)
                    .label(i18n::text(cx, "people.target_profile", &[]))
                    .selected(target_id.clone().unwrap_or_default())
                    .on_change(move |value, _, app| {
                        let target = (!value.is_empty()).then(|| value.to_string());
                        if let Some(entity) = weak_target.upgrade() {
                            entity.update(app, |state, cx| {
                                if let Some(PersonDialog::Merge { target_id, .. }) =
                                    &mut state.person_dialog
                                {
                                    *target_id = target;
                                    cx.notify();
                                }
                            });
                        }
                    });

                let weak_confirm = cx.entity().downgrade();
                let from_id = id.clone();
                let confirm_target = target_id.clone();
                let cancel_label = i18n::text(cx, "common.cancel", &[]);
                let confirm_label = i18n::text(cx, "people.confirm_merge", &[]);
                vec![Dialog::new(
                    format!("person-merge-{id}"),
                    i18n::text(cx, "people.merge", &[]),
                    close,
                )
                .detail(i18n::text(
                    cx,
                    "people.merge_desc",
                    &[("name", display_name.as_str())],
                ))
                .child(select)
                .action(move |close| {
                    let label = cancel_label.clone();
                    Button::new("person-merge-cancel", label)
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, window, app| close(window, app))
                })
                .action(move |close| {
                    Button::new("person-merge-confirm", confirm_label)
                        .disabled(confirm_target.is_none())
                        .on_click(move |_, window, app| {
                            close(window, app);
                            let Some(to_id) = confirm_target.clone() else {
                                return;
                            };
                            if let Some(entity) = weak_confirm.upgrade() {
                                let from_id = from_id.clone();
                                entity.update(app, |state, cx| {
                                    state.merge_person(&from_id, &to_id, cx);
                                });
                            }
                        })
                })
                .into_any_element()]
            }
        }
    }

    fn album_dialogs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let Some(dialog) = self.album_dialog.clone() else {
            return Vec::new();
        };
        let weak_close = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut App| {
            if let Some(entity) = weak_close.upgrade() {
                entity.update(cx, |state, cx| {
                    state.album_dialog = None;
                    state.album_error = None;
                    state.album_notice = None;
                    cx.notify();
                });
            }
        };

        match dialog {
            AlbumDialog::Create { field } => {
                let weak_submit = cx.entity().downgrade();
                let name_required = i18n::text(cx, "albums.name_required", &[]);
                vec![PromptDialog::new(
                    "album-create",
                    i18n::text(cx, "albums.new_album", &[]),
                    &field,
                    close,
                )
                .label(i18n::text(cx, "albums.create_hint", &[]))
                .submit(i18n::text(cx, "common.create", &[]))
                .check(move |text| {
                    if text.trim().is_empty() {
                        Err(name_required.clone())
                    } else {
                        Ok(())
                    }
                })
                .on_submit(move |text, _, app| {
                    if let Some(entity) = weak_submit.upgrade() {
                        let name = text.trim().to_string();
                        entity.update(app, |state, cx| state.create_album(&name, cx));
                    }
                })
                .into_any_element()]
            }
            AlbumDialog::CreateSmart { field, rule } => {
                let weak_submit = cx.entity().downgrade();
                let name_required = i18n::text(cx, "albums.name_required", &[]);
                vec![PromptDialog::new(
                    "album-smart-create",
                    i18n::text(cx, "search.save_as_album", &[]),
                    &field,
                    close,
                )
                .label(i18n::text(cx, "search.save_as_album_hint", &[]))
                .submit(i18n::text(cx, "common.create", &[]))
                .check(move |text| {
                    if text.trim().is_empty() {
                        Err(name_required.clone())
                    } else {
                        Ok(())
                    }
                })
                .on_submit(move |text, _, app| {
                    if let Some(entity) = weak_submit.upgrade() {
                        let name = text.trim().to_string();
                        let rule = rule.clone();
                        entity.update(app, |state, cx| state.save_smart_album(&name, &rule, cx));
                    }
                })
                .into_any_element()]
            }
            AlbumDialog::Rename { id, field } => {
                let weak_submit = cx.entity().downgrade();
                let submit_id = id.clone();
                let name_required = i18n::text(cx, "albums.name_required", &[]);
                vec![PromptDialog::new(
                    format!("album-rename-{id}"),
                    i18n::text(cx, "albums.rename_album", &[]),
                    &field,
                    close,
                )
                .label(i18n::text(cx, "albums.rename_hint", &[]))
                .submit(i18n::text(cx, "common.save", &[]))
                .check(move |text| {
                    if text.trim().is_empty() {
                        Err(name_required.clone())
                    } else {
                        Ok(())
                    }
                })
                .on_submit(move |text, _, app| {
                    if let Some(entity) = weak_submit.upgrade() {
                        let id = submit_id.clone();
                        let name = text.trim().to_string();
                        entity.update(app, |state, cx| state.rename_album(&id, &name, cx));
                    }
                })
                .into_any_element()]
            }
            AlbumDialog::Delete { id, name } => {
                let weak_confirm = cx.entity().downgrade();
                let confirm_id = id.clone();
                let message = i18n::text(
                    cx,
                    "albums.delete_confirm_named",
                    &[("name", name.as_str())],
                );
                vec![ConfirmDialog::new(
                    format!("album-delete-{id}"),
                    i18n::text(cx, "albums.delete_confirm_title", &[]),
                    message,
                    close,
                )
                .confirm(i18n::text(cx, "common.delete", &[]))
                .destructive()
                .on_confirm(move |_, app| {
                    if let Some(entity) = weak_confirm.upgrade() {
                        let id = confirm_id.clone();
                        entity.update(app, |state, cx| state.delete_album(&id, cx));
                    }
                })
                .into_any_element()]
            }
            AlbumDialog::AddTo { photo_id, field } => {
                let name_ready = !field.read(cx).text().trim().is_empty();
                let weak_create = cx.entity().downgrade();
                let create_field = field.clone();
                let create_photo_id = photo_id.clone();
                let create = Button::new("album-add-create", i18n::text(cx, "common.create", &[]))
                    .icon(IconName::FolderPlus)
                    .variant(ButtonVariant::Primary)
                    .disabled(!name_ready)
                    .on_click(move |_, _, app| {
                        let name = create_field.read(app).text().trim().to_string();
                        if name.is_empty() {
                            return;
                        }
                        if let Some(entity) = weak_create.upgrade() {
                            let photo_id = create_photo_id.clone();
                            entity.update(app, |state, cx| {
                                state.create_album_and_add_photo(&name, &photo_id, cx);
                            });
                        }
                    });

                let manual: Vec<_> = self
                    .data
                    .albums
                    .iter()
                    .filter(|entry| entry.kind == AlbumKind::Manual)
                    .collect();
                let mut album_list = div().flex().flex_col().gap_1();
                if manual.is_empty() {
                    album_list = album_list.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_h(px(88.0))
                            .child(
                                Paragraph::new(i18n::text(cx, "albums.no_albums_yet", &[]))
                                    .text_size(theme.text_size(TextSize::Sm))
                                    .text_color(theme.colors.fg_muted),
                            ),
                    );
                } else {
                    for (idx, entry) in manual.into_iter().enumerate() {
                        let weak_add = cx.entity().downgrade();
                        let add_id = entry.id.clone();
                        let add_name = entry.name.clone();
                        let add_photo_id = photo_id.clone();
                        let count = album_item_count_label(entry.item_count, cx);
                        album_list = album_list.child(
                            div()
                                .id(("album-add-item", idx))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .px_3()
                                .py_2()
                                .rounded(theme.radius(Radius::Md))
                                .cursor_pointer()
                                .hover(|style| style.bg(theme.colors.hover))
                                .on_click(move |_, _, app| {
                                    if let Some(entity) = weak_add.upgrade() {
                                        let album_id = add_id.clone();
                                        let album_name = add_name.clone();
                                        let photo_id = add_photo_id.clone();
                                        entity.update(app, |state, cx| {
                                            state.add_photo_to_album(
                                                &album_id,
                                                &album_name,
                                                &photo_id,
                                                cx,
                                            );
                                        });
                                    }
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_none()
                                                .items_center()
                                                .justify_center()
                                                .size(px(34.0))
                                                .rounded(theme.radius(Radius::Md))
                                                .bg(theme.colors.hover)
                                                .text_color(theme.colors.fg_muted)
                                                .child(
                                                    Icon::new(IconName::Layers).size(IconSize::Sm),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .min_w_0()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.colors.fg)
                                                        .child(EllipsisTooltip::new(
                                                            ("album-add-name", idx),
                                                            entry.name.clone(),
                                                        )),
                                                )
                                                .child(
                                                    Paragraph::new(count)
                                                        .text_size(theme.text_size(TextSize::Sm))
                                                        .text_color(theme.colors.fg_muted),
                                                ),
                                        ),
                                )
                                .child(
                                    Icon::new(IconName::ArrowUpRight)
                                        .size(IconSize::Sm)
                                        .color(theme.colors.fg_subtle),
                                ),
                        );
                    }
                }

                let feedback = self
                    .album_error
                    .as_ref()
                    .map(|message| ("album-add-error", Severity::Danger, message.clone()))
                    .or_else(|| {
                        self.album_notice
                            .as_ref()
                            .map(|message| ("album-add-notice", Severity::Success, message.clone()))
                    })
                    .map(|(id, severity, message)| {
                        let weak_dismiss = cx.entity().downgrade();
                        Banner::new(id, severity, message)
                            .action(i18n::text(cx, "common.close", &[]), move |_, cx| {
                                if let Some(entity) = weak_dismiss.upgrade() {
                                    entity.update(cx, |state, cx| {
                                        state.album_error = None;
                                        state.album_notice = None;
                                        cx.notify();
                                    });
                                }
                            })
                            .into_any_element()
                    });
                let close_label = i18n::text(cx, "common.close", &[]);
                vec![Dialog::new(
                    "album-add-to",
                    i18n::text(cx, "media_viewer.add_to_album", &[]),
                    close,
                )
                .detail(i18n::text(cx, "albums.add_hint", &[]))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            Paragraph::new(i18n::text(cx, "albums.create_new", &[]))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(field.clone())
                        .child(div().flex().justify_end().child(create))
                        .child(div().h(px(1.0)).w_full().bg(theme.colors.border))
                        .child(
                            Paragraph::new(i18n::text(cx, "albums.choose_existing", &[]))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .children(feedback)
                        .child(
                            ScrollArea::new("album-add-list")
                                .vertical()
                                .max_h(px(260.0))
                                .child(album_list),
                        ),
                )
                .action(move |close| {
                    let label = close_label.clone();
                    Button::new("album-add-close", label)
                        .variant(ButtonVariant::Primary)
                        .on_click(move |_, window, app| close(window, app))
                })
                .into_any_element()]
            }
        }
    }
}

const OPEN_WITH_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic", "heif", "avif", "mp4", "webm",
    "mov", "avi", "mkv", "m4v",
];

fn notify_scan(title: &str, body: &str, cx: &mut App) {
    cx.show_system_notification(SystemNotification {
        tag: "siegu-scan".into(),
        title: title.into(),
        body: body.into(),
        actions: Vec::new(),
    });
}

/// Applies an image as the desktop wallpaper and reports the result as a
/// notification. This mirrors the legacy Tauri command without needing a
/// plugin, so the GPUI desktop keeps the same viewer parity.
fn set_wallpaper_for(path: &Path, cx: &mut App) {
    let body = match apply_wallpaper(path) {
        Ok(()) => i18n::text(cx, "media_viewer.wallpaper_set", &[]),
        Err(error) => {
            eprintln!("failed to set wallpaper: {error}");
            i18n::text(cx, "media_viewer.wallpaper_error", &[])
        }
    };
    cx.show_system_notification(SystemNotification {
        tag: "siegu-wallpaper".into(),
        title: i18n::text(cx, "app.name", &[]),
        body,
        actions: Vec::new(),
    });
}

fn apply_wallpaper(path: &Path) -> Result<(), String> {
    let display = path.to_string_lossy();

    #[cfg(target_os = "linux")]
    if let Ok(desktop) = std::env::var("XDG_CURRENT_DESKTOP") {
        if desktop.contains("COSMIC") {
            return set_cosmic_wallpaper(path);
        }
    }

    if let Err(error) = wallpaper::set_from_path(display.as_ref()) {
        #[cfg(target_os = "linux")]
        {
            let uri = format!("\"file://{}\"", display);
            let output = Command::new("gsettings")
                .arg("set")
                .arg("org.gnome.desktop.background")
                .arg("picture-uri")
                .arg(&uri)
                .output()
                .map_err(|e| format!("failed to run gsettings: {e}"))?;
            if output.status.success() {
                return Ok(());
            }
            return Err(format!(
                "wallpaper: {error}; gsettings: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        #[cfg(not(target_os = "linux"))]
        return Err(error.to_string());
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn set_cosmic_wallpaper(path: &Path) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let config_dir = Path::new(&home)
        .join(".config")
        .join("cosmic")
        .join("com.system76.CosmicBackground")
        .join("v1");
    std::fs::create_dir_all(&config_dir)
        .map_err(|e| format!("failed to create COSMIC wallpaper config: {e}"))?;

    let content = format!(
        "(\n    output: \"all\",\n    source: Path(\"{}\"),\n    filter_by_theme: true,\n    rotation_frequency: 300,\n    filter_method: Lanczos,\n    scaling_mode: Zoom,\n    sampling_method: Alphanumeric,\n)",
        path.display()
    );
    std::fs::write(config_dir.join("all"), &content)
        .map_err(|e| format!("failed to write COSMIC wallpaper config: {e}"))?;
    std::fs::write(config_dir.join("same-on-all"), "true")
        .map_err(|e| format!("failed to write COSMIC wallpaper config: {e}"))?;
    Ok(())
}

/// Reveal a local media file in the platform's file manager. We spawn the
/// process instead of blocking the UI, then reap it on a short-lived thread.
fn reveal_in_file_manager(path: &Path, cx: &mut App) {
    let body = match spawn_file_manager(path) {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            i18n::text(cx, "media_viewer.opened_in_explorer", &[])
        }
        Err(error) => {
            eprintln!("failed to open file manager: {error}");
            i18n::text(cx, "media_viewer.explorer_error", &[])
        }
    };
    cx.show_system_notification(SystemNotification {
        tag: "siegu-explorer".into(),
        title: i18n::text(cx, "app.name", &[]),
        body,
        actions: Vec::new(),
    });
}

fn spawn_file_manager(path: &Path) -> io::Result<Child> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let _ = parent;

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        command.arg(format!("/select,{}", path.display()));
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg("-R").arg(path);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(parent);
        command
    };

    command.stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}

/// Play a local video with the platform's default app. The static media
/// viewer can show metadata and transcripts but cannot decode video frames.
fn open_video_external(path: &Path, cx: &mut App) {
    let body = match spawn_default_app(path) {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            i18n::text(cx, "media_viewer.open_with_app", &[])
        }
        Err(error) => {
            eprintln!("failed to open video: {error}");
            i18n::text(cx, "media_viewer.explorer_error", &[])
        }
    };
    cx.show_system_notification(SystemNotification {
        tag: "siegu-video".into(),
        title: i18n::text(cx, "app.name", &[]),
        body,
        actions: Vec::new(),
    });
}

fn spawn_default_app(path: &Path) -> io::Result<Child> {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        command.arg(path);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg(path);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(path);
        command
    };

    command.stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}

fn path_from_open_arg(arg: &str) -> Option<PathBuf> {
    // A Windows drive path such as `C:\photos\x.jpg` parses as a URL with the
    // scheme `c`, so only attempt URL parsing when an explicit `://` delimiter
    // is present.
    if arg.contains("://") {
        let url = Url::parse(arg).ok()?;
        if url.scheme() == "file" {
            return url.to_file_path().ok();
        }
        return None;
    }
    Some(PathBuf::from(arg))
}

fn path_is_openable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| OPEN_WITH_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Find the first supported media file in a process argument list.
fn opened_media_arg(args: &[String]) -> Option<PathBuf> {
    args.iter()
        .filter_map(|arg| path_from_open_arg(arg))
        .find(|path| path_is_openable(path))
}

/// Find the first supported media file in a single-instance payload, whose
/// first field is the sending process's working directory.
fn opened_media_request(request: &[String]) -> Option<PathBuf> {
    let cwd = request.first().map(PathBuf::from).unwrap_or_default();
    let resolved: Vec<String> = request
        .iter()
        .skip(1)
        .map(|arg| {
            path_from_open_arg(arg)
                .map(|path| {
                    if path.is_relative() {
                        cwd.join(path)
                    } else {
                        path
                    }
                })
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|| arg.clone())
        })
        .collect();
    opened_media_arg(&resolved)
}

fn photo_entry_from_path(path: &Path) -> Option<PhotoEntry> {
    let location = path.to_string_lossy().into_owned();
    let dir = default_config_dir();
    let indexed = dir.join("siegu.db").exists().then(|| {
        let library = Services::with_config_dir(dir.clone()).library();
        library
            .photo_id_by_location(&location)
            .ok()
            .flatten()
            .and_then(|id| library.photo(&id).ok().flatten())
    });
    let photo = indexed.flatten().unwrap_or_else(|| {
        let metadata = extract_photo_metadata(path);
        photo_from_metadata(&location, &metadata)
    });
    let thumbnail = resolve_thumbnail(&photo);
    Some(PhotoEntry { photo, thumbnail })
}

fn row_bounds(row: usize, columns: usize, total: usize) -> (usize, usize) {
    let first = row * columns;
    (first, (first + columns).min(total))
}

fn library_items_for_groups(groups: &[PhotoDateGroup], columns: usize) -> Vec<LibraryItem> {
    let columns = columns.max(1);
    let days: Vec<(usize, &PhotoDateGroup)> = groups
        .iter()
        .enumerate()
        .filter(|(_, group)| group.count > 0)
        .collect();
    let total: usize = days.iter().map(|(_, group)| group.count).sum();
    let mut items = Vec::with_capacity(total / columns + days.len() * 2);
    let mut start = 0usize;
    let mut ix = 0usize;

    while ix < days.len() {
        // Day buckets arrive newest-first, so a month's days are contiguous.
        let key = month_key(&days[ix].1.key);
        let first_day = ix;
        let month_start = start;
        let mut month_count = 0usize;
        while ix < days.len() && month_key(&days[ix].1.key) == key {
            month_count += days[ix].1.count;
            ix += 1;
        }

        items.push(LibraryItem {
            kind: LibraryItemKind::Month,
            group: days[first_day].0,
            row: 0,
            group_start: month_start,
            group_count: month_count,
        });

        for (group_ix, group) in &days[first_day..ix] {
            items.push(LibraryItem {
                kind: LibraryItemKind::Day,
                group: *group_ix,
                row: 0,
                group_start: start,
                group_count: group.count,
            });
            for row in 0..group.count.div_ceil(columns) {
                items.push(LibraryItem {
                    kind: LibraryItemKind::Photos,
                    group: *group_ix,
                    row,
                    group_start: start,
                    group_count: group.count,
                });
            }
            start += group.count;
        }
    }
    items
}

fn step_index(current: Option<usize>, delta: isize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = match current {
        Some(index) => (index as isize + delta).rem_euclid(len as isize) as usize,
        None if delta > 0 => 0,
        None => len - 1,
    };
    Some(next)
}

fn canonical_folder(path: &Path) -> String {
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string()
}

fn folder_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn is_video_path(path: &str) -> bool {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    matches!(
        extension.as_deref(),
        Some("mp4" | "webm" | "mov" | "avi" | "mkv" | "m4v")
    )
}

fn non_empty_prop<'a>(props: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    props
        .get(key)
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty())
}

/// The legacy viewer's resolution line: PixelXDimension/Y first, then ImageWidth/Length.
fn exif_dimensions(props: &HashMap<String, String>) -> Option<String> {
    [
        ("PixelXDimension", "PixelYDimension"),
        ("ImageWidth", "ImageLength"),
    ]
    .into_iter()
    .find_map(|(width, height)| {
        let width = non_empty_prop(props, width)?;
        let height = non_empty_prop(props, height)?;
        Some(format!("{width} × {height}"))
    })
}

fn push_prop_field(
    fields: &mut Vec<ViewerField>,
    props: &HashMap<String, String>,
    key: &str,
    label_key: &str,
    cx: &App,
) {
    if let Some(value) = non_empty_prop(props, key) {
        fields.push(ViewerField {
            label: i18n::text(cx, label_key, &[]),
            value: value.to_string(),
        });
    }
}

/// Localized EXIF rows for the viewer's Camera Settings section.
fn camera_fields(photo: &Photo, cx: &App) -> Vec<ViewerField> {
    let props = &photo.properties;
    let mut fields = Vec::new();

    let make = non_empty_prop(props, "Make");
    let model = non_empty_prop(props, "Model");
    let camera = match (make, model) {
        (Some(make), Some(model)) => Some(format!("{make} {model}")),
        (Some(value), None) | (None, Some(value)) => Some(value.to_string()),
        (None, None) => None,
    };
    if let Some(camera) = camera {
        fields.push(ViewerField {
            label: i18n::text(cx, "search.cameras", &[]),
            value: camera,
        });
    }
    if let Some(date) =
        non_empty_prop(props, "DateTimeOriginal").or_else(|| non_empty_prop(props, "DateTime"))
    {
        fields.push(ViewerField {
            label: i18n::text(cx, "media_viewer.date_taken", &[]),
            value: date.to_string(),
        });
    }
    if let Some(dimensions) = exif_dimensions(props) {
        fields.push(ViewerField {
            label: i18n::text(cx, "media_viewer.resolution", &[]),
            value: dimensions,
        });
    }
    for (key, label_key) in [
        ("PhotographicSensitivity", "media_viewer.iso"),
        ("ExposureTime", "media_viewer.shutter"),
        ("FNumber", "media_viewer.aperture"),
        ("LensModel", "media_viewer.lens"),
        ("FocalLength", "media_viewer.focal_length"),
        ("Flash", "media_viewer.flash"),
        ("WhiteBalance", "media_viewer.white_balance"),
        ("MeteringMode", "media_viewer.metering_mode"),
        ("Software", "media_viewer.software"),
    ] {
        push_prop_field(&mut fields, props, key, label_key, cx);
    }
    fields
}

fn is_initialized() -> bool {
    let dir = default_config_dir();
    if !dir.join("siegu.db").exists() {
        return false;
    }
    Services::with_config_dir(dir)
        .directories()
        .is_initialized()
        .unwrap_or(false)
}

fn prompt_for_folders(weak: WeakEntity<Siegu>, app: &mut App, complete_onboarding: bool) {
    let prompt = i18n::text(app, "gpu.choose_folders_prompt", &[]);
    let receiver = app.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: true,
        prompt: Some(prompt),
    });
    app.spawn(move |cx: &mut AsyncApp| {
        let cx = cx.clone();
        async move {
            match receiver.await {
                Ok(Ok(Some(paths))) if !paths.is_empty() => {
                    cx.update(|app| {
                        weak.update(app, |state, cx| {
                            state.add_folders(paths, complete_onboarding, cx)
                        })
                        .ok();
                    });
                }
                Ok(Ok(_)) => {}
                Ok(Err(error)) => {
                    cx.update(|app| {
                        weak.update(app, |state, cx| {
                            state.scan_status = ScanStatus {
                                phase: ScanPhase::Failed,
                                message: i18n::text(
                                    cx,
                                    "gpu.folder_picker_error",
                                    &[("error", &error.to_string())],
                                )
                                .to_string(),
                                current: 0,
                                total: 0,
                                files_found: 0,
                            };
                            cx.notify();
                        })
                        .ok();
                    });
                }
                Err(error) => {
                    cx.update(|app| {
                        weak.update(app, |state, cx| {
                            state.scan_status = ScanStatus {
                                phase: ScanPhase::Failed,
                                message: i18n::text(
                                    cx,
                                    "gpu.folder_picker_closed",
                                    &[("error", &error.to_string())],
                                )
                                .to_string(),
                                current: 0,
                                total: 0,
                                files_found: 0,
                            };
                            cx.notify();
                        })
                        .ok();
                    });
                }
            }
        }
    })
    .detach();
}

/// Receives runtime scan events and maps them onto the GPUI scan channel.
/// Keeping the mapping here means the desktop client shares one discovery,
/// batching, pruning and trip-sync pipeline with the Tauri client.
struct GpuiScanSink {
    tx: UnboundedSender<ScanMessage>,
    state: Mutex<GpuiScanState>,
}

#[derive(Default)]
struct GpuiScanState {
    current: usize,
    total: usize,
    /// Rows discovered in folders that have already been walked.
    completed: usize,
    /// Rows discovered so far in the folder currently being walked.
    in_folder: usize,
    terminal: bool,
}

impl GpuiScanSink {
    fn new(tx: UnboundedSender<ScanMessage>) -> Self {
        Self {
            tx,
            state: Mutex::new(GpuiScanState::default()),
        }
    }

    /// True when a failure or cancellation was already sent, so `run_scan`
    /// must not follow it with a success message.
    fn is_terminal(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .terminal
    }

    fn send(&self, message: ScanMessage, terminal: bool) {
        if terminal {
            self.state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .terminal = true;
        }
        let _ = self.tx.send(message);
    }
}

impl ScanEventSink for GpuiScanSink {
    fn emit(&self, event: ScanEvent) {
        match event {
            ScanEvent::Discovering {
                current,
                total,
                directory,
                ..
            } => {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                state.completed += state.in_folder;
                state.in_folder = 0;
                state.current = current;
                state.total = total;
                let files_found = state.completed;
                drop(state);
                let _ = self.tx.send(ScanMessage::Discovering {
                    current,
                    total,
                    directory,
                    files_found,
                });
            }
            ScanEvent::DiscoveryCount { directory, found } => {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                state.in_folder = found;
                let files_found = state.completed + found;
                let current = state.current;
                let total = state.total;
                drop(state);
                let _ = self.tx.send(ScanMessage::Discovering {
                    current,
                    total,
                    directory,
                    files_found,
                });
            }
            ScanEvent::MemoryBlocked { message } => {
                self.send(ScanMessage::Failed(message), true);
            }
            ScanEvent::Log { message }
                if message == "A scan is already running."
                    || message == "Scan stopped."
                    || message.starts_with("Couldn't save some photos:") =>
            {
                if message == "Scan stopped." {
                    self.send(ScanMessage::Cancelled, true);
                } else {
                    self.send(ScanMessage::Failed(message), true);
                }
            }
            _ => {}
        }
    }
}

fn run_scan(
    config_dir: PathBuf,
    folders: Vec<String>,
    tx: UnboundedSender<ScanMessage>,
    abort: Arc<AtomicBool>,
) {
    let sink = GpuiScanSink::new(tx.clone());
    let request = ScanRequest::new(config_dir, folders, Arc::new(ScanGuard::new()))
        .with_abort(Arc::clone(&abort));

    match scan_library(request, &sink) {
        Ok(summary) => {
            if !sink.is_terminal() && !abort.load(Ordering::SeqCst) {
                let _ = tx.send(ScanMessage::Complete {
                    files_found: summary.discovered,
                });
            }
        }
        Err(error) => {
            let _ = tx.send(ScanMessage::Failed(error.to_string()));
        }
    }
}

/// Computes duplicate groups off the UI thread. The first pass hashes every
/// file; later passes reuse the stored hashes. Progress is throttled so a large
/// library does not flood the UI channel.
fn run_duplicate_scan(
    config_dir: PathBuf,
    tx: UnboundedSender<DuplicateMessage>,
    failed_message: String,
) {
    let result = Services::with_config_dir(config_dir).duplicates().scan_all(
        false,
        true,
        &mut |_, done, total| {
            if done % 100 == 0 || done == total {
                let _ = tx.send(DuplicateMessage::Progress { done, total });
            }
        },
    );
    let message = match result {
        Ok(outcome) => DuplicateMessage::Complete(DuplicateData {
            groups: outcome.views,
            stats: outcome.stats,
            library_bytes: outcome.overview.library_bytes,
        }),
        Err(_) => DuplicateMessage::Failed(failed_message),
    };
    let _ = tx.send(message);
}

/// Run a model download on its own thread with a Tokio reactor. GPUI's
/// background executor is a plain thread pool, so calling reqwest there panics
/// with "there is no reactor running"; this seam keeps the network work off
/// the UI thread while giving it the runtime reqwest requires.
fn spawn_model_download(
    models_dir: PathBuf,
    model: String,
    config: HashMap<String, String>,
    tx: UnboundedSender<ModelDownloadMessage>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("siegu-model-download".to_string())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = tx.send(ModelDownloadMessage::Failed(error.to_string()));
                    return;
                }
            };
            let result = runtime.block_on(model_download::download_model(
                &models_dir,
                &model,
                &config,
                |done, total| {
                    let _ = tx.send(ModelDownloadMessage::Progress {
                        done,
                        total: total.unwrap_or(0),
                    });
                },
            ));
            let _ = tx.send(match result {
                Ok(()) => ModelDownloadMessage::Complete,
                Err(error) => ModelDownloadMessage::Failed(error.to_string()),
            });
        })
        .map(|_| ())
}

/// Opens the existing local library, if any. We never create a database here:
/// the desktop spike must not leave side effects in a user's real config dir.
fn load_settings() -> LibraryData {
    let dir = default_config_dir();
    if !dir.join("siegu.db").exists() {
        return LibraryData::default();
    }
    // Config reads go through the runtime service so a corrupt database leaves
    // default settings instead of panicking the UI thread.
    let Ok(state) = Services::with_config_dir(dir.clone()).config().all() else {
        return LibraryData::default();
    };
    let theme_preference = state
        .get("theme")
        .map(|value| ThemePreference::from_setting(value))
        .unwrap_or_default();
    let auto_scan = state
        .get("auto_scan")
        .map(|v| is_truthy(v))
        .unwrap_or(false);
    let sync_enabled = state
        .get("sync_enabled")
        .map(|v| is_truthy(v))
        .unwrap_or(false);
    let sidebar_collapsed = state
        .get("sidebar_collapsed")
        .map(|value| is_truthy(value))
        .unwrap_or(false);
    let map_routes_visible = state
        .get("map_routes_visible")
        .map(|value| is_truthy(value))
        .unwrap_or(true);
    let map_tiles_enabled = state
        .get("map_tiles_enabled")
        .map(|value| is_truthy(value))
        .unwrap_or(false);
    let map_tile_url = map_tile_url_from_state(&state);
    let map_tile_provider = state
        .get("map_tile_provider")
        .map(|value| MapTileProvider::from_setting(value))
        .unwrap_or_else(|| MapTileProvider::from_url(&map_tile_url));
    let map_tile_key = state.get("map_tile_key").cloned().unwrap_or_default();
    let language = language_from_state(&state);
    let mut settings = safe_settings(&state);
    if let Some(last_scan) = state.get("last_scan_time") {
        settings.insert(
            0,
            ("gpu.setting_last_scan_short".to_string(), last_scan.clone()),
        );
    }

    LibraryData {
        map_routes_visible,
        map_tiles_enabled,
        map_tile_provider,
        map_tile_url,
        map_tile_key,
        settings,
        models: Services::with_config_dir(dir.clone())
            .models()
            .catalog()
            .unwrap_or_default(),
        theme_preference,
        auto_scan,
        sync_enabled,
        sidebar_collapsed,
        language,
        ..Default::default()
    }
}

/// Runs the expensive local-library queries without touching GPUI state.
fn load_library_rows() -> LibraryLoad {
    let dir = default_config_dir();
    if !dir.join("siegu.db").exists() {
        return LibraryLoad::default();
    }
    let services = Services::with_config_dir(dir);
    // Typed services report a corrupt library instead of panicking the UI
    // thread; treat that the same as an empty library.
    let Ok(browse) = services
        .library()
        .browse("", false, false, &PhotoFilter::default())
    else {
        return LibraryLoad::default();
    };
    let Ok(facet_rows) = services.search().facets() else {
        return LibraryLoad::default();
    };
    let videos_worth_watching = facet_rows
        .videos_worth_watching
        .iter()
        .map(|video| VideoRailLoad {
            location: video.location.clone(),
            title: Path::new(&video.location)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| video.id.clone()),
            thumbnail: resolve_stored_image(
                Some(video.encoded.as_str()),
                Some(video.location.as_str()),
            ),
        })
        .collect();
    let facets = SearchFacetsData {
        people: facet_rows
            .people
            .into_iter()
            .map(|person| (person.id, person.name.unwrap_or_default()))
            .chain(
                facet_rows
                    .unnamed_faces
                    .into_iter()
                    .map(|group| (group.id, String::new())),
            )
            .collect(),
        locations: facet_rows.locations.into_iter().map(|l| l.name).collect(),
        tags: facet_rows.tags.into_iter().map(|tag| tag.name).collect(),
        cameras: facet_rows
            .cameras
            .into_iter()
            .map(|camera| camera.name)
            .collect(),
    };
    let people = services
        .people()
        .list()
        .unwrap_or_default()
        .into_iter()
        .map(|person| {
            let thumbnail = resolve_stored_image(
                person.encoded.as_deref(),
                person.representative_crop.as_deref(),
            );
            (person, thumbnail)
        })
        .collect();
    let map_points = services.library().heatmap_points().unwrap_or_default();
    let map_point_count = map_points.len();
    let map_clusters = cluster_map_points(&map_points, MAP_CLUSTER_DECIMALS);
    let map_framing = frame_map_points(&map_points);
    let map_heat = build_heat_points(&map_points);
    let map_routes = build_trip_routes(&map_points);
    let albums = services.albums().list().unwrap_or_default();
    let album_sections = services.albums().sections().unwrap_or_default();
    let trash_count = services.library().trash_count().unwrap_or(0).max(0) as usize;
    LibraryLoad {
        total_photos: browse.total,
        date_groups: browse.groups,
        people,
        facets,
        videos_worth_watching,
        map_point_count,
        map_clusters,
        map_framing,
        map_heat,
        map_routes,
        albums,
        album_sections,
        trash_count,
    }
}

/// Converts background-loaded values into GPUI image sources on the UI thread.
fn library_data_from_load(load: LibraryLoad) -> LibraryData {
    let mut data = load_settings();
    merge_library_load(&mut data, load);
    data
}

/// Merges only the heavy fields so settings edited while loading are preserved.
fn merge_library_load(data: &mut LibraryData, load: LibraryLoad) {
    data.total_photos = load.total_photos;
    data.date_groups = load.date_groups;
    data.people = load
        .people
        .into_iter()
        .map(|(person, thumbnail)| PersonEntry {
            person,
            thumbnail: thumbnail.map(StoredImage::into_source),
        })
        .collect();
    data.facets = load.facets;
    data.videos_worth_watching = load
        .videos_worth_watching
        .into_iter()
        .map(|video| VideoRailEntry {
            title: video.title,
            location: video.location,
            thumbnail: video.thumbnail.map(StoredImage::into_source),
        })
        .collect();
    data.map_point_count = load.map_point_count;
    data.map_clusters = load.map_clusters;
    data.map_framing = load.map_framing;
    data.map_heat = load.map_heat;
    data.map_routes = load.map_routes;
    data.albums = load.albums;
    data.album_sections = load.album_sections;
    data.trash_count = load.trash_count;
}

/// Synchronous reload used after a scan mutates the library.
fn load_library() -> LibraryData {
    library_data_from_load(load_library_rows())
}

fn language_from_state(state: &HashMap<String, String>) -> String {
    state
        .get("language")
        .map(|value| i18n::normalize(value))
        .unwrap_or_else(|| "en".to_string())
}

fn persist_setting(key: &str, value: &str) {
    let dir = default_config_dir();
    if dir.join("siegu.db").exists() {
        // These are UI-owned keys; some predate the Tauri config allow-list,
        // so keep the legacy unvalidated write behind the runtime service.
        let _ = Services::with_config_dir(dir).config().set(key, value);
    }
}

fn is_truthy(value: &str) -> bool {
    matches!(value.trim(), "1" | "true" | "True" | "TRUE")
}

/// Wraps the map's selected trip route so next/previous stay within bounds.
fn cycle_map_route_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let current = current.unwrap_or(len - 1) as isize;
    Some((current + delta).rem_euclid(len as isize) as usize)
}

/// A blank stored URL means the keyless OpenStreetMap provider, so the Settings
/// field always shows a usable value instead of making users retype it.
fn map_tile_url_from_state(state: &HashMap<String, String>) -> String {
    state
        .get("map_tile_url")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_MAP_TILE_URL)
        .to_string()
}

/// Builds the optional online tile template. An empty setting stays on the
/// keyless OpenStreetMap tiles; anything else must be an http(s) URL.
fn map_tile_template(custom: &str, key: &str) -> Option<String> {
    let custom = custom.trim();
    let key = key.trim();
    let mut template = if custom.is_empty() {
        DEFAULT_MAP_TILE_URL.to_string()
    } else {
        custom.to_string()
    };
    // OpenStreetMap is keyless; appending a saved key to it breaks requests.
    // Only a custom provider uses the key field.
    let key = if MapTileProvider::from_url(custom).accepts_key() {
        key
    } else {
        ""
    };
    if !key.is_empty() && !template.contains("key=") {
        let separator = if template.contains('?') { '&' } else { '?' };
        template.push_str(&format!(
            "{separator}key={}",
            url::form_urlencoded::byte_serialize(key.as_bytes()).collect::<String>()
        ));
    }
    let probe = render_map_tile_url(&template, Tile { z: 0, x: 0, y: 0 });
    let parsed = Url::parse(&probe).ok()?;
    matches!(parsed.scheme(), "http" | "https").then_some(template)
}

/// Fills Ely's tile placeholders with the provider's URL conventions.
fn render_map_tile_url(template: &str, tile: Tile) -> String {
    let subdomains = ["a", "b", "c"];
    let subdomain = subdomains[(tile.x as usize + tile.y as usize) % subdomains.len()];
    template
        .replace("{s}", subdomain)
        .replace("{r}", "")
        .replace("{z}", &tile.z.to_string())
        .replace("{x}", &tile.x.to_string())
        .replace("{y}", &tile.y.to_string())
}

/// Resolves a photo's thumbnail: prefers the pre-encoded thumbnail (fast in-memory
/// decode, works for videos and evicted view-only items) and falls back to the
/// local file path when present.
fn resolve_thumbnail(photo: &Photo) -> Option<ImageSource> {
    resolve_stored_thumbnail(photo).map(StoredImage::into_source)
}

/// Resolves a thumbnail into a thread-safe form for asynchronous loading.
fn resolve_stored_thumbnail(photo: &Photo) -> Option<StoredImage> {
    let path = (!photo.view_only).then_some(photo.location.as_str());
    let key = ThumbCacheKey {
        id: photo.id.clone(),
        size: THUMB_CACHE_SIZE,
        mtime: path.map(Path::new).map(file_mtime).unwrap_or(0),
    };
    if let Ok(mut cache) = thumbnail_cache().lock() {
        if let Some(image) = cache.get(&key) {
            return Some(StoredImage::Image(image));
        }
    }

    let resolved = resolve_stored_image(Some(photo.encoded.as_str()), path);
    if let Some(StoredImage::Image(image)) = &resolved {
        if let Ok(mut cache) = thumbnail_cache().lock() {
            cache.insert(key, image.clone());
        }
    }
    resolved
}

/// Resolves an image source from an optional data URL or local file path.
fn resolve_image_source(encoded: Option<&str>, path: Option<&str>) -> Option<ImageSource> {
    resolve_stored_image(encoded, path).map(StoredImage::into_source)
}

fn resolve_stored_image(encoded: Option<&str>, path: Option<&str>) -> Option<StoredImage> {
    if let Some(data_url) = encoded {
        if let Some(image) = decode_data_url(data_url) {
            return Some(StoredImage::Image(image));
        }
    }
    if let Some(path) = path {
        if !path.is_empty() && Path::new(path).exists() {
            return Some(StoredImage::Path(PathBuf::from(path)));
        }
    }
    None
}

/// Decodes a `data:image/<fmt>;base64,...` URI into an in-memory `gpui::Image`.
fn decode_data_url(encoded: &str) -> Option<Arc<Image>> {
    let rest = encoded.strip_prefix("data:image/")?;
    let (mime_sub, payload) = rest.split_once(";base64,")?;
    let format = match mime_sub.to_ascii_lowercase().as_str() {
        "jpeg" | "jpg" => ImageFormat::Jpeg,
        "png" => ImageFormat::Png,
        "webp" => ImageFormat::Webp,
        "gif" => ImageFormat::Gif,
        "bmp" => ImageFormat::Bmp,
        "svg+xml" => ImageFormat::Svg,
        _ => return None,
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// Only the curated, non-secret settings that are actually present. Labels are
/// locale keys, translated when the Settings view renders so a language change
/// updates them without reloading the library.
fn safe_settings(state: &HashMap<String, String>) -> Vec<(String, String)> {
    DISPLAY_SETTINGS
        .iter()
        .filter_map(|(key, label_key)| {
            state
                .get(*key)
                .filter(|value| !value.is_empty())
                .map(|value| ((*label_key).to_string(), value.clone()))
        })
        .collect()
}

/// Translate the machine-readable feasibility reasons emitted by `siegu-core`.
fn model_reason_text(cx: &App, reason: Option<&str>) -> SharedString {
    if reason == Some(REASON_LOW_RAM) {
        i18n::text(cx, "settings.model_reason_low_ram", &[])
    } else if reason == Some(REASON_MEMORY_BUDGET) {
        i18n::text(cx, "settings.model_reason_memory_budget", &[])
    } else if reason == Some(REASON_LOAD_FAILED) {
        i18n::text(cx, "settings.model_reason_load_failed", &[])
    } else {
        i18n::text(cx, "settings.model_status_not_available", &[])
    }
}

fn photo_card(
    idx: usize,
    entry: &PhotoEntry,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> PhotoCard {
    let mut card = PhotoCard::new(("photo", idx), display_name(&entry.photo))
        .image_only()
        .on_click(on_click);
    if let Some(thumb) = &entry.thumbnail {
        card = card.source(thumb.clone());
    }
    card
}

/// A caption when the AI has written one, otherwise the file name.
fn display_name(photo: &Photo) -> String {
    if let Some(caption) = photo.caption.as_deref() {
        let caption = caption.trim();
        if !caption.is_empty() {
            return caption.to_string();
        }
    }
    std::path::Path::new(&photo.location)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| photo.id.clone())
}

/// Timestamps are stored as `YYYY-MM-DD HH:MM:SS` (or ISO-8601); show the date.
fn display_date(created: &str) -> String {
    created
        .split([' ', 'T'])
        .next()
        .unwrap_or(created)
        .to_string()
}

/// The `YYYY-MM` month part of a `YYYY-MM-DD` bucket, or empty for unknown dates.
fn month_key(day_key: &str) -> &str {
    day_key
        .get(..7)
        .filter(|key| key.as_bytes().get(4) == Some(&b'-'))
        .unwrap_or("")
}

/// A month section title, e.g. `March 2026`.
fn month_label(day_key: &str, cx: &App) -> SharedString {
    let (year, month) = month_key(day_key).split_once('-').unwrap_or(("", ""));
    let Some(name_key) = month_name_key(month) else {
        return i18n::text(cx, "media.recent", &[]);
    };
    let name = i18n::text(cx, &format!("media.months.{name_key}"), &[]);
    if year.is_empty() {
        name
    } else {
        format!("{name} {year}").into()
    }
}

/// A day section title, e.g. `March 5, 2026`.
fn day_label(day_key: &str, cx: &App) -> SharedString {
    let (Some(year), Some(month), Some(day)) =
        (day_key.get(0..4), day_key.get(5..7), day_key.get(8..10))
    else {
        return i18n::text(cx, "media.recent", &[]);
    };
    let Some(name_key) = month_name_key(month) else {
        return i18n::text(cx, "media.recent", &[]);
    };
    let day = day.trim_start_matches('0');
    let day = if day.is_empty() { "0" } else { day };
    let month = i18n::text(cx, &format!("media.months.{name_key}"), &[]);
    i18n::text(
        cx,
        "media.day_label",
        &[("month", &month), ("day", day), ("year", year)],
    )
}

fn month_name_key(month: &str) -> Option<&'static str> {
    match month.parse::<u8>() {
        Ok(1) => Some("january"),
        Ok(2) => Some("february"),
        Ok(3) => Some("march"),
        Ok(4) => Some("april"),
        Ok(5) => Some("may"),
        Ok(6) => Some("june"),
        Ok(7) => Some("july"),
        Ok(8) => Some("august"),
        Ok(9) => Some("september"),
        Ok(10) => Some("october"),
        Ok(11) => Some("november"),
        Ok(12) => Some("december"),
        _ => None,
    }
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("{count} {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// A compact size label for storage counters.
fn human_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Prefer the peer's self-reported library size, falling back to the local
/// count for the host and for peers that have not announced yet.
fn effective_count(remote: i64, local: i64) -> i64 {
    if remote > 0 {
        remote
    } else {
        local
    }
}

fn device_icon(device: &DeviceInfo) -> IconName {
    icon_for_os(&device.os, device.host)
}

fn icon_for_os(os: &str, host: bool) -> IconName {
    if host {
        return IconName::Monitor;
    }
    match os {
        "android" | "ios" => IconName::Smartphone,
        "linux" | "freebsd" | "openbsd" | "netbsd" => IconName::Server,
        "" => IconName::HardDrive,
        _ => IconName::Monitor,
    }
}

fn storage_severity(percent: u8) -> Severity {
    if percent >= 90 {
        Severity::Danger
    } else if percent >= 75 {
        Severity::Warning
    } else {
        Severity::Success
    }
}

fn duplicate_kind_label(cx: &App, kind: &str) -> SharedString {
    match kind {
        "exact" => i18n::text(cx, "duplicates.kind_exact", &[]),
        "perceptual" => i18n::text(cx, "duplicates.kind_perceptual", &[]),
        "burst" => i18n::text(cx, "duplicates.kind_burst", &[]),
        _ => i18n::text(cx, "duplicates.kind_clip", &[]),
    }
}

/// Cache key for the virtual grid. The free-text query and the two quick
/// switches are separate arguments to SQLite, so they belong here too.
fn photo_filter_signature(
    query: &str,
    favorites_only: bool,
    videos_only: bool,
    filter: &PhotoFilter,
) -> String {
    format!("{query}|{favorites_only}|{videos_only}|{filter:?}")
}

/// Localized display name for a person, falling back to the unnamed-group
/// label for face clusters the user has not named yet.
fn person_display_name(name: &str, unnamed: &str) -> String {
    if name.trim().is_empty() {
        unnamed.to_string()
    } else {
        name.to_string()
    }
}

/// Albums that accept explicit membership. Smart and trip albums compute their
/// contents from rules, so they are hidden from the add-to-collection picker.
#[cfg(test)]
fn manual_album_rows<'a>(albums: impl IntoIterator<Item = &'a Album>) -> Vec<(String, String)> {
    albums
        .into_iter()
        .filter(|album| album.kind == AlbumKind::Manual)
        .map(|album| (album.id.clone(), album.name.clone()))
        .collect()
}

/// The localized kind marker shown on a collection card.
fn album_kind_badge(kind: &AlbumKind, cx: &App) -> (SharedString, Tone) {
    match kind {
        AlbumKind::Manual => (i18n::text(cx, "albums.kind_manual", &[]), Tone::Neutral),
        AlbumKind::Smart => (i18n::text(cx, "albums.kind_smart", &[]), Tone::Accent),
        AlbumKind::Trip => (i18n::text(cx, "albums.kind_trip", &[]), Tone::Info),
    }
}

/// Section ids are stable contract values from `get_album_sections`; only the
/// titles are localized at render time so a language change is immediate.
fn album_section_title(id: &str, cx: &App) -> SharedString {
    let key = match id {
        "favorites" => "albums.section_favorites",
        "trash" => "albums.section_trash",
        "people" => "albums.section_people",
        "trips" => "albums.section_trips",
        "smart" => "albums.section_smart",
        "albums" => "albums.section_albums",
        "places" => "albums.section_places",
        "documents" => "albums.section_documents",
        _ => return id.to_string().into(),
    };
    i18n::text(cx, key, &[])
}

/// Virtual section tiles (people, places, favorites, documents) get the same
/// kind badge treatment as persisted albums.
fn section_item_badge(item: &AlbumSectionItem, cx: &App) -> (SharedString, Tone) {
    if let Some(album) = &item.album {
        return album_kind_badge(&album.kind, cx);
    }
    let key = match item.kind.as_str() {
        "person" => "albums.kind_person",
        "location" => "albums.kind_location",
        "favorites" => "albums.kind_favorites",
        "trash" => "albums.kind_trash",
        "document" => "albums.kind_document",
        _ => return (SharedString::from(item.kind.clone()), Tone::Neutral),
    };
    (i18n::text(cx, key, &[]), Tone::Neutral)
}

/// Singular and plural item counts are separate locale strings so cards never
/// read "1 items".
fn album_item_count_label(count: i64, cx: &App) -> SharedString {
    let key = if count == 1 {
        "albums.item_count_one"
    } else {
        "albums.item_count_other"
    };
    i18n::text(cx, key, &[("count", &count.to_string())])
}

/// Candidate rows for the person merge dialog: every person except the one
/// being replaced, with unnamed groups given a localized display name.
fn person_option_rows<'a>(
    people: impl IntoIterator<Item = &'a PersonWithFace>,
    from_id: &str,
    unnamed: &str,
) -> Vec<(String, String)> {
    people
        .into_iter()
        .filter(|person| person.id != from_id)
        .map(|person| {
            let name = if person.name.trim().is_empty() {
                unnamed.to_string()
            } else {
                person.name.clone()
            };
            (person.id.clone(), name)
        })
        .collect()
}

/// Turn a local facet list into a select with an explicit "All" option.
fn facet_select_choices(values: &[String], all_label: SharedString) -> Vec<Choice> {
    let mut choices = vec![Choice::new("", all_label)];
    choices.extend(
        values
            .iter()
            .filter(|value| !value.trim().is_empty())
            .map(|value| Choice::new(value.clone(), value.clone())),
    );
    choices
}

/// Text inputs hold ISO dates; the end of a day needs the last second so a
/// `YYYY-MM-DD` range includes photos taken that day.
fn date_filter_value(raw: &str, end_of_day: bool) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if end_of_day && value.len() == 10 && value.bytes().filter(|b| *b == b'-').count() == 2 {
        Some(format!("{value} 23:59:59"))
    } else {
        Some(value.to_string())
    }
}

/// Shorten a value so it fits on one line without splitting a character.
fn clip(value: &str, max: usize) -> String {
    let mut chars = value.chars();
    let clipped: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{clipped}…")
    } else {
        clipped
    }
}

fn empty_state(title: &str, hint: &str) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .min_h(px(240.0))
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(Paragraph::new(title.to_string()))
        .child(Paragraph::new(hint.to_string()))
        .into_any_element()
}

impl Render for Siegu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let on_nav: Rc<dyn Fn(&str, &mut App)> = Rc::new(move |id, cx| {
            if let Some(entity) = weak.upgrade() {
                entity.update(cx, |state, cx| {
                    state.section = Section::from_id(id);
                    state.drill_down = None;
                    state.selected_photo = None;
                    state.viewer_override = None;
                    state.device_dialog = None;
                    state.device_error = None;
                    state.person_dialog = None;
                    state.album_dialog = None;
                    state.album_error = None;
                    state.album_notice = None;
                    if state.section == Section::Devices {
                        state.reload_devices(cx);
                    }
                    cx.notify();
                });
            }
        });

        let weak_menu = cx.entity().downgrade();
        let on_toggle_menu: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |_, app| {
            if let Some(entity) = weak_menu.upgrade() {
                entity.update(app, |state, cx| {
                    state.sidebar_collapsed = !state.sidebar_collapsed;
                    persist_setting(
                        "sidebar_collapsed",
                        if state.sidebar_collapsed {
                            "true"
                        } else {
                            "false"
                        },
                    );
                    cx.notify();
                });
            }
        });

        let viewer = if let Some(entry) = self.viewer_override.clone() {
            Some(self.viewer_for(0, entry, 1, cx))
        } else {
            self.selected_photo.and_then(|idx| {
                let total = self.active_count();
                let entry = self.photo_at(idx)?;
                Some(self.viewer_for(idx, entry, total, cx))
            })
        };

        let shell_title: SharedString = self
            .drill_down
            .as_ref()
            .map(|dd| dd.title.clone().into())
            .unwrap_or_else(|| self.section_title(cx));
        let status = self.status_view(cx);
        let onboarding = if self.onboarding {
            Some(self.onboarding_view(cx))
        } else {
            None
        };
        let weak_keys = cx.entity().downgrade();
        // Library and Map manage their own height; wrapping them in a scroll
        // area collapses the map's flex box to zero and no tiles are requested.
        let fills_height =
            self.drill_down.is_none() && matches!(self.section, Section::Library | Section::Map);
        let shell_body = self.body(cx);
        let shell_body = if fills_height {
            shell_body
        } else {
            ScrollArea::new("siegu-shell-scroll")
                .vertical()
                .size_full()
                .child(shell_body)
                .into_any_element()
        };
        let device_dialogs = if self.device_dialog.is_some() {
            self.device_dialogs(cx)
        } else {
            Vec::new()
        };
        let person_dialogs = if self.person_dialog.is_some() {
            self.person_dialogs(cx)
        } else {
            Vec::new()
        };
        let album_dialogs = if self.album_dialog.is_some() {
            self.album_dialogs(cx)
        } else {
            Vec::new()
        };
        let maintenance_dialogs = self.maintenance_dialogs(cx);

        FocusScope::new(&self.focus)
            .root()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .on_key_down(move |event: &KeyDownEvent, _, cx: &mut App| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let entity = match weak_keys.upgrade() {
                            Some(entity) => entity,
                            None => return,
                        };
                        let handled = match event.keystroke.key.as_str() {
                            "escape" => entity.update(cx, |state, cx| {
                                let handled = if state.viewer_override.is_some() {
                                    state.viewer_override = None;
                                    true
                                } else if state.selected_photo.is_some() {
                                    state.selected_photo = None;
                                    true
                                } else if state.drill_down.is_some() {
                                    state.drill_down = None;
                                    state.selected_photo = None;
                                    true
                                } else {
                                    false
                                };
                                if handled {
                                    cx.notify();
                                }
                                handled
                            }),
                            "left" | "right" => entity.update(cx, |state, cx| {
                                if state.selected_photo.is_none() {
                                    return false;
                                }
                                let len = state.active_count();
                                if len == 0 {
                                    return false;
                                }
                                let delta = if event.keystroke.key == "left" { -1 } else { 1 };
                                state.selected_photo = step_index(state.selected_photo, delta, len);
                                cx.notify();
                                true
                            }),
                            _ => false,
                        };
                        if handled {
                            cx.stop_propagation();
                        }
                    })
                    .children(status)
                    .child(
                        div().flex_1().min_h_0().child(
                            SieguAppShell::new(shell_title)
                                .active(self.section.id())
                                .collapsed(self.sidebar_collapsed)
                                .on_nav(on_nav)
                                .on_toggle_menu(on_toggle_menu)
                                .child(shell_body),
                        ),
                    ),
            )
            .children(viewer)
            .children(onboarding)
            .children(device_dialogs)
            .children(person_dialogs)
            .children(album_dialogs)
            .children(maintenance_dialogs)
    }
}

fn main() {
    const DESKTOP_APP_ID: &str = "io.denzyl.siegu.gpui";

    let initial_request = app_ipc::current_request();
    let (request_tx, mut request_rx) = mpsc::unbounded_channel::<Vec<String>>();
    let url_tx = request_tx.clone();
    match app_ipc::claim() {
        app_ipc::Instance::Secondary => return,
        app_ipc::Instance::Primary(Some(instance)) => {
            instance.serve(move |request| {
                let _ = request_tx.send(request);
            });
        }
        app_ipc::Instance::Primary(None) => {}
    }

    let application = gpui_platform::application();
    application.on_open_urls(move |urls| {
        let mut request = vec![std::env::current_dir()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()];
        request.extend(urls);
        let _ = url_tx.send(request);
    });
    let http_runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tile HTTP runtime"),
    );
    // The same executor drives WebRTC sessions; the typed channel is how sync
    // events reach the GPUI shell without any Tauri event bridge.
    let sync_handle = http_runtime.handle().clone();
    let sync_channel = RuntimeEventChannel::new();
    let sync_events = sync_channel.events.clone();
    let sync_receiver = sync_channel.receiver;
    application
        .with_assets(ely::Assets)
        .with_http_client(Arc::new(tile_http::TileHttpClient::new(http_runtime)))
        .run(move |cx: &mut App| {
            cx.set_app_identity(DESKTOP_APP_ID, "Siegu");
            cx.on_system_notification_response(|_, cx| {
                for window in cx.windows() {
                    if let Some(handle) = window.downcast::<Siegu>() {
                        let _ = handle.update(cx, |_, window, _| window.activate_window());
                    }
                }
            });
            ely::init(cx).expect("Ely failed to start");
            let onboarding = !is_initialized();
            let folders = {
                let dir = default_config_dir();
                if dir.join("siegu.db").exists() {
                    Services::with_config_dir(dir)
                        .directories()
                        .list()
                        .unwrap_or_default()
                } else {
                    Vec::new()
                }
            };
            // Read cheap settings first so the shell can paint immediately.
            // The heavy library queries (people, maps, album covers) arrive on
            // a background thread and are merged into state when ready.
            let data = load_settings();
            let (load_tx, mut load_rx) = mpsc::unbounded_channel::<LibraryLoad>();
            i18n::install(cx, &data.language);
            let system_appearance = cx.window_appearance();
            let theme_appearance = data.theme_preference.appearance(system_appearance);
            cx.set_window_appearance(match data.theme_preference {
                ThemePreference::System => None,
                _ => Some(theme_appearance),
            });
            Theme::set_mode_now(data.theme_preference.mode(system_appearance), cx);

            let sync_handle_for_window = sync_handle.clone();
            let bounds = Bounds::centered(None, size(px(900.0), px(560.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Siegu".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            cx.open_window(options, |window, cx| {
                cx.new(|cx| {
                    let appearance =
                        cx.observe_window_appearance(window, |state: &mut Siegu, window, cx| {
                            if state.data.theme_preference == ThemePreference::System {
                                Theme::set_mode_now(
                                    ThemePreference::System.mode(window.appearance()),
                                    cx,
                                );
                            }
                        });
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    let search_input = cx.new(|cx| {
                        TextInput::new(window, cx).placeholder(i18n::text(
                            cx,
                            "search.placeholder",
                            &[],
                        ))
                    });
                    cx.subscribe(&search_input, |state: &mut Siegu, input, event, cx| {
                        if matches!(event, InputEvent::Changed | InputEvent::Submit) {
                            let query = input.read(cx).text().to_string();
                            if matches!(event, InputEvent::Submit) {
                                let recent = query.trim();
                                if !recent.is_empty() {
                                    state.recent_searches.retain(|item| item != recent);
                                    state.recent_searches.insert(0, recent.to_string());
                                    state.recent_searches.truncate(8);
                                }
                            }
                            if query != state.search_query {
                                state.search_query = query;
                                state.reload_library_photos(cx);
                                cx.notify();
                            }
                        }
                    })
                    .detach();

                    let date_from_input =
                        cx.new(|cx| TextInput::new(window, cx).placeholder("YYYY-MM-DD"));
                    cx.subscribe(&date_from_input, |state: &mut Siegu, input, event, cx| {
                        if !matches!(event, InputEvent::Changed | InputEvent::Submit) {
                            return;
                        }
                        let value = date_filter_value(&input.read(cx).text(), false);
                        if value != state.search_filters.date_from {
                            state.search_filters.date_from = value;
                            state.reload_library_photos(cx);
                            cx.notify();
                        }
                    })
                    .detach();
                    let date_to_input =
                        cx.new(|cx| TextInput::new(window, cx).placeholder("YYYY-MM-DD"));
                    cx.subscribe(&date_to_input, |state: &mut Siegu, input, event, cx| {
                        if !matches!(event, InputEvent::Changed | InputEvent::Submit) {
                            return;
                        }
                        let value = date_filter_value(&input.read(cx).text(), true);
                        if value != state.search_filters.date_to {
                            state.search_filters.date_to = value;
                            state.reload_library_photos(cx);
                            cx.notify();
                        }
                    })
                    .detach();
                    let camera_input = cx.new(|cx| {
                        TextInput::new(window, cx)
                            .label(i18n::text(cx, "search.cameras", &[]))
                            .placeholder("Canon")
                    });
                    cx.subscribe(&camera_input, |state: &mut Siegu, input, event, cx| {
                        if !matches!(event, InputEvent::Changed | InputEvent::Submit) {
                            return;
                        }
                        let value = {
                            let value = input.read(cx).text().trim().to_string();
                            (!value.is_empty()).then_some(value)
                        };
                        if value != state.search_filters.camera {
                            state.search_filters.camera = value;
                            state.reload_library_photos(cx);
                            cx.notify();
                        }
                    })
                    .detach();

                    let storage_cap_value = data
                        .settings
                        .iter()
                        .find(|(key, _)| key == "max_storage_mb")
                        .map(|(_, value)| value.clone())
                        .filter(|value| value.parse::<u64>().unwrap_or(0) > 0)
                        .unwrap_or_else(|| "10240".to_string());
                    let storage_cap_input = cx.new(|cx| {
                        let mut input = TextInput::new(window, cx)
                            .label(i18n::text(cx, "settings.storage_cap_mb", &[]))
                            .placeholder("10240");
                        input.set_text(storage_cap_value, cx);
                        input
                    });
                    cx.subscribe(&storage_cap_input, |_: &mut Siegu, _, _, cx| cx.notify())
                        .detach();

                    let map_tile_url_input = cx.new(|cx| {
                        let mut input = TextInput::new(window, cx)
                            .label(i18n::text(cx, "settings.map_tile_url", &[]))
                            .placeholder(DEFAULT_MAP_TILE_URL);
                        input.set_text(data.map_tile_url.clone(), cx);
                        input
                    });
                    let map_tile_key_input = cx.new(|cx| {
                        let mut input = TextInput::new(window, cx)
                            .label(i18n::text(cx, "settings.map_tile_key", &[]))
                            .masked();
                        input.set_text(data.map_tile_key.clone(), cx);
                        input
                    });
                    cx.subscribe(
                        &map_tile_url_input,
                        |state: &mut Siegu, input, event, cx| {
                            if !matches!(event, InputEvent::Changed | InputEvent::Submit)
                                || state.data.map_tile_provider != MapTileProvider::Custom
                            {
                                return;
                            }
                            let url = input.read(cx).text().trim().to_string();
                            if url != state.data.map_tile_url {
                                state.data.map_tile_url = url.clone();
                                persist_setting("map_tile_url", &url);
                                cx.notify();
                            }
                        },
                    )
                    .detach();
                    cx.subscribe(
                        &map_tile_key_input,
                        |state: &mut Siegu, input, event, cx| {
                            if !matches!(event, InputEvent::Changed | InputEvent::Submit) {
                                return;
                            }
                            let key = input.read(cx).text().trim().to_string();
                            if key != state.data.map_tile_key {
                                state.data.map_tile_key = key.clone();
                                persist_setting("map_tile_key", &key);
                                cx.notify();
                            }
                        },
                    )
                    .detach();

                    let media_server_port =
                        match MediaServer::start(default_config_dir().to_string_lossy().as_ref()) {
                            Ok(server) => {
                                let port = server.port();
                                // Keep server alive for app lifetime.
                                std::mem::forget(server);
                                port
                            }
                            Err(error) => {
                                eprintln!("media server did not start: {error}");
                                0
                            }
                        };

                    Siegu {
                        focus,
                        section: Section::Library,
                        sidebar_collapsed: data.sidebar_collapsed,
                        search_input,
                        search_query: String::new(),
                        story_generation: 0,
                        recent_searches: Vec::new(),
                        date_from_input,
                        date_to_input,
                        camera_input,
                        map_tile_url_input,
                        map_tile_key_input,
                        storage_cap_input,
                        favorites_only: false,
                        videos_only: false,
                        search_filters: SearchFilterState::default(),
                        filters_open: false,
                        library_window: PhotoWindow::default(),
                        library_items: Vec::new(),
                        library_columns: 1,
                        library_list: ListState::new(0, ListAlignment::Top, px(128.0)),
                        grid_width: cx.new(|_| Pixels::ZERO),
                        data_loading: default_config_dir().join("siegu.db").exists(),
                        drill_down_generation: 0,
                        drill_down: None,
                        map_frame_nonce: 0,
                        map_frame_mode: MapFrameMode::AllPhotos,
                        map_route_index: None,
                        selected_photo: None,
                        viewer_override: opened_media_request(&initial_request)
                            .and_then(|path| photo_entry_from_path(&path)),
                        viewer_metadata: None,
                        onboarding,
                        folders,
                        scan_status: ScanStatus::default(),
                        scan_running: false,
                        scan_abort: None,
                        duplicates: None,
                        duplicate_status: DuplicateStatus::default(),
                        duplicate_keep: HashMap::new(),
                        devices: Vec::new(),
                        device_dialog: None,
                        device_error: None,
                        sync_session: SyncSession::new(
                            default_config_dir(),
                            sync_handle,
                            sync_events,
                        ),
                        sync_handle: sync_handle_for_window,
                        sync_ui: SyncUiState {
                            media_server_port,
                            ..SyncUiState::default()
                        },
                        person_dialog: None,
                        album_dialog: None,
                        album_error: None,
                        album_notice: None,
                        editing_smart_album: None,
                        maintenance_confirm: None,
                        trash_open: false,
                        trash_loading: false,
                        trash_photos: Vec::new(),
                        trash_error: None,
                        model_download: None,
                        model_notice: None,
                        data,
                        _appearance: appearance,
                    }
                })
            })
            .expect("window failed to open");
            cx.activate(true);

            cx.spawn(move |cx: &mut AsyncApp| {
                let cx = cx.clone();
                async move {
                    let mut receiver = sync_receiver;
                    while let Some(event) = receiver.recv().await {
                        let mut event = Some(event);
                        let _ = cx.update(|cx| {
                            for window in cx.windows() {
                                let Some(handle) = window.downcast::<Siegu>() else {
                                    continue;
                                };
                                let Some(event) = event.take() else {
                                    break;
                                };
                                let _ = handle.update(cx, |state, _, cx| {
                                    state.apply_sync_event(event, cx);
                                });
                                break;
                            }
                        });
                    }
                }
            })
            .detach();

            cx.spawn(move |cx: &mut AsyncApp| {
                let cx = cx.clone();
                async move {
                    let background = cx.background_executor().clone();
                    background
                        .spawn(async move {
                            let load = load_library_rows();
                            let _ = load_tx.send(load);
                        })
                        .detach();

                    while let Some(load) = load_rx.recv().await {
                        let mut load = Some(load);
                        let _ = cx.update(|cx| {
                            for window in cx.windows() {
                                let Some(handle) = window.downcast::<Siegu>() else {
                                    continue;
                                };
                                let Some(load) = load.take() else {
                                    break;
                                };
                                let _ = handle.update(cx, |state, _, cx| {
                                    merge_library_load(&mut state.data, load);
                                    state.sync_map_route_selection();
                                    state.data_loading = false;
                                    cx.notify();
                                });
                            }
                        });
                    }

                    while let Some(request) = request_rx.recv().await {
                        let path = opened_media_request(&request);
                        cx.update(|cx| {
                            for window in cx.windows() {
                                let Some(handle) = window.downcast::<Siegu>() else {
                                    continue;
                                };
                                let _ = handle.update(cx, |state, window, cx| {
                                    window.activate_window();
                                    if let Some(path) = path.clone() {
                                        state.open_media_file(path);
                                    }
                                    cx.notify();
                                });
                                break;
                            }
                        });
                    }
                }
            })
            .detach();
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use siegu_core::Database;
    use siegu_runtime::{DatabaseFactory, FileDatabaseFactory};
    use std::time::Instant;

    #[test]
    fn section_ids_round_trip() {
        for section in [
            Section::Library,
            Section::Map,
            Section::People,
            Section::Collections,
            Section::Devices,
            Section::Duplicates,
            Section::Settings,
        ] {
            assert_eq!(Section::from_id(section.id()), section);
        }
    }

    #[test]
    fn thumbnail_cache_key_includes_id_size_and_mtime() {
        let image = Arc::new(Image::from_bytes(ImageFormat::Png, vec![1, 2, 3]));
        let key = ThumbCacheKey {
            id: "photo-1".into(),
            size: THUMB_CACHE_SIZE,
            mtime: 100,
        };
        let mut different_id = key.clone();
        different_id.id = "photo-2".into();
        let mut different_size = key.clone();
        different_size.size = 64;
        let mut different_mtime = key.clone();
        different_mtime.mtime = 101;

        let mut cache = ThumbCache::new();
        cache.insert(key.clone(), image);
        assert!(cache.get(&key).is_some());
        assert!(cache.get(&different_id).is_none());
        assert!(cache.get(&different_size).is_none());
        assert!(cache.get(&different_mtime).is_none());
    }

    #[test]
    #[ignore = "manual 100k-photo performance benchmark"]
    fn benchmark_100k_library_items() {
        let dir = std::env::temp_dir().join(format!("siegu-bench-100k-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db: Database = FileDatabaseFactory::new(&dir).open().unwrap();

        let setup = Instant::now();
        db.connection.execute_batch("BEGIN").unwrap();
        for i in 0..100_000usize {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, indexed)                      VALUES (?1, ?2, ?3, '', 2)",
                    (
                        format!("bench-{i}"),
                        format!("/bench/{i}.jpg"),
                        format!("2024-{:02}-{:02}", (i % 12) + 1, (i % 28) + 1),
                    ),
                )
                .unwrap();
        }
        db.connection.execute_batch("COMMIT").unwrap();
        let setup_ms = setup.elapsed().as_millis();

        let started = Instant::now();
        let total = db
            .count_photos_filtered("", false, false, &PhotoFilter::default())
            .max(0) as usize;
        let groups = db.list_photo_date_groups("", false, false, &PhotoFilter::default());
        let query_ms = started.elapsed().as_millis();

        let started = Instant::now();
        let items = library_items_for_groups(&groups, 6);
        let virtual_ms = started.elapsed().as_millis();
        let photo_rows = items
            .iter()
            .filter(|item| matches!(item.kind, LibraryItemKind::Photos))
            .count();

        // One cached thumbnail resolution stands in for the first visible row.
        let tiny_png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFAAH/q842iQAAAABJRU5ErkJggg==";
        let encoded = format!("data:image/png;base64,{tiny_png}");
        let started = Instant::now();
        let first_thumbnail = decode_data_url(&encoded).expect("decoded thumbnail");
        let first_thumbnail_ms = started.elapsed().as_millis();

        let statm = std::fs::read_to_string("/proc/self/statm")
            .ok()
            .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
            .map(|pages| pages * 4096 / 1024)
            .unwrap_or(0);

        println!(
            "100k benchmark: setup {setup_ms} ms, count+groups {query_ms} ms, \
             virtual items {virtual_ms} ms, first thumbnail {first_thumbnail_ms} ms, \
             rss {statm} KiB, {total} photos, {photo_rows} photo rows, \
             {} groups, {} virtual items",
            groups.len(),
            items.len()
        );
        assert_eq!(total, 100_000);
        assert!(photo_rows >= total / 6 && photo_rows <= total / 6 + groups.len());
        assert_eq!(first_thumbnail.format, ImageFormat::Png);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_section_falls_back_to_library() {
        assert_eq!(Section::from_id("nope"), Section::Library);
    }

    #[test]
    fn theme_preferences_parse_and_resolve() {
        assert_eq!(
            ThemePreference::from_setting("LIGHT"),
            ThemePreference::Light
        );
        assert_eq!(ThemePreference::from_setting("dark"), ThemePreference::Dark);
        assert_eq!(
            ThemePreference::from_setting("system"),
            ThemePreference::System
        );
        assert_eq!(
            ThemePreference::from_setting("unknown"),
            ThemePreference::System
        );
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        assert_eq!(ThemePreference::System.as_setting(), "system");

        assert_eq!(
            ThemePreference::System.mode(WindowAppearance::Dark),
            Mode::Dark
        );
        assert_eq!(
            ThemePreference::Light.mode(WindowAppearance::Dark),
            Mode::Light
        );
        assert_eq!(
            ThemePreference::Dark.mode(WindowAppearance::Light),
            Mode::Dark
        );
    }

    #[test]
    fn opened_media_arg_accepts_paths_and_file_urls() {
        let path =
            std::env::temp_dir().join(format!("siegu-open-{}-{}.JPG", std::process::id(), "photo"));
        std::fs::write(&path, b"not-an-image").expect("test file");
        let path_arg = path.to_string_lossy().into_owned();
        let url_arg = Url::from_file_path(&path).expect("file url").to_string();
        assert_eq!(
            opened_media_arg(&["--flag".into(), path_arg.clone()]),
            Some(path.clone())
        );
        assert_eq!(opened_media_arg(&[url_arg]), Some(path.clone()));
        assert_eq!(opened_media_arg(&["notes.txt".into()]), None);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn windows_drive_paths_are_not_parsed_as_urls() {
        let path = "C:\\photos\\summer\\image.JPG";
        assert_eq!(path_from_open_arg(path), Some(PathBuf::from(path)));
        assert!(path_from_open_arg("file:///C:/photos/image.JPG").is_some());
        assert!(path_from_open_arg("https://example.com/image.JPG").is_none());
    }

    #[test]
    fn opened_media_request_resolves_relative_arguments() {
        let dir = std::env::temp_dir().join(format!("siegu-open-dir-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test dir");
        let file = dir.join("relative.png");
        std::fs::write(&file, b"not-an-image").expect("test file");
        let request = vec![
            dir.to_string_lossy().into_owned(),
            "relative.png".to_string(),
        ];
        assert_eq!(opened_media_request(&request), Some(file.clone()));
        std::fs::remove_file(file).ok();
        std::fs::remove_dir(dir).ok();
    }

    #[test]
    fn virtual_rows_map_to_absolute_photo_indices() {
        assert_eq!(row_bounds(0, 4, 10), (0, 4));
        assert_eq!(row_bounds(2, 4, 10), (8, 10));
        assert_eq!(row_bounds(3, 4, 10), (12, 10));
    }

    #[test]
    fn library_items_interleave_month_day_headers_and_photo_rows() {
        let groups = vec![
            PhotoDateGroup {
                key: "2026-03-20".into(),
                count: 3,
            },
            PhotoDateGroup {
                key: "2026-03-05".into(),
                count: 2,
            },
            PhotoDateGroup {
                key: "2025-12-31".into(),
                count: 3,
            },
            PhotoDateGroup {
                key: String::new(),
                count: 1,
            },
            PhotoDateGroup {
                key: "2025-11-30".into(),
                count: 0,
            },
        ];
        let items = library_items_for_groups(&groups, 2);
        assert_eq!(items.len(), 13);

        assert_eq!(items[0].kind, LibraryItemKind::Month);
        assert_eq!(
            (items[0].group, items[0].group_start, items[0].group_count),
            (0, 0, 5)
        );
        assert_eq!(items[1].kind, LibraryItemKind::Day);
        assert_eq!((items[1].group, items[1].group_count), (0, 3));
        assert_eq!(items[2].kind, LibraryItemKind::Photos);
        assert_eq!(
            (items[2].row, items[2].group_start, items[2].group_count),
            (0, 0, 3)
        );
        assert_eq!(items[4].kind, LibraryItemKind::Day);
        assert_eq!(
            (items[4].group, items[4].group_start, items[4].group_count),
            (1, 3, 2)
        );
        assert_eq!(items[6].kind, LibraryItemKind::Month);
        assert_eq!(
            (items[6].group, items[6].group_start, items[6].group_count),
            (2, 5, 3)
        );
        assert_eq!(items[7].kind, LibraryItemKind::Day);
        assert_eq!(items[10].kind, LibraryItemKind::Month);
        assert_eq!(
            (
                items[10].group,
                items[10].group_start,
                items[10].group_count
            ),
            (3, 8, 1)
        );
        assert_eq!(items[12].kind, LibraryItemKind::Photos);
        assert_eq!((items[12].row, items[12].group_start), (0, 8));
    }

    #[test]
    fn month_key_extracts_the_month_from_a_day_bucket() {
        assert_eq!(month_key("2026-03-20"), "2026-03");
        assert_eq!(month_key("2026-03"), "2026-03");
        assert_eq!(month_key(""), "");
        assert_eq!(month_key("not-a-date"), "");
    }

    #[test]
    fn month_name_keys_cover_all_twelve_months() {
        let keys: Vec<_> = (1..=12)
            .filter_map(|m| month_name_key(&m.to_string()))
            .collect();
        assert_eq!(keys.len(), 12);
        assert_eq!(keys[0], "january");
        assert_eq!(keys[11], "december");
        assert_eq!(month_name_key("13"), None);
        assert_eq!(month_name_key("03"), Some("march"));
    }

    #[test]
    fn step_index_wraps_within_the_active_grid() {
        assert_eq!(step_index(Some(0), -1, 3), Some(2));
        assert_eq!(step_index(Some(2), 1, 3), Some(0));
        assert_eq!(step_index(Some(1), 1, 3), Some(2));
        assert_eq!(step_index(None, 1, 3), Some(0));
        assert_eq!(step_index(None, -1, 3), Some(2));
        assert_eq!(step_index(Some(0), 1, 0), None);
    }

    #[test]
    fn scan_status_starts_idle_without_a_banner() {
        let status = ScanStatus::default();
        assert_eq!(status.phase, ScanPhase::Idle);
        assert!(status.phase.banner_severity().is_none());
    }

    #[test]
    fn folder_name_uses_the_last_path_component() {
        assert_eq!(folder_name("/tmp/photos/summer"), "summer");
        assert_eq!(folder_name("photos"), "photos");
    }

    #[test]
    fn viewer_detects_video_files_by_extension() {
        assert!(is_video_path("/photos/clip.MP4"));
        assert!(is_video_path("clip.mov"));
        assert!(!is_video_path("/photos/sunset.jpg"));
        assert!(!is_video_path("/photos/no-extension"));
    }

    #[test]
    fn viewer_exif_dimensions_prefer_pixel_dimensions() {
        let mut props = HashMap::new();
        props.insert("ImageWidth".to_string(), "4000".to_string());
        props.insert("ImageLength".to_string(), "3000".to_string());
        assert_eq!(exif_dimensions(&props).as_deref(), Some("4000 × 3000"));
        props.insert("PixelXDimension".to_string(), "6000".to_string());
        props.insert("PixelYDimension".to_string(), "4000".to_string());
        assert_eq!(exif_dimensions(&props).as_deref(), Some("6000 × 4000"));
    }

    #[test]
    fn plural_handles_singular_and_plural() {
        assert_eq!(plural(1, "face"), "1 face");
        assert_eq!(plural(2, "face"), "2 faces");
    }

    #[test]
    fn clip_respects_character_boundaries() {
        assert_eq!(clip("hello", 10), "hello");
        assert_eq!(clip("héllo", 3), "hél…");
    }

    #[test]
    fn human_bytes_formats_storage_counters() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(2 * 1024 * 1024), "2.0 MB");
        assert_eq!(human_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn device_counts_prefer_remote_values() {
        assert_eq!(effective_count(120, 8), 120);
        assert_eq!(effective_count(0, 8), 8);
    }

    #[test]
    fn device_icons_follow_platform_and_host() {
        assert_eq!(icon_for_os("linux", true), IconName::Monitor);
        assert_eq!(icon_for_os("android", false), IconName::Smartphone);
        assert_eq!(icon_for_os("ios", false), IconName::Smartphone);
        assert_eq!(icon_for_os("linux", false), IconName::Server);
        assert_eq!(icon_for_os("", false), IconName::HardDrive);
        assert_eq!(icon_for_os("windows", false), IconName::Monitor);
    }

    #[test]
    fn storage_color_matches_legacy_thresholds() {
        assert_eq!(storage_severity(74), Severity::Success);
        assert_eq!(storage_severity(75), Severity::Warning);
        assert_eq!(storage_severity(89), Severity::Warning);
        assert_eq!(storage_severity(90), Severity::Danger);
    }

    #[test]
    fn language_from_state_validates_stored_values() {
        let mut state = HashMap::new();
        assert_eq!(language_from_state(&state), "en");
        state.insert("language".to_string(), "pt-BR".to_string());
        assert_eq!(language_from_state(&state), "pt");
        state.insert("language".to_string(), "unknown".to_string());
        assert_eq!(language_from_state(&state), "en");
    }

    #[test]
    fn blank_map_url_uses_the_default_provider() {
        let mut state = HashMap::new();
        assert_eq!(map_tile_url_from_state(&state), DEFAULT_MAP_TILE_URL);
        state.insert("map_tile_url".to_string(), "  ".to_string());
        assert_eq!(map_tile_url_from_state(&state), DEFAULT_MAP_TILE_URL);
        state.insert(
            "map_tile_url".to_string(),
            " https://tiles.example.com/{z}/{x}/{y}.png ".to_string(),
        );
        assert_eq!(
            map_tile_url_from_state(&state),
            "https://tiles.example.com/{z}/{x}/{y}.png"
        );
    }

    #[test]
    fn map_tile_template_is_off_until_a_safe_url_is_available() {
        assert_eq!(
            map_tile_template("", "").as_deref(),
            Some("https://tile.openstreetmap.org/{z}/{x}/{y}.png")
        );
        assert_eq!(
            map_tile_template("ftp://tiles.example.com/{z}/{x}/{y}.png", ""),
            None
        );
        assert_eq!(
            map_tile_template("", "secret key").as_deref(),
            Some(DEFAULT_MAP_TILE_URL)
        );
        assert!(
            map_tile_template("https://tiles.example.com/{z}/{x}/{y}.png", "secret key")
                .as_deref()
                .is_some_and(|url| url.contains("key=secret+key"))
        );
    }

    #[test]
    fn only_custom_tile_provider_accepts_a_key() {
        assert!(!MapTileProvider::Osm.accepts_key());
        assert!(MapTileProvider::Custom.accepts_key());
        assert_eq!(
            MapTileProvider::from_setting("carto_light"),
            MapTileProvider::Custom
        );
        assert_eq!(
            MapTileProvider::from_setting("carto_voyager"),
            MapTileProvider::Custom
        );
    }

    #[test]
    fn map_route_timeline_wraps_in_both_directions() {
        assert_eq!(cycle_map_route_index(None, 0, 1), None);
        assert_eq!(cycle_map_route_index(None, 3, 1), Some(0));
        assert_eq!(cycle_map_route_index(Some(0), 3, -1), Some(2));
        assert_eq!(cycle_map_route_index(Some(2), 3, 1), Some(0));
        assert_eq!(cycle_map_route_index(Some(1), 3, 1), Some(2));
    }

    #[test]
    fn default_map_provider_is_selected_without_saved_settings() {
        assert_eq!(MapTileProvider::default(), MapTileProvider::Osm);
        assert_eq!(MapTileProvider::from_url(""), MapTileProvider::Osm);
        assert_eq!(
            MapTileProvider::from_setting("unknown"),
            MapTileProvider::Osm
        );
        assert_eq!(
            MapTileProvider::Osm.label_key(),
            "settings.map_provider_osm"
        );
    }

    #[test]
    fn map_tile_rendering_replaces_provider_placeholders() {
        let url = render_map_tile_url(
            "https://{s}.example.com/{z}/{x}/{y}{r}.png?key=abc",
            Tile { z: 4, x: 3, y: 5 },
        );
        assert_eq!(url, "https://c.example.com/4/3/5.png?key=abc");
    }

    #[test]
    fn safe_settings_hides_secrets() {
        let mut state = HashMap::new();
        state.insert("language".to_string(), "en".to_string());
        state.insert("signaling_token".to_string(), "secret".to_string());
        let settings = safe_settings(&state);
        assert_eq!(
            settings,
            vec![("language.label".to_string(), "en".to_string())]
        );
    }

    #[test]
    fn model_download_worker_has_a_tokio_reactor() {
        let dir = std::env::temp_dir().join(format!(
            "siegu-model-download-worker-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();

        spawn_model_download(dir, "not-a-model".to_string(), HashMap::new(), tx).unwrap();

        match rx.blocking_recv().expect("terminal download message") {
            ModelDownloadMessage::Failed(error) => {
                assert!(error.contains("unknown model"), "unexpected error: {error}");
            }
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn finished_or_failed_model_download_does_not_block_the_next_one() {
        let running = Some(ModelDownloadState::Running {
            model: "clip".to_string(),
            done: 1,
            total: 2,
        });
        let finished = Some(ModelDownloadState::Finished {
            model: "clip".to_string(),
        });
        let failed = Some(ModelDownloadState::Failed {
            model: "clip".to_string(),
            message: "boom".to_string(),
        });

        assert!(model_download_busy(&running));
        assert!(!model_download_busy(&finished));
        assert!(!model_download_busy(&failed));
        assert!(!model_download_busy(&None));
    }

    #[test]
    fn decode_data_url_handles_valid_and_invalid_inputs() {
        assert!(decode_data_url("").is_none());
        assert!(decode_data_url("not-a-data-url").is_none());
        assert!(decode_data_url("data:image/jpeg;base64,").is_none());
        assert!(decode_data_url("data:image/jpeg;base64,!!!").is_none());

        let img = decode_data_url("data:image/png;base64,AQID").expect("valid png bytes");
        assert_eq!(img.format, ImageFormat::Png);
        assert_eq!(img.bytes(), &[1, 2, 3]);
    }

    #[test]
    fn search_filters_map_to_core_photo_filter() {
        let mut filters = SearchFilterState::default();
        filters.person_ids = vec!["p1".into(), "p2".into()];
        filters.person_match = PersonMatch::Or;
        filters.person_alone = true;
        filters.location = Some("Paris".into());
        filters.tag = Some("beach".into());
        filters.date_from = Some("2026-01-01".into());
        filters.date_to = Some("2026-01-31 23:59:59".into());
        filters.aesthetics_min = Some(0.7);
        filters.camera = Some("Canon".into());
        filters.has_faces = true;
        filters.papers = true;
        filters.nsfw_only = true;
        filters.storage = SearchStorageFilter::NotStored;
        filters.sort = SearchSort::Best;

        let filter = filters.to_photo_filter();
        assert_eq!(filter.person_ids, vec!["p1".to_string(), "p2".to_string()]);
        assert_eq!(filter.person_match, PersonMatch::Or);
        assert!(filter.person_alone);
        assert_eq!(filter.location.as_deref(), Some("Paris"));
        assert_eq!(filter.tag.as_deref(), Some("beach"));
        assert_eq!(filter.date_from.as_deref(), Some("2026-01-01"));
        assert_eq!(filter.date_to.as_deref(), Some("2026-01-31 23:59:59"));
        assert_eq!(filter.aesthetics_min, Some(0.7));
        assert_eq!(filter.camera.as_deref(), Some("Canon"));
        assert!(filter.has_faces);
        assert!(filter.papers);
        assert!(filter.nsfw_only);
        assert!(!filter.stored_only);
        assert!(filter.not_stored_only);
        assert!(!filter.random);
        assert_eq!(filter.order_by.as_deref(), Some("best"));
        assert!(filters.is_active());
    }

    #[test]
    fn random_sort_uses_the_core_random_flag() {
        let mut filters = SearchFilterState::default();
        assert_eq!(
            filters.to_photo_filter().order_by.as_deref(),
            Some("newest")
        );

        filters.sort = SearchSort::Random;
        let filter = filters.to_photo_filter();
        assert!(filter.random);
        assert_eq!(filter.order_by, None);
    }

    #[test]
    fn cache_key_changes_with_query_switches_and_facets() {
        let base = PhotoFilter::default();
        let empty = photo_filter_signature("", false, false, &base);
        let query = photo_filter_signature("dog", false, false, &base);
        let favorites = photo_filter_signature("", true, false, &base);
        let videos = photo_filter_signature("", false, true, &base);
        let mut advanced = base.clone();
        advanced.has_faces = true;
        let advanced_key = photo_filter_signature("", false, false, &advanced);

        assert_ne!(empty, query);
        assert_ne!(empty, favorites);
        assert_ne!(empty, videos);
        assert_ne!(empty, advanced_key);

        let window = PhotoWindow {
            filter_key: empty.clone(),
            ..Default::default()
        };
        assert!(window.matches(&empty));
        assert!(!window.matches(&query));
    }

    #[test]
    fn date_filter_value_is_inclusive_for_a_plain_end_date() {
        assert_eq!(
            date_filter_value(" 2026-03-20 ", false).as_deref(),
            Some("2026-03-20")
        );
        assert_eq!(
            date_filter_value("2026-03-20", true).as_deref(),
            Some("2026-03-20 23:59:59")
        );
        assert_eq!(
            date_filter_value("2026-03-20 10:00", true).as_deref(),
            Some("2026-03-20 10:00")
        );
        assert_eq!(date_filter_value("  ", true), None);
    }

    #[test]
    fn clearing_a_chip_resets_its_related_values() {
        let mut filters = SearchFilterState::default();
        filters.person_ids = vec!["p1".into()];
        filters.person_match = PersonMatch::Or;
        filters.person_alone = true;
        filters.date_from = Some("2026-01-01".into());
        filters.date_to = Some("2026-01-31".into());
        filters.sort = SearchSort::Best;

        filters.clear_chip("people");
        assert!(filters.person_ids.is_empty());
        assert_eq!(filters.person_match, PersonMatch::And);
        filters.clear_chip("person_alone");
        filters.clear_chip("date_range");
        assert_eq!(filters.date_from, None);
        assert_eq!(filters.date_to, None);
        filters.clear_chip("sort");
        assert_eq!(filters.sort, SearchSort::Newest);
        assert!(!filters.is_active());
    }

    #[test]
    fn filtered_date_groups_keep_month_and_day_headers() {
        let groups = vec![
            PhotoDateGroup {
                key: "2026-04-02".into(),
                count: 2,
            },
            PhotoDateGroup {
                key: "2026-03-31".into(),
                count: 1,
            },
            PhotoDateGroup {
                key: "2025-12-24".into(),
                count: 3,
            },
        ];
        let items = library_items_for_groups(&groups, 2);
        let kinds: Vec<_> = items.iter().map(|item| item.kind).collect();
        assert_eq!(
            kinds,
            vec![
                LibraryItemKind::Month,
                LibraryItemKind::Day,
                LibraryItemKind::Photos,
                LibraryItemKind::Month,
                LibraryItemKind::Day,
                LibraryItemKind::Photos,
                LibraryItemKind::Month,
                LibraryItemKind::Day,
                LibraryItemKind::Photos,
                LibraryItemKind::Photos,
            ]
        );
        assert_eq!((items[0].group_start, items[0].group_count), (0, 2));
        assert_eq!((items[3].group_start, items[3].group_count), (2, 1));
        assert_eq!((items[6].group_start, items[6].group_count), (3, 3));
    }

    fn test_person(id: &str, name: &str) -> PersonWithFace {
        PersonWithFace {
            id: id.to_string(),
            name: name.to_string(),
            representative_crop: None,
            representative_face_id: None,
            encoded: None,
            embedding: None,
            face_count: 1,
        }
    }

    #[test]
    fn person_display_name_falls_back_for_unnamed_groups() {
        assert_eq!(person_display_name("Ada", "Other faces"), "Ada");
        assert_eq!(person_display_name("  ", "Other faces"), "Other faces");
    }

    #[test]
    fn merge_targets_exclude_the_source_and_label_unnamed_people() {
        let people = vec![
            test_person("a", ""),
            test_person("b", "Ada"),
            test_person("c", "Grace"),
        ];

        assert_eq!(
            person_option_rows(&people, "a", "Other faces"),
            vec![
                ("b".to_string(), "Ada".to_string()),
                ("c".to_string(), "Grace".to_string()),
            ]
        );
        assert_eq!(
            person_option_rows(&people, "b", "Other faces"),
            vec![
                ("a".to_string(), "Other faces".to_string()),
                ("c".to_string(), "Grace".to_string()),
            ]
        );
    }

    fn test_album(id: &str, name: &str, kind: AlbumKind) -> Album {
        Album {
            id: id.to_string(),
            name: name.to_string(),
            created_at: String::new(),
            cover_photo_id: None,
            sort_order: 0,
            item_count: 0,
            kind,
            rule: None,
            updated_at: None,
            share_count: 0,
        }
    }

    #[test]
    fn add_to_collection_only_offers_manual_albums() {
        let albums = vec![
            test_album("a", "Holiday", AlbumKind::Manual),
            test_album("b", "Best shots", AlbumKind::Smart),
            test_album("c", "Trip to Rome", AlbumKind::Trip),
            test_album("d", "Family", AlbumKind::Manual),
        ];

        assert_eq!(
            manual_album_rows(albums.iter()),
            vec![
                ("a".to_string(), "Holiday".to_string()),
                ("d".to_string(), "Family".to_string()),
            ]
        );
    }

    #[test]
    fn sync_progress_bar_tracks_completed_files() {
        let progress = sync_progress_from_payload(&serde_json::json!({
            "status": "transfer",
            "phase": "syncing",
            "items_completed": 3,
            "items_total": 4,
            "progress": 99.0,
        }));
        assert_eq!(progress.percent, 75.0);
        assert_eq!(progress.items_completed, 3);
        assert_eq!(progress.items_total, 4);
        assert!(is_syncing_status(&progress.status));
    }

    #[test]
    fn syncing_status_matches_the_vue_terminal_statuses() {
        assert!(is_syncing_status("transfer"));
        assert!(!is_syncing_status("idle"));
        assert!(!is_syncing_status("Finished"));
        assert!(!is_syncing_status("Up to date"));
        assert!(!is_syncing_status("All files synced"));

        let mut state = SyncUiState::default();
        state.apply_progress(sync_progress_from_payload(&serde_json::json!({
            "status": "Up to date",
            "phase": "completed",
            "items_completed": 4,
            "items_total": 4,
        })));
        assert!(!state.syncing);
        assert_eq!(state.progress.percent, 100.0);
    }

    #[test]
    fn sync_error_accepts_legacy_string_and_typed_object_payloads() {
        assert_eq!(sync_error_message(&serde_json::json!("offline")), "offline");
        assert_eq!(
            sync_error_message(&serde_json::json!({
                "message": "Not connected to a device",
                "code": "NO_PEER"
            })),
            "Not connected to a device"
        );
    }

    #[test]
    fn webrtc_states_map_to_the_vue_connection_values() {
        assert_eq!(
            sync_connection_from_state("Peer Connected"),
            Some(SyncConnection::Connected)
        );
        assert_eq!(
            sync_connection_from_state("Waiting for peer"),
            Some(SyncConnection::Idle)
        );
        assert_eq!(
            sync_connection_from_state("Peer Offline"),
            Some(SyncConnection::Offline)
        );
        assert_eq!(sync_connection_from_state("Sync started"), None);
    }
}
