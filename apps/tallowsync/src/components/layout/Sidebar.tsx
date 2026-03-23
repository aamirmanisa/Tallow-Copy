import {
  ChevronLeft,
  ChevronRight,
  Download,
  FileText,
  HardDrive,
  Home,
  Loader2,
  Monitor,
} from "lucide-react";
import { useAppStore } from "@/lib/store";
import { useGetDrives } from "@/lib/tauri";

interface QuickAccessItem {
  label: string;
  icon: React.ReactNode;
  path: string;
}

const QUICK_ACCESS: QuickAccessItem[] = [
  {
    label: "Home",
    icon: <Home className="w-4 h-4" />,
    path: "C:\\Users",
  },
  {
    label: "Desktop",
    icon: <Monitor className="w-4 h-4" />,
    path: "C:\\Users\\Desktop",
  },
  {
    label: "Documents",
    icon: <FileText className="w-4 h-4" />,
    path: "C:\\Users\\Documents",
  },
  {
    label: "Downloads",
    icon: <Download className="w-4 h-4" />,
    path: "C:\\Users\\Downloads",
  },
];

// Fallback drives when Tauri IPC is unavailable (dev mode)
const FALLBACK_DRIVES = [
  { label: "C:", path: "C:\\", is_removable: false },
  { label: "D:", path: "D:\\", is_removable: false },
  { label: "E:", path: "E:\\", is_removable: false },
];

export function Sidebar() {
  const {
    sidebarCollapsed,
    toggleSidebar,
    activePanel,
    setLeftPanelPath,
    setRightPanelPath,
  } = useAppStore();

  // Fetch real drives from Rust backend
  const { data: drives, isLoading: drivesLoading } = useGetDrives();
  const driveList = drives ?? FALLBACK_DRIVES;

  const navigateTo = (path: string) => {
    if (activePanel === "left") {
      setLeftPanelPath(path);
    } else {
      setRightPanelPath(path);
    }
  };

  return (
    <div
      className="flex flex-col bg-zinc-900 border-r border-zinc-800 transition-all duration-200"
      style={{ width: sidebarCollapsed ? 40 : 200 }}
    >
      {/* Toggle button */}
      <button
        onClick={toggleSidebar}
        className="flex items-center justify-center h-8 hover:bg-zinc-800 transition-colors"
        aria-label={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
      >
        {sidebarCollapsed ? (
          <ChevronRight className="w-4 h-4 text-zinc-400" />
        ) : (
          <ChevronLeft className="w-4 h-4 text-zinc-400" />
        )}
      </button>

      {!sidebarCollapsed && (
        <div className="flex-1 overflow-y-auto px-2">
          {/* Quick Access */}
          <div className="mb-4">
            <h3 className="text-[10px] uppercase tracking-wider text-zinc-500 font-semibold px-2 mb-1">
              Quick Access
            </h3>
            {QUICK_ACCESS.map((item) => (
              <button
                key={item.path}
                onClick={() => navigateTo(item.path)}
                className="w-full flex items-center gap-2 px-2 py-1.5 text-sm text-zinc-300 hover:bg-zinc-800 rounded transition-colors"
              >
                {item.icon}
                <span className="truncate">{item.label}</span>
              </button>
            ))}
          </div>

          {/* Drives */}
          <div>
            <h3 className="text-[10px] uppercase tracking-wider text-zinc-500 font-semibold px-2 mb-1">
              Drives
            </h3>
            {drivesLoading && (
              <div className="flex items-center justify-center py-2">
                <Loader2 className="w-3.5 h-3.5 text-zinc-500 animate-spin" />
              </div>
            )}
            {driveList.map((drive) => (
              <button
                key={drive.path}
                onClick={() => navigateTo(drive.path)}
                className="w-full flex items-center gap-2 px-2 py-1.5 text-sm text-zinc-300 hover:bg-zinc-800 rounded transition-colors"
              >
                <HardDrive className="w-4 h-4 text-zinc-400" />
                <span>{drive.label}</span>
                {drive.is_removable && (
                  <span className="text-[9px] text-zinc-500 ml-auto">USB</span>
                )}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
