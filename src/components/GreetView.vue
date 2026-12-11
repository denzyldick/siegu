<script setup lang="ts">
import { ref, onMounted } from 'vue';
import logo from '../assets/logo.png';
import { useSettingsStore } from '@/stores/settings';
import { APP_PRO_URL } from '@/services/appConfig';

const emit = defineEmits<{
  'setup-local': [];
  'setup-sync': [];
}>();

const settingsStore = useSettingsStore();

onMounted(() => {
  // isPro reads the config tier, which the settings store only loads when
  // Settings is opened. Load it here too so a Pro user who never visited
  // Settings this session doesn't get upsold their own feature (same reason
  // as in ConnectView). Failures leave isPro false (upsell shows).
  void settingsStore.loadProConfig();
});

const logoUrl = ref(logo);
</script>

<template>
  <v-container class="fill-height pb-16" fluid>
    <v-row justify="center" align="center">
      <v-col cols="12" sm="10" md="8" lg="6" class="text-center">
        <div class="onboarding-card animate-fade-in">
          <v-avatar size="120" color="transparent" class="mb-8 elevation-0">
            <v-img :src="logoUrl" class="greet-logo"></v-img>
          </v-avatar>

          <h1 class="text-h2 font-weight-black mb-4 tracking-tighter text-high-emphasis">Siegu</h1>
          <p class="text-subtitle-1 text-medium-emphasis mb-10 max-w-500 mx-auto">
            {{ $t('onboarding.greet_desc') }}
          </p>

          <div class="d-flex flex-column ga-4">
            <v-card
              variant="flat"
              color="primary"
              class="py-4 px-6 greet-option"
              style="color: rgb(var(--v-theme-on-primary))"
              role="button"
              tabindex="0"
              @click="emit('setup-local')"
              @keydown.enter="emit('setup-local')"
              @keydown.space.prevent="emit('setup-local')"
            >
              <div class="d-flex align-center">
                <v-avatar color="rgba(var(--v-theme-on-primary), 0.15)" size="32" class="mr-4">
                  <v-icon>mdi-folder-plus</v-icon>
                </v-avatar>
                <div class="text-left">
                  <div class="font-weight-bold">{{ $t('onboarding.setup_local') }}</div>
                  <div class="text-caption">
                    {{ $t('onboarding.setup_local_desc') }}
                  </div>
                </div>
              </div>
            </v-card>

            <v-card
              variant="flat"
              color="primary"
              class="py-4 px-6 greet-option"
              style="color: rgb(var(--v-theme-on-primary))"
              role="button"
              tabindex="0"
              @click="emit('setup-sync')"
              @keydown.enter="emit('setup-sync')"
              @keydown.space.prevent="emit('setup-sync')"
            >
              <div class="d-flex align-center">
                <v-avatar color="rgba(var(--v-theme-on-primary), 0.15)" size="32" class="mr-4">
                  <v-icon>mdi-sync</v-icon>
                </v-avatar>
                <div class="text-left">
                  <div class="font-weight-bold">{{ $t('onboarding.join_library') }}</div>
                  <div class="text-caption">
                    {{ $t('onboarding.join_library_desc') }}
                  </div>
                </div>
              </div>
            </v-card>

            <!-- First run: set the expectation that sync is free on Wi-Fi
                 and Pro is what takes it everywhere, before they need it. -->
            <div
              v-if="!settingsStore.hasProAccess"
              class="text-caption text-medium-emphasis text-center px-4"
              data-test="greet-sync-upsell"
            >
              {{ $t('onboarding.sync_pro_note') }}
              <a
                :href="APP_PRO_URL"
                target="_blank"
                rel="noopener"
                class="font-weight-bold text-primary"
                >{{ $t('pro.cta') }}</a
              >
            </div>
          </div>

          <div class="text-caption text-disabled px-10 mt-10">
            {{ $t('onboarding.ai_disclaimer') }}
          </div>
        </div>
      </v-col>
    </v-row>
  </v-container>
</template>

<style scoped>
.onboarding-card {
  padding: 40px 20px;
}

/* The logo is black-on-transparent: without this it is invisible in dark
 * mode. The dock inverts the same logo the same way. */
[data-theme='dark'] .greet-logo {
  filter: invert(1);
}

.greet-option:focus-visible {
  outline: 2px solid rgb(var(--v-theme-primary));
  outline-offset: 2px;
}

.animate-fade-in {
  animation: fadeIn 0.8s ease-out;
}

@keyframes fadeIn {
  from {
    opacity: 0;
    transform: translateY(20px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>
