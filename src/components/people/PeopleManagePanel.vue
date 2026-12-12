<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Person } from '@/types/person';
import { normalizeIndexingCount } from '@/composables/useMediaUtils';
import UnnamedFacesGrid from './UnnamedFacesGrid.vue';

const props = defineProps<{
  faces: Person[];
  indexingCount: number;
  total?: number;
  loading?: boolean;
}>();

const emit = defineEmits<{
  startIndexing: [];
  viewCluster: [group: Person];
  promptName: [group: Person];
  suggestNames: [];
  loadMore: [];
}>();

const { t } = useI18n();

const formattedCount = computed(() =>
  normalizeIndexingCount(props.indexingCount).toLocaleString(
    localStorage.getItem('siegu_language') || 'en',
  ),
);
</script>

<template>
  <div class="people-manage-panel px-2">
    <div class="people-panel-header d-flex align-start justify-space-between flex-wrap ga-4 mb-5">
      <div class="people-panel-copy">
        <div class="d-flex align-center ga-2 mb-1">
          <h2 class="text-h6 font-weight-bold text-high-emphasis mb-0">
            {{ t('people.new_faces') }}
          </h2>
          <span v-if="faces.length > 0" class="count-pill">{{ faces.length }}</span>
        </div>
        <p class="text-body-2 text-medium-emphasis mb-0">
          {{ t('people.new_faces_desc') }}
        </p>
      </div>

      <div class="d-flex align-center ga-2 flex-shrink-0">
        <template v-if="indexingCount === 0">
          <v-btn
            variant="outlined"
            color="primary"
            size="small"
            prepend-icon="mdi-face-recognition"
            class="text-none rounded-lg"
            @click="emit('startIndexing')"
          >
            {{ t('people.index_faces') }}
          </v-btn>
          <v-btn
            variant="tonal"
            color="secondary"
            size="small"
            prepend-icon="mdi-buddycheck"
            class="text-none rounded-lg ml-2"
            @click="emit('suggestNames')"
          >
            {{ t('people.suggest_names') }}
          </v-btn>
        </template>
        <div v-else class="indexing-pill d-flex align-center ga-2 px-3 py-2 rounded-lg">
          <v-progress-circular
            indeterminate
            size="16"
            width="2"
            color="rgb(var(--v-theme-primary))"
          ></v-progress-circular>
          <span class="text-caption text-medium-emphasis">
            {{ t('people.indexing_remaining', { count: formattedCount }) }}
          </span>
        </div>
      </div>
    </div>

    <UnnamedFacesGrid
      v-if="faces.length > 0"
      :faces="faces"
      :total="total"
      :loading="loading"
      @view-cluster="(group) => emit('viewCluster', group)"
      @prompt-name="(group) => emit('promptName', group)"
      @load-more="emit('loadMore')"
    />

    <div v-else-if="indexingCount === 0" class="people-empty text-center">
      <div class="people-empty-icon mx-auto mb-4">
        <v-icon size="28" color="rgba(var(--v-theme-on-surface), 0.4)">mdi-account-search</v-icon>
      </div>
      <div class="text-body-1 font-weight-bold text-high-emphasis mb-1">
        {{ t('people.no_faces') }}
      </div>
      <p class="text-body-2 text-medium-emphasis mx-auto mb-0 max-w-420">
        {{ t('people.no_faces_desc') }}
      </p>
    </div>
  </div>
</template>

<style scoped>
.people-panel-copy {
  min-width: 0;
  max-width: 560px;
}
.count-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 22px;
  height: 22px;
  padding: 0 7px;
  border-radius: 999px;
  background: rgba(var(--v-theme-primary), 0.12);
  color: rgb(var(--v-theme-primary));
  font-size: 0.72rem;
  font-weight: 700;
}
.indexing-pill {
  background: rgba(var(--v-theme-on-surface), 0.05);
  border: 1px solid rgba(var(--v-theme-on-surface), 0.08);
}
.people-empty {
  padding: 40px 16px 32px;
  border: 1px dashed rgba(var(--v-theme-on-surface), 0.14);
  border-radius: 18px;
}
.people-empty-icon {
  width: 64px;
  height: 64px;
  border-radius: 9999px;
  background: rgba(var(--v-theme-on-surface), 0.05);
  display: flex;
  align-items: center;
  justify-content: center;
}
.max-w-420 {
  max-width: 420px;
}
</style>
