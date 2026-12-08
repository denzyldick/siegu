<template>
  <div v-edge-scroll class="magic-grid">
    <v-btn
      v-for="tile in tiles"
      v-show="!tile.hidden"
      :key="tile.key"
      class="magic-card"
      :class="{ 'magic-card--active': tile.active }"
      @click="onTileClick(tile)"
    >
      <div class="magic-icon" style="--magic: rgb(var(--v-theme-primary))">
        <v-icon size="20">{{ tile.icon }}</v-icon>
      </div>
      <div class="magic-label">{{ tile.label }}</div>
      <div class="magic-count">{{ tile.count }}</div>
    </v-btn>
  </div>
</template>

<script setup lang="ts">
import { vEdgeScroll } from '@/directives/edgeScroll';

// One discover tile: a filter toggle (favorites, videos, faces, papers,
// nsfw, storage) or the "surprise me" action. Extracted from SearchBar.vue,
// which builds the list from the search store's counts and active filters.
export interface MagicTile {
  key: 'favorites' | 'videos' | 'faces' | 'papers' | 'nsfw' | 'storage' | 'surprise';
  icon: string;
  label: string;
  count: string | number;
  active: boolean;
  hidden?: boolean;
}

defineProps<{
  tiles: MagicTile[];
}>();

const emit = defineEmits<{
  'toggle-media': [type: Exclude<MagicTile['key'], 'surprise'>];
  surprise: [];
}>();

function onTileClick(tile: MagicTile): void {
  if (tile.key === 'surprise') emit('surprise');
  else emit('toggle-media', tile.key);
}
</script>

<style scoped>
.magic-grid {
  display: flex;
  flex-wrap: nowrap;
  align-items: stretch;
  gap: 10px;
  padding: 8px 18px 14px;
  overflow-x: auto;
  scrollbar-width: none;
}

.magic-grid::-webkit-scrollbar {
  display: none;
}

.magic-card {
  display: flex;
  flex: 0 0 auto;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  width: 88px;
  height: 88px;
  padding: 12px;
  border-radius: 8px;
  border: 1px solid rgba(var(--v-theme-on-surface), 0.12);
  -webkit-appearance: none;
  appearance: none;
  background: rgb(var(--v-theme-surface));
  cursor: pointer;
  user-select: none;
  transition: all 0.2s cubic-bezier(0.4, 0, 0.2, 1);
}

.magic-card:hover {
  transform: translateY(-2px);
  background: color-mix(in srgb, rgb(var(--v-theme-on-surface)) 6%, transparent);
}

.magic-card--active {
  background: color-mix(in srgb, rgb(var(--v-theme-on-surface)) 8%, transparent);
}

.magic-icon {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: color-mix(in srgb, var(--magic) 16%, transparent);
  color: var(--magic);
}

.magic-label {
  font-size: 11px;
  font-weight: 600;
  color: rgb(var(--v-theme-on-surface));
  text-align: center;
  line-height: 1.2;
}

.magic-count {
  font-size: 11px;
  font-weight: 700;
  color: rgba(var(--v-theme-on-surface), 0.6);
}

@media (max-width: 640px) {
  .magic-grid {
    padding: 8px 12px 12px;
  }
}
</style>
