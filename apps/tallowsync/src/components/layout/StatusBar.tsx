import { useState } from "react";
import { useAppStore } from "@/lib/store";
import { Settings, ChevronUp, ChevronDown } from "lucide-react";
import { SettingsDialog } from "@/components/dialogs/SettingsDialog";

interface StatusBarProps {
  onToggleQueue?: () => void;
  queueVisible?: boolean;
  activeTransfers?: number;
}

export function StatusBar({
  onToggleQueue,
  queueVisible = false,
  activeTransfers = 0,
}: StatusBarProps) {
  const { selectedFiles, activePanel, leftPanelPath, rightPanelPath } =
    useAppStore();
  const [settingsOpen, setSettingsOpen] = useState(false);

  const currentPath =
    activePanel === "left" ? leftPanelPath : rightPanelPath;

  return (
    <>
      <div className="h-6 flex items-center justify-between px-4 bg-[var(--surface-sidebar)] border-t border-[var(--accent-700)]/30 text-[11px] text-[var(--text-tertiary)]">
        <div className="flex items-center gap-3">
          {selectedFiles.length > 0
            ? `${selectedFiles.length} item${selectedFiles.length !== 1 ? "s" : ""} selected`
            : "Ready"}
          {activeTransfers > 0 && (
            <span className="text-[var(--accent-400)]">
              {activeTransfers} transfer{activeTransfers !== 1 ? "s" : ""} active
            </span>
          )}
        </div>
        <div className="flex items-center gap-2">
          <span className="truncate max-w-[40%] text-[var(--text-secondary)]" title={currentPath}>
            {currentPath}
          </span>
          {onToggleQueue && (
            <button
              onClick={onToggleQueue}
              className="p-0.5 rounded hover:bg-[var(--surface-hover)] transition-colors"
              title={queueVisible ? "Hide transfer queue" : "Show transfer queue"}
            >
              {queueVisible ? (
                <ChevronDown className="h-3 w-3" />
              ) : (
                <ChevronUp className="h-3 w-3" />
              )}
            </button>
          )}
          <button
            onClick={() => setSettingsOpen(true)}
            className="p-0.5 rounded hover:bg-[var(--surface-hover)] transition-colors"
            title="Settings (Ctrl+,)"
          >
            <Settings className="h-3 w-3" />
          </button>
        </div>
      </div>
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
    </>
  );
}
