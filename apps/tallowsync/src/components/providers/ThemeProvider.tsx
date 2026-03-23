import { useEffect } from "react";
import { useSettingsStore } from "@/lib/settings-store";
import { applyAccentHue } from "@/lib/theme";

/**
 * ThemeProvider -- reads accentHue from the settings store and applies
 * the OKLCH accent palette to the document CSS custom properties.
 *
 * Renders children directly (no wrapper div) to avoid layout interference.
 */
export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const accentHue = useSettingsStore((s) => s.accentHue);

  useEffect(() => {
    applyAccentHue(accentHue);
  }, [accentHue]);

  return <>{children}</>;
}
