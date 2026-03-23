import { useEffect } from "react";
import { useAppStore } from "@/lib/store";

interface KeyboardShortcutCallbacks {
  onCopy?: () => void;
  onDelete?: () => void;
  onRefresh?: () => void;
  onNewFolder?: () => void;
  onSelectAll?: (panelId: "left" | "right") => void;
  onSettings?: () => void;
  onRename?: () => void;
  onNavigateParent?: (panelId: "left" | "right") => void;
  onEnterDirectory?: () => void;
  isDialogOpen?: boolean;
}

export function useKeyboardShortcuts(callbacks: KeyboardShortcutCallbacks) {
  const {
    activePanel,
    setActivePanel,
    clearSelection,
    leftPanelPath,
    rightPanelPath,
    setLeftPanelPath,
    setRightPanelPath,
  } = useAppStore();

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      // Skip when a dialog is open or user is typing in an input
      if (callbacks.isDialogOpen) return;
      const target = e.target as HTMLElement;
      if (
        target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.isContentEditable
      ) {
        return;
      }

      const ctrl = e.ctrlKey || e.metaKey;

      // Tab: Switch active panel
      if (e.key === "Tab" && !ctrl && !e.shiftKey) {
        e.preventDefault();
        setActivePanel(activePanel === "left" ? "right" : "left");
        return;
      }

      // Escape: Clear selection
      if (e.key === "Escape") {
        e.preventDefault();
        clearSelection();
        return;
      }

      // Ctrl+C: Copy selected files to other panel
      if (ctrl && e.key === "c") {
        e.preventDefault();
        callbacks.onCopy?.();
        return;
      }

      // Delete / Backspace (without Alt): Delete selected files
      if (e.key === "Delete" || (e.key === "Backspace" && !e.altKey)) {
        e.preventDefault();
        callbacks.onDelete?.();
        return;
      }

      // F5 or Ctrl+R: Refresh current panel
      if (e.key === "F5" || (ctrl && e.key === "r")) {
        e.preventDefault();
        callbacks.onRefresh?.();
        return;
      }

      // Ctrl+N: New folder
      if (ctrl && e.key === "n") {
        e.preventDefault();
        callbacks.onNewFolder?.();
        return;
      }

      // Ctrl+A: Select all files in active panel
      if (ctrl && e.key === "a") {
        e.preventDefault();
        callbacks.onSelectAll?.(activePanel);
        return;
      }

      // Ctrl+,: Open settings
      if (ctrl && e.key === ",") {
        e.preventDefault();
        callbacks.onSettings?.();
        return;
      }

      // F2: Rename selected file
      if (e.key === "F2") {
        e.preventDefault();
        callbacks.onRename?.();
        return;
      }

      // Alt+Up or Backspace+Alt: Navigate to parent directory
      if ((e.altKey && e.key === "ArrowUp") || (e.altKey && e.key === "Backspace")) {
        e.preventDefault();
        callbacks.onNavigateParent?.(activePanel);
        return;
      }

      // Enter: Open selected directory
      if (e.key === "Enter") {
        e.preventDefault();
        callbacks.onEnterDirectory?.();
        return;
      }
    }

    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [
    activePanel,
    setActivePanel,
    clearSelection,
    leftPanelPath,
    rightPanelPath,
    setLeftPanelPath,
    setRightPanelPath,
    callbacks,
  ]);
}
