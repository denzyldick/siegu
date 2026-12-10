<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { acquireDecodeSlot, releaseDecodeSlot } from '@/composables/useDecodeQueue';

const props = defineProps<{
  src: string;
  alt?: string;
  width?: number;
  height?: number;
}>();

const emit = defineEmits<{
  load: [];
  error: [];
}>();

const img = ref<HTMLImageElement | null>(null);
const loaded = ref(false);
const errored = ref(false);
let observer: IntersectionObserver | null = null;
let decodeSlot = false;
let queued = false; // true while waiting for a decode slot
let holding = false; // true between acquireDecodeSlot() and load/error
let loadTimer: ReturnType<typeof setTimeout> | null = null; // fallback loader

// Only TWO images decode at a time globally. Cards request a decode slot when
// they enter the viewport; the slot is released on load/error so the next
// queued card can go. This prevents WebKitGTK from freezing when a batch of
// thumbnails decodes simultaneously.
async function loadSrc(src: string): Promise<void> {
  if (loaded.value || errored.value || !img.value || decodeSlot || queued) return;
  queued = true;
  await acquireDecodeSlot();
  queued = false;
  holding = true;
  // The element may have unmounted (or a newer src may have arrived) while we
  // waited in the queue. Release the slot instead of leaking it.
  if (!img.value || loaded.value || errored.value) {
    releaseSlot();
    return;
  }
  decodeSlot = true;
  img.value.src = src;
}

function releaseSlot(): void {
  if (holding || decodeSlot) {
    releaseDecodeSlot();
    holding = false;
    decodeSlot = false;
  }
}

function onImgLoad(): void {
  loaded.value = true;
  releaseSlot();
  emit('load');
}

function onImgError(): void {
  errored.value = true;
  releaseSlot();
  emit('error');
}

onMounted(() => {
  if (!img.value || typeof IntersectionObserver === 'undefined') {
    void loadSrc(props.src);
    return;
  }
  observer = new IntersectionObserver(
    (entries) => {
      const entry = entries[0];
      if (!entry) return;
      if (entry.isIntersecting) {
        if (loadTimer) {
          clearTimeout(loadTimer);
          loadTimer = null;
        }
        void loadSrc(props.src);
        observer?.disconnect();
        observer = null;
      }
    },
    { threshold: 0, rootMargin: '200px' },
  );
  observer.observe(img.value);
  // Fallback: some ancestors (transformed/scrolled containers) make
  // IntersectionObserver's root differ from the viewport, so an in-view card
  // may never be reported as intersecting. Guarantee the thumbnail still
  // loads instead of staying grey forever.
  loadTimer = setTimeout(() => {
    loadTimer = null;
    if (!loaded.value && !errored.value && img.value) {
      void loadSrc(props.src);
      observer?.disconnect();
      observer = null;
    }
  }, 1500);
});

onUnmounted(() => {
  releaseSlot();
  if (loadTimer) {
    clearTimeout(loadTimer);
    loadTimer = null;
  }
  if (img.value) {
    img.value.src = '';
  }
  observer?.disconnect();
  observer = null;
});

watch(
  () => props.src,
  (newSrc) => {
    loaded.value = false;
    errored.value = false;
    releaseSlot();
    if (img.value && newSrc) {
      // Route the new src through the shared queue instead of assigning
      // img.src directly, which bypassed the decode limiter.
      void loadSrc(newSrc);
    }
  },
);
</script>

<template>
  <img
    ref="img"
    :alt="alt"
    class="lazy-thumb"
    :class="{ 'is-loaded': loaded, 'has-error': errored }"
    :style="{
      width: props.width ? `${props.width}px` : '',
      height: props.height ? `${props.height}px` : '',
    }"
    @load="onImgLoad"
    @error="onImgError"
    :width="props.width ?? 100"
    :height="props.height ?? 100"
    loading="lazy"
    decoding="async"
  />
</template>

<style scoped>
.lazy-thumb {
  object-fit: cover;
  background: rgba(var(--v-theme-surface-variant), 0.3);
  border-radius: 8px;
  transition: opacity 0.2s;
}
.lazy-thumb.has-error {
  background: rgba(var(--v-theme-error), 0.15);
}
.lazy-thumb:not(.is-loaded):not(.has-error) {
  opacity: 0.5;
}
</style>
