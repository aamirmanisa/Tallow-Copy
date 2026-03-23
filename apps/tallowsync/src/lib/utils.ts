import { type ClassValue, clsx } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

const SIZE_UNITS = ["B", "KB", "MB", "GB", "TB"] as const;

export function formatFileSize(bytes: number): string {
  if (bytes === 0) return "0 B";
  const i = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    SIZE_UNITS.length - 1,
  );
  const value = bytes / Math.pow(1024, i);
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${SIZE_UNITS[i]}`;
}

export function formatDate(epochMs: number): string {
  const date = new Date(epochMs);
  const now = Date.now();
  const diffMs = now - epochMs;
  const diffHours = diffMs / (1000 * 60 * 60);

  if (diffHours < 1) {
    const mins = Math.floor(diffMs / (1000 * 60));
    return mins <= 1 ? "Just now" : `${mins} min ago`;
  }
  if (diffHours < 24) {
    return `${Math.floor(diffHours)} hr ago`;
  }

  return date.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

export function getParentPath(path: string): string {
  // Normalize separators
  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  const lastSlash = normalized.lastIndexOf("/");

  if (lastSlash <= 0) {
    // Root or drive root
    if (/^[A-Za-z]:/.test(normalized)) return normalized.slice(0, 2) + "\\";
    return "/";
  }

  const parent = normalized.slice(0, lastSlash);
  // Handle drive root: "C:" -> "C:\"
  if (/^[A-Za-z]:$/.test(parent)) return parent + "\\";
  return parent;
}
