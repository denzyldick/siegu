# Frontend

One Vue bundle, **three runtime modes**, one shared `Backend` seam. The frontend
never owns the command contract — it imports the generated TypeScript contract
(`shared/generated/rpc-commands.ts`) and multiplexes reads/writes through a single
`Backend` interface over whichever transport is active.

## Tech

Vue 3 + TypeScript + Vuetify 3 + Vite + Pinia.

## Design system

The brand is monochrome (see `DESIGN.md`): Outfit typeface, black-on-white /
white-on-black, zinc neutrals. Do not introduce a new accent colour or logo
without a product decision.

- **Theme tokens** live in the Vuetify theme in `src/main.ts` (primary
  `#000`/`#fff`, background `#fafafa`/`#09090b`, zinc surfaces). Never hard-code
  a colour in a component — resolve it through `rgb(var(--v-theme-*))` so
  light and dark stay consistent. (Known past bug: `MapView` resolved
  `--v-theme-info` from `document.documentElement`, where Vuetify never sets
  it — read it from `.v-application`.)
- **Shape/spacing/shadow tokens** live in `src/styles/tokens.css`
  (`--siegu-radius-*`, `--siegu-border`, `--siegu-shadow-*`,
  `--siegu-ease`). Primary call-to-actions use the `.siegu-btn` class
  (DESIGN.md §2: black background, white text, 16px radius, tactile scale).
  Only one primary action per screen; secondary actions are `tonal`/`text`,
  destructive actions are `color="error"`. DESIGN.md says all buttons should
  be black — that rule is intentionally not applied, because it erases the
  primary/secondary/destructive hierarchy.
- **Fonts**: Outfit is loaded from the Google Fonts CDN in `index.html`
  (privacy gap for a local-only app: every launch phones home to Google and
  offline launches fall back to system fonts). Self-hosting it
  (`src/assets/fonts/` + `@font-face`) is a pending decision, not done yet.
- **Motion** (`src/styles/animations.css`): infinite animations and the
  indeterminate spinner are frozen on WebKit (mobile WebView) because they
  pegged WebKitWebProcess at 100% CPU / ~2 fps. Desktop runs on Chromium
  (CEF), so `main.ts` adds a `siegu-cef` class to `<html>` and the freezes
  are scoped to `html:not(.siegu-cef)`. `prefers-reduced-motion` disables
  animations everywhere.

## Startup and bundle

- `src/App.vue` lazy-loads every non-home view with `defineAsyncComponent`
  (`CollectionsView`, `MapView`, `DeviceList`, `DuplicateManager`,
  `SettingsView`, `GuestUpsellView`, `OnboardingFlow`, `GuidedTour`);
  `MediaLibrary` and the toolbar/dock stay eager. The home view is the first
  paint; other views are their own chunks.
- `src/main.ts` imports only the Vuetify components actually used (explicit
  named imports — grep `src/` before adding a new Vuetify component) and only
  the English locale eagerly; the other 7 locales load on demand via the
  loader map. Changing language reloads the page, so the new locale loads at
  boot.
- Boot (`App.vue` `runBoot()`): `initRuntime()` then `checkInitialized()` gate
  the first paint; the remaining loads (`detectOs`, `loadDirectories`,
  `loadLastScanTime`, `loadIndexingStatus`, `loadUnindexedCount`,
  `loadModels`) run in parallel via `Promise.allSettled` with per-step error
  logging. A gating failure shows a full-screen error with a Retry button
  (`retryBoot()`) instead of silently rendering an empty library.
- **Bundle size was never measured before/after** (no build was run in the
  VM when this was written); re-measure with `npm run build` before claiming
  a size win.

## Runtime modes

`src/services/runtime.ts` picks the mode; `src/services/backend/createBackend.ts`
builds the matching `Backend` once in `main.ts`:

| Mode      | Detection                                 | `Backend` impl                                                  |
| --------- | ----------------------------------------- | --------------------------------------------------------------- |
| `desktop` | `isTauri`                                 | `tauriBackend.ts` (Tauri `invoke` via `src/services/invoke.ts`) |
| `webHost` | not Tauri + `GET /session` returns a code | `webHostBackend.ts` (`fetch` against `/rpc` + media routes)     |
| `guest`   | not Tauri + `#code.token` in the hash     | `guest.ts` + `peer.ts`/`protocol.ts` (WebRTC RPC)               |

Authorization is **server-side**: `dispatch` decides based on `--share-mode` /
`--owner-mode`. The frontend has no ro/rw/owner branching.

## The backend seam

`src/services/backend/interface.ts` declares `Backend` (typed, command-name-level
methods). All three transport implementations satisfy it, so stores/views are
transport-agnostic.

- **Generated contract**: command names, tiers, arg names, and payload casing come
  from `shared/generated/rpc-commands.ts` (committed, drift-guarded in Rust).
- **Casing helper**: `src/services/backend/rpcCasing.ts` derives allowed command
  names and args from the same generated catalog and snake-cases payload keys —
  used by `guest.ts` and `webHostBackend.ts` so wire payloads always agree with
  the Rust `dispatch` (which is the source of truth).
- `invoke.ts` imports `STRINGIFY_RESULT` from the generated contract for Tauri
  stringified results.

## Directory structure

```
src/
├── services/
│   ├── backend/            # interface.ts + tauriBackend/webHostBackend/guest (+peer/protocol)
│   │   ├── createBackend.ts # mode → Backend (built once in main.ts)
│   │   ├── bootGuest.ts     # guest bootstrap from #code.token
│   │   ├── rpcCasing.ts     # contract-driven snake_casing
│   │   └── mediaRegistry.ts # media URL resolution across modes
│   ├── runtime.ts           # mode detection
│   ├── invoke.ts            # Tauri invoke layer (stringify via contract)
│   ├── events.ts, signalling.ts, tauri.ts, theme.ts
├── stores/             # Pinia stores (albums, app, mapFilter, models, runtime,
│                       #   scan, search, settings, sync, ui)
├── composables/        # useConnect, useSettings, usePeople, useLocale,
│                       #   useMediaUtils, useMediaUrl, useSwipeCarousel, …
├── components/         # 50+ Vue components (connect/, media/, settings/, sync/,
│                       #   models/, people/, scan/, common/)
├── types/, locales/    # types + 8 locale files (en canonical)
└── __tests__/          # unit tests incl. backend seam + casing tests
```

## State management (Pinia stores)

| Store                             | Purpose                                     |
| --------------------------------- | ------------------------------------------- |
| `app`                             | initialization state, onboarding completion |
| `ui`                              | theme, sidebar, current view                |
| `runtime`                         | runtime mode + active backend               |
| `search`                          | query, results, filters, pagination         |
| `sync`                            | sync progress, peers, status                |
| `scan`                            | scan progress, file counts                  |
| `models`                          | model download/load status                  |
| `albums`, `settings`, `mapFilter` | albums, config, map filter                  |

The settings store (`src/stores/settings.ts`) is composed from focused
sections in `src/stores/settings/` — `performance.ts`, `updates.ts`,
`directories.ts` — and re-exports the same public API, so existing importers
did not change. Split a section the same way (a `create*Section(deps)` factory
returning the state/actions, spread into the store's return) rather than
growing `settings.ts` again.

## Component splits

God files were split without changing the UI:

- `CollectionsView.vue` → trash view lives in
  `src/components/collections/CollectionsTrash.vue` (owns its list, loading
  state and restore/delete/empty logic; parent only toggles it). **Delete
  forever and Empty trash are destructive and ask for confirmation first**
  (dialog in the trash component) — there is no undo.
- `SearchBar.vue` → magic filter tiles live in
  `src/components/search/SearchMagicTiles.vue` (data-driven `v-for` over a
  `MagicTile[]` prop); the `v-edge-scroll` directive lives in
  `src/directives/edgeScroll.ts`.

## Thumbnails

`useMediaUrl().mediaSrc()` resolves in this order: in-memory cache, then the
active backend's cacheable URL (`/thumb` on the Tauri media server,
`/thumb/{id}` on webHost, blob URL from the peer in guest mode), then the
Tauri media-server URL / `convertFileSrc`, and only last the inline base64
`item.encoded`. Rust list responses strip `encoded` anyway, so the base64
fallback rarely fires for grid items. Regression tests:
`src/__tests__/composables/useMediaUrl.test.ts` (URL priority, cache,
prefetch, invalidation). The grid (`MediaLibrary.vue`) pages 100 items at a
time, not 10, because list responses carry no base64 and a page is still
small JSON.

## Pro paywall

Pro is enforced in Rust (`MeshManager::is_pro` reads `tier=paid` from config);
the UI only decides when to show an upsell — it never gates anything itself.

- **Knowing Pro**: `useSettingsStore().isPro` — true when the config tier is
  `paid` (loaded by `loadProConfig()` at startup, so it survives restarts)
  or the in-memory `proStatus` is verified. The verify flow writes
  `tier=paid` and flips `isPro` immediately.
- **The upgrade moment** is the outside-LAN limit, not a nag: `ConnectView`'s
  network-confirm dialog ("both devices must be on the same Wi-Fi") shows the
  shared `<ProUpsell compact>` for free users only. LAN sharing is never
  blocked — Back/Continue work exactly as before — and Pro users never see it.
  The old "Join the waitlist" link there is gone: the hosted relay is a Pro
  feature now, not a waitlist.
- **Shared upsell** (`src/components/shared/ProUpsell.vue`): what Pro unlocks
  (internet sync/share even on mobile data, hosted relay with no router/NAT
  setup, early access, priority support), the price, and one CTA to
  `APP_PRO_URL` (`siegu.io/#pricing`). Never hardcode a Stripe URL; the
  landing page owns checkout. No Family tier in the app (waitlist-only).
- **Settings → Pro** (`ProSection.vue`): free users see the upsell plus a
  3-step "Already bought Pro? Unlock it here" (enter the email you paid with
  → tap Verify Pro → tap the emailed link, unlocks automatically). Pro users
  see a "You're Pro" banner and no verify form. The verification flow itself
  (send link → poll `/verify` → save `tier=paid`) is unchanged.
- **Guests** (`GuestUpsellView.vue`): the "Sharing with anyone, anywhere" box
  links to the Pro page for guests who want hosted links of their own.
- **Prices** (do not change in the app without a product decision):
  `$9.99/month, or $7.99/month billed yearly` (`pro.price` in the locales).
- **No tracking**: the upsell is a plain link; nothing about it is measured.

## Accessibility and error handling

- `MediaCard` is a labelled focusable button (`role="button"`, `tabindex="0"`,
  `aria-label`, `data-photo-id`); Enter/Space activate it (same 260 ms
  double-tap-to-favourite behaviour as a click). The grid supports arrow-key
  navigation (Home/End jump to first/last). `MediaViewer` labels its
  icon-only buttons, focuses the close button on open and returns focus to
  the opener on close. Tests: `src/__tests__/MediaCard.test.ts`.
- `ErrorBoundary` shows friendly copy only — never the raw message or stack
  (they go to `console.error`; Siegu has no telemetry). Retry remounts the
  slot content from scratch (`slotKey` bump) instead of just clearing the
  flag. Tests: `src/__tests__/ErrorBoundary.test.ts`.

## Composables

`useConnect` (host/join state machine, discovery, WebRTC events), `useSettings`,
`usePeople` (face/person CRUD), `useLocale`, `useMediaUtils`, `useMediaUrl`,
`useSwipeCarousel`, `useTimePeriods`, `useDoubleTap`.

## Events

Rust bridges to the UI through the transport (Tauri events on desktop;
`events.ts` abstracts the browser paths). Key events: `scan-progress`,
`indexing-progress`/`indexing-eta`, `sync-progress`, `webrtc-state`,
`peer-connected`/`peer-disconnected`, `room-code`, `photo-analysis-result`,
`photo-received`, `model-progress`/`download-progress`, `sync-error`.

## Connection flow

1. Host or Join chosen in the connect view.
2. **Host**: pairing codes, LAN signaling server, mDNS registration, QR/passphrase.
3. **Join**: mDNS discovery, or scan QR / paste `#code.token`.
4. WebRTC handshake; `peer-connected` → peer list updates.
5. Sync/analysis progress flows via events.

## Locales

8 languages (`en.json` … `pap.json`); `en` is canonical. Add new keys to all
locales or `scripts/check-translations.js` fails CI and the pre-commit hook.

## Testing

- `npm run test` — vitest: the backend seam (guest + webHost casing tests), stores,
  composables, runtime detection, media.
- `npm run typecheck` — vue-tsc.
- Contract correctness is guaranteed upstream in Rust
  (`generated_ts_matches_catalog`); the frontend drift-guard is the committed file
  itself, regenerated by `cargo build -p siegu-core`.

See [backend.md](backend.md) and [e2e.md](e2e.md) for the transport side and the
end-to-end browser/WebRTC checks.
