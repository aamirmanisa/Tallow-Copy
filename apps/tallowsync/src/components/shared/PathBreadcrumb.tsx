import { ChevronRight } from "lucide-react";

interface PathBreadcrumbProps {
  path: string;
  onNavigate: (path: string) => void;
}

export function PathBreadcrumb({ path, onNavigate }: PathBreadcrumbProps) {
  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  const parts = normalized.split("/").filter(Boolean);

  // Build clickable segments with cumulative paths
  const segments: { label: string; fullPath: string }[] = [];

  // Detect drive letter (Windows: "C:")
  const hasDrive = /^[A-Za-z]:/.test(parts[0] ?? "");

  if (hasDrive && parts.length > 0) {
    segments.push({ label: parts[0], fullPath: parts[0] + "\\" });
    for (let i = 1; i < parts.length; i++) {
      const prev = segments[segments.length - 1].fullPath.replace(/\\$/, "");
      segments.push({ label: parts[i], fullPath: prev + "\\" + parts[i] });
    }
  } else {
    // Unix-style
    segments.push({ label: "/", fullPath: "/" });
    for (let i = 0; i < parts.length; i++) {
      segments.push({
        label: parts[i],
        fullPath: "/" + parts.slice(0, i + 1).join("/"),
      });
    }
  }

  return (
    <div className="flex items-center gap-0.5 text-sm min-w-0 overflow-hidden">
      {segments.map((seg, i) => (
        <div key={seg.fullPath} className="flex items-center gap-0.5 min-w-0">
          {i > 0 && (
            <ChevronRight className="w-3.5 h-3.5 text-zinc-600 shrink-0" />
          )}
          <button
            onClick={() => onNavigate(seg.fullPath)}
            className="text-zinc-400 hover:text-zinc-200 transition-colors truncate px-1 py-0.5 rounded hover:bg-zinc-800"
            title={seg.fullPath}
          >
            {seg.label}
          </button>
        </div>
      ))}
    </div>
  );
}
