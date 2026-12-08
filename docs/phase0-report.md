# Phase 0 viability report

Tracking issue: #80. Phase 0 umbrella: #56. Owner of every decision and risk
below: @denzyldick (epic owner). Last updated: 2026-11-28.

> **Update, 2026-12-08 — Vue first, GPUI is a test port only:** The Vue 3 /
> Tauri version is the first and primary version of Siegu (v1). The GPUI +
> Ely port was a test port only. There is no GPUI cutover planned. The
> desktop GO in the table below was a feasibility GO for the spike, not a
> decision to replace Vue. Phases 2–7 of epic #80 (GPUI desktop parity,
> web, iOS, Android Compose, cutover) are on hold. Phase 1 work that serves
> the Vue client — `siegu-runtime` extraction, typed services, fallible
> `Database::open()` — continues. Desktop ships Vue on Tauri 3 with the
> bundled Chromium (CEF) runtime, chosen over WebKit (WebKitGTK removed
> 2026-12-07).

## Decision summary

| Platform | Decision | Basis |
| --- | --- | --- |
| Desktop (Linux) | **GO** | GPUI + Ely window, full browse/scan/people/maps/collections/settings flow, visual QA and a green native test/CI job. |
| Desktop (macOS, Windows) | **GO (build only)** | Release binaries are produced in CI for all three OSes; runtime window QA on those two OSes is still outstanding. |
| Web host / guest (WASM) | **NO-GO for cutover; conditional GO to continue the spike** | `siegu-web` now builds a generated `pkg/` bundle and renders in headless Chromium with WebGL2 fallback, but there is still no WebRTC data-channel round trip and no Firefox/Safari coverage. |
| iOS | **NO-GO** | No `siegu-ios` crate or XcodeGen host exists; `docs/ios.md` still documents the Tauri-generated app only. |
| Android | **NO-GO** | No `siegu-ffi` or Compose app exists; `docs/android.md` documents the generated Tauri project only. |

**Phase 1 is approved for the desktop-first slice only:** continue `siegu-runtime`
extraction, move scan/watcher/sync bridges into it (#74–#77, #79), and keep the
Vue/Tauri client shipping. Do **not** start web/iOS/Android port phases (#60–#62)
until their spikes pass. This is a scoped approval, not a blanket go for the
whole rewrite.
**Update 2026-12-08:** that scoped approval no longer extends to GPUI desktop
parity (#58–#59) or cutover (#63). Those phases are on hold, with Vue as v1.

## Evidence

- **Pinned stack.** `Cargo.toml` pins `gpui-pre = 0.3.11`,
  `gpui-pre-platform = 0.3.11` and one Ely git revision
  (`3abe078a369a30b31638135a756f6a235e1f2982`). `cargo tree -p siegu-desktop -i
  gpui-pre` resolves a single `gpui-pre` version across the graph.
- **Desktop window and CI** (#65): `80e2503` added the GPUI/Ely spike,
  `.github/workflows/gpui.yml` checks, tests and packages release binaries on
  Ubuntu 24.04, macOS and Windows. A GPUI desktop window was visually inspected
  on Linux (screenshots/OCR in local QA artifacts).
- **Desktop parity work** (#59): browse flow `51adea0`, remaining gaps
  `d0fb0ce`, QA fixes `f96fb0c`, Space saver `3339793`, day headers `5547961`,
  viewer reveal/render `1977fd7`/`830aac1`, wallpaper `6915029`, localized
  onboarding/settings/runtime copy (`86defda`, `d2e86c0`).
- **Runtime seam** (#73, #77): `c558df0` added `siegu-runtime` with no Tauri
  dependency, deterministic shutdown and start/stop tests; `69961a2` moved the
  ML callback bridge into it with byte-compatible Vue event names and payloads.
  `b66e9b4` added a fallible `Database::open()`.
- **WASM spike** (#66/#81): `9c00b54` and `53ceb4e` added `siegu-web` and CI.
  `fb5624a` added `scripts/build-web-spike.sh`, a lockfile-matched
  `wasm-bindgen` invocation, an `index.html` and a COOP/COEP local server. A
  generated `pkg/` bundle was loaded in headless Chromium: one canvas rendered
  `Heading`, `Paragraph` and `Button` with no page errors and no system font
  lookup. WebGPU was unavailable so GPUI fell back to WebGL2, as documented.
- **Grid benchmark** (#69): `397d759` added the repeatable 100k benchmark and
  `docs/performance.md`. Measured: 171 ms for count + date-group query, <1 ms
  for virtual items and first thumbnail, 57,768 KiB RSS. The Vue/Tauri FPS
  baseline is not measured, so #69 stays open.
- **Runtime seam** (#74–#79): scan, watch, typed services, config commands, the
  media server/sync bridge and CLIP duplicate backfill now live in
  `siegu-runtime`; both clients keep their existing event payloads and command
  surface. `src-tauri/src/commands` no longer opens SQLite directly.
- **Shell E2E** (#79): all three scripts pass locally against the release CLI
  with cached models — face grouping (one person for the portrait fixtures),
  sync (byte-for-byte SHA-256 match over WebRTC) and view-only/RPC (manifest,
  sync guard, restore pull, ro/rw share modes, album links).
- **Validation:** `cargo fmt --all -- --check`, `cargo check --workspace`,
  core/runtime/ui/desktop/Tauri tests, translation parity, Prettier, TypeScript,
  ESLint and Vitest are all green on the local branch.

## Per-platform detail

### Desktop — GO

The native client covers library, map, people, collections, devices, Space
saver, settings, onboarding, search and the media viewer with eight working
locales. It shares the same SQLite library as the Vue client, so the legacy app
can keep shipping during the dual-client period. The remaining desktop risk is
parity detail, not feasibility: keep gating each change on visual QA and the
full validation suite before cutover.

macOS and Windows are GO on build evidence only. CI packages release binaries,
but no window was launched or screenshotted on those OSes. Before Phase 3 is
called done, attach a screenshot from each OS to #65 and verify fonts, Ely
assets, focus scope and the DPI path.

### Web — NO-GO for cutover

The generated `pkg/` bundle now renders in headless Chromium, so items 1–2
below are demonstrated. Still missing:

1. Load the page in Firefox and Safari and confirm `Heading`, `Paragraph` and
   `Button` render with the same embedded fonts; Chromium is validated but is
   not enough for a web cutover.
2. Serve the bundle through `siegu-cli web` and nginx rather than the Python
   development helper (the COOP/COEP header policy is already documented).
3. For #70, pair a `web-sys` `RTCPeerConnection` guest with a real desktop host
   and round-trip one thumbnail over the data channel.

The existing Vue guest over WebRTC keeps working; nothing here blocks desktop
work. Revisit the decision after these are demonstrated.

### iOS — NO-GO

There is no native GPUI host. `docs/ios.md` describes the Tauri-generated
project, which cannot be used as evidence for a GPUI + Ely decision. Needed for
#67: XcodeGen host for `siegu-ios`, `ely_gpui_component::init`, a `FocusScope`,
a simulator launch, and a written fallback to SwiftUI if Ely's iOS APIs or
safe-area handling do not work. Keep the Tauri iOS app shipping.

### Android — NO-GO

There is no `siegu-ffi` crate, no `android-app/` and no Compose bridge.
Needed for #68: minimal UniFFI echo, `cargo-ndk` build for
`aarch64-linux-android`, a Compose app that calls Rust on an emulator/device,
and a documented UniFFI-vs-JNI choice with CI steps. Keep the Tauri Android app
shipping.

## Risk register

| Risk | Impact | Owner | Mitigation / gate |
| --- | --- | --- | --- |
| Ely is git-only and API-unstable; a revision bump breaks the UI | High | @denzyldick | Keep the exact pin in `Cargo.toml`; upgrade in one commit with a full visual QA pass and update #64. |
| GPUI pre-1.0 introduces breaking changes | High | @denzyldick | One pinned `gpui-pre` version; CI builds all three desktop OSes on every push. |
| Web lacks full browser coverage and WebRTC guest | High | @denzyldick | Chromium `pkg/` render is proven; do not start #60 until Firefox/Safari render and #70 round-trip a thumbnail. |
| WebRTC guest APIs in Rust are unproven | Medium | @denzyldick | #70 must round-trip a thumbnail with a real host before #60 guest work. |
| iOS Ely support untested upstream | High | @denzyldick | #67 must launch on a simulator; otherwise SwiftUI fallback is the approved path. |
| Android FFI and toolchain are unproven | High | @denzyldick | #68 must echo Rust→Kotlin on a device/emulator before #62 starts. |
| 100k grid is faster than the browser but unmeasured against it | Medium | @denzyldick | #69 stays open until a Vue/Tauri FPS baseline is recorded; treat performance as promising, not proven. |
| Dual clients share one SQLite database and can race migrations | High | @denzyldick | `Database::open()` returns errors; keep migration lock and run both clients' test suites on every schema change. |
| Privacy regressions (online map tiles, analytics, cloud sync) | High | @denzyldick | Tiles opt-in and offline by default; analytics consent-gated; sync stays local-first with no cloud upload. |

## What unblocks next

1. Phase 1 desktop slice: #57 continues via #74–#79, with #79 as the regression
   gate for the Vue client.
2. Close #69 after the Vue/Tauri baseline is measured and a go/no-go is added
   to `docs/performance.md`.
3. Only reopen cross-platform phases after #66/#81, #70, #67 and #68 each
   record their own evidence and this report is updated.
4. **Update 2026-12-08:** GPUI phases #58–#63 are on hold regardless of
   spike evidence, until/unless the Vue-first decision is revisited. Do not
   treat a passing GPUI spike as approval to start parity or cutover work.
