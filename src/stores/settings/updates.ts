/**
 * Update-check section of the settings store: the Tauri updater state
 * (idle / checking / available / uptodate / downloading / error) and the
 * derived button labels. Updates are only supported on desktop Windows and
 * macOS — see `updateSupported`.
 *
 * Extracted from `src/stores/settings.ts`; `useSettingsStore` composes it
 * and keeps the exact same public API.
 */
import { computed, ref, type Ref } from 'vue';
import { check, type Update } from '@tauri-apps/plugin-updater';
import type { UpdateStatus } from '@/types/settings';

export function createUpdatesSection(currentPlatform: Ref<string>) {
  const updateStatus = ref<UpdateStatus>('idle');
  const updateInfo = ref<Update | null>(null);

  async function checkUpdate(): Promise<void> {
    if (!updateSupported.value) return;
    updateStatus.value = 'checking';
    try {
      const update = await check();
      if (update) {
        updateInfo.value = update;
        updateStatus.value = 'available';
      } else {
        updateStatus.value = 'uptodate';
      }
    } catch {
      updateStatus.value = 'error';
    }
  }

  async function downloadUpdate(): Promise<void> {
    if (!updateSupported.value) return;
    if (!updateInfo.value) return;
    updateStatus.value = 'downloading';
    try {
      await updateInfo.value.downloadAndInstall();
      updateStatus.value = 'uptodate';
    } catch {
      updateStatus.value = 'error';
    }
  }

  const updateSupported = computed(() => {
    return currentPlatform.value === 'windows' || currentPlatform.value === 'macos';
  });

  const updateStatusText = computed(() => {
    switch (updateStatus.value) {
      case 'checking':
        return 'Checking...';
      case 'available':
        return updateInfo.value?.version
          ? `Version ${updateInfo.value.version} available`
          : 'Update available';
      case 'uptodate':
        return 'Up to date';
      case 'downloading':
        return 'Downloading...';
      case 'error':
        return 'Update failed';
      default:
        return '';
    }
  });

  const updateBtnText = computed(() => {
    if (updateStatus.value === 'available') return 'Download update';
    return 'Check for updates';
  });

  const updateBtnIcon = computed(() => {
    if (updateStatus.value === 'available') return 'mdi-download';
    return 'mdi-update';
  });

  return {
    updateStatus,
    updateInfo,
    updateSupported,
    updateStatusText,
    updateBtnText,
    updateBtnIcon,
    checkUpdate,
    downloadUpdate,
  };
}
