import { test, expect, type Page } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { getFacets, isVideoPath, listMedia, rpc } from './helpers';

/**
 * Proves model-generated metadata surfaces in the MediaViewer: BLIP caption,
 * YOLO/CLIP object tags (AI Insights) and OCR recognized text.
 *
 * Library-agnostic: a model-enriched photo is located through the data plane
 * (tags/OCR) and opened via search, instead of assuming the first N grid tiles
 * carry AI data. Aesthetic/caption/OCR assertions skip when the served library
 * has none.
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
  await page.waitForTimeout(350);
  await input.press('Enter');
}

async function openInfoDrawer(page: Page, tileSelector = TILE): Promise<void> {
  const tile = page.locator(tileSelector).first();
  // The virtual scroller can place cards outside the viewport; dispatch the
  // click the card listens for rather than relying on pointer hit-testing.
  await tile.waitFor({ state: 'attached', timeout: 15_000 });
  await tile.dispatchEvent('click');
  await page.waitForTimeout(1500);
  await page.keyboard.press('i'); // toggles the info drawer
}

const CONFIG_DIR = process.env.SIEGU_E2E_CONFIG_DIR || join(homedir(), '.config/io.denzyl.siegu');
const DB_PATH = join(CONFIG_DIR, 'siegu.db');

/** Find a local OCR photo id and a distinctive search token (best effort). */
function findOcrFromDb(): { id: string; token: string } | null {
  if (!existsSync(DB_PATH)) return null;
  try {
    const out = execFileSync(
      'sqlite3',
      [
        '-separator',
        '|',
        DB_PATH,
        'SELECT o.photo_id, o.text FROM ocr o JOIN photo p ON p.id = o.photo_id ' +
          "WHERE p.location NOT LIKE '%.mp4' AND p.location NOT LIKE '%.mov' " +
          "AND p.location NOT LIKE '%.webm' AND p.location NOT LIKE '%.mkv' " +
          'LIMIT 500;',
      ],
      { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] },
    );
    for (const line of out.split('\n')) {
      const [id, ...rest] = line.split('|');
      const text = rest.join('|');
      if (!id || !text) continue;
      const token = text.split(/\s+/).find((word) => /^[A-Za-z0-9]{4,}$/.test(word));
      if (token) return { id, token };
    }
  } catch {
    // sqlite3 missing / remote host — fall back to RPC sampling
  }
  return null;
}

test.describe('MediaViewer — AI generated metadata in the UI', () => {
  test.beforeEach(async ({ page }) => {
    await openLibrary(page);
  });

  test('AI Insights tags render in the info drawer', async ({ page }) => {
    const facets = await getFacets(page);
    const tag = facets?.tags?.find((entry) => entry.count > 0);
    test.skip(!tag, 'library has no tagged photos');

    await search(page, tag!.name);
    await openInfoDrawer(page);

    const drawer = page.locator('.v-navigation-drawer');
    await expect(drawer.getByText('AI Insights', { exact: true })).toBeVisible();
    await expect(drawer.locator('.v-progress-linear').first()).toBeVisible({
      timeout: 10_000,
    });

    // Captions are optional (a real library may not have BLIP captions).
    if ((await drawer.getByText('AI Caption', { exact: true }).count()) > 0) {
      const caption = await drawer.locator('.font-italic').first().textContent();
      expect((caption || '').trim().length).toBeGreaterThan(0);
    }
  });

  test('OCR recognized text renders for a photo that has OCR', async ({ page }) => {
    const facets = await getFacets(page);
    test.skip((facets?.stats?.ocr_photos ?? 0) === 0, 'library has no OCR text');

    let target = findOcrFromDb();
    if (!target) {
      // Remote host: sample the first pages through the data plane instead.
      const ids: string[] = [];
      for (let offset = 0; offset < 300; offset += 100) {
        ids.push(
          ...(await listMedia(page, { offset }))
            .filter((photo) => !isVideoPath(photo.location))
            .map((photo) => photo.id),
        );
      }
      for (const id of ids) {
        const res = await rpc<string>(page, 'get_photo_ocr', { id });
        const text = typeof res.result === 'string' ? res.result : '';
        const token = text.split(/\s+/).find((word) => /^[A-Za-z0-9]{4,}$/.test(word));
        if (token) {
          target = { id, token };
          break;
        }
      }
    }
    test.skip(!target, 'no OCR text reachable from this host');

    await search(page, target!.token);
    await openInfoDrawer(page, `${TILE}[data-photo-id="${target!.id}"]`);

    const drawer = page.locator('.v-navigation-drawer');
    await expect(drawer.getByText('Recognized text', { exact: true })).toBeVisible({
      timeout: 15_000,
    });
    const ocrText = await drawer.locator('.ocr-text').first().textContent();
    expect((ocrText || '').trim().length).toBeGreaterThan(0);
  });

  test('aesthetics scores are exposed when the library has them', async ({ page }) => {
    const photos = await listMedia(page);
    expect(photos.length).toBeGreaterThan(0);

    const scored = photos.filter((photo) => photo.aesthetics_score != null);
    test.skip(scored.length === 0, 'no aesthetics scores in the first page of this library');
    for (const photo of scored) {
      expect(Number.isFinite(photo.aesthetics_score)).toBe(true);
    }
  });
});
