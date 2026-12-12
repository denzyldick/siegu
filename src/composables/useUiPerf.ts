import { ref, onUnmounted } from 'vue';

/** Lightweight UI performance instrumentation for benchmarking the gallery
 *  and other hot paths. Marks are emitted to the DevTools Performance panel
 *  (User Timing API) so you can see exactly where time is spent during
 *  scrolling, image loading, and indexing activity.
 *
 *  Usage:
 *    import { useUiPerf } from '@/composables/useUiPerf';
 *    const { mark, measure } = useUiPerf('MediaCard');
 *    mark('card-mounted');
 *    // ... work ...
 *    mark('image-decoded');
 *    measure('card-to-image', 'card-mounted', 'image-decoded');
 */
export function useUiPerf(component: string) {
  const marks = ref<Record<string, number>>({});

  function mark(name: string): void {
    const full = `${component}:${name}`;
    performance.mark(full);
    marks.value[full] = performance.now();
  }

  function measure(name: string, startMark: string, endMark?: string): void {
    const full = `${component}:${name}`;
    const startFull = `${component}:${startMark}`;
    const endFull = endMark ? `${component}:${endMark}` : undefined;
    try {
      performance.measure(full, startFull, endFull);
    } catch {
      // Measure may fail if marks don't exist — ignore.
    }
  }

  /** Log current memory usage if available (Chrome only). */
  function logMemory(label = component): void {
    const mem = (
      performance as unknown as {
        memory?: { usedJSHeapSize: number; totalJSHeapSize: number; jsHeapSizeLimit: number };
      }
    ).memory;
    if (mem) {
      console.log(
        `[perf][${label}] JS heap: ${(mem.usedJSHeapSize / 1048576).toFixed(1)}MB / ` +
          `${(mem.totalJSHeapSize / 1048576).toFixed(1)}MB (limit: ${(mem.jsHeapSizeLimit / 1048576).toFixed(1)}MB)`,
      );
    }
  }

  onUnmounted(() => {
    // Clear marks for this component to avoid perf mark accumulation.
    for (const key of Object.keys(marks.value)) {
      try {
        performance.clearMarks(key);
      } catch {
        // Ignore.
      }
    }
  });

  return { mark, measure, logMemory };
}

/** Global memory sampler. Call periodically (e.g. every 30s) to track heap
 *  growth over time — useful for detecting the "snap after minutes" leak. */
const samples = ref<{ t: number; usedMB: number; totalMB: number }[]>([]);
let samplerTimer: number | undefined;

export function startMemorySampler(intervalMs = 30000): void {
  if (samplerTimer !== undefined) return;
  const tick = () => {
    const mem = (
      performance as unknown as {
        memory?: { usedJSHeapSize: number; totalJSHeapSize: number; jsHeapSizeLimit: number };
      }
    ).memory;
    if (mem) {
      samples.value.push({
        t: Date.now(),
        usedMB: mem.usedJSHeapSize / 1048576,
        totalMB: mem.totalJSHeapSize / 1048576,
      });
      if (samples.value.length > 200) samples.value.shift();
    }
  };
  tick();
  samplerTimer = window.setInterval(tick, intervalMs);
}

export function stopMemorySampler(): void {
  if (samplerTimer !== undefined) {
    window.clearInterval(samplerTimer);
    samplerTimer = undefined;
  }
}

export function getMemorySamples() {
  return [...samples.value];
}
