<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import logo from '@/assets/logo.png';
import {
  checkPermissions,
  openPermissionSettings,
  requestPermission,
  ESSENTIAL_PERMISSIONS,
  PERMISSION_GROUPS,
  type PermissionGroup,
  type PermissionStatus,
} from '@/services/permissions';

const emit = defineEmits<{ done: [] }>();

const { t } = useI18n();

const ICONS: Record<PermissionGroup, string> = {
  media: 'mdi-image-multiple',
  allFiles: 'mdi-folder-open',
  notifications: 'mdi-bell-ring',
  mediaLocation: 'mdi-map-marker',
  camera: 'mdi-qrcode-scan',
  nearbyWifi: 'mdi-wifi',
};

const status = ref<PermissionStatus | null>(null);
const busy = ref<PermissionGroup | null>(null);
const denied = ref<Partial<Record<PermissionGroup, boolean>>>({});
const loadError = ref(false);

const essentialMissing = computed(() =>
  ESSENTIAL_PERMISSIONS.filter((g) => status.value && !status.value[g]),
);
const allEssentialGranted = computed(
  () => status.value !== null && essentialMissing.value.length === 0,
);

async function refresh(): Promise<void> {
  try {
    status.value = await checkPermissions();
    loadError.value = false;
  } catch (error) {
    console.error('[Permissions] check failed:', error);
    loadError.value = true;
  }
}

async function allow(group: PermissionGroup): Promise<void> {
  busy.value = group;
  try {
    status.value = await requestPermission(group);
    denied.value[group] = !status.value[group];
  } catch (error) {
    console.error('[Permissions] request failed:', error);
    denied.value[group] = true;
  } finally {
    busy.value = null;
  }
}

async function openSettings(group: PermissionGroup): Promise<void> {
  try {
    await openPermissionSettings(group);
  } catch (error) {
    console.error('[Permissions] open settings failed:', error);
  }
}

function onVisible(): void {
  if (document.visibilityState === 'visible') void refresh();
}

onMounted(() => {
  void refresh();
  document.addEventListener('visibilitychange', onVisible);
  window.addEventListener('focus', onVisible);
});

onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', onVisible);
  window.removeEventListener('focus', onVisible);
});
</script>

<template>
  <v-container class="fill-height" fluid>
    <v-row justify="center">
      <v-col cols="12" sm="10" md="8" lg="6">
        <v-card variant="flat" rounded="xl" class="pa-8 border onboarding-card">
          <div class="text-center mb-6">
            <v-avatar size="72" color="transparent" class="mx-auto mb-3">
              <v-img :src="logo" class="perm-logo" />
            </v-avatar>
            <h2 class="text-h4 font-weight-bold text-high-emphasis">
              {{ t('onboarding.permissions_title') }}
            </h2>
            <p class="text-medium-emphasis">{{ t('onboarding.permissions_desc') }}</p>
            <p class="text-caption text-medium-emphasis">
              <v-icon size="14" class="mr-1">mdi-lock</v-icon>
              {{ t('onboarding.permissions_privacy') }}
            </p>
          </div>

          <v-alert v-if="loadError" type="warning" variant="tonal" class="mb-4">
            {{ t('onboarding.permissions_load_error') }}
            <v-btn size="small" variant="text" @click="refresh">
              {{ t('onboarding.permissions_recheck') }}
            </v-btn>
          </v-alert>

          <div v-if="!status && !loadError" class="text-center py-8">
            <v-progress-circular indeterminate color="primary" />
          </div>

          <div v-else-if="status" class="d-flex flex-column ga-3">
            <v-card
              v-for="group in PERMISSION_GROUPS"
              :key="group"
              variant="flat"
              class="border pa-4 rounded-xl"
              :data-test="`permission-${group}`"
            >
              <div class="d-flex align-start ga-3">
                <v-avatar color="rgb(var(--v-theme-surface-light))" size="44">
                  <v-icon>{{ ICONS[group] }}</v-icon>
                </v-avatar>
                <div class="flex-grow-1">
                  <div class="d-flex align-center ga-2 flex-wrap">
                    <span class="font-weight-bold">
                      {{ t(`onboarding.permission_${group}_title`) }}
                    </span>
                    <v-chip
                      size="x-small"
                      :color="ESSENTIAL_PERMISSIONS.includes(group) ? 'primary' : undefined"
                      variant="tonal"
                    >
                      {{
                        ESSENTIAL_PERMISSIONS.includes(group)
                          ? t('onboarding.permission_required')
                          : t('onboarding.permission_optional')
                      }}
                    </v-chip>
                    <v-chip v-if="status[group]" size="x-small" color="success" variant="tonal">
                      <v-icon start size="12">mdi-check</v-icon>
                      {{ t('onboarding.permission_granted') }}
                    </v-chip>
                  </div>
                  <p class="text-body-2 text-medium-emphasis mb-1">
                    {{ t(`onboarding.permission_${group}_why`) }}
                  </p>
                  <p v-if="!status[group]" class="text-caption text-medium-emphasis">
                    {{ t(`onboarding.permission_${group}_without`) }}
                  </p>

                  <v-alert
                    v-if="denied[group] && !status[group]"
                    type="error"
                    variant="tonal"
                    density="compact"
                    class="mt-2"
                    :data-test="`permission-${group}-denied`"
                  >
                    {{ t(`onboarding.permission_${group}_denied`) }}
                  </v-alert>

                  <div v-if="!status[group]" class="d-flex ga-2 mt-3 flex-wrap">
                    <v-btn
                      color="primary"
                      size="small"
                      :loading="busy === group"
                      :data-test="`permission-${group}-allow`"
                      @click="allow(group)"
                    >
                      {{
                        group === 'allFiles'
                          ? t('onboarding.permission_open_settings')
                          : t('onboarding.permission_allow')
                      }}
                    </v-btn>
                    <v-btn
                      v-if="denied[group]"
                      variant="tonal"
                      size="small"
                      :data-test="`permission-${group}-settings`"
                      @click="openSettings(group)"
                    >
                      {{ t('onboarding.permission_open_settings') }}
                    </v-btn>
                    <v-btn v-if="group === 'allFiles'" variant="text" size="small" @click="refresh">
                      {{ t('onboarding.permissions_recheck') }}
                    </v-btn>
                  </div>
                </div>
              </div>
            </v-card>
          </div>

          <v-alert
            v-if="status && !allEssentialGranted"
            type="warning"
            variant="tonal"
            class="mt-4"
            data-test="permissions-essential-missing"
          >
            {{ t('onboarding.permissions_essential_missing') }}
          </v-alert>

          <v-btn
            block
            color="primary"
            height="56"
            class="mt-6 siegu-btn"
            :disabled="!allEssentialGranted"
            data-test="permissions-continue"
            @click="emit('done')"
          >
            {{ t('onboarding.continue') }}
          </v-btn>
          <div class="text-caption text-medium-emphasis text-center mt-2">
            {{ t('onboarding.permissions_optional_note') }}
          </div>
        </v-card>
      </v-col>
    </v-row>
  </v-container>
</template>

<style scoped>
.perm-logo {
  filter: drop-shadow(0 2px 8px rgba(0, 0, 0, 0.25));
}

@media (max-width: 600px) {
  .onboarding-card {
    padding: 20px !important;
  }

  .onboarding-card h2 {
    font-size: 26px !important;
    line-height: 1.25;
  }
}
</style>
