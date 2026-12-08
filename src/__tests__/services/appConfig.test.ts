import { describe, it, expect } from 'vitest';
import {
  APP_CONNECT_URL,
  APP_LANDING_URL,
  APP_PRO_URL,
  APP_WEB_BASE,
  DEFAULT_SIGNALING_URL,
} from '@/services/appConfig';

const stripScheme = (url: string) => url.replace(/^[a-z]+:\/\//i, '');

describe('appConfig web properties', () => {
  it('points the marketing site at a live origin without a trailing slash', () => {
    expect(APP_LANDING_URL).toMatch(/^https?:\/\//);
    expect(APP_LANDING_URL.endsWith('/')).toBe(false);
  });

  it('derives the connect and pro URLs from the landing URL', () => {
    expect(APP_WEB_BASE).toBe(APP_LANDING_URL);
    expect(APP_CONNECT_URL).toBe(`${APP_LANDING_URL}/connect`);
    expect(APP_PRO_URL).toBe(`${APP_LANDING_URL}/#pricing`);
  });

  it('never produces double slashes when joining paths', () => {
    for (const url of [APP_CONNECT_URL, APP_PRO_URL]) {
      expect(url).not.toContain('//#');
      expect(stripScheme(url)).not.toContain('//');
    }
  });

  it('does not derive the signalling relay from the landing site', () => {
    expect(DEFAULT_SIGNALING_URL).toMatch(/^wss?:\/\//);
    expect(stripScheme(DEFAULT_SIGNALING_URL)).not.toContain(stripScheme(APP_LANDING_URL));
    // `siegu.io` has no DNS; the app must not fall back to it by default.
    expect(DEFAULT_SIGNALING_URL).not.toContain('wss://siegu.io');
  });

  it('defaults signalling to the hosted relay when not overridden', () => {
    if (import.meta.env.VITE_SIGNALING_URL) return;
    expect(DEFAULT_SIGNALING_URL).toBe('wss://siegu-relay.ddenzyl.workers.dev/ws');
  });
});
