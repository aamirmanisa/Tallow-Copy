import { useRef } from "react";
import {
  Copy,
  Grid,
  List,
  Loader2,
  RefreshCw,
  RefreshCcw,
  Send,
  MessageCircle,
  AlertCircle,
} from "lucide-react";
import { useAppStore } from "@/lib/store";
import { useListDirectory, useCopyFiles, useDeleteFiles, useCreateDirectory } from "@/lib/tauri";
import { formatDate, formatFileSize, getParentPath } from "@/lib/utils";
import { FileIcon } from "@/components/shared/FileIcon";
import { PathBreadcrumb } from "@/components/shared/PathBreadcrumb";
import { FileRow } from "@/components/panels/FileRow";
import { DroppableZone } from "@/components/dnd/DroppableZone";
import {
  useTransferStore,
  createTransferJob,
  createCopyProgressChannel,
} from "@/hooks/useTransferProgress";
import type { FileEntry } from "@/bindings";

// Mock data fallback for development outside Tauri
const MOCK_FILES: FileEntry[] = [
  { name: "Documents", is_dir: true, size: 0, modified: Date.now() - 86400000, path: "", extension: null },
  { name: "Downloads", is_dir: true, size: 0, modified: Date.now() - 172800000, path: "", extension: null },
  { name: "Pictures", is_dir: true, size: 0, modified: Date.now() - 3600000, path: "", extension: null },
  { name: "src", is_dir: true, size: 0, modified: Date.now() - 7200000, path: "", extension: null },
  { name: "README.md", is_dir: false, size: 4521, modified: Date.now() - 1800000, path: "", extension: "md" },
  { name: "Cargo.toml", is_dir: false, size: 1893, modified: Date.now() - 3600000, path: "", extension: "toml" },
  { name: "package.json", is_dir: false, size: 823, modified: Date.now() - 86400000, path: "", extension: "json" },
  { name: "main.rs", is_dir: false, size: 12045, modified: Date.now() - 7200000, path: "", extension: "rs" },
  { name: "photo.png", is_dir: false, size: 2457600, modified: Date.now() - 172800000, path: "", extension: "png" },
  { name: "archive.zip", is_dir: false, size: 52428800, modified: Date.now() - 604800000, path: "", extension: "zip" },
];

interface FilePanelProps {
  panelId: "left" | "right";
  onOpenEncrypt?: (files: string[], mode: "encrypt" | "decrypt") => void;
  onOpenSync?: () => void;
  onSendRequest?: (files: string[]) => void;
  onChatRequest?: (files: string[]) => void;
}

export function FilePanel({
  panelId,
  onOpenEncrypt,
  onOpenSync,
  onSendRequest,
  onChatRequest,
}: FilePanelProps) {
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
  const otherPath = panelId === "left" ? rightPanelPath : leftPanelPath;
  const isActive = activePanel === panelId;

  const lastClickIndex = useRef<number>(-1);

  // TanStack Query for directory listing
  const { data, isLoading, isError, error, refetch } = useListDirectory(path);
  const files: FileEntry[] = data ?? MOCK_FILES;

  // Mutations
  const copyMutation = useCopyFiles();
  const deleteMutation = useDeleteFiles();
  const createDirMutation = useCreateDirectory();

  // Transfer store
  const addJob = useTransferStore((s) => s.addJob);

  // Sort: directories first, then alphabetical
  const sortedFiles = [...files].sort((a, b) => {
    if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
    return a.name.localeCompare(b.name);
  });

  const handleNavigate = (newPath: string) => {
    setPath(newPath);
    clearSelection();
  };

  const handleDoubleClick = (entry: FileEntry) => {
    if (entry.is_dir) {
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

  const handleCopy = () => {
    if (selectedFiles.length === 0) return;

    for (const fileName of selectedFiles) {
      const sep = path.includes("\\") ? "\\" : "/";
      const srcPath = path.replace(/[/\\]+$/, "") + sep + fileName;

      const job = createTransferJob("copy", srcPath, otherPath);
      addJob(job);

      createCopyProgressChannel(job.id);
      copyMutation.mutate({
        sources: [srcPath],
        destination: otherPath,
      });
    }
  };

  const handleSync = () => {
    onOpenSync?.();
  };

  const handleSend = () => {
    if (selectedFiles.length === 0) return;
    const sep = path.includes("\\") ? "\\" : "/";
    const paths = selectedFiles.map(
      (name) => path.replace(/[/\\]+$/, "") + sep + name
    );
    onSendRequest?.(paths);
  };

  const handleChat = () => {
    if (selectedFiles.length === 0) return;
    const sep = path.includes("\\") ? "\\" : "/";
    const paths = selectedFiles.map(
      (name) => path.replace(/[/\\]+$/, "") + sep + name
    );
    onChatRequest?.(paths);
  };

  const dropZoneId = panelId === "left" ? "drop-panel-left" : "drop-panel-right";

  return (
    <DroppableZone id={dropZoneId} className="flex flex-col h-full">
      <div
        className={`flex flex-col h-full bg-[var(--surface-base)] ${
          isActive ? "ring-1 ring-[var(--accent-500)]/30" : ""
        }`}
        onClick={() => setActivePanel(panelId)}
      >
        {/* Header: breadcrumb + controls */}
        <div className="flex items-center gap-2 px-3 py-1.5 border-b border-[var(--border)] bg-[var(--surface-sidebar)]">
          <div className="flex-1 min-w-0">
            <PathBreadcrumb path={path} onNavigate={handleNavigate} />
          </div>
          <div className="flex items-center gap-1 shrink-0">
            <button
              onClick={() => setViewMode(viewMode === "list" ? "grid" : "list")}
              className="p-1 hover:bg-[var(--surface-hover)] rounded transition-colors"
              title={`Switch to ${viewMode === "list" ? "grid" : "list"} view`}
            >
              {viewMode === "list" ? (
                <Grid className="w-3.5 h-3.5 text-[var(--text-tertiary)]" />
              ) : (
                <List className="w-3.5 h-3.5 text-[var(--text-tertiary)]" />
              )}
            </button>
            <button
              onClick={() => refetch()}
              className="p-1 hover:bg-[var(--surface-hover)] rounded transition-colors"
              title="Refresh"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 text-[var(--text-tertiary)] ${isLoading ? "animate-spin" : ""}`}
              />
            </button>
          </div>
        </div>

        {/* Toolbar: 4 SURFACE commands */}
        <div className="flex items-center gap-1 px-2 py-1 border-b border-[var(--border)]/50 bg-[var(--surface-sidebar)]/30">
          <button
            onClick={handleCopy}
            disabled={selectedFiles.length === 0}
            className="flex items-center gap-1 px-2 py-0.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] rounded disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
            title="Copy to other panel"
          >
            <Copy className="w-3 h-3" />
            Copy
          </button>
          <button
            onClick={handleSync}
            className="flex items-center gap-1 px-2 py-0.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] rounded transition-colors"
            title="Delta sync"
          >
            <RefreshCcw className="w-3 h-3" />
            Sync
          </button>
          <button
            onClick={handleSend}
            disabled={selectedFiles.length === 0}
            className="flex items-center gap-1 px-2 py-0.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] rounded disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
            title="Send to person"
          >
            <Send className="w-3 h-3" />
            Send
          </button>
          <button
            onClick={handleChat}
            disabled={selectedFiles.length === 0}
            className="flex items-center gap-1 px-2 py-0.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] rounded disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
            title="Start file chat"
          >
            <MessageCircle className="w-3 h-3" />
            Chat
          </button>
        </div>

        {/* Error state */}
        {isError && (
          <div className="flex items-center gap-2 px-4 py-3 text-sm text-[var(--destructive-foreground)] bg-[var(--destructive)]/10">
            <AlertCircle className="w-4 h-4 shrink-0" />
            <span className="flex-1">{(error as Error)?.message ?? "Failed to load directory"}</span>
            <button
              onClick={() => refetch()}
              className="px-2 py-0.5 text-xs bg-[var(--destructive)]/20 hover:bg-[var(--destructive)]/30 rounded transition-colors"
            >
              Retry
            </button>
          </div>
        )}

        {/* Loading state */}
        {isLoading && (
          <div className="flex items-center justify-center py-8">
            <Loader2 className="w-5 h-5 text-[var(--text-tertiary)] animate-spin" />
          </div>
        )}

        {/* File listing */}
        <div className="flex-1 overflow-y-auto">
          {/* Column headers */}
          <div className="flex items-center px-3 py-1 text-[11px] text-[var(--text-tertiary)] uppercase tracking-wider border-b border-[var(--border)]/50 sticky top-0 bg-[var(--surface-base)] z-10">
            <div className="flex-1 min-w-0">Name</div>
            <div className="w-24 text-right">Size</div>
            <div className="w-32 text-right">Modified</div>
          </div>

          {/* Parent directory entry */}
          <button
            className="w-full flex items-center px-3 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] transition-colors"
            style={{ height: 28, fontSize: 13 }}
            onDoubleClick={handleGoUp}
          >
            <div className="flex items-center gap-2 flex-1 min-w-0">
              <FileIcon name=".." isDir={true} className="w-4 h-4" />
              <span>..</span>
            </div>
          </button>

          {/* Empty state */}
          {!isLoading && sortedFiles.length === 0 && (
            <div className="px-4 py-8 text-center text-sm text-[var(--text-tertiary)]">
              No files
            </div>
          )}

          {/* File entries -- 28px compact rows with drag support */}
          {sortedFiles.map((entry, index) => (
            <FileRow
              key={entry.name}
              entry={entry}
              index={index}
              isSelected={selectedFiles.includes(entry.name)}
              onClick={handleClick}
              onDoubleClick={handleDoubleClick}
            />
          ))}
        </div>
      </div>
    </DroppableZone>
  );
}
