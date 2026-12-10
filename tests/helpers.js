import { test as base } from '@playwright/test';

// Canned GitHub release so the download links resolve to real asset URLs
// without touching the network.
export const RELEASE_STUB = {
  tag_name: 'v0.1.21',
  assets: [
    { name: 'Siegu-0.1.21-x64-setup.exe', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.21/Siegu-0.1.21-x64-setup.exe' },
    { name: 'Siegu-0.1.21-x86_64.AppImage', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.21/Siegu-0.1.21-x86_64.AppImage' },
    { name: 'app-universal-release.apk', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.21/app-universal-release.apk' },
    { name: 'Siegu-0.1.21-aarch64.dmg', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.21/Siegu-0.1.21-aarch64.dmg' },
  ],
};

export const ONE_TIME_LINK = 'https://buy.stripe.com/test_oneTimeFake123';

export const test = base.extend({
  page: async ({ page }, use) => {
    // Stub the GitHub API (release assets + stars) so boot never waits on
    // the real network.
    await page.route('**/api.github.com/repos/denzyldick/siegu/releases/latest', (route) => {
      route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(RELEASE_STUB) });
    });
    await page.route('**/api.github.com/repos/denzyldick/siegu', (route) => {
      route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ stargazers_count: 42 }) });
    });
    // Stub the Formspree waitlist endpoint so no real signup is created.
    await page.route('**/formspree.io/**', (route) => {
      route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ ok: true }) });
    });
    await use(page);
  },
});

export { expect } from '@playwright/test';

// Click "Accept" on the consent banner and wait for the trackers to load.
// Idempotent: if consent was already stored (same origin, same page),
// the banner never appears and gtag is already defined.
export async function acceptConsent(page) {
  await page.waitForFunction(() => {
    if (typeof window.gtag === 'function') return true;
    return !!document.querySelector('[data-consent="accept"]');
  });
  const accept = page.locator('[data-consent="accept"]');
  if ((await accept.count()) > 0) await accept.click();
  await page.waitForFunction(() => typeof window.gtag === 'function');
}

// Events pushed through pushEvent (plain objects with an .event field).
export async function dlEvents(page) {
  return page.evaluate(() =>
    (window.dataLayer || [])
      .filter((e) => e && typeof e === 'object' && 'event' in e)
      .map((e) => ({
        event: e.event,
        amount: e.amount,
        source: e.source,
        platform: e.platform,
        context: e.context,
        currency: e.currency,
        value: e.value,
        locale: e.locale,
        form: e.form,
        transport_type: e.transport_type,
      })),
  );
}

export async function hasEvent(page, name, match = {}) {
  const events = await dlEvents(page);
  return events.some((e) => e.event === name && Object.entries(match).every(([k, v]) => e[k] === v));
}
