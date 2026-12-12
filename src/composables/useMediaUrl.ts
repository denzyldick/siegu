import { ref, watch, type Ref } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import { getMediaServerPort } from '@/services/tauri';
import { isVideoFile } from '@/types/media';
import { resolveBackendMedia } from '@/services/backend/mediaRegistry';
import type { MediaItem } from '@/types/media';
import type { MediaKind } from '@/services/backend/interface';

const sharedPort = ref<number | null>(null);
let portPromise: Promise<number | null> | null = null;

const mediaCache = new Map<string, string>();
const MEDIA_CACHE_MAX = 2000;

function cacheKey(item: MediaItem, kind: MediaKind): string {
  return `${kind}:${item.id}`;
}

function cacheGet(item: MediaItem, kind: MediaKind): string | null {
  return mediaCache.get(cacheKey(item, kind)) ?? null;
}

function revokeBlobUrl(url: string): void {
  if (url.startsWith('blob:')) {
    try {
      URL.revokeObjectURL(url);
    } catch {
      // Revoking an already-revoked blob URL is harmless.
    }
  }
}

function cacheSet(item: MediaItem, kind: MediaKind, url: string): void {
  if (mediaCache.size >= MEDIA_CACHE_MAX) {
    const oldestKey = mediaCache.keys().next().value as string;
    const oldestUrl = mediaCache.get(oldestKey);
    if (oldestUrl) revokeBlobUrl(oldestUrl);
    mediaCache.delete(oldestKey);
  }
  mediaCache.set(cacheKey(item, kind), url);
}

export function invalidateMediaUrl(itemId: string | number, kind?: MediaKind): void {
  const id = String(itemId);
  if (kind) {
    const key = `${kind}:${id}`;
    const url = mediaCache.get(key);
    if (url) revokeBlobUrl(url);
    mediaCache.delete(key);
    return;
  }
  for (const k of [`thumb:${id}`, `original:${id}`]) {
    const url = mediaCache.get(k);
    if (url) revokeBlobUrl(url);
    mediaCache.delete(k);
  }
}

async function ensurePort(): Promise<number | null> {
  if (sharedPort.value !== null) return sharedPort.value;
  if (portPromise !== null) return portPromise;

  portPromise = (async () => {
    try {
      sharedPort.value = (await getMediaServerPort()) ?? null;
      return sharedPort.value;
    } catch (error) {
      console.error('[useMediaUrl] Failed to get media server port:', error);
      portPromise = null;
      return null;
    }
  })();

  return portPromise;
}

export function useMediaUrl() {
  void ensurePort();

  // ── Tauri-only: media streams from the local media-server HTTP routes.
  //    Only meaningful on desktop; in browser modes the port stays null and
  //    components must use the mode-aware `thumbSrc`/`originalSrc`/`videoSrc`
  //    below, which delegate to the active Backend (`/media|/thumb` on webHost,
  //    WebRTC blob on guest).

  // Native CEF ships without proprietary codecs, so videos are served through
  // `/video` (transcoded to WebM on demand). Images still use `/media`.
  function videoUrl(location: string): string | null {
    if (!sharedPort.value || !location) return null;
    const encoded = encodeURIComponent(location);
    return `http://127.0.0.1:${sharedPort.value}/video/${encoded}`;
  }

  function imageUrl(location: string): string | null {
    if (!sharedPort.value || !location) return null;
    const encoded = encodeURIComponent(location);
    return `http://127.0.0.1:${sharedPort.value}/media/${encoded}`;
  }

  function thumbUrl(location: string): string | null {
    if (!sharedPort.value || !location) return null;
    const encoded = encodeURIComponent(location);
    return `http://127.0.0.1:${sharedPort.value}/thumb/${encoded}`;
  }

  // Evicted (view-only) items stream through the media server's /remote
  // route, which pulls bytes from the peer on demand.
  function remoteImageUrl(id: string | number): string | null {
    if (!sharedPort.value) return null;
    return `http://127.0.0.1:${sharedPort.value}/remote/${encodeURIComponent(String(id))}`;
  }

  function remoteThumbUrl(id: string | number): string | null {
    if (!sharedPort.value) return null;
    return `http://127.0.0.1:${sharedPort.value}/remote/thumb:${encodeURIComponent(String(id))}`;
  }

  function isVideo(location: string): boolean {
    return isVideoFile(location);
  }

  // ── Mode-aware media resolution (all modes) ───────────────────────────────
  // The single seam for rendering media. Components should call these instead
  // of reaching into the Tauri-only URL helpers above. Resolution:
  //   - for thumbnails, a stored data-URL `encoded` wins first (instant, no
  //     HTTP request). 17,559 of 17,590 photos have one stored at import.
  //   - next, a cacheable URL: the media-server `/thumb` URL (tauri),
  //     `/thumb/{id}` (webHost), or a blob URL from the peer (guest).
  //   - inline `encoded` bytes (base64) are a last-resort fallback — for items
  //     whose bytes exist solely inline (e.g. view-only items).
  //   - tauri: local media-server URL by `location`.
  async function mediaSrc(item: MediaItem, kind: MediaKind): Promise<string | null> {
    if (!item) return null;
    // Stored data-URL thumbnail: instant, no media-server round-trip.
    if (kind === 'thumb' && item.encoded) return item.encoded;
    const cached = cacheGet(item, kind);
    if (cached) return cached;
    const backendUrl = await resolveBackendMedia(item, kind);
    if (backendUrl) {
      cacheSet(item, kind, backendUrl);
      return backendUrl;
    }
    await ensurePort();
    const location = item.location;
    if (!location) return item.encoded || null;
    // Tauri desktop: media server port may be 0 (not running). Fall back to
    // convertFileSrc so local file paths load directly via asset:// URL.
    if (!sharedPort.value) {
      try {
        const url = convertFileSrc(location);
        cacheSet(item, kind, url);
        return url;
      } catch {
        return item.encoded || null;
      }
    }
    const url =
      (kind === 'thumb'
        ? thumbUrl(location)
        : isVideoFile(location)
          ? videoUrl(location)
          : imageUrl(location)) ?? null;
    if (url) {
      cacheSet(item, kind, url);
      return url;
    }
    return item.encoded || null;
  }

  function thumbSrc(item: MediaItem | null | undefined): Promise<string | null> {
    return mediaSrc(item as MediaItem, 'thumb');
  }

  // Pre-resolve URLs for a batch of media items so they're cached and ready
  // when the corresponding MediaCard mounts. Call this when scrolling near
  // the bottom of the grid so thumbnails are already loaded by the time
  // they become visible.
  async function prefetchUrls(items: MediaItem[], kind: MediaKind): Promise<void> {
    await Promise.all(items.map((item) => mediaSrc(item, kind)));
  }

  function originalSrc(item: MediaItem | null | undefined): Promise<string | null> {
    return mediaSrc(item as MediaItem, 'original');
  }

  function videoSrc(item: MediaItem | null | undefined): Promise<string | null> {
    return mediaSrc(item as MediaItem, 'original');
  }

  // Reactive binding for templates: resolves `kind` media for `item` whenever
  // the item changes, returning a `Ref<string | undefined>` safe to drop straight
  // into an `<img>/<video>` `:src`. Works across all modes (webHost/guest/tauri).
  function mediaSrcRef(
    item: Ref<MediaItem | null | undefined>,
    kind: MediaKind,
  ): Ref<string | undefined> {
    const src = ref<string | undefined>(undefined);
    watch(
      item,
      async (val) => {
        src.value = (await mediaSrc(val as MediaItem, kind)) ?? undefined;
      },
      { immediate: true },
    );
    return src;
  }

  return {
    port: sharedPort,
    ensurePort,
    videoUrl,
    imageUrl,
    thumbUrl,
    remoteImageUrl,
    remoteThumbUrl,
    isVideo,
    mediaSrc,
    thumbSrc,
    originalSrc,
    videoSrc,
    mediaSrcRef,
    prefetchUrls,
  };
}
