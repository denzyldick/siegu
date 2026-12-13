import { invoke } from '@/services/invoke';
import { platform } from '@tauri-apps/plugin-os';
import type { MediaItem, ListFilesOptions } from '@/types/media';
import type {
  Person,
  PersonCooccurrence,
  PersonShare,
  UnnamedFace,
  FaceNameSuggestion,
  NameSuggestionReview,
} from '@/types/person';
import type { PairingCodes, DiscoveredHost } from '@/types/sync';
import type { SearchFacetsData, DayCount } from '@/types/search';
import type { Album, AlbumSection } from '@/types/albums';

export class TauriError extends Error {
  constructor(
    public command: string,
    public originalError: unknown,
  ) {
    super(`Tauri command '${command}' failed: ${String(originalError)}`);
    this.name = 'TauriError';
  }
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args ?? {});
  } catch (error) {
    throw new TauriError(command, error);
  }
}

function parseJsonArray<T>(raw: string): T[] {
  return JSON.parse(raw) as T[];
}

function parseJsonObject<T>(raw: string): T {
  return JSON.parse(raw) as T;
}

export async function getOs(): Promise<string> {
  return call<string>('get_os');
}

export async function isInitialized(): Promise<boolean> {
  return call<boolean>('is_initialized');
}

export async function markOnboardingComplete(): Promise<void> {
  await call<unknown>('mark_onboarding_complete');
}

export async function scanFiles(): Promise<void> {
  await call<unknown>('scan_files');
}

export async function listFiles(options: ListFilesOptions): Promise<MediaItem[]> {
  const raw = await call<string>('list_files', {
    offset: options.offset,
    limit: options.limit,
    query: options.query ?? '',
    scan: options.scan ?? false,
    favoritesOnly: options.favoritesOnly ?? false,
    videosOnly: options.videosOnly ?? false,
    personIds: options.personIds ?? null,
    personExcludeIds: options.personExcludeIds ?? null,
    personMatch: options.personMatch ?? null,
    personAlone: options.personAlone ?? false,
    location: options.location ?? null,
    tag: options.tag ?? null,
    dateFrom: options.dateFrom ?? null,
    dateTo: options.dateTo ?? null,
    hasFaces: options.hasFaces ?? false,
    aestheticsMin: options.aestheticsMin ?? null,
    camera: options.camera ?? null,
    papers: options.papers ?? false,
    nsfwOnly: options.nsfwOnly ?? false,
    storedOnly: options.storedOnly ?? false,
    notStoredOnly: options.notStoredOnly ?? false,
    random: options.random ?? false,
    orderBy: options.orderBy ?? null,
    albumId: options.albumId ?? null,
  });
  return parseJsonArray<MediaItem>(raw);
}

export async function getPhotoById(id: number): Promise<MediaItem | null> {
  const raw = await call<string>('get_photo_by_id', { id });
  if (raw === 'null') return null;
  return parseJsonObject<MediaItem>(raw);
}

export async function getPhotoOcr(id: number): Promise<string> {
  return call<string>('get_photo_ocr', { id });
}

export async function getPhotoEncodedBatch(ids: number[]): Promise<Record<number, string>> {
  return call<Record<number, string>>('get_photo_encoded_batch', { ids });
}

export async function getPhotosByIds(ids: Array<string | number>): Promise<MediaItem[]> {
  const raw = await call<string>('get_photos_by_ids', { ids });
  return parseJsonArray<MediaItem>(raw);
}

export async function toggleFavorite(id: number): Promise<boolean> {
  return call<boolean>('toggle_favorite', { id });
}

export async function setFavorites(
  ids: Array<string | number>,
  favorite: boolean,
): Promise<number> {
  return call<number>('set_favorites', { ids, favorite });
}

export async function trashPhoto(id: string): Promise<boolean> {
  return call<boolean>('trash_photo', { id });
}

export async function restorePhoto(id: string): Promise<boolean> {
  return call<boolean>('restore_photo', { id });
}

export async function emptyTrash(): Promise<number> {
  return call<number>('empty_trash');
}

export async function countTrash(): Promise<number> {
  return call<number>('count_trash');
}

export async function listTrash(limit: number = 100): Promise<MediaItem[]> {
  const json = await call<string>('list_trash', { limit });
  return JSON.parse(json) as MediaItem[];
}

export async function setWallpaper(path: string): Promise<void> {
  await call<unknown>('set_wallpaper', { path });
}

export async function getHeatmapData(): Promise<
  Array<{ id: number; latitude: number; longitude: number }>
> {
  const raw = await call<string>('get_heatmap_data');
  return parseJsonArray<{ id: number; latitude: number; longitude: number }>(raw);
}

export async function getMediaServerPort(): Promise<number> {
  return call<number>('get_media_server_port');
}

export async function getIndexingStatus(): Promise<number> {
  return call<number>('get_indexing_status');
}

export async function getUnindexedCount(): Promise<number> {
  return call<number>('get_unindexed_count');
}

export async function indexFaces(): Promise<void> {
  await call<unknown>('index_faces');
}

export async function analyzePhoto(id: number): Promise<void> {
  await call<unknown>('analyze_photo', { id });
}

export async function analyzePhotoModel(id: number, modelId: string): Promise<void> {
  await call<unknown>('analyze_photo_model', { id, modelId });
}

export async function analyzeModel(modelId: string): Promise<void> {
  await call<unknown>('analyze_model', { modelId });
}

export async function abortIndexing(): Promise<void> {
  await call<unknown>('abort_indexing');
}

export async function pauseIndexing(): Promise<void> {
  await call<unknown>('pause_indexing');
}

export async function resumeIndexing(): Promise<void> {
  await call<unknown>('resume_indexing');
}

export async function addDirectory(path: string): Promise<void> {
  await call<unknown>('add_directory', { path });
}

export async function removeDirectory(path: string): Promise<void> {
  await call<unknown>('remove_directory', { path });
}

export async function removeDirectoryFull(path: string): Promise<void> {
  await call<unknown>('remove_directory_full', { path });
}

export async function listDirectories(): Promise<string[]> {
  const raw = await call<string>('list_directories');
  return parseJsonArray<string>(raw);
}

export async function getPeople(): Promise<Person[]> {
  const raw = await call<string>('get_people');
  return parseJsonArray<Person>(raw);
}

export async function getUnnamedFaces(offset = 0, limit = 50): Promise<Person[]> {
  const raw = await call<string>('get_unnamed_faces', { offset, limit });
  return parseJsonArray<Person>(raw);
}

export async function countUnnamedFaces(): Promise<number> {
  return call<number>('count_unnamed_faces');
}

export async function suggestNamesForUnnamedFaces(
  threshold?: number,
): Promise<FaceNameSuggestion[]> {
  const raw = await call<string>('suggest_names_for_unnamed_faces', {
    threshold,
  });
  return parseJsonArray<FaceNameSuggestion>(raw);
}

export async function applyNameSuggestions(
  threshold?: number,
  autoThreshold?: number,
): Promise<NameSuggestionReview> {
  const raw = await call<string>('apply_name_suggestions', {
    threshold,
    autoThreshold,
  });
  return parseJsonObject<NameSuggestionReview>(raw);
}

export async function getPersonPhotos(personId: string): Promise<MediaItem[]> {
  const raw = await call<string>('get_person_photos', { personId });
  return parseJsonArray<MediaItem>(raw);
}

// These RPC handlers require string ids (`payload.must_str`); pass them as
// strings so numeric ids from the UI don't fail with "must be a string".
export async function getPersonFaces(personId: number | string): Promise<UnnamedFace[]> {
  const raw = await call<string>('get_person_faces', { personId: String(personId) });
  return parseJsonArray<UnnamedFace>(raw);
}

export async function getFacesForPhoto(photoId: number | string): Promise<UnnamedFace[]> {
  const raw = await call<string>('get_faces_for_photo', { photoId: String(photoId) });
  return parseJsonArray<UnnamedFace>(raw);
}

export async function getPersonCooccurrences(
  personId: number | string,
): Promise<PersonCooccurrence[]> {
  const raw = await call<unknown>('get_person_cooccurrences', { personId: String(personId) });
  if (Array.isArray(raw)) return raw as PersonCooccurrence[];
  return parseJsonArray<PersonCooccurrence>(typeof raw === 'string' ? raw : JSON.stringify(raw));
}

// Face/person ids are TEXT in the database; these handlers require strings.
export async function assignNameToFace(faceId: number | string, name: string): Promise<string> {
  // The backend merges into an existing person when the name already exists
  // and returns that person's id; otherwise it names the anonymous group and
  // returns its id. Callers need it to update the in-memory lists in place.
  return call<string>('assign_name_to_face', { faceId: String(faceId), name });
}

export async function renamePerson(id: number | string, newName: string): Promise<void> {
  await call<unknown>('rename_person', { id: String(id), newName });
}

export async function mergePeople(fromId: number | string, toId: number | string): Promise<void> {
  await call<unknown>('merge_people', { fromId: String(fromId), toId: String(toId) });
}

/**
 * Person-based live sharing (issue #17, paid tier). The backend returns
 * JSON strings for the stringified commands; `stop_person_share` returns a
 * plain boolean. Errors surface as TauriError — including the Pro error
 * ("person sharing requires Pro …") when the tier is not paid.
 */
export async function startPersonShare(
  personId: string,
  recipientDeviceId: string,
): Promise<PersonShare> {
  const raw = await call<string>('start_person_share', {
    person_id: personId,
    recipient_device_id: recipientDeviceId,
  });
  return parseJsonObject<PersonShare>(raw);
}

export async function stopPersonShare(shareId: number): Promise<boolean> {
  return call<boolean>('stop_person_share', { share_id: shareId });
}

export async function listPersonShares(): Promise<PersonShare[]> {
  const raw = await call<string>('list_person_shares', {});
  return parseJsonArray<PersonShare>(raw);
}

export async function listPersonSharePhotos(personId: string): Promise<unknown[]> {
  const raw = await call<string>('list_person_share_photos', { person_id: personId });
  return parseJsonArray<unknown>(raw);
}

export async function deleteFace(faceId: number | string): Promise<void> {
  await call<unknown>('delete_face', { faceId: String(faceId) });
}

export async function searchFacets(): Promise<SearchFacetsData> {
  const raw = await call<string>('search_facets');
  return parseJsonObject<SearchFacetsData>(raw);
}

export async function dayCounts(from: string, to: string): Promise<DayCount[]> {
  return call<DayCount[]>('day_counts', { from, to });
}

export async function checkModels(): Promise<string[]> {
  return call<string[]>('check_models');
}

export async function downloadModels(models: string[]): Promise<void> {
  await call<unknown>('download_models', { models });
}

export async function saveConfig(key: string, value: string): Promise<void> {
  await call<unknown>('save_config', { key, value });
}

export async function getConfig(): Promise<Record<string, string>> {
  const raw = await call<string>('get_config');
  return parseJsonObject<Record<string, string>>(raw);
}

export async function getLastScanTime(): Promise<string> {
  return call<string>('get_last_scan_time');
}

export async function getLogs(
  limit: number,
): Promise<Array<{ timestamp: string; message: string; level: string }>> {
  const raw = await call<string>('get_logs', { limit });
  return parseJsonArray<{ timestamp: string; message: string; level: string }>(raw);
}

export async function clearLogs(): Promise<void> {
  await call<unknown>('clear_logs');
}

export async function cleanupDatabase(confirm: boolean): Promise<void> {
  await call<unknown>('cleanup_database', { confirm });
}

export async function resolvePhotoLocations(): Promise<void> {
  await call<unknown>('resolve_photo_locations');
}

export async function getLocationNames(): Promise<void> {
  await call<unknown>('get_location_names');
}

export async function initializeSyncFolder(path: string): Promise<void> {
  await call<unknown>('initialize_sync_folder', { path });
}

export async function requestStartSync(): Promise<void> {
  await call<unknown>('request_start_sync');
}

export async function enterViewOnly(): Promise<void> {
  await call<unknown>('enter_view_only');
}

export async function fetchOriginal(id: string): Promise<void> {
  await call<unknown>('fetch_original', { id });
}

export interface StorageUsage {
  used: number;
  quota: number;
}

export async function getStorageUsage(): Promise<StorageUsage> {
  return call<StorageUsage>('storage_usage');
}

export async function autoReconnect(discoveredUrl?: string | null): Promise<boolean> {
  return call<boolean>('auto_reconnect', { discoveredUrl: discoveredUrl ?? null });
}

interface DeviceRawRow {
  device_id: string;
  name: string;
  ip: string;
  port: number;
  device_type: string;
  os: string;
  photo_count: number;
  video_count: number;
  remote_photo_count: number;
  remote_video_count: number;
  storage_used: number;
  storage_capacity: number;
}

function deviceIconForType(deviceType: string): string {
  const t = deviceType.toLowerCase();
  if (t.includes('android')) return 'mdi-cellphone-android';
  if (t.includes('ios') || t.includes('iphone')) return 'mdi-cellphone-iphone';
  if (t.includes('mac')) return 'mdi-laptop';
  if (t.includes('server')) return 'mdi-server';
  if (t.includes('windows')) return 'mdi-microsoft-windows';
  return 'mdi-devices';
}

export async function listDevices(): Promise<
  Array<{
    id: string;
    title: string;
    icon: string;
    os: string;
    photo_count: number;
    video_count: number;
    remote_photo_count: number;
    remote_video_count: number;
    host: string;
    subtitle: string;
    storage_used: number;
    storage_capacity: number;
  }>
> {
  const raw = await call<unknown>('list_devices');
  const rows: DeviceRawRow[] =
    typeof raw === 'string' ? parseJsonArray<DeviceRawRow>(raw) : ((raw as DeviceRawRow[]) ?? []);
  return rows.map((d) => ({
    id: d.device_id,
    title: d.name,
    icon: deviceIconForType(d.device_type),
    os: d.os || 'unknown',
    photo_count: d.photo_count ?? 0,
    video_count: d.video_count ?? 0,
    remote_photo_count: d.remote_photo_count ?? 0,
    remote_video_count: d.remote_video_count ?? 0,
    host: '',
    subtitle: '',
    storage_used: d.storage_used ?? 0,
    storage_capacity: d.storage_capacity ?? 0,
  }));
}

export async function removeDevice(id: string): Promise<void> {
  await call<unknown>('remove_device', { id });
}

export async function renameDevice(id: string, newName: string): Promise<void> {
  await call<unknown>('rename_device', { id, newName });
}

export async function generatePairingCodes(): Promise<PairingCodes> {
  return call<PairingCodes>('generate_pairing_codes');
}

export async function hashPairingCode(input: string): Promise<string> {
  return call<string>('hash_pairing_code', { input });
}

export async function startWebrtcSession(
  roomId: string,
  isInitiator: boolean,
  signalingUrl: string,
): Promise<void> {
  await call<unknown>('start_webrtc_session', { roomId, isInitiator, signalingUrl });
}

export async function stopWebrtcSession(): Promise<void> {
  await call<unknown>('stop_webrtc_session');
}

export async function startLanHost(
  roomId: string,
  isInitiator: boolean,
): Promise<{ ip: string; port: number }> {
  return call<{ ip: string; port: number }>('start_lan_host', { roomId, isInitiator });
}

export interface AlbumShareInfo {
  url: string;
  room_id: string;
  port: number;
  mode: string;
  duration_min: number;
}

export async function startAlbumShare(
  albumId: string,
  mode: 'timed' | 'one_time',
  durationMin: number,
): Promise<AlbumShareInfo> {
  return call<AlbumShareInfo>('start_album_share', { albumId, mode, durationMin });
}

export async function stopAlbumShare(): Promise<void> {
  await call<unknown>('stop_album_share');
}

function currentPlatform(): string | null {
  try {
    const p = platform();
    return p && p.length > 0 ? p : null;
  } catch {
    // Not running with the Tauri OS plugin available (e.g. plain browser preview).
    return null;
  }
}

export const isTauri = currentPlatform() !== null;
export const isAndroid = currentPlatform() === 'android';

export async function pingMdnsPlugin(): Promise<boolean> {
  if (!isTauri || !isAndroid) return false;
  const r = await invoke<{ ok: boolean }>('plugin:mdns|ping');
  return r.ok;
}

export async function discoverLanDevices(timeoutSecs: number = 3): Promise<DiscoveredHost[]> {
  // mDNS LAN discovery is Tauri-only (Rust command / Android NsdManager). In a
  // plain-browser build there is no `invoke`, so return no hosts instead of
  // throwing a 'Cannot read properties of undefined (reading invoke)' error.
  if (!isTauri) return [];
  if (isAndroid) {
    const result = await invoke<{ hosts: string }>('plugin:mdns|discover', { timeoutSecs });
    return JSON.parse(result.hosts);
  }
  return call<DiscoveredHost[]>('discover_lan_devices', { timeoutSecs });
}

export async function joinNetwork(roomId: string): Promise<void> {
  await call<unknown>('join_network', { roomId });
}

export async function listAlbums(): Promise<Album[]> {
  const raw = await call<string>('list_albums');
  return parseJsonArray<Album>(raw);
}

export async function createAlbum(name: string): Promise<Album> {
  const raw = await call<string>('create_album', { name });
  return parseJsonObject<Album>(raw);
}

export async function renameAlbum(albumId: string, name: string): Promise<void> {
  await call<unknown>('rename_album', { albumId, name });
}

export async function deleteAlbum(albumId: string): Promise<void> {
  await call<unknown>('delete_album', { albumId });
}

export async function clearDismissedTrips(): Promise<number> {
  return call<number>('clear_dismissed_trips');
}

export async function syncTrips(): Promise<number> {
  return call<number>('sync_trips');
}

export async function getAlbum(albumId: string): Promise<Album | null> {
  const raw = await call<string>('get_album', { albumId });
  if (raw === 'null') return null;
  return parseJsonObject<Album>(raw);
}

export async function getAlbumSections(): Promise<AlbumSection[]> {
  const raw = await call<string>('get_album_sections');
  return parseJsonArray<AlbumSection>(raw);
}

export interface ClipCategory {
  name: string;
  count: number;
  previews: string[];
}

export async function getClipCategories(): Promise<ClipCategory[]> {
  const raw = await call<string>('get_clip_categories');
  return parseJsonArray<ClipCategory>(raw);
}

export async function createSmartAlbum(
  name: string,
  rule: unknown,
  kind: 'smart' | 'trip',
): Promise<Album> {
  const raw = await call<string>('create_smart_album', {
    name,
    rule: JSON.stringify(rule),
    kind,
  });
  return parseJsonObject<Album>(raw);
}

export async function updateSmartAlbumRule(albumId: string, rule: unknown): Promise<void> {
  await call<unknown>('update_smart_album_rule', {
    albumId,
    rule: JSON.stringify(rule),
  });
}

export async function addAlbumItems(albumId: string, photoIds: string[]): Promise<void> {
  await call<unknown>('add_album_items', { albumId, photoIds });
}

export async function removeAlbumItems(albumId: string, photoIds: string[]): Promise<void> {
  await call<unknown>('remove_album_items', { albumId, photoIds });
}

export async function reorderAlbum(albumId: string, orderedIds: string[]): Promise<void> {
  await call<unknown>('reorder_album', { albumId, orderedIds });
}

export async function getAlbumContents(
  albumId: string,
  offset: number,
  limit: number,
): Promise<MediaItem[]> {
  const raw = await call<string>('get_album_contents', { albumId, offset, limit });
  return parseJsonArray<MediaItem>(raw);
}
