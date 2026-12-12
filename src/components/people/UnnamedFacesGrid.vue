<script setup lang="ts">
import { computed, ref } from 'vue';
import type { Person } from '@/types/person';
import { getFaceImageSrc } from '@/composables/useMediaUtils';

const PREVIEW_COUNT = 12;

const props = defineProps<{
  faces: Person[];
  /** Total unnamed groups in the library, which can be far more than the
   *  page currently loaded. */
  total?: number;
  loading?: boolean;
}>();

const emit = defineEmits<{
  viewCluster: [group: Person];
  promptName: [group: Person];
  loadMore: [];
}>();

const expanded = ref(false);
const totalCount = computed(() => props.total ?? props.faces.length);
const visibleFaces = computed(() =>
  expanded.value ? props.faces : props.faces.slice(0, PREVIEW_COUNT),
);
const hasMore = computed(() => props.faces.length < totalCount.value);

/** Expanding renders what is already loaded and pulls the next page. Each page
 *  is a bounded batch, so "show all" never mounts thousands of crops at once. */
function expand(): void {
  expanded.value = true;
  if (hasMore.value) emit('loadMore');
}
</script>

<template>
  <section v-if="faces.length > 0" class="animate-fade-up" :style="{ animationDelay: '0.1s' }">
    <div class="face-grid">
      <div
        v-for="group in visibleFaces"
        :key="group.id"
        class="unnamed-card-reimagined face-tile"
        role="button"
        tabindex="0"
        :aria-label="`${$t('people.name_group')} — ${group.face_count}`"
        @click="emit('viewCluster', group)"
        @keydown.enter.prevent="emit('viewCluster', group)"
        @keydown.space.prevent="emit('viewCluster', group)"
      >
        <div class="image-wrapper pos-rel">
          <v-img
            :src="getFaceImageSrc(group.representative_crop, group.encoded)"
            aspect-ratio="1"
            cover
            class="face-img"
          ></v-img>
          <span v-if="group.face_count > 1" class="cluster-badge">
            <v-icon size="12">mdi-account-multiple-outline</v-icon>
            {{ group.face_count }}
          </span>
          <v-btn
            icon="mdi-pencil-outline"
            size="x-small"
            variant="flat"
            color="surface"
            class="face-name-btn"
            :aria-label="$t('people.name_group')"
            @click.stop="emit('promptName', group)"
          ></v-btn>
          <span class="face-hover-cta">{{ $t('people.name_group') }}</span>
        </div>
      </div>
    </div>

    <div
      v-if="totalCount > PREVIEW_COUNT || expanded"
      class="d-flex flex-wrap justify-center align-center ga-2 mt-5"
    >
      <template v-if="!expanded">
        <v-btn
          variant="text"
          size="small"
          color="primary"
          class="text-none font-weight-bold"
          prepend-icon="mdi-chevron-down"
          @click="expand"
        >
          {{ $t('people.show_all_faces', { count: totalCount }) }}
        </v-btn>
      </template>
      <template v-else>
        <v-btn
          v-if="hasMore"
          variant="tonal"
          size="small"
          color="primary"
          class="text-none font-weight-bold"
          prepend-icon="mdi-chevron-down"
          :loading="loading"
          @click="emit('loadMore')"
        >
          {{ $t('people.load_more_faces') }}
        </v-btn>
        <v-btn
          variant="text"
          size="small"
          color="primary"
          class="text-none font-weight-bold"
          prepend-icon="mdi-chevron-up"
          @click="expanded = false"
        >
          {{ $t('people.show_less_faces') }}
        </v-btn>
      </template>
    </div>
  </section>
</template>

<style scoped>
.face-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 12px;
}

.unnamed-card-reimagined {
  background: rgb(var(--v-theme-surface));
  border: 1px solid rgba(var(--v-theme-on-surface), 0.07);
  border-radius: 14px;
  overflow: hidden;
  cursor: pointer;
  outline: none;
  transition:
    transform 0.18s ease,
    box-shadow 0.18s ease,
    border-color 0.18s ease;
}

.unnamed-card-reimagined:hover,
.unnamed-card-reimagined:focus-visible {
  transform: translateY(-2px);
  border-color: rgba(var(--v-theme-primary), 0.35);
  box-shadow: 0 8px 22px rgba(0, 0, 0, 0.16);
}

.unnamed-card-reimagined:focus-visible {
  outline: 2px solid rgb(var(--v-theme-primary));
  outline-offset: 2px;
}

.image-wrapper {
  position: relative;
  aspect-ratio: 1;
  background: rgb(var(--v-theme-surface-light));
  overflow: hidden;
}

.face-img {
  transition: transform 0.45s cubic-bezier(0.4, 0, 0.2, 1);
}
.unnamed-card-reimagined:hover .face-img {
  transform: scale(1.05);
}

.cluster-badge {
  position: absolute;
  top: 8px;
  left: 8px;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 2px 7px;
  border-radius: 999px;
  font-size: 0.7rem;
  font-weight: 700;
  color: #fff;
  background: rgba(20, 20, 24, 0.55);
  backdrop-filter: blur(6px);
}

.face-name-btn {
  position: absolute;
  top: 8px;
  right: 8px;
  z-index: 2;
  opacity: 0;
  transform: translateY(-2px);
  transition:
    opacity 0.18s ease,
    transform 0.18s ease;
}
.unnamed-card-reimagined:hover .face-name-btn,
.unnamed-card-reimagined:focus-within .face-name-btn {
  opacity: 1;
  transform: translateY(0);
}

.face-hover-cta {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 1;
  padding: 26px 8px 8px;
  text-align: center;
  font-size: 0.72rem;
  font-weight: 600;
  color: #fff;
  background: linear-gradient(to top, rgba(0, 0, 0, 0.66), transparent);
  opacity: 0;
  transition: opacity 0.18s ease;
  pointer-events: none;
}
.unnamed-card-reimagined:hover .face-hover-cta,
.unnamed-card-reimagined:focus-within .face-hover-cta {
  opacity: 1;
}

/* Touch devices have no hover: keep both actions visible. */
@media (hover: none) {
  .face-name-btn,
  .face-hover-cta {
    opacity: 1;
    transform: none;
  }
}

.pos-rel {
  position: relative;
}
</style>
