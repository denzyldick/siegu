import { test, expect, type Page } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { rpc, SELECTORS } from './helpers';

/**
 * Person-based live sharing (issue #17, paid tier) + face-crop thumbnails.
 *
 * The People tile used to dead-end: it only toggled a panel that was already
 * on screen, so named people (and the “Share this person” menu) were
 * unreachable. These tests pin the fixed path: Collections → People → person →
 * dots → Share this person.
 *
 * Tier is toggled through the same `save_config` RPC the verify flow uses and
 * restored afterwards. A recipient device is seeded directly into the local
 * `peer_device` table (there is no RPC to pair a device in a browser test);
 * the test is skipped when that table can’t be reached, e.g. a remote host.
 */

const CONFIG_DIR = process.env.SIEGU_E2E_CONFIG_DIR || join(homedir(), '.config/io.denzyl.siegu');
const DB_PATH = join(CONFIG_DIR, 'siegu.db');
const DEVICE_ID = 'e2e-person-share-device';
const DEVICE_NAME = 'E2E Test Laptop';

let priorTier: string | null = null;

function dbReady(): boolean {
  return existsSync(DB_PATH);
}

function sqlite(sql: string): void {
  execFileSync('sqlite3', [DB_PATH, sql], { stdio: 'ignore' });
}

function seedDevice(): void {
  sqlite(
    `INSERT OR REPLACE INTO peer_device(device_id, name, ip, port, device_type, os, models_enabled, protocol_version, storage_used, storage_capacity, last_seen, photo_count, video_count) ` +
      `VALUES ('${DEVICE_ID}', '${DEVICE_NAME}', '127.0.0.1', 0, 'desktop', 'linux', '[]', 2, 0, 0, datetime('now'), 0, 0);`,
  );
}

function cleanupDb(): void {
  if (!dbReady()) return;
  sqlite(
    `DELETE FROM person_share_pending WHERE share_id IN (SELECT id FROM shared_scope WHERE recipient_device_id = '${DEVICE_ID}');` +
      `DELETE FROM shared_scope WHERE recipient_device_id = '${DEVICE_ID}';` +
      `DELETE FROM peer_device WHERE device_id = '${DEVICE_ID}';`,
  );
}

function parseResult<T>(res: { result?: T | string }): T {
  const raw = res.result;
  return (typeof raw === 'string' ? JSON.parse(raw) : raw) as T;
}

async function setTier(page: Page, tier: string): Promise<void> {
  if (priorTier === null) {
    const config = await rpc<Record<string, string>>(page, 'get_config');
    priorTier = parseResult<Record<string, string>>(config)?.tier ?? '';
  }
  const saved = await rpc(page, 'save_config', { key: 'tier', value: tier });
  expect(saved.ok).toBe(true);
}

async function openPeopleOverview(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('.media-card-container').first()).toBeVisible({ timeout: 25_000 });
  await page.locator(SELECTORS.collectionsBtn).first().click();

  const peopleTile = page.locator('.collection-tile', { hasText: 'People' }).first();
  await expect(peopleTile).toBeVisible({ timeout: 15_000 });
  await peopleTile.click();

  // Section overview: grids of named people replace the top-level tiles.
  await expect(page.locator('.collection-tile').first()).toBeVisible({ timeout: 15_000 });
}

async function openFirstPerson(page: Page): Promise<void> {
  await openPeopleOverview(page);
  await page.locator('.collection-tile').first().click();

  // Only a person page (kind === 'person') renders the dots menu with the
  // manage/share entries.
  await expect(page.locator('button:has(.mdi-dots-vertical)').first()).toBeVisible({
    timeout: 15_000,
  });
}

async function openShareDialog(page: Page): Promise<void> {
  await openFirstPerson(page);
  await page.locator('button:has(.mdi-dots-vertical)').first().click();
  await page.getByText('Share this person', { exact: true }).click();
  await expect(page.locator('.v-dialog.v-overlay--active')).toBeVisible({ timeout: 15_000 });
}

/** Visible dialog overlay (Vuetify puts `v-dialog` on the active overlay). */
const DIALOG = '.v-dialog.v-overlay--active';

test.describe('People — navigation and face crops', () => {
  test('People tile opens the named-people overview', async ({ page }) => {
    const people = parseResult<Array<{ name: string }>>(await rpc(page, 'get_people'));
    test.skip(people.length === 0, 'no named people in this library');

    await openPeopleOverview(page);

    // The overview shows one tile per named person, so “nothing happens” is
    // impossible: the tile count matches the data plane.
    const tiles = await page.locator('.collection-tile').count();
    expect(tiles).toBeGreaterThan(0);
    await expect(page.getByRole('heading', { name: 'People' })).toBeVisible();
  });

  test('New Faces thumbnails render real face crops', async ({ page }) => {
    const unnamed = parseResult<unknown[]>(await rpc(page, 'get_unnamed_faces'));
    test.skip(unnamed.length === 0, 'no unnamed faces in this library');

    await openPeopleOverview(page);

    // Vuetify v-img is lazy: scroll the card in so the IntersectionObserver
    // materializes the <img>.
    const card = page.locator('.people-manage-panel .unnamed-card-reimagined').first();
    await card.scrollIntoViewIfNeeded();

    const firstImg = card.locator('.v-img img').first();
    await expect(firstImg).toBeVisible({ timeout: 15_000 });
    await expect
      .poll(() => firstImg.evaluate((img) => (img as HTMLImageElement).naturalWidth), {
        timeout: 15_000,
      })
      .toBeGreaterThan(0);
  });

  test('cluster dialog thumbnails render real face crops', async ({ page }) => {
    const unnamed = parseResult<unknown[]>(await rpc(page, 'get_unnamed_faces'));
    test.skip(unnamed.length === 0, 'no unnamed faces in this library');

    await openPeopleOverview(page);
    await page
      .locator('.people-manage-panel .unnamed-card-reimagined .image-wrapper')
      .first()
      .click();

    const dialog = page.locator(DIALOG);
    await expect(dialog).toBeVisible({ timeout: 15_000 });
    await expect(dialog.getByText('Grouped Faces')).toBeVisible();

    const faceCard = dialog.locator('.group-face-card').first();
    await faceCard.scrollIntoViewIfNeeded();
    const faceImg = faceCard.locator('.v-img img').first();
    await expect(faceImg).toBeVisible({ timeout: 15_000 });
    await expect
      .poll(() => faceImg.evaluate((img) => (img as HTMLImageElement).naturalWidth), {
        timeout: 15_000,
      })
      .toBeGreaterThan(0);
  });
});

test.describe('People — person sharing (issue #17)', () => {
  test.afterEach(async ({ page }) => {
    try {
      cleanupDb();
    } catch {
      // best effort; remote host / missing sqlite3
    }
    if (priorTier !== null) {
      try {
        await rpc(page, 'save_config', { key: 'tier', value: priorTier });
      } finally {
        priorTier = null;
      }
    }
  });

  test('free tier shows the Pro upsell, not a share form', async ({ page }) => {
    await setTier(page, 'free');
    await openShareDialog(page);

    const dialog = page.locator(DIALOG);
    await expect(dialog.getByText('Sync and share from anywhere')).toBeVisible({
      timeout: 15_000,
    });
    await expect(dialog.getByRole('link', { name: /Get Pro/ })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Start sharing' })).toHaveCount(0);
  });

  test('paid tier shares a person with a device and stops the share', async ({ page }) => {
    test.skip(!dbReady(), `no local database at ${DB_PATH}`);
    try {
      seedDevice();
    } catch {
      test.skip(true, 'sqlite3 unavailable to seed a recipient device');
    }

    await setTier(page, 'paid');
    await openShareDialog(page);

    const dialog = page.locator(DIALOG);
    await expect(dialog.getByText(DEVICE_NAME)).toBeVisible({ timeout: 15_000 });

    await dialog.getByRole('button', { name: 'Start sharing' }).click();

    // Activating the share queues every current photo of the person; the
    // dialog refreshes into the active state.
    await expect(dialog.getByText(`Sharing with ${DEVICE_NAME}`)).toBeVisible({ timeout: 20_000 });

    await dialog.getByRole('button', { name: 'Stop sharing' }).click();
    await expect(dialog.getByText(`Sharing with ${DEVICE_NAME}`)).toHaveCount(0, {
      timeout: 15_000,
    });
    await expect(dialog.getByRole('button', { name: 'Start sharing' })).toBeVisible({
      timeout: 15_000,
    });
  });
});
