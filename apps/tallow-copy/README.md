# Tallow Copy

Tallow Copy is a Tauri v2 desktop shell for a premium copy, mirror, sync,
and verify utility. The current app turns the approved circular premium design
into a working desktop console (Linux primary) with typed job planning, native copy
execution, native progress events, plan review, history, needs-review, and
Tallow preset surfaces.

The byte-copy hot path is not in the frontend. TypeScript owns the UI and
state, Tauri commands own desktop integration and validation, and Rust owns the
native planning/copy engine.

## Local Development

Install dependencies:

```powershell
cd apps\tallow-copy
npm install --cache .\.npm-cache
```

Run the browser-only frontend:

```powershell
cd apps\tallow-copy
npm run dev
```

Build the frontend:

```powershell
cd apps\tallow-copy
npm run build
```

Run the desktop app:

```powershell
cd apps\tallow-copy
npm run tauri dev
```

Run the frontend build plus visual/layout checks:

```powershell
cd apps\tallow-copy
npm run check
```

Run the Rust command/store tests:

```powershell
cd apps\tallow-copy\src-tauri
$env:CARGO_HOME='E:\Nixe\tmp\cargo_home'
cargo test --offline
```

## Architecture

- `src/ui/` renders the app shell: active console, plan review, history, needs
  review, and script presets.
- `src/state/jobStore.ts` holds the frontend job request, plan, progress,
  history, review items, and preset state.
- `src/api/tauriClient.ts` wraps the Tauri command API and reports command
  errors when the UI is opened outside the Tauri runtime.
- `src-tauri/src/commands.rs` exposes the Tauri command boundary for planning,
  execution, state transitions, settings, path selection, and capabilities.
- `src-tauri/src/jobs/` contains shared Rust job types, the in-memory store,
  production native engine adapter. (A simulator module used to be compiled into release builds here; it was dead code and has been removed.)
- `crates/tallow-copy-engine/` contains the native Rust copy planner/executor
  used by the desktop app and the Tallow stdlib copy-engine re-export.

## Current Behavior

- Job planning validates empty, identical, and dangerous mirror paths.
- Destructive mirror deletes require explicit plan review before execution.
- Native execution performs real filesystem copy/sync/mirror operations,
  emits progress, completion, cancellation, and runtime error events, and
  supports bounded worker threads plus configurable buffers.
- Script presets are trusted built-ins that update production-supported
  transfer settings and leave source/target selection to the user.
- Visual checks cover the active console, compact desktop layout, plan review,
  and needs-review surfaces.

## Current Limitations

- Arbitrary Tallow script execution is intentionally not enabled yet.
- History and review data are in-memory only.
- Pause/resume checkpointing, Direct I/O (Linux-verified), Windows security descriptors and IOCP (present, unverified),
  sampled hash verification, and manifest resume are not exposed in the
  production UI until the native engine implements them.
- Speed claims against Robocopy, FastCopy, or other tools require the benchmark
  harness from the native engine plan. The UI should not make raw throughput
  claims until that data exists.

## Verification Notes

Playwright browsers are cached under `E:\Nixe\tmp\ms-playwright` by default via
`playwright.config.ts` and `scripts/run-visual-tests.mjs`. If the cache is
missing, run:

```powershell
cd apps\tallow-copy
$env:PLAYWRIGHT_BROWSERS_PATH='E:\Nixe\tmp\ms-playwright'
npx playwright install chromium
```
