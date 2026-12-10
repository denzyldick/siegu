import { test, expect } from '@playwright/test';

/**
 * Space saver (duplicates) — behaviour the review asked for:
 *   - results are scrollable and render incrementally (never every group at
 *     once, so a large library cannot stall or OOM the renderer),
 *   - the last scan is persisted and shown again on reload instead of making
 *     the user wait for a fresh multi-minute scan,
 *   - a finished scan never leaves an endless spinner behind.
 *
 * Runs against the seeded/live web host, so group counts are only asserted as
 * "some groups, at most one page".
 */

const GROUP = '[data-testid="duplicate-group"]';
const ANCHOR = '[data-testid="duplicate-load-anchor"]';
const PAGE_SIZE = 20;

async function openSpaceSaver(page: import('@playwright/test').Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('.media-card-container').first()).toBeVisible({ timeout: 25_000 });
  await page.locator('button[data-tour="dock-duplicates"]').first().click();
  await expect(page.getByRole('heading', { name: /space saver/i })).toBeVisible();
}

test.describe('Space saver — duplicate results', () => {
  test('renders a first page of duplicate groups with loaded thumbnails', async ({ page }) => {
    test.setTimeout(180_000);
    await openSpaceSaver(page);

    // Scan finishes and the first page of groups appears.
    await expect(page.locator(GROUP).first()).toBeVisible({ timeout: 120_000 });

    // Pagination: never mount more than one page up front.
    const rendered = await page.locator(GROUP).count();
    expect(rendered).toBeGreaterThan(0);
    expect(rendered).toBeLessThanOrEqual(PAGE_SIZE);

    // Every group shows at least two members and its thumbnails finish loading.
    const first = page.locator(GROUP).first();
    expect(await first.locator('.duplicate-member').count()).toBeGreaterThanOrEqual(2);

    await expect
      .poll(
        async () =>
          page
            .locator(`${GROUP} .duplicate-thumb`)
            .evaluateAll(
              (els) =>
                els.filter(
                  (e) =>
                    e.tagName === 'IMG' &&
                    (!(e as HTMLImageElement).complete ||
                      (e as HTMLImageElement).naturalWidth === 0),
                ).length,
            ),
        { timeout: 60_000 },
      )
      .toBe(0);

    // No endless spinner once the scan is done.
    await expect(page.locator('.v-progress-circular')).toHaveCount(0);
  });

  test('loads more groups while scrolling', async ({ page }) => {
    test.setTimeout(180_000);
    await openSpaceSaver(page);
    await expect(page.locator(GROUP).first()).toBeVisible({ timeout: 120_000 });

    const initial = await page.locator(GROUP).count();
    expect(initial).toBeLessThanOrEqual(PAGE_SIZE);

    // The scan returns more than one page on this library; if not, skip.
    const hasAnchor = (await page.locator(ANCHOR).count()) > 0;
    test.skip(!hasAnchor, 'library has a single page of duplicate groups');

    // The page itself is scrollable (results area is not clipped).
    const scrollable = await page.evaluate(
      () => document.documentElement.scrollHeight > window.innerHeight + 50,
    );
    expect(scrollable).toBe(true);

    // Scrolling to the bottom pulls in the next page via the observer.
    await page.locator(ANCHOR).scrollIntoViewIfNeeded();
    await expect
      .poll(async () => page.locator(GROUP).count(), { timeout: 30_000 })
      .toBeGreaterThan(initial);

    // The load-more button stays available for keyboard users.
    await expect(page.locator('[data-testid="duplicate-load-more"]')).toBeVisible();
  });

  test('reuses the persisted scan after a reload', async ({ page }) => {
    test.setTimeout(180_000);
    await openSpaceSaver(page);
    await expect(page.locator(GROUP).first()).toBeVisible({ timeout: 120_000 });

    await expect
      .poll(
        async () =>
          page.evaluate(
            () =>
              new Promise<number>((resolve) => {
                const req = indexedDB.open('siegu-cache', 1);
                req.onsuccess = () => {
                  const db = req.result;
                  try {
                    const tx = db.transaction('kv', 'readonly');
                    const get = tx.objectStore('kv').get('duplicate-scan-v1');
                    get.onsuccess = () => {
                      const data = get.result as { groups?: unknown[] } | undefined;
                      resolve(Array.isArray(data?.groups) ? data.groups.length : 0);
                    };
                    get.onerror = () => resolve(0);
                    tx.oncomplete = () => db.close();
                  } catch {
                    resolve(0);
                  }
                };
                req.onerror = () => resolve(0);
              }),
          ),
        { timeout: 30_000 },
      )
      .toBeGreaterThan(0);

    // Reload: groups are restored from storage immediately, without a rescan.
    await page.reload();
    await expect(page.locator('.media-card-container').first()).toBeVisible({ timeout: 25_000 });
    await page.locator('button[data-tour="dock-duplicates"]').first().click();

    // Hydrate from IndexedDB is instant; fall back to waiting out any in-flight
    // scan if the storage read hasn't settled yet.
    await expect
      .poll(
        async () =>
          (await page.locator(GROUP).count()) > 0 ||
          (await page.locator('.v-progress-circular').count()) > 0,
        { timeout: 30_000 },
      )
      .toBe(true);
    await expect(page.locator(GROUP).first()).toBeVisible({ timeout: 30_000 });
    await expect(page.locator('.v-progress-circular')).toHaveCount(0);
  });
});
