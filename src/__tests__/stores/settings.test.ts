import { describe, it, expect, beforeEach, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';

const invoke = vi.hoisted(() => vi.fn());

vi.mock('@/services/invoke', () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

vi.mock('@/services/signalling', () => ({
  DEFAULT_SIGNALING_URL: 'wss://example.test/ws',
  appendToken: (url: string, token: string) => `${url}?t=${token}`,
  getConfiguredSignalingUrl: vi.fn(async () => 'wss://example.test/ws'),
  pingSignalling: vi.fn(async () => ({ ok: true, latencyMs: 1, url: 'wss://example.test/ws' })),
  resolveSignalingBase: () => 'example.test',
}));

vi.mock('vue-i18n', () => ({
  useI18n: () => ({ t: (key: string) => key }),
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('@tauri-apps/plugin-os', () => ({ platform: vi.fn(() => 'linux') }));
vi.mock('@tauri-apps/plugin-updater', () => ({ check: vi.fn() }));

import { useSettingsStore } from '@/stores/settings';

describe('settings store — Pro verify flow', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
  });

  it('sendProVerification persists paid_email only for a paid sender', async () => {
    const store = useSettingsStore();
    store.proEmail = 'buyer@example.com';
    invoke.mockResolvedValueOnce('{"ok":true,"sent":true,"email":"buyer@example.com"}');
    const status = await store.sendProVerification();
    expect(status.sent).toBe(true);
    const saved = invoke.mock.calls.filter(([name]) => name === 'save_config');
    expect(saved.map(([, args]) => args.key)).toContain('paid_email');
  });

  it('closes the verify dialog on timeout instead of leaving it stuck open', async () => {
    vi.useFakeTimers();
    try {
      const store = useSettingsStore();
      store.proEmail = 'buyer@example.com';
      // send_pro_verification succeeds; /verify never reports verified, so the
      // poll must eventually time out and close the dialog.
      invoke.mockImplementation((name: string) => {
        if (name === 'send_pro_verification') {
          return Promise.resolve('{"ok":true,"sent":true,"email":"buyer@example.com"}');
        }
        // verify_pro_email: paid but never verified
        return Promise.resolve('{"ok":true,"paid":true,"verified":false,"plan":"free"}');
      });

      const p = store.startProVerification();
      await vi.advanceTimersByTimeAsync(0);

      // Now step the poll interval repeatedly until past the 3-minute timeout.
      const started = Date.now();
      for (let i = 0; i < 4 && started; i++) {
        await vi.advanceTimersByTimeAsync(60_000);
      }

      await p;
      expect(store.proDialogOpen).toBe(false);
      expect(store.proVerifying).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('settings store — 14-day Pro trial', () => {
  const DAY_MS = 24 * 60 * 60 * 1000;

  function configWithTrial(startedAt: number | null) {
    return JSON.stringify({
      tier: 'free',
      trial_started_at: startedAt == null ? '' : String(startedAt),
    });
  }

  beforeEach(() => {
    // Fresh Pinia per test: without this the store instance (and its
    // uiNow snapshot) leaks in from the previous describe block.
    setActivePinia(createPinia());
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
    localStorage.clear();
  });

  it('unlocks Pro for 14 days from the stored start date', async () => {
    // The timestamp is computed before the store is created: the store
    // snapshots Date.now() at creation, and a timestamp taken after that
    // would make the countdown round up by a day.
    const startedAt = Date.now();
    const store = useSettingsStore();
    invoke.mockImplementation((name: string) =>
      name === 'get_config'
        ? Promise.resolve(configWithTrial(startedAt))
        : Promise.resolve(undefined),
    );
    await store.loadProConfig();

    expect(store.trialActive).toBe(true);
    expect(store.trialDaysLeft).toBe(14);
    expect(store.trialEnded).toBe(false);
    expect(store.trialAvailable).toBe(false);
    // Trial access is full Pro access, without a paid tier.
    expect(store.hasProAccess).toBe(true);
    expect(store.isPro).toBe(false);
  });

  it('counts down the days left and ends cleanly on day 14', async () => {
    // Both timestamps are computed before the store is created (see the
    // note in the test above): the store snapshots Date.now() at creation.
    const thirteenDaysAgo = Date.now() - 13 * DAY_MS;
    const fourteenDaysAgo = thirteenDaysAgo - DAY_MS;
    const store = useSettingsStore();
    invoke.mockImplementation((name: string) =>
      name === 'get_config'
        ? Promise.resolve(configWithTrial(thirteenDaysAgo))
        : Promise.resolve(undefined),
    );
    await store.loadProConfig();
    expect(store.trialActive).toBe(true);
    expect(store.trialDaysLeft).toBe(1);
    expect(store.hasProAccess).toBe(true);

    invoke.mockImplementation((name: string) =>
      name === 'get_config'
        ? Promise.resolve(configWithTrial(fourteenDaysAgo))
        : Promise.resolve(undefined),
    );
    await store.loadProConfig();
    expect(store.trialActive).toBe(false);
    expect(store.trialDaysLeft).toBe(0);
    expect(store.trialEnded).toBe(true);
    expect(store.hasProAccess).toBe(false);
  });

  it('startTrial writes the start timestamp once and refuses a second trial', async () => {
    const store = useSettingsStore();
    invoke.mockResolvedValue(undefined);

    expect(await store.startTrial()).toBe(true);
    const saves = invoke.mock.calls.filter(([name]) => name === 'save_config');
    expect(saves).toHaveLength(1);
    expect(saves[0][1]).toEqual({ key: 'trial_started_at', value: expect.any(String) });
    expect(store.trialActive).toBe(true);
    expect(store.hasProAccess).toBe(true);

    expect(await store.startTrial()).toBe(false);
    expect(invoke.mock.calls.filter(([name]) => name === 'save_config')).toHaveLength(1);
  });

  it('flags the day-10 reminder once when 4 or fewer days are left', async () => {
    const tenDaysAgo = Date.now() - 10 * DAY_MS;
    const store = useSettingsStore();
    invoke.mockImplementation((name: string) =>
      name === 'get_config'
        ? Promise.resolve(configWithTrial(tenDaysAgo))
        : Promise.resolve(undefined),
    );
    await store.loadProConfig();

    expect(store.trialDaysLeft).toBe(4);
    expect(store.trialReminderDue).toBe(true);
    expect(localStorage.getItem('siegu_trial_reminder_shown')).toBe('true');

    // Loading again does not re-flag: the reminder is a one-time thing.
    await store.loadProConfig();
    expect(store.trialReminderDue).toBe(true);
  });
});
