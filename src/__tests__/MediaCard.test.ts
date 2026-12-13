import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import MediaCard from '@/components/MediaCard.vue';
import type { MediaItem } from '@/types/media';

function makeItem(overrides: Partial<MediaItem> = {}): MediaItem {
  return {
    id: 1,
    location: '/photos/IMG_0001.jpg',
    encoded: null,
    created: '2026-01-01T00:00:00Z',
    indexed: 1,
    objects: null,
    properties: null,
    caption: null,
    aesthetics_score: null,
    favorite: false,
    ai_status: null,
    latitude: null,
    longitude: null,
    ...overrides,
  };
}

// happy-dom may or may not provide IntersectionObserver; the card only
// renders its image once it enters the viewport, so stub it to report the
// card as visible immediately.
class FakeIntersectionObserver {
  private callback: IntersectionObserverCallback;
  constructor(callback: IntersectionObserverCallback) {
    this.callback = callback;
  }
  observe(target: Element): void {
    this.callback(
      [{ isIntersecting: true, target } as IntersectionObserverEntry],
      this as unknown as IntersectionObserver,
    );
  }
  unobserve(): void {}
  disconnect(): void {}
}

describe('MediaCard — keyboard and accessibility', () => {
  // The decode queue is module-global, so leaked mounted cards from earlier
  // tests would hold slots and starve later ones. Unmount everything.
  const mounted: ReturnType<typeof mount>[] = [];

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('IntersectionObserver', FakeIntersectionObserver);
  });

  afterEach(() => {
    while (mounted.length > 0) mounted.pop()?.unmount();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  function mountCard(item: MediaItem = makeItem()) {
    const wrapper = mount(MediaCard, {
      props: { path: item, selected: false, selectionMode: false },
      global: {
        stubs: { 'v-icon': true, 'v-btn': true },
        mocks: { $t: (msg: string) => msg },
      },
    });
    mounted.push(wrapper);
    return wrapper;
  }

  it('is a labelled, focusable button with a stable photo id', () => {
    const wrapper = mountCard();
    const card = wrapper.find('.media-card-container');

    expect(card.attributes('role')).toBe('button');
    expect(card.attributes('tabindex')).toBe('0');
    expect(card.attributes('data-photo-id')).toBe('1');
    // The card carries the accessible name; the <img> inside is decorative
    // (alt="") so screen readers announce it once, not twice.
    expect(card.attributes('aria-label')).toContain('media_card.alt_photo');
    expect(card.attributes('aria-label')).toContain('IMG_0001.jpg');
    const img = wrapper.find('img');
    if (img.exists()) expect(img.attributes('alt')).toBe('');
  });

  it('Enter opens the photo (same as a click)', async () => {
    const wrapper = mountCard();
    await wrapper.find('.media-card-container').trigger('keydown', { key: 'Enter' });
    vi.advanceTimersByTime(300);
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('click')).toHaveLength(1);
  });

  it('Space opens the photo (same as a click)', async () => {
    const wrapper = mountCard();
    await wrapper.find('.media-card-container').trigger('keydown', { key: ' ' });
    vi.advanceTimersByTime(300);
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('click')).toHaveLength(1);
  });

  it('other keys do nothing', async () => {
    const wrapper = mountCard();
    await wrapper.find('.media-card-container').trigger('keydown', { key: 'a' });
    vi.advanceTimersByTime(300);
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('click')).toBeUndefined();
  });

  it('renders an inline encoded thumbnail that is already set on mount', async () => {
    // Trash rows include their data-URL thumbnail in the RPC payload, so the
    // card's image source exists from the very first render. The pending-source
    // watcher must initialise immediately or no <img> is ever created.
    const encoded = 'data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ';
    const wrapper = mountCard(makeItem({ encoded }));

    // The decode queue is global and rate-limits slot grants. Earlier tests
    // may have pushed `lastGrantTime` forward, so advance well past it.
    for (let i = 0; i < 10; i++) {
      vi.advanceTimersByTime(200);
      await Promise.resolve();
      await wrapper.vm.$nextTick();
    }

    const img = wrapper.find('img');
    expect(img.exists()).toBe(true);
    expect(img.attributes('src')).toBe(encoded);
  });

  it('double activation within the tap window favourites instead of opening', async () => {
    const wrapper = mountCard();
    const card = wrapper.find('.media-card-container');
    await card.trigger('keydown', { key: 'Enter' });
    await card.trigger('keydown', { key: 'Enter' });
    vi.advanceTimersByTime(300);
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('click')).toBeUndefined();
    expect(wrapper.emitted('toggle-favorite')).toHaveLength(1);
    expect(wrapper.emitted('toggle-favorite')?.[0]).toEqual([1]);
  });
});
