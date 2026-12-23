import { platform } from '@tauri-apps/plugin-os';
import { invoke } from '@/services/invoke';

export type PermissionGroup =
  'media' | 'allFiles' | 'notifications' | 'mediaLocation' | 'camera' | 'nearbyWifi';

export interface PermissionStatus {
  media: boolean;
  allFiles: boolean;
  notifications: boolean;
  mediaLocation: boolean;
  camera: boolean;
  nearbyWifi: boolean;
  sdk: number;
}

/** Groups Siegu cannot build a library without on Android. */
export const ESSENTIAL_PERMISSIONS: PermissionGroup[] = ['media', 'allFiles'];

export const PERMISSION_GROUPS: PermissionGroup[] = [
  'media',
  'allFiles',
  'notifications',
  'mediaLocation',
  'camera',
  'nearbyWifi',
];

const ALL_GRANTED: PermissionStatus = {
  media: true,
  allFiles: true,
  notifications: true,
  mediaLocation: true,
  camera: true,
  nearbyWifi: true,
  sdk: 0,
};

export function isAndroid(): boolean {
  try {
    return platform() === 'android';
  } catch {
    return false;
  }
}

/**
 * Current grant state. Desktop/web have no runtime permission prompts for
 * Siegu (folder choice is the consent), so everything reports granted and
 * the onboarding permission step is skipped there.
 */
export async function checkPermissions(): Promise<PermissionStatus> {
  if (!isAndroid()) return { ...ALL_GRANTED };
  return invoke<PermissionStatus>('plugin:permission|check_permissions');
}

/** Fire the native prompt for one group. Only call from an explicit tap. */
export async function requestPermission(group: PermissionGroup): Promise<PermissionStatus> {
  if (!isAndroid()) return { ...ALL_GRANTED };
  return invoke<PermissionStatus>('plugin:permission|request_permission', { group });
}

/** Open system Settings (app details, or the all-files toggle). */
export async function openPermissionSettings(group: PermissionGroup): Promise<PermissionStatus> {
  if (!isAndroid()) return { ...ALL_GRANTED };
  return invoke<PermissionStatus>('plugin:permission|open_settings', { group });
}
