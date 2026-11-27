<template>
  <v-card
    class="story-card"
    width="220"
    rounded="lg"
    variant="tonal"
    tabindex="0"
    role="button"
    :aria-label="story.title"
    @click="emit('open')"
    @keydown.enter.prevent="emit('open')"
    @keydown.space.prevent="emit('open')"
  >
    <div class="story-cover">
      <img v-if="thumbnail" :src="thumbnail" :alt="story.title" />
      <div v-else class="story-cover-placeholder">
        <v-icon size="32">mdi-book-open-variant</v-icon>
      </div>
      <v-chip class="story-badge" size="x-small" color="primary" variant="flat">
        {{ $t('search.story_badge') }}
      </v-chip>
    </div>
    <v-card-text class="pa-3">
      <div class="text-subtitle-2 font-weight-bold text-truncate" :title="story.title">
        {{ story.title }}
      </div>
      <div class="text-caption text-medium-emphasis mt-1">
        {{ story.date_range }} · {{ $t('media.items_count', { count: story.count }) }}
      </div>
    </v-card-text>
  </v-card>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { invoke } from '@/services/invoke';
import { useMediaUrl } from '@/composables/useMediaUrl';
import type { MediaItem } from '@/types/media';
import type { StoryCardData } from '@/types/search';

const props = defineProps<{ story: StoryCardData }>();
const emit = defineEmits<{ open: [] }>();

const cover = ref<MediaItem | null>(null);
const coverRef = computed(() => cover.value);
const { mediaSrcRef } = useMediaUrl();
const thumbnail = mediaSrcRef(coverRef, 'thumb');

watch(
  () => props.story.cover_photo_id,
  async (id) => {
    if (!id) {
      cover.value = null;
      return;
    }
    const raw = await invoke<string>('get_photo_by_id', { id });
    cover.value = raw === 'null' ? null : (JSON.parse(raw) as MediaItem);
  },
  { immediate: true },
);
</script>

<style scoped>
.story-card {
  cursor: pointer;
  flex: 0 0 auto;
  text-align: left;
}

.story-cover {
  position: relative;
  height: 112px;
  overflow: hidden;
  background: rgba(var(--v-theme-on-surface), 0.08);
}

.story-cover img,
.story-cover-placeholder {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.story-cover-placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  color: rgba(var(--v-theme-on-surface), 0.35);
}

.story-badge {
  position: absolute;
  left: 8px;
  bottom: 8px;
}
</style>
