import { test, expect, acceptConsent, hasEvent, dlEvents } from './helpers.js';

test.describe('waitlist', () => {
  test('macOS pill opens the waitlist with source macos and the right copy', async ({ page }) => {
    await page.goto('/');
    await acceptConsent(page);
    await page.click('.platform-item[data-waitlist-source="macos"]');
    await expect(page.locator('#waitlistModal')).toHaveClass(/open/);
    await expect(page.locator('#waitlistSource')).toHaveValue('macos');
    await expect(page.locator('#waitlistModal h3')).toHaveText(/macOS is coming soon/);
    expect(await hasEvent(page, 'waitlist_opened', { source: 'macos' })).toBe(true);
  });

  test('iOS pill opens the waitlist with source ios and the right copy', async ({ page }) => {
    await page.goto('/');
    await acceptConsent(page);
    await page.click('.platform-item[data-waitlist-source="ios"]');
    await expect(page.locator('#waitlistModal')).toHaveClass(/open/);
    await expect(page.locator('#waitlistSource')).toHaveValue('ios');
    await expect(page.locator('#waitlistModal h3')).toHaveText(/iOS is coming soon/);
    expect(await hasEvent(page, 'waitlist_opened', { source: 'ios' })).toBe(true);
  });

  test('waitlist submit posts to Formspree and shows success', async ({ page }) => {
    await page.goto('/');
    await acceptConsent(page);
    await page.click('.platform-item[data-waitlist-source="ios"]');
    await page.fill('#waitlistModal input[type="email"]', 'test@example.com');
    await page.click('#waitlistModal button[type="submit"]');
    await expect(page.locator('.waitlist-success')).toBeVisible();
    expect(await hasEvent(page, 'form_submitted', { form: 'waitlist', source: 'ios' })).toBe(true);
  });

  test('Apple Photos guide install step points at the macOS waitlist', async ({ page }) => {
    await page.goto('/guide-apple-photos.html');
    await acceptConsent(page);
    await expect(page.getByText('Siegu for Mac is coming soon')).toBeVisible();
    await page.click('a[data-action="open-waitlist"][data-waitlist-source="macos"]');
    await expect(page.locator('#waitlistSource')).toHaveValue('macos');
  });
});

test.describe('tablet nav', () => {
  test('nav icons survive i18n and each link keeps its aria-label', async ({ page }) => {
    await page.goto('/');
    await acceptConsent(page);
    const links = page.locator('.site-header .nav a');
    await expect(links).toHaveCount(6);
    for (const link of await links.all()) {
      await expect(link.locator('.nav-icon')).toHaveCount(1);
      const label = await link.getAttribute('aria-label');
      expect(label && label.length > 0).toBe(true);
    }
  });

  test('at 900px and 1024px the nav is icons-only and never touches the logo', async ({ page }) => {
    for (const width of [900, 1024]) {
      await page.setViewportSize({ width, height: 800 });
      await page.goto('/');
      await acceptConsent(page);
      const nav = page.locator('.site-header .nav');
      await expect(nav).toBeVisible();
      // Text labels are hidden, icons are shown.
      await expect(page.locator('.site-header .nav a > span:not(.nav-icon)').first()).toBeHidden();
      await expect(page.locator('.site-header .nav .nav-icon').first()).toBeVisible();
      // Logo and nav bounding boxes must not intersect.
      const overlap = await page.evaluate(() => {
        const brand = document.querySelector('.site-header .brand').getBoundingClientRect();
        const navEl = document.querySelector('.site-header .nav').getBoundingClientRect();
        return !(brand.right <= navEl.left || navEl.right <= brand.left);
      });
      expect(overlap).toBe(false);
      // The header itself must fit: brand on the left, actions on the
      // right, nothing spilling past the viewport edge. (Document-level
      // overflow is not asserted: feature-card reveal transforms widen the
      // page transiently before the cards animate in.)
      const headerFits = await page.evaluate(() => {
        const brand = document.querySelector('.site-header .brand').getBoundingClientRect();
        const actions = document.querySelector('.site-header .header-actions').getBoundingClientRect();
        return brand.left >= 0 && actions.right <= window.innerWidth + 1;
      });
      expect(headerFits).toBe(true);
    }
  });

  test('at 768px and 820px the hamburger takes over', async ({ page }) => {
    for (const width of [768, 820]) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto('/');
      await expect(page.locator('.site-header .nav')).toBeHidden();
      await expect(page.locator('#menuBtn')).toBeVisible();
      await page.click('#menuBtn');
      await expect(page.locator('#navOverlay')).toHaveClass(/open/);
      await expect(page.locator('#navOverlay .nav a').first()).toBeVisible();
    }
  });
});

test.describe('analytics consent', () => {
  test('no tracker loads before consent; events flow after accepting', async ({ page }) => {
    await page.goto('/');
    expect(await page.evaluate(() => typeof window.gtag)).toBe('undefined');
    expect(await page.evaluate(() => typeof window.dataLayer)).toBe('undefined');
    await acceptConsent(page);
    expect(await page.evaluate(() => typeof window.gtag)).toBe('function');
    await page.click('.platform-item[data-dl-key="windows"]');
    expect(await hasEvent(page, 'platform_clicked', { platform: 'windows' })).toBe(true);
    expect(await hasEvent(page, 'download_dialog_opened', { platform: 'windows' })).toBe(true);
  });

  test('declining consent loads no tracker and fires no events', async ({ page }) => {
    await page.goto('/');
    await page.click('[data-consent="decline"]');
    await page.waitForTimeout(500);
    expect(await page.evaluate(() => typeof window.gtag)).toBe('undefined');
    expect(await page.evaluate(() => typeof window.dataLayer)).toBe('undefined');
    await page.click('.platform-item[data-dl-key="windows"]');
    expect(await dlEvents(page)).toEqual([]);
  });
});
