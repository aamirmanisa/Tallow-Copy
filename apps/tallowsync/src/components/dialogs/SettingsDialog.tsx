import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { useSettingsStore } from "@/lib/settings-store";
import { Shield, Zap, Palette, Info } from "lucide-react";

interface SettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

// Preset accent hues
const HUE_PRESETS = [
  { label: "Cyan", hue: 192 },
  { label: "Purple", hue: 280 },
  { label: "Green", hue: 145 },
  { label: "Orange", hue: 45 },
  { label: "Pink", hue: 340 },
  { label: "Blue", hue: 230 },
] as const;

export function SettingsDialog({ open, onOpenChange }: SettingsDialogProps) {
  const settings = useSettingsStore();

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-[540px]">
        <DialogHeader>
          <DialogTitle>Settings</DialogTitle>
          <DialogDescription>
            Configure TallowSync preferences
          </DialogDescription>
        </DialogHeader>

        <Tabs defaultValue="general" className="w-full">
          <TabsList className="grid w-full grid-cols-4">
            <TabsTrigger value="general" className="gap-1.5 text-xs">
              <Shield className="h-3.5 w-3.5" />
              General
            </TabsTrigger>
            <TabsTrigger value="transfer" className="gap-1.5 text-xs">
              <Zap className="h-3.5 w-3.5" />
              Transfer
            </TabsTrigger>
            <TabsTrigger value="appearance" className="gap-1.5 text-xs">
              <Palette className="h-3.5 w-3.5" />
              Appearance
            </TabsTrigger>
            <TabsTrigger value="about" className="gap-1.5 text-xs">
              <Info className="h-3.5 w-3.5" />
              About
            </TabsTrigger>
          </TabsList>

          {/* General Tab */}
          <TabsContent value="general" className="space-y-4 mt-4">
            <div className="space-y-2">
              <Label htmlFor="left-path">Default left panel path</Label>
              <Input
                id="left-path"
                value={settings.defaultLeftPath}
                onChange={(e) => settings.setDefaultLeftPath(e.target.value)}
                placeholder="C:\"
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="right-path">Default right panel path</Label>
              <Input
                id="right-path"
                value={settings.defaultRightPath}
                onChange={(e) => settings.setDefaultRightPath(e.target.value)}
                placeholder="C:\"
              />
            </div>
            <div className="flex items-center justify-between">
              <Label htmlFor="show-hidden">Show hidden files</Label>
              <Switch
                id="show-hidden"
                checked={settings.showHiddenFiles}
                onCheckedChange={settings.setShowHiddenFiles}
              />
            </div>
            <div className="flex items-center justify-between">
              <Label htmlFor="confirm-delete">Confirm before delete</Label>
              <Switch
                id="confirm-delete"
                checked={settings.confirmBeforeDelete}
                onCheckedChange={settings.setConfirmBeforeDelete}
              />
            </div>
          </TabsContent>

          {/* Transfer Tab */}
          <TabsContent value="transfer" className="space-y-4 mt-4">
            <div className="space-y-2">
              <Label htmlFor="parallel-jobs">
                Default parallel jobs (1-32)
              </Label>
              <Input
                id="parallel-jobs"
                type="number"
                min={1}
                max={32}
                value={settings.defaultParallelJobs}
                onChange={(e) =>
                  settings.setDefaultParallelJobs(parseInt(e.target.value) || 8)
                }
              />
            </div>
            <div className="flex items-center justify-between">
              <div>
                <Label htmlFor="verify-copy">Verify after copy</Label>
                <p className="text-xs mt-0.5" style={{ color: "var(--text-tertiary)" }}>
                  BLAKE3 hash verification after each file copy
                </p>
              </div>
              <Switch
                id="verify-copy"
                checked={settings.verifyAfterCopy}
                onCheckedChange={settings.setVerifyAfterCopy}
              />
            </div>
            <div className="space-y-2">
              <Label>Default encryption algorithm</Label>
              <div
                className="text-sm rounded-md px-3 py-2"
                style={{ background: "var(--surface-card)", color: "var(--text-secondary)" }}
              >
                AES-256-GCM (hardware-accelerated)
              </div>
            </div>
          </TabsContent>

          {/* Appearance Tab */}
          <TabsContent value="appearance" className="space-y-4 mt-4">
            {/* Accent Color */}
            <div className="space-y-3">
              <Label>Accent color</Label>
              <div className="flex items-center gap-3">
                {/* Live preview circle */}
                <div
                  className="w-8 h-8 rounded-full shrink-0 border"
                  style={{
                    background: `oklch(0.72 0.19 ${settings.accentHue})`,
                    borderColor: "oklch(1 0 0 / 0.1)",
                  }}
                />
                {/* Hue slider */}
                <input
                  type="range"
                  min={0}
                  max={360}
                  value={settings.accentHue}
                  onChange={(e) => settings.setAccentHue(parseInt(e.target.value))}
                  className="flex-1 h-2 rounded-full appearance-none cursor-pointer"
                  style={{
                    background: `linear-gradient(to right,
                      oklch(0.72 0.19 0),
                      oklch(0.72 0.19 60),
                      oklch(0.72 0.19 120),
                      oklch(0.72 0.19 180),
                      oklch(0.72 0.19 240),
                      oklch(0.72 0.19 300),
                      oklch(0.72 0.19 360)
                    )`,
                  }}
                />
                <span
                  className="text-xs tabular-nums w-8 text-right"
                  style={{ color: "var(--text-tertiary)" }}
                >
                  {settings.accentHue}
                </span>
              </div>

              {/* Preset hue buttons */}
              <div className="flex gap-2">
                {HUE_PRESETS.map((preset) => (
                  <button
                    key={preset.label}
                    onClick={() => settings.setAccentHue(preset.hue)}
                    className="flex flex-col items-center gap-1 group"
                    title={preset.label}
                  >
                    <div
                      className="w-6 h-6 rounded-full transition-transform group-hover:scale-110"
                      style={{
                        background: `oklch(0.72 0.19 ${preset.hue})`,
                        boxShadow:
                          settings.accentHue === preset.hue
                            ? `0 0 0 2px var(--surface-base), 0 0 0 4px oklch(0.72 0.19 ${preset.hue})`
                            : "none",
                      }}
                    />
                    <span
                      className="text-[9px]"
                      style={{ color: "var(--text-tertiary)" }}
                    >
                      {preset.label}
                    </span>
                  </button>
                ))}
              </div>
            </div>

            {/* Sound effects toggle */}
            <div className="flex items-center justify-between">
              <div>
                <Label htmlFor="sound-enabled">Sound effects</Label>
                <p className="text-xs mt-0.5" style={{ color: "var(--text-tertiary)" }}>
                  Chime on transfer complete, tick on copy, tone on error
                </p>
              </div>
              <Switch
                id="sound-enabled"
                checked={settings.soundEnabled}
                onCheckedChange={settings.setSoundEnabled}
              />
            </div>

            {/* Vim mode toggle */}
            <div className="flex items-center justify-between">
              <div>
                <Label htmlFor="vim-mode">Vim mode</Label>
                <p className="text-xs mt-0.5" style={{ color: "var(--text-tertiary)" }}>
                  Navigate with j/k/h/l, gg/G, and / to search
                </p>
              </div>
              <Switch
                id="vim-mode"
                checked={settings.vimMode}
                onCheckedChange={settings.setVimMode}
              />
            </div>

            {/* Sidebar collapsed default */}
            <div className="flex items-center justify-between">
              <Label htmlFor="sidebar-collapsed">
                Sidebar collapsed by default
              </Label>
              <Switch
                id="sidebar-collapsed"
                checked={settings.sidebarDefaultCollapsed}
                onCheckedChange={settings.setSidebarDefaultCollapsed}
              />
            </div>
          </TabsContent>

          {/* About Tab */}
          <TabsContent value="about" className="space-y-4 mt-4">
            <div className="space-y-3">
              <div>
                <Label style={{ color: "var(--text-tertiary)" }}>Application</Label>
                <p className="text-sm mt-1" style={{ color: "var(--text-primary)" }}>
                  TallowSync v0.1.0
                </p>
              </div>
              <div>
                <Label style={{ color: "var(--text-tertiary)" }}>Engine</Label>
                <p className="text-sm mt-1" style={{ color: "var(--text-primary)" }}>
                  Powered by Tallow v0.4
                </p>
              </div>
              <div>
                <Label style={{ color: "var(--text-tertiary)" }}>Features</Label>
                <ul className="text-sm mt-1 space-y-1" style={{ color: "var(--text-secondary)" }}>
                  <li>AES-256-GCM + Argon2id encryption</li>
                  <li>BLAKE3 file verification</li>
                  <li>Parallel delta-sync with rayon</li>
                  <li>QUIC peer-to-peer transfer</li>
                </ul>
              </div>
              <div
                className="pt-2 border-t"
                style={{ borderColor: "var(--border)" }}
              >
                <button
                  className="text-sm transition-colors"
                  style={{ color: "var(--accent-400)" }}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.color = "var(--accent-300)")
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.color = "var(--accent-400)")
                  }
                  onClick={() => {
                    window.open("https://tallow-lang.org", "_blank");
                  }}
                >
                  tallow-lang.org
                </button>
              </div>
            </div>
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
