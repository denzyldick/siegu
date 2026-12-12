<script setup lang="ts">
import { onMounted, computed, ref, watch, defineAsyncComponent } from 'vue';
import { listen } from '@tauri-apps/api/event';
import { useI18n } from 'vue-i18n';
import { useAppStore } from '@/stores/app';
import { useScanStore } from '@/stores/scan';
import { useModelsStore } from '@/stores/models';
import { useUiStore } from '@/stores/ui';
import { useSyncStore } from '@/stores/sync';
import { useSearchStore } from '@/stores/search';
import { useRuntimeStore } from '@/stores/runtime';
import { autoReconnect, discoverLanDevices } from '@/services/tauri';
import AppDock from '@/components/layout/AppDock.vue';
import AppToolbar from '@/components/layout/AppToolbar.vue';
import SyncStatusBanner from '@/components/layout/SyncStatusBanner.vue';
import MediaLibrary from '@/components/MediaLibrary.vue';
import GuestIntroOverlay from '@/components/guest/GuestIntroOverlay.vue';
import ErrorBoundary from '@/components/shared/ErrorBoundary.vue';
import PageLoading from '@/components/shared/PageLoading.vue';
import PersonMatchControls from '@/components/search/PersonMatchControls.vue';
import ScanExperience from '@/components/ScanExperience.vue';
import ProgressBanner from '@/components/layout/ProgressBanner.vue';

// Every view except the home library is loaded on demand: the home library
// is the first screen, and MapView alone pulls in Leaflet + markercluster,
// SettingsView the whole settings tree, CollectionsView the albums/people/
// trash views. Each becomes its own chunk instead of inflating the initial
// bundle; the 200ms delay avoids a loading flash on fast machines.
const CollectionsView = defineAsyncComponent({
  loader: () => import('@/components/CollectionsView.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const MapView = defineAsyncComponent({
  loader: () => import('@/components/MapView.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const DeviceList = defineAsyncComponent({
  loader: () => import('@/components/DeviceList.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const DuplicateManager = defineAsyncComponent({
  loader: () => import('@/components/DuplicateManager.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const SettingsView = defineAsyncComponent({
  loader: () => import('@/components/SettingsView.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const GuestUpsellView = defineAsyncComponent({
  loader: () => import('@/components/guest/GuestUpsellView.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const OnboardingFlow = defineAsyncComponent({
  loader: () => import('@/components/onboarding/OnboardingFlow.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
const GuidedTour = defineAsyncComponent({
  loader: () => import('@/components/GuidedTour.vue'),
  loadingComponent: PageLoading,
  delay: 200,
});
import { useGlobalSnackbar } from '@/composables/useGlobalSnackbar';
import { settingsTourSteps } from '@/components/GuidedTourSteps';

const { t } = useI18n();
const appStore = useAppStore();
const scanStore = useScanStore();
const modelsStore = useModelsStore();
const uiStore = useUiStore();

const currentPage = computed(() => uiStore.currentPage);
const searchStore = useSearchStore();

const mediaFilters = computed(() => ({
  favoritesOnly: searchStore.mediaFilters.favoritesOnly,
  videosOnly: searchStore.mediaFilters.videosOnly,
  facesOnly: searchStore.mediaFilters.facesOnly,
  papersOnly: searchStore.mediaFilters.papersOnly,
  nsfwOnly: searchStore.mediaFilters.nsfwOnly,
  storedOnly: searchStore.mediaFilters.storedOnly,
  notStoredOnly: searchStore.mediaFilters.notStoredOnly,
  camera: searchStore.camera,
  aestheticsMin: searchStore.aestheticsMin,
  surprise: searchStore.surprise,
  orderBy: searchStore.sortOrder,
  personMatch: searchStore.personMatch,
  personAlone: searchStore.personAlone,
  dateRange: 'all',
  folder: null,
}));

const runtimeStore = useRuntimeStore();
import { useGuestSession } from '@/composables/useGuestSession';
const guest = useGuestSession();
const guestEnded = ref(false);
watch(
  () => guest.ended.value,
  (v) => {
    if (v) guestEnded.value = true;
  },
);

const openedFile = ref<string | null>(null);
const globalSnackbar = useGlobalSnackbar();
const fileSnackbar = ref(false);

function openedFileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

// `booting` gates the first paint on the one decision that changes the
// screen — whether this is a new install (onboarding) or an existing library.
// The remaining loads run in parallel in the background and must not block
// that decision. `bootError` is only for the gating steps (runtime init /
// checkInitialized): previously a failure there was only console.error'd and
// the app silently showed an empty library.
const booting = ref(true);
const bootError = ref(false);

async function runBoot(): Promise<void> {
  bootError.value = false;
  booting.value = true;
  try {
    await runtimeStore.initRuntime();
  } catch (e) {
    console.error('[App] initRuntime failed:', e);
    bootError.value = true;
    booting.value = false;
    return;
  }

  if (runtimeStore.isDesktop) {
    listen<string>('file-opened', (event) => {
      openedFile.value = event.payload;
      fileSnackbar.value = true;
      uiStore.setPage('home');
    });
  }

  // In browser modes there is no local Tauri library to interrogate:
  //  - webHost: the mounted host library behind `/session` is already initialized
  //  - guest:   media is streamed from the remote Siegu once paired
  //  - onboarding: nothing initialized yet
  // Only `tauri` (desktop) runs the local boot sequence (which on failure would
  // otherwise trip `isNewInstall` and show the desktop OnboardingFlow in a browser).
  if (!runtimeStore.isDesktop) {
    appStore.completeOnboarding();
    if (runtimeStore.isGuest) {
      void runtimeStore.maybeConnectGuest();
    }
    booting.value = false;
    return;
  }

  try {
    await appStore.checkInitialized();
  } catch (e) {
    console.error('[App] checkInitialized failed:', e);
    bootError.value = true;
    booting.value = false;
    return;
  }

  // The UI can render now; the remaining loads are independent of each other
  // and of the onboarding decision, so run them in parallel instead of one
  // after another. Each failure is logged, not fatal — the library renders
  // with whatever loaded.
  booting.value = false;
  const steps: Array<[string, Promise<unknown>]> = [['detectOs', appStore.detectOs()]];
  if (!appStore.isNewInstall) {
    steps.push(
      ['loadDirectories', appStore.loadDirectories()],
      ['loadLastScanTime', appStore.loadLastScanTime()],
      ['loadIndexingStatus', scanStore.loadIndexingStatus()],
      ['loadUnindexedCount', scanStore.loadUnindexedCount()],
      ['loadModels', modelsStore.loadModels()],
    );
  }
  const results = await Promise.allSettled(steps.map(([, p]) => p));
  results.forEach((result, i) => {
    if (result.status === 'rejected') {
      console.error(`[App] ${steps[i][0]} failed:`, result.reason);
    }
  });

  if (!appStore.isNewInstall) {
    void tryAutoReconnect();
  }
}

function retryBoot(): void {
  void runBoot();
}

onMounted(() => {
  void runBoot();
});

async function tryAutoReconnect(): Promise<void> {
  const syncStore = useSyncStore();
  try {
    if (syncStore.connection === 'connected') return;
    // Discover the host first: on Android this goes through NsdManager (raw
    // multicast in Rust is unreliable there), elsewhere through the Rust mDNS
    // path. The result is only a preferred URL — auto_reconnect still falls
    // back to mDNS and the saved session address.
    let hint: string | null = null;
    try {
      const hosts = await discoverLanDevices(2);
      const host = hosts[0];
      if (host?.ip && host.port) hint = `ws://${host.ip}:${host.port}`;
    } catch {
      // discovery is best-effort; saved/mDNS candidates still apply
    }
    await autoReconnect(hint);
  } catch (e) {
    console.error('[App] autoReconnect failed:', e);
  }
}

function handleClearSearch(): void {
  searchStore.clearQuery();
  searchStore.clearFilters();
}

function handleSearchPerson(person: { id: string | number; name: string }): void {
  searchStore.addFilter({ type: 'person', value: String(person.id), label: person.name });
  searchStore.clearQuery();
  uiStore.setPage('home');
}

function removeFilterChip(index: number): void {
  const filter = searchStore.activeFilters[index];
  if (filter) {
    searchStore.removeFilterValue(filter.type, filter.value);
  }
}
</script>

<template>
  <v-app>
    <template v-if="booting">
      <PageLoading :label="$t('common.loading')" />
    </template>

    <template v-else-if="bootError">
      <div
        class="d-flex flex-column align-center justify-center text-center pa-8"
        style="min-height: 100vh"
        role="alert"
      >
        <v-icon size="48" color="error" class="mb-4">mdi-alert-circle-outline</v-icon>
        <h3 class="text-h6 font-weight-bold text-high-emphasis mb-2">
          {{ $t('app.boot_failed') }}
        </h3>
        <p class="text-body-2 text-medium-emphasis mb-6">{{ $t('app.boot_failed_hint') }}</p>
        <v-btn variant="flat" color="primary" class="siegu-btn" @click="retryBoot">
          {{ $t('common.retry') }}
        </v-btn>
      </div>
    </template>

    <template v-else-if="appStore.isNewInstall">
      <ErrorBoundary>
        <OnboardingFlow />
      </ErrorBoundary>
    </template>

    <template v-else>
      <ScanExperience v-if="!runtimeStore.isGuest" />

      <AppToolbar v-if="currentPage === 'home' && !runtimeStore.isGuest" />

      <!-- Reserve space under the scroll content for the floating dock: it is
           fixed to the bottom of the viewport, so without this the trailing
           controls (e.g. the gallery's "Load more" button) end up underneath
           it. 96px clears the dock's pill + its mb-8 margin; the env() term
           covers the home indicator on phones. -->
      <v-main
        style="
          --v-layout-top: 0;
          --v-layout-bottom: 0;
          padding: 0 0 calc(96px + env(safe-area-inset-bottom, 0px));
        "
      >
        <ErrorBoundary :key="currentPage">
          <div data-tour="photos" class="w-100">
            <div
              v-if="
                !runtimeStore.isGuest && currentPage === 'home' && searchStore.activeFilters.length
              "
              class="d-flex align-center flex-wrap px-4 pt-2 ga-2"
              style="max-width: 980px; margin: 0 auto"
            >
              <v-chip
                v-for="(filter, index) in searchStore.activeFilters"
                :key="`${filter.type}-${filter.value}`"
                closable
                variant="tonal"
                @click:close="removeFilterChip(index)"
              >
                <v-icon start size="16">{{
                  filter.type === 'person'
                    ? 'mdi-account'
                    : filter.type === 'location'
                      ? 'mdi-map-marker'
                      : filter.type === 'tag'
                        ? 'mdi-tag'
                        : 'mdi-calendar-month'
                }}</v-icon>
                {{ filter.label }}
              </v-chip>
              <PersonMatchControls v-if="searchStore.personCount > 0" />
              <v-btn size="x-small" variant="text" @click="handleClearSearch">
                {{ t('search.clear_all') }}
              </v-btn>
            </div>
            <MediaLibrary
              v-if="currentPage === 'home'"
              :search-query="searchStore.query"
              :facets="searchStore.activeFilters"
              :filters="mediaFilters"
              @clear-search="handleClearSearch"
              @search-person="handleSearchPerson"
            />
          </div>
          <CollectionsView v-if="currentPage === 'collections' && !runtimeStore.isGuest" />
          <MapView v-if="currentPage === 'location' && !runtimeStore.isGuest" />
          <DeviceList v-if="currentPage === 'devices' && !runtimeStore.isGuest" />
          <DuplicateManager v-if="currentPage === 'duplicates' && !runtimeStore.isGuest" />
          <GuestUpsellView v-if="runtimeStore.isGuest && currentPage === 'settings'" />
          <SettingsView
            v-else-if="currentPage === 'settings' && !runtimeStore.isGuest"
            @done="uiStore.setPage('home')"
            @start-tour="appStore.startSettingsTour()"
          />
        </ErrorBoundary>
      </v-main>

      <ProgressBanner v-if="!runtimeStore.isGuest" />
      <AppDock />
    </template>

    <SyncStatusBanner v-if="!runtimeStore.isGuest" />
    <v-snackbar
      v-model="globalSnackbar.state.show"
      :timeout="6000"
      :color="globalSnackbar.state.color ?? 'primary'"
      location="bottom"
    >
      {{ globalSnackbar.state.text }}
    </v-snackbar>
    <v-snackbar v-model="fileSnackbar" timeout="5000" color="surface" location="bottom">
      <div class="d-flex align-center ga-2">
        <v-icon color="primary" size="20">mdi-file-image-outline</v-icon>
        <span>
          {{
            t('open_with.opened_in_siegu', { file: openedFile ? openedFileName(openedFile) : '' })
          }}
        </span>
      </div>
    </v-snackbar>
    <v-snackbar v-model="guestEnded" timeout="5000" color="surface" location="bottom">
      <div class="d-flex align-center ga-2">
        <v-icon color="error" size="20">mdi-close-circle-outline</v-icon>
        <span>{{ t('guest.share_ended') }}</span>
      </div>
    </v-snackbar>
    <GuestIntroOverlay
      v-if="runtimeStore.isGuest && !guest.ended.value"
      :force-close="guest.ended.value"
    />
    <GuidedTour
      v-if="!runtimeStore.isGuest"
      :active="appStore.showTour && !scanStore.showFullScreen"
      @finish="appStore.dismissTour()"
      @skip="appStore.dismissTour()"
    />
    <GuidedTour
      v-if="!runtimeStore.isGuest"
      :active="appStore.settingsShowTour && !scanStore.showFullScreen"
      :steps="settingsTourSteps"
      @finish="appStore.dismissSettingsTour()"
      @skip="appStore.dismissSettingsTour()"
    />
  </v-app>
</template>
