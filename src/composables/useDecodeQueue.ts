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
 *
 * Two safety valves prevent a hung decode (corrupt file, stalled server
 * response, abandoned card) from stalling the whole grid:
 *   - ACQUIRE_TIMEOUT_MS: a card waiting for a slot gives up after this long
 *     and renders its placeholder instead of staying grey forever.
 *   - HOLD_TIMEOUT_MS: a slot held without a load/error event for this long
 *     is force-released so queued cards can proceed.
 */
let running = 0;
const MAX_CONCURRENT = 8;
const queue: Array<{
  resolve: (ok: boolean) => void;
  queuedAt: number;
  timer: ReturnType<typeof setTimeout>;
}> = [];

// Minimum ms between granting decode slots. Spaced slightly to avoid
// GPU texture upload bursts, but fast enough that a grid of cards
// decodes in well under a second.
const DECODE_INTERVAL_MS = 30;
let lastGrantTime = 0;

// How long a card waits for a decode slot before giving up.
const ACQUIRE_TIMEOUT_MS = 8000;

// How long a slot may be held without a load/error before it is reclaimed.
const HOLD_TIMEOUT_MS = 10000;

// Track when each running slot was acquired so hung ones can be reclaimed.
// Slots are granted FIFO, so the oldest entry is the first slot granted.
const slotStartedAt: number[] = [];

let holdReclaimTimer: ReturnType<typeof setTimeout> | null = null;

function scheduleHoldReclaim(): void {
  if (holdReclaimTimer) return;
  holdReclaimTimer = setTimeout(() => {
    holdReclaimTimer = null;
    const now = Date.now();
    let reclaimed = 0;
    while (
      slotStartedAt.length > 0 &&
      now - slotStartedAt[0] > HOLD_TIMEOUT_MS
    ) {
      slotStartedAt.shift();
      running--;
      reclaimed++;
    }
    if (running < 0) running = 0;
    if (reclaimed > 0) {
      console.debug(
        `[useDecodeQueue] reclaimed ${reclaimed} hung decode slot(s)`,
      );
    }
    tryGrantNext();
  }, 1000);
}

function tryGrantNext(): void {
  if (running >= MAX_CONCURRENT) return;
  const next = queue.shift();
  if (!next) return;
  clearTimeout(next.timer);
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
  slotStartedAt.push(now);
  scheduleHoldReclaim();
  next.resolve(true);
}

export function acquireDecodeSlot(): Promise<boolean> {
  return new Promise((resolve) => {
    const now = Date.now();
    if (running < MAX_CONCURRENT && now - lastGrantTime >= DECODE_INTERVAL_MS) {
      running++;
      lastGrantTime = now;
      slotStartedAt.push(now);
      scheduleHoldReclaim();
      resolve(true);
      return;
    }
    // Queue the request with a deadline. If no slot is granted in time,
    // resolve false so the card renders its placeholder instead of hanging.
    const deadline = now + ACQUIRE_TIMEOUT_MS;
    const timer = setTimeout(() => {
      const idx = queue.findIndex((q) => q.timer === timer);
      if (idx !== -1) queue.splice(idx, 1);
      resolve(false);
    }, Math.max(0, deadline - now));
    queue.push({ resolve, queuedAt: now, timer });
    tryGrantNext();
  });
}

export function releaseDecodeSlot(): void {
  running--;
  if (running < 0) running = 0;
  if (slotStartedAt.length > 0) slotStartedAt.shift();
  if (slotStartedAt.length === 0) {
    if (holdReclaimTimer) {
      clearTimeout(holdReclaimTimer);
      holdReclaimTimer = null;
    }
  } else {
    scheduleHoldReclaim();
  }
  tryGrantNext();
}
