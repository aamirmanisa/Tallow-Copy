// Delta-sync configuration dialog
// Configures source/dest, verify, delete extra, parallel jobs

import { useState } from "react";
import { RefreshCcw, Loader2, X } from "lucide-react";
import { useDeltaSync } from "@/lib/tauri";
import {
  useTransferStore,
  createTransferJob,
  createSyncProgressChannel,
} from "@/hooks/useTransferProgress";

interface SyncConfigDialogProps {
  open: boolean;
  onClose: () => void;
  srcPath: string;
  destPath: string;
}

export function SyncConfigDialog({
  open,
  onClose,
  srcPath,
  destPath,
}: SyncConfigDialogProps) {
  const [verify, setVerify] = useState(true);
  const [deleteExtra, setDeleteExtra] = useState(false);
  const [jobs, setJobs] = useState(4);
  const [processing, setProcessing] = useState(false);

  const syncMutation = useDeltaSync();
  const addJob = useTransferStore((s) => s.addJob);

  if (!open) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setProcessing(true);

    const job = createTransferJob("sync", srcPath, destPath);
    addJob(job);

    const channel = createSyncProgressChannel(job.id);

    try {
      await syncMutation.mutateAsync({
        source: srcPath,
        target: destPath,
        options: {
          verify,
          delete_extra: deleteExtra,
          jobs,
        },
      });
    } catch {
      // Error handled by progress channel
    }

    setProcessing(false);
    onClose();
  };

  const handleClose = () => {
    if (!processing) {
      onClose();
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      {/* Backdrop */}
      <div
        className="absolute inset-0 backdrop-blur-sm"
        style={{ background: "oklch(0 0 0 / 0.60)" }}
        onClick={handleClose}
      />

      {/* Dialog */}
      <div
        className="relative w-full max-w-md rounded-lg shadow-xl border"
        style={{
          background: "var(--surface-card)",
          borderColor: "var(--border)",
        }}
      >
        {/* Header */}
        <div
          className="flex items-center justify-between px-5 py-4 border-b"
          style={{ borderColor: "var(--border)" }}
        >
          <div className="flex items-center gap-2">
            <RefreshCcw className="w-5 h-5" style={{ color: "var(--accent-400)" }} />
            <h2 className="text-sm font-medium" style={{ color: "var(--text-primary)" }}>
              Delta Sync Configuration
            </h2>
          </div>
          <button
            onClick={handleClose}
            className="p-1 rounded transition-colors hover:bg-[var(--surface-hover)]"
          >
            <X className="w-4 h-4" style={{ color: "var(--text-secondary)" }} />
          </button>
        </div>

        {/* Body */}
        <form onSubmit={handleSubmit} className="px-5 py-4 space-y-4">
          {/* Source */}
          <div>
            <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>
              Source Directory
            </label>
            <div
              className="px-3 py-2 rounded text-sm truncate border"
              style={{
                background: "var(--surface-base)",
                borderColor: "var(--border)",
                color: "var(--text-secondary)",
              }}
            >
              {srcPath}
            </div>
          </div>

          {/* Destination */}
          <div>
            <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>
              Destination Directory
            </label>
            <div
              className="px-3 py-2 rounded text-sm truncate border"
              style={{
                background: "var(--surface-base)",
                borderColor: "var(--border)",
                color: "var(--text-secondary)",
              }}
            >
              {destPath}
            </div>
          </div>

          {/* Options */}
          <div className="space-y-3">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={verify}
                onChange={(e) => setVerify(e.target.checked)}
                className="w-4 h-4 rounded"
                style={{
                  borderColor: "var(--border)",
                  background: "var(--surface-base)",
                  accentColor: "var(--accent-500)",
                }}
              />
              <div>
                <span className="text-sm" style={{ color: "var(--text-primary)" }}>
                  Verify with BLAKE3
                </span>
                <p className="text-[10px]" style={{ color: "var(--text-tertiary)" }}>
                  Verify file integrity after sync using BLAKE3 hashes
                </p>
              </div>
            </label>

            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={deleteExtra}
                onChange={(e) => setDeleteExtra(e.target.checked)}
                className="w-4 h-4 rounded"
                style={{
                  borderColor: "var(--border)",
                  background: "var(--surface-base)",
                  accentColor: "var(--accent-500)",
                }}
              />
              <div>
                <span className="text-sm" style={{ color: "var(--text-primary)" }}>
                  Delete extra files
                </span>
                <p className="text-[10px]" style={{ color: "var(--text-tertiary)" }}>
                  Remove files in destination that don't exist in source
                </p>
              </div>
            </label>

            <div>
              <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>
                Parallel Jobs
              </label>
              <input
                type="number"
                min={1}
                max={32}
                value={jobs}
                onChange={(e) =>
                  setJobs(Math.min(32, Math.max(1, parseInt(e.target.value) || 1)))
                }
                className="w-20 px-3 py-1.5 rounded text-sm transition-colors focus:outline-none border"
                style={{
                  background: "var(--surface-base)",
                  borderColor: "var(--border)",
                  color: "var(--text-primary)",
                }}
                onFocus={(e) => (e.currentTarget.style.borderColor = "var(--accent-500)")}
                onBlur={(e) => (e.currentTarget.style.borderColor = "var(--border)")}
              />
              <span className="ml-2 text-[10px]" style={{ color: "var(--text-tertiary)" }}>
                (1-32, default 4)
              </span>
            </div>
          </div>

          {/* Actions */}
          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={handleClose}
              disabled={processing}
              className="px-4 py-2 text-xs rounded transition-colors disabled:opacity-50 hover:bg-[var(--surface-hover)]"
              style={{ color: "var(--text-secondary)" }}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={processing}
              className="flex items-center gap-2 px-4 py-2 text-xs rounded transition-colors disabled:opacity-50 hover:opacity-90"
              style={{
                background: "var(--accent-500)",
                color: "oklch(0.15 0.01 192)",
              }}
            >
              {processing && <Loader2 className="w-3 h-3 animate-spin" />}
              Start Sync
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
