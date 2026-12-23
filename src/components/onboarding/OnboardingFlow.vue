<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useAppStore } from '@/stores/app';
import { useModelsStore } from '@/stores/models';
import { useUiStore } from '@/stores/ui';
import { markOnboardingComplete, addDirectory } from '@/services/tauri';
import SettingsView from '@/components/SettingsView.vue';
import ConnectView from '@/components/ConnectView.vue';
import GreetView from '@/components/GreetView.vue';
import FolderPicker from '@/components/FolderPicker.vue';
import PermissionsStep from '@/components/onboarding/PermissionsStep.vue';
import { isAndroid } from '@/services/permissions';
import { useGlobalSnackbar } from '@/composables/useGlobalSnackbar';

const snackbar = useGlobalSnackbar();

const { t } = useI18n();
const appStore = useAppStore();
const modelsStore = useModelsStore();
const uiStore = useUiStore();

const step = ref<'greet' | 'permissions' | 'folders' | 'models' | 'sync' | 'finalize'>('greet');
const afterPermissions = ref<'folders' | 'sync'>('folders');
const syncPath = ref('');
const showSyncPicker = ref(false);
const showOwnFolderPicker = ref(false);
const ownFolder = ref('');
const choosingOwnFolder = ref(false);
const connectionMode = ref<'host' | 'join'>('host');
const showConnectUI = ref(false);
const deviceConnected = ref(false);

async function goToStep(next: typeof step.value): Promise<void> {
  if (next === 'models') {
    await modelsStore.loadModels();
  }
  step.value = next;
}

function handleGreetLocal(): void {
  // Android runtime permissions are explained and requested in onboarding,
  // never on launch. Desktop folder choice is the consent, so skip there.
  if (isAndroid()) {
    afterPermissions.value = 'folders';
    step.value = 'permissions';
  } else {
    goToStep('folders');
  }
}

function handleGreetSync(): void {
  connectionMode.value = 'join';
  showConnectUI.value = true;
  if (isAndroid()) {
    afterPermissions.value = 'sync';
    step.value = 'permissions';
  } else {
    goToStep('sync');
  }
}

function handlePermissionsDone(): void {
  goToStep(afterPermissions.value);
}

async function handleSetSyncPath(path: string): Promise<void> {
  syncPath.value = path;
}

async function handlePickOwnFolder(path: string): Promise<void> {
  ownFolder.value = path;
  choosingOwnFolder.value = true;
  try {
    await addDirectory(path);
  } catch (error) {
    console.error('[Onboarding] addDirectory failed:', error);
    snackbar.show(error instanceof Error ? error.message : String(error), 'error');
    choosingOwnFolder.value = false;
    return;
  } finally {
    choosingOwnFolder.value = false;
  }
  await finishSetupAndScan(false);
}

async function finishSetupAndScan(showTour = true): Promise<void> {
  try {
    await markOnboardingComplete();
  } catch (error) {
    // Setup state could not be saved: say so instead of finishing into a
    // library that will look like a fresh install on next launch.
    console.error('[Onboarding] markOnboardingComplete failed:', error);
    snackbar.show(error instanceof Error ? error.message : String(error), 'error');
  }
  appStore.completeOnboarding();
  uiStore.setPage('home');
  if (showTour) {
    setTimeout(() => appStore.startTour(), 1500);
  }
  setTimeout(() => appStore.startScan(), 500);
}
</script>

<template>
  <GreetView
    v-if="step === 'greet'"
    @setup-local="handleGreetLocal"
    @setup-sync="handleGreetSync"
  />

  <PermissionsStep v-else-if="step === 'permissions'" @done="handlePermissionsDone" />

  <v-container v-else-if="step === 'folders'" class="fill-height" fluid>
    <v-row justify="center">
      <v-col cols="12" sm="10" md="8" lg="6">
        <v-card variant="flat" rounded="xl" class="pa-8 border onboarding-card">
          <div class="text-center mb-8">
            <v-avatar color="rgb(var(--v-theme-surface-light))" size="48" class="mx-auto mb-4">
              <v-icon color="rgb(var(--v-theme-on-surface))">mdi-folder-plus</v-icon>
            </v-avatar>
            <h2 class="text-h4 font-weight-bold text-high-emphasis">
              {{ t('onboarding.add_media_title') }}
            </h2>
            <p class="text-medium-emphasis">{{ t('onboarding.add_media_desc') }}</p>
          </div>
          <SettingsView :embedded="true" hide-ai-section />
          <v-btn
            block
            color="primary"
            height="56"
            class="mt-8 siegu-btn"
            @click="goToStep('models')"
          >
            {{ t('onboarding.continue_ai') }}
          </v-btn>
        </v-card>
      </v-col>
    </v-row>
  </v-container>

  <v-container v-else-if="step === 'models'" class="fill-height" fluid>
    <v-row justify="center">
      <v-col cols="12" sm="10" md="8" lg="6">
        <v-card variant="flat" rounded="xl" class="pa-8 border onboarding-card">
          <div class="text-center mb-8">
            <v-avatar color="on-surface" size="48" class="mx-auto mb-4">
              <v-icon color="surface">mdi-auto-fix</v-icon>
            </v-avatar>
            <h2 class="text-h4 font-weight-bold text-high-emphasis">
              {{ t('onboarding.ai_title') }}
            </h2>
            <p class="text-medium-emphasis">{{ t('onboarding.ai_desc') }}</p>
          </div>
          <SettingsView :embedded="true" hide-folder-section />
          <v-btn
            block
            color="primary"
            height="56"
            class="mt-8 siegu-btn"
            :loading="modelsStore.downloading"
            @click="goToStep('sync')"
          >
            {{ t('onboarding.continue') }}
          </v-btn>
          <div class="text-caption text-medium-emphasis text-center mt-2">
            {{ t('onboarding.ai_optional') }}
          </div>
        </v-card>
      </v-col>
    </v-row>
  </v-container>

  <v-container v-else-if="step === 'sync'" class="fill-height" fluid>
    <v-row justify="center">
      <v-col cols="12" sm="10" md="8" lg="6">
        <v-card variant="flat" rounded="xl" class="pa-8 border onboarding-card">
          <div class="text-center mb-8">
            <v-avatar color="rgb(var(--v-theme-surface-light))" size="48" class="mx-auto mb-4">
              <v-icon color="rgb(var(--v-theme-on-surface))">mdi-cellphone-link</v-icon>
            </v-avatar>
            <h2 class="text-h4 font-weight-bold text-high-emphasis">
              {{ t('onboarding.sync_title') }}
            </h2>
            <p class="text-medium-emphasis">{{ t('onboarding.sync_desc') }}</p>
          </div>

          <v-expand-transition>
            <div v-if="connectionMode === 'join' && !deviceConnected" class="mb-8">
              <v-card
                variant="flat"
                color="surface"
                class="border pa-4 rounded-xl d-flex align-center"
              >
                <v-icon color="rgba(var(--v-theme-on-surface), 0.7)" class="mr-3"
                  >mdi-folder-sync</v-icon
                >
                <div class="flex-grow-1 overflow-hidden">
                  <div class="text-caption text-medium-emphasis">
                    {{ t('onboarding.sync_storage') }}
                  </div>
                  <div class="text-body-2 font-weight-bold text-high-emphasis text-truncate">
                    {{ syncPath || t('onboarding.auto_select') }}
                  </div>
                </div>
                <v-btn
                  variant="flat"
                  size="small"
                  color="primary"
                  class="ml-4"
                  @click="showSyncPicker = true"
                >
                  {{ t('onboarding.change') }}
                </v-btn>
              </v-card>
            </div>
          </v-expand-transition>

          <FolderPicker v-model="showSyncPicker" @select="handleSetSyncPath" />

          <div class="d-flex justify-center mb-8">
            <ConnectView
              :embedded="true"
              :initial-mode="connectionMode"
              :hide-mode-toggle="true"
              @connected="deviceConnected = true"
              @mode-change="connectionMode = $event"
            />
          </div>

          <v-fade-transition>
            <div v-if="deviceConnected" class="mb-6">
              <div
                style="
                  background: rgba(var(--v-theme-success), 0.12);
                  border: 1px solid rgba(var(--v-theme-success), 0.3);
                "
                class="pa-4 rounded-xl mb-4 text-center d-flex align-center justify-center"
              >
                <v-icon color="success" class="mr-2">mdi-check-circle</v-icon>
                <span class="font-weight-bold" style="color: rgb(var(--v-theme-success))">{{
                  t('onboarding.device_linked')
                }}</span>
              </div>
            </div>
          </v-fade-transition>

          <v-fade-transition>
            <div v-if="deviceConnected && connectionMode === 'join'" class="mb-6">
              <v-card variant="flat" color="surface" class="border pa-4 rounded-xl">
                <div class="text-caption font-weight-bold text-high-emphasis mb-1">
                  {{ t('onboarding.your_library_title') }}
                </div>
                <div class="text-caption text-medium-emphasis mb-4">
                  {{ t('onboarding.your_library_desc') }}
                </div>
                <div class="d-flex flex-column ga-2">
                  <v-btn
                    block
                    color="primary"
                    height="48"
                    class=""
                    :loading="choosingOwnFolder"
                    @click="showOwnFolderPicker = true"
                  >
                    <v-icon start class="mr-2">mdi-folder-open</v-icon>
                    {{ ownFolder || t('onboarding.choose_folder') }}
                  </v-btn>
                  <v-btn
                    block
                    color="primary"
                    variant="tonal"
                    height="48"
                    class=""
                    @click="finishSetupAndScan(false)"
                  >
                    {{ t('onboarding.skip') }}
                  </v-btn>
                </div>
              </v-card>
            </div>
          </v-fade-transition>

          <FolderPicker v-model="showOwnFolderPicker" @select="handlePickOwnFolder" />

          <div class="d-flex flex-column ga-3">
            <v-btn
              v-if="!showConnectUI && !deviceConnected"
              block
              color="primary"
              height="56"
              class="siegu-btn"
              @click="showConnectUI = true"
            >
              <v-icon start class="mr-2">mdi-link-variant</v-icon>
              {{ t('onboarding.link_device') }}
            </v-btn>
            <v-btn
              v-if="!showConnectUI && !deviceConnected"
              block
              color="primary"
              height="56"
              class=""
              @click="goToStep('finalize')"
            >
              {{ t('onboarding.skip') }}
            </v-btn>
            <v-btn
              v-if="deviceConnected && connectionMode === 'host'"
              block
              color="primary"
              height="56"
              class="siegu-btn"
              @click="finishSetupAndScan"
            >
              <v-icon start class="mr-2">mdi-sync</v-icon>
              {{ t('onboarding.start_syncing') }}
            </v-btn>
            <v-btn
              v-if="showConnectUI && !deviceConnected"
              block
              color="primary"
              height="56"
              class=""
              @click="goToStep('finalize')"
            >
              {{ t('onboarding.skip') }}
            </v-btn>
          </div>
        </v-card>
      </v-col>
    </v-row>
  </v-container>

  <v-container v-else-if="step === 'finalize'" class="fill-height" fluid>
    <v-row justify="center">
      <v-col cols="12" sm="10" md="8" lg="6">
        <v-card variant="flat" rounded="xl" class="pa-8 border text-center onboarding-card">
          <div class="success-check-animation mb-8">
            <v-icon size="80" color="success">mdi-check-decagram</v-icon>
          </div>
          <h2 class="text-h3 font-weight-black text-high-emphasis mb-4">
            {{ t('onboarding.ready_title') }}
          </h2>
          <p class="text-body-1 text-medium-emphasis mb-10">{{ t('onboarding.ready_desc') }}</p>
          <v-btn
            block
            color="primary"
            height="64"
            class="mb-4 siegu-btn"
            @click="finishSetupAndScan"
          >
            <v-icon start class="mr-2">{{
              deviceConnected ? 'mdi-sync' : 'mdi-magnify-scan'
            }}</v-icon>
            {{ deviceConnected ? t('onboarding.finish_setup') : t('onboarding.start_scan') }}
          </v-btn>
          <div class="text-caption text-disabled">{{ t('onboarding.scan_desc') }}</div>
        </v-card>
      </v-col>
    </v-row>
  </v-container>
</template>

<style scoped>
/* At phone widths the 32px card padding and 34–48px step headings leave
 * almost no room for the content itself. */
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
