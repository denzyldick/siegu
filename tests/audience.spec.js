// Round 2 spot checks: Family and Photographer pages, the Takeout note,
// and the tablet nav still holding. Runs against the built dist/ (see
// playwright.config.js); the Formspree and GitHub release calls are stubbed
// in helpers.js.
import { test, expect, acceptConsent, hasEvent } from './helpers.js';

test('family page renders and its CTA opens the waitlist with source family', async ({ page }) => {
  await page.goto('/family.html');
  await expect(page.locator('h1')).toContainText('One plan. The whole household. No cloud.');
  await expect(page.locator('body')).toContainText('$23.99 a month');
  await expect(page.locator('body')).not.toContainText('$18');
  const cta = page.locator('[data-action="open-waitlist"][data-waitlist-source="family"]');
  await expect(cta).toBeVisible();
  await cta.click();
  await expect(page.locator('#waitlistModal')).toHaveClass(/open/);
  await expect(page.locator('#waitlistSource')).toHaveValue('family');
  await expect(page.locator('#waitlistModal h3')).toContainText('early');
});

test('photographer page renders and its CTA opens the waitlist with source photographer', async ({ page }) => {
  await page.goto('/photographers.html');
  await expect(page.locator('h1')).toContainText('Your library. Your clients. No cloud in between.');
  await expect(page.locator('body')).toContainText('Coming soon');
  await expect(page.locator('body')).not.toContainText('$18');
  const cta = page.locator('[data-action="open-waitlist"][data-waitlist-source="photographer"]');
  await expect(cta).toBeVisible();
  await acceptConsent(page);
  await cta.click();
  await expect(page.locator('#waitlistModal')).toHaveClass(/open/);
  await expect(page.locator('#waitlistSource')).toHaveValue('photographer');
  await expect(page.locator('#waitlistModal h3')).toContainText('photographer plan is coming soon');
  expect(await hasEvent(page, 'waitlist_opened', { source: 'photographer' })).toBe(true);
});

test('dutch family page renders in dutch', async ({ page }) => {
  await page.goto('/nl/family.html');
  await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
  await expect(page.locator('h1')).toContainText('Eén plan. Het hele gezin. Geen cloud.');
  await expect(page.locator('body')).toContainText('Tot 6 leden');
});

test('google photos guide carries the takeout date note', async ({ page }) => {
  await page.goto('/guide-google-photos.html');
  await expect(page.locator('body')).toContainText('Heads up: Takeout dates can be off.');
  await expect(page.locator('body')).toContainText("That is how Google's export works, not something Siegu does.");
});

test('apple photos compare renders with the verified facts', async ({ page }) => {
  await page.goto('/compare-apple-photos.html');
  await expect(page.locator('h1')).toContainText('Siegu vs Apple Photos');
  await expect(page.locator('body')).toContainText('5 GB, shared with backups and files');
  await expect(page.locator('body')).toContainText('iCloud+ from $0.99/mo for 50 GB');
  await expect(page.locator('body')).toContainText('no Android app');
  await expect(page.locator('a[href="guide-apple-photos.html"]').first()).toBeVisible();
});

test('google photos alternative page renders and links the guide and comparison', async ({ page }) => {
  await page.goto('/google-photos-alternative.html');
  await expect(page.locator('h1')).toContainText('A Google Photos alternative with no cloud');
  await expect(page.locator('body')).toContainText('June 2021');
  await expect(page.locator('body')).toContainText('The 15 GB wall.');
  await expect(page.locator('body')).toContainText('No storage limit.');
  await expect(page.locator('a[href="guide-google-photos.html"]').first()).toBeVisible();
  await expect(page.locator('a[href="compare.html"]').first()).toBeVisible();
});

test('dutch apple compare renders in dutch', async ({ page }) => {
  await page.goto('/nl/compare-apple-photos.html');
  await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
  await expect(page.locator('h1')).toContainText('Siegu vs Apple Photos');
  await expect(page.locator('body')).toContainText('5 GB, gedeeld met back-ups en bestanden');
});

test('tablet nav still holds at 900px', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await page.goto('/');
  await acceptConsent(page);
  const headerFits = await page.evaluate(() => {
    const brand = document.querySelector('.site-header .brand').getBoundingClientRect();
    const actions = document.querySelector('.site-header .header-actions').getBoundingClientRect();
    return brand.left >= 0 && actions.right <= window.innerWidth + 1;
  });
  expect(headerFits).toBe(true);
});
