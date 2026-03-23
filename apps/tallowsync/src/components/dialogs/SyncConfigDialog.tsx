// Delta-sync configuration dialog
// Configures source/dest, verify, delete extra, parallel jobs

import { useState } from "react";
import { RefreshCcw, Loader2, X } from "lucide-react";
import { useDeltaSyncMutation } from "@/lib/tauri";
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

  const syncMutation = useDeltaSyncMutation();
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
        src: srcPath,
        dest: destPath,
        options: {
          verify,
          delete_extra: deleteExtra,
          jobs,
        },
        onProgress: (event) => {
          // Progress handled by createSyncProgressChannel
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
        className="absolute inset-0 bg-black/60 backdrop-blur-sm"
        onClick={handleClose}
      />

      {/* Dialog */}
      <div className="relative w-full max-w-md bg-zinc-900 border border-zinc-700 rounded-lg shadow-xl">
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-4 border-b border-zinc-800">
          <div className="flex items-center gap-2">
            <RefreshCcw className="w-5 h-5 text-blue-400" />
            <h2 className="text-sm font-medium text-zinc-100">
              Delta Sync Configuration
            </h2>
          </div>
          <button
            onClick={handleClose}
            className="p-1 hover:bg-zinc-800 rounded transition-colors"
          >
            <X className="w-4 h-4 text-zinc-400" />
          </button>
        </div>

        {/* Body */}
        <form onSubmit={handleSubmit} className="px-5 py-4 space-y-4">
          {/* Source */}
          <div>
            <label className="block text-xs text-zinc-400 mb-1">
              Source Directory
            </label>
            <div className="px-3 py-2 bg-zinc-950 border border-zinc-800 rounded text-sm text-zinc-300 truncate">
              {srcPath}
            </div>
          </div>

          {/* Destination */}
          <div>
            <label className="block text-xs text-zinc-400 mb-1">
              Destination Directory
            </label>
            <div className="px-3 py-2 bg-zinc-950 border border-zinc-800 rounded text-sm text-zinc-300 truncate">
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
                className="w-4 h-4 rounded border-zinc-700 bg-zinc-950 text-blue-600 focus:ring-blue-500"
              />
              <div>
                <span className="text-sm text-zinc-200">
                  Verify with BLAKE3
                </span>
                <p className="text-[10px] text-zinc-500">
                  Verify file integrity after sync using BLAKE3 hashes
                </p>
              </div>
            </label>

            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={deleteExtra}
                onChange={(e) => setDeleteExtra(e.target.checked)}
                className="w-4 h-4 rounded border-zinc-700 bg-zinc-950 text-blue-600 focus:ring-blue-500"
              />
              <div>
                <span className="text-sm text-zinc-200">
                  Delete extra files
                </span>
                <p className="text-[10px] text-zinc-500">
                  Remove files in destination that don't exist in source
                </p>
              </div>
            </label>

            <div>
              <label className="block text-xs text-zinc-400 mb-1">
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
                className="w-20 px-3 py-1.5 bg-zinc-950 border border-zinc-800 rounded text-sm text-zinc-100 focus:outline-none focus:border-blue-500 transition-colors"
              />
              <span className="ml-2 text-[10px] text-zinc-500">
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
              className="px-4 py-2 text-xs text-zinc-400 hover:bg-zinc-800 rounded transition-colors disabled:opacity-50"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={processing}
              className="flex items-center gap-2 px-4 py-2 text-xs text-white bg-blue-600 hover:bg-blue-700 rounded transition-colors disabled:opacity-50"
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
