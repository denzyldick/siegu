<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue';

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

onMounted(() => {
  // If src is a data URI (base64 encoded), load immediately - no network fetch needed.
  if (props.src.startsWith('data:')) {
    loaded.value = true;
    return;
  }
  observer = new IntersectionObserver(
    (entries) => {
      const entry = entries[0];
      if (entry?.isIntersecting && img.value && !loaded.value && !errored.value) {
        img.value.src = props.src;
        img.value.loading = 'lazy';
        img.value.decoding = 'async';
        observer?.disconnect();
        observer = null;
      }
    },
    { threshold: 0, rootMargin: '200px' },
  );
  if (img.value) observer.observe(img.value);
});

onUnmounted(() => {
  observer?.disconnect();
  observer = null;
});
</script>

<template>
  <img
    ref="img"
    :alt="alt"
    class="lazy-thumb"
    :class="{ 'is-loaded': loaded, 'has-error': errored }"
    @load="() => { loaded.value = true; emit('load'); }"
    @error="() => { errored.value = true; emit('error'); }"
    width="100"
    height="100"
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
</style>
