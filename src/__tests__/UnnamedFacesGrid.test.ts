import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import UnnamedFacesGrid from '@/components/people/UnnamedFacesGrid.vue';
import type { Person } from '@/types/person';

function makeFace(id: number): Person {
  return {
    id,
    name: 'Unnamed Person',
    face_count: 1,
    representative_crop: null,
    encoded: null,
    representative_face_id: id,
  };
}

const global = {
  mocks: {
    $t: (key: string, params?: Record<string, unknown>) =>
      params && params.count !== undefined ? `${key}:${params.count}` : key,
  },
  stubs: {
    'v-img': { template: '<div class="v-img-stub" />' },
    'v-icon': true,
    'v-btn': {
      props: ['prependIcon', 'loading'],
      emits: ['click'],
      template: '<button @click="$emit(\'click\')"><slot /></button>',
    },
  },
};

describe('UnnamedFacesGrid', () => {
  it('renders a bounded preview and loads more in pages instead of everything at once', async () => {
    const faces = Array.from({ length: 12 }, (_, i) => makeFace(i + 1));
    const wrapper = mount(UnnamedFacesGrid, {
      props: { faces, total: 30 },
      global,
    });

    // Preview caps the initial render even though 30 groups exist.
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(12);
    expect(wrapper.text()).toContain('people.show_all_faces:30');

    // "Show all" expands what is already loaded and asks for the next page.
    const showAll = wrapper.findAll('button').find((b) => b.text().includes('show_all_faces'));
    expect(showAll).toBeTruthy();
    await showAll!.trigger('click');

    expect(wrapper.emitted('loadMore')).toHaveLength(1);
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(12);
    expect(wrapper.text()).toContain('people.load_more_faces');

    // New pages append without remounting the grid from scratch.
    await wrapper.setProps({
      faces: [...faces, ...Array.from({ length: 8 }, (_, i) => makeFace(i + 13))],
    });
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(20);

    const showLess = wrapper.findAll('button').find((b) => b.text().includes('show_less_faces'));
    expect(showLess).toBeTruthy();
    await showLess!.trigger('click');
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(12);
  });
});
