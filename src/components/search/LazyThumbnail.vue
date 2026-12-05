<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { acquireDecodeSlot, releaseDecodeSlot } from '@/composables/useDecodeQueue';

const props = defineProps<{
  src: string;
  alt?: string;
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

// Only ONE image decodes at a time globally. Cards request a decode slot when
// they enter the viewport; the slot is released on load/error so the next
// queued card can go. This prevents WebKitGTK from freezing when a batch of
// thumbnails decodes simultaneously.
async function loadSrc(src: string): Promise<void> {
  if (loaded.value || errored.value || !img.value) return;
  await acquireDecodeSlot();
  decodeSlot = true;
  img.value.src = src;
}

function releaseSlot(): void {
  if (decodeSlot) {
    releaseDecodeSlot(false);
    decodeSlot = false;
  }
}

onMounted(() => {
  if (!img.value || typeof IntersectionObserver === 'undefined') {
    if (img.value) {
      img.value.src = props.src;
    }
    return;
  }
  observer = new IntersectionObserver(
    (entries) => {
      const entry = entries[0];
      if (!entry) return;
      if (entry.isIntersecting) {
        loadSrc(props.src).catch(() => {});
        observer?.disconnect();
        observer = null;
      }
    },
    { threshold: 0, rootMargin: '200px' },
  );
  observer.observe(img.value);
});

onUnmounted(() => {
  releaseSlot();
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
      img.value.src = newSrc;
      // Decode will be triggered by load event or the next viewport enter.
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
    @load="() => { loaded.value = true; releaseSlot(); emit('load'); }"
    @error="() => { errored.value = true; releaseSlot(); emit('error'); }"
    width="100"
    height="100"
    loading="lazy"
    decoding="async"
  />
</template>

<style scoped>
.lazy-thumb {
  width: 100px;
  height: 100px;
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
