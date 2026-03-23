---
phase: 49-full-tallowsync-ui-redesign
plan: 01
subsystem: ui
tags: [oklch, css-custom-properties, tailwind-v4, shadcn, accent-color, design-tokens, zustand]

requires:
  - phase: 48-build-tallowsync-tauri-v2-desktop-app
    provides: React 19 + shadcn/ui + Tailwind v4 + Zustand app shell
provides:
  - OKLCH accent color system with user-customizable hue
  - 24-command taxonomy (Section, CommandItem, CommandGroup types)
  - ThemeProvider applying accent CSS vars from settings store
  - NoiseTexture SVG overlay component
  - Design token foundation (shadows, surfaces, text hierarchy, squircle, frosted glass)
  - Settings store extended with accentHue, soundEnabled, vimMode
affects: [49-02-PLAN, 49-03-PLAN, 49-04-PLAN, 49-05-PLAN, 49-06-PLAN, 49-07-PLAN]

tech-stack:
  added: [cmdk, "@dnd-kit/core", "@dnd-kit/utilities", "@floating-ui/react", react-hotkeys-hook, use-sound]
  patterns: [oklch-accent-system, pre-computed-css-vars, 3-layer-command-taxonomy, destinations-not-modes]

key-files:
  created:
    - apps/tallowsync/src/lib/theme.ts
    - apps/tallowsync/src/lib/types.ts
    - apps/tallowsync/src/components/providers/ThemeProvider.tsx
    - apps/tallowsync/src/components/shared/NoiseTexture.tsx
  modified:
    - apps/tallowsync/src/styles/globals.css
    - apps/tallowsync/src/lib/settings-store.ts
    - apps/tallowsync/package.json

key-decisions:
  - "Pre-compute OKLCH accent shades via JS (applyAccentHue) instead of var() in OKLCH channels for cross-browser safety"
  - "Warm dark violet surfaces (hue 270) instead of neutral zinc for Arc-style personality"
  - "24 commands organized into 3 layers: 4 surface, 9 accessible, 8 discoverable, 7 eliminated (absorbed into behavior)"

patterns-established:
  - "Pattern: OKLCH accent system -- single --accent-hue drives 10 shade vars via applyAccentHue()"
  - "Pattern: Semantic surface tokens -- --surface-base/sidebar/card/hover/active replace raw oklch"
  - "Pattern: Command taxonomy types -- CommandItem with layer/group/action for all UI command routing"

requirements-completed: [TSUI-01, TSUI-02]

duration: 6min
completed: 2026-03-23
---

# Phase 49 Plan 01: Design Foundation Summary

**OKLCH accent color system with user-customizable hue (default 192 cyan teal), warm dark violet surfaces, 24-command taxonomy, and design token foundation (shadows, noise, squircle, frosted glass)**

## Performance

- **Duration:** 6 min
- **Started:** 2026-03-23T15:03:31Z
- **Completed:** 2026-03-23T15:09:30Z
- **Tasks:** 2
- **Files modified:** 17 (11 task 1 + 6 task 2)

## Accomplishments
- Installed 6 new runtime deps (cmdk, dnd-kit, floating-ui, hotkeys, sound) and 8 shadcn components
- Created OKLCH accent system with applyAccentHue() that pre-computes all 10 shade CSS vars from a single hue
- Defined 24-command taxonomy with Section, CommandItem, CommandGroup types organized by Ive's 3-layer model
- Rewrote globals.css with warm dark violet OKLCH surfaces, 5-layer shadows, squircle corners, frosted glass
- Extended settings store with accentHue, soundEnabled, vimMode fields

## Task Commits

Each task was committed atomically:

1. **Task 1: Install dependencies and add shadcn components** - `a930e5b` (chore)
2. **Task 2: Create OKLCH color system, theme provider, shared types, noise texture, and update settings store** - `4fc8498` (feat)

## Files Created/Modified
- `apps/tallowsync/src/lib/theme.ts` - OKLCH shade computation and applyAccentHue() function
- `apps/tallowsync/src/lib/types.ts` - Section, CommandItem, CommandGroup types + all 24 commands
- `apps/tallowsync/src/styles/globals.css` - OKLCH design tokens, shadcn var mapping, utility classes
- `apps/tallowsync/src/components/providers/ThemeProvider.tsx` - Reads accentHue from store, applies CSS vars
- `apps/tallowsync/src/components/shared/NoiseTexture.tsx` - SVG feTurbulence noise overlay
- `apps/tallowsync/src/lib/settings-store.ts` - Added accentHue (192), soundEnabled (true), vimMode (false)
- `apps/tallowsync/package.json` - 6 new runtime deps + shadcn transitive deps

## Decisions Made
- Pre-compute OKLCH accent shades in JS instead of using var() in OKLCH channels (avoids Pitfall 1 from research)
- Warm dark violet surfaces at hue 270 with chroma 0.006-0.010 (not neutral zinc) for Arc-style personality
- Sidebar gradient tinted with accent hue at top, fading to base violet at bottom
- 7 commands eliminated as explicit UI: decrypt, receive, unpack, audit-transfers, validate-file, retain, live-view (absorbed into object behavior)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Pre-existing TS error in bindings.ts (TAURI_CHANNEL import conflict from Phase 48) -- not caused by our changes, out of scope
- shadcn --yes flag did not suppress overwrite prompt -- used --overwrite flag additionally

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- OKLCH theme foundation complete, all subsequent plans can use --accent-* and --surface-* CSS vars
- ThemeProvider ready to wrap App.tsx (plan 02 will do this)
- types.ts command taxonomy ready for CommandPalette and ContextMenu (plans 03+)
- All 8 new shadcn components available for immediate use

## Self-Check: PASSED

- All 6 created/modified source files verified on disk
- Both task commits (a930e5b, 4fc8498) verified in git log

---
*Phase: 49-full-tallowsync-ui-redesign*
*Completed: 2026-03-23*
