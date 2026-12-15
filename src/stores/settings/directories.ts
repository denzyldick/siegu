/**
 * Library-folders section of the settings store: listing, adding (native
 * folder picker on desktop, in-app picker on Android), removing, and the
 * "remove folder + all its data" confirmation flow.
 *
 * Extracted from `src/stores/settings.ts`; `useSettingsStore` composes it
 * and keeps the exact same public API.
 */
import { reactive, ref, type Ref } from 'vue';
import { open } from '@tauri-apps/plugin-dialog';
import { invoke } from '@/services/invoke';
import type { DirectoryEntry, RemoveFolderDialogState } from '@/types/settings';
import { useGlobalSnackbar } from '@/composables/useGlobalSnackbar';

const snackbar = useGlobalSnackbar();

function showError(e: unknown): void {
  snackbar.show(e instanceof Error ? e.message : String(e), 'error');
}

export function createDirectoriesSection(isAndroid: Ref<boolean>) {
  const directories = ref<DirectoryEntry[]>([]);
  const showFolderPicker = ref(false);
  const removeFolderDialog = reactive<RemoveFolderDialogState>({ show: false, path: '' });

  async function listDirectories(): Promise<void> {
    try {
      const response = await invoke<string>('list_directories');
      const dirs = JSON.parse(response) as string[];
      directories.value = dirs.map((dir) => ({ title: dir.split('/').pop() || dir, value: dir }));
    } catch (e) {
      console.error('[Settings] listDirectories failed:', e);
      directories.value = [];
      showError(e);
    }
  }

  async function selectDirectory(): Promise<void> {
    if (isAndroid.value) {
      showFolderPicker.value = true;
      return;
    }
    try {
      const selection = await open({ multiple: true, directory: true });
      if (Array.isArray(selection)) {
        for (const path of selection) {
          await invoke('add_directory', { path });
        }
      } else if (selection) {
        await invoke('add_directory', { path: selection });
      }
      await listDirectories();
    } catch (e) {
      console.error('[Settings] selectDirectory failed:', e);
      showError(e);
    }
  }

  async function removeDirectory(path: string): Promise<void> {
    try {
      await invoke('remove_directory', { path });
      await listDirectories();
    } catch {
      // silent
    }
  }

  function openRemoveFolderFull(path: string): void {
    removeFolderDialog.path = path;
    removeFolderDialog.show = true;
  }

  async function startConfirmedRemoveFolder(): Promise<void> {
    const path = removeFolderDialog.path;
    removeFolderDialog.show = false;
    try {
      await invoke('abort_indexing');
      await new Promise((r) => setTimeout(r, 300));
      await invoke('remove_directory_full', { path });
      await listDirectories();
    } catch {
      // silent
    }
  }

  function onFolderSelected(path: string): void {
    invoke('add_directory', { path })
      .then(() => listDirectories())
      .catch((e) => {
        console.error('[Settings] add_directory failed:', e);
        showError(e);
      });
  }

  return {
    directories,
    showFolderPicker,
    removeFolderDialog,
    listDirectories,
    selectDirectory,
    removeDirectory,
    openRemoveFolderFull,
    startConfirmedRemoveFolder,
    onFolderSelected,
  };
}
