import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import AppToolbar from '@/components/layout/AppToolbar.vue';
import { useScanStore } from '@/stores/scan';

// The toolbar subscribes to indexing events through the events service.
vi.mock('@/services/events', () => ({
  listenEvent: vi.fn(() => Promise.resolve(() => {})),
}));

const tMock = { $t: (msg: string) => msg };

function mountToolbar() {
  return mount(AppToolbar, {
    global: {
      mocks: tMock,
      stubs: {
        SearchBar: { template: '<div />' },
        'v-app-bar': { template: '<div><slot /></div>' },
        'v-btn': {
          template: '<button v-bind="$attrs" @click="$emit(\'click\')"><slot /></button>',
        },
        'v-icon': true,
        'v-tooltip': {
          template: '<div><slot name="activator" :props="{}" /><slot /></div>',
        },
        'v-progress-circular': true,
      },
    },
  });
}

describe('AppToolbar progress button', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('opens the scan experience when indexing was resumed from a previous session', async () => {
    const scanStore = useScanStore();
    // Pending jobs restored from the database leave the store active with no
    // phase, because no scan event has fired in this process yet. The toolbar
    // shows a spinner in this state; clicking it used to do nothing.
    scanStore.status = 'indexing';
    expect(scanStore.phase).toBe('idle');
    expect(scanStore.showFullScreen).toBe(false);

    const wrapper = mountToolbar();
    const button = wrapper.find('button[aria-label="scan.view_progress"]');
    expect(button.exists()).toBe(true);

    await button.trigger('click');

    expect(scanStore.phase).toBe('indexing');
    expect(scanStore.showFullScreen).toBe(true);
  });

  it('opens the scan experience after it was minimized', async () => {
    const scanStore = useScanStore();
    scanStore.status = 'indexing';
    scanStore.show();

    scanStore.dismiss();
    expect(scanStore.showFullScreen).toBe(false);

    const wrapper = mountToolbar();
    await wrapper.find('button[aria-label="scan.view_progress"]').trigger('click');

    expect(scanStore.showFullScreen).toBe(true);
  });
});
