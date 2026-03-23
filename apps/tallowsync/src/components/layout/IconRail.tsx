import { Globe, HardDrive, Lock, Settings, Users } from "lucide-react";
import { useAppStore, type Section } from "@/lib/store";
import { DroppableZone } from "@/components/dnd/DroppableZone";

interface SectionItem {
  id: Section;
  label: string;
  icon: React.ReactNode;
  /** Droppable zone ID -- undefined means not droppable (e.g. local) */
  dropId?: string;
}

const SECTIONS: SectionItem[] = [
  { id: "local", label: "Local", icon: <HardDrive className="w-5 h-5" /> },
  { id: "connected", label: "Connected", icon: <Globe className="w-5 h-5" />, dropId: "drop-connected" },
  { id: "people", label: "People", icon: <Users className="w-5 h-5" />, dropId: "drop-people" },
  { id: "vaults", label: "Vaults", icon: <Lock className="w-5 h-5" />, dropId: "drop-vaults" },
];

export function IconRail() {
  const activeSection = useAppStore((s) => s.activeSection);
  const setActiveSection = useAppStore((s) => s.setActiveSection);

  return (
    <div
      data-tour="icon-rail"
      className="flex flex-col h-full w-12 shrink-0 bg-[var(--surface-sidebar,oklch(0.12_0.008_270))] border-r border-[var(--border)]"
    >
      {/* Section icons */}
      <div className="flex flex-col items-center pt-2 gap-0.5">
        {SECTIONS.map((section) => {
          const isActive = activeSection === section.id;

          const btn = (
            <button
              key={section.id}
              onClick={() => setActiveSection(section.id)}
              title={section.label}
              className={[
                "relative flex items-center justify-center w-12 h-12 transition-colors duration-150",
                isActive
                  ? "text-[var(--accent-color,oklch(0.72_0.19_192))]"
                  : "text-[var(--muted-foreground)] hover:text-[var(--foreground)]",
              ].join(" ")}
            >
              {/* Active indicator -- left accent border */}
              {isActive && (
                <span
                  className="absolute left-0 top-2 bottom-2 w-0.5 rounded-r-full bg-[var(--accent-color,oklch(0.72_0.19_192))] transition-all duration-200"
                />
              )}
              {section.icon}
            </button>
          );

          // Wrap droppable sections in DroppableZone
          if (section.dropId) {
            return (
              <DroppableZone key={section.id} id={section.dropId} className="rounded-lg">
                {btn}
              </DroppableZone>
            );
          }

          return btn;
        })}
      </div>

      {/* Spacer */}
      <div className="flex-1" />

      {/* Settings button at bottom */}
      <div className="flex flex-col items-center pb-2">
        <button
          title="Settings"
          className="flex items-center justify-center w-12 h-12 text-[var(--muted-foreground)] hover:text-[var(--foreground)] transition-colors duration-150"
        >
          <Settings className="w-5 h-5" />
        </button>
      </div>
    </div>
  );
}
