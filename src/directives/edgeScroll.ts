/**
 * `v-edge-scroll`: marks a horizontally scrollable container with the
 * `.edge-scroll` class while its content overflows, so CSS can show a fade
 * affordance at the scrollable edge.
 *
 * Was a local directive in SearchBar.vue; shared now that SearchMagicTiles
 * renders the horizontally scrolling magic-tiles row.
 */
export const vEdgeScroll = {
  mounted(el: HTMLElement) {
    const update = (): void => {
      el.classList.toggle('edge-scroll', el.scrollWidth > el.clientWidth + 1);
    };
    update();
    if (typeof ResizeObserver !== 'undefined') {
      const ro = new ResizeObserver(update);
      ro.observe(el);
      (el as unknown as { __edgeScrollRO__?: ResizeObserver }).__edgeScrollRO__ = ro;
    }
  },
  unmounted(el: HTMLElement) {
    (el as unknown as { __edgeScrollRO__?: ResizeObserver }).__edgeScrollRO__?.disconnect();
  },
};
