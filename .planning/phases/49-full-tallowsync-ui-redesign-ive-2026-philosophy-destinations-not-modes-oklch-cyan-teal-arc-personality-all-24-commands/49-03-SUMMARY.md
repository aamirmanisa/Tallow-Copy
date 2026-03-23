---
phase: 49-full-tallowsync-ui-redesign
plan: 03
subsystem: ui
tags: [app-shell, layout, oklch, native-chrome, inter-font, themeProvider]

requires:
  - phase: 49-01
    provides: "OKLCH accent system, ThemeProvider, NoiseTexture, design tokens"
  - phase: 49-02
    provides: "IconRail, DestinationSidebar, Section store state"
provides:
  - "Restructured App.tsx with ThemeProvider > TitleBar > IconRail + DestinationSidebar + ContentArea"
  - "Native window chrome (decorations: true)"
  - "Compact TitleBar (36px) without custom window controls"
  - "Compact StatusBar (24px) with OKLCH accent tokens"
  - "Inter font loaded from Google Fonts CDN"
affects: [49-04, 49-05, 49-06]

tech-stack:
  added: []
  patterns: ["native-chrome-over-frameless", "oklch-css-vars-in-tailwind-arbitrary", "inter-variable-font"]

key-files:
  created: []
  modified:
    - apps/tallowsync/src/App.tsx
    - apps/tallowsync/src/components/layout/TitleBar.tsx
    - apps/tallowsync/src/components/layout/StatusBar.tsx
    - apps/tallowsync/src-tauri/tauri.conf.json
    - apps/tallowsync/index.html

key-decisions:
  - "Native decorations: true replaces frameless window with custom controls (simpler, more reliable)"
  - "Inter font via Google Fonts CDN preconnect (not bundled) for fast load"
  - "TransferQueue removed from layout entirely (will be floating overlay in plan 06)"
  - "Resize handle uses accent-600 on hover instead of blue-500"

requirements-completed: [TSUI-05]

duration: 2min
completed: 2026-03-23
---

# Phase 49 Plan 03: App Shell Restructure Summary

**Rewired App.tsx from Sidebar + vertical PanelGroup to ThemeProvider > TitleBar > IconRail + DestinationSidebar + horizontal PanelGroup, switched to native window chrome, added Inter font, replaced all zinc/blue with OKLCH tokens**

## Performance

- **Duration:** 2 min
- **Started:** 2026-03-23T15:11:59Z
- **Completed:** 2026-03-23T15:13:39Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Switched tauri.conf.json to decorations: true (platform-native window chrome)
- Added Inter Variable font preconnect and stylesheet to index.html
- Restructured App.tsx: ThemeProvider wraps entire app, IconRail + DestinationSidebar replace old Sidebar
- Removed vertical PanelGroup (no more docked TransferQueue panel -- will be floating in plan 06)
- Simplified TitleBar from 45-line component with window controls to 17-line compact toolbar
- Compacted StatusBar from h-8 to h-6, replaced all zinc/blue classes with OKLCH CSS custom properties
- Zero bg-zinc, text-zinc, border-zinc, or text-blue references remain in App.tsx, TitleBar.tsx, StatusBar.tsx

## Task Commits

Each task was committed atomically:

1. **Task 1: Switch to native window chrome and add Inter font** - `7716f13` (chore)
2. **Task 2: Restructure App.tsx, TitleBar, and StatusBar** - `852a243` (feat)

## Files Modified
- `apps/tallowsync/src-tauri/tauri.conf.json` - decorations: false -> true
- `apps/tallowsync/index.html` - Inter font preconnect + stylesheet
- `apps/tallowsync/src/App.tsx` - New layout: ThemeProvider > TitleBar > IconRail + DestinationSidebar + ContentArea
- `apps/tallowsync/src/components/layout/TitleBar.tsx` - Compact 36px toolbar, no window controls
- `apps/tallowsync/src/components/layout/StatusBar.tsx` - Compact 24px bar with OKLCH tokens

## Decisions Made
- Native window chrome over frameless: simpler and more reliable, removes custom minimize/maximize/close buttons
- Inter font loaded via CDN preconnect (not self-hosted) for simplicity
- TransferQueue removed from main layout (plan 06 will add it as floating overlay)
- Resize handle hover color uses --accent-600 instead of hard-coded blue-500

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Pre-existing TS error in bindings.ts (TS2440 import conflict) -- same as plans 01 and 02, out of scope

## Self-Check: PASSED

- All 5 modified files verified on disk
- Both task commits (7716f13, 852a243) verified in git log
