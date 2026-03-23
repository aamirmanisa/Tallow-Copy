import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderSync, Minus, Square, X } from "lucide-react";

export function TitleBar() {
  const appWindow = getCurrentWindow();

  return (
    <div
      data-tauri-drag-region
      className="h-10 flex items-center justify-between select-none bg-zinc-900 border-b border-zinc-800"
    >
      <div
        data-tauri-drag-region
        className="flex items-center gap-2 px-4"
      >
        <FolderSync className="w-4 h-4 text-blue-400" />
        <span className="text-sm font-medium text-zinc-200">TallowSync</span>
      </div>

      <div className="flex">
        <button
          onClick={() => appWindow.minimize()}
          className="px-3 py-2 hover:bg-zinc-700 transition-colors"
          aria-label="Minimize"
        >
          <Minus className="w-4 h-4 text-zinc-400" />
        </button>
        <button
          onClick={() => appWindow.toggleMaximize()}
          className="px-3 py-2 hover:bg-zinc-700 transition-colors"
          aria-label="Maximize"
        >
          <Square className="w-3.5 h-3.5 text-zinc-400" />
        </button>
        <button
          onClick={() => appWindow.close()}
          className="px-3 py-2 hover:bg-red-600 transition-colors"
          aria-label="Close"
        >
          <X className="w-4 h-4 text-zinc-400" />
        </button>
      </div>
    </div>
  );
}
