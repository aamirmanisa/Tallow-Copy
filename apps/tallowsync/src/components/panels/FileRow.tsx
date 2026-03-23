import { useDraggable } from "@dnd-kit/core";
import { CSS } from "@dnd-kit/utilities";
import { FileIcon } from "@/components/shared/FileIcon";
import { formatDate, formatFileSize } from "@/lib/utils";
import type { FileEntry } from "@/bindings";

interface FileRowProps {
  entry: FileEntry;
  index: number;
  isSelected: boolean;
  onClick: (entry: FileEntry, index: number, e: React.MouseEvent) => void;
  onDoubleClick: (entry: FileEntry) => void;
}

export function FileRow({
  entry,
  index,
  isSelected,
  onClick,
  onDoubleClick,
}: FileRowProps) {
  const { attributes, listeners, setNodeRef, transform, isDragging } =
    useDraggable({
      id: entry.name,
    });

  const style = transform
    ? {
        transform: CSS.Translate.toString(transform),
        opacity: isDragging ? 0.4 : 1,
      }
    : undefined;

  return (
    <button
      ref={setNodeRef}
      style={{
        height: 28,
        fontSize: 13,
        ...style,
      }}
      className={`w-full flex items-center px-3 transition-colors ${
        isSelected
          ? "bg-[var(--surface-active)] text-[var(--text-primary)]"
          : "text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
      }`}
      onClick={(e) => onClick(entry, index, e)}
      onDoubleClick={() => onDoubleClick(entry)}
      {...listeners}
      {...attributes}
    >
      <div className="flex items-center gap-2 flex-1 min-w-0">
        <FileIcon name={entry.name} isDir={entry.is_dir} className="w-4 h-4" />
        <span className="truncate">{entry.name}</span>
      </div>
      <div className="w-24 text-right text-[var(--text-tertiary)] text-xs">
        {entry.is_dir ? "--" : formatFileSize(entry.size)}
      </div>
      <div className="w-32 text-right text-[var(--text-tertiary)] text-xs">
        {formatDate(entry.modified)}
      </div>
    </button>
  );
}
