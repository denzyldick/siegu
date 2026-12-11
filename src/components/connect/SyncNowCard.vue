<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { useSyncStore } from '@/stores/sync';
import { useSettingsStore } from '@/stores/settings';
import { APP_PRO_URL } from '@/services/appConfig';

const props = defineProps<{
  progress: number;
  itemsCompleted: number;
  itemsTotal: number;
}>();

const syncStore = useSyncStore();
const settingsStore = useSettingsStore();

onMounted(() => {
  // isPro reads the config tier, which the settings store only loads when
  // Settings is opened. Load it here too so a Pro user who never visited
  // Settings this session doesn't get upsold their own feature (same reason
  // as in ConnectView). Failures leave isPro false (upsell shows).
  void settingsStore.loadProConfig();
});

// Overall batch percentage; per-file byte progress is too jumpy (it resets
// to ~0 for every file, hence the old 1%→100% flicker).
const batchProgress = computed(() =>
  props.itemsTotal > 0 ? Math.round((props.itemsCompleted / props.itemsTotal) * 100) : null,
);
</script>

<template>
  <div class="d-flex flex-column align-center w-100 ga-2">
    <div v-if="syncStore.currentFile" class="d-flex flex-column align-center w-100 ga-2">
      <img
        v-if="syncStore.currentFile.thumbnail"
        :src="syncStore.currentFile.thumbnail"
        class="rounded"
        alt=""
        style="width: 96px; height: 96px; object-fit: cover"
      />
      <span class="text-caption text-medium-emphasis text-truncate w-100 text-center">
        {{ syncStore.currentFile.filename }}
      </span>
      <div class="d-flex align-center ga-2 w-100">
        <v-progress-linear
          v-if="batchProgress !== null"
          :model-value="batchProgress"
          color="success"
          height="6"
          rounded
          class="flex-grow-1"
        />
        <v-progress-linear
          v-else
          indeterminate
          color="success"
          height="6"
          rounded
          class="flex-grow-1"
        />
        <span
          v-if="itemsTotal > 0"
          class="text-caption font-weight-bold"
          style="color: rgb(var(--v-theme-success))"
        >
          {{ itemsCompleted }}/{{ itemsTotal }}
        </span>
      </div>
    </div>
    <!-- No file flowing yet: the sync is waiting on the other device. Name
         the wait and the fix instead of leaving a bare spinner. -->
    <div v-else class="d-flex flex-column align-center w-100 ga-2">
      <v-progress-linear indeterminate color="success" height="4" class="w-100" />
      <div
        v-if="!settingsStore.hasProAccess"
        class="text-caption text-medium-emphasis text-center"
        data-test="sync-waiting-upsell"
      >
        {{ $t('connect.sync_waiting') }}
        <a
          :href="APP_PRO_URL"
          target="_blank"
          rel="noopener"
          class="font-weight-bold text-primary"
          >{{ $t('pro.cta') }}</a
        >
      </div>
    </div>
  </div>
</template>
