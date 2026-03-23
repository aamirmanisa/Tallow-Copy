import type { ReactNode } from "react";
import {
  Copy,
  RefreshCw,
  Send,
  Share2,
  Lock,
  Package,
  Hash,
  CheckCircle,
  Eye,
} from "lucide-react";

import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuGroup,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";

// ---------------------------------------------------------------------------
// Props
// ---------------------------------------------------------------------------

export interface FileContextMenuProps {
  children: ReactNode;
  selectedFiles: string[];
  onCopy?: () => void;
  onSync?: () => void;
  onSend?: () => void;
  onShare?: () => void;
  onEncrypt?: () => void;
  onPack?: () => void;
  onHash?: () => void;
  onValidate?: () => void;
  onWatch?: () => void;
}

// ---------------------------------------------------------------------------
// FileContextMenu
// ---------------------------------------------------------------------------

export function FileContextMenu({
  children,
  selectedFiles,
  onCopy,
  onSync,
  onSend,
  onShare,
  onEncrypt,
  onPack,
  onHash,
  onValidate,
  onWatch,
}: FileContextMenuProps) {
  const disabled = selectedFiles.length === 0;

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-56 backdrop-blur-xl bg-[var(--surface-card)]/95 border border-white/[0.06] shadow-[var(--shadow-layered)] rounded-[var(--squircle)]">
        {/* ---- Transfer group (4) ---- */}
        <ContextMenuLabel className="text-xs text-[var(--text-tertiary)] font-medium">
          Transfer
        </ContextMenuLabel>
        <ContextMenuGroup>
          <ContextMenuItem
            disabled={disabled}
            onClick={onCopy}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Copy className="size-4 text-[var(--text-tertiary)]" />
            <span>Copy</span>
            <ContextMenuShortcut>Ctrl+C</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem
            disabled={disabled}
            onClick={onSync}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <RefreshCw className="size-4 text-[var(--text-tertiary)]" />
            <span>Sync</span>
            <ContextMenuShortcut>Ctrl+S</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem
            disabled={disabled}
            onClick={onSend}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Send className="size-4 text-[var(--text-tertiary)]" />
            <span>Send to Peer</span>
            <ContextMenuShortcut>Ctrl+Shift+S</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem
            disabled={disabled}
            onClick={onShare}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Share2 className="size-4 text-[var(--text-tertiary)]" />
            <span>Share Link</span>
          </ContextMenuItem>
        </ContextMenuGroup>

        <ContextMenuSeparator />

        {/* ---- Protect group (2) ---- */}
        <ContextMenuLabel className="text-xs text-[var(--text-tertiary)] font-medium">
          Protect
        </ContextMenuLabel>
        <ContextMenuGroup>
          <ContextMenuItem
            disabled={disabled}
            onClick={onEncrypt}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Lock className="size-4 text-[var(--text-tertiary)]" />
            <span>Encrypt</span>
            <ContextMenuShortcut>Ctrl+E</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem
            disabled={disabled}
            onClick={onPack}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Package className="size-4 text-[var(--text-tertiary)]" />
            <span>Pack Archive</span>
          </ContextMenuItem>
        </ContextMenuGroup>

        <ContextMenuSeparator />

        {/* ---- Verify group (3) ---- */}
        <ContextMenuLabel className="text-xs text-[var(--text-tertiary)] font-medium">
          Verify
        </ContextMenuLabel>
        <ContextMenuGroup>
          <ContextMenuItem
            disabled={disabled}
            onClick={onHash}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Hash className="size-4 text-[var(--text-tertiary)]" />
            <span>Hash / Verify</span>
            <ContextMenuShortcut>Ctrl+H</ContextMenuShortcut>
          </ContextMenuItem>
          <ContextMenuItem
            disabled={disabled}
            onClick={onValidate}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <CheckCircle className="size-4 text-[var(--text-tertiary)]" />
            <span>Validate File</span>
          </ContextMenuItem>
          <ContextMenuItem
            disabled={disabled}
            onClick={onWatch}
            className="gap-2 focus:bg-[var(--accent-surface)] focus:text-[var(--accent-text)]"
          >
            <Eye className="size-4 text-[var(--text-tertiary)]" />
            <span>Watch for Changes</span>
          </ContextMenuItem>
        </ContextMenuGroup>
      </ContextMenuContent>
    </ContextMenu>
  );
}
