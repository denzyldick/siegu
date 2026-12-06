import { ref } from 'vue';

/**
 * Shared decode queue: limits concurrent image decodes to prevent WebKitGTK
 * main-thread freezes. All image components (MediaCard, LazyThumbnail) use
 * this same queue so decodes are serialized across the whole app.
 *
 * A rate limit is also enforced between slot grants: when a results grid
 * mounts many cards at once, we don't want them all decoding thumbnails in
 * rapid succession. That bursts GPU texture uploads and overwhelms
 * WebKitGTK's GPU compositor in Mesa gallium — observed as a
 * WebKitWebProcess SIGABRT when a results page (e.g. after clicking a facet
 * chip like "Dubai, UAE") renders many thumbnails simultaneously.
 *
 * Slots are granted at most once per DECODE_INTERVAL_MS, which spreads
 * texture uploads over time and gives the compositor breathing room.
 */
let running = 0;
const MAX_CONCURRENT = 3;
const queue: Array<{ resolve: (ok: boolean) => void }> = [];

// Minimum ms between granting decode slots. When a results grid mounts many
// cards at once, we space texture uploads so WebKitGTK's GPU compositor in
// Mesa gallium isn't overwhelmed (observed as a WebKitWebProcess SIGABRT on
// results pages). 100 ms keeps the grid responsive while spreading texture
// uploads over time.
const DECODE_INTERVAL_MS = 100;
let lastGrantTime = 0;

function tryGrantNext(): void {
  if (running >= MAX_CONCURRENT) return;
  const next = queue.shift();
  if (!next) return;
  const now = Date.now();
  const elapsed = now - lastGrantTime;
  if (elapsed < DECODE_INTERVAL_MS) {
    // Not enough time since the last grant: re-queue and retry after the
    // remaining interval so texture uploads stay spaced out.
    queue.unshift(next);
    setTimeout(() => tryGrantNext(), DECODE_INTERVAL_MS - elapsed);
    return;
  }
  running++;
  lastGrantTime = now;
  next.resolve(true);
}

export function acquireDecodeSlot(): Promise<boolean> {
  return new Promise((resolve) => {
    const now = Date.now();
    if (running < MAX_CONCURRENT && now - lastGrantTime >= DECODE_INTERVAL_MS) {
      running++;
      lastGrantTime = now;
      resolve(true);
    } else {
      queue.push({ resolve });
    }
  });
}

export function releaseDecodeSlot(ok: boolean): void {
  running--;
  if (running < 0) running = 0;
  tryGrantNext();
}
