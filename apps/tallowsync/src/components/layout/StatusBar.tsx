import { useAppStore } from "@/lib/store";
import { formatFileSize } from "@/lib/utils";

export function StatusBar() {
  const { selectedFiles, activePanel, leftPanelPath, rightPanelPath } =
    useAppStore();

  const currentPath =
    activePanel === "left" ? leftPanelPath : rightPanelPath;

  return (
    <div className="h-8 flex items-center justify-between px-4 bg-zinc-900 border-t border-zinc-800 text-xs text-zinc-400">
      <div>
        {selectedFiles.length > 0
          ? `${selectedFiles.length} item${selectedFiles.length !== 1 ? "s" : ""} selected`
          : "Ready"}
      </div>
      <div className="truncate max-w-[50%]" title={currentPath}>
        {currentPath}
      </div>
    </div>
  );
}
