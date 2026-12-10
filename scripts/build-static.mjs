/**
 * Siegu landing — bake runtime config into the static site.
 *
 * Reads runtime config from the environment and writes a fully-baked copy of
 * ./public into ./dist (used for GitHub Pages and any other static host).
 * While a value is unset, its placeholder stays in place and the matching
 * buttons render inert (#). The Stripe Payment Link backs all Pro/upgrade
 * CTAs and opens Stripe's hosted, PCI-compliant checkout.
 *
 * Usage:
 *   GA_MEASUREMENT_ID=G-XXXXXXX \
 *   STRIPE_PRO_PAYMENT_LINK=https://buy.stripe.com/xxx \
 *     node scripts/build-static.mjs
 *
 * Stripe link vars are optional in dev (placeholder stays → button inert).
 * In production (STRICT=1, or NODE_ENV=production) they are REQUIRED and must
 * resolve to a real Stripe Payment Link — the build fails loudly instead of
 * silently shipping a dead "Pay with card" button.
 *
 * One-time download payment (optional, Denzyl 2026-12-11):
 * STRIPE_ONE_TIME_PAYMENT_LINK is a custom-amount payment link. While it is
 * unset, the download pay step stays hidden and the site ships the free
 * download only; a malformed or test-mode link (without STRIPE_TEST_MODE=1)
 * still fails the strict build, so a dead Pay button can never ship.
 *
 * TEST MODE (deliberate, temporary — Denzyl, 2026-12-08): until the app is
 * done and tested, the Stripe secrets hold TEST-mode payment links and
 * STRIPE_TEST_MODE=1 is set in the workflow. The strict build then warns
 * loudly but still bakes the test links in, so the site can deploy and the
 * checkout flow can be tested end to end. Before taking real money, set the
 * LIVE links as secrets, remove STRIPE_TEST_MODE from the workflow, and
 * redeploy — the strict build fails on test links without that flag.
 */
import { cp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT = join(__dirname, '..');
const SRC = join(ROOT, 'public');
const OUT = join(ROOT, 'dist');

// Stripe Payment Links are hosted checkout URLs (buy.checkout.stripe.com).
// Anything else means the config never reached this build.
const STRIPE_URL_RE = /^https:\/\/(?:buy|checkout)\.stripe\.com\//i;
const STRICT = process.env.STRICT === '1' || process.env.NODE_ENV === 'production';
// Deliberate temporary test mode (see header): test-mode Stripe links are
// allowed only when this flag is set, so they can never slip in silently.
const STRIPE_TEST_MODE = process.env.STRIPE_TEST_MODE === '1';

function bail(message) {
  console.error(`[build-static] ERROR: ${message}`);
  console.error('           Set STRIPE_PRO_PAYMENT_LINK_MONTHLY and');
  console.error('           STRIPE_PRO_PAYMENT_LINK_YEARLY to real Stripe');
  console.error('           Payment Link URLs (https://buy.stripe.com/...) and');
  console.error('           rebuild. This guard exists so a broken Pay button');
  console.error('           can never ship silently again.');
  process.exit(1);
}

const monthly = process.env.STRIPE_PRO_PAYMENT_LINK_MONTHLY || '';
const yearly = process.env.STRIPE_PRO_PAYMENT_LINK_YEARLY || '';
// One-time, pay-what-you-want download payment (Denzyl 2026-12-11). The
// link is OPTIONAL: while it is unset, the pay step stays hidden and the
// site ships the free download only, so a dead Pay button can never ship.
// To switch payments on later, set STRIPE_ONE_TIME_PAYMENT_LINK to a
// custom-amount Stripe payment link (buy.stripe.com/...) and redeploy.
const oneTime = process.env.STRIPE_ONE_TIME_PAYMENT_LINK || '';

if (STRICT) {
  if (!STRIPE_URL_RE.test(monthly)) bail('STRIPE_PRO_PAYMENT_LINK_MONTHLY is missing or not a buy.stripe.com URL.');
  if (!STRIPE_URL_RE.test(yearly)) bail('STRIPE_PRO_PAYMENT_LINK_YEARLY is missing or not a buy.stripe.com URL.');
  // A test-mode link passes the URL-shape check but is not a live checkout.
  // Allowed only in deliberate test mode (STRIPE_TEST_MODE=1); otherwise fail.
  if (/\/test_/i.test(monthly) || /\/test_/i.test(yearly)) {
    if (!STRIPE_TEST_MODE) {
      bail('Stripe Payment Links are TEST-mode links (/test_) — set the live links, or set STRIPE_TEST_MODE=1 for a deliberate test deploy.');
    }
    console.warn('[build-static] WARNING: TEST MODE — Stripe links are test-mode (/test_); checkout takes NO real money. Set the LIVE links and remove STRIPE_TEST_MODE before launch.');
  }
  if (oneTime) {
    if (!STRIPE_URL_RE.test(oneTime)) {
      console.error('[build-static] ERROR: STRIPE_ONE_TIME_PAYMENT_LINK is not a buy.stripe.com URL.');
      process.exit(1);
    }
    if (/\/test_/i.test(oneTime)) {
      if (!STRIPE_TEST_MODE) {
        console.error('[build-static] ERROR: STRIPE_ONE_TIME_PAYMENT_LINK is a TEST-mode link (/test_) — set the live link, or set STRIPE_TEST_MODE=1 for a deliberate test deploy.');
        process.exit(1);
      }
      console.warn('[build-static] WARNING: TEST MODE — one-time link is test-mode (/test_); checkout takes NO real money.');
    }
  } else {
    console.warn('[build-static] NOTE: STRIPE_ONE_TIME_PAYMENT_LINK is not set — the download pay step stays hidden and the site ships the free download only.');
  }
} else if (monthly || yearly) {
  if (/\/test_/i.test(monthly) || /\/test_/i.test(yearly)) {
    console.warn('[build-static] WARNING: Stripe links are TEST-mode (/test_) — the Pay button would open Stripe test checkout, not a live payment.');
  }
  // Even in dev, warn about a half-wired setup so it can't surprise you.
  if (!STRIPE_URL_RE.test(monthly) || !STRIPE_URL_RE.test(yearly)) {
    console.warn('[build-static] WARNING: Stripe links are not fully configured — Pay button will be inert.');
  }
}

const placeholders = {
  __GA_MEASUREMENT_ID__: process.env.GA_MEASUREMENT_ID || '',
  __CLARITY_PROJECT_ID__: process.env.CLARITY_PROJECT_ID || '',
  __STRIPE_PRO_PAYMENT_LINK_MONTHLY__: monthly,
  __STRIPE_PRO_PAYMENT_LINK_YEARLY__: yearly,
  __STRIPE_ONE_TIME_PAYMENT_LINK__: oneTime,
};

async function main() {
  await rm(OUT, { recursive: true, force: true });
  await cp(SRC, OUT, { recursive: true });

  // Build-version cache-buster: every rebuild gets a fresh `?v=...` on the
  // asset URLs so returning visitors (served with Cache-Control: max-age) don't
  // keep a stale cached main.js/CSS after a redeploy.
  const version = Date.now().toString(36);

  const htmlPath = join(OUT, 'index.html');
  let html = await readFile(htmlPath, 'utf8');
  html = html.replace(
    /css\/styles\.css/g,
    `css/styles.css?v=${version}`,
  );
  html = html.replace(
    /js\/main\.js/g,
    `js/main.js?v=${version}`,
  );
  await writeFile(htmlPath, html);

  const jsPath = join(OUT, 'js', 'main.js');
  let js = await readFile(jsPath, 'utf8');

  for (const [placeholder, value] of Object.entries(placeholders)) {
    js = js.split(placeholder).join(value);
  }

  await writeFile(jsPath, js);

  const set = Object.entries(placeholders)
    .filter(([, v]) => v)
    .map(([k]) => k);
  console.log(`[build-static] built ./dist (wired: ${set.join(', ') || 'none'}, cache v=${version})`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
