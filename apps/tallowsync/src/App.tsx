import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { TitleBar } from "@/components/layout/TitleBar";
import { Sidebar } from "@/components/layout/Sidebar";
import { StatusBar } from "@/components/layout/StatusBar";
import { FilePanel } from "@/components/panels/FilePanel";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5000,
      refetchOnWindowFocus: true,
    },
  },
});

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <div className="flex flex-col h-screen bg-zinc-950 text-zinc-50 overflow-hidden">
        <TitleBar />
        <div className="flex flex-1 overflow-hidden">
          <Sidebar />
          <PanelGroup direction="horizontal" className="flex-1">
            <Panel defaultSize={50} minSize={30}>
              <FilePanel panelId="left" />
            </Panel>
            <PanelResizeHandle className="w-1 bg-zinc-800 hover:bg-blue-500 transition-colors" />
            <Panel defaultSize={50} minSize={30}>
              <FilePanel panelId="right" />
            </Panel>
          </PanelGroup>
        </div>
        <StatusBar />
      </div>
    </QueryClientProvider>
  );
}
