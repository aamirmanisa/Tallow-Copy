/**
 * Shared type definitions for the destinations-not-modes architecture.
 *
 * The 24-command taxonomy follows Ive's 3-layer model:
 * - Layer 1 SURFACE (4): Always visible in toolbar
 * - Layer 2 ACCESSIBLE (9): Right-click menu in 3 groups
 * - Layer 3 DISCOVERABLE (8): Settings + command palette
 *
 * 7 commands are ELIMINATED as explicit UI, absorbed into object behavior:
 *   decrypt     -> drag out of vault
 *   receive     -> auto-notification
 *   unpack      -> double-click archive
 *   audit-transfers -> settings panel
 *   validate-file   -> right-click verify
 *   retain       -> settings panel
 *   live-view    -> connected section
 */

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

export type Section = "local" | "connected" | "people" | "vaults";

export type DestinationDrop =
  | "drop-connected"
  | "drop-people"
  | "drop-vaults"
  | "drop-panel-left"
  | "drop-panel-right";

// ---------------------------------------------------------------------------
// Command system
// ---------------------------------------------------------------------------

export interface CommandItem {
  id: string;
  label: string;
  shortcut?: string;
  icon?: string;
  action: string;
  layer: 1 | 2 | 3;
  group: "transfer" | "protect" | "verify" | "settings" | "navigation";
}

export interface CommandGroup {
  heading: string;
  items: CommandItem[];
}

// ---------------------------------------------------------------------------
// Layer 1 SURFACE -- always visible in toolbar (4 items)
// ---------------------------------------------------------------------------

export const SURFACE_COMMANDS: CommandItem[] = [
  {
    id: "copy",
    label: "Copy",
    shortcut: "Ctrl+C",
    icon: "Copy",
    action: "copy",
    layer: 1,
    group: "transfer",
  },
  {
    id: "sync",
    label: "Delta Sync",
    shortcut: "Ctrl+S",
    icon: "RefreshCw",
    action: "sync",
    layer: 1,
    group: "transfer",
  },
  {
    id: "send",
    label: "Send",
    shortcut: "Ctrl+Shift+S",
    icon: "Send",
    action: "send",
    layer: 1,
    group: "transfer",
  },
  {
    id: "chat",
    label: "Chat",
    shortcut: "Ctrl+Shift+C",
    icon: "MessageSquare",
    action: "chat",
    layer: 1,
    group: "transfer",
  },
];

// ---------------------------------------------------------------------------
// Layer 2 ACCESSIBLE -- right-click menu, 3 groups (9 items)
// ---------------------------------------------------------------------------

export const ACCESSIBLE_COMMANDS: CommandItem[] = [
  // Transfer group (4)
  {
    id: "send-ctx",
    label: "Send to Peer",
    icon: "Send",
    action: "send",
    layer: 2,
    group: "transfer",
  },
  {
    id: "copy-ctx",
    label: "Copy to...",
    icon: "Copy",
    action: "copy",
    layer: 2,
    group: "transfer",
  },
  {
    id: "sync-ctx",
    label: "Sync with...",
    icon: "RefreshCw",
    action: "sync",
    layer: 2,
    group: "transfer",
  },
  {
    id: "share",
    label: "Share Link",
    icon: "Share2",
    action: "share",
    layer: 2,
    group: "transfer",
  },
  // Protect group (2)
  {
    id: "encrypt",
    label: "Encrypt",
    icon: "Lock",
    action: "encrypt",
    layer: 2,
    group: "protect",
  },
  {
    id: "pack",
    label: "Pack Archive",
    icon: "Package",
    action: "pack",
    layer: 2,
    group: "protect",
  },
  // Verify group (3)
  {
    id: "hash",
    label: "Hash / Verify",
    icon: "Hash",
    action: "hash",
    layer: 2,
    group: "verify",
  },
  {
    id: "validate",
    label: "Validate File",
    icon: "CheckCircle",
    action: "validate",
    layer: 2,
    group: "verify",
  },
  {
    id: "watch",
    label: "Watch for Changes",
    icon: "Eye",
    action: "watch",
    layer: 2,
    group: "verify",
  },
];

// ---------------------------------------------------------------------------
// Layer 3 DISCOVERABLE -- settings + command palette (8 items)
// ---------------------------------------------------------------------------

export const DISCOVERABLE_COMMANDS: CommandItem[] = [
  {
    id: "settings",
    label: "Settings",
    shortcut: "Ctrl+,",
    icon: "Settings",
    action: "settings",
    layer: 3,
    group: "settings",
  },
  {
    id: "speed-test",
    label: "Speed Test",
    icon: "Gauge",
    action: "speed-test",
    layer: 3,
    group: "settings",
  },
  {
    id: "signal",
    label: "Signal Server",
    icon: "Radio",
    action: "signal",
    layer: 3,
    group: "settings",
  },
  {
    id: "completions",
    label: "Shell Completions",
    icon: "Terminal",
    action: "completions",
    layer: 3,
    group: "settings",
  },
  {
    id: "config",
    label: "Edit Config",
    icon: "FileCode",
    action: "config",
    layer: 3,
    group: "settings",
  },
  {
    id: "licenses",
    label: "View Licenses",
    icon: "Scale",
    action: "licenses",
    layer: 3,
    group: "settings",
  },
  {
    id: "go-local",
    label: "Go to Local",
    shortcut: "Ctrl+1",
    icon: "HardDrive",
    action: "navigate:local",
    layer: 3,
    group: "navigation",
  },
  {
    id: "go-connected",
    label: "Go to Connected",
    shortcut: "Ctrl+2",
    icon: "Globe",
    action: "navigate:connected",
    layer: 3,
    group: "navigation",
  },
];

// ---------------------------------------------------------------------------
// All commands (21 explicit + 3 navigation shortcuts = 24 total)
// ---------------------------------------------------------------------------

/**
 * Implicit commands absorbed into object behavior (not in palette):
 *   decrypt          -> drag file out of vault
 *   receive          -> auto-notification when peer sends
 *   unpack           -> double-click .txa archive
 *   audit-transfers  -> settings > compliance panel
 *   validate-file    -> right-click > verify group
 *   retain           -> settings > compliance panel
 *   live-view        -> connected section auto-shows live connections
 */

export const ALL_COMMANDS: CommandItem[] = [
  ...SURFACE_COMMANDS,
  ...ACCESSIBLE_COMMANDS,
  ...DISCOVERABLE_COMMANDS,
];

// ---------------------------------------------------------------------------
// Command groups for palette rendering
// ---------------------------------------------------------------------------

export const COMMAND_GROUPS: CommandGroup[] = [
  {
    heading: "Transfer",
    items: ALL_COMMANDS.filter((c) => c.group === "transfer"),
  },
  {
    heading: "Protect",
    items: ALL_COMMANDS.filter((c) => c.group === "protect"),
  },
  {
    heading: "Verify",
    items: ALL_COMMANDS.filter((c) => c.group === "verify"),
  },
  {
    heading: "Settings",
    items: ALL_COMMANDS.filter((c) => c.group === "settings"),
  },
  {
    heading: "Navigation",
    items: ALL_COMMANDS.filter((c) => c.group === "navigation"),
  },
];
