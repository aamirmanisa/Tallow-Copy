// Animated progress bar with color variants

interface ProgressBarProps {
  progress: number; // 0-100
  label?: string;
  variant?: "default" | "success" | "error";
}

const variantColors = {
  default: "bg-blue-500",
  success: "bg-green-500",
  error: "bg-red-500",
} as const;

export function ProgressBar({
  progress,
  label,
  variant = "default",
}: ProgressBarProps) {
  const clamped = Math.min(100, Math.max(0, progress));

  return (
    <div className="flex items-center gap-2 w-full">
      <div className="flex-1 h-2 bg-zinc-800 rounded-full overflow-hidden">
        <div
          className={`h-full rounded-full transition-all duration-300 ${variantColors[variant]}`}
          style={{ width: `${clamped}%` }}
        />
      </div>
      <span className="text-[10px] text-zinc-500 tabular-nums w-8 text-right shrink-0">
        {label ?? `${Math.round(clamped)}%`}
      </span>
    </div>
  );
}
