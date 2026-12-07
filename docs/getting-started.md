# Getting Started

## About Siegu

**Siegu** (pronounced _see-goo_) is a privacy-first, local-only media manager for your photo and video library. It scans the folders you choose, builds a searchable library entirely on your machine, and never uploads your media anywhere. Every AI feature runs on-device via ONNX Runtime — no cloud, no accounts, no telemetry.

### What Siegu can do

- **Organize** — Automatic scanning, EXIF metadata extraction, thumbnails, video indexing, and a map view with heatmaps.
- **Semantic search** — Describe a photo in your own words ("sunset at the beach") and CLIP finds it. Text search also matches file names, recognized text, object tags, captions, and locations.
- **Discover** — The search dropdown shows rails at a glance: Best shots, Favorites, Recent, People, Locations, Tags, Papers & screenshots, Cameras, and Months, plus one-tap filters (Favorites, Videos, Faces, Papers, NSFW, Surprise me).
- **People** — Automatic face detection and grouping. Name people, merge duplicates, and jump to every photo of a person.
- **Analyze** — On-device models enrich each photo with captions (BLIP), objects (YOLO), recognized text (OCR), aesthetics scores, depth maps (MiDaS), and audio transcription for videos (Whisper).
- **Sync** — Encrypted peer-to-peer sync between your own devices over the network (WebRTC), with mesh networking via LAN discovery or 6-word mnemonic phrases.

### Privacy model

Everything happens on your computer. There are no accounts, no analytics, no cloud uploads. AI models are downloaded once from public sources (e.g. HuggingFace) and then run locally forever after. See [docs/security.md](security.md) for details.

---

## Device Support

Siegu is verified against the platforms below. Which device you use also decides
how the on-device AI models are accelerated (via ONNX Runtime):

| Platform           | Devices                                                                          | AI acceleration                 |
| ------------------ | -------------------------------------------------------------------------------- | ------------------------------- |
| **Windows**        | Any x64 Windows 10/11 PC or laptop                                               | DirectML (NVIDIA/AMD/Intel GPU) |
| **Windows on ARM** | Snapdragon X / Arm64 laptops                                                     | CPU                             |
| **macOS**          | Apple Silicon Macs (M1–M4: MacBook Air/Pro, iMac, Mac mini, Mac Studio, Mac Pro) | CoreML (GPU + Neural Engine)    |
| **Linux**          | x86_64 desktops/laptops (Ubuntu, Debian, Fedora, Arch, …)                        | CPU                             |
| **Linux ARM64**    | Raspberry Pi 4/5, ARM single-board computers                                     | CPU                             |
| **Android**        | arm64 (arm64-v8a) phones and tablets, ~2017 and newer                            | CPU                             |
| **iOS / iPadOS**   | iPhone and iPad (arm64, iOS 12+)                                                 | CPU (CoreML is used on macOS)   |

**Not supported**: Intel Macs, 32-bit platforms, and Alpine Linux (musl).
Android x86_64 (arm64 emulator images also work) and the iOS Simulator are
supported for development; production Android builds target arm64-v8a.

Sync works between any two of the supported devices — e.g. an Android phone and
a Windows PC — over your own network.

---

## Prerequisites

- **Node.js** 20.19+ (or 22.12+) — required by Vite 8
- **Bun** (recommended; npm also works) — the repo's CI uses Bun
- **Rust** latest stable (install via [rustup](https://rustup.rs/))
- **System dependencies** (varies per platform)

### Linux (Ubuntu/Debian)

```bash
sudo apt-get install -y \
  pkg-config libgtk-4-dev build-essential curl wget file \
  libxdo-dev libssl-dev librsvg2-dev \
  libavformat-dev libavcodec-dev libavutil-dev libswscale-dev \
  libswresample-dev libavfilter-dev libavdevice-dev libpostproc-dev
```

Desktop builds use the Chromium Embedded Framework runtime, so the WebKitGTK
development packages are no longer required. The first build downloads the CEF
binary distribution (~1 GB) into `~/.cache/tauri-cef`.

On Wayland desktops the runtime currently forces Chromium's X11 backend, so the
app runs through XWayland; keep XWayland enabled.

### macOS

```bash
brew install ffmpeg cmake ninja
```

### Windows

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio-2022) with "Desktop development with C++" workload
- [CMake](https://cmake.org/download/) and [Ninja](https://ninja-build.org/) — compile CEF's C++ wrapper
- FFmpeg via vcpkg: `vcpkg install ffmpeg:x64-windows`

---

## Quick Install

```bash
git clone https://github.com/denzyldick/siegu.git
cd siegu
bun install
bun run tauri dev
```

> **Note**: Bun is the canonical package manager (used by CI). npm also works —
> `npm install && npm run tauri dev`.

The app window opens with an onboarding wizard that walks you through setup.

---

## First Run

1. **Welcome**: The wizard opens with a greeting. Choose **Set up locally** or **Set up with sync** (to link another device)
2. **Folders**: Click "Add Directory" to point at your photo/video library
3. **AI models**: Download at least two models (the Continue button unlocks once two are ready)
4. **Sync (optional)**: Link a device to keep libraries in sync across devices, or skip
5. **Scan**: The scanner finds media, extracts EXIF metadata, and generates thumbnails
6. **Analyze**: With models downloaded, run analysis to index faces, captions, objects, etc.

> **Tip**: Scanning builds the base library immediately. AI enrichment (search quality, faces, captions) improves as models finish analyzing your photos — you can keep using the app while it runs.

---

## Using the app

### The library

Your photos and videos appear as a scrollable grid, grouped by month. The toolbar lets you:

- **Sort** — newest, oldest, best (aesthetics score), or surprise (random)
- **Filter** — favorites, videos, faces, papers & screenshots, NSFW, and a date range
- **Search** — plain text or semantic ("a group of friends at a beach")

Click any item to open the viewer, where you can favorite it, copy recognized text (OCR), or see its AI metadata.

### Discovery (the search dropdown)

Click the search bar to open "Your library at a glance":

- **Best shots** — the highest-rated photo for each day, based on aesthetics scores
- **Magic cards** — one-tap filters: Favorites, Videos, Faces, Papers & screenshots, NSFW (only shown when NSFW content exists), and Surprise me
- **People** — named people and unnamed face groups to browse
- **Locations / Tags / Papers / Cameras / Months** — browse the library by these facets

Filters stack: you can combine e.g. _Faces_ + a specific _month_ to narrow down results.

### People

Siegu groups faces automatically. Open the **People** page to:

- **Name** a person — new names create a person; you can also pick an existing person to merge into
- **Manage** — rename or merge duplicate people
- **Browse** — every photo containing that person, with unnamed face groups shown separately for later naming

### Sync

Use the **Connect** panel to host or join a sync session with another of your devices:

- **LAN discovery** — devices on the same network find each other automatically
- **6-word mnemonic phrase** — connect over any network
- Syncs photos, videos, and edits between devices, encrypted end-to-end

See [docs/sync.md](sync.md) for the full guide.

### Configuration

Language, theme, directories, models, and sync settings live under **Settings**. All preferences are stored locally in `siegu.db`. See [docs/configuration.md](configuration.md).

### CLI

Everything above is also available headless via the `siegu-cli` binary — scanning, model downloads, analysis, and mesh hosting. See [docs/cli.md](cli.md).

---

## Basic Usage

| Task            | GUI                                          | CLI                                                  |
| --------------- | -------------------------------------------- | ---------------------------------------------------- |
| Scan folders    | Settings → Directories → Add                 | `siegu-cli scan /path/to/photos`                     |
| Download models | Settings → Models → Download                 | `siegu-cli models download`                          |
| Analyze photos  | Auto after scan (if indexing_mode != manual) | `siegu-cli analyze all`                              |
| Search          | Search bar (text or semantic)                | —                                                    |
| Mesh sync       | Connect panel → Host or Join                 | `siegu-cli mesh host` / `siegu-cli mesh join <room>` |
| Change config   | Settings → Preferences                       | `siegu-cli config set <key> <val>`                   |
