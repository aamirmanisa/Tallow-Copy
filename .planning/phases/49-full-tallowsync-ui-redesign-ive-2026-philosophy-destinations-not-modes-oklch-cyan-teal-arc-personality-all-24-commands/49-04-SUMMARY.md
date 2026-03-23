---
phase: 49-full-tallowsync-ui-redesign
plan: 04
subsystem: ui
tags: [dnd-kit, drag-and-drop, oklch, file-panel, compact-rows, destinations]

requires:
  - phase: 49-full-tallowsync-ui-redesign
    provides: "OKLCH accent system, CSS custom properties, design tokens (plan 01)"
  - phase: 49-full-tallowsync-ui-redesign
    provides: "IconRail and DestinationSidebar with section navigation (plan 02)"
provides:
  - "DndProvider wrapping app with DndContext and destination-based drop routing"
  - "DragPreview frosted glass overlay with file count badge"
  - "DroppableZone reusable accent-glow drop target wrapper"
  - "FileRow 28px compact draggable file row component"
  - "FilePanel redesigned with OKLCH tokens and 4 surface commands"
affects: [49-05, 49-06, 49-07]

tech-stack:
  added: []
  patterns: ["drag-to-destination interaction", "8px activation distance for click/drag disambiguation", "CSS custom property theming in file listing"]

key-files:
  created:
    - apps/tallowsync/src/components/dnd/DndProvider.tsx
    - apps/tallowsync/src/components/dnd/DragPreview.tsx
    - apps/tallowsync/src/components/dnd/DroppableZone.tsx
    - apps/tallowsync/src/components/panels/FileRow.tsx
  modified:
    - apps/tallowsync/src/components/panels/FilePanel.tsx
    - apps/tallowsync/src/styles/globals.css

key-decisions:
  - "PointerSensor with 8px distance constraint to prevent DnD from stealing single clicks"
  - "Toolbar shows 4 surface commands (Copy, Sync, Send, Chat) replacing old Delete/New/Encrypt buttons"
  - "DroppableZone uses ring-2 accent glow + scale-up for visual drop feedback"

patterns-established:
  - "Pattern: Drag payload from selection -- if dragged item in selection, drag all; otherwise drag just the one"
  - "Pattern: Drop routing via string IDs -- drop-connected/drop-people/drop-vaults/drop-panel-left/drop-panel-right"
  - "Pattern: 28px compact row density with 13px font for file listings"

requirements-completed: [TSUI-06, TSUI-07]

duration: 3min
completed: 2026-03-23
---

# Phase 49 Plan 04: Drag-to-Destination and FilePanel Redesign Summary

**DnD infrastructure with @dnd-kit routing drops to destinations (sync/send/encrypt/copy), 28px compact FileRow with useDraggable, and full OKLCH token migration in FilePanel**

## Performance

- **Duration:** 3 min
- **Started:** 2026-03-23T15:12:08Z
- **Completed:** 2026-03-23T15:15:03Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- Created DndProvider that wraps the app with DndContext and routes drops to 5 destination types
- Built DragPreview with frosted glass effect, file icon, name, and +N badge for multi-file drags
- Redesigned FilePanel: all zinc/blue Tailwind classes replaced with OKLCH CSS custom properties
- FileRow component at 28px height with useDraggable, accent selection highlight, and Ctrl/Shift multi-select

## Task Commits

Each task was committed atomically:

1. **Task 1: Create DnD infrastructure** - `752e7a8` (feat)
2. **Task 2: Redesign FilePanel with compact rows and OKLCH** - `5d34096` (feat)

## Files Created/Modified
- `apps/tallowsync/src/components/dnd/DndProvider.tsx` - DndContext wrapper with PointerSensor, drag start/end routing
- `apps/tallowsync/src/components/dnd/DragPreview.tsx` - Frosted glass drag overlay with file count badge
- `apps/tallowsync/src/components/dnd/DroppableZone.tsx` - Reusable droppable wrapper with accent ring on hover
- `apps/tallowsync/src/components/panels/FileRow.tsx` - 28px compact draggable file row with OKLCH tokens
- `apps/tallowsync/src/components/panels/FilePanel.tsx` - Redesigned with OKLCH vars, DroppableZone wrapping, 4 surface commands
- `apps/tallowsync/src/styles/globals.css` - Added drag-preview-in keyframe animation

## Decisions Made
- PointerSensor with 8px activation distance prevents accidental drags during clicks (per Pitfall 5 from research)
- Toolbar shows Copy/Sync/Send/Chat as the 4 surface commands; Delete/New/Encrypt removed (Delete moves to context menu, Encrypt is a vault destination)
- DragPreview uses inline styles for animation to avoid Tailwind class conflicts during drag overlay rendering

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Pre-existing TS error in bindings.ts (TAURI_CHANNEL import conflict from Phase 48) -- not caused by our changes, out of scope

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- DndProvider ready to wrap the App.tsx layout (integration in plan 05 or later)
- DroppableZone available for wrapping IconRail and DestinationSidebar items
- FileRow drag IDs match the file name convention used by the store's selectedFiles array
- All 3 dnd components and FileRow are exported and ready for import

## Self-Check: PASSED

- All 6 created/modified source files verified on disk
- Both task commits (752e7a8, 5d34096) verified in git log

---
*Phase: 49-full-tallowsync-ui-redesign*
*Completed: 2026-03-23*
