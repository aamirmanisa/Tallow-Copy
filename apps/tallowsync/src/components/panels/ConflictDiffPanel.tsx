// Conflict resolution diff panel — side-by-side comparison with pick actions
// Dialog-based, keyboard-navigable, OKLCH themed

import { useEffect, useCallback } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Merge,
  SkipForward,
  FileText,
  FileBox,
} from "lucide-react";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Badge } from "@/components/ui/badge";
import { formatFileSize } from "@/lib/utils";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

export interface ConflictInfo {
  path: string;
  localModified: string; // ISO date
  remoteModified: string;
  localSize: number;
  remoteSize: number;
  localPreview?: string; // first ~50 lines of text content
  remotePreview?: string;
}

export type ConflictResolution = "keep-local" | "keep-remote" | "keep-both" | "skip";

interface ConflictDiffPanelProps {
  open: boolean;
  onClose: () => void;
  conflict: ConflictInfo;
  onResolve?: (resolution: ConflictResolution) => void;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function formatISODate(iso: string): string {
  try {
    const d = new Date(iso);
    return d.toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return iso;
  }
}

function isTextFile(path: string): boolean {
  const textExts = [
    ".txt", ".md", ".json", ".toml", ".yaml", ".yml", ".xml", ".html",
    ".css", ".js", ".ts", ".tsx", ".jsx", ".rs", ".py", ".go", ".tl",
    ".nx", ".csv", ".log", ".sh", ".bat", ".cfg", ".ini", ".env",
  ];
  const lower = path.toLowerCase();
  return textExts.some((ext) => lower.endsWith(ext));
}

/** Simple line-level diff coloring — highlights lines present in one side but not the other */
function diffLines(
  localLines: string[],
  remoteLines: string[]
): { local: DiffLine[]; remote: DiffLine[] } {
  const localSet = new Set(localLines);
  const remoteSet = new Set(remoteLines);

  return {
    local: localLines.map((line) => ({
      text: line,
      type: remoteSet.has(line) ? ("same" as const) : ("removed" as const),
    })),
    remote: remoteLines.map((line) => ({
      text: line,
      type: localSet.has(line) ? ("same" as const) : ("added" as const),
    })),
  };
}

interface DiffLine {
  text: string;
  type: "same" | "added" | "removed";
}

// ---------------------------------------------------------------------------
// Sub-components
// ---------------------------------------------------------------------------

function SideHeader({
  label,
  modified,
  size,
  isNewer,
}: {
  label: string;
  modified: string;
  size: number;
  isNewer: boolean;
}) {
  return (
    <div
      className="px-3 py-2 rounded-lg"
      style={{ background: "oklch(0.14 0.006 270)" }}
    >
      <div className="flex items-center gap-2">
        <span
          className="text-xs font-semibold"
          style={{ color: "var(--text-primary)", letterSpacing: "-0.02em" }}
        >
          {label}
        </span>
        {isNewer && (
          <Badge
            variant="secondary"
            className="text-[9px] px-1.5 py-0"
            style={{ background: "var(--accent-800)", color: "var(--accent-300)" }}
          >
            Newer
          </Badge>
        )}
      </div>
      <div className="flex items-center gap-3 mt-1">
        <span
          className="text-[10px] tabular-nums"
          style={{ color: "var(--text-secondary)" }}
        >
          {formatISODate(modified)}
        </span>
        <span
          className="text-[10px] tabular-nums"
          style={{ color: "var(--text-tertiary)" }}
        >
          {formatFileSize(size)}
        </span>
      </div>
    </div>
  );
}

function DiffView({ lines }: { lines: DiffLine[] }) {
  return (
    <div className="font-mono text-[11px] leading-relaxed">
      {lines.map((line, i) => (
        <div
          key={i}
          className="px-2 py-px"
          style={{
            background:
              line.type === "added"
                ? "oklch(0.25 0.06 150 / 0.2)"
                : line.type === "removed"
                  ? "oklch(0.25 0.06 25 / 0.2)"
                  : "transparent",
            color:
              line.type === "added"
                ? "oklch(0.78 0.12 150)"
                : line.type === "removed"
                  ? "oklch(0.78 0.12 25)"
                  : "var(--text-secondary)",
          }}
        >
          <span
            className="inline-block w-4 mr-2 text-right select-none"
            style={{ color: "var(--text-tertiary)" }}
          >
            {i + 1}
          </span>
          {line.text || "\u00A0"}
        </div>
      ))}
    </div>
  );
}

function BinaryPreview({ size, label }: { size: number; label: string }) {
  return (
    <div
      className="flex flex-col items-center justify-center py-10 gap-2"
      style={{ color: "var(--text-tertiary)" }}
    >
      <FileBox className="w-8 h-8" />
      <span className="text-xs">{label}</span>
      <span className="text-[10px] tabular-nums">{formatFileSize(size)}</span>
    </div>
  );
}

// ---------------------------------------------------------------------------
// ConflictDiffPanel (exported)
// ---------------------------------------------------------------------------

export function ConflictDiffPanel({
  open,
  onClose,
  conflict,
  onResolve,
}: ConflictDiffPanelProps) {
  const resolve = useCallback(
    (resolution: ConflictResolution) => {
      onResolve?.(resolution);
      onClose();
    },
    [onResolve, onClose]
  );

  // Keyboard shortcuts
  useEffect(() => {
    if (!open) return;

    function handleKey(e: KeyboardEvent) {
      if (e.key === "ArrowLeft") {
        e.preventDefault();
        resolve("keep-local");
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        resolve("keep-remote");
      } else if (e.key === "Enter") {
        e.preventDefault();
        resolve("keep-both");
      } else if (e.key === "Escape") {
        e.preventDefault();
        resolve("skip");
      }
    }

    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [open, resolve]);

  const localDate = new Date(conflict.localModified).getTime();
  const remoteDate = new Date(conflict.remoteModified).getTime();
  const localNewer = localDate > remoteDate;
  const remoteNewer = remoteDate > localDate;

  const hasText = isTextFile(conflict.path);
  const localLines = conflict.localPreview?.split("\n") ?? [];
  const remoteLines = conflict.remotePreview?.split("\n") ?? [];

  const diff = hasText && localLines.length > 0 && remoteLines.length > 0
    ? diffLines(localLines, remoteLines)
    : null;

  // Extract filename from path
  const filename = conflict.path.split(/[/\\]/).pop() ?? conflict.path;

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        className="max-w-3xl p-0 overflow-hidden border shadow-layered"
        style={{
          background: "var(--surface-card)",
          borderColor: "oklch(1 0 0 / 0.05)",
        }}
      >
        <DialogHeader className="px-5 pt-5 pb-3">
          <DialogTitle
            className="heading text-base"
            style={{ color: "var(--text-primary)" }}
          >
            Resolve Conflict
          </DialogTitle>
          <DialogDescription className="flex items-center gap-2 mt-1">
            <FileText className="w-3.5 h-3.5" style={{ color: "var(--accent-400)" }} />
            <span
              className="text-xs font-mono"
              style={{ color: "var(--text-secondary)" }}
            >
              {filename}
            </span>
          </DialogDescription>
        </DialogHeader>

        {/* Side-by-side headers */}
        <div className="grid grid-cols-2 gap-2 px-4">
          <SideHeader
            label="Local"
            modified={conflict.localModified}
            size={conflict.localSize}
            isNewer={localNewer}
          />
          <SideHeader
            label="Remote"
            modified={conflict.remoteModified}
            size={conflict.remoteSize}
            isNewer={remoteNewer}
          />
        </div>

        {/* Content comparison */}
        <div className="grid grid-cols-2 gap-px mx-4 mt-2 overflow-hidden rounded-lg"
          style={{ background: "oklch(0.22 0.008 270)" }}
        >
          {/* Left: Local */}
          <div style={{ background: "oklch(0.10 0.006 270)" }}>
            {diff ? (
              <ScrollArea className="h-[280px]">
                <DiffView lines={diff.local} />
              </ScrollArea>
            ) : (
              <BinaryPreview size={conflict.localSize} label="Binary file" />
            )}
          </div>

          {/* Right: Remote */}
          <div style={{ background: "oklch(0.10 0.006 270)" }}>
            {diff ? (
              <ScrollArea className="h-[280px]">
                <DiffView lines={diff.remote} />
              </ScrollArea>
            ) : (
              <BinaryPreview size={conflict.remoteSize} label="Binary file" />
            )}
          </div>
        </div>

        {/* Action buttons */}
        <div
          className="flex items-center justify-between px-5 py-3 mt-2 border-t"
          style={{ borderColor: "oklch(1 0 0 / 0.05)" }}
        >
          {/* Keyboard hints */}
          <div className="flex items-center gap-3">
            {[
              { key: "\u2190", label: "Local" },
              { key: "\u2192", label: "Remote" },
              { key: "\u21B5", label: "Both" },
              { key: "Esc", label: "Skip" },
            ].map(({ key, label }) => (
              <span key={label} className="flex items-center gap-1">
                <kbd
                  className="inline-flex items-center justify-center h-5 min-w-[20px] px-1.5 rounded text-[10px] font-mono"
                  style={{
                    background: "oklch(0.18 0.008 270)",
                    color: "var(--text-tertiary)",
                    border: "1px solid oklch(0.25 0.008 270)",
                  }}
                >
                  {key}
                </kbd>
                <span className="text-[10px]" style={{ color: "var(--text-tertiary)" }}>
                  {label}
                </span>
              </span>
            ))}
          </div>

          {/* Buttons */}
          <div className="flex items-center gap-2">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => resolve("skip")}
              className="text-xs h-8 px-3"
              style={{ color: "var(--text-secondary)" }}
            >
              <SkipForward className="w-3.5 h-3.5 mr-1.5" />
              Skip
            </Button>
            <Button
              variant="outline"
              size="sm"
              onClick={() => resolve("keep-local")}
              className="text-xs h-8 px-3"
              style={{
                borderColor: "oklch(0.25 0.008 270)",
                color: "var(--text-primary)",
              }}
            >
              <ArrowLeft className="w-3.5 h-3.5 mr-1.5" />
              Keep Local
            </Button>
            <Button
              variant="outline"
              size="sm"
              onClick={() => resolve("keep-remote")}
              className="text-xs h-8 px-3"
              style={{
                borderColor: "oklch(0.25 0.008 270)",
                color: "var(--text-primary)",
              }}
            >
              <ArrowRight className="w-3.5 h-3.5 mr-1.5" />
              Keep Remote
            </Button>
            <Button
              size="sm"
              onClick={() => resolve("keep-both")}
              className="text-xs h-8 px-3"
              style={{
                background: "var(--accent-600)",
                color: "var(--text-primary)",
              }}
            >
              <Merge className="w-3.5 h-3.5 mr-1.5" />
              Keep Both
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
