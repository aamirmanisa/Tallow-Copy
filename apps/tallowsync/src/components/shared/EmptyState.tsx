// Reusable empty state component with geometric line illustration and optional action

import type { LucideIcon } from "lucide-react";

interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  description: string;
  action?: { label: string; onClick: () => void };
}

export function EmptyState({ icon: Icon, title, description, action }: EmptyStateProps) {
  return (
    <div className="flex flex-col items-center justify-center py-8 px-4 text-center select-none">
      {/* Geometric line illustration using accent strokes */}
      <div className="relative mb-3">
        <svg
          width="56"
          height="56"
          viewBox="0 0 56 56"
          fill="none"
          xmlns="http://www.w3.org/2000/svg"
          className="opacity-40"
        >
          <circle
            cx="28"
            cy="28"
            r="24"
            stroke="var(--accent-600)"
            strokeWidth="1.5"
            strokeDasharray="4 3"
          />
          <circle
            cx="28"
            cy="28"
            r="14"
            stroke="var(--accent-500)"
            strokeWidth="1"
            opacity="0.6"
          />
        </svg>
        <div className="absolute inset-0 flex items-center justify-center">
          <Icon
            className="w-5 h-5"
            style={{ color: "var(--accent-500)" }}
            strokeWidth={1.5}
          />
        </div>
      </div>

      <h4
        className="text-xs font-semibold mb-1"
        style={{ color: "var(--text-primary)", letterSpacing: "-0.02em" }}
      >
        {title}
      </h4>
      <p
        className="text-[11px] leading-relaxed max-w-[180px]"
        style={{ color: "var(--text-tertiary)" }}
      >
        {description}
      </p>

      {action && (
        <button
          onClick={action.onClick}
          className="mt-3 text-[11px] font-medium px-3 py-1 rounded-md transition-colors"
          style={{
            background: "var(--accent-800)",
            color: "var(--accent-200)",
          }}
        >
          {action.label}
        </button>
      )}
    </div>
  );
}
