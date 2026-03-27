// Transfer queue panel showing active, completed, and errored transfer jobs
// Collapsible bottom panel like a terminal panel in VS Code

import {
  Copy,
  RefreshCw,
  Lock,
  Unlock,
  X,
  Check,
  AlertCircle,
  Trash2,
} from "lucide-react";
import { useTransferStore, type TransferJob } from "@/hooks/useTransferProgress";
import { ProgressBar } from "@/components/shared/ProgressBar";
import { formatFileSize } from "@/lib/utils";

const typeIcons: Record<TransferJob["type"], typeof Copy> = {
  copy: Copy,
  sync: RefreshCw,
  encrypt: Lock,
  decrypt: Unlock,
};

function truncatePath(path: string, maxLen = 40): string {
  if (path.length <= maxLen) return path;
  const start = path.slice(0, 15);
  const end = path.slice(-maxLen + 18);
  return `${start}...${end}`;
}

function formatSpeed(bytesDone: number, startedAt: number): string {
  const elapsed = (Date.now() - startedAt) / 1000;
  if (elapsed <= 0) return "";
  const speed = bytesDone / elapsed;
  return `${formatFileSize(speed)}/s`;
}

function formatDuration(startedAt: number, completedAt?: number): string {
  const end = completedAt ?? Date.now();
  const seconds = Math.round((end - startedAt) / 1000);
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${mins}m ${secs}s`;
}

function JobRow({ job }: { job: TransferJob }) {
  const removeJob = useTransferStore((s) => s.removeJob);
  const Icon = typeIcons[job.type];

  return (
    <div
      className="flex items-center gap-3 px-3 py-2 transition-colors hover:bg-[var(--surface-hover)]"
      style={{ background: "transparent" }}
    >
      {/* Type icon */}
      <div className="shrink-0">
        {job.status === "complete" ? (
          <Check className="w-4 h-4 text-green-400" />
        ) : job.status === "error" ? (
          <AlertCircle className="w-4 h-4 text-red-400" />
        ) : (
          <Icon className="w-4 h-4" style={{ color: "var(--text-secondary)" }} />
        )}
      </div>

      {/* Info */}
      <div className="flex-1 min-w-0">
        <div className="flex items-center gap-1 text-xs" style={{ color: "var(--text-secondary)" }}>
          <span className="truncate">{truncatePath(job.src)}</span>
          {job.dest && (
            <>
              <span className="shrink-0" style={{ color: "var(--text-tertiary)" }}>-&gt;</span>
              <span className="truncate">{truncatePath(job.dest)}</span>
            </>
          )}
        </div>

        {/* Progress or status */}
        {job.status === "running" && (
          <div className="mt-1 space-y-0.5">
            <ProgressBar progress={job.progress} />
            <div
              className="flex items-center justify-between text-[10px]"
              style={{ color: "var(--text-tertiary)" }}
            >
              <span className="truncate max-w-[60%]">{job.currentFile}</span>
              <span className="shrink-0">
                {formatSpeed(job.bytesDone, job.startedAt)}
              </span>
            </div>
          </div>
        )}

        {job.status === "complete" && (
          <div className="mt-1">
            <ProgressBar progress={100} variant="success" />
            <div className="text-[10px] text-green-400 mt-0.5">
              Completed in {formatDuration(job.startedAt, job.completedAt)}
            </div>
          </div>
        )}

        {job.status === "error" && (
          <div className="mt-1">
            <ProgressBar progress={job.progress} variant="error" />
            <div className="text-[10px] text-red-400 mt-0.5">
              {job.error ?? "Unknown error"}
            </div>
          </div>
        )}
      </div>

      {/* Cancel/remove button */}
      <button
        onClick={() => removeJob(job.id)}
        className="p-1 rounded transition-colors shrink-0 hover:bg-[var(--surface-hover)]"
        title={job.status === "running" ? "Cancel" : "Remove"}
      >
        <X className="w-3 h-3" style={{ color: "var(--text-tertiary)" }} />
      </button>
    </div>
  );
}

export function TransferQueue() {
  const jobs = useTransferStore((s) => s.jobs);
  const clearCompleted = useTransferStore((s) => s.clearCompleted);

  const runningCount = jobs.filter((j) => j.status === "running").length;
  const completedCount = jobs.filter(
    (j) => j.status === "complete" || j.status === "error"
  ).length;

  return (
    <div
      className="flex flex-col h-full border-t"
      style={{
        background: "var(--surface-base)",
        borderColor: "var(--border)",
      }}
    >
      {/* Header */}
      <div
        className="flex items-center justify-between px-3 py-1.5 border-b"
        style={{
          background: "var(--surface-card)",
          borderColor: "var(--border)",
        }}
      >
        <div className="flex items-center gap-2 text-xs" style={{ color: "var(--text-secondary)" }}>
          <span className="font-medium">Transfers</span>
          {runningCount > 0 && (
            <span
              className="px-1.5 py-0.5 rounded text-[10px]"
              style={{
                background: "oklch(0.72 0.19 192 / 0.20)",
                color: "var(--accent-400)",
              }}
            >
              {runningCount} active
            </span>
          )}
        </div>
        {completedCount > 0 && (
          <button
            onClick={clearCompleted}
            className="flex items-center gap-1 px-2 py-0.5 text-[10px] rounded transition-colors hover:bg-[var(--surface-hover)]"
            style={{ color: "var(--text-tertiary)" }}
            onMouseEnter={(e) => (e.currentTarget.style.color = "var(--text-secondary)")}
            onMouseLeave={(e) => (e.currentTarget.style.color = "var(--text-tertiary)")}
          >
            <Trash2 className="w-3 h-3" />
            Clear completed
          </button>
        )}
      </div>

      {/* Job list */}
      <div className="flex-1 overflow-y-auto max-h-[200px]">
        {jobs.length === 0 ? (
          <div className="flex items-center justify-center py-6 text-xs" style={{ color: "var(--text-tertiary)" }}>
            No transfers
          </div>
        ) : (
          jobs.map((job) => <JobRow key={job.id} job={job} />)
        )}
      </div>
    </div>
  );
}
