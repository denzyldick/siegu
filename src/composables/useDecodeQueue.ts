import { ref } from 'vue';

/**
 * Shared decode queue: limits concurrent image decodes to prevent WebKitGTK
 * main-thread freezes. All image components (MediaCard, LazyThumbnail) use
 * this same queue so decodes are serialized across the whole app.
 */
let running = 0;
const MAX_CONCURRENT = 2;
const queue: Array<{ resolve: (ok: boolean) => void }> = [];

export function acquireDecodeSlot(): Promise<boolean> {
  return new Promise((resolve) => {
    if (running < MAX_CONCURRENT) {
      running++;
      resolve(true);
    } else {
      queue.push({ resolve });
    }
  });
}

export function releaseDecodeSlot(ok: boolean): void {
  running--;
  const next = queue.shift();
  if (next) {
    running++;
    next.resolve(true);
  }
}
