import { test, expect } from './helpers.js';
import { acceptConsent, dlEvents, hasEvent } from './helpers.js';

test('homepage has a prominent live demo section', async ({ page }) => {
  await page.goto('/');
  const section = page.locator('#demo');
  await expect(section).toBeVisible();
  await expect(section.locator('[data-i18n="demo.title"]')).toHaveText('Take Siegu for a spin');
  await expect(section.locator('[data-i18n="demo.desc"]')).toContainText('46 photos and videos');
  const cta = section.locator('a[data-track="demo_clicked"]');
  await expect(cta).toHaveAttribute('href', 'https://siegu.onrender.com');
  await expect(cta).toHaveAttribute('target', '_blank');
  await expect(cta).toBeVisible();
});

test('demo CTA fires demo_clicked after consent', async ({ page }) => {
  await page.goto('/');
  await acceptConsent(page);
  const cta = page.locator('#demo a[data-track="demo_clicked"]');
  const [popup] = await Promise.all([
    page.waitForEvent('popup', { timeout: 10000 }).catch(() => null),
    cta.click(),
  ]);
  if (popup) await popup.close();
  expect(await hasEvent(page, 'demo_clicked')).toBe(true);
});

test('demo section follows the language switch', async ({ page }) => {
  await page.goto('/');
  await page.locator('#langBtn').click();
  await page.locator('#langMenu [data-lang="nl"]').click();
  await expect(page.locator('#demo [data-i18n="demo.title"]')).toHaveText('Probeer Siegu zelf');
  await expect(page.locator('#demo [data-i18n="demo.cta"]')).toHaveText('Open de live demo');
});
