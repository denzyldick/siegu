# siegu-runtime

The UI-agnostic seam between Siegu apps and `siegu-core`. It has **no Tauri
dependency**, so GPUI, the Tauri shell and the web guest can share one
application lifecycle.

## Public API

| Type | Purpose |
| --- | --- |
| `RuntimeConfig` | Config directory, executor threads, ML toggle, batch size, shutdown timeout. |
| `Runtime::start(config) -> (Runtime, UnboundedReceiver<RuntimeEvent>)` | Bring up the executor, database and ML worker; hand the caller the single event receiver. |
| `Runtime::shutdown()` | Signal shutdown, emit the terminal event and drain Tokio work. |
| `RuntimeEvents` / `RuntimeEventChannel` | Cloneable publisher and typed event channel. |
| `RuntimeEvent` | Typed lifecycle, ML, scan and sync events. |
| `RuntimeAnalysisCallbacks` | Adapts `siegu-core` ML callbacks into `RuntimeEvent`s. |
| `MlEventBridge` | Shared ML-to-event bridge: payloads, throttles and ETA, with platform hooks. |
| `MlEventSink` / `MlBridgeHooks` | Where a client sends bridge events and how it supplies platform side effects. |
| `DatabaseFactory` / `FileDatabaseFactory` | How a runtime obtains its database handle. |
| `scan_library` / `ScanRequest` / `ScanSummary` | One walk → extract → batch → persist → prune → trip-sync pipeline for every client. |
| `ScanEvent` / `ScanEventSink` | Typed scan progress; `tauri_events()` yields the exact legacy Vue payloads. |
| `MediaWatcher` / `WatchSink` | `notify` backend, 60-second rescan debounce and live watched-folder set. |
| `RescanDebounce` / `folder_diff` / `is_media_change` | Pure helpers behind the watcher, covered by unit tests. |
| `Services` / `LibraryService` / `AlbumService` / `DuplicatesService` / `SuggestionService` / `SearchService` / `ModelService` / `MaintenanceService` / `DeviceService` / … | Typed library/album/people/search/model/maintenance/device reads and duplicate/folder/onboarding operations returning `RuntimeResult`, with no JSON strings. |
| `MediaServer` | Loopback `/media`, `/thumb`, `/remote` server with allowlisted roots and byte ranges. |
| `SyncBridge` | Shared WebRTC state/log/progress event names and throttle; adapters supply a bus. |
| `RuntimeError` / `RuntimeResult` | Recoverable startup and shutdown failures. |

`Runtime` exposes `database()`, `ml()`, `events()`, `tokio_handle()` and
`shutdown_coordinator()` so adapters can build higher-level services on top
without reaching into framework-specific globals.

## Design notes

- `start` refuses to run inside an existing Tokio runtime (`NestedRuntime`).
  The runtime owns its executor so shutdown is deterministic for every UI.
- `RuntimeEvent::Custom` preserves untyped core event names and payloads, which
  lets the Vue client keep receiving its existing Tauri events unchanged.
- `MlEventBridge` owns the ML payload shapes, ~1/sec progress throttle, ~10 Hz
  activity throttle and EWMA-based ETA. Tauri now supplies only a sink that
  forwards to `AppHandle::emit` plus hooks for caption lookup, sync and exit;
  the Vue event names and payloads are unchanged.
- `should_abort()` on the ML callbacks reads the runtime's shutdown flag, so a
  bulk analysis job stops when the runtime stops.
- `scan_library` is synchronous by design: callers run it on their own
  background thread/task. The GPUI desktop and the Tauri shell both use it, so
  discovery, batching, HEIC thumbnails, pruning and trip sync live in one place.
  `ScanEventSink` keeps UI frameworks out of the loop: Tauri forwards
  `ScanEvent::tauri_events()` and GPUI maps the same events onto its own scan
  channel. Vue's `scan-progress`, `photos-refreshed` and `scan-memory-blocked`
  payloads are byte-for-byte unchanged.
- `MediaWatcher` owns the `notify` backend, media-event classification and the
  60-second rescan debounce. A host supplies a `WatchSink` for the notification
  and scan trigger. `refresh_folders()` re-reads configured folders after an
  add/remove, so the Tauri watcher no longer watches only the startup snapshot.
  Tests cover debounce, clock jumps, removal diffs and live watch refresh.
- `Services` opens the library through a `DatabaseFactory` for every call. The
  GPUI shell now consumes library, people, album, directory, duplicates, config
  and model services for viewer metadata, drill-downs, folder/onboarding state,
  favorites, duplicate trashing, settings and startup reads, so a corrupt
  library produces a recoverable error and an empty view instead of a panic.
  Methods return Rust types (`LibraryBrowse`, `Photo`, `Album`, `StoryCard`, …); the
  Tauri `rpc::dispatch` JSON format is deliberately unchanged. `DirectoryService`
centralizes watched-folder and onboarding state; the Tauri directory commands
now call it on `tauri::async_runtime::spawn_blocking` and keep their legacy
string/bool return shapes. `SuggestionService` does the same for the search
dropdown: Tauri still returns the JSON string the Vue client parses, while the
runtime works with typed `SearchSuggestion` values. `SearchService` completes
that split: Tauri's `find_stories`, `search_facets` and `day_counts` keep their
JSON string / typed array shapes while the runtime owns stories, facets and
calendar-day aggregation. `ModelService` covers the ML status queries and the
`indexing_mode` write; worker-channel job dispatch remains in the client that
owns it. `MaintenanceService` owns last-scan time, place backfill, location
names and confirmed library wipes; Tauri keeps the scan guard and user-facing
log lines around those calls. `Database::wipe_all_data` now suspends FK checks
for the delete pass, so libraries with photos linked to places can be reset.
`DuplicatesService` now covers exact/perceptual groups, stats, selected-member
trashing and the on-demand CLIP backfill; Tauri keeps only the progress event
emission around the scan.
`AlbumService` now owns album CRUD, smart-album rules, membership ordering,
sections, clip categories and trip sync/clear; Tauri preserves its JSON string /
typed scalar return shapes and fallbacks around the blocking delegate.
`PeopleService` now covers unnamed groups, face lookups/deletes, top tags and
name/merge writes; the Tauri adapter keeps only the `ProcessAll` job dispatch
around those writes. `LibraryService` now owns single-photo/batch reads, the
full `list_files` filter surface (including mirror merging), favorites,
OCR/transcript, model timings, heatmap points and the trash lifecycle; the
Tauri photo commands are blocking delegates with their old `null` / `[]` /
scalar fallbacks.
License verification, model feasibility and scan preflight now read config and
watched folders through `ConfigService` / `StorageService` instead of opening
SQLite in the Tauri adapters. `DeviceService` owns the peer inventory and saved
session read/write/clear; the Tauri sync commands keep their log lines,
`Config error` and `[]` fallbacks around the blocking delegate. Session save,
album-share config reads, sync-folder persistence and auto-reconnect now go
through the services too, so `commands/sync.rs` no longer opens SQLite directly.
`Database::clear_session` deletes session keys explicitly, because `set_state`
merges rather than replaces the config map.
- `MediaServer` owns the HTTP thread, the canonicalized directory allowlist
  (monitored folders plus the resolved sync target) and stable thumbnail ETags.
  `/media` supports single byte ranges for video seeking. Tauri now keeps only
  a `MediaServerState` handle; tests cover sibling-prefix/symlink escapes,
  range requests and the on-disk thumbnail cache.
- `SyncBridge` owns the `webrtc-state`, `sync-progress` and `sync-error` payloads
  and the 250 ms chunk throttle. `TauriRuntimeBus` forwards them to the Vue
  client, so the bridge is shared while framework glue stays in the adapter.
- `Database::open` returns errors for a corrupt library or failed migration;
  the factory and watcher propagate them as `RuntimeError`. `Database::new`
  remains the panicking convenience wrapper for legacy call sites.

## Follow-up issues

- #74 scan orchestration (done): both clients now call `scan_library`.
- #75 watcher (done): Tauri keeps only a `WatchSink` adapter and a state handle.
- #76 media server and sync bridge (partial): both now live in the runtime. The
  Tauri sync callbacks still emit the legacy Vue events and own RPC reply
  bookkeeping, but their SQLite writes (peer counts, registration, library
  stats, last-seen, album share views, sync path/folders and pending counts)
  now go through `DeviceService`, `AlbumService`, `ConfigService` and
  `StorageService`.
- #77 ML bridge (done): the typed `RuntimeEvents` adapters remain for GPUI; the
  Tauri shell now uses `MlEventBridge` with a thin platform sink. Sync bridge
  follow-ups continue under #76.
- #78 typed services and fallible database open (partial: `Database::open`, a
  `DatabaseFactory` and typed library/album/people/duplicates/config/storage/
  device/directory/suggestion/search/model services are in place. GPUI no
  longer constructs `Database` directly outside the ignored benchmark fixture;
  viewer metadata, drill-downs, folders/onboarding, favorites, duplicate
  trashing, settings and startup reads all go through services. Tauri's
  `transport.rs`, `startup.rs` and `ml.rs` glue also uses config, maintenance
  and device/library services for device identity, thumbnail warm-up and ML
  hook checks. The legacy JSON command wrappers stay unchanged; only test
  fixtures still seed rows with a raw connection).
- #79 Tauri commands become thin delegates and the E2E suite stays green
  (partial: config, directory, `list_objects`, search, album, people/faces,
  duplicate, photo/trash, ML/indexing, license/model/scan config reads, device
  inventory, session state, sync setup, sync callback writes, CLIP backfill and
  maintenance commands delegate to runtime services; `src-tauri/src/commands`
  no longer opens SQLite directly. Only the Vue event/RPC glue remains
  client-specific. The face-grouping, sync and view-only shell E2E scripts all
  pass locally against the release CLI).
