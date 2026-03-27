import {
  Cloud,
  Download,
  FileText,
  FolderOpen,
  Globe,
  HardDrive,
  Home,
  Lock,
  Monitor,
  Server,
  User,
  Users,
} from "lucide-react";
import { useAppStore, type Section } from "@/lib/store";
import { useGetDrives } from "@/lib/tauri";
import { EmptyState } from "@/components/shared/EmptyState";

// -- Section Headers ----------------------------------------------------------

const SECTION_TITLES: Record<Section, string> = {
  local: "Local",
  connected: "Network Destinations",
  people: "Contacts",
  vaults: "Encrypted Vaults",
};

// -- Quick Access Items -------------------------------------------------------

interface NavItem {
  label: string;
  icon: React.ReactNode;
  path: string;
}

const QUICK_ACCESS: NavItem[] = [
  { label: "Home", icon: <Home className="w-4 h-4" />, path: "C:\\Users" },
  { label: "Documents", icon: <FileText className="w-4 h-4" />, path: "C:\\Users\\Documents" },
  { label: "Downloads", icon: <Download className="w-4 h-4" />, path: "C:\\Users\\Downloads" },
  { label: "Desktop", icon: <Monitor className="w-4 h-4" />, path: "C:\\Users\\Desktop" },
];

// Fallback drives when Tauri IPC is unavailable (dev mode)
const FALLBACK_DRIVES = [
  { label: "C:", path: "C:\\", is_removable: false },
  { label: "D:", path: "D:\\", is_removable: false },
  { label: "E:", path: "E:\\", is_removable: false },
];

// -- Network Destinations (placeholder) ----------------------------------------

interface NetworkDest {
  label: string;
  address: string;
  icon: React.ReactNode;
  online: boolean;
  direction: "one-way" | "two-way";
}

const NETWORK_DESTINATIONS: NetworkDest[] = [
  { label: "NAS", address: "\\\\192.168.1.100", icon: <Server className="w-4 h-4" />, online: true, direction: "two-way" },
  { label: "S3 Bucket", address: "s3://my-backup", icon: <Cloud className="w-4 h-4" />, online: true, direction: "one-way" },
  { label: "FTP Server", address: "ftp://files.example.com", icon: <Globe className="w-4 h-4" />, online: false, direction: "one-way" },
];

// -- Contacts (placeholder) ---------------------------------------------------

interface Contact {
  name: string;
  initials: string;
  online: boolean;
}

const CONTACTS: Contact[] = [
  { name: "Alice Chen", initials: "AC", online: true },
  { name: "Bob Nakamura", initials: "BN", online: true },
  { name: "Carol Rivera", initials: "CR", online: false },
];

// -- Vaults (placeholder) -----------------------------------------------------

interface Vault {
  name: string;
  lastAccessed: string;
}

const VAULTS: Vault[] = [
  { name: "Personal Vault", lastAccessed: "2 hours ago" },
  { name: "Work Vault", lastAccessed: "3 days ago" },
];

// -- Section Content Components -----------------------------------------------

function LocalSection() {
  const activePanel = useAppStore((s) => s.activePanel);
  const setLeftPanelPath = useAppStore((s) => s.setLeftPanelPath);
  const setRightPanelPath = useAppStore((s) => s.setRightPanelPath);
  const { data: drives } = useGetDrives();
  const driveList = drives ?? FALLBACK_DRIVES;

  const navigateTo = (path: string) => {
    if (activePanel === "left") {
      setLeftPanelPath(path);
    } else {
      setRightPanelPath(path);
    }
  };

  return (
    <>
      <SidebarGroup title="Quick Access">
        {QUICK_ACCESS.map((item) => (
          <SidebarRow key={item.path} onClick={() => navigateTo(item.path)}>
            {item.icon}
            <span className="truncate">{item.label}</span>
          </SidebarRow>
        ))}
      </SidebarGroup>

      <SidebarGroup title="Drives">
        {driveList.map((drive: any) => (
          <SidebarRow key={drive.path} onClick={() => navigateTo(drive.path)}>
            <HardDrive className="w-4 h-4" />
            <span className="truncate">{drive.label}</span>
            {drive.is_removable && (
              <span className="text-[9px] text-yellow-500 ml-auto">USB</span>
            )}
          </SidebarRow>
        ))}
      </SidebarGroup>
    </>
  );
}

function ConnectedSection() {
  if (NETWORK_DESTINATIONS.length === 0) {
    return (
      <EmptyState
        icon={Globe}
        title="No connected devices"
        description="Add network endpoints to sync files with remote machines."
      />
    );
  }

  return (
    <>
      <SidebarGroup title="Endpoints">
        {NETWORK_DESTINATIONS.map((dest) => (
          <SidebarRow key={dest.address}>
            <span className="relative">
              {dest.icon}
              <StatusDot online={dest.online} />
            </span>
            <div className="flex flex-col min-w-0">
              <span className="truncate text-sm leading-tight">{dest.label}</span>
              <span className="truncate text-[10px] leading-tight" style={{ color: "var(--text-tertiary)" }}>
                {dest.address}
              </span>
            </div>
            <span className="ml-auto text-[10px]" style={{ color: "var(--text-tertiary)" }}>
              {dest.direction === "two-way" ? "\u2194" : "\u2192"}
            </span>
          </SidebarRow>
        ))}
      </SidebarGroup>
      <p className="px-3 text-[10px] italic mt-2" style={{ color: "var(--text-tertiary)" }}>
        Drop files here to sync
      </p>
    </>
  );
}

function PeopleSection() {
  if (CONTACTS.length === 0) {
    return (
      <EmptyState
        icon={Users}
        title="No contacts yet"
        description="Discover peers on your network or add contacts to send files directly."
      />
    );
  }

  return (
    <>
      <SidebarGroup title="People">
        {CONTACTS.map((contact) => (
          <SidebarRow key={contact.name}>
            <span className="relative flex items-center justify-center w-6 h-6 rounded-full bg-[var(--accent-color,oklch(0.72_0.19_192))] text-[10px] font-semibold text-[var(--background)] shrink-0">
              {contact.initials}
              <StatusDot online={contact.online} />
            </span>
            <span className="truncate text-sm">{contact.name}</span>
          </SidebarRow>
        ))}
      </SidebarGroup>
      <p className="px-3 text-[10px] italic mt-2" style={{ color: "var(--text-tertiary)" }}>
        Drop files here to send
      </p>
    </>
  );
}

function VaultsSection() {
  if (VAULTS.length === 0) {
    return (
      <EmptyState
        icon={Lock}
        title="No vaults"
        description="Create an encrypted vault to protect sensitive files with AES-256-GCM."
        action={{ label: "Create vault", onClick: () => {} }}
      />
    );
  }

  return (
    <>
      <SidebarGroup title="Vaults">
        {VAULTS.map((vault) => (
          <SidebarRow key={vault.name}>
            <Lock className="w-4 h-4" />
            <div className="flex flex-col min-w-0">
              <span className="truncate text-sm leading-tight">{vault.name}</span>
              <span className="truncate text-[10px] leading-tight" style={{ color: "var(--text-tertiary)" }}>
                {vault.lastAccessed}
              </span>
            </div>
          </SidebarRow>
        ))}
      </SidebarGroup>
      <p className="px-3 text-[10px] italic mt-2" style={{ color: "var(--text-tertiary)" }}>
        Drop files here to encrypt
      </p>
    </>
  );
}

// -- Shared Primitives --------------------------------------------------------

function SidebarGroup({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="mb-3">
      <h3
        className="text-[10px] uppercase font-semibold px-3 mb-1"
        style={{ color: "var(--text-tertiary)", letterSpacing: "0.06em" }}
      >
        {title}
      </h3>
      <div className="flex flex-col">{children}</div>
    </div>
  );
}

function SidebarRow({
  children,
  onClick,
}: {
  children: React.ReactNode;
  onClick?: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className="flex items-center gap-2 px-3 h-7 text-[var(--foreground)] hover:bg-[var(--accent)]/40 rounded-md mx-1 transition-colors duration-100 text-left"
    >
      {children}
    </button>
  );
}

function StatusDot({ online }: { online: boolean }) {
  return (
    <span
      className={[
        "absolute -bottom-0.5 -right-0.5 w-2 h-2 rounded-full border border-[var(--surface-sidebar,oklch(0.12_0.008_270))]",
        online ? "bg-emerald-500" : "bg-[var(--text-tertiary)]",
      ].join(" ")}
    />
  );
}

// -- Section Switcher ---------------------------------------------------------

const SECTION_CONTENT: Record<Section, React.FC> = {
  local: LocalSection,
  connected: ConnectedSection,
  people: PeopleSection,
  vaults: VaultsSection,
};

// -- Main Component -----------------------------------------------------------

export function DestinationSidebar() {
  const activeSection = useAppStore((s) => s.activeSection);
  const sidebarExpanded = useAppStore((s) => s.sidebarExpanded);

  const SectionContent = SECTION_CONTENT[activeSection];

  return (
    <div
      data-tour="destination-sidebar"
      className="flex flex-col h-full shrink-0 border-r border-[var(--border)] overflow-hidden transition-[width] duration-200 ease-out"
      style={{
        width: sidebarExpanded ? 220 : 0,
        background: "var(--sidebar-gradient, linear-gradient(180deg, oklch(0.12 0.008 270), oklch(0.10 0.006 270)))",
      }}
    >
      {sidebarExpanded && (
        <div className="flex flex-col h-full min-w-[220px]">
          {/* Section title */}
          <div className="px-3 pt-3 pb-2">
            <h2
              className="text-[11px] uppercase font-semibold"
              style={{ color: "var(--text-tertiary)", letterSpacing: "-0.04em" }}
            >
              {SECTION_TITLES[activeSection]}
            </h2>
          </div>

          {/* Scrollable content */}
          <div className="flex-1 overflow-y-auto pb-2">
            <SectionContent />
          </div>
        </div>
      )}
    </div>
  );
}
