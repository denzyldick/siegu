import { test, expect } from './helpers.js';

const SHOTS = ['library', 'collections', 'search', 'people', 'devices', 'map', 'viewer', 'spacesaver'];

test('homepage showcase shows the fresh gallery shot', async ({ page }) => {
  await page.goto('/');
  const img = page.locator('.showcase-frame img');
  await expect(img).toHaveAttribute('src', 'shots/library.webp');
  await expect(img).toHaveAttribute('alt', 'Siegu photo library');
  await expect(img).toBeVisible();
  await expect.poll(async () => await img.evaluate((el) => el.complete && el.naturalWidth > 0)).toBe(true);
});

test('hero carousel loads the fresh slides', async ({ page }) => {
  await page.goto('/');
  await page.waitForSelector('.hero-bg-slide', { timeout: 15000 });
  const count = await page.locator('.hero-bg-slide').count();
  expect(count).toBe(8);
  for (const name of SHOTS) {
    const res = await page.request.get(`/shots/${name}.webp`);
    expect(res.status(), `${name}.webp`).toBe(200);
  }
  // old shots are gone
  for (const old of ['shots/banner.webp', 'banner.webp', 'screenshot.png', 'logo.svg']) {
    const res = await page.request.get(`/${old}`);
    expect(res.status(), old).toBe(404);
  }
});

test('new logo assets serve', async ({ page }) => {
  for (const asset of ['social-card.jpg', 'apple-touch-icon.png']) {
    const res = await page.request.get(`/${asset}`);
    expect(res.status(), asset).toBe(200);
    expect((await res.body()).length, asset).toBeGreaterThan(10000);
  }
  await page.goto('/');
  const touch = await page.locator('link[rel="apple-touch-icon"]').getAttribute('href');
  expect(touch).toBe('apple-touch-icon.png');
});

test('slides.json lists the people slide, not the banner', async ({ page }) => {
  const res = await page.request.get('/slides.json');
  expect(res.status()).toBe(200);
  const json = await res.json();
  const srcs = json.slides.map((s) => s.src);
  expect(srcs).toContain('shots/people.webp');
  expect(srcs).not.toContain('shots/banner.webp');
  expect(srcs).toHaveLength(8);
});
