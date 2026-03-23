---
phase: 49-full-tallowsync-ui-redesign
plan: 05
subsystem: ui
tags: [cmdk, command-palette, context-menu, web-audio, react-hotkeys-hook, vim-mode, sound-effects]

requires:
  - phase: 49-full-tallowsync-ui-redesign
    plan: 01
    provides: OKLCH accent system, 24-command taxonomy types, settings store with soundEnabled/vimMode
provides:
  - CommandPalette component (Ctrl+K, fuzzy search, all 24 commands grouped)
  - FileContextMenu component (right-click, 3 groups, 9 items)
  - SoundProvider/useSounds hook (Web Audio oscillator chime/tick/tone)
  - Rewritten useKeyboardShortcuts with react-hotkeys-hook and Vim mode
affects: [49-06-PLAN, 49-07-PLAN]

tech-stack:
  added: []
  patterns: [web-audio-oscillator-synth, react-hotkeys-hook-shortcuts, vim-mode-navigation, command-dispatch-pattern]

key-files:
  created:
    - apps/tallowsync/src/components/command/CommandPalette.tsx
    - apps/tallowsync/src/components/context/FileContextMenu.tsx
    - apps/tallowsync/src/components/shared/SoundManager.tsx
  modified:
    - apps/tallowsync/src/hooks/useKeyboardShortcuts.ts

key-decisions:
  - "Web Audio oscillator-based sounds instead of use-sound library (no .mp3 files needed)"
  - "Lazy AudioContext creation on first interaction to respect browser autoplay policy"
  - "Vim gg/G sequences via react-hotkeys-hook sequence support"

patterns-established:
  - "Pattern: Command dispatch -- switch on CommandItem.action string for routing"
  - "Pattern: Web Audio synth -- oscillator + gain node with exponential ramp fade for click-free audio"
  - "Pattern: Vim mode toggle -- vimOpts extends base opts with vimMode-gated enabled flag"

requirements-completed: [TSUI-08, TSUI-09]

duration: 3min
completed: 2026-03-23
---

# Phase 49 Plan 05: Command Palette, Context Menu, Sound & Keyboard Summary

**Ctrl+K command palette with fuzzy search across 24 grouped commands, right-click 3-group context menu, Web Audio oscillator sound effects, and react-hotkeys-hook keyboard shortcuts with Vim mode**

## Performance

- **Duration:** 3 min
- **Started:** 2026-03-23T15:12:10Z
- **Completed:** 2026-03-23T15:15:10Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- CommandPalette: cmdk-based Ctrl+K modal with all 24 commands grouped by transfer/protect/verify/settings/navigation, frosted glass styling, icon resolver, shortcut badges
- FileContextMenu: Radix right-click with 3 groups (Transfer 4, Protect 2, Verify 3), disabled state when no selection, OKLCH accent hover
- SoundManager: Web Audio oscillator synth with playChime (ascending C5-E5), playTick (800Hz click), playTone (descending E4-C4), respects soundEnabled setting
- useKeyboardShortcuts: full rewrite using react-hotkeys-hook, Vim mode (j/k/h/l/gg/G/slash), all shortcuts disabled during dialogs

## Task Commits

Each task was committed atomically:

1. **Task 1: Command palette and file context menu** - `8d71847` (feat)
2. **Task 2: Sound manager and keyboard shortcuts** - `cff5946` (feat)

## Files Created/Modified
- `apps/tallowsync/src/components/command/CommandPalette.tsx` - cmdk-based command palette with icon resolver and dispatch
- `apps/tallowsync/src/components/context/FileContextMenu.tsx` - Right-click context menu with 3 groups of 9 items
- `apps/tallowsync/src/components/shared/SoundManager.tsx` - SoundProvider context + useSounds hook with Web Audio oscillators
- `apps/tallowsync/src/hooks/useKeyboardShortcuts.ts` - Rewritten with react-hotkeys-hook, Vim mode, extended shortcuts

## Decisions Made
- Used Web Audio oscillator synthesis instead of use-sound library (avoids needing .mp3 audio files)
- AudioContext created lazily on first user interaction to respect browser autoplay policies
- Vim gg/G sequences implemented via react-hotkeys-hook's built-in sequence support
- Command dispatch uses switch on action string with placeholder fallback for unimplemented commands

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Pre-existing bindings.ts TS error (TAURI_CHANNEL import conflict from Phase 48) -- not caused by our changes, out of scope

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- CommandPalette ready for integration into App.tsx layout
- FileContextMenu ready to wrap FilePanel content areas
- SoundProvider ready to wrap App.tsx (alongside ThemeProvider)
- useKeyboardShortcuts ready for page-level integration with callbacks wired to command dispatch

## Self-Check: PASSED

- All 3 created files verified on disk
- 1 modified file verified on disk
- Both task commits (8d71847, cff5946) verified in git log

---
*Phase: 49-full-tallowsync-ui-redesign*
*Completed: 2026-03-23*
