# Siegu Architecture

Siegu is a cross-platform, privacy-first media library with local AI indexing and peer-to-peer synchronization. All ML runs on-device; no cloud or telemetry.

> **Decision, 2026-12-08 — Vue first:** The Vue 3 / Tauri version is the
> first and primary version of Siegu (v1). The GPUI + Ely port was a test
> port only, not the cutover path. Desktop ships the Vue client on Tauri 3
> with the bundled Chromium (CEF) runtime, chosen over WebKit.

## Quick Overview

| Layer          | Technology                         |
| -------------- | ---------------------------------- |
| Frontend       | Vue 3, Vuetify 3, Vite, TypeScript — the primary (v1) client |
| Desktop Shell  | Tauri v3 with the embedded Chromium (CEF) runtime |
| Mobile Shell   | Tauri Android (Kotlin + WebView)   |
| Core Library   | Rust (siegu-core)                  |
| Database       | SQLite via rusqlite                |
| ML Runtime     | ONNX Runtime via ort               |
| P2P Networking | WebRTC via webrtc-rs               |
| Signaling      | WebSockets via tokio-tungstenite   |

## Crate Dependency Graph

```
siegu-cli     ──→ siegu-core
siegu-tauri   ──→ siegu-core
siegu-desktop ──→ siegu-core
              └─→ siegu-ui ──→ gpui + Ely
siegu-web     ──→ gpui + Ely
```

`siegu-core` has zero Tauri dependency and can be used standalone (CLI).

`siegu-ui` is the GPUI + Ely component layer for the test port only. It is
the only crate that names the pinned `gpui`/`gpui_platform`/
`ely-gpui-component` versions; consumers (`siegu-desktop`, and later
`siegu-web`) use its re-exports so the versions live in one place.
`siegu-desktop` is the native GPUI test spike; `siegu-web` is the WASM test
spike. Neither is a release path — see the Vue-first decision above and
epic #80.

## Detailed Documentation

All documentation has moved to `docs/`:

### User-Facing

| Doc                                        | Description                                    |
| ------------------------------------------ | ---------------------------------------------- |
| [Getting Started](docs/getting-started.md) | Prerequisites, install, first run, basic usage |
| [Build from Source](docs/build.md)         | Building for desktop, Android, iOS             |
| [Configuration](docs/configuration.md)     | All config keys reference                      |
| [CLI Reference](docs/cli.md)               | CLI commands with examples                     |
| [Mesh Sync Guide](docs/sync.md)            | How to sync devices                            |

### Technical

| Doc                                    | Description                                 |
| -------------------------------------- | ------------------------------------------- |
| [Architecture](docs/architecture.md)   | Workspace layout, module map, feature flags |
| [Database Schema](docs/database.md)    | All 12 tables, columns, indexes             |
| [ML Engine](docs/ml-engine.md)         | Models, preprocessing, pipeline             |
| [Mesh Protocol](docs/mesh-protocol.md) | Signaling, WebRTC, sync protocol            |
| [Frontend](docs/frontend.md)           | Stores, composables, events                 |
| [Backend](docs/backend.md)             | Tauri commands, state, plugins              |
| [Android](docs/android.md)             | Build pipeline, permissions                 |
| [iOS](docs/ios.md)                     | Build setup                                 |
| [Developing](docs/developing.md)       | Dev setup, githooks, CI, debugging          |
| [Security](docs/security.md)           | Privacy model, encryption                   |
