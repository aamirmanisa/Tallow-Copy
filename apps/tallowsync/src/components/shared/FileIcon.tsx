import {
  Archive,
  Code,
  File,
  FileText,
  Folder,
  Image,
  Music,
  Video,
} from "lucide-react";
import { cn } from "@/lib/utils";

interface FileIconProps {
  name: string;
  isDir: boolean;
  extension?: string;
  className?: string;
}

const IMAGE_EXTS = new Set(["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico"]);
const CODE_EXTS = new Set(["ts", "tsx", "js", "jsx", "rs", "py", "go", "c", "cpp", "h", "java", "rb", "tl"]);
const DOC_EXTS = new Set(["pdf", "doc", "docx", "txt", "md", "rtf", "odt"]);
const ARCHIVE_EXTS = new Set(["zip", "tar", "gz", "7z", "rar", "bz2", "xz", "zst"]);
const AUDIO_EXTS = new Set(["mp3", "wav", "flac", "ogg", "aac", "m4a"]);
const VIDEO_EXTS = new Set(["mp4", "mkv", "avi", "mov", "wmv", "webm"]);

export function FileIcon({ name, isDir, extension, className }: FileIconProps) {
  const ext = extension ?? name.split(".").pop()?.toLowerCase() ?? "";
  const iconClass = cn("w-4 h-4", className);

  if (isDir) {
    return <Folder className={cn(iconClass, "text-amber-400")} />;
  }

  if (IMAGE_EXTS.has(ext)) {
    return <Image className={cn(iconClass, "text-pink-400")} />;
  }

  if (CODE_EXTS.has(ext)) {
    return <Code className={cn(iconClass, "text-green-400")} />;
  }

  if (DOC_EXTS.has(ext)) {
    return <FileText className={cn(iconClass, "text-blue-400")} />;
  }

  if (ARCHIVE_EXTS.has(ext)) {
    return <Archive className={cn(iconClass, "text-yellow-400")} />;
  }

  if (AUDIO_EXTS.has(ext)) {
    return <Music className={cn(iconClass, "text-purple-400")} />;
  }

  if (VIDEO_EXTS.has(ext)) {
    return <Video className={cn(iconClass, "text-red-400")} />;
  }

  // Default file icon: use OKLCH text-tertiary via inline style
  return <File className={iconClass} style={{ color: "var(--text-secondary)" }} />;
}
