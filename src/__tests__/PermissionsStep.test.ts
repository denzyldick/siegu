import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import PermissionsStep from '@/components/onboarding/PermissionsStep.vue';
import type { PermissionStatus } from '@/services/permissions';

const checkPermissions = vi.hoisted(() => vi.fn());
const requestPermission = vi.hoisted(() => vi.fn());
const openPermissionSettings = vi.hoisted(() => vi.fn());

vi.mock('@/services/permissions', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/services/permissions')>();
  return {
    ...actual,
    checkPermissions: (...args: unknown[]) => checkPermissions(...args),
    requestPermission: (...args: unknown[]) => requestPermission(...args),
    openPermissionSettings: (...args: unknown[]) => openPermissionSettings(...args),
  };
});

const NONE: PermissionStatus = {
  media: false,
  allFiles: false,
  notifications: false,
  mediaLocation: false,
  camera: false,
  nearbyWifi: false,
  sdk: 35,
};
const ALL: PermissionStatus = {
  media: true,
  allFiles: true,
  notifications: true,
  mediaLocation: true,
  camera: true,
  nearbyWifi: true,
  sdk: 35,
};

function mountStep() {
  return mount(PermissionsStep, {
    global: {
      renderStubDefaultSlot: true,
      stubs: {
        'v-container': { template: '<div><slot /></div>' },
        'v-row': { template: '<div><slot /></div>' },
        'v-col': { template: '<div><slot /></div>' },
        'v-card': { template: '<div><slot /></div>' },
        'v-avatar': { template: '<div><slot /></div>' },
        'v-img': true,
        'v-icon': { template: '<i><slot /></i>' },
        'v-chip': { template: '<span><slot /></span>' },
        'v-alert': { template: '<div><slot /></div>' },
        'v-progress-circular': true,
        'v-btn': {
          props: ['disabled', 'loading'],
          template: '<button :disabled="disabled"><slot /></button>',
        },
      },
    },
  });
}

describe('PermissionsStep', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('explains every permission and blocks Continue until essentials are granted', async () => {
    checkPermissions.mockResolvedValue({ ...NONE });
    const wrapper = mountStep();
    await flushPromises();

    for (const group of [
      'media',
      'allFiles',
      'notifications',
      'mediaLocation',
      'camera',
      'nearbyWifi',
    ]) {
      expect(wrapper.find(`[data-test="permission-${group}"]`).exists()).toBe(true);
      expect(wrapper.text()).toContain(`onboarding.permission_${group}_why`);
      expect(wrapper.text()).toContain(`onboarding.permission_${group}_without`);
    }
    expect(wrapper.find('[data-test="permissions-essential-missing"]').exists()).toBe(true);
    expect(wrapper.find('[data-test="permissions-continue"]').attributes('disabled')).toBeDefined();
    // Nothing is requested just by showing the step.
    expect(requestPermission).not.toHaveBeenCalled();
  });

  it('requests only on Allow tap and unblocks when essentials are granted', async () => {
    checkPermissions.mockResolvedValue({ ...NONE });
    requestPermission.mockImplementation(async (group: string) => ({
      ...NONE,
      media: group === 'media' ? true : false,
      allFiles: group === 'allFiles' ? true : false,
    }));
    // Second grant keeps the first: simulate the native side accumulating.
    let granted = { ...NONE };
    requestPermission.mockImplementation(async (group: string) => {
      granted = { ...granted, [group]: true };
      return { ...granted };
    });

    const wrapper = mountStep();
    await flushPromises();
    await wrapper.find('[data-test="permission-media-allow"]').trigger('click');
    await flushPromises();
    expect(requestPermission).toHaveBeenCalledWith('media');
    expect(wrapper.find('[data-test="permissions-continue"]').attributes('disabled')).toBeDefined();

    await wrapper.find('[data-test="permission-allFiles-allow"]').trigger('click');
    await flushPromises();
    expect(requestPermission).toHaveBeenCalledWith('allFiles');
    expect(
      wrapper.find('[data-test="permissions-continue"]').attributes('disabled'),
    ).toBeUndefined();

    await wrapper.find('[data-test="permissions-continue"]').trigger('click');
    expect(wrapper.emitted('done')).toHaveLength(1);
  });

  it('denied essential shows what will not work plus a Settings path', async () => {
    checkPermissions.mockResolvedValue({ ...NONE });
    requestPermission.mockResolvedValue({ ...NONE });
    openPermissionSettings.mockResolvedValue({ ...NONE });

    const wrapper = mountStep();
    await flushPromises();
    await wrapper.find('[data-test="permission-media-allow"]').trigger('click');
    await flushPromises();

    expect(wrapper.find('[data-test="permission-media-denied"]').exists()).toBe(true);
    expect(wrapper.text()).toContain('onboarding.permission_media_denied');
    await wrapper.find('[data-test="permission-media-settings"]').trigger('click');
    expect(openPermissionSettings).toHaveBeenCalledWith('media');
    // Still blocked, no prompt loop.
    expect(requestPermission).toHaveBeenCalledTimes(1);
  });

  it('already-granted users see Allowed and can continue immediately', async () => {
    checkPermissions.mockResolvedValue({ ...ALL });
    const wrapper = mountStep();
    await flushPromises();
    expect(wrapper.find('[data-test="permission-media-allow"]').exists()).toBe(false);
    expect(
      wrapper.find('[data-test="permissions-continue"]').attributes('disabled'),
    ).toBeUndefined();
  });
});
