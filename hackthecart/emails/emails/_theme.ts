// Shared design tokens for all HackTheCart emails. Mirrors the product grid mockup.
export const theme = {
  bg: "#0b1220",
  surface: "#111a2e",
  surfaceAlt: "#162038",
  border: "#1f2a44",
  text: "#e5e7eb",
  textMuted: "#94a3b8",
  accent: "#38bdf8",
  accentText: "#001018",
  success: "#34d399",
  danger: "#f87171",
  fontFamily:
    "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif",
} as const;

export const button = {
  backgroundColor: theme.accent,
  color: theme.accentText,
  padding: "12px 20px",
  borderRadius: "8px",
  textDecoration: "none",
  fontWeight: 600,
  display: "inline-block",
} as const;

export const main = {
  backgroundColor: theme.bg,
  color: theme.text,
  fontFamily: theme.fontFamily,
  margin: 0,
  padding: 0,
} as const;

export const container = {
  backgroundColor: theme.surface,
  margin: "40px auto",
  padding: "32px",
  maxWidth: "560px",
  borderRadius: "12px",
  border: `1px solid ${theme.border}`,
} as const;

export const heading = {
  color: theme.text,
  fontSize: "24px",
  fontWeight: 700,
  margin: "0 0 16px",
} as const;

export const paragraph = {
  color: theme.textMuted,
  fontSize: "15px",
  lineHeight: "24px",
  margin: "0 0 16px",
} as const;

export const footer = {
  color: theme.textMuted,
  fontSize: "12px",
  textAlign: "center" as const,
  marginTop: "24px",
};
