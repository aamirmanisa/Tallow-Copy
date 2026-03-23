---
phase: 48-build-tallowsync-tauri-v2-desktop-app
plan: 01
subsystem: ui
tags: [tauri, react, shadcn, vite, tailwind, desktop]

requires: []
provides:
  - "Tauri v2 desktop app skeleton under apps/tallowsync/"
  - "React 19 + Vite 6 + Tailwind v4 frontend with dark theme"
  - "Rust backend with tallow lib crate path dependency"
  - "shadcn/ui initialized with button and card components"
affects: [48-02, 48-03, 48-04, 48-05]

tech-stack:
  added: [tauri 2, react 19, vite 6, tailwindcss 4, shadcn/ui, zustand 5, tanstack-query 5, tauri-plugin-updater, tauri-plugin-autostart, tauri-plugin-global-shortcut, clsx, tailwind-merge, class-variance-authority, radix-ui/react-slot, lucide-react, react-resizable-panels]
  patterns: [tauri-v2-project-structure, shadcn-component-library, path-dependency-crate-linking]

key-files:
  created:
    - apps/tallowsync/package.json
    - apps/tallowsync/vite.config.ts
    - apps/tallowsync/tsconfig.json
    - apps/tallowsync/index.html
    - apps/tallowsync/src/main.tsx
    - apps/tallowsync/src/App.tsx
    - apps/tallowsync/src/styles/globals.css
    - apps/tallowsync/src-tauri/Cargo.toml
    - apps/tallowsync/src-tauri/build.rs
    - apps/tallowsync/src-tauri/tauri.conf.json
    - apps/tallowsync/src-tauri/capabilities/default.json
    - apps/tallowsync/src-tauri/src/main.rs
    - apps/tallowsync/src-tauri/src/lib.rs
    - apps/tallowsync/components.json
    - apps/tallowsync/src/lib/utils.ts
    - apps/tallowsync/src/components/ui/button.tsx
    - apps/tallowsync/src/components/ui/card.tsx
  modified: []

key-decisions:
  - "Path dependency (tallow = { path = '../../../' }) instead of Cargo workspace to avoid restructuring existing crate"
  - "Manual file creation instead of npm create tauri-app for full control over project structure"
  - "Frameless window (decorations: false) for branded cross-platform look"
  - "Dark-only theme (zinc base) matching TallowSync brand"

patterns-established:
  - "Tauri v2 project structure: apps/tallowsync/ with src/ (frontend) and src-tauri/ (Rust backend)"
  - "shadcn/ui component pattern: copy-paste components in src/components/ui/"
  - "TanStack Query wrapping Tauri commands for server state management"

requirements-completed: [TSYNC-01, TSYNC-02]

duration: 14min
completed: 2026-03-23
---

# Phase 48 Plan 01: Project Scaffold Summary

**Tauri v2 + React 19 desktop app skeleton with shadcn/ui dark theme, tallow lib crate integration, and plugin registration**

## Performance

- **Duration:** 14 min
- **Started:** 2026-03-23T03:56:36Z
- **Completed:** 2026-03-23T04:11:10Z
- **Tasks:** 2
- **Files modified:** 19

## Accomplishments
- Full Tauri v2 desktop app project under apps/tallowsync/ with frameless 1200x800 window
- Rust backend links to tallow lib crate via path dependency -- cargo check passes
- React 19 frontend with Vite 6, Tailwind v4, and shadcn/ui (New York style, dark zinc theme)
- Tauri plugins registered: updater, autostart, global-shortcut, tray-icon

## Task Commits

Each task was committed atomically:

1. **Task 1: Scaffold Tauri v2 + React 19 + Vite project** - `39fb44b` (feat)
2. **Task 2: Initialize shadcn/ui and verify app launches** - `baa5892` (feat)

## Files Created/Modified
- `apps/tallowsync/package.json` - Frontend dependencies (React 19, TanStack Query 5, Zustand 5)
- `apps/tallowsync/vite.config.ts` - Vite 6 config with React + Tailwind v4 plugins, port 1420
- `apps/tallowsync/tsconfig.json` - Strict TypeScript 5.7+ with @/* path alias
- `apps/tallowsync/index.html` - HTML shell loading React entry
- `apps/tallowsync/src/main.tsx` - createRoot rendering App in StrictMode
- `apps/tallowsync/src/App.tsx` - QueryClientProvider with shadcn Card + Button demo
- `apps/tallowsync/src/styles/globals.css` - Tailwind v4 import with shadcn dark theme CSS variables
- `apps/tallowsync/src-tauri/Cargo.toml` - Tauri v2 with tallow path dependency and plugins
- `apps/tallowsync/src-tauri/build.rs` - tauri_build::build()
- `apps/tallowsync/src-tauri/tauri.conf.json` - Frameless 1200x800 window, app identifier com.tallow.sync
- `apps/tallowsync/src-tauri/capabilities/default.json` - Core permissions for window management
- `apps/tallowsync/src-tauri/src/main.rs` - Windows subsystem entry point
- `apps/tallowsync/src-tauri/src/lib.rs` - Tauri Builder with plugin registration and greet command
- `apps/tallowsync/components.json` - shadcn/ui config (New York style, zinc, CSS variables)
- `apps/tallowsync/src/lib/utils.ts` - cn() utility (clsx + tailwind-merge)
- `apps/tallowsync/src/components/ui/button.tsx` - shadcn Button with 6 variants
- `apps/tallowsync/src/components/ui/card.tsx` - shadcn Card with Header/Title/Description/Content/Footer

## Decisions Made
- Used path dependency (`tallow = { path = "../../../" }`) instead of Cargo workspace to avoid restructuring the existing tallow crate
- Created all files manually instead of using `npm create tauri-app` for full control over project structure and dependency versions
- Frameless window with `decorations: false` for branded cross-platform appearance
- Dark-only theme with zinc base color to match TallowSync brand identity
- Generated minimal placeholder icons (ICO + PNG) to satisfy tauri-build requirements

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Missing icon files for tauri-build**
- **Found during:** Task 1 (cargo check)
- **Issue:** tauri-build requires icon.ico and PNG icon files to exist for Windows resource generation
- **Fix:** Generated minimal valid .ico and placeholder .png files using Node.js
- **Files modified:** apps/tallowsync/src-tauri/icons/ (icon.ico, 32x32.png, 128x128.png, 128x128@2x.png, icon.icns)
- **Verification:** cargo check succeeds after icon creation
- **Committed in:** 39fb44b (Task 1 commit)

**2. [Rule 3 - Blocking] frontendDist path doesn't exist**
- **Found during:** Task 1 (cargo check)
- **Issue:** `tauri::generate_context!()` requires the frontendDist path ("../dist") to exist at compile time
- **Fix:** Ran `npx vite build` to create the dist/ directory before cargo check
- **Verification:** cargo check succeeds after dist/ exists
- **Committed in:** 39fb44b (Task 1 commit)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both auto-fixes necessary to unblock cargo check. No scope creep.

## Issues Encountered
None beyond the auto-fixed blocking issues above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Tauri v2 project skeleton is complete and both cargo check and vite build pass
- Ready for IPC command wrappers (plan 02), UI components (plan 03), and feature implementation
- tauri-specta can be added when commands are defined (currently using simple greet command)
- Placeholder icons should be replaced with proper TallowSync branding

## Self-Check: PASSED

All 14 key files verified present. Both task commits (39fb44b, baa5892) verified in git log.

---
*Phase: 48-build-tallowsync-tauri-v2-desktop-app*
*Completed: 2026-03-23*
