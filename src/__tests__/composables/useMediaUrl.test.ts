import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { useMediaUrl, invalidateMediaUrl } from '@/composables/useMediaUrl';
import { registerMediaBackend } from '@/services/backend/mediaRegistry';
import type { Backend } from '@/services/backend/interface';
import type { MediaItem } from '@/types/media';

function makeItem(overrides: Partial<MediaItem> = {}): MediaItem {
  return {
    id: 1,
    location: '/photos/IMG_0001.jpg',
    encoded: 'data:image/jpeg;base64,/9j/4AAQSkZJRg==',
    created: '2026-01-01T00:00:00Z',
    indexed: 1,
    objects: null,
    properties: null,
    caption: null,
    aesthetics_score: null,
    favorite: false,
    ai_status: null,
    latitude: null,
    longitude: null,
    ...overrides,
  };
}

describe('useMediaUrl — thumbnail URL priority', () => {
  beforeEach(() => {
    registerMediaBackend(null);
  });

  afterEach(() => {
    registerMediaBackend(null);
  });

  it('for thumbnails, prefers the stored encoded data-URL over the backend', async () => {
    const mediaUrl = vi.fn(async (id: number | string, kind: string) =>
      kind === 'thumb' ? `/thumb/${id}` : `/media/${id}`,
    );
    registerMediaBackend(() => ({ mediaUrl }) as unknown as Backend);

    const { thumbSrc } = useMediaUrl();
    const src = await thumbSrc(makeItem({ id: 42 }));

    // Stored data-URL wins: instant, no media-server round-trip.
    expect(src).toBe('data:image/jpeg;base64,/9j/4AAQSkZJRg==');
    expect(mediaUrl).not.toHaveBeenCalled();
  });

  it('for originals, prefers the cacheable backend /media URL over inline base64', async () => {
    const mediaUrl = vi.fn(async (id: number | string, kind: string) =>
      kind === 'thumb' ? `/thumb/${id}` : `/media/${id}`,
    );
    registerMediaBackend(() => ({ mediaUrl }) as unknown as Backend);

    const { originalSrc } = useMediaUrl();
    const src = await originalSrc(makeItem({ id: 42 }));

    expect(src).toBe('/media/42');
    expect(src).not.toContain('data:image');
    expect(mediaUrl).toHaveBeenCalledWith(42, 'original', '/photos/IMG_0001.jpg');
  });

  it('falls back to inline encoded bytes only when no backend URL exists', async () => {
    registerMediaBackend(() => ({ mediaUrl: async () => null }) as unknown as Backend);
    // No media-server port in tests (getMediaServerPort is not mocked to a
    // port), so the Tauri path falls through to convertFileSrc — the mocked
    // convertFileSrc returns asset://localhost/<path>, which is still a
    // cacheable URL, so use an item with no location to reach the fallback.
    const { thumbSrc } = useMediaUrl();
    const src = await thumbSrc(makeItem({ id: 7, location: '' }));

    expect(src).toBe('data:image/jpeg;base64,/9j/4AAQSkZJRg==');
  });

  it('returns null for a null item instead of throwing', async () => {
    const { thumbSrc } = useMediaUrl();
    await expect(thumbSrc(null)).resolves.toBeNull();
    await expect(thumbSrc(undefined)).resolves.toBeNull();
  });

  it('caches the resolved URL so the backend is asked once per item', async () => {
    // No encoded on the item so the backend path is exercised.
    const mediaUrl = vi.fn(async (id: number | string) => `/thumb/${id}`);
    registerMediaBackend(() => ({ mediaUrl }) as unknown as Backend);

    const { thumbSrc } = useMediaUrl();
    const item = makeItem({ id: 99, encoded: '' });
    expect(await thumbSrc(item)).toBe('/thumb/99');
    expect(await thumbSrc(item)).toBe('/thumb/99');
    expect(mediaUrl).toHaveBeenCalledTimes(1);
  });

  it('prefetchUrls resolves a batch without throwing', async () => {
    const mediaUrl = vi.fn(async (id: number | string) => `/thumb/${id}`);
    registerMediaBackend(() => ({ mediaUrl }) as unknown as Backend);

    const { prefetchUrls, thumbSrc } = useMediaUrl();
    const items = [
      makeItem({ id: 1, encoded: '' }),
      makeItem({ id: 2, encoded: '' }),
      makeItem({ id: 3, encoded: '' }),
    ];
    await prefetchUrls(items, 'thumb');

    // Prefetched items come from the cache afterwards.
    expect(await thumbSrc(items[1])).toBe('/thumb/2');
    expect(mediaUrl).toHaveBeenCalledTimes(3);
  });

  it('invalidateMediaUrl drops the cached URL so it re-resolves', async () => {
    const mediaUrl = vi.fn(async (id: number | string) => `/thumb/${id}`);
    registerMediaBackend(() => ({ mediaUrl }) as unknown as Backend);

    const { thumbSrc } = useMediaUrl();
    const item = makeItem({ id: 5, encoded: '' });
    expect(await thumbSrc(item)).toBe('/thumb/5');
    invalidateMediaUrl(5, 'thumb');
    expect(await thumbSrc(item)).toBe('/thumb/5');
    expect(mediaUrl).toHaveBeenCalledTimes(2);
  });
});
