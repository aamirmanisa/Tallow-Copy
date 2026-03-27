// Animated progress bar with color variants

interface ProgressBarProps {
  progress: number; // 0-100
  label?: string;
  variant?: "default" | "success" | "error";
}

// Map variants to inline styles using CSS vars / semantic colors
const variantStyles: Record<string, React.CSSProperties> = {
  default: { background: "var(--accent-500)" },
  success: { background: "oklch(0.72 0.17 145)" },  // green-500 equivalent
  error:   { background: "oklch(0.63 0.24 25)" },   // red-500 equivalent
};

export function ProgressBar({
  progress,
  label,
  variant = "default",
}: ProgressBarProps) {
  const clamped = Math.min(100, Math.max(0, progress));

  return (
    <div className="flex items-center gap-2 w-full">
      <div
        className="flex-1 h-2 rounded-full overflow-hidden"
        style={{ background: "var(--surface-hover)" }}
      >
        <div
          className="h-full rounded-full transition-all duration-300"
          style={{ width: `${clamped}%`, ...variantStyles[variant] }}
        />
      </div>
      <span
        className="text-[10px] tabular-nums w-8 text-right shrink-0"
        style={{ color: "var(--text-tertiary)" }}
      >
        {label ?? `${Math.round(clamped)}%`}
      </span>
    </div>
  );
}
