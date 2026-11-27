# Library grid performance

The GPUI library grid is virtualised: SQLite returns day buckets and counts,
`library_items_for_groups` turns them into month/day headers plus photo rows,
and only the visible photo rows are loaded into `PhotoEntry`s. Decoded
thumbnails are kept in a bounded LRU keyed by `(photo id, requested size,
source mtime)` so scrolling back over the same rows does not decode the same
data URL again.

## Repeatable 100k benchmark

Run:

```bash
cargo test -p siegu-desktop --bin siegu-desktop benchmark_100k_library_items \
  -- --ignored --nocapture
```

The benchmark creates a temporary SQLite library with 100,000 synthetic photos
spread over 84 day buckets, then measures:

- database count + date-group query,
- virtual item construction at six columns,
- one thumbnail decode (time to first thumbnail),
- resident memory after the virtual items exist.

Numbers from this machine (debug build, 2026-11-27):

| Metric | Result |
| --- | ---: |
| Synthetic DB setup (not counted in startup) | 10,001 ms |
| `count_photos_filtered` + `list_photo_date_groups` | 171 ms |
| `library_items_for_groups` | < 1 ms |
| First thumbnail decode | < 1 ms |
| Resident memory after item construction | 57,768 KiB |
| Virtual items for 100k photos at six columns | 16,812 |

The important result is that startup metadata work is bounded by the number of
day buckets, not by the number of photos: 100k photos become 84 buckets and
about 17k virtual rows, all built in under a millisecond once the query has
returned. The 1024-entry thumbnail LRU keeps repeated scrolls cheap and
invalidates entries when the source file's modification time changes.

## Remaining work

- Measure scroll FPS and frame time with a GPUI trace and compare against the
  Vue/Tauri `MediaLibrary.vue` grid using the same synthetic 100k dataset.
  The headless benchmark cannot produce a trustworthy FPS number.
- Record the comparison and turn the Phase 0 go/no-go into a documented
  decision (tracking issue #72).

Until the browser baseline is measured, treat desktop performance as promising
but not yet proven against Tauri.
