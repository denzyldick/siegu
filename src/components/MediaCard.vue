<template>
  <div
    class="media-card-container"
    ref="containerRef"
    :class="{ 'is-selected': selected, 'selection-active': selectionMode }"
    role="button"
    tabindex="0"
    :data-photo-id="path.id"
    :aria-label="cardLabel"
    @click="handleClick"
    @keydown="onCardKeydown"
  >
    <div
      class="media-card-wrapper elevation-1"
      @mouseenter="startPreview"
      @mouseleave="stopPreview"
    >
      <template v-if="isVisible">
        <div class="media-card-shimmer" :class="{ 'is-hidden': imgLoaded }"></div>
        <video
          v-if="showHoverPreview && showThumbnail"
          :src="computedVideoUrl"
          :type="videoType"
          class="media-card-img"
          muted
          loop
          autoplay
          playsinline
          preload="metadata"
          @error="onVideoError($event)"
        ></video>
        <img
          ref="imgRef"
          v-else-if="effectiveImageSrc && showThumbnail"
          :src="effectiveImageSrc"
          decoding="async"
          alt=""
          class="media-card-img"
          @load="onMainLoad"
          @error="onImageErrorHandler"
        />
        <img
          ref="imgRef"
          v-else-if="effectivePosterSrc && showThumbnail"
          :src="effectivePosterSrc"
          alt=""
          class="media-card-img"
          @load="onMainLoad"
          @error="onPosterErrorHandler"
        />
        <video
          v-else-if="isVideo && !path.encoded && computedVideoUrl && showThumbnail"
          :src="computedVideoUrl"
          :type="videoType"
          class="media-card-img"
          muted
          playsinline
          preload="metadata"
          @error="onVideoError($event)"
        ></video>
        <div v-else class="media-card-img img-placeholder"></div>

        <div class="scrim-overlay"></div>

        <v-btn
          v-if="notSynced"
          variant="flat"
          class="action-btn not-synced-badge"
          :title="$t('media_card.not_synced')"
          @click.stop="$emit('not-synced')"
        >
          <v-icon size="14" color="white">mdi-cloud-upload-outline</v-icon>
        </v-btn>

        <v-btn
          v-if="isViewOnly"
          variant="flat"
          class="action-btn view-only-badge"
          :title="$t('media_card.view_only')"
        >
          <v-icon size="14" color="white">mdi-cloud-outline</v-icon>
        </v-btn>

        <div v-if="isVideo" class="video-indicator">
          <v-icon color="white" size="20">mdi-play</v-icon>
        </div>

        <div v-if="isFavorite" class="favorite-heart" :class="{ pop: heartPop }">
          <v-icon color="white" size="56">mdi-heart</v-icon>
        </div>

        <div v-if="nsfwScore >= NSFW_THRESHOLD" class="nsfw-badge" :title="$t('media_card.nsfw')">
          <v-icon size="14" color="white">mdi-alert-octagon</v-icon>
          <span>{{ Math.round(nsfwScore * 100) }}%</span>
        </div>

        <div
          v-if="aestheticsDisplay != null"
          class="aesthetics-badge"
          :title="$t('media_card.aesthetics')"
        >
          <v-icon size="14" color="white">mdi-star</v-icon>
          <span>{{ aestheticsDisplay }}</span>
        </div>

        <div
          v-if="depthScore != null"
          class="depth-badge"
          :title="$t('media_card.depth')"
        >
          <v-icon size="14" color="white">mdi-layer-multiple</v-icon>
          <span>{{ depthScore }}</span>
        </div>

        <div
          v-if="audioTag != null"
          class="audio-badge"
          :title="$t('media_card.audio_tag')"
        >
          <v-icon size="14" color="white">mdi-wave</v-icon>
          <span>{{ audioTag }}</span>
        </div>

        <div v-if="selectionMode" class="selection-indicator">
          <div class="check-circle" :class="{ checked: selected }">
            <v-icon v-if="selected" color="white" size="16">mdi-check</v-icon>
          </div>
        </div>

        <v-btn
          v-if="isAnalyzed"
          variant="flat"
          class="action-btn ai-badge"
          :title="$t('media_card.ai_analyzed')"
        >
          <v-icon size="14" color="white">mdi-auto-fix</v-icon>
        </v-btn>
      </template>
      <div v-else class="viewport-placeholder h-100 w-100 d-flex align-center justify-center"></div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { useMediaUrl } from '@/composables/useMediaUrl';
import { useUiPerf } from '@/composables/useUiPerf';
import { isVideo as checkIsVideo } from '@/composables/useMediaUtils';
import { acquireDecodeSlot, releaseDecodeSlot } from '@/composables/useDecodeQueue';
import { isTauri } from '@/services/tauri';
import { canPlayVideoFile } from '@/utils/mediaCapabilities';
import type { MediaItem } from '@/types/media';

const props = withDefaults(
  defineProps<{
    path: MediaItem;
    selected: boolean;
    selectionMode: boolean;
    // When false, no thumbnails are rendered — WebKitGTK caches decoded images
    // in memory and never releases them, causing multi-GB RSS growth and
    // freezes on large libraries. Defaults to true so thumbnails show by
    // default; MediaLibrary passes it explicitly when needed.
    showThumbnail?: boolean;
  }>(),
  {
    showThumbnail: true,
  },
);

const emit = defineEmits<{
  'toggle-favorite': [id: string | number];
  'not-synced': [];
  click: [];
  select: [id: string | number];
}>();

const { t } = useI18n();
const { mediaSrcRef, remoteThumbUrl } = useMediaUrl();
const pathRef = computed(() => props.path);
const thumbRef = mediaSrcRef(pathRef, 'thumb');
const videoSrcRef = mediaSrcRef(pathRef, 'original');

const containerRef = ref<HTMLDivElement | null>(null);
const isVisible = ref(false);
const imgLoaded = ref(false);
let observer: IntersectionObserver | null = null;
let hasEnteredViewport = false;
let decodeSlot = false; // true while this card holds a decode slot
let unmounted = false;

const { mark, measure } = useUiPerf(`MediaCard:${props.path?.id ?? '?'}`);

// Pending (desired) image sources — kept in sync with props by the watcher
// below. Effective sources are only assigned to the DOM when the card is
// visible and a decode slot is available, preventing batch thumbnail decode
// freezes.
const pendingImageSrc = ref<string | undefined>(undefined);
const pendingPosterSrc = ref<string | undefined>(undefined);

const effectiveImageSrc = ref<string | undefined>(undefined);
const effectivePosterSrc = ref<string | undefined>(undefined);

function onMainLoad(): void {
  imgLoaded.value = true;
  measure('mounted-to-image', 'mounted', 'image-load');
  mark('image-load');
  // Release decode slot so the next queued card can decode.
  if (decodeSlot) {
    releaseDecodeSlot();
    decodeSlot = false;
  }
}

function onImageErrorHandler(): void {
  if (decodeSlot) {
    releaseDecodeSlot();
    decodeSlot = false;
  }
}

function onPosterErrorHandler(): void {
  posterFailed.value = true;
  if (decodeSlot) {
    releaseDecodeSlot();
    decodeSlot = false;
  }
}

// Release the shared decode slot held by this card, letting the next queued
// card decode. Safe to call when no slot is held.
function releaseSlot(): void {
  if (decodeSlot) {
    releaseDecodeSlot();
    decodeSlot = false;
  }
}

// Request a decode slot and assign the pending src to the DOM. Only one card
// at a time may hold a slot; others wait in the shared decode queue.
// If no slot is granted within ACQUIRE_TIMEOUT_MS the card renders its
// placeholder instead of staying grey forever (a hung decode can't stall
// the whole grid).
function attemptDecode(src: string | undefined): void {
  if (!src) return;
  acquireDecodeSlot().then((gotSlot) => {
    // The card may have unmounted while queued; don't leak a slot nobody
    // will ever release.
    if (unmounted) {
      if (gotSlot) releaseDecodeSlot();
      return;
    }
    if (!gotSlot) return;
    decodeSlot = true;
    if (pendingImageSrc.value) {
      effectiveImageSrc.value = pendingImageSrc.value;
      effectivePosterSrc.value = undefined;
    } else if (pendingPosterSrc.value) {
      effectivePosterSrc.value = pendingPosterSrc.value;
      effectiveImageSrc.value = undefined;
    }
  });
}

// When the card enters the viewport, try to decode its image.
function onViewportEnter(): void {
  hasEnteredViewport = true;
  // If the image is already loaded, nothing to do.
  if (effectiveImageSrc.value || effectivePosterSrc.value) return;
  const src = pendingImageSrc.value ?? pendingPosterSrc.value;
  if (src) attemptDecode(src);
}

// If the pending src changes while we already hold a slot, swap the DOM src.
// Otherwise if visible and not yet decoding, try to acquire a slot.
watch([pendingImageSrc, pendingPosterSrc], ([newImage, newPoster]) => {
  if (decodeSlot) {
    if (newImage) {
      effectiveImageSrc.value = newImage;
      effectivePosterSrc.value = undefined;
    } else if (newPoster) {
      effectivePosterSrc.value = newPoster;
      effectiveImageSrc.value = undefined;
    } else {
      effectiveImageSrc.value = undefined;
      effectivePosterSrc.value = undefined;
    }
  } else if (hasEnteredViewport) {
    const src = newImage ?? newPoster;
    if (src) attemptDecode(src);
  }
});

// The shimmer hides once the thumbnail loads. When the effective src swaps
// (e.g. the item object was replaced by an analysis refresh) the new image
// has not loaded yet — show the shimmer again instead of a grey flash while
// the new bytes decode. Revoke old blob URLs so decoded pixels are released.
watch([effectiveImageSrc, effectivePosterSrc], ([newImage, newPoster], [oldImage, oldPoster]) => {
  if (oldImage?.startsWith('blob:')) {
    try {
      URL.revokeObjectURL(oldImage);
    } catch {}
  }
  if (oldPoster?.startsWith('blob:')) {
    try {
      URL.revokeObjectURL(oldPoster);
    } catch {}
  }
  if (newImage !== oldImage || newPoster !== oldPoster) {
    imgLoaded.value = false;
  }
});

const isVideo = computed(() => {
  if (!props.path?.location) return false;
  return checkIsVideo(props.path.location);
});

// The card itself is the accessible name (the <img> inside is decorative,
// alt=""), so screen readers announce e.g. "Photo — IMG_1234.jpg".
const cardLabel = computed(() => {
  const name = props.path?.location?.split(/[\\/]/).pop() || '';
  return `${t('media_card.alt_photo')} — ${name || (isVideo.value ? 'video' : 'photo')}`;
});

function onCardKeydown(event: KeyboardEvent): void {
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault();
    handleClick();
  }
}

const isViewOnly = computed((): boolean => !!props.path?.view_only);

const computedVideoUrl = computed(() => {
  if (!props.path?.location || !isVideo.value) return '';
  // Evicted items have no local bytes; hover preview would just 404.
  if (isViewOnly.value) return '';
  return videoSrcRef.value ?? '';
});

const videoType = computed(() => {
  const ext = props.path?.location?.split('.').pop()?.toLowerCase();
  if (ext === 'mp4') return 'video/mp4';
  if (ext === 'webm') return 'video/webm';
  if (ext === 'mov') return 'video/mp4';
  if (ext === 'mkv') return 'video/x-matroska';
  if (ext === 'm4v') return 'video/mp4';
  return undefined;
});

const posterFailed = ref(false);

const canHover = typeof window !== 'undefined' && window.matchMedia?.('(hover: hover)').matches;
const prefersReducedMotion =
  typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

let previewTimerId: number | undefined;
const hovering = ref(false);

function startPreview(): void {
  if (!canHover || prefersReducedMotion) return;
  if (previewTimerId !== undefined) window.clearTimeout(previewTimerId);
  previewTimerId = window.setTimeout(() => {
    hovering.value = true;
  }, 300);
}

function stopPreview(): void {
  if (previewTimerId !== undefined) {
    window.clearTimeout(previewTimerId);
    previewTimerId = undefined;
  }
  hovering.value = false;
  // Unmounting alone may leave the decoder holding video buffers (WebKitGTK);
  // dropping the src + load() lets the codec release its frames immediately.
  const video = containerRef.value?.querySelector('video');
  if (video) {
    video.removeAttribute('src');
    video.load();
  }
}

onMounted(() => {
  mark('mounted');
  if (typeof IntersectionObserver === 'undefined') {
    isVisible.value = true;
    // Decode immediately when no IntersectionObserver is available.
    const src = pendingImageSrc.value ?? pendingPosterSrc.value;
    if (src) attemptDecode(src);
    return;
  }
  observer = new IntersectionObserver(
    (entries) => {
      const entry = entries[0];
      if (!entry) return;
      isVisible.value = entry.isIntersecting;
      if (entry.isIntersecting) {
        hasEnteredViewport = true;
        onViewportEnter();
      } else {
        // Card left viewport: release the decode slot so other cards can use
        // it, but keep the image visible so it doesn't go grey when scrolling
        // back. The decoded image stays in the DOM; we just free the slot.
        releaseSlot();
      }
    },
    { threshold: 0, rootMargin: '1500px' },
  );
  if (containerRef.value) observer.observe(containerRef.value);
});

onUnmounted(() => {
  unmounted = true;
  mark('unmounted');
  measure('card-lifetime', 'mounted', 'unmounted');
  stopPreview();
  observer?.disconnect();
  observer = null;
  releaseSlot();
  // Revoke any blob URLs this card held so the raw image bytes are released.
  // Critical on mobile: otherwise every scrolled-through thumbnail leaks its
  // decoded pixels until the tab is killed.
  if (effectiveImageSrc.value?.startsWith('blob:')) {
    URL.revokeObjectURL(effectiveImageSrc.value);
    effectiveImageSrc.value = undefined;
  }
  if (effectivePosterSrc.value?.startsWith('blob:')) {
    URL.revokeObjectURL(effectivePosterSrc.value);
    effectivePosterSrc.value = undefined;
  }
  if (openTimer !== undefined) window.clearTimeout(openTimer);
  if (popTimer !== undefined) window.clearTimeout(popTimer);
});

// Hover-preview takes precedence over the poster; without hover support
// (touch devices) or with reduced motion the poster stays put.
// Hover previews stream the original file. In the desktop webview an H.264 MP4
// cannot decode, and requesting it would start a pointless transcode just for
// a tooltip-sized preview, so keep the poster there.
const canHoverPreview = computed(() => !isTauri || canPlayVideoFile(props.path?.location));
const showHoverPreview = computed(
  () => isVideo.value && hovering.value && !!computedVideoUrl.value && canHoverPreview.value,
);

const imageSrc = computed(() => {
  if (!props.path?.location || isVideo.value) return undefined;
  // Evicted items: stream the thumbnail from the peer, fall back to the
  // inline copy that arrived with the manifest.
  if (isViewOnly.value) {
    return thumbRef.value || remoteThumbUrl(props.path.id) || props.path.encoded || undefined;
  }
  return thumbRef.value || props.path.encoded || undefined;
});

// Prefer a generated poster (320px thumb from ffmpeg) over mounting a video
// element per card, which forces the browser to download media bytes.
const posterSrc = computed(() => {
  if (posterFailed.value || !isVideo.value || !props.path?.location) return undefined;
  if (isViewOnly.value) return remoteThumbUrl(props.path.id);
  return thumbRef.value || undefined;
});

// Keep pending refs in sync with the computed sources. Effective refs are
// only assigned from pending when the card is visible and a decode slot is
// free. `immediate` is essential: some callers (e.g. trash) include inline
// `encoded` data URLs, so `imageSrc` is already set on mount and a non-immediate
// watcher would never fire — leaving `pendingImageSrc` empty and the card
// without an <img> element at all.
watch(
  [imageSrc, posterSrc],
  ([newImage, newPoster]) => {
    pendingImageSrc.value = newImage;
    pendingPosterSrc.value = newPoster ?? undefined;
    if (!hasEnteredViewport) return;
    if (decodeSlot) {
      if (newImage) {
        effectiveImageSrc.value = newImage;
        effectivePosterSrc.value = undefined;
      } else if (newPoster) {
        effectivePosterSrc.value = newPoster;
        effectiveImageSrc.value = undefined;
      } else {
        effectiveImageSrc.value = undefined;
        effectivePosterSrc.value = undefined;
      }
    } else {
      const src = newImage ?? newPoster;
      if (src) attemptDecode(src);
    }
  },
  { immediate: true },
);

const notSynced = computed((): boolean => !!props.path?.sync_needed && !props.path?.received);

const NSFW_THRESHOLD = 0.8;

const nsfwScore = computed((): number => {
  if (!props.path?.properties) return 0;
  const v = props.path.properties['nsfw'];
  const score = parseFloat(String(v));
  return Number.isFinite(score) ? score : 0;
});

const aestheticsDisplay = computed((): string | null => {
  const score = props.path?.aesthetics_score;
  if (score == null || !Number.isFinite(score)) return null;
  return score.toFixed(1);
});

const depthScore = computed((): string | null => {
  if (!props.path?.properties) return null;
  const v = props.path.properties['depth'];
  return v || null;
});

const audioTag = computed((): string | null => {
  if (!props.path?.properties) return null;
  const v = props.path.properties['audio_tag'];
  return v || null;
});

const isAnalyzed = computed((): boolean => {
  if (!props.path) return false;
  return (
    (props.path.objects && Object.keys(props.path.objects).length > 0) ||
    props.path.aesthetics_score != null ||
    !!props.path.caption ||
    props.path.indexed >= 2
  );
});

// Double-tap to favorite: the first tap waits TAP_DELAY before opening the
// viewer so a second tap can cancel it and toggle favorite instead.
const TAP_DELAY = 260;
let lastTap = 0;
let openTimer: number | undefined;
let popTimer: number | undefined;

const isFavorite = computed((): boolean => !!props.path?.favorite);
const heartPop = ref(false);

function triggerHeartPop(): void {
  heartPop.value = false;
  // Force a style flush so the animation restarts on consecutive likes.
  void containerRef.value?.offsetWidth;
  heartPop.value = true;
  if (popTimer !== undefined) window.clearTimeout(popTimer);
  popTimer = window.setTimeout(() => {
    heartPop.value = false;
    popTimer = undefined;
  }, 450);
}

function handleClick(): void {
  if (props.selectionMode) {
    emit('select', props.path.id);
    return;
  }
  const now = Date.now();
  if (now - lastTap < TAP_DELAY) {
    lastTap = 0;
    if (openTimer !== undefined) {
      window.clearTimeout(openTimer);
      openTimer = undefined;
    }
    emit('toggle-favorite', props.path.id);
    triggerHeartPop();
    return;
  }
  lastTap = now;
  openTimer = window.setTimeout(() => {
    openTimer = undefined;
    emit('click');
  }, TAP_DELAY);
}

function onVideoError(event: Event): void {
  const target = event.target as HTMLMediaElement | null;
  const code = target?.error?.code ?? null;
  const detail = target?.error?.message ?? '';
  console.error(
    `[MediaCard] Failed to load video (code=${code}${detail ? `, ${detail}` : ''}): ` +
      `${target?.currentSrc || target?.src || ''} — ${props.path?.location ?? ''}`,
  );
}

onUnmounted(() => {
  observer?.disconnect();
  if (openTimer !== undefined) window.clearTimeout(openTimer);
  if (popTimer !== undefined) window.clearTimeout(popTimer);
});
</script>

<style scoped>
.media-card-container {
  width: 100%;
  position: relative;
  cursor: pointer;
  transition: transform 0.4s cubic-bezier(0.16, 1, 0.3, 1);
  will-change: transform;
  contain-intrinsic-size: 100px 100px;
}

.media-card-container:focus-visible {
  outline: 2px solid rgb(var(--v-theme-primary));
  outline-offset: 2px;
}

.media-card-wrapper {
  width: 100%;
  aspect-ratio: 1;
  overflow: hidden;
  border-radius: 0;
  position: relative;
  background-color: rgb(var(--v-theme-surface-light));
  border: 1px solid rgba(var(--v-theme-on-surface), 0.12);
}

.viewport-placeholder {
  background-color: rgb(var(--v-theme-surface-light));
}

.img-placeholder {
  background-color: rgb(var(--v-theme-surface-light));
}

.media-card-img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  transition: transform 0.6s cubic-bezier(0.16, 1, 0.3, 1);
}

/* Static skeleton shown until the thumbnail has loaded so the card keeps a
   stable, pleasant sized square instead of a shrinking/flashing placeholder.
   Deliberately NOT animated: WebKitGTK cannot composite a moving gradient and
   repaints the whole card every frame, which pegs a core and freezes the UI
   while the grid is populated. */
.media-card-shimmer {
  position: absolute;
  inset: 0;
  background: linear-gradient(
    100deg,
    transparent 30%,
    rgba(var(--v-theme-primary), 0.06) 50%,
    transparent 70%
  );
  transition: opacity 0.3s ease;
}

.media-card-shimmer.is-hidden {
  opacity: 0;
}

.scrim-overlay {
  position: absolute;
  inset: 0;
  background: linear-gradient(
    to bottom,
    rgba(0, 0, 0, 0.2) 0%,
    transparent 30%,
    transparent 70%,
    rgba(0, 0, 0, 0.3) 100%
  );
  opacity: 0;
  transition: opacity 0.3s ease;
  z-index: 1;
}

.media-card-container:hover .scrim-overlay {
  opacity: 0;
}

.media-card-container:hover .media-card-img {
  transform: scale(1);
}

.media-card-container:active {
  transform: scale(0.96);
}

.selection-active .media-card-wrapper {
  transform: scale(0.92);
}

.is-selected .media-card-wrapper {
  border: 4px solid rgb(var(--v-theme-primary));
  transform: scale(0.92);
}

.selection-indicator {
  position: absolute;
  top: 12px;
  left: 12px;
  z-index: 10;
}

.check-circle {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 2px solid white;
  background: rgba(0, 0, 0, 0.2);
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.2s ease;
}

.check-circle.checked {
  background: rgb(var(--v-theme-primary));
  border-color: rgb(var(--v-theme-primary));
}

.video-indicator {
  position: absolute;
  bottom: 12px;
  right: 12px;
  width: 32px;
  height: 32px;
  background: rgba(0, 0, 0, 0.5);
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 5;
}

.nsfw-badge {
  position: absolute;
  bottom: 12px;
  left: 12px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  font-size: 10px;
  font-weight: 700;
  color: white;
  background: color-mix(in srgb, rgb(var(--v-theme-error)) 90%, transparent);
  border-radius: 9999px;
  padding: 3px 8px;
  z-index: 5;
}

.nsfw-badge:hover {
  background: rgb(var(--v-theme-error));
}

.aesthetics-badge {
  position: absolute;
  bottom: 12px;
  right: 12px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  font-size: 10px;
  font-weight: 700;
  color: white;
  background: rgba(0, 0, 0, 0.55);
  border-radius: 9999px;
  padding: 3px 8px;
  z-index: 5;
}

.depth-badge,
.audio-badge {
  position: absolute;
  bottom: 12px;
  right: 52px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  font-size: 10px;
  font-weight: 700;
  color: white;
  background: rgba(0, 0, 0, 0.55);
  border-radius: 9999px;
  padding: 3px 8px;
  z-index: 5;
}

.audio-badge {
  right: 92px;
}

.action-btn {
  position: absolute;
  top: 12px;
  right: 12px;
  width: 32px;
  height: 32px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.2);
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  cursor: pointer;
  opacity: 0;
  transform: translateY(-4px);
  transition: all 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  z-index: 5;
}

.media-card-container:hover .action-btn {
  opacity: 1;
  transform: translateY(0);
}

.not-synced-badge {
  position: absolute;
  top: 12px;
  left: 12px;
  right: auto;
  width: 28px;
  height: 28px;
  background: color-mix(in srgb, rgb(var(--v-theme-warning)) 90%, transparent);
  opacity: 1;
  transform: none;
  z-index: 6;
}

.not-synced-badge:hover {
  background: rgb(var(--v-theme-warning));
}

.view-only-badge {
  position: absolute;
  top: 12px;
  left: 12px;
  right: auto;
  width: 28px;
  height: 28px;
  background: color-mix(in srgb, rgb(var(--v-theme-info)) 90%, transparent);
  opacity: 1;
  transform: none;
  z-index: 6;
}

.view-only-badge:hover {
  background: rgb(var(--v-theme-info));
}

.ai-badge {
  position: absolute;
  top: 12px;
  right: 12px;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.5);
  opacity: 1;
  transform: none;
  z-index: 6;
}

.ai-badge:hover {
  background: rgba(0, 0, 0, 0.7);
}

.favorite-heart {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  opacity: 0.55;
  pointer-events: none;
  z-index: 4;
  filter: drop-shadow(0 2px 6px rgba(0, 0, 0, 0.5));
}

.favorite-heart.pop :deep(.v-icon) {
  animation: heart-pop 0.45s cubic-bezier(0.16, 1, 0.3, 1);
}

@keyframes heart-pop {
  0% {
    transform: scale(0.6);
    opacity: 0.9;
  }
  55% {
    transform: scale(1.15);
    opacity: 1;
  }
  100% {
    transform: scale(1);
    opacity: 0.55;
  }
}
</style>
