/**
 * Zustand store for Tallow — persists settings, schedules, security config.
 *
 * IMPORTANT: When defaults change, bump STORE_VERSION to force reset.
 */
import { create } from "zustand";
import { persist } from "zustand/middleware";

const STORE_VERSION = 2; // Bump this to reset all persisted state

// ─── Settings ────────────────────────────────────────────────────────────────

export interface AppSettings {
  showHidden: boolean;
  confirmDelete: boolean;
  verifyAfterCopy: boolean;
  autoStart: boolean;
  minimizeToTray: boolean;
  defaultThreads: number;
  defaultMode: string;
  defaultExclude: string;
}

// ─── Schedule ────────────────────────────────────────────────────────────────

export interface Schedule {
  id: string;
  name: string;
  cron: string;
  source: string;
  dest: string;
  mode: string;
  enabled: boolean;
}

// ─── Security ────────────────────────────────────────────────────────────────

export interface SecurityConfig {
  fileTypeValidation: boolean;
  avScan: boolean;
  yaraRules: boolean;
  signedManifests: boolean;
  mtlsAuth: boolean;
  keyRotation: boolean;
  transferExpiry: boolean;
  expiryHours: number;
}

// ─── Cloud Provider ──────────────────────────────────────────────────────────

export interface CloudProvider {
  id: string;
  name: string;
  type: "s3" | "gcs" | "azure";
  connected: boolean;
  bucket: string;
  region: string;
}

// ─── Audit Entry ─────────────────────────────────────────────────────────────

export interface AuditEntry {
  id: number;
  timestamp: string;
  action: string;
  detail: string;
  hash: string;
}

// ─── Store ───────────────────────────────────────────────────────────────────

interface AppStore {
  _version: number;

  // Settings
  settings: AppSettings;
  updateSettings: (partial: Partial<AppSettings>) => void;

  // Schedules
  schedules: Schedule[];
  addSchedule: (schedule: Schedule) => void;
  removeSchedule: (id: string) => void;
  toggleSchedule: (id: string) => void;
  updateSchedule: (id: string, partial: Partial<Schedule>) => void;

  // Security
  security: SecurityConfig;
  updateSecurity: (partial: Partial<SecurityConfig>) => void;

  // Cloud providers
  clouds: CloudProvider[];
  addCloud: (provider: CloudProvider) => void;
  removeCloud: (id: string) => void;
  updateCloud: (id: string, partial: Partial<CloudProvider>) => void;

  // Audit log
  auditLog: AuditEntry[];
  addAudit: (entry: Omit<AuditEntry, "id">) => void;
  clearAudit: () => void;

  // Last paths
  lastSrcPath: string;
  lastDestPath: string;
  setLastPaths: (src: string, dest: string) => void;

  // Full reset
  resetAll: () => void;
}

let _auditId = 0;

const DEFAULT_STATE = {
  _version: STORE_VERSION,

  settings: {
    showHidden: false,
    confirmDelete: true,
    verifyAfterCopy: true,
    autoStart: false,
    minimizeToTray: true,
    defaultThreads: 16,
    defaultMode: "delta",
    defaultExclude: "",
  },

  schedules: [] as Schedule[],

  security: {
    fileTypeValidation: true,
    avScan: true,
    yaraRules: false,
    signedManifests: true,
    mtlsAuth: false,
    keyRotation: true,
    transferExpiry: true,
    expiryHours: 24,
  },

  clouds: [] as CloudProvider[],
  auditLog: [] as AuditEntry[],
  lastSrcPath: "",
  lastDestPath: "",
};

export const useAppStore = create<AppStore>()(
  persist(
    (set) => ({
      ...DEFAULT_STATE,

      updateSettings: (partial) =>
        set((s) => ({ settings: { ...s.settings, ...partial } })),

      addSchedule: (schedule) =>
        set((s) => ({ schedules: [...s.schedules, schedule] })),
      removeSchedule: (id) =>
        set((s) => ({ schedules: s.schedules.filter((x) => x.id !== id) })),
      toggleSchedule: (id) =>
        set((s) => ({
          schedules: s.schedules.map((x) =>
            x.id === id ? { ...x, enabled: !x.enabled } : x
          ),
        })),
      updateSchedule: (id, partial) =>
        set((s) => ({
          schedules: s.schedules.map((x) =>
            x.id === id ? { ...x, ...partial } : x
          ),
        })),

      updateSecurity: (partial) =>
        set((s) => ({ security: { ...s.security, ...partial } })),

      addCloud: (provider) =>
        set((s) => ({ clouds: [...s.clouds, provider] })),
      removeCloud: (id) =>
        set((s) => ({ clouds: s.clouds.filter((x) => x.id !== id) })),
      updateCloud: (id, partial) =>
        set((s) => ({
          clouds: s.clouds.map((x) =>
            x.id === id ? { ...x, ...partial } : x
          ),
        })),

      addAudit: (entry) =>
        set((s) => ({
          auditLog: [...s.auditLog.slice(-999), { ...entry, id: ++_auditId }],
        })),
      clearAudit: () => set({ auditLog: [] }),

      setLastPaths: (src, dest) => set({ lastSrcPath: src, lastDestPath: dest }),

      resetAll: () => set({ ...DEFAULT_STATE }),
    }),
    {
      name: "tallowsync-store",
      version: STORE_VERSION,
      migrate: (_persisted, version) => {
        // If stored version doesn't match current, merge persisted settings with defaults
        // so user settings are preserved while new fields get default values
        if (version !== STORE_VERSION) {
          console.log(`[Tallow] Store version mismatch (${version} -> ${STORE_VERSION}), merging with defaults`);
          const persisted = _persisted as any;
          return {
            ...DEFAULT_STATE,
            ...persisted,
            _version: STORE_VERSION,
            settings: { ...DEFAULT_STATE.settings, ...(persisted?.settings || {}) },
            security: { ...DEFAULT_STATE.security, ...(persisted?.security || {}) },
            schedules: persisted?.schedules || DEFAULT_STATE.schedules,
            clouds: persisted?.clouds || DEFAULT_STATE.clouds,
            auditLog: persisted?.auditLog || DEFAULT_STATE.auditLog,
            lastSrcPath: persisted?.lastSrcPath || DEFAULT_STATE.lastSrcPath,
            lastDestPath: persisted?.lastDestPath || DEFAULT_STATE.lastDestPath,
          } as any;
        }
        return _persisted;
      },
    }
  )
);
