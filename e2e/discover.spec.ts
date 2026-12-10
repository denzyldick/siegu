import { test, expect } from '@playwright/test';

/**
 * Discover dropdown (the search field's landing panel). Regression coverage for
 * the review items:
 *   - "Your library at a glance" tiles must not overflow their cards,
 *   - discover thumbnails must actually load (stored bytes first, media seam
 *     fallback second),
 *   - tapping a "Videos worth watching" card must open the video, even in the
 *     webHost build where `convertFileSrc` does not exist.
 *
 * Runs against the live web host library, so it only asserts shapes/behaviour
 * that hold for any non-empty library (never specific counts or tags).
 */

async function openDiscover(page: import('@playwright/test').Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('.media-card-container').first()).toBeVisible({ timeout: 25_000 });
  await page.locator('.search-field').first().click();
  await expect(page.locator('.search-dropdown')).toBeVisible({ timeout: 10_000 });
}

test.describe('Discover dropdown', () => {
  test('glance tiles keep their counts inside the card bounds', async ({ page }) => {
    await openDiscover(page);
    const cards = page.locator('.search-dropdown .magic-card');
    await expect(cards.first()).toBeVisible();

    const overflowing = await cards.evaluateAll((els) =>
      els
        .filter((el) => (el as HTMLElement).clientWidth > 0)
        .filter((el) => el.scrollWidth > el.clientWidth + 1)
        .map((el) => ({
          text: (el.textContent ?? '').replace(/\s+/g, ' ').trim(),
          scrollWidth: el.scrollWidth,
          clientWidth: el.clientWidth,
        })),
    );
    expect(overflowing).toEqual([]);
  });

  test('best-shot and place thumbnails load', async ({ page }) => {
    await openDiscover(page);

    // Stored thumbnails render synchronously (base64) in the best-shots rail.
    const best = page.locator('.search-dropdown .best-card img');
    await expect(best.first()).toBeVisible({ timeout: 15_000 });
    await expect
      .poll(
        async () =>
          best.evaluateAll(
            (els) =>
              els.filter(
                (e) =>
                  !(e as HTMLImageElement).complete || (e as HTMLImageElement).naturalWidth === 0,
              ).length,
          ),
        { timeout: 30_000 },
      )
      .toBe(0);

    // Places resolve through the media seam once their rail scrolls into view.
    const placesSection = page
      .locator('.search-dropdown .discover-section')
      .filter({ hasText: /locations/i })
      .first();
    const hasPlaces = await placesSection
      .waitFor({ state: 'visible', timeout: 15_000 })
      .then(() => true)
      .catch(() => false);
    test.skip(!hasPlaces, 'no location facets in this library');

    const placeImgs = placesSection.locator('.place-card img');
    await expect(placeImgs.first()).toBeVisible({ timeout: 20_000 });
    // The first visible card must decode.
    await expect
      .poll(
        async () =>
          placeImgs.first().evaluate((e) => {
            const img = e as HTMLImageElement;
            return img.complete && img.naturalWidth > 0;
          }),
        { timeout: 40_000 },
      )
      .toBe(true);

    // Scroll the horizontal rail so the far cards enter the viewport (they are
    // lazily decoded, so off-screen cards have no src yet by design).
    const rail = placesSection.locator('.rail').first();
    await rail.evaluate((el) => {
      el.scrollLeft = el.scrollWidth;
    });
    await expect
      .poll(
        async () =>
          placeImgs.last().evaluate((e) => {
            const img = e as HTMLImageElement;
            return img.complete && img.naturalWidth > 0;
          }),
        { timeout: 40_000 },
      )
      .toBe(true);
  });

  test('clicking a video worth watching opens the media', async ({ page }) => {
    await openDiscover(page);

    const section = page
      .locator('.search-dropdown .discover-section')
      .filter({ hasText: /videos worth watching/i })
      .first();
    const hasSection = await section
      .waitFor({ state: 'visible', timeout: 15_000 })
      .then(() => true)
      .catch(() => false);
    test.skip(!hasSection, 'no video facets in this library');
    await section.scrollIntoViewIfNeeded();

    const card = section.locator('.best-card').first();
    await expect(card).toBeVisible();

    const [popup] = await Promise.all([
      page.waitForEvent('popup', { timeout: 20_000 }),
      card.click(),
    ]);
    // The resolver opens the original through the media seam: /media/<id>.
    await expect.poll(() => popup.url(), { timeout: 15_000 }).toMatch(/\/media\/[^/]+/);
    await popup.close();
  });
});
