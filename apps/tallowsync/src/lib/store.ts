import { create } from "zustand";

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

  // Sidebar
  sidebarCollapsed: boolean;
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

  // Sidebar
  sidebarCollapsed: false,
  toggleSidebar: () =>
    set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),

  // Active panel
  activePanel: "left",
  setActivePanel: (panel) => set({ activePanel: panel }),
}));
