/**
 * Single source of truth for Siegu's public web properties.
 *
 * The marketing site is currently served from GitHub Pages, because the
 * `siegu.io` domain is not live yet. Every in-app link to the site (landing,
 * `/connect`, the Pro `#pricing` anchor) derives from `APP_LANDING_URL`, so
 * moving to a custom domain later is a one-line change here.
 *
 * The hosted signalling relay is a separate concern: it lives on a Cloudflare
 * Worker and is deliberately *not* derived from the landing URL.
 *
 * Overrides (build/dev):
 *   - `VITE_APP_LANDING_URL` replaces the marketing site origin.
 *   - `VITE_SIGNALING_URL` replaces the default signalling WebSocket URL.
 *   - `VITE_SHARE_ORIGIN` replaces where generated share links point.
 */
export const APP_LANDING_URL = (
  import.meta.env.VITE_APP_LANDING_URL || 'https://denzyldick.github.io/siegu'
).replace(/\/+$/, '');

/** Public web origin (shares `APP_LANDING_URL` until the domain goes live). */
export const APP_WEB_BASE = APP_LANDING_URL;

/** Public marketing/help entry point for sharing (`<landing>/connect`). */
export const APP_CONNECT_URL = `${APP_LANDING_URL}/connect`;

/**
 * Pro license verification Worker. The worker is where Stripe webhooks record
 * who paid and where the app checks "paid + verified" to unlock Pro.
 * Overridable via `pro_license_url` config key (see settings store).
 */
export const PRO_LICENSE_URL =
  import.meta.env.VITE_PRO_LICENSE_URL || 'https://siegu-pro-license.ddenzyl.workers.dev';

/**
 * Shared secret the app sends to the Pro license Worker (`x-siegu-token`) so a
 * no-login desktop app can ask "is this email paid + verified?". This is a
 * gate against casual abuse of the check / send-verify endpoints, NOT per-user
 * authentication. OVERRIDE ON ROTATION: keep in sync with the Cloudflare
 * Worker's `SIEGU_VERIFY_TOKEN` secret. Overridable at build time via
 * `VITE_PRO_LICENSE_TOKEN`.
 */
export const PRO_LICENSE_TOKEN =
  import.meta.env.VITE_PRO_LICENSE_TOKEN ||
  '925b37c18f9fa08770c7c7cf3d5c2f72f5de2e28b4e49e19ade9544122c7ccad';

/** Landing "upgrade to Pro" anchor the app points users to. */
export const APP_PRO_URL = `${APP_LANDING_URL}/#pricing`;

/** Source repository (open source project). */
export const APP_GITHUB_URL =
  import.meta.env.VITE_APP_GITHUB_URL || 'https://github.com/denzyldick/siegu';

/** User documentation (source docs folder on GitHub). */
export const APP_DOCS_URL = import.meta.env.VITE_APP_DOCS_URL || `${APP_GITHUB_URL}/tree/main/docs`;

/** Signalling WebSocket endpoint default (Pro-gated hosted relay). */
export const DEFAULT_SIGNALING_URL =
  import.meta.env.VITE_SIGNALING_URL || 'wss://siegu-relay.ddenzyl.workers.dev/ws';

/** Where guests open generated share links (`https://siegu.io` once hosted). */
export const DEFAULT_SHARE_ORIGIN = import.meta.env.VITE_SHARE_ORIGIN || '';
