/**
 * PasswordDialog — proper modal for encryption/decryption passwords.
 * Replaces all prompt() calls. Uses portal to render above everything.
 */
import { useState, useEffect, useRef, useCallback } from "react";

interface PasswordDialogProps {
  open: boolean;
  title: string;
  description?: string;
  confirmLabel?: string;
  onConfirm: (password: string) => void;
  onCancel: () => void;
}

export function PasswordDialog({
  open,
  title,
  description,
  confirmLabel = "Confirm",
  onConfirm,
  onCancel,
}: PasswordDialogProps) {
  const [pw, setPw] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPw, setShowPw] = useState(false);
  const [error, setError] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setPw("");
      setConfirm("");
      setError("");
      setShowPw(false);
      setTimeout(() => inputRef.current?.focus(), 50);
    }
  }, [open]);

  const handleSubmit = useCallback(() => {
    if (pw.length < 1) {
      setError("Password is required");
      return;
    }
    if (confirm && pw !== confirm) {
      setError("Passwords do not match");
      return;
    }
    onConfirm(pw);
  }, [pw, confirm, onConfirm]);

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === "Enter") handleSubmit();
      if (e.key === "Escape") onCancel();
    },
    [handleSubmit, onCancel]
  );

  if (!open) return null;

  return (
    <div className="pw-overlay" onClick={onCancel}>
      <div className="pw-dialog" onClick={(e) => e.stopPropagation()} onKeyDown={handleKeyDown}>
        <div className="pw-title">{title}</div>
        {description && <div className="pw-desc">{description}</div>}

        <div className="pw-field">
          <label className="pw-label">Password</label>
          <div className="pw-input-wrap">
            <input
              ref={inputRef}
              className="field-input"
              type={showPw ? "text" : "password"}
              value={pw}
              onChange={(e) => { setPw(e.target.value); setError(""); }}
              placeholder="Enter password"
              autoComplete="off"
            />
            <button
              className="pw-toggle"
              onClick={() => setShowPw((v) => !v)}
              tabIndex={-1}
              type="button"
            >
              {showPw ? "Hide" : "Show"}
            </button>
          </div>
        </div>

        {title.toLowerCase().includes("encrypt") && (
          <div className="pw-field">
            <label className="pw-label">Confirm Password</label>
            <input
              className="field-input"
              type={showPw ? "text" : "password"}
              value={confirm}
              onChange={(e) => { setConfirm(e.target.value); setError(""); }}
              placeholder="Confirm password"
              autoComplete="off"
            />
          </div>
        )}

        {error && <div className="pw-error">{error}</div>}

        <div className="pw-actions">
          <button className="cbtn cbtn-secondary" onClick={onCancel}>Cancel</button>
          <button className="cbtn cbtn-primary" onClick={handleSubmit}>{confirmLabel}</button>
        </div>
      </div>
    </div>
  );
}
