// Floating transfer queue overlay card — bottom-right anchored
// Replaces docked TransferQueue with frosted glass, spring animation, expandable/collapsible

import { useState, useEffect, useCallback } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Copy,
  RefreshCw,
  Lock,
  Unlock,
  X,
  Check,
  AlertCircle,
  Trash2,
  ChevronUp,
  ChevronDown,
  RotateCcw,
} from "lucide-react";
import { ScrollArea } from "@/components/ui/scroll-area";
import { NoiseTexture } from "@/components/shared/NoiseTexture";
import { useTransferStore, type TransferJob } from "@/hooks/useTransferProgress";
import { formatFileSize } from "@/lib/utils";

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const COMPLETED_FADE_MS = 10_000; // fade completed items after 10s
const RECENT_WINDOW_MS = 30_000; // show overlay for 30s after last activity

const springConfig = { type: "spring" as const, stiffness: 300, damping: 26 };

const typeIcons: Record<TransferJob["type"], typeof Copy> = {
  copy: Copy,
  sync: RefreshCw,
  encrypt: Lock,
  decrypt: Unlock,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function truncatePath(path: string, maxLen = 36): string {
  if (path.length <= maxLen) return path;
  const start = path.slice(0, 14);
  const end = path.slice(-maxLen + 17);
  return `${start}\u2026${end}`;
}

function formatSpeed(bytesDone: number, startedAt: number): string {
  const elapsed = (Date.now() - startedAt) / 1000;
  if (elapsed <= 0) return "";
  return `${formatFileSize(bytesDone / elapsed)}/s`;
}

function overallProgress(jobs: TransferJob[]): number {
  const running = jobs.filter((j) => j.status === "running");
  if (running.length === 0) return 100;
  const total = running.reduce((a, j) => a + j.bytesTotal, 0);
  const done = running.reduce((a, j) => a + j.bytesDone, 0);
  if (total === 0) {
    const progSum = running.reduce((a, j) => a + j.progress, 0);
    return Math.round(progSum / running.length);
  }
  return Math.round((done / total) * 100);
}

// ---------------------------------------------------------------------------
// TransferJobItem
// ---------------------------------------------------------------------------

function TransferJobItem({
  job,
  fading,
}: {
  job: TransferJob;
  fading: boolean;
}) {
  const removeJob = useTransferStore((s) => s.removeJob);
  const updateJob = useTransferStore((s) => s.updateJob);
  const Icon = typeIcons[job.type];

  const handleRetry = useCallback(() => {
    updateJob(job.id, { status: "running", progress: 0, error: undefined });
  }, [job.id, updateJob]);

  return (
    <motion.div
      layout
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: fading ? 0.4 : 1, y: 0 }}
      exit={{ opacity: 0, height: 0, marginTop: 0 }}
      transition={{ duration: 0.2 }}
      className="flex items-center gap-2.5 px-3 py-2 rounded-lg transition-colors"
      style={{ background: "oklch(0.16 0.008 270 / 0.5)" }}
    >
      {/* Status icon */}
      <div className="shrink-0">
        {job.status === "complete" ? (
          <Check className="w-3.5 h-3.5" style={{ color: "oklch(0.72 0.19 150)" }} />
        ) : job.status === "error" ? (
          <AlertCircle className="w-3.5 h-3.5" style={{ color: "oklch(0.65 0.2 25)" }} />
        ) : (
          <Icon className="w-3.5 h-3.5" style={{ color: "var(--accent-400)" }} />
        )}
      </div>

      {/* Info column */}
      <div className="flex-1 min-w-0">
        <div
          className="text-xs font-medium truncate"
          style={{ color: "var(--text-primary)" }}
        >
          {truncatePath(job.src)}
        </div>

        {job.status === "running" && (
          <div className="mt-1">
            {/* Accent progress bar */}
            <div
              className="h-1.5 rounded-full overflow-hidden"
              style={{ background: "oklch(0.20 0.008 270)" }}
            >
              <motion.div
                className="h-full rounded-full"
                style={{ background: "var(--accent-500)" }}
                initial={false}
                animate={{ width: `${Math.max(2, job.progress)}%` }}
                transition={{ duration: 0.3 }}
              />
            </div>
            <div className="flex items-center justify-between mt-0.5">
              <span
                className="text-[10px] truncate max-w-[60%]"
                style={{ color: "var(--text-tertiary)" }}
              >
                {job.currentFile}
              </span>
              <span
                className="text-[10px] tabular-nums shrink-0"
                style={{ color: "var(--text-secondary)" }}
              >
                {formatSpeed(job.bytesDone, job.startedAt)}
              </span>
            </div>
          </div>
        )}

        {job.status === "complete" && (
          <div
            className="text-[10px] mt-0.5"
            style={{ color: "oklch(0.72 0.19 150)" }}
          >
            Complete
          </div>
        )}

        {job.status === "error" && (
          <div
            className="text-[10px] mt-0.5 truncate"
            style={{ color: "oklch(0.65 0.2 25)" }}
          >
            {job.error ?? "Unknown error"}
          </div>
        )}
      </div>

      {/* Actions */}
      <div className="shrink-0 flex items-center gap-0.5">
        {job.status === "error" && (
          <button
            onClick={handleRetry}
            className="p-1 rounded-md transition-colors"
            style={{ color: "var(--text-tertiary)" }}
            onMouseEnter={(e) =>
              (e.currentTarget.style.background = "oklch(0.20 0.008 270)")
            }
            onMouseLeave={(e) => (e.currentTarget.style.background = "transparent")}
            title="Retry"
          >
            <RotateCcw className="w-3 h-3" />
          </button>
        )}
        <button
          onClick={() => removeJob(job.id)}
          className="p-1 rounded-md transition-colors"
          style={{ color: "var(--text-tertiary)" }}
          onMouseEnter={(e) =>
            (e.currentTarget.style.background = "oklch(0.20 0.008 270)")
          }
          onMouseLeave={(e) => (e.currentTarget.style.background = "transparent")}
          title={job.status === "running" ? "Cancel" : "Remove"}
        >
          <X className="w-3 h-3" />
        </button>
      </div>
    </motion.div>
  );
}

// ---------------------------------------------------------------------------
// TransferOverlay (exported)
// ---------------------------------------------------------------------------

export function TransferOverlay() {
  const jobs = useTransferStore((s) => s.jobs);
  const clearCompleted = useTransferStore((s) => s.clearCompleted);
  const [expanded, setExpanded] = useState(false);
  const [visible, setVisible] = useState(false);

  const runningJobs = jobs.filter((j) => j.status === "running");
  const hasActive = runningJobs.length > 0;
  const progress = overallProgress(jobs);

  // Show overlay when jobs exist; hide 30s after last job completes
  useEffect(() => {
    if (jobs.length === 0) {
      setVisible(false);
      return;
    }

    if (hasActive) {
      setVisible(true);
      return;
    }

    // All done — keep visible for RECENT_WINDOW_MS
    const lastCompleted = Math.max(
      ...jobs.map((j) => j.completedAt ?? j.startedAt)
    );
    const remaining = RECENT_WINDOW_MS - (Date.now() - lastCompleted);

    if (remaining <= 0) {
      setVisible(false);
      return;
    }

    const timer = setTimeout(() => setVisible(false), remaining);
    return () => clearTimeout(timer);
  }, [jobs, hasActive]);

  // Auto-expand when new jobs appear
  useEffect(() => {
    if (hasActive && jobs.length > 0) setExpanded(true);
  }, [hasActive, jobs.length]);

  // Track fading state for completed items
  const [fadingIds, setFadingIds] = useState<Set<string>>(new Set());

  useEffect(() => {
    const completedJobs = jobs.filter(
      (j) => j.status === "complete" && j.completedAt
    );
    const timers: ReturnType<typeof setTimeout>[] = [];

    for (const job of completedJobs) {
      if (fadingIds.has(job.id)) continue;
      const elapsed = Date.now() - (job.completedAt ?? 0);
      const remaining = COMPLETED_FADE_MS - elapsed;
      if (remaining <= 0) {
        setFadingIds((prev) => new Set(prev).add(job.id));
      } else {
        timers.push(
          setTimeout(() => {
            setFadingIds((prev) => new Set(prev).add(job.id));
          }, remaining)
        );
      }
    }

    return () => timers.forEach(clearTimeout);
  }, [jobs, fadingIds]);

  const completedCount = jobs.filter(
    (j) => j.status === "complete" || j.status === "error"
  ).length;

  return (
    <AnimatePresence>
      {visible && (
        <motion.div
          initial={{ opacity: 0, y: 24, scale: 0.95 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: 24, scale: 0.95 }}
          transition={springConfig}
          className="fixed bottom-12 right-4 z-50 w-80"
        >
          <div
            className="relative overflow-hidden rounded-xl border frosted shadow-layered"
            style={{
              background: "oklch(0.12 0.008 270 / 0.85)",
              borderColor: "oklch(1 0 0 / 0.05)",
            }}
          >
            {/* Noise texture overlay */}
            <NoiseTexture />

            {/* Collapsed pill / header */}
            <button
              onClick={() => setExpanded((prev) => !prev)}
              className="w-full flex items-center justify-between px-3 py-2.5 transition-colors"
              style={{ color: "var(--text-primary)" }}
            >
              <div className="flex items-center gap-2">
                <div
                  className="text-xs font-semibold tracking-tight"
                  style={{ letterSpacing: "-0.02em" }}
                >
                  {hasActive
                    ? `${runningJobs.length} transfer${runningJobs.length !== 1 ? "s" : ""}`
                    : "Transfers complete"}
                </div>
                {hasActive && (
                  <span
                    className="text-[10px] tabular-nums font-medium"
                    style={{ color: "var(--accent-400)" }}
                  >
                    {progress}%
                  </span>
                )}
              </div>
              {expanded ? (
                <ChevronDown className="w-3.5 h-3.5" style={{ color: "var(--text-tertiary)" }} />
              ) : (
                <ChevronUp className="w-3.5 h-3.5" style={{ color: "var(--text-tertiary)" }} />
              )}
            </button>

            {/* Collapsed mini progress bar */}
            {!expanded && hasActive && (
              <div
                className="h-0.5 mx-3 mb-2 rounded-full overflow-hidden"
                style={{ background: "oklch(0.20 0.008 270)" }}
              >
                <motion.div
                  className="h-full rounded-full"
                  style={{ background: "var(--accent-500)" }}
                  initial={false}
                  animate={{ width: `${Math.max(2, progress)}%` }}
                  transition={{ duration: 0.4 }}
                />
              </div>
            )}

            {/* Expanded job list */}
            <AnimatePresence>
              {expanded && (
                <motion.div
                  initial={{ height: 0, opacity: 0 }}
                  animate={{ height: "auto", opacity: 1 }}
                  exit={{ height: 0, opacity: 0 }}
                  transition={{ duration: 0.2 }}
                  className="overflow-hidden"
                >
                  <ScrollArea className="max-h-[300px]">
                    <div className="px-2 pb-2 space-y-1">
                      <AnimatePresence mode="popLayout">
                        {jobs.map((job) => (
                          <TransferJobItem
                            key={job.id}
                            job={job}
                            fading={fadingIds.has(job.id)}
                          />
                        ))}
                      </AnimatePresence>
                    </div>
                  </ScrollArea>

                  {/* Footer actions */}
                  {completedCount > 0 && (
                    <div
                      className="flex items-center justify-end px-3 py-1.5 border-t"
                      style={{ borderColor: "oklch(1 0 0 / 0.05)" }}
                    >
                      <button
                        onClick={clearCompleted}
                        className="flex items-center gap-1 px-2 py-1 text-[10px] rounded-md transition-colors"
                        style={{ color: "var(--text-tertiary)" }}
                        onMouseEnter={(e) =>
                          (e.currentTarget.style.background = "oklch(0.18 0.008 270)")
                        }
                        onMouseLeave={(e) =>
                          (e.currentTarget.style.background = "transparent")
                        }
                      >
                        <Trash2 className="w-3 h-3" />
                        Clear completed
                      </button>
                    </div>
                  )}
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
