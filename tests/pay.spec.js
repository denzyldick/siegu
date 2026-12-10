import { test, expect, acceptConsent, hasEvent, ONE_TIME_LINK } from './helpers.js';

// These tests need the CONFIGURED build: STRIPE_ONE_TIME_PAYMENT_LINK set to
// a test-mode link, so the pay step is visible. Run against the unconfigured
// build and they fail by design (see pay-unconfigured.spec.js).
test.describe('download pay step (configured build)', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await acceptConsent(page);
  });

  test('dialog opens on the pay step, grid hidden, pay_viewed fires', async ({ page }) => {
    await page.click('.header-actions a[data-track="cta_get_started"]');
    const dialog = page.locator('#downloadModal');
    await expect(dialog).toHaveClass(/open/);
    await expect(page.locator('#dlPay')).toBeVisible();
    await expect(page.locator('#dlGrid')).toBeHidden();
    expect(await hasEvent(page, 'pay_viewed', { context: 'dialog' })).toBe(true);
    expect(await hasEvent(page, 'download_dialog_opened')).toBe(true);
  });

  test('amount selection updates the Pay button and fires pay_amount_selected', async ({ page }) => {
    await page.click('.header-actions a[data-track="cta_get_started"]');
    const payBtn = page.locator('[data-pay-btn]');
    await expect(payBtn).toHaveText(/Pay \$10/);
    await expect(payBtn).toHaveAttribute('href', ONE_TIME_LINK);

    await page.click('.dl-amount[data-amount="25"]');
    await expect(payBtn).toHaveText(/Pay \$25/);
    expect(await hasEvent(page, 'pay_amount_selected', { amount: 25 })).toBe(true);

    await page.click('.dl-amount[data-amount="5"]');
    await expect(payBtn).toHaveText(/Pay \$5/);

    await page.fill('[data-custom-amount]', '7');
    await page.locator('[data-custom-amount]').blur();
    await expect(payBtn).toHaveText(/Pay \$7/);
    expect(await hasEvent(page, 'pay_amount_selected', { amount: 7 })).toBe(true);
  });

  test('Pay click fires pay_started', async ({ page }) => {
    await page.click('.header-actions a[data-track="cta_get_started"]');
    const payBtn = page.locator('[data-pay-btn]');
    const [popup] = await Promise.all([
      page.waitForEvent('popup'),
      payBtn.click(),
    ]);
    await popup.close();
    expect(await hasEvent(page, 'pay_started', { amount: 10, currency: 'USD', value: 10 })).toBe(true);
  });

  test('free download path shows the grid and fires free_download_chosen', async ({ page }) => {
    await page.click('.header-actions a[data-track="cta_get_started"]');
    await page.click('[data-free-btn]');
    await expect(page.locator('#dlPay')).toBeHidden();
    await expect(page.locator('#dlGrid')).toBeVisible();
    expect(await hasEvent(page, 'free_download_chosen')).toBe(true);

    // The grid links resolve to the stubbed release assets.
    const win = page.locator('.dl-opt[data-platform="windows"]');
    await expect(win).toHaveAttribute('href', /Siegu-0.1\.21-x64-setup\.exe$/);
    await expect(page.locator('.dl-opt[data-platform="linux"]')).toHaveAttribute('href', /\.AppImage$/);
    await expect(page.locator('.dl-opt[data-platform="android"]')).toHaveAttribute('href', /\.apk$/);
  });

  test('platform pill is remembered and highlighted after the free path', async ({ page }) => {
    await page.click('.platform-item[data-dl-key="windows"]');
    await expect(page.locator('#dlPay')).toBeVisible();
    await page.click('[data-free-btn]');
    await expect(page.locator('.dl-opt[data-platform="windows"]')).toHaveClass(/dl-hl/);
  });

  test('macOS and iOS options in the dialog open the waitlist with the right source', async ({ page }) => {
    await page.click('.header-actions a[data-track="cta_get_started"]');
    await page.click('[data-free-btn]');
    await page.click('.dl-opt[data-waitlist-source="macos"]');
    await expect(page.locator('#waitlistModal')).toHaveClass(/open/);
    await expect(page.locator('#waitlistSource')).toHaveValue('macos');
    await expect(page.locator('#waitlistModal h3')).toHaveText(/macOS is coming soon/);
    expect(await hasEvent(page, 'waitlist_opened', { source: 'macos' })).toBe(true);
    await page.click('#waitlistClose');

    await page.click('.dl-opt[data-waitlist-source="ios"]');
    await expect(page.locator('#waitlistSource')).toHaveValue('ios');
    await expect(page.locator('#waitlistModal h3')).toHaveText(/iOS is coming soon/);
    expect(await hasEvent(page, 'waitlist_opened', { source: 'ios' })).toBe(true);
  });

  test('download page shows the pay step first, then the grid', async ({ page }) => {
    await page.goto('/download.html');
    await expect(page.locator('#dlPagePay')).toBeVisible();
    await expect(page.locator('#dlPageGrid')).toBeHidden();
    expect(await hasEvent(page, 'pay_viewed', { context: 'page' })).toBe(true);
    await page.click('#dlPagePay [data-free-btn]');
    await expect(page.locator('#dlPagePay')).toBeHidden();
    await expect(page.locator('#dlPageGrid')).toBeVisible();
  });
});
