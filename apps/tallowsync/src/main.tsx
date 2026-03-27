import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles/globals.css";

// Force-clear stale persisted state on version mismatch.
// The store version is checked by zustand's migrate(), but we also
// nuke the raw localStorage key to guarantee a clean slate.
const CURRENT_STORE_VERSION = 2;
try {
  const raw = localStorage.getItem("tallowsync-store");
  if (raw) {
    const parsed = JSON.parse(raw);
    if (!parsed.version || parsed.version !== CURRENT_STORE_VERSION) {
      localStorage.removeItem("tallowsync-store");
      console.log("[Tallow] Cleared stale localStorage store");
    }
  }
} catch {
  localStorage.removeItem("tallowsync-store");
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
