# siegu-runtime

The UI-agnostic seam between Siegu apps and `siegu-core`. It has **no Tauri
dependency**, so GPUI, the Tauri shell and the web guest can share one
application lifecycle.

## Public API

| Type | Purpose |
| --- | --- |
| `RuntimeConfig` | Config directory, executor threads, ML toggle, batch size, shutdown timeout. |
| `Runtime::start(config) -> (Runtime, UnboundedReceiver<RuntimeEvent>)` | Bring up the executor, database and ML worker; hand the caller the single event receiver. |
| `Runtime::shutdown()` | Signal shutdown, emit the terminal event and drain Tokio work. |
| `RuntimeEvents` / `RuntimeEventChannel` | Cloneable publisher and typed event channel. |
| `RuntimeEvent` | Typed lifecycle, ML, scan and sync events. |
| `RuntimeAnalysisCallbacks` | Adapts `siegu-core` ML callbacks into `RuntimeEvent`s. |
| `MlEventBridge` | Shared ML-to-event bridge: payloads, throttles and ETA, with platform hooks. |
| `MlEventSink` / `MlBridgeHooks` | Where a client sends bridge events and how it supplies platform side effects. |
| `DatabaseFactory` / `FileDatabaseFactory` | How a runtime obtains its database handle. |
| `RuntimeError` / `RuntimeResult` | Recoverable startup and shutdown failures. |

`Runtime` exposes `database()`, `ml()`, `events()`, `tokio_handle()` and
`shutdown_coordinator()` so adapters can build higher-level services on top
without reaching into framework-specific globals.

## Design notes

- `start` refuses to run inside an existing Tokio runtime (`NestedRuntime`).
  The runtime owns its executor so shutdown is deterministic for every UI.
- `RuntimeEvent::Custom` preserves untyped core event names and payloads, which
  lets the Vue client keep receiving its existing Tauri events unchanged.
- `MlEventBridge` owns the ML payload shapes, ~1/sec progress throttle, ~10 Hz
  activity throttle and EWMA-based ETA. Tauri now supplies only a sink that
  forwards to `AppHandle::emit` plus hooks for caption lookup, sync and exit;
  the Vue event names and payloads are unchanged.
- `should_abort()` on the ML callbacks reads the runtime's shutdown flag, so a
  bulk analysis job stops when the runtime stops.
- `Database::new` can still panic on a corrupt library. Issue #78 will add a
  fallible `Database::open`; the factory already returns `RuntimeResult` so that
  change stays behind this API.

## Follow-up issues

- #74 scan orchestration, #75 watcher, #76 media server and sync bridge:
  move behind services built on this runtime.
- #77 ML bridge (done): the typed `RuntimeEvents` adapters remain for GPUI; the
  Tauri shell now uses `MlEventBridge` with a thin platform sink. Sync bridge
  follow-ups continue under #76.
- #78 typed services and fallible database open.
- #79 Tauri commands become thin delegates and the E2E suite stays green.
