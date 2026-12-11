import { test, expect } from './helpers.js';

test('blog shows the three new switcher posts first', async ({ page }) => {
  await page.goto('/blog.html');
  await expect(page.locator('#download-all-google-photos h2')).toContainText('How to download all your Google Photos');
  await expect(page.locator('#what-happens-if-you-leave-google-photos h2')).toContainText('What happens to your photos if you leave Google Photos');
  await expect(page.locator('#keep-photos-private-without-cloud h2')).toContainText('How to keep your photos private without a cloud');
  await expect(page.locator('body')).toContainText('takeout.google.com');
  await expect(page.locator('body')).toContainText('about 60 days');
  await expect(page.locator('#download-all-google-photos a[href="guide-google-photos.html"]').first()).toBeVisible();
});

test('dutch blog shows the new posts in dutch', async ({ page }) => {
  await page.goto('/nl/blog.html');
  await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
  await expect(page.locator('#download-all-google-photos h2')).toContainText('Zo download je al je Google Photos');
  await expect(page.locator('#what-happens-if-you-leave-google-photos h2')).toContainText("Wat gebeurt er met je foto's als je Google Photos verlaat");
});

test('atom feed lists the three new posts', async ({ page }) => {
  const res = await page.request.get('/feed.xml');
  expect(res.ok()).toBeTruthy();
  const xml = await res.text();
  expect(xml).toContain('blog.html#download-all-google-photos');
  expect(xml).toContain('blog.html#what-happens-if-you-leave-google-photos');
  expect(xml).toContain('blog.html#keep-photos-private-without-cloud');
  expect(xml).toContain('<updated>2026-12-11T00:00:00Z</updated>');
});
