import { test, expect, acceptConsent, hasEvent } from './helpers.js';

// These tests need the UNCONFIGURED build: no STRIPE_ONE_TIME_PAYMENT_LINK,
// so the pay step must be gone entirely and the free download is the only
// path. Run them after rebuilding without the link.
test.describe('download pay step (unconfigured build)', () => {
  test('dialog opens straight on the platform grid, no pay step', async ({ page }) => {
    await page.goto('/');
    await acceptConsent(page);
    await page.click('.header-actions a[data-track="cta_get_started"]');
    await expect(page.locator('#dlPay')).toHaveCount(0);
    await expect(page.locator('#dlGrid')).toBeVisible();
    expect(await hasEvent(page, 'pay_viewed')).toBe(false);
    const win = page.locator('.dl-opt[data-platform="windows"]');
    await expect(win).toHaveAttribute('href', /Siegu-0.1\.21-x64-setup\.exe$/);
  });

  test('download page shows the grid directly, no pay step', async ({ page }) => {
    await page.goto('/download.html');
    await acceptConsent(page);
    await expect(page.locator('#dlPagePay')).toHaveCount(0);
    await expect(page.locator('#dlPageGrid')).toBeVisible();
    expect(await hasEvent(page, 'pay_viewed')).toBe(false);
  });
});
