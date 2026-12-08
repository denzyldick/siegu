<template>
  <div>
    <div class="d-flex align-center px-2 mb-4">
      <v-btn
        icon
        variant="text"
        size="small"
        :aria-label="$t('albums.back')"
        @click="$emit('close')"
      >
        <v-icon size="20">mdi-arrow-left</v-icon>
      </v-btn>
      <div class="ml-2">
        <h1 class="text-h6 font-weight-bold text-high-emphasis letter-spacing-tight">
          {{ $t('albums.section_trash') }}
        </h1>
        <p class="text-caption text-disabled">
          {{ photos.length }} {{ $t('albums.items_count', { count: photos.length }) }}
        </p>
      </div>
      <v-spacer></v-spacer>
      <v-btn
        variant="flat"
        color="error"
        class="px-3 px-sm-4"
        size="small"
        :aria-label="$t('albums.empty_trash')"
        @click="requestEmptyTrash"
      >
        <v-icon size="16">mdi-delete-sweep</v-icon>
        <span class="d-none d-sm-inline ml-2">{{ $t('albums.empty_trash') }}</span>
      </v-btn>
    </div>
    <PageLoading v-if="loading" class="py-12" />
    <div
      v-else-if="photos.length > 0"
      class="photo-row"
      :style="{ gridTemplateColumns: `repeat(${columns}, 1fr)` }"
    >
      <div v-for="photo in photos" :key="photo.id" class="trash-photo-wrapper">
        <MediaCard :path="photo" :selected="false" :selection-mode="false" @click="() => {}" />
        <div class="trash-actions d-flex ga-1">
          <v-btn
            size="small"
            variant="flat"
            color="primary"
            :aria-label="$t('albums.restore_item')"
            @click="handleRestorePhoto(String(photo.id))"
          >
            <v-icon size="16">mdi-restore</v-icon>
          </v-btn>
          <v-btn
            size="small"
            variant="flat"
            color="error"
            :aria-label="$t('albums.delete_forever')"
            @click="requestDeleteForever(String(photo.id))"
          >
            <v-icon size="16">mdi-delete</v-icon>
          </v-btn>
        </div>
      </div>
    </div>
    <div
      v-else
      class="empty-state-container d-flex flex-column align-center justify-center text-center py-12"
    >
      <v-icon size="80" color="rgba(var(--v-theme-on-surface), 0.25)"
        >mdi-delete-empty-outline</v-icon
      >
      <h3 class="text-h5 font-weight-bold text-high-emphasis mb-2 mt-4">
        {{ $t('albums.trash_empty') }}
      </h3>
    </div>

    <!-- Confirm before anything destructive: the trash has no undo. -->
    <v-dialog
      :model-value="pendingConfirm !== null"
      max-width="420"
      @update:model-value="pendingConfirm = null"
    >
      <v-card rounded="xl" class="pa-2">
        <v-card-title class="text-h6 font-weight-bold text-high-emphasis">
          {{ pendingConfirm?.title }}
        </v-card-title>
        <v-card-text class="text-body-2 text-medium-emphasis">
          {{ pendingConfirm?.message }}
        </v-card-text>
        <v-card-actions class="justify-end ga-2">
          <v-btn variant="text" @click="pendingConfirm = null">
            {{ $t('common.cancel') }}
          </v-btn>
          <v-btn color="error" variant="flat" @click="runPendingConfirm">
            {{ $t('common.delete') }}
          </v-btn>
        </v-card-actions>
      </v-card>
    </v-dialog>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import MediaCard from '@/components/MediaCard.vue';
import PageLoading from '@/components/shared/PageLoading.vue';
import { useAlbumsStore } from '@/stores/albums';
import type { MediaItem } from '@/types/media';

// Trash view, extracted from CollectionsView: it owns its own list, loading
// state and restore/delete actions; the parent only toggles its visibility.
defineProps<{
  columns: number;
}>();

const emit = defineEmits<{
  close: [];
}>();

const albumsStore = useAlbumsStore();
const { t } = useI18n();
const photos = ref<MediaItem[]>([]);
const loading = ref(false);
// Pending destructive action, confirmed through the dialog below. Deleting
// from trash used to be a single click with no way back.
const pendingConfirm = ref<{
  title: string;
  message: string;
  confirm: () => Promise<void>;
} | null>(null);

async function loadTrash(): Promise<void> {
  loading.value = true;
  try {
    const { listTrash } = await import('@/services/tauri');
    photos.value = await listTrash(200);
  } catch (e) {
    console.error('[Collections] Failed to load trash:', e);
  } finally {
    loading.value = false;
  }
}

async function handleRestorePhoto(id: string): Promise<void> {
  const { restorePhoto } = await import('@/services/tauri');
  await restorePhoto(id);
  photos.value = photos.value.filter((p) => String(p.id) !== id);
  await albumsStore.loadSections();
}

function requestDeleteForever(id: string): void {
  pendingConfirm.value = {
    title: t('albums.delete_forever'),
    message: t('albums.delete_photo_confirm'),
    confirm: async () => {
      const { invoke } = await import('@/services/invoke');
      await invoke('delete_photo_permanently', { id });
      photos.value = photos.value.filter((p) => String(p.id) !== id);
      await albumsStore.loadSections();
    },
  };
}

function requestEmptyTrash(): void {
  pendingConfirm.value = {
    title: t('albums.empty_trash'),
    message: t('albums.empty_trash_confirm'),
    confirm: async () => {
      const { emptyTrash } = await import('@/services/tauri');
      await emptyTrash();
      photos.value = [];
      await albumsStore.loadSections();
      emit('close');
    },
  };
}

async function runPendingConfirm(): Promise<void> {
  const pending = pendingConfirm.value;
  pendingConfirm.value = null;
  if (pending) await pending.confirm();
}

onMounted(loadTrash);
</script>

<style scoped>
.photo-row {
  display: grid;
  gap: 0;
}

.trash-photo-wrapper {
  position: relative;
}

.trash-actions {
  position: absolute;
  bottom: 8px;
  right: 8px;
  z-index: 10;
}
</style>
