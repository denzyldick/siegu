import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import PersonShareDialog from '@/components/people/PersonShareDialog.vue';
import type { Person } from '@/types/person';

// The dialog talks to the backend through the mocked Tauri bridge only:
// `get_config` (tier), `list_devices`, and the four person-share commands.
const invoke = vi.hoisted(() => vi.fn());

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  convertFileSrc: vi.fn((path: string) => `asset://localhost/${path}`),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

vi.mock('@tauri-apps/plugin-os', () => ({
  platform: vi.fn(() => 'linux'),
}));

const tMock = { $t: (msg: string) => msg };

const PERSON: Person = {
  id: 7,
  name: 'Grandma',
  face_count: 12,
  representative_crop: null,
  encoded: null,
  representative_face_id: null,
};

// Rows as the `list_devices` Tauri command returns them (DeviceRawRow);
// `listDevices` in src/services/tauri.ts maps device_id/name onto id/title.
function deviceRow(device_id: string, name: string) {
  return {
    device_id,
    name,
    ip: '',
    port: 0,
    device_type: 'android',
    os: 'android',
    photo_count: 0,
    video_count: 0,
    remote_photo_count: 0,
    remote_video_count: 0,
    storage_used: 0,
    storage_capacity: 0,
  };
}

describe('PersonShareDialog', () => {
  let tier: string;
  let shares: Array<Record<string, unknown>>;
  let startError: string | null;

  beforeEach(() => {
    setActivePinia(createPinia());
    tier = 'paid';
    shares = [];
    startError = null;
    invoke.mockImplementation((command: string, args?: Record<string, unknown>) => {
      switch (command) {
        case 'get_config':
          return Promise.resolve(JSON.stringify({ tier }));
        case 'list_devices':
          return Promise.resolve([
            deviceRow('host', 'This PC'),
            deviceRow('phone-1', "Grandma's Phone"),
          ]);
        case 'list_person_shares':
          return Promise.resolve(JSON.stringify(shares));
        case 'start_person_share': {
          if (startError) return Promise.reject(new Error(startError));
          const share = {
            id: 1,
            person_id: String(args?.person_id),
            person_name: 'Grandma',
            recipient_device_id: args?.recipient_device_id,
            recipient_name: "Grandma's Phone",
            active: true,
            created_at: '2026-12-08T00:00:00Z',
            pending_count: 2,
          };
          shares = [share];
          return Promise.resolve(JSON.stringify(share));
        }
        case 'stop_person_share':
          shares = shares.map((s) =>
            s.id === args?.share_id ? { ...s, active: false, pending_count: 0 } : s,
          );
          return Promise.resolve(true);
        default:
          return Promise.resolve(null);
      }
    });
  });

  function mountDialog() {
    return mount(PersonShareDialog, {
      props: { modelValue: true, person: PERSON },
      global: {
        mocks: tMock,
        renderStubDefaultSlot: true,
        stubs: {
          'v-icon': true,
          'v-avatar': true,
          'v-progress-circular': true,
          'v-alert': true,
          'v-dialog': { template: '<div><slot /></div>' },
          'v-card': { template: '<div><slot /></div>' },
          // Render the recipient picker as a real <select> so the test can
          // read which devices it offers.
          'v-select': {
            props: ['items', 'modelValue'],
            template:
              '<select data-testid="recipient-select"><option v-for="i in items" :key="i.id" :value="i.id">{{ i.name }}</option></select>',
          },
          'v-btn': true,
          ProUpsell: { template: '<div class="stub-pro-upsell" />' },
        },
      },
    });
  }

  function findButton(wrapper: ReturnType<typeof mountDialog>, label: string) {
    const buttons = wrapper.findAll('v-btn-stub');
    const found = buttons.find((b) => b.text().includes(label));
    if (!found) throw new Error(`no button labelled ${label}`);
    return found;
  }

  it('shows the Pro upsell instead of the share form when free', async () => {
    tier = '';
    const wrapper = mountDialog();
    await flushPromises();

    expect(wrapper.find('.stub-pro-upsell').exists()).toBe(true);
    expect(wrapper.text()).not.toContain('people.share_start');
    expect(invoke).not.toHaveBeenCalledWith('start_person_share', expect.anything());
  });

  it('offers the linked devices (never this device) and starts a share', async () => {
    const wrapper = mountDialog();
    await flushPromises();

    expect(wrapper.find('.stub-pro-upsell').exists()).toBe(false);
    // The recipient picker lists the linked phone, not the synthetic host.
    const select = wrapper.find('[data-testid="recipient-select"]');
    expect(select.exists()).toBe(true);
    const options = select.findAll('option');
    expect(options.map((o) => o.attributes('value'))).toEqual(['phone-1']);
    expect(options.map((o) => o.text())).toEqual(["Grandma's Phone"]);

    await findButton(wrapper, 'people.share_start').trigger('click');
    await flushPromises();

    expect(invoke).toHaveBeenCalledWith('start_person_share', {
      person_id: '7',
      recipient_device_id: 'phone-1',
    });
    // After starting, the share shows with its pending count.
    expect(wrapper.text()).toContain('people.share_active');
    expect(wrapper.text()).toContain('people.share_pending');
  });

  it('shows an active share and stops it', async () => {
    shares = [
      {
        id: 1,
        person_id: '7',
        person_name: 'Grandma',
        recipient_device_id: 'phone-1',
        recipient_name: "Grandma's Phone",
        active: true,
        created_at: '2026-12-08T00:00:00Z',
        pending_count: 2,
      },
    ];
    const wrapper = mountDialog();
    await flushPromises();

    expect(wrapper.text()).toContain('people.share_active');
    expect(wrapper.text()).toContain('people.share_pending');

    await findButton(wrapper, 'people.share_stop').trigger('click');
    await flushPromises();

    expect(invoke).toHaveBeenCalledWith('stop_person_share', { share_id: 1 });
    expect(wrapper.text()).not.toContain('people.share_active');
  });

  it('shows the backend error when starting fails', async () => {
    startError = 'person sharing requires Pro — upgrade to Pro';
    const wrapper = mountDialog();
    await flushPromises();

    await findButton(wrapper, 'people.share_start').trigger('click');
    await flushPromises();

    expect(wrapper.text()).toContain('person sharing requires Pro');
  });
});
