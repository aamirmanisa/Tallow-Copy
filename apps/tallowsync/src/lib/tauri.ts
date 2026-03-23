// TanStack Query hooks wrapping all Tauri IPC commands
// Provides reactive data fetching and mutation with cache invalidation

import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import {
  listDirectory,
  getDrives,
  createDirectory,
  deleteFiles,
  renameFile,
  getFileInfo,
  copyFiles,
  fastCopy,
  deltaSync,
  encryptFile,
  decryptFile,
  encryptDirectory,
  decryptDirectory,
  hashFile,
  speedTest,
  getAppVersion,
  type FileEntry,
  type DriveInfo,
  type CopyResult,
  type SyncOptions,
  type SyncResult,
  type EncryptResult,
  type DecryptResult,
  type HashResult,
  type SpeedTestResult,
  type CopyProgress,
  type SyncProgress,
  type FileInfo,
} from "@/bindings";

// ── Directory Queries ─────────────────────────────────────────────────

export function useListDirectory(path: string) {
  return useQuery({
    queryKey: ["directory", path],
    queryFn: () => listDirectory(path),
    staleTime: 2000,
    refetchOnWindowFocus: true,
    enabled: !!path,
  });
}

export function useGetDrives() {
  return useQuery({
    queryKey: ["drives"],
    queryFn: () => getDrives(),
    staleTime: 30000,
  });
}

export function useGetFileInfo(path: string) {
  return useQuery({
    queryKey: ["fileInfo", path],
    queryFn: () => getFileInfo(path),
    enabled: !!path,
  });
}

export function useGetAppVersion() {
  return useQuery({
    queryKey: ["appVersion"],
    queryFn: () => getAppVersion(),
    staleTime: Infinity,
  });
}

// ── Copy Mutations ────────────────────────────────────────────────────

export function useCopyFilesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({
      src,
      dest,
      onProgress,
    }: {
      src: string;
      dest: string;
      onProgress?: (event: CopyProgress) => void;
    }) => copyFiles(src, dest, onProgress),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
  });
}

export function useFastCopyMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ src, dest }: { src: string; dest: string }) =>
      fastCopy(src, dest),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
  });
}

// ── Sync Mutations ────────────────────────────────────────────────────

export function useDeltaSyncMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({
      src,
      dest,
      options,
      onProgress,
    }: {
      src: string;
      dest: string;
      options: SyncOptions;
      onProgress?: (event: SyncProgress) => void;
    }) => deltaSync(src, dest, options, onProgress),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
  });
}

// ── Crypto Mutations ──────────────────────────────────────────────────

export function useEncryptFileMutation() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      encryptFile(path, password),
  });
}

export function useDecryptFileMutation() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      decryptFile(path, password),
  });
}

export function useEncryptDirectoryMutation() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      encryptDirectory(path, password),
  });
}

export function useDecryptDirectoryMutation() {
  return useMutation({
    mutationFn: async ({ path, password }: { path: string; password: string }) =>
      decryptDirectory(path, password),
  });
}

export function useHashFileMutation() {
  return useMutation({
    mutationFn: async ({ path }: { path: string }) => hashFile(path),
  });
}

// ── System Mutations ──────────────────────────────────────────────────

export function useSpeedTestMutation() {
  return useMutation({
    mutationFn: () => speedTest(),
  });
}

// ── Filesystem Mutations ──────────────────────────────────────────────

export function useDeleteFilesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (paths: string[]) => deleteFiles(paths),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
  });
}

export function useCreateDirectoryMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (path: string) => createDirectory(path),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
  });
}

export function useRenameFileMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({
      oldPath,
      newPath,
    }: {
      oldPath: string;
      newPath: string;
    }) => renameFile(oldPath, newPath),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
  });
}

// Re-export types for convenience
export type {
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
};
