import { useCallback, useState } from "react";
import { useHotkeys } from "react-hotkeys-hook";
import * as Icons from "lucide-react";
import type { LucideIcon } from "lucide-react";

import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandShortcut,
} from "@/components/ui/command";
import { COMMAND_GROUPS } from "@/lib/types";
import type { CommandItem as CmdItem } from "@/lib/types";

// ---------------------------------------------------------------------------
// Icon resolver: maps icon string from CommandItem to Lucide component
// ---------------------------------------------------------------------------

const iconMap: Record<string, LucideIcon> = {
  Copy: Icons.Copy,
  RefreshCw: Icons.RefreshCw,
  Send: Icons.Send,
  MessageSquare: Icons.MessageSquare,
  Share2: Icons.Share2,
  Lock: Icons.Lock,
  Package: Icons.Package,
  Hash: Icons.Hash,
  CheckCircle: Icons.CheckCircle,
  Eye: Icons.Eye,
  Settings: Icons.Settings,
  Gauge: Icons.Gauge,
  Radio: Icons.Radio,
  Terminal: Icons.Terminal,
  FileCode: Icons.FileCode,
  Scale: Icons.Scale,
  HardDrive: Icons.HardDrive,
  Globe: Icons.Globe,
};

function getIcon(name?: string): LucideIcon {
  if (!name) return Icons.Command;
  return iconMap[name] ?? Icons.Command;
}

// ---------------------------------------------------------------------------
// Command dispatch
// ---------------------------------------------------------------------------

export interface CommandPaletteCallbacks {
  onCopy?: () => void;
  onSync?: () => void;
  onSend?: () => void;
  onChat?: () => void;
  onEncrypt?: () => void;
  onPack?: () => void;
  onHash?: () => void;
  onValidate?: () => void;
  onWatch?: () => void;
  onShare?: () => void;
  onSettings?: () => void;
  onSpeedTest?: () => void;
  onNavigate?: (section: string) => void;
  /** Fallback for unimplemented commands -- shows a toast / notification */
  onPlaceholder?: (label: string) => void;
}

function dispatchCommand(
  cmd: CmdItem,
  callbacks: CommandPaletteCallbacks,
) {
  switch (cmd.action) {
    case "copy":
      callbacks.onCopy?.();
      break;
    case "sync":
      callbacks.onSync?.();
      break;
    case "send":
      callbacks.onSend?.();
      break;
    case "chat":
      callbacks.onChat?.() ?? callbacks.onPlaceholder?.("Chat");
      break;
    case "encrypt":
      callbacks.onEncrypt?.();
      break;
    case "pack":
      callbacks.onPack?.() ?? callbacks.onPlaceholder?.("Pack Archive");
      break;
    case "hash":
      callbacks.onHash?.();
      break;
    case "validate":
      callbacks.onValidate?.() ?? callbacks.onPlaceholder?.("Validate");
      break;
    case "watch":
      callbacks.onWatch?.() ?? callbacks.onPlaceholder?.("Watch");
      break;
    case "share":
      callbacks.onShare?.() ?? callbacks.onPlaceholder?.("Share Link");
      break;
    case "settings":
      callbacks.onSettings?.();
      break;
    case "speed-test":
      callbacks.onSpeedTest?.() ?? callbacks.onPlaceholder?.("Speed Test");
      break;
    default:
      if (cmd.action.startsWith("navigate:")) {
        const section = cmd.action.replace("navigate:", "");
        callbacks.onNavigate?.(section);
      } else {
        callbacks.onPlaceholder?.(cmd.label);
      }
  }
}

// ---------------------------------------------------------------------------
// CommandPalette component
// ---------------------------------------------------------------------------

export interface CommandPaletteProps extends CommandPaletteCallbacks {
  /** External control -- when true, palette is open */
  externalOpen?: boolean;
  /** Notify parent when open state changes */
  onOpenChange?: (open: boolean) => void;
}

export function CommandPalette({
  externalOpen,
  onOpenChange,
  ...callbacks
}: CommandPaletteProps) {
  const [internalOpen, setInternalOpen] = useState(false);

  const open = externalOpen ?? internalOpen;
  const setOpen = useCallback(
    (v: boolean) => {
      setInternalOpen(v);
      onOpenChange?.(v);
    },
    [onOpenChange],
  );

  // Ctrl+K to toggle
  useHotkeys(
    "ctrl+k",
    (e) => {
      e.preventDefault();
      setOpen(!open);
    },
    { enableOnFormTags: false },
    [open],
  );

  const handleSelect = useCallback(
    (value: string) => {
      // value is the command id (cmdk uses the value prop)
      const allCmds = COMMAND_GROUPS.flatMap((g) => g.items);
      const cmd = allCmds.find((c) => c.id === value);
      if (cmd) {
        dispatchCommand(cmd, callbacks);
      }
      setOpen(false);
    },
    [callbacks, setOpen],
  );

  return (
    <CommandDialog
      open={open}
      onOpenChange={setOpen}
      title="Command Palette"
      description="Search for a command to run..."
      showCloseButton={false}
      className="backdrop-blur-xl bg-[var(--surface-card)]/95 border border-white/[0.06] shadow-[var(--shadow-layered)] rounded-[var(--squircle)]"
    >
      <CommandInput placeholder="Type a command or search..." />
      <CommandList>
        <CommandEmpty className="text-[var(--text-tertiary)]">
          No commands found.
        </CommandEmpty>

        {COMMAND_GROUPS.map((group) => (
          <CommandGroup key={group.heading} heading={group.heading}>
            {group.items.map((cmd) => {
              const Icon = getIcon(cmd.icon);
              return (
                <CommandItem
                  key={cmd.id}
                  value={cmd.id}
                  onSelect={handleSelect}
                  className="gap-3 data-[selected=true]:bg-[var(--accent-surface)] data-[selected=true]:text-[var(--accent-text)]"
                >
                  <Icon className="size-4 text-[var(--text-tertiary)]" />
                  <span>{cmd.label}</span>
                  {cmd.shortcut && (
                    <CommandShortcut className="text-[var(--text-tertiary)]">
                      {cmd.shortcut}
                    </CommandShortcut>
                  )}
                </CommandItem>
              );
            })}
          </CommandGroup>
        ))}
      </CommandList>
    </CommandDialog>
  );
}
