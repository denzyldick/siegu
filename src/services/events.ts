import { listen } from '@/services/invoke';
import type { UnlistenFn } from '@tauri-apps/api/event';
import type { TauriEventMap, TauriEventName } from '@/types/events';

export type { UnlistenFn };

/** Registry of active event-listener unlisten functions. Populated by
 * [`listenEvent`] so callers don't have to track and invoke `UnlistenFn`
 * themselves. Call [`cleanupAllEventListeners`] when the app tears down or
 * navigates away to prevent listener accumulation (and the memory growth that
 * comes with high-frequency events like `analysis-activity` during indexing). */
const unlistenFns: UnlistenFn[] = [];

/** Register an unlisten function for later cleanup. Useful when a component
 * or store wants to manage its own listener lifecycle without calling
 * `cleanupAllEventListeners`. */
export function registerUnlisten(fn: UnlistenFn): void {
  unlistenFns.push(fn);
}

/** Invoke every registered unlisten function and clear the registry. Safe to
 * call multiple times. */
export function cleanupAllEventListeners(): void {
  for (const fn of unlistenFns) {
    try {
      fn();
    } catch {
      // Swallow errors from individual unlisten fns so the rest still run.
    }
  }
  unlistenFns.length = 0;
}

export async function listenEvent<K extends TauriEventName>(
  eventName: K,
  handler: (payload: TauriEventMap[K]['payload']) => void,
): Promise<UnlistenFn> {
  const unlisten = await listen<TauriEventMap[K]['payload']>(eventName, (event) => {
    handler(event.payload);
  });
  unlistenFns.push(unlisten);
  return unlisten;
}
