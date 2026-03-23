import { File } from "lucide-react";

interface DragPreviewProps {
  files: string[];
}

export function DragPreview({ files }: DragPreviewProps) {
  const firstName = files[0] ?? "File";
  const extraCount = files.length - 1;

  return (
    <div
      className="frosted squircle shadow-layered pointer-events-none"
      style={{
        background: "var(--surface-card)",
        border: "1px solid oklch(0.30 0.01 270 / 0.5)",
        padding: "8px 12px",
        display: "flex",
        alignItems: "center",
        gap: "8px",
        minWidth: 120,
        maxWidth: 280,
        animation: "drag-preview-in 150ms ease-out",
      }}
    >
      <File
        className="shrink-0"
        style={{ width: 16, height: 16, color: "var(--accent-400)" }}
      />
      <span
        className="truncate"
        style={{
          fontSize: 13,
          color: "var(--text-primary)",
          fontWeight: 500,
        }}
      >
        {firstName}
      </span>
      {extraCount > 0 && (
        <span
          className="shrink-0"
          style={{
            fontSize: 11,
            fontWeight: 600,
            color: "var(--accent-300)",
            background: "var(--accent-900)",
            borderRadius: 9999,
            padding: "1px 7px",
          }}
        >
          +{extraCount}
        </span>
      )}
    </div>
  );
}
