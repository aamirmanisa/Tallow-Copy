// Encryption/Decryption dialog with password input and validation

import { useState } from "react";
import { Lock, Unlock, Eye, EyeOff, Loader2, X } from "lucide-react";
import { useEncryptFileMutation, useDecryptFileMutation } from "@/lib/tauri";
import {
  useTransferStore,
  createTransferJob,
} from "@/hooks/useTransferProgress";

interface EncryptDialogProps {
  open: boolean;
  onClose: () => void;
  files: string[];
  mode: "encrypt" | "decrypt";
}

export function EncryptDialog({ open, onClose, files, mode }: EncryptDialogProps) {
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [processing, setProcessing] = useState(false);

  const encryptMutation = useEncryptFileMutation();
  const decryptMutation = useDecryptFileMutation();
  const addJob = useTransferStore((s) => s.addJob);
  const updateJob = useTransferStore((s) => s.updateJob);

  if (!open) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!password) {
      setError("Password is required");
      return;
    }

    if (mode === "encrypt" && password !== confirmPassword) {
      setError("Passwords do not match");
      return;
    }

    if (password.length < 4) {
      setError("Password must be at least 4 characters");
      return;
    }

    setProcessing(true);

    try {
      for (const filePath of files) {
        const job = createTransferJob(mode, filePath);
        addJob(job);

        try {
          if (mode === "encrypt") {
            await encryptMutation.mutateAsync({ path: filePath, password });
          } else {
            await decryptMutation.mutateAsync({ path: filePath, password });
          }
          updateJob(job.id, {
            status: "complete",
            progress: 100,
            completedAt: Date.now(),
          });
        } catch (err) {
          updateJob(job.id, {
            status: "error",
            error: err instanceof Error ? err.message : String(err),
          });
        }
      }

      setPassword("");
      setConfirmPassword("");
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setProcessing(false);
    }
  };

  const handleClose = () => {
    if (!processing) {
      setPassword("");
      setConfirmPassword("");
      setError(null);
      onClose();
    }
  };

  const Icon = mode === "encrypt" ? Lock : Unlock;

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
            <Icon className="w-5 h-5 text-blue-400" />
            <h2 className="text-sm font-medium text-zinc-100">
              {mode === "encrypt" ? "Encrypt Files" : "Decrypt Files"}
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
          {/* File list */}
          <div>
            <label className="block text-xs text-zinc-400 mb-1">
              {files.length === 1 ? "File" : `Files (${files.length})`}
            </label>
            <div className="max-h-24 overflow-y-auto bg-zinc-950 border border-zinc-800 rounded px-3 py-2">
              {files.map((f) => (
                <div key={f} className="text-xs text-zinc-300 truncate">
                  {f}
                </div>
              ))}
            </div>
          </div>

          {/* Password */}
          <div>
            <label className="block text-xs text-zinc-400 mb-1">Password</label>
            <div className="relative">
              <input
                type={showPassword ? "text" : "password"}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="w-full px-3 py-2 pr-10 bg-zinc-950 border border-zinc-800 rounded text-sm text-zinc-100 focus:outline-none focus:border-blue-500 transition-colors"
                placeholder="Enter password"
                autoFocus
              />
              <button
                type="button"
                onClick={() => setShowPassword(!showPassword)}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 hover:bg-zinc-800 rounded"
              >
                {showPassword ? (
                  <EyeOff className="w-3.5 h-3.5 text-zinc-500" />
                ) : (
                  <Eye className="w-3.5 h-3.5 text-zinc-500" />
                )}
              </button>
            </div>
          </div>

          {/* Confirm password (encrypt only) */}
          {mode === "encrypt" && (
            <div>
              <label className="block text-xs text-zinc-400 mb-1">
                Confirm Password
              </label>
              <input
                type={showPassword ? "text" : "password"}
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                className="w-full px-3 py-2 bg-zinc-950 border border-zinc-800 rounded text-sm text-zinc-100 focus:outline-none focus:border-blue-500 transition-colors"
                placeholder="Confirm password"
              />
            </div>
          )}

          {/* Error */}
          {error && (
            <div className="px-3 py-2 text-xs text-red-400 bg-red-950/30 border border-red-900/50 rounded">
              {error}
            </div>
          )}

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
              {mode === "encrypt" ? "Encrypt" : "Decrypt"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
