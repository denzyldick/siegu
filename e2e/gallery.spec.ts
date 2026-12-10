import { test, expect, type Page } from '@playwright/test';
import { getFacets, listMedia, type MediaRow } from './helpers';

/**
 * Gallery — library-agnostic behaviour.
 *
 * These specs run against whatever library the web host is serving (the bundled
 * demo seed in one environment, a real 17k-photo library in another), so they
 * derive expectations from the data plane (`list_files` / `search_facets`)
 * instead of hard-coding seed counts. The gallery virtualizes rows, so the DOM
 * only ever renders the cards near the viewport — hence "tiles render" rather
 * than "tiles count equals N".
 */

const TILE = '.media-card-container';

async function openLibrary(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator(TILE).first()).toBeVisible({ timeout: 25_000 });
  await page.waitForTimeout(1500);
}

function isAnalyzed(photo: MediaRow): boolean {
  return (
    (photo.objects != null && Object.keys(photo.objects).length > 0) ||
    photo.aesthetics_score != null ||
    !!photo.caption ||
    (photo.indexed ?? 0) >= 2
  );
}

test.describe('Boot & mode detection', () => {
  test('app boots in webHost mode against the host', async ({ page }) => {
    await page.goto('/');
    // app fetches /session and registers a webHost backend; gallery mounts
    await expect(page.locator(TILE).first()).toBeVisible({
      timeout: 25_000,
    });
    // no crash/console errors
    const pageErrors: string[] = [];
    page.on('pageerror', (e) => pageErrors.push(String(e)));
    await page.waitForTimeout(1500);
    expect(pageErrors.length).toBe(0);
  });
});

test.describe('Gallery — render, pagination and thumbnails', () => {
  test.beforeEach(async ({ page }) => {
    await openLibrary(page);
  });

  test('renders tiles for the first page of the library', async ({ page }) => {
    const firstPage = await listMedia(page);
    test.skip(firstPage.length === 0, 'library is empty');

    await expect(page.locator(TILE).first()).toBeVisible({ timeout: 15_000 });
    expect(await page.locator(TILE).count()).toBeGreaterThan(0);
  });

  test('scrolling asks for the next page instead of stopping after page one', async ({ page }) => {
    const firstPage = await listMedia(page);
    test.skip(firstPage.length === 0, 'library is empty');

    // Guard the regression this once had: the server clamped a page to 25 while
    // the client asked for 100, so the client treated page one as the end of
    // the library. Assert a real follow-up request with offset > 0.
    const offsets = new Set<number>();
    page.on('request', (request) => {
      if (request.method() !== 'POST' || !request.url().endsWith('/rpc')) return;
      try {
        const body = JSON.parse(request.postData() || '{}') as {
          name?: string;
          payload?: { offset?: number };
        };
        if (body.name === 'list_files') offsets.add(body.payload?.offset ?? 0);
      } catch {
        // not a JSON RPC body
      }
    });

    for (let i = 0; i < 20; i++) {
      if ([...offsets].some((offset) => offset > 0)) break;
      await page.mouse.wheel(0, 4000);
      await page.waitForTimeout(700);
    }

    expect([...offsets].some((offset) => offset > 0)).toBe(true);
  });

  test('video tiles show a play indicator', async ({ page }) => {
    const facets = await getFacets(page);
    test.skip((facets?.stats?.videos ?? 0) === 0, 'library has no videos');

    let indicators = 0;
    for (let i = 0; i < 20 && indicators === 0; i++) {
      indicators = await page.locator(`${TILE} .video-indicator`).count();
      if (indicators > 0) break;
      await page.mouse.wheel(0, 4000);
      await page.waitForTimeout(700);
    }
    expect(indicators).toBeGreaterThan(0);
  });

  test('rendered thumbnails decode (no broken images)', async ({ page }) => {
    await page.waitForTimeout(1000);
    await page.mouse.wheel(0, 2000);

    const images = page.locator(`${TILE} img.media-card-img`);
    await expect.poll(() => images.count(), { timeout: 15_000 }).toBeGreaterThan(0);

    // Wait until at least one thumbnail has decoded, so "no broken" is meaningful.
    await expect
      .poll(
        () =>
          images.evaluateAll(
            (els) => els.filter((el) => (el as HTMLImageElement).naturalWidth > 0).length,
          ),
        { timeout: 15_000 },
      )
      .toBeGreaterThan(0);

    const broken = await images.evaluateAll(
      (els) =>
        els.filter((el) => {
          const img = el as HTMLImageElement;
          return img.complete && img.naturalWidth === 0;
        }).length,
    );
    expect(broken).toBe(0);
  });

  test('analyzed photos carry a model-analyzed badge when present', async ({ page }) => {
    // Scan the first pages to decide whether this library has analyzed photos
    // at all (a fresh/real library may have none reachable yet).
    const rows: MediaRow[] = [];
    for (let offset = 0; offset < 300; offset += 100) {
      rows.push(...(await listMedia(page, { offset })));
    }
    test.skip(!rows.some(isAnalyzed), 'no analyzed photos in the first pages of this library');

    let badges = 0;
    for (let i = 0; i < 25 && badges === 0; i++) {
      badges = await page.locator(`${TILE} .ai-badge`).count();
      if (badges > 0) break;
      await page.mouse.wheel(0, 3000);
      await page.waitForTimeout(700);
    }
    expect(badges).toBeGreaterThan(0);
  });
});
