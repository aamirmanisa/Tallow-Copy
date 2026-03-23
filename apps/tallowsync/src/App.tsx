import { useState, useCallback, useEffect } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { ThemeProvider } from "@/components/providers/ThemeProvider";
import { SoundProvider, useSounds } from "@/components/shared/SoundManager";
import { DndProvider } from "@/components/dnd/DndProvider";
import { TitleBar } from "@/components/layout/TitleBar";
import { IconRail } from "@/components/layout/IconRail";
import { DestinationSidebar } from "@/components/layout/DestinationSidebar";
import { StatusBar } from "@/components/layout/StatusBar";
import { FilePanel } from "@/components/panels/FilePanel";
import { FileContextMenu } from "@/components/context/FileContextMenu";
import { TransferOverlay } from "@/components/panels/TransferOverlay";
import { CommandPalette } from "@/components/command/CommandPalette";
import { SpotlightTour } from "@/components/onboarding/SpotlightTour";
import { EncryptDialog } from "@/components/dialogs/EncryptDialog";
import { SyncConfigDialog } from "@/components/dialogs/SyncConfigDialog";
import { SettingsDialog } from "@/components/dialogs/SettingsDialog";
import { useAppStore } from "@/lib/store";
import { useTransferStore } from "@/hooks/useTransferProgress";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { getParentPath } from "@/lib/utils";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5000,
      refetchOnWindowFocus: true,
    },
  },
});

// ---------------------------------------------------------------------------
// AppContent -- the core layout wired with all plan 03-06 components
// ---------------------------------------------------------------------------

function AppContent() {
  const {
    leftPanelPath,
    rightPanelPath,
    setLeftPanelPath,
    setRightPanelPath,
    selectedFiles,
    setActiveSection,
  } = useAppStore();
  const showQueue = useTransferStore((s) => s.showQueue);
  const toggleQueue = useTransferStore((s) => s.toggleQueue);
  const jobs = useTransferStore((s) => s.jobs);

  const { playChime, playTick, playTone } = useSounds();

  // Dialog state
  const [encryptOpen, setEncryptOpen] = useState(false);
  const [encryptFiles, setEncryptFiles] = useState<string[]>([]);
  const [encryptMode, setEncryptMode] = useState<"encrypt" | "decrypt">(
    "encrypt"
  );
  const [syncOpen, setSyncOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const handleOpenEncrypt = useCallback(
    (files: string[], mode: "encrypt" | "decrypt") => {
      setEncryptFiles(files);
      setEncryptMode(mode);
      setEncryptOpen(true);
    },
    []
  );

  const handleOpenSync = useCallback(() => {
    setSyncOpen(true);
  }, []);

  // -- DndProvider callbacks --------------------------------------------------

  const handleSyncRequest = useCallback(
    (files: string[]) => {
      setSyncOpen(true);
    },
    []
  );

  const handleSendRequest = useCallback(
    (_files: string[]) => {
      // Placeholder -- Send dialog coming soon
      playTick();
    },
    [playTick]
  );

  const handleEncryptRequest = useCallback(
    (files: string[]) => {
      handleOpenEncrypt(files, "encrypt");
    },
    [handleOpenEncrypt]
  );

  const handleCopyRequest = useCallback(
    (_files: string[], _target: "left" | "right") => {
      playTick();
    },
    [playTick]
  );

  // -- CommandPalette callbacks -----------------------------------------------

  const handleCmdCopy = useCallback(() => {
    playTick();
  }, [playTick]);

  const handleCmdSync = useCallback(() => {
    setSyncOpen(true);
  }, []);

  const handleCmdEncrypt = useCallback(() => {
    if (selectedFiles.length > 0) {
      handleOpenEncrypt(selectedFiles, "encrypt");
    }
  }, [selectedFiles, handleOpenEncrypt]);

  const handleCmdSettings = useCallback(() => {
    setSettingsOpen(true);
  }, []);

  const handleCmdNavigate = useCallback(
    (section: string) => {
      if (["local", "connected", "people", "vaults"].includes(section)) {
        setActiveSection(section as any);
      }
    },
    [setActiveSection]
  );

  // -- Context menu callbacks (same actions) ----------------------------------

  const handleCtxCopy = handleCmdCopy;
  const handleCtxSync = handleCmdSync;
  const handleCtxEncrypt = handleCmdEncrypt;

  // -- Sound on transfer complete ---------------------------------------------

  useEffect(() => {
    const completed = jobs.filter((j) => j.status === "complete");
    if (completed.length > 0) {
      playChime();
    }
    const errors = jobs.filter((j) => j.status === "error");
    if (errors.length > 0) {
      playTone();
    }
    // Only fire on job status changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [jobs.map((j) => j.status).join(",")]);

  const runningCount = jobs.filter((j) => j.status === "running").length;

  const isDialogOpen = encryptOpen || syncOpen || settingsOpen;

  const handleNavigateParent = useCallback(
    (panelId: "left" | "right") => {
      const currentPath = panelId === "left" ? leftPanelPath : rightPanelPath;
      const parent = getParentPath(currentPath);
      if (panelId === "left") {
        setLeftPanelPath(parent);
      } else {
        setRightPanelPath(parent);
      }
    },
    [leftPanelPath, rightPanelPath, setLeftPanelPath, setRightPanelPath]
  );

  useKeyboardShortcuts({
    isDialogOpen,
    onNavigateParent: handleNavigateParent,
    onRefresh: () => {
      queryClient.invalidateQueries({ queryKey: ["directory"] });
    },
    onSettings: () => setSettingsOpen(true),
  });

  return (
    <DndProvider
      onSyncRequest={handleSyncRequest}
      onSendRequest={handleSendRequest}
      onEncryptRequest={handleEncryptRequest}
      onCopyRequest={handleCopyRequest}
    >
      <div
        data-tour="app-shell"
        className="flex flex-col h-screen overflow-hidden"
        style={{
          background: "var(--surface-base)",
          color: "var(--text-primary)",
          fontFamily: "'Inter', system-ui, sans-serif",
        }}
      >
        <TitleBar />
        <div className="flex flex-1 overflow-hidden">
          <IconRail />
          <DestinationSidebar />
          <div className="flex-1 overflow-hidden">
            <FileContextMenu
              selectedFiles={selectedFiles}
              onCopy={handleCtxCopy}
              onSync={handleCtxSync}
              onEncrypt={handleCtxEncrypt}
            >
              <PanelGroup direction="horizontal" className="h-full">
                <Panel defaultSize={50} minSize={30}>
                  <div data-tour="file-panel">
                    <FilePanel
                      panelId="left"
                      onOpenEncrypt={handleOpenEncrypt}
                      onOpenSync={handleOpenSync}
                    />
                  </div>
                </Panel>
                <PanelResizeHandle className="w-1 transition-colors" style={{ background: "var(--surface-sidebar)", }} />
                <Panel defaultSize={50} minSize={30}>
                  <FilePanel
                    panelId="right"
                    onOpenEncrypt={handleOpenEncrypt}
                    onOpenSync={handleOpenSync}
                  />
                </Panel>
              </PanelGroup>
            </FileContextMenu>
          </div>
        </div>
        <div data-tour="status-bar">
          <StatusBar
            onToggleQueue={toggleQueue}
            queueVisible={showQueue}
            activeTransfers={runningCount}
          />
        </div>
      </div>

      {/* Floating overlay -- outside layout flow */}
      <TransferOverlay />

      {/* Command palette -- modal, outside layout flow */}
      <CommandPalette
        onCopy={handleCmdCopy}
        onSync={handleCmdSync}
        onEncrypt={handleCmdEncrypt}
        onSettings={handleCmdSettings}
        onNavigate={handleCmdNavigate}
        onPlaceholder={(label) => {
          // TODO: Toast notification
          console.log(`[CommandPalette] ${label} -- not yet implemented`);
        }}
      />

      {/* Onboarding tour -- highest z-index */}
      <SpotlightTour />

      {/* Dialogs */}
      <EncryptDialog
        open={encryptOpen}
        onClose={() => setEncryptOpen(false)}
        files={encryptFiles}
        mode={encryptMode}
      />
      <SyncConfigDialog
        open={syncOpen}
        onClose={() => setSyncOpen(false)}
        srcPath={leftPanelPath}
        destPath={rightPanelPath}
      />
      <SettingsDialog
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
      />
    </DndProvider>
  );
}

// ---------------------------------------------------------------------------
// App root -- provider stack
// ---------------------------------------------------------------------------

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <SoundProvider>
          <AppContent />
        </SoundProvider>
      </ThemeProvider>
    </QueryClientProvider>
  );
}
