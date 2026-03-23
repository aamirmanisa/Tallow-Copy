import { type ReactNode } from "react";
import { useDroppable } from "@dnd-kit/core";
import { cn } from "@/lib/utils";

interface DroppableZoneProps {
  id: string;
  children: ReactNode;
  className?: string;
}

export function DroppableZone({ id, children, className }: DroppableZoneProps) {
  const { isOver, setNodeRef } = useDroppable({ id });

  return (
    <div
      ref={setNodeRef}
      className={cn(
        "transition-all duration-150",
        isOver && "ring-2 ring-[var(--accent-500)]/50 scale-[1.02]",
        className
      )}
    >
      {children}
    </div>
  );
}
