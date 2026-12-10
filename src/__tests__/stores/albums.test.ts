import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';

// The albums store imports every collection API up front, so the module mock
// must provide all of them even though these tests only exercise loadSections.
vi.mock('@/services/tauri', () => ({
  listAlbums: vi.fn(),
  createAlbum: vi.fn(),
  createSmartAlbum: vi.fn(),
  updateSmartAlbumRule: vi.fn(),
  clearDismissedTrips: vi.fn(),
  renameAlbum: vi.fn(),
  deleteAlbum: vi.fn(),
  addAlbumItems: vi.fn(),
  removeAlbumItems: vi.fn(),
  reorderAlbum: vi.fn(),
  getAlbumContents: vi.fn(),
  getAlbumSections: vi.fn(),
}));

import * as api from '@/services/tauri';
import { useAlbumsStore } from '@/stores/albums';
import type { AlbumSection } from '@/types/albums';

const getAlbumSections = vi.mocked(api.getAlbumSections);

const placesSection: AlbumSection = {
  id: 'places',
  items: [],
};
const peopleSection: AlbumSection = {
  id: 'people',
  items: [],
};

describe('albums store loadSections', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('stores the loaded sections and clears the loading flag', async () => {
    getAlbumSections.mockResolvedValue([placesSection]);
    const store = useAlbumsStore();

    await store.loadSections();

    expect(store.sections).toEqual([placesSection]);
    expect(store.sectionsError).toBeNull();
    expect(store.sectionsLoading).toBe(false);
  });

  it('surfaces an error without discarding sections already on screen', async () => {
    const store = useAlbumsStore();
    store.sections = [peopleSection];
    getAlbumSections.mockRejectedValue(new Error('rpc failed'));

    await store.loadSections();

    expect(store.sections).toEqual([peopleSection]);
    expect(store.sectionsError).toBe('rpc failed');
    expect(store.sectionsLoading).toBe(false);
  });

  it('times out instead of leaving the Collections page spinning forever', async () => {
    vi.useFakeTimers();
    // A request that never settles mirrors the 30s+ get_album_sections hang.
    getAlbumSections.mockImplementation(() => new Promise(() => {}));
    const store = useAlbumsStore();

    const pending = store.loadSections();
    await vi.advanceTimersByTimeAsync(20_000);
    await pending;

    expect(store.sectionsError).toContain('Timed out');
    expect(store.sectionsLoading).toBe(false);
  });
});
