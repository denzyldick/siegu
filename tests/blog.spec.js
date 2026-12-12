import { test, expect } from './helpers.js';

test('blog shows the three new switcher posts first', async ({ page }) => {
  await page.goto('/blog.html');
  await expect(page.locator('#download-all-google-photos h2')).toContainText('How to download all your Google Photos');
  await expect(page.locator('#what-happens-if-you-leave-google-photos h2')).toContainText('What happens to your photos if you leave Google Photos');
  await expect(page.locator('#keep-photos-private-without-cloud h2')).toContainText('How to keep your photos private without a cloud');
  await expect(page.locator('body')).toContainText('takeout.google.com');
  await expect(page.locator('#download-all-google-photos h2 a')).toHaveAttribute('href', 'blog-download-all-google-photos.html');
  await expect(page.locator('#what-happens-if-you-leave-google-photos h2 a')).toHaveAttribute('href', 'blog-what-happens-if-you-leave-google-photos.html');
});

test('blog posts have standalone metadata and conversion links', async ({ page }) => {
  await page.goto('/blog-download-all-google-photos.html');
  await expect(page.locator('h1')).toContainText('How to download all your Google Photos');
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute('href', /blog-download-all-google-photos\.html$/);
  await expect(page.locator('article')).toContainText('50 GB archive size');
  await expect(page.locator('article a[href="guide-google-photos.html"]')).toBeVisible();
  await expect(page.locator('article a[href="download.html"]')).toBeVisible();
});

test('dutch blog shows the new posts in dutch', async ({ page }) => {
  await page.goto('/nl/blog.html');
  await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
  await expect(page.locator('#download-all-google-photos h2')).toContainText('Zo download je al je Google Photos');
  await expect(page.locator('#what-happens-if-you-leave-google-photos h2')).toContainText("Wat gebeurt er met je foto's als je Google Photos verlaat");
  await expect(page.locator('#download-all-google-photos h2 a')).toHaveAttribute('href', 'blog-download-all-google-photos.html');
});

test('atom feed lists the three new posts', async ({ page }) => {
  const res = await page.request.get('/feed.xml');
  expect(res.ok()).toBeTruthy();
  const xml = await res.text();
  expect(xml).toContain('blog-download-all-google-photos.html');
  expect(xml).toContain('blog-what-happens-if-you-leave-google-photos.html');
  expect(xml).toContain('blog-keep-photos-private-without-cloud.html');
  expect(xml).toContain('<updated>2026-12-11T00:00:00Z</updated>');
});
