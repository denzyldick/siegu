import { test, expect } from './helpers.js';

test('downloads use the newest published asset available per platform', async ({ page }) => {
  await page.goto('/download.html');

  await expect(page.locator('#dlPageGrid .dl-opt[data-platform="windows"]'))
    .toHaveAttribute('href', 'https://github.com/denzyldick/siegu/releases/download/v0.1.17/Siegu-0.1.17-x64-setup.exe');
  await expect(page.locator('#dlPageGrid .dl-opt[data-platform="linux"]'))
    .toHaveAttribute('href', 'https://github.com/denzyldick/siegu/releases/download/v0.1.17/Siegu-0.1.17-x86_64.AppImage');

  const android = page.locator('#dlPageGrid .dl-opt[data-platform="android"]');
  await expect(android).toHaveAttribute('href', 'https://github.com/denzyldick/siegu/releases/download/v0.1.21/Siegu-Android-debug-0.1.21.apk');
  await expect(android).toContainText('Debug build');
});

test('download options link to the releases list when no installer is available', async ({ page }) => {
  await page.route(/api\.github\.com\/repos\/denzyldick\/siegu\/releases\?per_page=20/, (route) => {
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' });
  });
  await page.goto('/download.html');

  const windows = page.locator('#dlPageGrid .dl-opt[data-track="download_windows"]');
  await expect(windows).toHaveAttribute('href', 'https://github.com/denzyldick/siegu/releases');
  await expect(windows).toContainText('Browse releases');
  await expect(windows).not.toHaveAttribute('data-platform', 'windows');
});

test.describe('download page without JavaScript', () => {
  test.use({ javaScriptEnabled: false });

  test('static fallbacks link to the releases list', async ({ page }) => {
    await page.goto('/download.html');

    await expect(page.locator('.dl-fallback a[href="https://github.com/denzyldick/siegu/releases"]'))
      .toHaveCount(3);
    await expect(page.locator('[data-i18n="download.release_fallback_note"]'))
      .toContainText('browse all releases');
  });
});
