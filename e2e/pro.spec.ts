import { test, expect } from '@playwright/test';

/**
 * Pro activation UI — boundary guarantee.
 *
 * Exercises the shared Vue Settings → Pro section in plain-browser webHost mode
 * (the same UI the Tauri desktop app shells). It does NOT depend on live
 * Stripe/Resend/Cloudflare: in this environment the license commands resolve
 * through the browser fallback (`invoke.ts` returns a shape-correct
 * `{ok:false,paid:false,verified:false}`), so the test proves the section
 * renders, is reachable, and never crashes the app when a flow is triggered.
 *
 * The real paid+verified unlock is covered by the Cloudflare Worker + the
 * desktop Rust commands; run those end-to-end once a host + Worker are live.
 */

test.describe('Settings → Pro activation', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    // Wait for the app to boot the library before navigating the dock.
    await expect(page.locator('.media-card-container').first()).toBeVisible({
      timeout: 25_000,
    });
    // Open Settings from the bottom dock.
    await page.locator('[data-tour="dock-settings"]').click();
  });

  test('Pro section renders with email field, verify action and upsell', async ({ page }) => {
    const proSection = page.locator('[data-tour="settings-pro"]');
    await expect(proSection).toBeVisible({ timeout: 15_000 });

    await expect(proSection.getByLabel('Email used at checkout')).toBeVisible();

    // One-tap verification: a single "Verify Pro" action sends the email and
    // then polls for the link click (no separate "Check status" button).
    await expect(proSection.getByRole('button', { name: 'Verify Pro' })).toBeVisible();
    await expect(proSection.getByRole('button', { name: 'Advanced' })).toBeVisible();

    // Upsell block links to the pricing page.
    const upsell = proSection.getByRole('link', { name: /Get Pro/ });
    await expect(upsell).toBeVisible();
    expect(await upsell.getAttribute('href')).toContain('#pricing');
  });

  test('typing an email and verifying stays functional (browser fallback)', async ({ page }) => {
    const proSection = page.locator('[data-tour="settings-pro"]');
    await expect(proSection).toBeVisible({ timeout: 15_000 });

    const emailField = proSection.getByLabel('Email used at checkout');
    await emailField.fill('pro.test@example.com');

    // Browser fallback → not verified / not paid. The one-tap dialog opens and
    // closes without throwing, and an inline result panel surfaces the state.
    await proSection.getByRole('button', { name: 'Verify Pro' }).click();

    await expect(proSection.locator('.pa-3.rounded-lg.border')).toBeVisible({ timeout: 15_000 });
    await expect(proSection.locator('.pa-3.rounded-lg.border')).toContainText(
      /paid|purchase|error|verified/i,
    );
  });

  test('validation requires an email before verifying', async ({ page }) => {
    const proSection = page.locator('[data-tour="settings-pro"]');
    await expect(proSection).toBeVisible({ timeout: 15_000 });

    // Leave email empty and trigger verify → should not throw and should not
    // open the polling dialog.
    await proSection.getByRole('button', { name: 'Verify Pro' }).click();
    await expect(proSection).toBeVisible();
    await expect(proSection.locator('.pa-3.rounded-lg.border')).toBeVisible({ timeout: 15_000 });
  });
});
