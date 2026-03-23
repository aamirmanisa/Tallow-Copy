import { FolderSync } from "lucide-react";

/**
 * TitleBar -- compact toolbar (36px).
 * Window controls are handled by native chrome (decorations: true).
 * No data-tauri-drag-region needed since native title bar handles dragging.
 */
export function TitleBar() {
  return (
    <div className="h-9 flex items-center px-4 select-none bg-[var(--surface-sidebar)] border-b border-white/[0.06]">
      <div className="flex items-center gap-2">
        <FolderSync className="w-4 h-4 text-[var(--accent-400)]" />
        <span className="text-sm font-medium text-[var(--text-secondary)]">
          TallowSync
        </span>
      </div>
    </div>
  );
}
