<template>
  <div class="media-library-container" @keydown="onGridKeydown">
    <v-fade-transition>
      <div v-if="selectedIds.size > 0" class="bulk-toolbar-container">
        <v-sheet
          class="bulk-toolbar d-flex align-center px-6 py-3 rounded-pill elevation-3"
          color="rgb(var(--v-theme-primary))"
        >
          <v-btn
            icon="mdi-close"
            variant="text"
            density="comfortable"
            color="rgb(var(--v-theme-on-primary))"
            @click="clearSelection"
          ></v-btn>
          <div class="ml-4">
            <div
              class="text-subtitle-2 font-weight-bold"
              style="color: rgb(var(--v-theme-on-primary))"
            >
              {{ $t('media.items_selected', { count: selectedIds.size }) }}
            </div>
          </div>
          <v-spacer></v-spacer>
          <div class="d-flex ga-2">
            <v-btn variant="flat" class="px-6" size="small" @click="bulkFavorite">
              <v-icon size="16" class="mr-2">mdi-heart</v-icon>
              <span>{{ $t('media.favorite') }}</span>
            </v-btn>
            <v-btn
              variant="flat"
              color="rgba(var(--v-theme-on-primary), 0.1)"
              class="px-6 rounded-xl text-none font-weight-bold"
              style="color: rgb(var(--v-theme-on-primary))"
              size="small"
              @click="addToAlbumOpen = true"
            >
              <v-icon size="16" class="mr-2">mdi-image-plus</v-icon>
              <span>{{ $t('media.add_to_album') }}</span>
            </v-btn>
            <v-btn
              variant="flat"
              color="rgba(var(--v-theme-on-primary), 0.1)"
              class="px-6 rounded-xl text-none font-weight-bold"
              style="color: rgb(var(--v-theme-on-primary))"
              size="small"
              @click="bulkRemove"
            >
              {{ $t('media.remove') }}
            </v-btn>
          </div>
        </v-sheet>
      </div>
    </v-fade-transition>

    <div v-if="stories.length" class="story-rail mb-6">
      <div class="text-subtitle-1 font-weight-bold mb-2 px-2">
        {{ $t('search.stories_title') }}
      </div>
      <div class="d-flex ga-3 pb-2 overflow-x-auto px-2">
        <StoryCard
          v-for="story in stories"
          :key="story.id"
          :story="story"
          @open="openStory(story)"
        />
      </div>
    </div>

    <DynamicScroller
      v-if="groups.length > 0 && useVirtualScroller"
      class="animate-fade-in"
      :items="virtualItems"
      :min-item-size="280"
      key-field="key"
      page-mode
      v-slot="{ item, active }"
    >
      <DynamicScrollerItem :item="item" :active="active">
        <div v-if="item.type === 'header'" class="month-header mb-3">
          <div class="d-flex align-center px-2 py-3 rounded-lg header-blur">
            <h2 class="text-h5 font-weight-bold text-high-emphasis letter-spacing-tight">
              {{ item.name }}
            </h2>
            <v-spacer></v-spacer>
            <span
              class="text-caption text-disabled font-weight-medium px-3 py-1 rounded-pill border"
            >
              {{ $t('media.items_count', { count: item.count }) }}
            </span>
          </div>
        </div>
        <div v-else class="photo-row" :style="{ gridTemplateColumns: `repeat(${columns}, 1fr)` }">
          <MediaCard
            v-for="photo in item.photos"
            :key="photo.id"
            :path="photo"
            :selected="selectedIds.has(photo.id)"
            :selection-mode="selectedIds.size > 0"
            @click="openViewerByPhoto(photo)"
            @select="toggleSelection"
            @toggle-favorite="handleToggleFavorite"
            @not-synced="handleNotSynced"
          />
        </div>
      </DynamicScrollerItem>
    </DynamicScroller>

    <div v-else-if="groups.length > 0" class="animate-fade-in">
      <div v-for="item in virtualItems" :key="item.key">
        <div v-if="item.type === 'header'" class="month-header mb-3">
          <div class="d-flex align-center px-2 py-3 rounded-lg header-blur">
            <h2 class="text-h5 font-weight-bold text-high-emphasis letter-spacing-tight">
              {{ item.name }}
            </h2>
            <v-spacer></v-spacer>
            <span
              class="text-caption text-disabled font-weight-medium px-3 py-1 rounded-pill border"
            >
              {{ $t('media.items_count', { count: item.count }) }}
            </span>
          </div>
        </div>
        <div v-else class="photo-row" :style="{ gridTemplateColumns: `repeat(${columns}, 1fr)` }">
          <MediaCard
            v-for="photo in item.photos"
            :key="photo.id"
            :path="photo"
            :selected="selectedIds.has(photo.id)"
            :selection-mode="selectedIds.size > 0"
            @click="openViewerByPhoto(photo)"
            @select="toggleSelection"
            @toggle-favorite="handleToggleFavorite"
            @not-synced="handleNotSynced"
          />
        </div>
      </div>
    </div>

    <div
      v-else-if="!loading && isScanning"
      class="empty-state-container d-flex flex-column align-center justify-center text-center"
    >
      <div class="empty-state-icon mb-6">
        <v-progress-circular
          size="64"
          width="4"
          indeterminate
          color="rgba(var(--v-theme-on-surface), 0.45)"
        ></v-progress-circular>
      </div>

      <h3 class="text-h5 font-weight-bold text-high-emphasis mb-2">
        {{ $t('media.scanning_in_progress') }}
      </h3>
      <p class="text-body-1 text-medium-emphasis max-w-400 mx-auto">
        {{ $t('media.scanning_hint') }}
      </p>
    </div>

    <div
      v-else-if="!loading && scanStore.phase === 'error' && !searchQuery && !filters.favoritesOnly"
      class="empty-state-container d-flex flex-column align-center justify-center text-center"
    >
      <div class="empty-state-icon mb-6">
        <v-icon size="80" color="rgba(var(--v-theme-error), 0.45)">mdi-alert-circle-outline</v-icon>
      </div>
      <h3 class="text-h5 font-weight-bold text-high-emphasis mb-2">
        {{ $t('media.scan_failed') }}
      </h3>
      <p class="text-body-1 text-medium-emphasis max-w-400 mx-auto mb-8">
        {{ scanStore.errorMessage }}
      </p>
      <v-btn variant="flat" class="px-8 py-6" color="primary" @click="appStore.startScan()">
        {{ $t('media.scan_again') }}
      </v-btn>
    </div>

    <div
      v-else-if="!loading"
      class="empty-state-container d-flex flex-column align-center justify-center text-center"
    >
      <div class="empty-state-icon mb-6">
        <template v-if="searchQuery">
          <v-icon size="80" color="rgba(var(--v-theme-on-surface), 0.25)"
            >mdi-text-search-variant</v-icon
          >
        </template>
        <template v-else-if="filters.favoritesOnly">
          <v-icon size="80" color="rgba(var(--v-theme-error), 0.12)">mdi-heart-multiple</v-icon>
        </template>
        <template v-else>
          <v-icon size="80" color="rgba(var(--v-theme-on-surface), 0.25)"
            >mdi-image-multiple-outline</v-icon
          >
        </template>
      </div>

      <h3 class="text-h5 font-weight-bold text-high-emphasis mb-2">
        {{
          searchQuery
            ? $t('media.no_results')
            : filters.favoritesOnly
              ? $t('media.no_favorites')
              : hasFolders
                ? $t('media.no_photos_found')
                : $t('media.your_library_empty')
        }}
      </h3>
      <p class="text-body-1 text-medium-emphasis max-w-400 mx-auto mb-8">
        {{
          searchQuery
            ? $t('media.no_results_for', { query: searchQuery })
            : filters.favoritesOnly
              ? $t('media.tap_heart_hint')
              : hasFolders
                ? $t('media.no_photos_found_hint')
                : $t('media.add_folder_hint')
        }}
      </p>

      <v-btn
        v-if="searchQuery"
        variant="flat"
        class="px-8 py-6"
        color="primary"
        @click="$emit('clear-search')"
      >
        {{ $t('media.clear_search') }}
      </v-btn>
      <v-btn
        v-else-if="hasFolders && !filters.favoritesOnly"
        variant="flat"
        class="px-8 py-6"
        color="primary"
        @click="appStore.startScan()"
      >
        {{ $t('media.scan_again') }}
      </v-btn>
    </div>

    <div id="scroll-sentinel" class="scroll-sentinel"></div>

    <div class="loading-container py-12 d-flex justify-center">
      <v-fade-transition>
        <div v-if="loading" class="d-flex flex-column align-center">
          <v-progress-circular
            indeterminate
            color="rgb(var(--v-theme-on-surface))"
            size="32"
            width="3"
          ></v-progress-circular>
          <span
            class="mt-4 text-caption text-disabled font-weight-medium tracking-widest text-uppercase"
            >{{ $t('media.loading_memories') }}</span
          >
        </div>
        <v-btn
          v-else-if="!allLoaded && groups.length > 0"
          :disabled="loading"
          @click="loadFiles"
          variant="outlined"
          class="px-10 py-6"
        >
          {{ $t('media.load_more') }}
        </v-btn>
      </v-fade-transition>
    </div>

    <MediaViewer
      v-model="viewerOpen"
      :photos="images"
      v-model:index="currentPhotoIndex"
      @navigate-to-person="$emit('search-person', $event)"
      @update:photo="handlePhotoUpdated"
    />
    <AddToAlbumSheet
      v-model="addToAlbumOpen"
      :photo-ids="[...selectedIds].map(String)"
      @added="onAddedToAlbum"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue';
import { invoke } from '@/services/invoke';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { DynamicScroller, DynamicScrollerItem } from 'vue-virtual-scroller';
import 'vue-virtual-scroller/dist/vue-virtual-scroller.css';
import MediaCard from './MediaCard.vue';
import StoryCard from './search/StoryCard.vue';
import MediaViewer from './MediaViewer.vue';
import AddToAlbumSheet from '@/components/albums/AddToAlbumSheet.vue';
import { useAlbumsStore } from '@/stores/albums';
import { useSyncStore } from '@/stores/sync';
import { useScanStore } from '@/stores/scan';
import { useAppStore } from '@/stores/app';
import { getPhotosByIds, setFavorites, isTauri } from '@/services/tauri';
import { useI18n } from 'vue-i18n';

import type { MediaItem } from '@/types/media';
import type { FacetType, StoryCardData } from '@/types/search';

const { t } = useI18n();
const syncStore = useSyncStore();
const scanStore = useScanStore();
const appStore = useAppStore();
const hasFolders = computed(() => appStore.directories.length > 0);
const albumsStore = useAlbumsStore();

const props = withDefaults(
  defineProps<{
    searchQuery?: string;
    isPersonFilter?: boolean;
    filters?: {
      favoritesOnly: boolean;
      videosOnly: boolean;
      facesOnly: boolean;
      papersOnly: boolean;
      nsfwOnly: boolean;
      storedOnly: boolean;
      notStoredOnly: boolean;
      camera: string | null;
      aestheticsMin: number | null;
      surprise: boolean;
      orderBy: string;
      personMatch: 'and' | 'or';
      personAlone: boolean;
      dateRange: string;
      folder: string | null;
    };
    facets?: { type: FacetType; value: string; label: string }[];
  }>(),
  {
    searchQuery: '',
    isPersonFilter: false,
    filters: () => ({
      favoritesOnly: false,
      videosOnly: false,
      facesOnly: false,
      papersOnly: false,
      nsfwOnly: false,
      storedOnly: false,
      notStoredOnly: false,
      camera: null,
      aestheticsMin: null,
      surprise: false,
      orderBy: 'newest',
      personMatch: 'and',
      personAlone: false,
      dateRange: 'all',
      folder: null,
    }),
    facets: () => [],
  },
);

defineEmits<{
  'clear-search': [];
  'search-person': [person: { id: string; name: string }];
}>();

const loading = ref(false);
const stories = ref<StoryCardData[]>([]);
const allLoaded = ref(false);
// 100 photos per page: 10 made every scroll step a separate RPC round-trip
// (and a fresh scroller measurement pass) for no benefit — list responses
// carry no base64 thumbnails, so a page is still a small JSON payload.
const paging = ref({ offset: 0, limit: 100 });
const images = ref<MediaItem[]>([]);
const imagesMap = ref<Record<string, MediaItem>>({});
const groups = ref<{ name: string; sortKey: string; images: MediaItem[] }[]>([]);
const groupsMap = ref<Record<string, { name: string; sortKey: string; images: MediaItem[] }>>({});
const selectedIds = ref(new Set<string | number>());
const viewerOpen = ref(false);
const currentPhotoIndex = ref(0);
const columns = ref(5);
const addToAlbumOpen = ref(false);

async function handleNotSynced(): Promise<void> {
  await syncStore.reconnect();
}

let observer: IntersectionObserver | null = null;
let unlistenAnalysisResult: UnlistenFn | null = null;
let unlistenPhotoReceived: UnlistenFn | null = null;
let unlistenRefreshed: UnlistenFn | null = null;
let reloadTimer: ReturnType<typeof setTimeout> | null = null;
let photoReceivedTimer: ReturnType<typeof setTimeout> | null = null;
let resizeTimer: ReturnType<typeof setTimeout> | null = null;
let reloadPending = false; // Prevent concurrent grid reloads
let lastLoadTime = 0; // Throttle load-more to avoid rapid-fire RPCs
let reloadScrollRestore: { scrollY: number; pages: number } | null = null;
let analysisTimer: ReturnType<typeof setTimeout> | null = null;
let analysisPendingIds = new Set<string | number>();

const isScanning = computed(() => scanStore.isActive);

const useVirtualScroller = computed(() => {
  // Always virtualize: even a single group of 50 photos renders 50 thumbnails
  // at once with plain v-for, which freezes WebKitGTK.
  return virtualItems.value.length > 0;
});

const virtualItems = computed(() => {
  const cols = columns.value;
  const items: Array<{
    type: string;
    key: string;
    name?: string;
    count?: number;
    photos?: MediaItem[];
  }> = [];
  for (const group of groups.value) {
    const name = group.name === 'All photos' ? t('media.all_photos') : group.name;
    items.push({
      type: 'header',
      key: `h-${group.name}`,
      name,
      count: group.images.length,
    });
    for (let i = 0; i < group.images.length; i += cols) {
      items.push({
        type: 'row',
        key: `r-${group.name}-${i}`,
        photos: group.images.slice(i, i + cols),
      });
    }
  }
  return items;
});

function updateColumns(): void {
  const width = window.innerWidth;
  if (width < 640) columns.value = 2;
  else if (width < 1024) columns.value = 3;
  else columns.value = 5;
}

function updateGroups(newImages: MediaItem[], replace = false): void {
  const locale = localStorage.getItem('siegu_language') || 'en';
  const sortBy = props.filters?.orderBy ?? 'newest';
  const flat = sortBy === 'best' || sortBy === 'random';

  // Build everything in local variables to avoid per-image reactive
  // notifications (push/sort on reactive arrays inside a loop blocks the
  // main thread). Assign to reactive state once at the end.
  // When replace is true (page 1 / new search), start from empty state.
  const imagesMapCopy = replace ? {} : { ...imagesMap.value };
  const imagesArrayCopy = replace ? [] : [...images.value];

  // Deep-copy groups so mutating images arrays doesn't trigger reactivity.
  const groupsMapCopy: Record<string, { name: string; sortKey: string; images: MediaItem[] }> = {};
  const sourceGroups = replace ? {} : groupsMap.value;
  for (const [key, group] of Object.entries(sourceGroups)) {
    groupsMapCopy[key] = { ...group, images: [...group.images] };
  }
  const groupsArrayCopy = replace ? [] : [...groups.value].map((g) => groupsMapCopy[g.name]);

  if (replace) analysisPendingIds.clear();

  for (const image of newImages) {
    if (imagesMapCopy[image.id]) continue;
    imagesMapCopy[image.id] = image;
    imagesArrayCopy.push(image);

    if (!image._groupKey) {
      if (flat) {
        image._groupKey = 'All photos';
        image._sortKey = '0';
      } else if (image.created) {
        const datePart = image.created.split(' ')[0];
        const dateParts = datePart.includes(':') ? datePart.split(':') : datePart.split('-');
        if (dateParts.length >= 2) {
          const year = dateParts[0];
          const monthIdx = parseInt(dateParts[1]) - 1;
          if (monthIdx >= 0 && monthIdx < 12) {
            const monthName = new Date(parseInt(year), monthIdx).toLocaleString(locale, {
              month: 'long',
            });
            image._groupKey = `${monthName} ${year}`;
            image._sortKey = `${year}${dateParts[1].padStart(2, '0')}`;
          }
        }
      }
      if (!image._groupKey) {
        image._groupKey = 'Recent';
        image._sortKey = '999999';
      }
    }

    let group = groupsMapCopy[image._groupKey];
    if (!group) {
      group = { name: image._groupKey, sortKey: image._sortKey ?? '', images: [] };
      groupsMapCopy[image._groupKey] = group;
      groupsArrayCopy.push(group);
    }
    group.images.push(image);
  }

  if (!flat) {
    groupsArrayCopy.sort((a, b) => b.sortKey.localeCompare(a.sortKey));
    for (const group of groupsArrayCopy) {
      group.images.sort((a, b) => (b.created || '').localeCompare(a.created || ''));
    }
  }

  // Single reactive update — Vue re-renders once instead of ~40 times.
  imagesMap.value = imagesMapCopy;
  images.value = imagesArrayCopy;
  groupsMap.value = groupsMapCopy;
  groups.value = groupsArrayCopy;
}

function handlePhotoUpdated(updatedPhoto: MediaItem): void {
  const existing = imagesMap.value[updatedPhoto.id];
  if (existing) {
    Object.assign(existing, updatedPhoto);
  } else {
    updateGroups([updatedPhoto]);
  }
}

// Analysis results arrive as one event per photo, which used to trigger one
// DB round-trip per event (an IPC storm during a batch index). Coalesce them:
// pending ids are flushed together every ~300ms (or when the buffer fills),
// mutating items in place instead of rebuilding the whole group array.
function queueAnalysisResult(id: string | number): void {
  analysisPendingIds.add(id);
  if (analysisPendingIds.size >= 50) {
    void flushAnalysisResults();
    return;
  }
  if (!analysisTimer) {
    analysisTimer = setTimeout(() => void flushAnalysisResults(), 300);
  }
}

async function flushAnalysisResults(): Promise<void> {
  if (analysisPendingIds.size === 0) {
    analysisTimer = null;
    return;
  }
  const ids = [...analysisPendingIds];
  analysisPendingIds = new Set();
  analysisTimer = null;
  try {
    const updatedPhotos = await getPhotosByIds(ids);
    const fresh: MediaItem[] = [];
    for (const updated of updatedPhotos) {
      const existing = imagesMap.value[updated.id];
      if (existing) {
        updated._groupKey = existing._groupKey;
        updated._sortKey = existing._sortKey;
        imagesMap.value[updated.id] = updated;
        const idx = images.value.findIndex((p) => p.id === updated.id);
        if (idx !== -1) images.value[idx] = updated;
        for (const g of groups.value) {
          const gi = g.images.findIndex((p) => p.id === updated.id);
          if (gi !== -1) g.images[gi] = updated;
        }
      } else {
        fresh.push(updated);
      }
    }
    if (fresh.length > 0) updateGroups(fresh);
  } catch (e) {
    console.warn('Failed to fetch updated photos after analysis:', e);
  }
}

function toggleSelection(id: string | number): void {
  const set = selectedIds.value;
  if (set.has(id)) set.delete(id);
  else set.add(id);
}

// Keyboard navigation for the grid: cards are focusable buttons
// (role="button", tabindex="0", data-photo-id on MediaCard). Arrow keys move
// focus between cards; Enter/Space on a card opens it (handled by MediaCard).
function onGridKeydown(event: KeyboardEvent): void {
  const target = event.target as HTMLElement | null;
  const id = target?.dataset?.photoId;
  if (!id) return;
  const index = images.value.findIndex((p) => String(p.id) === id);
  if (index === -1) return;
  let next = -1;
  if (event.key === 'ArrowRight') next = index + 1;
  else if (event.key === 'ArrowLeft') next = index - 1;
  else if (event.key === 'ArrowDown') next = index + columns.value;
  else if (event.key === 'ArrowUp') next = index - columns.value;
  else if (event.key === 'Home') next = 0;
  else if (event.key === 'End') next = images.value.length - 1;
  else return;
  event.preventDefault();
  const clamped = Math.max(0, Math.min(images.value.length - 1, next));
  focusCard(images.value[clamped].id, event.key === 'ArrowUp' || event.key === 'ArrowLeft');
}

function focusCard(id: string | number, backwards: boolean): void {
  const el = document.querySelector(`[data-photo-id="${id}"]`) as HTMLElement | null;
  if (el) {
    el.focus();
    return;
  }
  // The target row isn't rendered yet (the virtual scroller only mounts
  // visible rows): scroll towards it and retry once it mounts.
  window.scrollBy({ top: backwards ? -400 : 400 });
  void nextTick(() => {
    const retry = document.querySelector(`[data-photo-id="${id}"]`) as HTMLElement | null;
    retry?.focus();
  });
}

function clearSelection(): void {
  selectedIds.value.clear();
}

async function bulkFavorite(): Promise<void> {
  const ids = [...selectedIds.value];
  if (ids.length === 0) return;
  try {
    await setFavorites(ids, true);
    for (const id of ids) {
      const photo = imagesMap.value[id];
      if (photo) photo.favorite = true;
    }
  } catch (error) {
    console.error('Failed to bulk favorite:', error);
  }
  clearSelection();
}

function bulkRemove(): void {
  clearSelection();
}

function onAddedToAlbum(albumName: string): void {
  void albumName;
  clearSelection();
}

function setupInfiniteScroll(): void {
  if (typeof IntersectionObserver === 'undefined') return;
  observer = new IntersectionObserver(
    (entries) => {
      if (entries[0].isIntersecting && !loading.value && !allLoaded.value && !reloadTimer) {
        void loadFiles();
      }
    },
    { threshold: 0.01, rootMargin: '600px' },
  );
  const sentinel = document.getElementById('scroll-sentinel');
  if (sentinel) observer.observe(sentinel);
}

let listLoadGeneration = 0;

async function loadFiles(): Promise<void> {
  if (loading.value || reloadPending) return;
  // Throttle load-more: don't start a new fetch within 800ms of the last one,
  // so rapid sentinel firings or double-clicks don't stack RPCs.
  const now = Date.now();
  if (now - lastLoadTime < 800) return;
  lastLoadTime = now;
  const generation = ++listLoadGeneration;
  reloadPending = true;
  loading.value = true;
  const requestOffset = paging.value.offset;
  // Keep previous results visible while fetching; updateGroups swaps in the
  // new data atomically when the RPC returns. No reactive clear → no blank
  // flash, no double re-render.
  const replace = requestOffset === 0;
  try {
    let response: string;
    if (props.isPersonFilter && props.searchQuery) {
      response = await invoke<string>('get_person_photos', {
        personId: props.searchQuery,
        offset: paging.value.offset,
        limit: paging.value.limit,
      });
    } else {
      const byType = (type: string) => props.facets?.find((f) => f.type === type);
      const people = props.facets?.filter((f) => f.type === 'person') ?? [];
      const personIds = people.map((f) => f.value);
      const location = byType('location');
      const tag = byType('tag');
      const month = byType('month');
      const date = byType('date');
      const dateRange = date ? (date.value.split('|') as [string, string]) : null;
      response = await invoke<string>('list_files', {
        offset: paging.value.offset,
        limit: paging.value.limit,
        query: props.searchQuery ?? '',
        scan: false,
        favoritesOnly: props.filters?.favoritesOnly ?? false,
        videosOnly: props.filters?.videosOnly ?? false,
        personIds: personIds.length ? personIds : null,
        personMatch: props.filters?.personMatch ?? 'and',
        personAlone: props.filters?.personAlone ?? false,
        location: location ? location.value : null,
        tag: tag ? tag.value : null,
        dateFrom: month ? `${month.value}-01` : dateRange ? dateRange[0] : null,
        dateTo: month ? `${month.value}-31` : dateRange ? dateRange[1] : null,
        hasFaces: props.filters?.facesOnly ?? false,
        papers: props.filters?.papersOnly ?? false,
        nsfwOnly: props.filters?.nsfwOnly ?? false,
        storedOnly: props.filters?.storedOnly ?? false,
        notStoredOnly: props.filters?.notStoredOnly ?? false,
        camera: props.filters?.camera ?? null,
        aestheticsMin: props.filters?.aestheticsMin ?? null,
        random: props.filters?.surprise ?? false,
        orderBy: props.filters?.orderBy ?? null,
      });
    }

    // A newer reload was requested while this RPC was in flight; drop stale data.
    if (generation !== listLoadGeneration) return;

    const newImages: MediaItem[] = JSON.parse(response);

    // If state changed unexpectedly, don't merge into the wrong page.
    if (requestOffset !== paging.value.offset) return;

    updateGroups(newImages, replace);

    if (newImages.length < paging.value.limit) {
      allLoaded.value = true;
    } else {
      paging.value.offset += paging.value.limit;
    }
  } catch (err) {
    console.error('Failed to list files:', err);
  } finally {
    if (generation === listLoadGeneration) {
      loading.value = false;
      reloadPending = false;
    }
  }
}

function scheduleReload(options?: { preserveScroll?: boolean; debounceMs?: number }): void {
  if (reloadPending) return; // A reload is already in flight; don't stack another.
  if (reloadTimer) clearTimeout(reloadTimer);
  // Background refreshes (new photos arriving mid-browse) keep the user's spot;
  // explicit filter/search changes reset to the top.
  reloadScrollRestore = options?.preserveScroll
    ? { scrollY: window.scrollY, pages: paging.value.offset }
    : null;
  const debounceMs = options?.debounceMs ?? 200;
  reloadTimer = setTimeout(async () => {
    reloadTimer = null;
    // Invalidate any in-flight list request so stale responses are ignored.
    listLoadGeneration++;
    loading.value = false;
    paging.value.offset = 0;
    allLoaded.value = false;
    await loadFiles();
    const restore = reloadScrollRestore;
    if (restore) {
      // Reload page 1 through the previous page depth so the full list height
      // is available again, then restore the physical scroll offset.
      while (paging.value.offset < restore.pages && !allLoaded.value) {
        await loadFiles();
      }
      window.scrollTo(0, restore.scrollY);
      reloadScrollRestore = null;
    }
  }, debounceMs);
}

async function handleToggleFavorite(id: string | number): Promise<void> {
  try {
    const isNowFavorite = await invoke<boolean>('toggle_favorite', { id });
    const photo = imagesMap.value[id];
    if (photo) {
      photo.favorite = isNowFavorite;
      if (props.filters?.favoritesOnly && !isNowFavorite) {
        images.value = images.value.filter((p) => p.id !== id);
        delete imagesMap.value[id];
        if (photo._groupKey) {
          const group = groupsMap.value[photo._groupKey];
          if (group) {
            group.images = group.images.filter((p: MediaItem) => p.id !== id);
            if (group.images.length === 0) {
              delete groupsMap.value[photo._groupKey];
              groups.value = groups.value.filter((g) => g.name !== photo._groupKey);
            }
          }
        }
        selectedIds.value.delete(id);
      }
    }
  } catch (err) {
    console.error('Failed to toggle favorite:', err);
  }
}

let storyTimer: ReturnType<typeof setTimeout> | null = null;
let storyGeneration = 0;

async function loadStories(): Promise<void> {
  const generation = ++storyGeneration;
  const query = props.searchQuery?.trim() ?? '';
  if (query.length < 3) {
    stories.value = [];
    return;
  }
  try {
    const response = await invoke<string>('find_stories', { query, limit: 12 });
    const cards: StoryCardData[] = JSON.parse(response);
    if (generation === storyGeneration) stories.value = cards;
  } catch (error) {
    console.warn('find_stories failed', error);
    if (generation === storyGeneration) stories.value = [];
  }
}

onMounted(loadStories);

onUnmounted(() => {
  if (storyTimer) clearTimeout(storyTimer);
});

async function openStory(story: StoryCardData): Promise<void> {
  const photos = await getPhotosByIds(story.photo_ids);
  if (!photos.length) return;
  images.value = photos;
  updateGroups(photos);
  currentPhotoIndex.value = 0;
  viewerOpen.value = true;
}

function openViewer(index: number): void {
  currentPhotoIndex.value = index;
  viewerOpen.value = true;
}

function openViewerByPhoto(photo: MediaItem): void {
  const index = images.value.findIndex((p) => p.id === photo.id);
  if (index !== -1) openViewer(index);
}

watch(
  () => props.searchQuery,
  () => {
    // Typing fires many updates; debounce harder to avoid an RPC/render storm.
    // WebKitGTK is particularly sensitive to batch decode, so we debounce longer.
    scheduleReload({ debounceMs: 1000 });
    if (storyTimer) clearTimeout(storyTimer);
    storyTimer = setTimeout(loadStories, 350);
  },
);

watch(
  () => props.filters,
  () => {
    scheduleReload();
  },
  { deep: true },
);

watch(
  () => props.facets,
  () => {
    scheduleReload();
  },
  { deep: true },
);

// Photo-streams during indexing only update the list incrementally (see the
// `photo-received` handler); when indexing finishes, do one full refresh so
// grouping, order and counts settle.
let wasIndexing = scanStore.status === 'indexing' || scanStore.indexingCount > 0;
watch(
  () => [scanStore.status, scanStore.indexingCount] as const,
  ([status, count]) => {
    const indexingNow = status === 'indexing' || count > 0;
    if (wasIndexing && !indexingNow) {
      scheduleReload({ preserveScroll: true });
    }
    wasIndexing = indexingNow;
  },
);

onMounted(async () => {
  loadFiles();

  // During a bulk index the backend throttles per-photo results, but a stray
  // result (e.g. a late thumbnail) must not start a `getPhotosByIds` storm
  // while indexing is still churning. Single-photo manual analysis keeps
  // flowing because it only ever produces one event at a time.
  // Tauri-only live events; the webHost/guest data plane has no event bus,
  // and `listen` itself throws in a plain browser.
  if (isTauri) {
    unlistenAnalysisResult = await listen<{ id: string | number }>(
      'photo-analysis-result',
      (event) => {
        const id = event.payload.id;
        if (!id) return;
        if (scanStore.status === 'indexing' || scanStore.indexingCount > 0) return;
        queueAnalysisResult(id);
      },
    );

    unlistenPhotoReceived = await listen<MediaItem>('photo-received', (event) => {
      if (event.payload?.id) {
        updateGroups([event.payload]);
      }
      // During a bulk index the backend streams one `photo-received` per
      // photo. Keep the incremental insert above (live updates) but do NOT
      // also tear down and rebuild the whole list once per photo — that churn
      // freezes a large library mid-scroll. A single full refresh is fired by
      // `watchIndexingDone` once the index finishes.
      if (scanStore.status === 'indexing' || scanStore.indexingCount > 0) return;
      if (photoReceivedTimer) clearTimeout(photoReceivedTimer);
      photoReceivedTimer = setTimeout(() => scheduleReload({ preserveScroll: true }), 500);
    });

    unlistenRefreshed = await listen('photos-refreshed', () => {
      scheduleReload({ preserveScroll: true });
      void albumsStore.loadSections();
    });
  }

  void albumsStore.loadSections();
  updateColumns();
  // Debounce resize so dragging the window edge doesn't re-layout the whole
  // grid on every pixel event.
  window.addEventListener('resize', () => {
    if (resizeTimer) clearTimeout(resizeTimer);
    resizeTimer = setTimeout(updateColumns, 150);
  });
  setupInfiniteScroll();
});

onUnmounted(() => {
  if (resizeTimer) clearTimeout(resizeTimer);
  window.removeEventListener('resize', updateColumns);
  observer?.disconnect();
  unlistenAnalysisResult?.();
  unlistenPhotoReceived?.();
  unlistenRefreshed?.();
  if (reloadTimer) clearTimeout(reloadTimer);
  if (photoReceivedTimer) clearTimeout(photoReceivedTimer);
  if (analysisTimer) clearTimeout(analysisTimer);
});
</script>

<style scoped>
.media-library-container {
  min-height: 100vh;
}

.photo-row {
  display: grid;
  gap: 0;
  padding-bottom: 0;
}

.month-header {
  position: sticky;
  top: 64px;
  z-index: 10;
}

.header-blur {
  background: color-mix(in srgb, rgb(var(--v-theme-background)) 80%, transparent);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
}

.letter-spacing-tight {
  letter-spacing: -0.02em;
}

.bulk-toolbar-container {
  position: fixed;
  bottom: 110px;
  left: 0;
  right: 0;
  display: flex;
  justify-content: center;
  z-index: 2100;
  padding: 0 24px;
}

.bulk-toolbar {
  width: 100%;
  max-width: 560px;
  box-shadow:
    0 20px 25px -5px rgba(0, 0, 0, 0.1),
    0 10px 10px -5px rgba(0, 0, 0, 0.04);
}

.empty-state-container {
  min-height: 60vh;
}

.max-w-400 {
  max-width: 400px;
}

.animate-fade-in {
  animation: fadeIn 0.6s cubic-bezier(0.16, 1, 0.3, 1);
}

@keyframes fadeIn {
  from {
    opacity: 0;
    transform: translateY(20px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

.scroll-sentinel {
  height: 20px;
}

.section-title {
  text-transform: uppercase;
  letter-spacing: 0.06em;
  font-size: 12px;
}
</style>
