# Phase 49: Full TallowSync UI Redesign - Research

**Researched:** 2026-03-23
**Domain:** React UI architecture, OKLCH color systems, spring physics animation, command palettes, drag-and-drop, onboarding tours
**Confidence:** HIGH

## Summary

This phase transforms TallowSync from a traditional dual-pane file manager (Phase 48 output) into an Ive 2026 destinations-not-modes app with Arc Browser personality. The existing codebase has 28 files (14 components, 3 stores, 3 hooks, globals.css) built on React 19 + shadcn/ui + Tailwind v4 + Zustand + TanStack Query. The redesign keeps all Rust IPC and backend infrastructure untouched -- it is purely a frontend component architecture and styling transformation.

The key architectural change is replacing the current mode-based sidebar (Quick Access + Drives + Network) with a two-column navigation: a 48px icon rail for section switching (Local/Connected/People/Vaults) plus a 220px expandable detail panel. Files become draggable objects whose destination determines the action (drag to Person = send, drag to Connected = sync, drag to Vault = encrypt). This is Ive's "object-action" paradigm: select WHAT, then drop WHERE.

Tailwind v4 natively supports OKLCH in CSS custom properties, making the user-customizable accent color straightforward: a single `--accent-hue` CSS variable drives the entire theme. shadcn/ui's Command component wraps cmdk for the command palette. Motion v12 provides spring physics. The main risk areas are: react-joyride's React 19 compatibility (use custom spotlight instead), squircle corner-shape (Chrome 139+ only, use progressive enhancement), and sound playback in Tauri WebView (Web Audio API works but needs user interaction first).

**Primary recommendation:** Restructure App.tsx from `TitleBar > Sidebar + PanelGroup` to `TitleBar > IconRail + DestinationSidebar + ContentArea`, add DndContext wrapping for drag-to-destination, replace zinc color tokens with OKLCH semantic tokens driven by `--accent-hue`, and add cmdk command palette + floating transfer overlay.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
- User-customizable accent color (default: Cyan Teal #06B6D4)
- Deep navy warm dark background with personality
- Gradient-tinted sidebar
- Primary accent: oklch(0.72 0.19 192) -- #06B6D4
- Base background: oklch(0.10 0.008 270) -- warm dark violet
- Sidebar: DIMMER than content (Ive/Linear pattern)
- NO mode tabs. Sidebar shows DESTINATIONS: Local, Connected, People, Vaults
- Drag file to PERSON = send. Drag to CONNECTED = sync. Drag to VAULT = encrypt.
- Icon sidebar rail (48px) on far left for section switching
- Expandable full sidebar (220px) with drives, network, people, vaults
- 28px row height (compact density)
- Platform-native window chrome (Windows -- square X / Mac -- traffic lights)
- Floating overlay transfer queue (bottom-right)
- Command palette with cmdk library
- Layer 1 SURFACE (4 items): Copy, Sync, Send, Chat -- always visible
- Layer 2 ACCESSIBLE (9 items): right-click menu in 3 groups (Transfer, Protect, Verify)
- Layer 3 DISCOVERABLE (8 items): Settings + command palette
- 7 commands ELIMINATED as explicit UI -- absorbed into object behavior
- Interactive feature tour (spotlight overlay, 60s max, skippable)
- Inline diff panel (side-by-side, pick left/right/both)
- Subtle sounds: chime on sync complete, tick on copy, tone on error
- Standard default + Vim mode opt-in in settings
- Noise texture (SVG feTurbulence 3.5% on cards)
- Squircle corners (corner-shape: squircle on modals/cards)
- Negative tracking on headings (-0.04em)
- Spring physics animations (Motion v12, tension 300, friction 26)
- Frosted glass on overlays only (backdrop-filter: blur(12px) saturate(180%))
- 5-layer stacked shadows at 0.04 opacity
- Inter Variable + Inter Display fonts
- Lucide icons (monochrome, consistent stroke weight)

### Claude's Discretion
- Component decomposition strategy (how to split existing components)
- State management evolution (how to extend Zustand stores)
- Animation choreography details
- Empty state illustration approach (SVG inline vs imported)
- Sound file format and embedding strategy

### Deferred Ideas (OUT OF SCOPE)
- Haptic feedback (requires Tauri haptic plugin, future)
- react-arborist for virtualized sidebar file tree (use simpler approach first)
- Full Rive animations (use CSS/Motion v12 first)
</user_constraints>

## Standard Stack

### Core (already installed from Phase 48)

| Library | Version | Purpose | Status |
|---------|---------|---------|--------|
| React | 19.x | UI framework | Installed |
| Tailwind CSS | 4.x | Styling with native OKLCH | Installed |
| shadcn/ui | latest | Component primitives | Installed (button, card, dialog, input, label, switch, tabs) |
| Zustand | 5.x | Global UI state | Installed |
| TanStack Query | 5.x | Tauri command caching | Installed |
| react-resizable-panels | 2.x | Split panes | Installed |
| Lucide React | 0.500+ | Icons | Installed |
| Motion | 12.x | Spring physics animations | Installed |

### New Dependencies for Phase 49

| Library | Version | Purpose | Why Needed |
|---------|---------|---------|------------|
| cmdk | 1.0.x | Command palette engine | Locked decision: command palette. shadcn/ui Command wraps this. |
| @dnd-kit/core | 6.x | Drag-and-drop framework | Drag-to-destination paradigm (file to Person/Connected/Vault) |
| @dnd-kit/utilities | 3.x | DnD helpers | Transform utilities for drag overlay |
| @floating-ui/react | 0.27.x | Floating overlay positioning | Transfer queue floating card, context menus |
| react-hotkeys-hook | 4.x | Keyboard shortcut management | Vim mode opt-in, scoped shortcuts |
| use-sound | 4.x | Sound effect playback | Web Audio API wrapper for chime/tick/tone sounds |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| @dnd-kit/core | react-dnd | dnd-kit is more modern, better TypeScript, smaller bundle |
| @floating-ui/react | Radix Popover | Floating UI is lower-level, gives exact positioning control for transfer overlay |
| use-sound | Raw Web Audio API | use-sound wraps howler.js, handles Tauri WebView quirks |
| react-hotkeys-hook | Custom useEffect listeners | Library handles scoping, sequential keys (vim g>i), modifier combos |
| Custom spotlight tour | react-joyride | react-joyride has React 19 compatibility issues; custom is ~100 lines with Floating UI |

**Installation:**
```bash
cd apps/tallowsync
npm install cmdk @dnd-kit/core @dnd-kit/utilities @floating-ui/react react-hotkeys-hook use-sound
npx shadcn@latest add command context-menu dropdown-menu popover separator tooltip scroll-area badge
```

**Font installation:**
```bash
# Inter Variable from Google Fonts CDN (add to index.html <head>)
# <link href="https://fonts.googleapis.com/css2?family=Inter:opsz,wght@14..32,100..900&display=swap" rel="stylesheet">
```

## Architecture Patterns

### Current Component Tree (Phase 48)
```
App.tsx
  QueryClientProvider
    TitleBar
    Sidebar (200px, collapsible to 40px)
    PanelGroup (vertical)
      Panel (file panels area)
        PanelGroup (horizontal)
          FilePanel (left)
          FilePanel (right)
      TransferQueue (bottom dock)
    StatusBar
    EncryptDialog
    SyncConfigDialog
    SettingsDialog
```

### Target Component Tree (Phase 49)
```
App.tsx
  QueryClientProvider
    DndContext                          # NEW: wraps entire app for drag-to-destination
      ThemeProvider                     # NEW: manages accent color CSS vars
        TitleBar                        # MODIFIED: native chrome, smaller, accent-tinted
        div.app-body
          IconRail (48px)              # NEW: section switching (Local/Connected/People/Vaults)
          DestinationSidebar (220px)   # REWRITE of Sidebar: destinations, not modes
          ContentArea
            Toolbar (4 surface items)  # REWRITE of FilePanel toolbar
            PanelGroup (horizontal)
              FilePanel (left)         # MODIFIED: 28px rows, drag source, accent selection
              FilePanel (right)        # MODIFIED: 28px rows, drag source, accent selection
        TransferOverlay                # NEW: floating card bottom-right (replaces docked panel)
        CommandPalette                 # NEW: cmdk-based, all 24 commands
        ContextMenuProvider            # NEW: right-click with 3 groups
        SpotlightTour                  # NEW: onboarding overlay
        SoundManager                   # NEW: Web Audio for chimes/ticks
        StatusBar                      # MODIFIED: minimal, accent-colored
        EncryptDialog                  # KEEP
        SyncConfigDialog               # KEEP
        SettingsDialog                 # MODIFIED: add Appearance section with color picker
      DragOverlay                      # NEW: floating preview during drag
```

### Pattern 1: OKLCH Accent Color System with CSS Custom Properties

**What:** A single CSS variable `--accent-hue` (default: 192) drives the entire color theme. All accent colors are computed via OKLCH relative to this hue.
**When to use:** Every component that uses accent/brand color.

```css
/* globals.css */
:root {
  /* User-customizable accent hue (0-360) */
  --accent-hue: 192;

  /* Computed accent palette via OKLCH */
  --accent-50:  oklch(0.97 0.02 var(--accent-hue));
  --accent-100: oklch(0.93 0.04 var(--accent-hue));
  --accent-200: oklch(0.86 0.08 var(--accent-hue));
  --accent-300: oklch(0.78 0.12 var(--accent-hue));
  --accent-400: oklch(0.72 0.16 var(--accent-hue));
  --accent-500: oklch(0.72 0.19 var(--accent-hue)); /* Primary accent */
  --accent-600: oklch(0.60 0.18 var(--accent-hue));
  --accent-700: oklch(0.50 0.16 var(--accent-hue));
  --accent-800: oklch(0.40 0.12 var(--accent-hue));
  --accent-900: oklch(0.30 0.08 var(--accent-hue));

  /* Semantic surfaces */
  --surface-base:    oklch(0.10 0.008 270);  /* Warm dark violet */
  --surface-sidebar: oklch(0.08 0.010 270);  /* Dimmer than content */
  --surface-card:    oklch(0.13 0.006 270);
  --surface-hover:   oklch(0.16 0.008 270);
  --surface-active:  oklch(0.18 0.010 var(--accent-hue) / 0.15);

  /* Text hierarchy */
  --text-primary:   oklch(0.95 0.005 270);
  --text-secondary: oklch(0.70 0.005 270);
  --text-tertiary:  oklch(0.50 0.005 270);

  /* Sidebar gradient (Arc-style) */
  --sidebar-gradient: linear-gradient(
    180deg,
    oklch(0.12 0.04 var(--accent-hue)) 0%,
    oklch(0.08 0.01 270) 100%
  );
}
```

```typescript
// ThemeProvider.tsx
export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const accentHue = useSettingsStore((s) => s.accentHue);

  useEffect(() => {
    document.documentElement.style.setProperty('--accent-hue', String(accentHue));
  }, [accentHue]);

  return <>{children}</>;
}
```

### Pattern 2: Icon Rail + Destination Sidebar

**What:** Two-column navigation replacing the single sidebar. Icon rail shows 4 section icons; destination sidebar shows the contents of the selected section.
**When to use:** Primary navigation structure.

```typescript
// IconRail.tsx -- 48px fixed rail
type Section = 'local' | 'connected' | 'people' | 'vaults';

const SECTIONS: { id: Section; icon: LucideIcon; label: string }[] = [
  { id: 'local',     icon: HardDrive, label: 'Local' },
  { id: 'connected', icon: Globe,     label: 'Connected' },
  { id: 'people',    icon: Users,     label: 'People' },
  { id: 'vaults',    icon: Lock,      label: 'Vaults' },
];

// Each icon is a droppable zone (file drop = action):
// Drop on Connected = sync dialog
// Drop on People = send dialog
// Drop on Vaults = encrypt dialog
```

### Pattern 3: Drag-to-Destination with @dnd-kit

**What:** Files are draggable. Sidebar destinations are droppable. Drop determines action.
**When to use:** Core interaction paradigm.

```typescript
// DragContext wrapper in App.tsx
import { DndContext, DragOverlay, useSensor, useSensors, PointerSensor } from '@dnd-kit/core';

function AppContent() {
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 8 } })
  );
  const [draggedFiles, setDraggedFiles] = useState<string[]>([]);

  const handleDragEnd = (event: DragEndEvent) => {
    const { over } = event;
    if (!over) return;

    switch (over.id) {
      case 'drop-connected': openSyncDialog(draggedFiles); break;
      case 'drop-people':    openSendDialog(draggedFiles); break;
      case 'drop-vaults':    openEncryptDialog(draggedFiles); break;
      case 'drop-panel-left':  copyToPanel('left', draggedFiles); break;
      case 'drop-panel-right': copyToPanel('right', draggedFiles); break;
    }
    setDraggedFiles([]);
  };

  return (
    <DndContext sensors={sensors} onDragEnd={handleDragEnd}>
      {/* ... app content ... */}
      <DragOverlay>
        {draggedFiles.length > 0 && (
          <DragPreview files={draggedFiles} />
        )}
      </DragOverlay>
    </DndContext>
  );
}
```

### Pattern 4: Floating Transfer Overlay with Floating UI

**What:** Transfer queue as a floating card anchored to bottom-right, not a docked panel.
**When to use:** Replaces the current PanelGroup-based TransferQueue.

```typescript
// TransferOverlay.tsx
import { useFloating, offset, shift, autoUpdate } from '@floating-ui/react';

export function TransferOverlay() {
  const jobs = useTransferStore((s) => s.jobs);
  const [expanded, setExpanded] = useState(false);

  // Fixed position bottom-right, no reference element needed
  // Use CSS: position: fixed; bottom: 48px; right: 16px;
  // Floating UI used for expand/collapse animation positioning

  if (jobs.length === 0) return null;

  return (
    <motion.div
      className="fixed bottom-12 right-4 z-50"
      initial={{ y: 20, opacity: 0 }}
      animate={{ y: 0, opacity: 1 }}
      transition={{ type: 'spring', stiffness: 300, damping: 26 }}
    >
      {/* Card with frosted glass */}
      <div className="rounded-xl backdrop-blur-[12px] saturate-[180%] bg-[var(--surface-card)]/80 shadow-layered border border-white/5">
        {/* ... transfer items ... */}
      </div>
    </motion.div>
  );
}
```

### Pattern 5: Command Palette with shadcn Command (cmdk)

**What:** All 24 commands accessible via Ctrl+K / Cmd+K.
**When to use:** Layer 3 discoverable commands + quick access to any action.

```typescript
// CommandPalette.tsx
import { CommandDialog, CommandInput, CommandList, CommandEmpty, CommandGroup, CommandItem } from '@/components/ui/command';

const COMMAND_GROUPS = [
  {
    heading: 'Transfer',
    items: [
      { label: 'Copy files', shortcut: 'Ctrl+C', action: 'copy' },
      { label: 'Delta sync', shortcut: 'Ctrl+S', action: 'sync' },
      { label: 'Send to peer', shortcut: 'Ctrl+Shift+S', action: 'send' },
      { label: 'Start chat', action: 'chat' },
    ]
  },
  {
    heading: 'Protect',
    items: [
      { label: 'Encrypt files', action: 'encrypt' },
      { label: 'Pack archive', action: 'pack' },
      { label: 'Hash verify', action: 'hash' },
    ]
  },
  // ... more groups
];
```

### Pattern 6: SVG Noise Texture Overlay

**What:** Subtle grain texture on card surfaces for tactile quality.
**When to use:** Cards, modals, sidebar.

```tsx
// NoiseTexture.tsx -- inline SVG, no external file
export function NoiseTexture({ opacity = 0.035 }: { opacity?: number }) {
  return (
    <svg className="absolute inset-0 w-full h-full pointer-events-none" style={{ opacity }}>
      <filter id="noise">
        <feTurbulence type="fractalNoise" baseFrequency="0.65" numOctaves="3" stitchTiles="stitch" />
      </filter>
      <rect width="100%" height="100%" filter="url(#noise)" />
    </svg>
  );
}

// Usage on cards:
<div className="relative overflow-hidden rounded-xl">
  <NoiseTexture />
  {/* card content */}
</div>
```

### Pattern 7: Layered Shadow System

**What:** 5-layer stacked shadows for depth without heaviness.
**When to use:** Cards, modals, floating elements.

```css
/* Tailwind v4 @theme extension */
@theme inline {
  --shadow-layered:
    0 1px 2px oklch(0 0 0 / 0.04),
    0 2px 4px oklch(0 0 0 / 0.04),
    0 4px 8px oklch(0 0 0 / 0.04),
    0 8px 16px oklch(0 0 0 / 0.04),
    0 16px 32px oklch(0 0 0 / 0.04);
}
```

### Anti-Patterns to Avoid

- **Hardcoded hex colors:** NEVER use `#06B6D4` or `bg-blue-500` directly. Always use OKLCH CSS variables so the accent color picker works.
- **Mode-based navigation:** NEVER add tabs that switch between "Files/Transfer/Settings" modes. Destinations are always visible in the sidebar.
- **Docked transfer panel:** The transfer queue is a FLOATING overlay, not a resizable panel in the PanelGroup.
- **Blocking animations:** Spring physics should NEVER block user interaction. Use `layout` prop on Motion components, not `animatePresence` with exit delays on critical paths.
- **Giant context menu:** Right-click menu has EXACTLY 3 groups (Transfer 4 items, Protect 2 items, Verify 3 items = 9 total). Do not add more.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Command palette | Custom search + modal | shadcn Command (wraps cmdk) | Fuzzy search, keyboard nav, grouping, accessible |
| Drag and drop | Custom mouse event tracking | @dnd-kit/core | Touch support, accessibility, drag overlay, collision detection |
| Floating positioning | Manual CSS fixed/absolute | @floating-ui/react | Viewport collision avoidance, auto-update on scroll/resize |
| Keyboard shortcuts | Custom useEffect + keydown | react-hotkeys-hook | Scoping, sequential keys, modifier combos, enabled/disabled |
| Sound playback | Raw `new Audio()` | use-sound (howler.js) | Handles WebView quirks, sprite support, volume control |
| Color picker | Custom canvas HSL picker | Radix color picker or simple hue slider | OKLCH hue is a single 0-360 value, slider is sufficient |
| Context menu | Custom div on contextmenu event | shadcn ContextMenu (Radix) | Accessible, keyboard nav, submenus, portal rendering |
| Squircle corners | SVG clip-path masks | CSS `corner-shape: squircle` + fallback `border-radius` | Progressive enhancement, zero JS |

## Common Pitfalls

### Pitfall 1: OKLCH var() Computation Limits
**What goes wrong:** CSS `oklch(0.72 0.19 var(--accent-hue))` does NOT work in all contexts because OKLCH channels can't use `var()` in some older browsers.
**Why it happens:** OKLCH relative color syntax requires full browser support for calc-in-color-functions.
**How to avoid:** Pre-compute the full accent palette in the ThemeProvider and set individual CSS vars (`--accent-500: oklch(0.72 0.19 192)`) rather than trying to compose OKLCH dynamically. When the user changes the hue, recompute and set all 10 accent shade variables.
**Warning signs:** Accent color appears as fallback/black on some systems.

### Pitfall 2: react-joyride React 19 Incompatibility
**What goes wrong:** react-joyride v2 doesn't work with React 19. The v3 beta (@next) has spotlight click-through bugs.
**Why it happens:** Library hasn't been updated for React 19's new ref handling and concurrent features.
**How to avoid:** Build a custom SpotlightTour component (~100-150 lines). Use a full-screen overlay div with a CSS `clip-path` hole around the target element. Position tooltip with Floating UI. 5-7 steps, skippable, stored in Zustand.
**Warning signs:** Blank overlays, click events not reaching spotlight targets, console errors about deprecated APIs.

### Pitfall 3: corner-shape: squircle Browser Support
**What goes wrong:** Only Chrome 139+ (Chromium-based) supports `corner-shape: squircle` as of March 2026. ~66% browser coverage.
**Why it happens:** CSS spec is new; Firefox and Safari haven't shipped it yet.
**How to avoid:** Use progressive enhancement. Default to `border-radius: 12px`. Add `corner-shape: squircle` as an enhancement. In Tauri WebView (which uses system Chromium/WebView2), this WILL work on Windows 11 and recent macOS. Test that the fallback looks acceptable.
**Warning signs:** Squircle appears on dev machine but not on user machines with older WebView2.

### Pitfall 4: Sound Autoplay in Tauri WebView
**What goes wrong:** Sounds don't play on first action because Web Audio API requires user gesture.
**Why it happens:** Browser autoplay policy applies to Tauri WebView too.
**How to avoid:** Initialize AudioContext on first user click (any click). Use-sound handles this with a lazy init pattern. Alternatively, play a silent 1ms sound on first interaction to "unlock" the audio context.
**Warning signs:** First copy/sync produces no sound; subsequent ones work fine.

### Pitfall 5: DnD Conflicting with Text Selection and File Click
**What goes wrong:** @dnd-kit captures pointer events, preventing normal click-to-select and double-click-to-open in FilePanel.
**Why it happens:** DnD sensors activate on pointer down, overriding default click behavior.
**How to avoid:** Use `activationConstraint: { distance: 8 }` on PointerSensor so dragging only activates after 8px of mouse movement. Clicks (no movement) pass through normally.
**Warning signs:** Files can't be clicked or double-clicked; everything triggers a drag.

### Pitfall 6: Platform-Native Window Chrome Switch
**What goes wrong:** Phase 48 uses `decorations: false` (frameless) with custom TitleBar. Phase 49 CONTEXT says "platform-native window chrome."
**Why it happens:** Design decision changed between phases.
**How to avoid:** Set `decorations: true` in tauri.conf.json. Remove the custom minimize/maximize/close buttons from TitleBar.tsx. Keep the TitleBar as a toolbar-only area (app icon, breadcrumb, search). This is actually SIMPLER than the current implementation.
**Warning signs:** Double title bars if both native and custom are active.

## Code Examples

### OKLCH Theme with Dynamic Accent (verified pattern)

```typescript
// src/lib/theme.ts
const OKLCH_SHADES = [
  { name: '50',  l: 0.97, c: 0.02 },
  { name: '100', l: 0.93, c: 0.04 },
  { name: '200', l: 0.86, c: 0.08 },
  { name: '300', l: 0.78, c: 0.12 },
  { name: '400', l: 0.72, c: 0.16 },
  { name: '500', l: 0.72, c: 0.19 },  // Primary
  { name: '600', l: 0.60, c: 0.18 },
  { name: '700', l: 0.50, c: 0.16 },
  { name: '800', l: 0.40, c: 0.12 },
  { name: '900', l: 0.30, c: 0.08 },
];

export function applyAccentHue(hue: number) {
  const root = document.documentElement;
  for (const shade of OKLCH_SHADES) {
    root.style.setProperty(
      `--accent-${shade.name}`,
      `oklch(${shade.l} ${shade.c} ${hue})`
    );
  }
  // Sidebar gradient
  root.style.setProperty(
    '--sidebar-gradient',
    `linear-gradient(180deg, oklch(0.12 0.04 ${hue}) 0%, oklch(0.08 0.01 270) 100%)`
  );
}
```

### Spring Physics Configuration (Motion v12)

```typescript
// src/lib/animations.ts
// Ive 2026: tension 300, friction 26 maps to Motion's stiffness/damping
export const springs = {
  // UI elements (buttons, cards)
  snappy: { type: 'spring' as const, stiffness: 300, damping: 26 },
  // Overlays (transfer queue, command palette)
  gentle: { type: 'spring' as const, stiffness: 200, damping: 24 },
  // Micro-interactions (icon hover, selection)
  quick:  { type: 'spring' as const, stiffness: 400, damping: 30 },
};

// Usage:
// <motion.div transition={springs.snappy} animate={{ scale: 1 }} />
```

### Custom Spotlight Tour (replaces react-joyride)

```typescript
// src/components/SpotlightTour.tsx
interface TourStep {
  target: string;           // CSS selector
  title: string;
  description: string;
  position: 'top' | 'bottom' | 'left' | 'right';
}

const TOUR_STEPS: TourStep[] = [
  { target: '[data-tour="icon-rail"]', title: 'Navigate Destinations', description: 'Switch between Local files, Connected devices, People, and Vaults.', position: 'right' },
  { target: '[data-tour="sidebar"]', title: 'Your Destinations', description: 'Drag files here to send, sync, or encrypt.', position: 'right' },
  { target: '[data-tour="toolbar"]', title: 'Quick Actions', description: 'Copy, Sync, Send, and Chat -- your 4 most-used actions.', position: 'bottom' },
  { target: '[data-tour="cmd-k"]', title: 'Command Palette', description: 'Press Ctrl+K to find any command instantly.', position: 'bottom' },
  { target: '[data-tour="transfer-overlay"]', title: 'Transfer Queue', description: 'Track all active and completed transfers.', position: 'left' },
];

// Implementation: overlay div with clip-path polygon hole around target getBoundingClientRect()
// Tooltip positioned with @floating-ui/react offset from target
```

### Context Menu with 3 Groups

```typescript
// src/components/FileContextMenu.tsx
import { ContextMenu, ContextMenuContent, ContextMenuGroup, ContextMenuTrigger, ContextMenuItem, ContextMenuSeparator } from '@/components/ui/context-menu';

export function FileContextMenu({ children }: { children: React.ReactNode }) {
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-56">
        {/* Group 1: Transfer */}
        <ContextMenuGroup>
          <ContextMenuItem>Send to peer...</ContextMenuItem>
          <ContextMenuItem>Copy to...</ContextMenuItem>
          <ContextMenuItem>Delta sync...</ContextMenuItem>
          <ContextMenuItem>Share link...</ContextMenuItem>
        </ContextMenuGroup>
        <ContextMenuSeparator />
        {/* Group 2: Protect */}
        <ContextMenuGroup>
          <ContextMenuItem>Encrypt...</ContextMenuItem>
          <ContextMenuItem>Pack archive...</ContextMenuItem>
        </ContextMenuGroup>
        <ContextMenuSeparator />
        {/* Group 3: Verify */}
        <ContextMenuGroup>
          <ContextMenuItem>Hash verify</ContextMenuItem>
          <ContextMenuItem>Validate file</ContextMenuItem>
          <ContextMenuItem>Watch for changes</ContextMenuItem>
        </ContextMenuGroup>
      </ContextMenuContent>
    </ContextMenu>
  );
}
```

### Sound Manager

```typescript
// src/hooks/useAppSounds.ts
import useSound from 'use-sound';

// Embed tiny WAV/MP3 files in public/ directory
// Or use Web Audio API oscillator for pure tones (no files needed)
export function useAppSounds() {
  const soundEnabled = useSettingsStore((s) => s.soundEnabled);

  const [playChime] = useSound('/sounds/chime.mp3', { volume: 0.3, soundEnabled });
  const [playTick]  = useSound('/sounds/tick.mp3', { volume: 0.2, soundEnabled });
  const [playError] = useSound('/sounds/error.mp3', { volume: 0.25, soundEnabled });

  return { playChime, playTick, playError };
}

// Alternative: pure oscillator tones (zero external files)
export function playTone(frequency: number, duration: number, volume = 0.1) {
  const ctx = new AudioContext();
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.frequency.value = frequency;
  gain.gain.value = volume;
  osc.connect(gain).connect(ctx.destination);
  osc.start();
  gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + duration / 1000);
  osc.stop(ctx.currentTime + duration / 1000);
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| HSL color tokens | OKLCH color tokens | Tailwind v4 (Jan 2025) | Perceptually uniform, wider gamut, P3 display support |
| framer-motion package | motion package | Motion v12 (2025) | Same API, renamed package, smaller bundle |
| border-radius only | corner-shape: squircle | Chrome 139 (2026) | True iOS/macOS-style continuous curves |
| Opacity-only dark mode | OKLCH with chroma for dark | 2025 | Richer dark themes with color personality |
| Mode tabs (Files/Sync/Settings) | Destination sidebar (Ive 2026) | 2025-2026 design trend | Object-action paradigm, less cognitive load |
| Flat shadows | Multi-layer stacked shadows | 2024-2025 trend | Depth without heaviness |

**Deprecated/outdated:**
- `framer-motion` package name (now just `motion` -- same library, new name)
- react-joyride with React 19 (incompatible, use custom spotlight)
- HSL-based Tailwind themes (OKLCH is native in v4)

## Open Questions

1. **Inter Display font availability**
   - What we know: Inter Variable is widely available via Google Fonts. Inter Display is a separate optical size.
   - What's unclear: Whether Inter's `opsz` axis in the variable font covers the Display variant or if a separate file is needed.
   - Recommendation: Use Inter Variable with `font-variation-settings: 'opsz' 28` for headings. The variable font includes the Display optical size. Single font file, no extra download.

2. **Sound file format and size budget**
   - What we know: Need 3 sounds (chime, tick, error). Can use MP3, WAV, or pure Web Audio oscillator.
   - What's unclear: Whether to embed sound files or use oscillator-generated tones.
   - Recommendation: Use oscillator-generated tones (zero file size, zero loading). Chime = 880Hz sine 150ms. Tick = 1200Hz sine 50ms. Error = 440Hz + 330Hz square 200ms. Can always upgrade to sampled sounds later.

3. **Vim mode complexity**
   - What we know: react-hotkeys-hook supports sequential keys (g>j). Settings has Vim mode toggle.
   - What's unclear: How many vim keybindings to implement (minimal j/k/g/G or full vim-like).
   - Recommendation: Start with navigation only: j/k (up/down), g/G (top/bottom), / (search/filter), Enter (open), Backspace (parent), y (copy), d (delete). ~15 bindings total. Full vim is out of scope.

## Existing Code Impact Analysis

### Files to REWRITE (new structure needed)
| File | Reason |
|------|--------|
| `src/App.tsx` | Add DndContext, ThemeProvider, new layout structure |
| `src/components/layout/Sidebar.tsx` | Replace with IconRail + DestinationSidebar |
| `src/components/layout/TitleBar.tsx` | Switch to native chrome, remove window controls |
| `src/components/panels/TransferQueue.tsx` | Replace docked panel with floating overlay |
| `src/styles/globals.css` | Complete OKLCH token system overhaul |
| `src/lib/store.ts` | Add section state, drag state, accent color |
| `src/lib/settings-store.ts` | Add accentHue, soundEnabled, vimMode |

### Files to MODIFY (extend existing)
| File | Changes |
|------|---------|
| `src/components/panels/FilePanel.tsx` | 28px rows, useDraggable on items, accent colors, context menu wrap |
| `src/components/layout/StatusBar.tsx` | Accent-tinted, minimal |
| `src/components/dialogs/SettingsDialog.tsx` | Add Appearance tab with color picker, sound toggle, vim toggle |
| `src/hooks/useKeyboardShortcuts.ts` | Add vim mode conditional bindings |
| `src/lib/tauri.ts` | Unchanged (Rust IPC layer stays) |
| `src/bindings.ts` | Unchanged (auto-generated) |

### Files to CREATE
| File | Purpose |
|------|---------|
| `src/components/layout/IconRail.tsx` | 48px section switcher |
| `src/components/layout/DestinationSidebar.tsx` | Expandable destination panel |
| `src/components/CommandPalette.tsx` | cmdk-based command menu |
| `src/components/FileContextMenu.tsx` | Right-click 3-group menu |
| `src/components/TransferOverlay.tsx` | Floating transfer card |
| `src/components/SpotlightTour.tsx` | Custom onboarding overlay |
| `src/components/DragPreview.tsx` | File drag overlay preview |
| `src/components/shared/NoiseTexture.tsx` | SVG noise overlay |
| `src/components/shared/EmptyState.tsx` | Illustrated empty states |
| `src/components/dialogs/ConflictDialog.tsx` | Side-by-side diff panel |
| `src/lib/theme.ts` | OKLCH accent computation |
| `src/lib/animations.ts` | Spring physics presets |
| `src/hooks/useAppSounds.ts` | Sound effect management |
| `src/hooks/useDragToDestination.ts` | DnD orchestration hook |

## Sources

### Primary (HIGH confidence)
- [Tailwind CSS v4 OKLCH Colors](https://tailwindcss.com/docs/colors) -- Native OKLCH support, `@theme` syntax, CSS custom properties
- [Motion for React docs](https://motion.dev/docs/react) -- Spring physics, transition config, layout animations
- [shadcn/ui Command component](https://ui.shadcn.com/docs/components/radix/command) -- cmdk wrapper, CommandDialog, grouping
- [@dnd-kit docs](https://dndkit.com/) -- useDraggable, useDroppable, DragOverlay, sensors
- [Floating UI React](https://floating-ui.com/docs/react) -- useFloating, offset, shift, autoUpdate
- [react-hotkeys-hook](https://react-hotkeys-hook.vercel.app/) -- useHotkeys, scopes, sequential keys
- [MDN corner-shape](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/corner-shape) -- Squircle browser support
- [Chrome Status: corner-shape](https://chromestatus.com/feature/5357329815699456) -- Chrome 139+ implementation

### Secondary (MEDIUM confidence)
- [Evil Martians OKLCH dynamic themes](https://evilmartians.com/chronicles/better-dynamic-themes-in-tailwind-with-oklch-color-magic) -- OKLCH palette generation technique
- [Arc browser CSS variables](https://ginger.wtf/posts/creating-a-theme-using-arc/) -- How Arc exposes accent color via CSS custom properties
- [Smashing Magazine corner-shape](https://www.smashingmagazine.com/2026/03/beyond-border-radius-css-corner-shape-property-ui/) -- Progressive enhancement strategy
- [CSS-Tricks grainy gradients](https://css-tricks.com/grainy-gradients/) -- SVG feTurbulence noise overlay technique
- [Evaluating tour libraries](https://sandroroth.com/blog/evaluating-tour-libraries/) -- react-joyride React 19 issues

### Tertiary (LOW confidence)
- use-sound package: works in browser contexts but Tauri WebView audio behavior may need testing
- Oscillator-generated tones: untested in Tauri WebView specifically, but Web Audio API is standard

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all libraries are stable, widely used, already partially installed
- Architecture: HIGH -- component restructuring is clear, all patterns verified against library docs
- OKLCH theming: HIGH -- Tailwind v4 native support, verified approach
- Drag-to-destination: HIGH -- @dnd-kit well-documented pattern
- Pitfalls: HIGH -- React 19 joyride issue verified, squircle support confirmed limited
- Sound: MEDIUM -- Web Audio in Tauri WebView needs runtime testing
- Vim mode: MEDIUM -- scope of keybindings is discretionary

**Research date:** 2026-03-23
**Valid until:** 2026-04-23 (all libraries are stable releases)
