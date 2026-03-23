import { useCallback, useEffect, useRef, useState } from "react";
import { Grid, List, RefreshCw } from "lucide-react";
import { useAppStore } from "@/lib/store";
import { formatDate, formatFileSize, getParentPath } from "@/lib/utils";
import { FileIcon } from "@/components/shared/FileIcon";
import { PathBreadcrumb } from "@/components/shared/PathBreadcrumb";

export interface FileEntry {
  name: string;
  isDir: boolean;
  size: number;
  modified: number; // epoch ms
}

// Mock data for development (used until Rust bindings exist)
const MOCK_FILES: FileEntry[] = [
  { name: "Documents", isDir: true, size: 0, modified: Date.now() - 86400000 },
  { name: "Downloads", isDir: true, size: 0, modified: Date.now() - 172800000 },
  { name: "Pictures", isDir: true, size: 0, modified: Date.now() - 3600000 },
  { name: "src", isDir: true, size: 0, modified: Date.now() - 7200000 },
  { name: "README.md", isDir: false, size: 4521, modified: Date.now() - 1800000 },
  { name: "Cargo.toml", isDir: false, size: 1893, modified: Date.now() - 3600000 },
  { name: "package.json", isDir: false, size: 823, modified: Date.now() - 86400000 },
  { name: "main.rs", isDir: false, size: 12045, modified: Date.now() - 7200000 },
  { name: "photo.png", isDir: false, size: 2457600, modified: Date.now() - 172800000 },
  { name: "archive.zip", isDir: false, size: 52428800, modified: Date.now() - 604800000 },
  { name: "notes.txt", isDir: false, size: 256, modified: Date.now() - 600000 },
  { name: "video.mp4", isDir: false, size: 734003200, modified: Date.now() - 259200000 },
];

interface FilePanelProps {
  panelId: "left" | "right";
}

export function FilePanel({ panelId }: FilePanelProps) {
  const {
    leftPanelPath,
    rightPanelPath,
    setLeftPanelPath,
    setRightPanelPath,
    activePanel,
    setActivePanel,
    selectedFiles,
    setSelectedFiles,
    toggleFileSelection,
    clearSelection,
    viewMode,
    setViewMode,
  } = useAppStore();

  const path = panelId === "left" ? leftPanelPath : rightPanelPath;
  const setPath = panelId === "left" ? setLeftPanelPath : setRightPanelPath;
  const isActive = activePanel === panelId;

  const [files, setFiles] = useState<FileEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const lastClickIndex = useRef<number>(-1);

  // Load files when path changes
  const loadFiles = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      // Try to import from bindings, fallback to mock
      const { invoke } = await import("@tauri-apps/api/core");
      const result = await invoke<FileEntry[]>("list_directory", { path });
      setFiles(result);
    } catch {
      // Fallback to mock data during development
      setFiles(MOCK_FILES);
    }
    setLoading(false);
  }, [path]);

  useEffect(() => {
    loadFiles();
  }, [loadFiles]);

  // Sort: directories first, then alphabetical
  const sortedFiles = [...files].sort((a, b) => {
    if (a.isDir !== b.isDir) return a.isDir ? -1 : 1;
    return a.name.localeCompare(b.name);
  });

  const handleNavigate = (newPath: string) => {
    setPath(newPath);
    clearSelection();
  };

  const handleDoubleClick = (entry: FileEntry) => {
    if (entry.isDir) {
      const sep = path.includes("\\") ? "\\" : "/";
      const cleanPath = path.replace(/[/\\]+$/, "");
      handleNavigate(cleanPath + sep + entry.name);
    }
  };

  const handleClick = (entry: FileEntry, index: number, e: React.MouseEvent) => {
    setActivePanel(panelId);

    if (e.ctrlKey || e.metaKey) {
      toggleFileSelection(entry.name);
    } else if (e.shiftKey && lastClickIndex.current >= 0) {
      const start = Math.min(lastClickIndex.current, index);
      const end = Math.max(lastClickIndex.current, index);
      const rangeNames = sortedFiles.slice(start, end + 1).map((f) => f.name);
      setSelectedFiles(rangeNames);
    } else {
      setSelectedFiles([entry.name]);
    }

    lastClickIndex.current = index;
  };

  const handleGoUp = () => {
    const parent = getParentPath(path);
    if (parent !== path) {
      handleNavigate(parent);
    }
  };

  return (
    <div
      className={`flex flex-col h-full bg-zinc-950 ${
        isActive ? "ring-1 ring-blue-500/30" : ""
      }`}
      onClick={() => setActivePanel(panelId)}
    >
      {/* Header: breadcrumb + controls */}
      <div className="flex items-center gap-2 px-3 py-1.5 border-b border-zinc-800 bg-zinc-900/50">
        <div className="flex-1 min-w-0">
          <PathBreadcrumb path={path} onNavigate={handleNavigate} />
        </div>
        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={() => setViewMode(viewMode === "list" ? "grid" : "list")}
            className="p-1 hover:bg-zinc-800 rounded transition-colors"
            title={`Switch to ${viewMode === "list" ? "grid" : "list"} view`}
          >
            {viewMode === "list" ? (
              <Grid className="w-3.5 h-3.5 text-zinc-400" />
            ) : (
              <List className="w-3.5 h-3.5 text-zinc-400" />
            )}
          </button>
          <button
            onClick={loadFiles}
            className="p-1 hover:bg-zinc-800 rounded transition-colors"
            title="Refresh"
          >
            <RefreshCw className={`w-3.5 h-3.5 text-zinc-400 ${loading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      {/* Error state */}
      {error && (
        <div className="px-4 py-3 text-sm text-red-400 bg-red-950/30">
          {error}
        </div>
      )}

      {/* File listing */}
      <div className="flex-1 overflow-y-auto">
        {/* Column headers */}
        <div className="flex items-center px-3 py-1 text-[11px] text-zinc-500 uppercase tracking-wider border-b border-zinc-800/50 sticky top-0 bg-zinc-950 z-10">
          <div className="flex-1 min-w-0">Name</div>
          <div className="w-24 text-right">Size</div>
          <div className="w-32 text-right">Modified</div>
        </div>

        {/* Parent directory entry */}
        <button
          className="w-full flex items-center px-3 py-1 text-sm text-zinc-400 hover:bg-zinc-800/50 transition-colors"
          onDoubleClick={handleGoUp}
        >
          <div className="flex items-center gap-2 flex-1 min-w-0">
            <FileIcon name=".." isDir={true} />
            <span>..</span>
          </div>
        </button>

        {/* File entries */}
        {sortedFiles.length === 0 && !loading && (
          <div className="px-4 py-8 text-center text-sm text-zinc-500">
            No files
          </div>
        )}

        {sortedFiles.map((entry, index) => {
          const isSelected = selectedFiles.includes(entry.name);
          return (
            <button
              key={entry.name}
              className={`w-full flex items-center px-3 py-1 text-sm transition-colors ${
                isSelected
                  ? "bg-blue-600/20 text-zinc-100"
                  : "text-zinc-300 hover:bg-zinc-800/50"
              }`}
              onClick={(e) => handleClick(entry, index, e)}
              onDoubleClick={() => handleDoubleClick(entry)}
            >
              <div className="flex items-center gap-2 flex-1 min-w-0">
                <FileIcon name={entry.name} isDir={entry.isDir} />
                <span className="truncate">{entry.name}</span>
              </div>
              <div className="w-24 text-right text-zinc-500 text-xs">
                {entry.isDir ? "--" : formatFileSize(entry.size)}
              </div>
              <div className="w-32 text-right text-zinc-500 text-xs">
                {formatDate(entry.modified)}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
