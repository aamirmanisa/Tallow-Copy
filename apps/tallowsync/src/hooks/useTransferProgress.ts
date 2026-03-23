// Transfer job tracking store and progress channel factory
// Manages active, completed, and errored transfer jobs

import { create } from "zustand";
import { Channel } from "@tauri-apps/api/core";

export interface TransferJob {
  id: string;
  type: "copy" | "sync" | "encrypt" | "decrypt";
  src: string;
  dest?: string;
  status: "running" | "complete" | "error";
  progress: number; // 0-100
  currentFile: string;
  bytesTotal: number;
  bytesDone: number;
  startedAt: number;
  completedAt?: number;
  error?: string;
}

interface TransferStore {
  jobs: TransferJob[];
  showQueue: boolean;
  addJob: (job: TransferJob) => void;
  updateJob: (id: string, update: Partial<TransferJob>) => void;
  removeJob: (id: string) => void;
  clearCompleted: () => void;
  toggleQueue: () => void;
  setShowQueue: (show: boolean) => void;
}

export const useTransferStore = create<TransferStore>((set) => ({
  jobs: [],
  showQueue: false,

  addJob: (job) =>
    set((state) => ({
      jobs: [...state.jobs, job],
      showQueue: true, // auto-show queue when job starts
    })),

  updateJob: (id, update) =>
    set((state) => ({
      jobs: state.jobs.map((j) => (j.id === id ? { ...j, ...update } : j)),
    })),

  removeJob: (id) =>
    set((state) => ({
      jobs: state.jobs.filter((j) => j.id !== id),
    })),

  clearCompleted: () =>
    set((state) => ({
      jobs: state.jobs.filter((j) => j.status === "running"),
    })),

  toggleQueue: () =>
    set((state) => ({ showQueue: !state.showQueue })),

  setShowQueue: (show) => set({ showQueue: show }),
}));

let nextJobId = 1;

export function createTransferJob(
  type: TransferJob["type"],
  src: string,
  dest?: string
): TransferJob {
  return {
    id: `job-${nextJobId++}-${Date.now()}`,
    type,
    src,
    dest,
    status: "running",
    progress: 0,
    currentFile: "",
    bytesTotal: 0,
    bytesDone: 0,
    startedAt: Date.now(),
  };
}

export function createCopyProgressChannel(jobId: string): Channel<unknown> {
  const channel = new Channel<unknown>();
  const { updateJob } = useTransferStore.getState();

  channel.onmessage = (event: unknown) => {
    const ev = event as Record<string, unknown>;
    switch (ev.type) {
      case "Scanning":
        updateJob(jobId, {
          currentFile: `Scanning... ${ev.files_found} files found`,
        });
        break;
      case "Copying":
        updateJob(jobId, {
          currentFile: ev.file as string,
          progress:
            (ev.bytes_total as number) > 0
              ? ((ev.bytes_done as number) / (ev.bytes_total as number)) * 100
              : 0,
          bytesDone: ev.bytes_done as number,
          bytesTotal: ev.bytes_total as number,
        });
        break;
      case "Verifying":
        updateJob(jobId, {
          currentFile: `Verifying: ${ev.file}`,
        });
        break;
      case "Complete":
        updateJob(jobId, {
          status: "complete",
          progress: 100,
          completedAt: Date.now(),
        });
        break;
      case "Error":
        updateJob(jobId, {
          status: "error",
          error: ev.message as string,
        });
        break;
    }
  };

  return channel;
}

export function createSyncProgressChannel(jobId: string): Channel<unknown> {
  const channel = new Channel<unknown>();
  const { updateJob } = useTransferStore.getState();

  channel.onmessage = (event: unknown) => {
    const ev = event as Record<string, unknown>;
    switch (ev.type) {
      case "Scanning":
        updateJob(jobId, {
          currentFile: `Scanning: ${ev.path}`,
        });
        break;
      case "Comparing":
        updateJob(jobId, {
          currentFile: `Comparing... ${ev.files_checked} files checked`,
        });
        break;
      case "Syncing":
        updateJob(jobId, {
          currentFile: ev.file as string,
          progress:
            (ev.bytes_total as number) > 0
              ? ((ev.bytes_done as number) / (ev.bytes_total as number)) * 100
              : 0,
          bytesDone: ev.bytes_done as number,
          bytesTotal: ev.bytes_total as number,
        });
        break;
      case "Complete":
        updateJob(jobId, {
          status: "complete",
          progress: 100,
          completedAt: Date.now(),
        });
        break;
      case "Error":
        updateJob(jobId, {
          status: "error",
          error: ev.message as string,
        });
        break;
    }
  };

  return channel;
}
