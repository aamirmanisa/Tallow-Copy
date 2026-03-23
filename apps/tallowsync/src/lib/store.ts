import { create } from "zustand";

/** Navigation sections for the icon rail / destination sidebar */
export type Section = "local" | "connected" | "people" | "vaults";

export interface AppStore {
  // Panel state
  leftPanelPath: string;
  rightPanelPath: string;
  setLeftPanelPath: (path: string) => void;
  setRightPanelPath: (path: string) => void;

  // Selection
  selectedFiles: string[];
  setSelectedFiles: (files: string[]) => void;
  toggleFileSelection: (file: string) => void;
  clearSelection: () => void;

  // View
  viewMode: "list" | "grid";
  setViewMode: (mode: "list" | "grid") => void;
  showHidden: boolean;
  toggleShowHidden: () => void;

  // Sidebar (new: destinations model)
  activeSection: Section;
  setActiveSection: (section: Section) => void;
  sidebarExpanded: boolean;
  toggleSidebarExpanded: () => void;

  /** @deprecated Use sidebarExpanded (inverted) */
  sidebarCollapsed: boolean;
  /** @deprecated Use toggleSidebarExpanded */
  toggleSidebar: () => void;

  // Active panel
  activePanel: "left" | "right";
  setActivePanel: (panel: "left" | "right") => void;
}

export const useAppStore = create<AppStore>((set) => ({
  // Panel state - default to C:\ on Windows
  leftPanelPath: "C:\\",
  rightPanelPath: "C:\\",
  setLeftPanelPath: (path) => set({ leftPanelPath: path }),
  setRightPanelPath: (path) => set({ rightPanelPath: path }),

  // Selection
  selectedFiles: [],
  setSelectedFiles: (files) => set({ selectedFiles: files }),
  toggleFileSelection: (file) =>
    set((state) => ({
      selectedFiles: state.selectedFiles.includes(file)
        ? state.selectedFiles.filter((f) => f !== file)
        : [...state.selectedFiles, file],
    })),
  clearSelection: () => set({ selectedFiles: [] }),

  // View
  viewMode: "list",
  setViewMode: (mode) => set({ viewMode: mode }),
  showHidden: false,
  toggleShowHidden: () => set((state) => ({ showHidden: !state.showHidden })),

  // Sidebar — destinations model
  activeSection: "local",
  setActiveSection: (section) => set({ activeSection: section }),
  sidebarExpanded: true,
  toggleSidebarExpanded: () =>
    set((state) => ({
      sidebarExpanded: !state.sidebarExpanded,
      sidebarCollapsed: state.sidebarExpanded, // keep legacy in sync
    })),

  /** @deprecated */
  sidebarCollapsed: false,
  /** @deprecated */
  toggleSidebar: () =>
    set((state) => ({
      sidebarCollapsed: !state.sidebarCollapsed,
      sidebarExpanded: state.sidebarCollapsed, // keep new field in sync
    })),

  // Active panel
  activePanel: "left",
  setActivePanel: (panel) => set({ activePanel: panel }),
}));
