import { useState, useCallback } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { TitleBar } from "@/components/layout/TitleBar";
import { Sidebar } from "@/components/layout/Sidebar";
import { StatusBar } from "@/components/layout/StatusBar";
import { FilePanel } from "@/components/panels/FilePanel";
import { TransferQueue } from "@/components/panels/TransferQueue";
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

function AppContent() {
  const {
    leftPanelPath,
    rightPanelPath,
    setLeftPanelPath,
    setRightPanelPath,
  } = useAppStore();
  const showQueue = useTransferStore((s) => s.showQueue);
  const toggleQueue = useTransferStore((s) => s.toggleQueue);
  const jobs = useTransferStore((s) => s.jobs);

  // Dialog state
  const [encryptOpen, setEncryptOpen] = useState(false);
  const [encryptFiles, setEncryptFiles] = useState<string[]>([]);
  const [encryptMode, setEncryptMode] = useState<"encrypt" | "decrypt">(
    "encrypt"
  );
  const [syncOpen, setSyncOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const handleOpenEncrypt = (files: string[], mode: "encrypt" | "decrypt") => {
    setEncryptFiles(files);
    setEncryptMode(mode);
    setEncryptOpen(true);
  };

  const handleOpenSync = () => {
    setSyncOpen(true);
  };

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
    <div className="flex flex-col h-screen bg-zinc-950 text-zinc-50 overflow-hidden">
      <TitleBar />
      <div className="flex flex-1 overflow-hidden">
        <Sidebar />
        <PanelGroup direction="vertical" className="flex-1">
          {/* File panels area */}
          <Panel defaultSize={showQueue ? 75 : 100} minSize={40}>
            <PanelGroup direction="horizontal" className="h-full">
              <Panel defaultSize={50} minSize={30}>
                <FilePanel
                  panelId="left"
                  onOpenEncrypt={handleOpenEncrypt}
                  onOpenSync={handleOpenSync}
                />
              </Panel>
              <PanelResizeHandle className="w-1 bg-zinc-800 hover:bg-blue-500 transition-colors" />
              <Panel defaultSize={50} minSize={30}>
                <FilePanel
                  panelId="right"
                  onOpenEncrypt={handleOpenEncrypt}
                  onOpenSync={handleOpenSync}
                />
              </Panel>
            </PanelGroup>
          </Panel>

          {/* Transfer queue (collapsible) */}
          {showQueue && (
            <>
              <PanelResizeHandle className="h-1 bg-zinc-800 hover:bg-blue-500 transition-colors" />
              <Panel defaultSize={25} minSize={10} maxSize={50}>
                <TransferQueue />
              </Panel>
            </>
          )}
        </PanelGroup>
      </div>
      <StatusBar
        onToggleQueue={toggleQueue}
        queueVisible={showQueue}
        activeTransfers={runningCount}
      />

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
    </div>
  );
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AppContent />
    </QueryClientProvider>
  );
}
