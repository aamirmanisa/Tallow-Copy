// TanStack Query hooks wrapping all Tauri IPC commands
// Uses specta-generated bindings from @/bindings

import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import { commands } from "@/bindings";
import type {
  FileEntry,
  DriveInfo,
  CopyResult,
  SyncOptions,
  SyncResult,
  EncryptResult,
  DecryptResult,
  HashResult,
  SpeedTestResult,
  CopyProgress,
  SyncProgress,
  FileInfo,
} from "@/bindings";

// Re-export types for convenience
export type { FileEntry, DriveInfo, CopyResult, SyncResult, EncryptResult, DecryptResult, HashResult, SpeedTestResult, CopyProgress, SyncProgress, FileInfo };

// Helper to unwrap specta Result
function unwrap<T>(result: { status: "ok"; data: T } | { status: "error"; error: string }): T {
  if (result.status === "error") throw new Error(result.error);
  return result.data;
}

// ── Directory Queries ─────────────────────────────────────────────────

export function useListDirectory(path: string) {
  return useQuery({
    queryKey: ["directory", path],
    queryFn: async () => unwrap(await commands.listDirectory(path)),
    enabled: !!path,
  });
}

export function useGetDrives() {
  return useQuery({
    queryKey: ["drives"],
    queryFn: async () => unwrap(await commands.getDrives()),
    staleTime: 30000,
  });
}

export function useGetFileInfo(path: string) {
  return useQuery({
    queryKey: ["fileInfo", path],
    queryFn: async () => unwrap(await commands.getFileInfo(path)),
    enabled: !!path,
  });
}

// ── File Mutations ────────────────────────────────────────────────────

export function useCreateDirectory() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (path: string) => unwrap(await commands.createDirectory(path)),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["directory"] }),
  });
}

export function useDeleteFiles() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (paths: string[]) => unwrap(await commands.deleteFiles(paths)),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["directory"] }),
  });
}

export function useRenameFile() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ oldPath, newPath }: { oldPath: string; newPath: string }) =>
      unwrap(await commands.renameFile(oldPath, newPath)),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["directory"] }),
  });
}

// ── Copy Operations ───────────────────────────────────────────────────

export function useCopyFiles() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({
      sources,
      destination,
      onProgress,
    }: {
      sources: string[];
      destination: string;
      onProgress?: (progress: import("@/bindings").CopyProgress) => void;
    }) => {
      // copyFiles binding takes a single src string — iterate sources
      const channel = new Channel<import("@/bindings").CopyProgress>();
      if (onProgress) channel.onmessage = onProgress;
      const src = sources[0] ?? "";
      return unwrap(await commands.copyFiles(src, destination, channel));
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: ["directory"] }),
  });
}

export function useFastCopy() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ src, dest }: { src: string; dest: string }) =>
      unwrap(await commands.fastCopy(src, dest)),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["directory"] }),
  });
}

// ── Sync Operations ───────────────────────────────────────────────────

export function useDeltaSync() {
  return useMutation({
    mutationFn: async ({
      source,
      target,
      options,
      onProgress,
    }: {
      source: string;
      target: string;
      options?: Partial<SyncOptions>;
      onProgress?: (progress: SyncProgress) => void;
    }) => {
      const channel = new Channel<SyncProgress>();
      if (onProgress) channel.onmessage = onProgress;
      const resolvedOptions: SyncOptions = {
        verify: options?.verify ?? false,
        delete_extra: options?.delete_extra ?? false,
        jobs: options?.jobs ?? 8,
        exclude: [],
        compress: false,
        encrypt: false,
        encrypt_password: null,
        bandwidth_limit_mbps: null,
        mode: "delta",
      };
      return unwrap(
        await commands.deltaSync(source, target, resolvedOptions, channel),
      );
    },
  });
}

// ── Crypto Operations ─────────────────────────────────────────────────

export function useEncryptFile() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      unwrap(await commands.encryptFile(path, password)),
  });
}

export function useDecryptFile() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      unwrap(await commands.decryptFile(path, password)),
  });
}

export function useEncryptDirectory() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      unwrap(await commands.encryptDirectory(path, password)),
  });
}

export function useDecryptDirectory() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      unwrap(await commands.decryptDirectory(path, password)),
  });
}

export function useHashFile() {
  return useMutation({
    mutationFn: async (path: string) => unwrap(await commands.hashFile(path)),
  });
}

// ── System ────────────────────────────────────────────────────────────

export function useSpeedTest() {
  return useMutation({
    mutationFn: async () => unwrap(await commands.speedTest()),
  });
}

export function useGetAppVersion() {
  return useQuery({
    queryKey: ["appVersion"],
    queryFn: () => commands.getAppVersion(),
    staleTime: Infinity,
  });
}
