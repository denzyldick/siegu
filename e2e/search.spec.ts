import { test, expect, type Page } from '@playwright/test';
import { getFacets } from './helpers';

/**
 * Search & facets: proves model-derived data is searchable through the UI.
 *
 * Library-agnostic: the search term and the rails asserted are taken from the
 * `search_facets` data plane, so the same spec passes against the bundled demo
 * seed and against a real library with different tags/people.
 */

const TILE = '.media-card-container';

async function openLibrary(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator(TILE).first()).toBeVisible({ timeout: 25_000 });
  await page.waitForTimeout(1500);
}

async function search(page: Page, term: string): Promise<void> {
  const input = page.locator('.search-input');
  await input.fill(term);
  // The input debounces for 100ms before committing the term; pressing Enter
  // sooner would run the previous query.
  await page.waitForTimeout(350);
  await input.press('Enter');
}

test.describe('Search — model data is searchable & facet-able', () => {
  test.beforeEach(async ({ page }) => {
    await openLibrary(page);
  });

  test('searching a library tag filters the gallery', async ({ page }) => {
    const facets = await getFacets(page);
    const tag = facets?.tags?.find((entry) => entry.count > 0);
    test.skip(!tag, 'library has no searchable tags');

    await search(page, tag!.name);

    await expect.poll(() => page.locator(TILE).count(), { timeout: 20_000 }).toBeGreaterThan(0);
    expect(await page.locator('.search-input').inputValue()).toBe(tag!.name);
  });

  test('a query with no matches shows the empty state', async ({ page }) => {
    await search(page, 'zzzz-no-such-photo-zzzz');

    await expect(page.getByText(/no results found/i)).toBeVisible({
      timeout: 20_000,
    });
    await expect(page.locator(TILE)).toHaveCount(0);
  });

  test('facets dropdown opens with magic tiles and data-backed rails', async ({ page }) => {
    const facets = await getFacets(page);

    await page.locator('.search-field').click();
    const dropdown = page.locator('.search-dropdown');
    await expect(dropdown).toBeVisible({ timeout: 10_000 });

    // Facets arrive asynchronously; until then the dropdown shows a skeleton.
    await expect(dropdown.locator('.magic-card').first()).toBeVisible({
      timeout: 15_000,
    });
    const text = ((await dropdown.textContent()) || '').toLowerCase();

    // The magic tiles always render, independent of library contents.
    expect(text).toContain('faces');
    expect(text).toContain('papers');
    expect(text).toContain('surprise me');

    // Rails render only when the data plane has rows for them.
    if (facets?.tags?.length) expect(text).toContain('tags');
    if (facets?.people?.length) expect(text).toContain('people');
    if (facets?.locations?.length) expect(text).toContain('locations');
    if (facets?.best_photos?.length) expect(text).toContain('best shots');
    if (facets?.videos_worth_watching?.length) expect(text).toContain('videos worth watching');
    if (facets?.papers?.length) expect(text).toContain('papers & screenshots');
  });
});
