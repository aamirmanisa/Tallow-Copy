import { useHotkeys } from "react-hotkeys-hook";
import { useAppStore } from "@/lib/store";
import { useSettingsStore } from "@/lib/settings-store";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

export interface KeyboardShortcutCallbacks {
  onCopy?: () => void;
  onSync?: () => void;
  onSend?: () => void;
  onEncrypt?: () => void;
  onHash?: () => void;
  onDelete?: () => void;
  onRefresh?: () => void;
  onNewFolder?: () => void;
  onSelectAll?: (panelId: "left" | "right") => void;
  onSettings?: () => void;
  onRename?: () => void;
  onNavigateParent?: (panelId: "left" | "right") => void;
  onEnterDirectory?: () => void;
  onCommandPalette?: () => void;
  onSwitchPanel?: () => void;
  /** Vim: move selection up/down */
  onMoveSelection?: (direction: "up" | "down") => void;
  /** Vim: jump to first/last */
  onJumpEdge?: (edge: "first" | "last") => void;
  isDialogOpen?: boolean;
}

// ---------------------------------------------------------------------------
// Hook
// ---------------------------------------------------------------------------

export function useKeyboardShortcuts(cb: KeyboardShortcutCallbacks) {
  const activePanel = useAppStore((s) => s.activePanel);
  const setActivePanel = useAppStore((s) => s.setActivePanel);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const vimMode = useSettingsStore((s) => s.vimMode);

  const enabled = !cb.isDialogOpen;
  const opts = { enabled, enableOnFormTags: false as const, preventDefault: true };

  // ---- Standard shortcuts ----

  useHotkeys("ctrl+k", () => cb.onCommandPalette?.(), opts);
  useHotkeys("ctrl+c", () => cb.onCopy?.(), opts);
  useHotkeys("ctrl+s", (e) => { e.preventDefault(); cb.onSync?.(); }, { ...opts, enableOnFormTags: false });
  useHotkeys("ctrl+shift+s", () => cb.onSend?.(), opts);
  useHotkeys("ctrl+e", () => cb.onEncrypt?.(), opts);
  useHotkeys("ctrl+h", () => cb.onHash?.(), opts);

  useHotkeys("backspace", () => cb.onNavigateParent?.(activePanel), opts);
  useHotkeys("f5", () => cb.onRefresh?.(), opts);
  useHotkeys("ctrl+r", () => cb.onRefresh?.(), opts);
  useHotkeys("ctrl+comma", () => cb.onSettings?.(), opts);
  useHotkeys("f2", () => cb.onRename?.(), opts);
  useHotkeys("ctrl+n", () => cb.onNewFolder?.(), opts);
  useHotkeys("ctrl+a", () => cb.onSelectAll?.(activePanel), opts);
  useHotkeys("delete", () => cb.onDelete?.(), opts);
  useHotkeys("enter", () => cb.onEnterDirectory?.(), opts);

  useHotkeys("escape", () => clearSelection(), opts);

  useHotkeys(
    "tab",
    () => {
      setActivePanel(activePanel === "left" ? "right" : "left");
      cb.onSwitchPanel?.();
    },
    opts,
  );

  // Arrow keys for file list navigation
  useHotkeys("up", () => cb.onMoveSelection?.("up"), opts);
  useHotkeys("down", () => cb.onMoveSelection?.("down"), opts);

  // ---- Vim mode shortcuts (only active when vimMode enabled) ----

  const vimOpts = { ...opts, enabled: enabled && vimMode };

  useHotkeys("j", () => cb.onMoveSelection?.("down"), vimOpts);
  useHotkeys("k", () => cb.onMoveSelection?.("up"), vimOpts);
  useHotkeys("h", () => cb.onNavigateParent?.(activePanel), vimOpts);
  useHotkeys("l", () => cb.onEnterDirectory?.(), vimOpts);

  // gg -> jump to first, G -> jump to last
  useHotkeys("g g", () => cb.onJumpEdge?.("first"), vimOpts);
  useHotkeys("shift+g", () => cb.onJumpEdge?.("last"), vimOpts);

  // / -> open command palette (search)
  useHotkeys("slash", () => cb.onCommandPalette?.(), vimOpts);
}
