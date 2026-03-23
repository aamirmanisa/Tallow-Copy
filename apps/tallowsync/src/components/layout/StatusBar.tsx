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
      <div className="h-8 flex items-center justify-between px-4 bg-zinc-900 border-t border-zinc-800 text-xs text-zinc-400">
        <div className="flex items-center gap-3">
          {selectedFiles.length > 0
            ? `${selectedFiles.length} item${selectedFiles.length !== 1 ? "s" : ""} selected`
            : "Ready"}
          {activeTransfers > 0 && (
            <span className="text-blue-400">
              {activeTransfers} transfer{activeTransfers !== 1 ? "s" : ""} active
            </span>
          )}
        </div>
        <div className="flex items-center gap-2">
          <span className="truncate max-w-[40%]" title={currentPath}>
            {currentPath}
          </span>
          {onToggleQueue && (
            <button
              onClick={onToggleQueue}
              className="p-1 rounded hover:bg-zinc-800 transition-colors"
              title={queueVisible ? "Hide transfer queue" : "Show transfer queue"}
            >
              {queueVisible ? (
                <ChevronDown className="h-3.5 w-3.5" />
              ) : (
                <ChevronUp className="h-3.5 w-3.5" />
              )}
            </button>
          )}
          <button
            onClick={() => setSettingsOpen(true)}
            className="p-1 rounded hover:bg-zinc-800 transition-colors"
            title="Settings (Ctrl+,)"
          >
            <Settings className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
    </>
  );
}
