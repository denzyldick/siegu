<script setup lang="ts">
import { ref, onErrorCaptured } from 'vue';
import { useI18n } from 'vue-i18n';

const { t } = useI18n();

const error = ref<Error | null>(null);
// Bumps on retry so the slot content remounts from scratch instead of
// re-rendering the same broken state (the old retry only cleared the flag,
// so the same error usually recurred immediately). Prefixed with
// 'content-': the compiler keys the error branch `0`, so a bare numeric
// key collided with it and Vue patched the error branch in place over the
// slot branch instead of replacing it, crashing in patchBlockChildren.
const slotKey = ref(0);

onErrorCaptured((err: unknown) => {
  error.value = err instanceof Error ? err : new Error(String(err));
  // Local diagnostics only: Siegu has no telemetry and never reports errors
  // anywhere. The raw message and stack stay in the console — they are never
  // shown to the user.
  console.error('[ErrorBoundary] Caught error:', error.value);
  return false;
});

function retry(): void {
  error.value = null;
  slotKey.value += 1;
}
</script>

<template>
  <div
    v-if="error"
    class="error-boundary pa-8 d-flex flex-column align-center justify-center text-center"
    role="alert"
  >
    <v-icon size="48" color="rgb(var(--v-theme-error))" class="mb-4"
      >mdi-alert-circle-outline</v-icon
    >
    <h3 class="text-h6 font-weight-bold text-high-emphasis mb-2">
      {{ t('common.something_went_wrong') }}
    </h3>
    <p class="text-body-2 text-medium-emphasis mb-6">
      {{ t('common.error_retry_hint') }}
    </p>
    <v-btn variant="flat" color="primary" class="siegu-btn" @click="retry">{{
      t('common.retry')
    }}</v-btn>
  </div>
  <div v-else :key="'content-' + slotKey">
    <slot />
  </div>
</template>

<style scoped>
.error-boundary {
  min-height: 200px;
}
</style>
