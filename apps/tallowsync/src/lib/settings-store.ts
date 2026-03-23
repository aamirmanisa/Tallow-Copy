import { create } from "zustand";
import { persist } from "zustand/middleware";

export interface SettingsState {
  // General
  defaultLeftPath: string;
  defaultRightPath: string;
  showHiddenFiles: boolean;
  confirmBeforeDelete: boolean;

  // Transfer
  defaultParallelJobs: number;
  verifyAfterCopy: boolean;

  // Appearance
  theme: "dark";
  sidebarDefaultCollapsed: boolean;
  accentHue: number;
  soundEnabled: boolean;
  vimMode: boolean;

  // Actions
  setDefaultLeftPath: (path: string) => void;
  setDefaultRightPath: (path: string) => void;
  setShowHiddenFiles: (show: boolean) => void;
  setConfirmBeforeDelete: (confirm: boolean) => void;
  setDefaultParallelJobs: (jobs: number) => void;
  setVerifyAfterCopy: (verify: boolean) => void;
  setSidebarDefaultCollapsed: (collapsed: boolean) => void;
  setAccentHue: (hue: number) => void;
  setSoundEnabled: (enabled: boolean) => void;
  setVimMode: (enabled: boolean) => void;
}

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => ({
      // General defaults
      defaultLeftPath: "C:\\",
      defaultRightPath: "C:\\",
      showHiddenFiles: false,
      confirmBeforeDelete: true,

      // Transfer defaults
      defaultParallelJobs: 8,
      verifyAfterCopy: true,

      // Appearance defaults
      theme: "dark" as const,
      sidebarDefaultCollapsed: false,
      accentHue: 192,
      soundEnabled: true,
      vimMode: false,

      // Actions
      setDefaultLeftPath: (path) => set({ defaultLeftPath: path }),
      setDefaultRightPath: (path) => set({ defaultRightPath: path }),
      setShowHiddenFiles: (show) => set({ showHiddenFiles: show }),
      setConfirmBeforeDelete: (confirm) => set({ confirmBeforeDelete: confirm }),
      setDefaultParallelJobs: (jobs) =>
        set({ defaultParallelJobs: Math.max(1, Math.min(32, jobs)) }),
      setVerifyAfterCopy: (verify) => set({ verifyAfterCopy: verify }),
      setSidebarDefaultCollapsed: (collapsed) =>
        set({ sidebarDefaultCollapsed: collapsed }),
      setAccentHue: (hue) =>
        set({ accentHue: Math.max(0, Math.min(360, hue)) }),
      setSoundEnabled: (enabled) => set({ soundEnabled: enabled }),
      setVimMode: (enabled) => set({ vimMode: enabled }),
    }),
    {
      name: "tallowsync-settings",
    }
  )
);
