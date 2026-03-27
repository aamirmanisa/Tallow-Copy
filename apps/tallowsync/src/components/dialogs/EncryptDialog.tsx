// Encryption/Decryption dialog with password input and validation

import { useState } from "react";
import { Lock, Unlock, Eye, EyeOff, Loader2, X } from "lucide-react";
import { useEncryptFile, useDecryptFile } from "@/lib/tauri";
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

  const encryptMutation = useEncryptFile();
  const decryptMutation = useDecryptFile();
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
            <Icon className="w-5 h-5" style={{ color: "var(--accent-400)" }} />
            <h2 className="text-sm font-medium" style={{ color: "var(--text-primary)" }}>
              {mode === "encrypt" ? "Encrypt Files" : "Decrypt Files"}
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
          {/* File list */}
          <div>
            <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>
              {files.length === 1 ? "File" : `Files (${files.length})`}
            </label>
            <div
              className="max-h-24 overflow-y-auto rounded px-3 py-2 border"
              style={{
                background: "var(--surface-base)",
                borderColor: "var(--border)",
              }}
            >
              {files.map((f) => (
                <div key={f} className="text-xs truncate" style={{ color: "var(--text-secondary)" }}>
                  {f}
                </div>
              ))}
            </div>
          </div>

          {/* Password */}
          <div>
            <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>
              Password
            </label>
            <div className="relative">
              <input
                type={showPassword ? "text" : "password"}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="w-full px-3 py-2 pr-10 rounded text-sm transition-colors focus:outline-none border"
                style={{
                  background: "var(--surface-base)",
                  borderColor: "var(--border)",
                  color: "var(--text-primary)",
                }}
                onFocus={(e) => (e.currentTarget.style.borderColor = "var(--accent-500)")}
                onBlur={(e) => (e.currentTarget.style.borderColor = "var(--border)")}
                placeholder="Enter password"
                autoFocus
              />
              <button
                type="button"
                onClick={() => setShowPassword(!showPassword)}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 rounded hover:bg-[var(--surface-hover)]"
              >
                {showPassword ? (
                  <EyeOff className="w-3.5 h-3.5" style={{ color: "var(--text-tertiary)" }} />
                ) : (
                  <Eye className="w-3.5 h-3.5" style={{ color: "var(--text-tertiary)" }} />
                )}
              </button>
            </div>
          </div>

          {/* Confirm password (encrypt only) */}
          {mode === "encrypt" && (
            <div>
              <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>
                Confirm Password
              </label>
              <input
                type={showPassword ? "text" : "password"}
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                className="w-full px-3 py-2 rounded text-sm transition-colors focus:outline-none border"
                style={{
                  background: "var(--surface-base)",
                  borderColor: "var(--border)",
                  color: "var(--text-primary)",
                }}
                onFocus={(e) => (e.currentTarget.style.borderColor = "var(--accent-500)")}
                onBlur={(e) => (e.currentTarget.style.borderColor = "var(--border)")}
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
              {mode === "encrypt" ? "Encrypt" : "Decrypt"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
