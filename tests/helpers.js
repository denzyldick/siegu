import { test as base } from '@playwright/test';

// Canned GitHub releases cover a newer release without all platform assets,
// followed by an older release that still has desktop installers.
export const RELEASE_STUB = [
  {
    tag_name: 'v0.1.21',
    html_url: 'https://github.com/denzyldick/siegu/releases/tag/v0.1.21',
    published_at: '2026-12-11T12:00:00Z',
    draft: false,
    prerelease: false,
    assets: [
      { name: 'Siegu-Android-debug-0.1.21.apk', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.21/Siegu-Android-debug-0.1.21.apk' },
    ],
  },
  {
    tag_name: 'v0.1.18',
    html_url: 'https://github.com/denzyldick/siegu/releases/tag/v0.1.18',
    published_at: '2026-09-07T14:29:31Z',
    draft: false,
    prerelease: false,
    assets: [],
  },
  {
    tag_name: 'v0.1.17',
    html_url: 'https://github.com/denzyldick/siegu/releases/tag/v0.1.17',
    published_at: '2026-09-04T15:54:38Z',
    draft: false,
    prerelease: false,
    assets: [
      { name: 'Siegu-0.1.17-x64-setup.exe', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.17/Siegu-0.1.17-x64-setup.exe' },
      { name: 'Siegu-0.1.17-x86_64.AppImage', browser_download_url: 'https://github.com/denzyldick/siegu/releases/download/v0.1.17/Siegu-0.1.17-x86_64.AppImage' },
    ],
  },
];

export const ONE_TIME_LINK = 'https://buy.stripe.com/test_oneTimeFake123';

export const test = base.extend({
  page: async ({ page }, use) => {
    // Stub the GitHub API (release assets + stars) so boot never waits on
    // the real network.
    await page.route(/api\.github\.com\/repos\/denzyldick\/siegu\/releases\?per_page=20/, (route) => {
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
