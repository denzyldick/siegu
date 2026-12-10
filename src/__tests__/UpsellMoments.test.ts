import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import DeviceList from '@/components/DeviceList.vue';
import SyncNowCard from '@/components/connect/SyncNowCard.vue';
import GreetView from '@/components/GreetView.vue';
import ScanExperience from '@/components/ScanExperience.vue';
import { useSyncStore } from '@/stores/sync';
import { useScanStore } from '@/stores/scan';
import { APP_PRO_URL } from '@/services/appConfig';

// The four upsell moments all key off the settings store's isPro, which
// reads the config tier through `get_config`. DeviceList also lists devices
// through `list_devices`. Everything else the components touch is stubbed.
const invoke = vi.hoisted(() => vi.fn());

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  convertFileSrc: vi.fn((path: string) => `asset://localhost/${path}`),
}));

const tMock = { $t: (msg: string) => msg };

// Rows as the `list_devices` Tauri command returns them (DeviceRawRow);
// `listDevices` in src/services/tauri.ts maps device_id/name onto id/title.
function deviceRow(device_id: string, name: string, device_type = 'android') {
  return {
    device_id,
    name,
    ip: '',
    port: 0,
    device_type,
    os: device_type,
    photo_count: 3,
    video_count: 1,
    remote_photo_count: 0,
    remote_video_count: 0,
    storage_used: 0,
    storage_capacity: 0,
  };
}

describe('UpsellMoments', () => {
  let tier: string;

  beforeEach(() => {
    setActivePinia(createPinia());
    tier = '';
    invoke.mockImplementation((command: string) => {
      switch (command) {
        case 'get_config':
          return Promise.resolve(JSON.stringify({ tier }));
        case 'list_devices':
          return Promise.resolve([
            deviceRow('phone-1', "Denzyl's Phone"),
            deviceRow('laptop-1', 'Work Laptop', 'windows'),
          ]);
        default:
          return Promise.resolve(null);
      }
    });
  });

  describe('DeviceList', () => {
    function mountList() {
      return mount(DeviceList, {
        global: {
          mocks: tMock,
          renderStubDefaultSlot: true,
          stubs: {
            'v-container': true,
            'v-row': true,
            'v-col': true,
            'v-card': true,
            'v-card-item': true,
            'v-card-title': true,
            'v-card-subtitle': true,
            'v-card-text': true,
            'v-card-actions': true,
            'v-icon': true,
            'v-avatar': true,
            'v-chip': true,
            'v-btn': true,
            'v-menu': true,
            'v-list': true,
            'v-list-item': true,
            'v-progress-linear': true,
            'v-dialog': true,
            'v-text-field': true,
            PageLoading: true,
            ConnectView: true,
          },
        },
      });
    }

    it('shows the Wi-Fi-only line with a Pro link on each linked device when free', async () => {
      const wrapper = mountList();
      await flushPromises();

      const upsells = wrapper.findAll('[data-test="device-sync-upsell"]');
      expect(upsells).toHaveLength(2);
      for (const upsell of upsells) {
        expect(upsell.text()).toContain('devices.sync_wifi_only');
        expect(upsell.text()).toContain('devices.sync_anywhere_cta');
        expect(upsell.find('a').attributes('href')).toBe(APP_PRO_URL);
      }
    });

    it('hides the Wi-Fi-only line when Pro', async () => {
      tier = 'paid';
      const wrapper = mountList();
      await flushPromises();

      expect(wrapper.findAll('[data-test="device-sync-upsell"]')).toHaveLength(0);
      expect(wrapper.text()).not.toContain('devices.sync_wifi_only');
    });
  });

  describe('SyncNowCard', () => {
    function mountCard() {
      return mount(SyncNowCard, {
        props: { progress: 0, itemsCompleted: 0, itemsTotal: 0 },
        global: {
          mocks: tMock,
          stubs: { 'v-progress-linear': true },
        },
      });
    }

    it('names the wait and offers Pro while no file is flowing yet, when free', async () => {
      const wrapper = mountCard();
      await flushPromises();

      const upsell = wrapper.find('[data-test="sync-waiting-upsell"]');
      expect(upsell.exists()).toBe(true);
      expect(upsell.text()).toContain('connect.sync_waiting');
      expect(upsell.text()).toContain('pro.cta');
      expect(upsell.find('a').attributes('href')).toBe(APP_PRO_URL);
    });

    it('hides the waiting upsell when Pro', async () => {
      tier = 'paid';
      const wrapper = mountCard();
      await flushPromises();

      expect(wrapper.find('[data-test="sync-waiting-upsell"]').exists()).toBe(false);
    });

    it('hides the waiting upsell once files are flowing, even when free', async () => {
      const syncStore = useSyncStore();
      syncStore.currentFile = { filename: 'beach.jpg', thumbnail: 'thumb.jpg' };
      const wrapper = mountCard();
      await flushPromises();

      expect(wrapper.find('[data-test="sync-waiting-upsell"]').exists()).toBe(false);
      expect(wrapper.text()).toContain('beach.jpg');
    });
  });

  describe('GreetView', () => {
    function mountGreet() {
      return mount(GreetView, {
        global: {
          mocks: tMock,
          renderStubDefaultSlot: true,
          stubs: {
            'v-container': true,
            'v-row': true,
            'v-col': true,
            'v-avatar': true,
            'v-img': true,
            'v-icon': true,
            'v-card': true,
          },
        },
      });
    }

    it('shows the free-on-Wi-Fi note with a Pro link when free', async () => {
      const wrapper = mountGreet();
      await flushPromises();

      const upsell = wrapper.find('[data-test="greet-sync-upsell"]');
      expect(upsell.exists()).toBe(true);
      expect(upsell.text()).toContain('onboarding.sync_pro_note');
      expect(upsell.text()).toContain('pro.cta');
      expect(upsell.find('a').attributes('href')).toBe(APP_PRO_URL);
    });

    it('hides the note when Pro', async () => {
      tier = 'paid';
      const wrapper = mountGreet();
      await flushPromises();

      expect(wrapper.find('[data-test="greet-sync-upsell"]').exists()).toBe(false);
    });
  });

  describe('ScanExperience', () => {
    function mountScan() {
      return mount(ScanExperience, {
        global: {
          mocks: tMock,
          renderStubDefaultSlot: true,
          stubs: {
            'v-overlay': { template: '<div><slot /></div>' },
            'v-btn': true,
            'v-icon': true,
            'v-tooltip': true,
            'v-progress-linear': true,
            'v-progress-circular': true,
            'v-chip': true,
            'v-img': true,
            ProUpsell: { template: '<div class="stub-pro-upsell" />' },
          },
        },
      });
    }

    it('shows the live-copy note and Pro upsell when the import completes, when free', async () => {
      const scanStore = useScanStore();
      scanStore.phase = 'complete';
      const wrapper = mountScan();
      await flushPromises();

      const upsell = wrapper.find('[data-test="scan-complete-upsell"]');
      expect(upsell.exists()).toBe(true);
      expect(upsell.text()).toContain('scan.pro_backup_note');
      expect(wrapper.find('.stub-pro-upsell').exists()).toBe(true);
    });

    it('hides the note and upsell when Pro', async () => {
      tier = 'paid';
      const scanStore = useScanStore();
      scanStore.phase = 'complete';
      const wrapper = mountScan();
      await flushPromises();

      expect(wrapper.find('[data-test="scan-complete-upsell"]').exists()).toBe(false);
      expect(wrapper.find('.stub-pro-upsell').exists()).toBe(false);
    });

    it('shows nothing before the import completes, even when free', async () => {
      const scanStore = useScanStore();
      scanStore.phase = 'indexing';
      const wrapper = mountScan();
      await flushPromises();

      expect(wrapper.find('[data-test="scan-complete-upsell"]').exists()).toBe(false);
      expect(wrapper.find('.stub-pro-upsell').exists()).toBe(false);
    });
  });
});
