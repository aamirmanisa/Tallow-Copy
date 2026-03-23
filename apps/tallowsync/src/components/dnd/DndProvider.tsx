import { useState, useCallback, type ReactNode } from "react";
import {
  DndContext,
  DragOverlay,
  useSensor,
  useSensors,
  PointerSensor,
  type DragStartEvent,
  type DragEndEvent,
} from "@dnd-kit/core";
import { useAppStore } from "@/lib/store";
import { DragPreview } from "./DragPreview";

/** Drop zone identifiers for destination routing */
export type DestinationDrop =
  | "drop-connected"
  | "drop-people"
  | "drop-vaults"
  | "drop-panel-left"
  | "drop-panel-right";

interface DndProviderProps {
  children: ReactNode;
  onSyncRequest?: (files: string[]) => void;
  onSendRequest?: (files: string[]) => void;
  onEncryptRequest?: (files: string[]) => void;
  onCopyRequest?: (files: string[], target: "left" | "right") => void;
}

export function DndProvider({
  children,
  onSyncRequest,
  onSendRequest,
  onEncryptRequest,
  onCopyRequest,
}: DndProviderProps) {
  const [draggedFiles, setDraggedFiles] = useState<string[]>([]);

  const selectedFiles = useAppStore((s) => s.selectedFiles);

  // 8px activation distance prevents DnD from stealing clicks (Pitfall 5)
  const sensors = useSensors(
    useSensor(PointerSensor, {
      activationConstraint: { distance: 8 },
    })
  );

  const handleDragStart = useCallback(
    (event: DragStartEvent) => {
      const draggedId = String(event.active.id);

      // If the dragged item is already in the selection, drag all selected files.
      // Otherwise, drag just the single item.
      if (selectedFiles.includes(draggedId)) {
        setDraggedFiles([...selectedFiles]);
      } else {
        setDraggedFiles([draggedId]);
      }
    },
    [selectedFiles]
  );

  const handleDragEnd = useCallback(
    (event: DragEndEvent) => {
      const overId = event.over?.id as DestinationDrop | undefined;

      if (overId && draggedFiles.length > 0) {
        switch (overId) {
          case "drop-connected":
            onSyncRequest?.(draggedFiles);
            break;
          case "drop-people":
            onSendRequest?.(draggedFiles);
            break;
          case "drop-vaults":
            onEncryptRequest?.(draggedFiles);
            break;
          case "drop-panel-left":
            onCopyRequest?.(draggedFiles, "left");
            break;
          case "drop-panel-right":
            onCopyRequest?.(draggedFiles, "right");
            break;
        }
      }

      setDraggedFiles([]);
    },
    [draggedFiles, onSyncRequest, onSendRequest, onEncryptRequest, onCopyRequest]
  );

  const handleDragCancel = useCallback(() => {
    setDraggedFiles([]);
  }, []);

  return (
    <DndContext
      sensors={sensors}
      onDragStart={handleDragStart}
      onDragEnd={handleDragEnd}
      onDragCancel={handleDragCancel}
    >
      {children}
      <DragOverlay dropAnimation={null}>
        {draggedFiles.length > 0 ? (
          <DragPreview files={draggedFiles} />
        ) : null}
      </DragOverlay>
    </DndContext>
  );
}
