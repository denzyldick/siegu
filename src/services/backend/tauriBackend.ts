/**
 * Local Tauri `Backend` adapter: delegates data ops to the existing `tauri.ts`
 * commands and resolves media through the local media-server HTTP routes.
 */
import {
  getPhotoById,
  getPhotosByIds,
  getPhotoEncodedBatch,
  listFiles,
  searchFacets,
  countTrash,
  listTrash,
  toggleFavorite,
  setFavorites,
  trashPhoto,
  restorePhoto,
  emptyTrash,
} from '@/services/tauri';
import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { useMediaUrl } from '@/composables/useMediaUrl';
import { isVideoFile } from '@/types/media';
import type { Backend, MediaKind } from './interface';
import { mediaCacheKey } from './interface';

export function tauriBackend(): Backend {
  const { ensurePort, thumbUrl, imageUrl, videoUrl } = useMediaUrl();
  const mediaCache = new Map<string, string>();

  return {
    listFiles,
    getPhotoById,
    getPhotosByIds,
    getPhotoEncodedBatch,
    searchFacets,
    countTrash,
    listTrash,
    toggleFavorite,
    setFavorites,
    trashPhoto,
    restorePhoto,
    emptyTrash: async () => {
      const n = await emptyTrash();
      mediaCache.clear();
      return n;
    },

    request: (name, payload = {}) => tauriInvoke(name, payload),

    mediaUrl: async (id, kind: MediaKind) => {
      const key = mediaCacheKey(id, kind);
      const cached = mediaCache.get(key);
      if (cached) return cached;
      await ensurePort();
      const photo = await getPhotoById(Number(id));
      if (!photo) return null;
      const url =
        kind === 'thumb'
          ? thumbUrl(photo.location)
          : isVideoFile(photo.location)
            ? videoUrl(photo.location)
            : imageUrl(photo.location);
      if (url) mediaCache.set(key, url);
      return url;
    },
    cachedMediaUrl: (id, kind) => mediaCache.get(mediaCacheKey(id, kind)),

    close: () => mediaCache.clear(),
  };
}
