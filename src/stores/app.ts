import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  isInitialized,
  getOs,
  listDirectories,
  getLastScanTime,
  scanFiles,
} from '@/services/tauri';
import { listenEvent } from '@/services/events';
import { useScanStore } from '@/stores/scan';

export const useAppStore = defineStore('app', () => {
  const initialized = ref(false);
  const isNewInstall = ref(false);
  const onboardingStep = ref(0);
  const showTour = ref(false);
  const settingsShowTour = ref(false);
  const os = ref('');
  const directories = ref<string[]>([]);
  const lastScanTime = ref<string>('Never');
  const lastScanTimestamp = ref(0);

  async function checkInitialized(): Promise<void> {
    try {
      const result = await isInitialized();
      initialized.value = true;
      isNewInstall.value = !result;
    } catch (error) {
      // A storage failure is NOT a fresh install. Rethrow so App.vue shows
      // its boot-error screen with retry instead of silently restarting
      // onboarding over an existing library.
      console.error('[AppStore] Failed to check initialization:', error);
      throw error;
    }
  }

  async function detectOs(): Promise<void> {
    try {
      os.value = await getOs();
    } catch (error) {
      console.error('[AppStore] Failed to detect OS:', error);
    }
  }

  async function loadDirectories(): Promise<void> {
    try {
      directories.value = await listDirectories();
    } catch (error) {
      console.error('[AppStore] Failed to load directories:', error);
      directories.value = [];
    }
  }

  async function loadLastScanTime(): Promise<void> {
    try {
      const time = await getLastScanTime();
      lastScanTime.value = time;
      if (time !== 'Never') {
        lastScanTimestamp.value = parseInt(time, 10) || 0;
      }
    } catch (error) {
      console.error('[AppStore] Failed to load scan time:', error);
    }
  }

  async function startScan(): Promise<void> {
    const scanStore = useScanStore();
    scanStore.beginScan();
    // Folders may have been added during onboarding after the boot load.
    await loadDirectories();
    try {
      await scanFiles();
    } catch (error) {
      console.error('[AppStore] Failed to start scan:', error);
      scanStore.failScan(error instanceof Error ? error.message : 'The scan could not be started.');
    }
  }

  function completeOnboarding(): void {
    isNewInstall.value = false;
    onboardingStep.value = 0;
  }

  function startTour(): void {
    settingsShowTour.value = false;
    showTour.value = true;
  }

  function dismissTour(): void {
    showTour.value = false;
  }

  function startSettingsTour(): void {
    showTour.value = false;
    settingsShowTour.value = true;
  }

  function dismissSettingsTour(): void {
    settingsShowTour.value = false;
  }

  void listenEvent('scan-progress', () => {
    loadLastScanTime();
  });

  return {
    initialized,
    isNewInstall,
    onboardingStep,
    showTour,
    settingsShowTour,
    os,
    directories,
    lastScanTime,
    lastScanTimestamp,
    checkInitialized,
    detectOs,
    loadDirectories,
    loadLastScanTime,
    startScan,
    completeOnboarding,
    startTour,
    dismissTour,
    startSettingsTour,
    dismissSettingsTour,
  };
});
