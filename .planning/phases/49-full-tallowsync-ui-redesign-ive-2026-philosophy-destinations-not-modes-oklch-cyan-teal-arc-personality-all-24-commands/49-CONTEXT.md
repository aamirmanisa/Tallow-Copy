# Phase 49: Full TallowSync UI Redesign - Context

**Gathered:** 2026-03-23
**Status:** Ready for planning
**Source:** Deep design research + user decisions

<domain>
## Phase Boundary

Complete UI redesign of TallowSync Tauri v2 desktop app applying Jony Ive 2026 design philosophy (destinations-not-modes), 2025-2026 design trends (OKLCH, Linear aesthetic, spring physics), and Arc Browser personality with user-customizable accent colors. All 24 CLI commands must have a UI home.

</domain>

<decisions>
## Implementation Decisions

### Visual Personality — Arc Browser Style
- User-customizable accent color (default: Cyan Teal #06B6D4)
- Deep navy warm dark background with personality
- Gradient-tinted sidebar
- Expressive, opinionated design

### Color System — OKLCH Cyan Teal
- Primary accent: oklch(0.72 0.19 192) — #06B6D4
- Base background: oklch(0.10 0.008 270) — warm dark violet
- Sidebar: DIMMER than content (Ive/Linear pattern)
- User color picker in settings to customize accent
- Semantic OKLCH tokens throughout

### Navigation — Ive's Destinations-Not-Modes
- NO mode tabs. Sidebar shows DESTINATIONS: Local, Connected, People, Vaults
- Drag file to PERSON = send. Drag to CONNECTED = sync. Drag to VAULT = encrypt.
- Icon sidebar rail (48px) on far left for section switching
- Expandable full sidebar (220px) with drives, network, people, vaults

### Layout — Compact Power User
- 28px row height (compact density)
- Platform-native window chrome (Windows — □ ✕ / Mac ● ● ●)
- Floating overlay transfer queue (bottom-right)
- Command palette (⌘K) with cmdk library

### 24 Command Organization (Ive's 3-Layer Model)
- Layer 1 SURFACE (4 items): Copy, Sync, Send, Chat — always visible
- Layer 2 ACCESSIBLE (9 items): right-click menu in 3 groups (Transfer, Protect, Verify)
- Layer 3 DISCOVERABLE (8 items): Settings + ⌘K command palette
- 7 commands ELIMINATED as explicit UI — absorbed into object behavior (decrypt=drag-out-of-vault, receive=auto-notification, unpack=double-click, etc.)

### Onboarding
- Interactive feature tour (spotlight overlay, 60s max, skippable)

### Conflict Resolution
- Inline diff panel (side-by-side, pick left/right/both)

### Sound
- Subtle sounds: chime on sync complete, tick on copy, tone on error

### Keyboard Shortcuts
- Standard default (Ctrl+C/V, arrows, Tab) + Vim mode opt-in in settings

### Design Trends Applied
- Noise texture (SVG feTurbulence 3.5% on cards)
- Squircle corners (corner-shape: squircle on modals/cards)
- Negative tracking on headings (-0.04em)
- Spring physics animations (Motion v12, tension 300, friction 26)
- Frosted glass on overlays only (backdrop-filter: blur(12px) saturate(180%))
- 5-layer stacked shadows at 0.04 opacity
- Inter Variable + Inter Display fonts
- Lucide icons (monochrome, consistent stroke weight)

### Ive 2026 Principles Applied
- Warmth over austerity (personality moments, celebrations)
- Ambient sync (background = invisible, only surface when human decision needed)
- Connection as design (visual link lines between sync pairs)
- Joy is not trivial (sound, animation, illustrated empty states)
- "Somebody gave a shit about me" — every detail crafted

</decisions>

<specifics>
## Specific Ideas

- Sidebar sections: LOCAL (Home/Docs/Downloads), CONNECTED (NAS/S3/devices), PEOPLE (contacts with online status), VAULTS (encrypted destinations)
- Right-click menu: 3 groups (Transfer: Send/Copy/Sync/Share | Protect: Encrypt/Pack | Verify: Hash/Validate/Watch)
- Transfer queue: floating overlay card bottom-right, expandable, shows active + completed
- Sync visual: drawn connection line or badge (→ for one-way, ↔ for two-way) in sidebar
- Empty states: illustrated line drawings with purpose statement
- Encryption: lock icon briefly glows green when connection verified
- Background sync: subtle pulse on sidebar destination icon
- Settings: 4 sections (Network, Security, Compliance, Appearance)

</specifics>

<deferred>
## Deferred Ideas

- Haptic feedback (requires Tauri haptic plugin, future)
- react-arborist for virtualized sidebar file tree (use simpler approach first)
- Full Rive animations (use CSS/Motion v12 first)

</deferred>

---

*Phase: 49-full-tallowsync-ui-redesign*
*Context gathered: 2026-03-23 via design research sessions*
