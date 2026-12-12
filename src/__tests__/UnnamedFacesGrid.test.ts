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
  it('renders all loaded faces and offers load more when pages remain', async () => {
    const faces = Array.from({ length: 12 }, (_, i) => makeFace(i + 1));
    const wrapper = mount(UnnamedFacesGrid, {
      props: { faces, total: 30 },
      global,
    });

    // All loaded faces are shown (no preview cap).
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(12);
    expect(wrapper.text()).not.toContain('people.show_all_faces');
    expect(wrapper.text()).not.toContain('people.show_less_faces');

    // "Load more" button is present when more pages exist.
    const loadMore = wrapper.findAll('button').find((b) => b.text().includes('load_more_faces'));
    expect(loadMore).toBeTruthy();
    await loadMore!.trigger('click');
    expect(wrapper.emitted('loadMore')).toHaveLength(1);

    // New pages append without remounting the grid from scratch.
    await wrapper.setProps({
      faces: [...faces, ...Array.from({ length: 8 }, (_, i) => makeFace(i + 13))],
    });
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(20);

    // When all faces are loaded, no "Load more" button is shown.
    await wrapper.setProps({
      faces: [...faces, ...Array.from({ length: 18 }, (_, i) => makeFace(i + 13))],
      total: 30,
    });
    expect(wrapper.findAll('.unnamed-card-reimagined')).toHaveLength(30);
    expect(wrapper.findAll('button').find((b) => b.text().includes('load_more_faces'))).toBeFalsy();
  });
});
