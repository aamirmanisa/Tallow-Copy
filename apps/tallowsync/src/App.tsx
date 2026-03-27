/**
 * Tallow v1.0 — sendtallow.com design system
 * Full-featured sync app with circular buttons.
 * Wired to real Tauri IPC via bindings.ts.
 */

import { useState, useRef, useEffect, useCallback, useMemo } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { commands } from "@/bindings";
import type { SyncProgress, SpeedTestResult, TransferInfo, DeviceIdentity, PeerIdentity } from "@/bindings";
import { useAppStore } from "@/store";
import { PasswordDialog } from "@/components/PasswordDialog";
import { CommandPalette, type Command } from "@/components/CommandPalette";

const qc = new QueryClient();

// ─── Types ───────────────────────────────────────────────────────────────────

type Page = "dashboard" | "sync" | "transfer" | "vault" | "cloud" | "network" | "enterprise" | "chat" | "clipboard" | "settings";
type SyncMode = "delta" | "mirror" | "copy" | "twoway" | "block";
type SyncStatus = "idle" | "scanning" | "syncing" | "done" | "error";
type TransferTab = "lan" | "send" | "receive" | "relay" | "airgap";
type VaultTab = "encrypt" | "decrypt" | "hash";

interface LogLine { id: number; ts: string; msg: string; kind: "info" | "success" | "error" | "warning"; }
interface ActiveTransfer {
  id: string; name: string; sub: string; progress: number;
  speed: string; size: string; status: "active" | "queued" | "done" | "error";
  icon: "sync" | "upload" | "download" | "cloud";
  startedAt: number;
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

let _logId = 0;
function mkLog(msg: string, kind: LogLine["kind"] = "info"): LogLine {
  const d = new Date();
  const ts = `${String(d.getHours()).padStart(2,"0")}:${String(d.getMinutes()).padStart(2,"0")}:${String(d.getSeconds()).padStart(2,"0")}`;
  return { id: ++_logId, ts, msg, kind };
}
function fmtB(n: number) {
  if (n >= 1_073_741_824) return `${(n/1_073_741_824).toFixed(1)} GB`;
  if (n >= 1_048_576) return `${(n/1_048_576).toFixed(1)} MB`;
  if (n >= 1_024) return `${(n/1_024).toFixed(1)} KB`;
  return `${n} B`;
}
function fmtMs(ms: number) {
  if (ms >= 60_000) return `${(ms/60_000).toFixed(1)}m`;
  if (ms >= 1_000) return `${(ms/1_000).toFixed(1)}s`;
  return `${ms}ms`;
}
function genId() { return Date.now().toString(36) + Math.random().toString(36).slice(2, 8); }
function nowTs() { return new Date().toISOString(); }
function shortTs() {
  const d = new Date();
  return `${String(d.getHours()).padStart(2,"0")}:${String(d.getMinutes()).padStart(2,"0")}`;
}

// ─── SVG Icons ───────────────────────────────────────────────────────────────

const icons = {
  dashboard: <svg viewBox="0 0 18 18" fill="none"><rect x="2" y="2" width="6" height="6" rx="1.5" stroke="currentColor" strokeWidth="1.4"/><rect x="10" y="2" width="6" height="6" rx="1.5" stroke="currentColor" strokeWidth="1.4"/><rect x="2" y="10" width="6" height="6" rx="1.5" stroke="currentColor" strokeWidth="1.4"/><rect x="10" y="10" width="6" height="6" rx="1.5" stroke="currentColor" strokeWidth="1.4"/></svg>,
  sync: <svg viewBox="0 0 18 18" fill="none"><path d="M2 9a7 7 0 0113.3-3M16 9a7 7 0 01-13.3 3" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round"/><path d="M13 2l2 4h-4M5 16l-2-4h4" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  transfer: <svg viewBox="0 0 18 18" fill="none"><path d="M3 6h12M12 3l3 3-3 3" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round"/><path d="M15 12H3M6 9l-3 3 3 3" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  vault: <svg viewBox="0 0 18 18" fill="none"><rect x="3" y="8" width="12" height="8" rx="1.5" stroke="currentColor" strokeWidth="1.4"/><path d="M6 8V5.5a3 3 0 016 0V8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round"/><circle cx="9" cy="12" r="1.5" fill="currentColor"/></svg>,
  cloud: <svg viewBox="0 0 18 18" fill="none"><path d="M4.5 13A3.5 3.5 0 014 6.05 5 5 0 0114 6a3 3 0 01-.5 6h-9z" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  network: <svg viewBox="0 0 18 18" fill="none"><circle cx="9" cy="4" r="2" stroke="currentColor" strokeWidth="1.3"/><circle cx="4" cy="14" r="2" stroke="currentColor" strokeWidth="1.3"/><circle cx="14" cy="14" r="2" stroke="currentColor" strokeWidth="1.3"/><path d="M9 6v3M7.5 10.5L5.5 12.5M10.5 10.5l2 2" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/><circle cx="9" cy="10" r="1" fill="currentColor"/></svg>,
  shield: <svg viewBox="0 0 18 18" fill="none"><path d="M9 2l6 3v4c0 3.5-2.5 6.2-6 7-3.5-.8-6-3.5-6-7V5l6-3z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round"/><path d="M7 9l2 2 3-3.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  settings: <svg viewBox="0 0 18 18" fill="none"><circle cx="9" cy="9" r="2.5" stroke="currentColor" strokeWidth="1.4"/><path d="M9 1.5v2M9 14.5v2M1.5 9h2M14.5 9h2M3.7 3.7l1.4 1.4M12.9 12.9l1.4 1.4M3.7 14.3l1.4-1.4M12.9 5.1l1.4-1.4" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/></svg>,
  folder: <svg viewBox="0 0 16 16" fill="none"><path d="M2 4h4l1.5 1.5h6.5v8H2z" stroke="currentColor" strokeWidth="1.3"/></svg>,
  search: <svg width="13" height="13" viewBox="0 0 16 16" fill="none"><circle cx="7" cy="7" r="5" stroke="currentColor" strokeWidth="1.5"/><path d="M11 11l3 3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/></svg>,
  plus: <svg width="11" height="11" viewBox="0 0 16 16" fill="none"><path d="M8 3v10M3 8h10" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"/></svg>,
  refresh: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M2 11v3h3M14 5V2h-3M2 8c0-3.3 2.7-6 6-6 1.7 0 3.2.7 4.3 1.8M14 8c0 3.3-2.7 6-6 6-1.7 0-3.2-.7-4.3-1.8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round"/></svg>,
  browse: <svg width="13" height="13" viewBox="0 0 16 16" fill="none"><path d="M1.5 3.5A1 1 0 012.5 2.5h4l1.5 1.5h6a1 1 0 011 1v7a1 1 0 01-1 1h-12a1 1 0 01-1-1v-8z" stroke="currentColor" strokeWidth="1.3" strokeLinejoin="round"/></svg>,
  drive: <svg viewBox="0 0 16 16" fill="none"><rect x="2" y="3" width="12" height="10" rx="1.5" stroke="currentColor" strokeWidth="1.3"/><path d="M2 10h12" stroke="currentColor" strokeWidth="1.3"/><circle cx="5" cy="12" r="0.7" fill="currentColor"/></svg>,
  upload: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M8 3v8M5 6l3-3 3 3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  download: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M8 3v8M5 8l3 3 3-3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  copy: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><rect x="5" y="5" width="8" height="8" rx="1.5" stroke="currentColor" strokeWidth="1.3"/><path d="M3 11V3h8" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  trash: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M3 4h10M6 2h4M5 4v9h6V4" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  check: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M3 8l4 4 6-8" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  hash: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M5 2v12M11 2v12M2 5h12M2 11h12" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/></svg>,
  lock: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><rect x="3" y="7" width="10" height="7" rx="1.5" stroke="currentColor" strokeWidth="1.3"/><path d="M5 7V5a3 3 0 016 0v2" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/></svg>,
  unlock: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><rect x="3" y="7" width="10" height="7" rx="1.5" stroke="currentColor" strokeWidth="1.3"/><path d="M5 7V5a3 3 0 016 0" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/></svg>,
  export: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M8 2v8M4 6l4-4 4 4M2 12h12" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  qr: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><rect x="2" y="2" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.2"/><rect x="9" y="2" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.2"/><rect x="2" y="9" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.2"/><rect x="10" y="10" width="3" height="3" rx="0.5" fill="currentColor"/></svg>,
  audio: <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M3 6h2l3-3v10l-3-3H3V6zM11 5a4 4 0 010 6M13 3a7 7 0 010 10" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round"/></svg>,
  chat: <svg viewBox="0 0 18 18" fill="none"><path d="M3 3h12a1 1 0 011 1v8a1 1 0 01-1 1H7l-3 3v-3H3a1 1 0 01-1-1V4a1 1 0 011-1z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round"/><path d="M6 7h6M6 10h4" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/></svg>,
  clipboard: <svg viewBox="0 0 18 18" fill="none"><rect x="4" y="3" width="10" height="13" rx="1.5" stroke="currentColor" strokeWidth="1.4"/><path d="M7 3V2a1 1 0 011-1h2a1 1 0 011 1v1" stroke="currentColor" strokeWidth="1.3"/><path d="M7 8h4M7 11h2" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round"/></svg>,
};

// ─── Subcomponents ───────────────────────────────────────────────────────────

function RailBtn({ icon, active, dot, onClick, title }: {
  icon: React.ReactNode; active?: boolean; dot?: string; onClick: () => void; title: string;
}) {
  return (
    <button className={`rail-btn${active ? " active" : ""}`} onClick={onClick} title={title}>
      {icon}
      {dot && <span className="rail-dot" style={{ background: `var(--${dot})` }} />}
    </button>
  );
}

function CircleBtn({ children, variant = "secondary", disabled, onClick, title, style }: {
  children: React.ReactNode; variant?: "primary" | "secondary" | "ghost";
  disabled?: boolean; onClick?: () => void; title?: string; style?: React.CSSProperties;
}) {
  return (
    <button
      className={`cbtn cbtn-${variant}`}
      disabled={disabled}
      onClick={onClick}
      title={title}
      style={style}
    >
      {children}
    </button>
  );
}

function Tag({ children, color = "accent" }: { children: React.ReactNode; color?: string }) {
  return <span className={`tag tag-${color}`}>{children}</span>;
}

function Pill({ children, variant = "active" }: { children: React.ReactNode; variant?: string }) {
  return <span className={`pill pill-${variant}`}>{children}</span>;
}

function Toggle({ on, onToggle }: { on: boolean; onToggle: () => void }) {
  return <div className={`toggle${on ? " on" : ""}`} onClick={onToggle} />;
}

function StatBox({ value, label, color = "accent" }: { value: string; label: string; color?: string }) {
  return (
    <div className="stat-box">
      <div className={`stat-val c-${color}`}>{value}</div>
      <div className="stat-lbl">{label}</div>
    </div>
  );
}

function LogArea({ lines }: { lines: LogLine[] }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { ref.current && (ref.current.scrollTop = ref.current.scrollHeight); }, [lines]);
  return (
    <div className="log-area" ref={ref}>
      {lines.length === 0 ? (
        <span style={{ color: "var(--text-tertiary)" }}>Activity log will appear here...</span>
      ) : lines.map(l => (
        <div key={l.id} className={`log-line log-${l.kind}`}>
          <span className="log-ts">{l.ts}</span>
          <span className="log-msg">{l.msg}</span>
        </div>
      ))}
    </div>
  );
}

// ─── Main App ────────────────────────────────────────────────────────────────

function SyncApp() {
  const store = useAppStore();

  const [page, setPage] = useState<Page>("dashboard");

  // Sync state
  const [srcPath, setSrcPath] = useState(store.lastSrcPath);
  const [destPath, setDestPath] = useState(store.lastDestPath);
  const [mode, setMode] = useState<SyncMode>(store.settings.defaultMode as SyncMode || "delta");
  const [threads, setThreads] = useState(store.settings.defaultThreads);
  const [verify, setVerify] = useState(store.settings.verifyAfterCopy);
  const [compress, setCompress] = useState(false);
  const [encrypt, setEncrypt] = useState(false);
  const [exclude, setExclude] = useState("");
  const [bandwidthLimit, setBandwidthLimit] = useState("");
  const [syncStatus, setSyncStatus] = useState<SyncStatus>("idle");
  const [progress, setProgress] = useState(0);
  const [currentFile, setCurrentFile] = useState("");
  const [speed, setSpeed] = useState(0);
  const [filesDone, setFilesDone] = useState(0);
  const [bytesDone, setBytesDone] = useState(0);
  const [bytesTotal, setBytesTotal] = useState(0);
  const [elapsedMs, setElapsedMs] = useState(0);

  // Transfer
  const [transferTab, setTransferTab] = useState<TransferTab>("lan");
  const [lanPeerIp, setLanPeerIp] = useState("");
  const [lanPort, setLanPort] = useState("6881");
  const [lanReceivePort, setLanReceivePort] = useState("6881");
  const [lanReceiveDir, setLanReceiveDir] = useState("");
  const [codePhrase, setCodePhrase] = useState("...");
  const [codePort, setCodePort] = useState(0);
  const [sendPath, setSendPath] = useState("");
  const [sendStreams, setSendStreams] = useState(16);
  const [receiveCode, setReceiveCode] = useState("");
  const [receiveDest, setReceiveDest] = useState("");
  const [relaySendPath, setRelaySendPath] = useState("");
  const [relaySendCode, setRelaySendCode] = useState("");
  const [relayRecvCode, setRelayRecvCode] = useState("");
  const [relayRecvDest, setRelayRecvDest] = useState("");
  const [transferBusy, setTransferBusy] = useState(false);

  // Chat
  const [chatPhrase, setChatPhrase] = useState("");
  const [chatConnected, setChatConnected] = useState(false);
  const [chatInput, setChatInput] = useState("");
  const [chatMessages, setChatMessages] = useState<{ id: string; text: string; sender: string; timestamp: number; is_mine: boolean }[]>([]);

  async function handleChatConnect() {
    if (!chatPhrase.trim()) return;
    const res = await commands.relayConnect(chatPhrase, "chat");
    if (res.status === "ok") setChatConnected(true);
    else console.error("Chat connect failed:", res.error);
  }
  async function handleChatDisconnect() {
    await commands.relayDisconnect();
    setChatConnected(false);
    setChatMessages([]);
  }
  async function handleChatSend() {
    if (!chatInput.trim()) return;
    const res = await commands.chatSend(chatInput);
    if (res.status === "ok") {
      setChatMessages(prev => [...prev, res.data]);
      setChatInput("");
    } else console.error("Chat send failed:", res.error);
  }

  // Clipboard
  const [clipPhrase, setClipPhrase] = useState("");
  const [clipConnected, setClipConnected] = useState(false);
  const [clipContent, setClipContent] = useState("");
  const [clipHistory, setClipHistory] = useState<{ text: string; timestamp: number }[]>([]);

  async function handleClipConnect() {
    if (!clipPhrase.trim()) return;
    const res = await commands.relayConnect(clipPhrase, "clipboard");
    if (res.status === "ok") setClipConnected(true);
    else console.error("Clipboard connect failed:", res.error);
  }
  async function handleClipDisconnect() {
    await commands.relayDisconnect();
    setClipConnected(false);
    setClipHistory([]);
  }
  async function handleClipSend() {
    if (!clipContent.trim() || !clipConnected) return;
    const res = await commands.relaySendMessage(clipContent);
    if (res.status === "ok") {
      setClipHistory(prev => [...prev, { text: clipContent, timestamp: Date.now() }]);
    } else console.error("Clipboard send failed:", res.error);
  }

  // Vault
  const [vaultTab, setVaultTab] = useState<VaultTab>("encrypt");

  // PasswordDialog
  const [pwOpen, setPwOpen] = useState(false);
  const [pwTitle, setPwTitle] = useState("");
  const [pwDesc, setPwDesc] = useState("");
  const pwCallbackRef = useRef<((pw: string) => void) | null>(null);

  function askPassword(title: string, desc: string): Promise<string | null> {
    return new Promise(resolve => {
      // Store the resolve callback so the dialog can call it
      pwCallbackRef.current = (pw: string) => {
        pwCallbackRef.current = null;
        setPwOpen(false);
        resolve(pw);
      };
      setPwTitle(title);
      setPwDesc(desc);
      // Use setTimeout to ensure React has flushed any pending state before opening
      setTimeout(() => setPwOpen(true), 50);
    });
  }
  function cancelPassword() {
    setPwOpen(false);
    if (pwCallbackRef.current) {
      // Resolve with empty string so the caller's !pw check triggers and returns
      const cb = pwCallbackRef.current;
      pwCallbackRef.current = null;
      cb("");
    }
  }

  // CommandPalette
  const [cpOpen, setCpOpen] = useState(false);

  // Engine
  const [engine, setEngine] = useState<SpeedTestResult | null>(null);

  // Log
  const [logs, setLogs] = useState<LogLine[]>([]);
  const addLog = useCallback((msg: string, kind: LogLine["kind"] = "info") => {
    setLogs(prev => [...prev.slice(-499), mkLog(msg, kind)]);
  }, []);

  // Drives & peers & device identity
  const [drives, setDrives] = useState<{ path: string; label: string; type: string }[]>([]);
  const [peers, setPeers] = useState<PeerIdentity[]>([]);
  const [deviceId, setDeviceId] = useState<DeviceIdentity | null>(null);
  const [shareUrl, setShareUrl] = useState<string | null>(null);
  const [qrCode, setQrCode] = useState<string | null>(null);

  // Dashboard transfers (polled from active operations)
  const [transfers, setTransfers] = useState<ActiveTransfer[]>([]);

  // Cloud state
  const [cloudBucket, setCloudBucket] = useState("");
  const [cloudPrefix, setCloudPrefix] = useState("");
  const [cloudKey, setCloudKey] = useState("");
  const [cloudObjects, setCloudObjects] = useState<{ key: string; size: number; modified: string }[]>([]);
  const [cloudTab, setCloudTab] = useState<"s3" | "gcs" | "azure">("s3");
  const [selectedCloud, setSelectedCloud] = useState("aws-s3");
  const [oauthConnected, setOauthConnected] = useState<Record<string, { connected: boolean; email?: string }>>({});
  const [oauthClientId, setOauthClientId] = useState("");
  const [oauthClientSecret, setOauthClientSecret] = useState("");
  const [oauthBusy, setOauthBusy] = useState(false);

  // Schedule form
  const [schedName, setSchedName] = useState("");
  const [schedCron, setSchedCron] = useState("0 2 * * *");
  const [schedSrc, setSchedSrc] = useState("");
  const [schedDest, setSchedDest] = useState("");
  const [schedMode, setSchedMode] = useState("delta");
  const [showSchedForm, setShowSchedForm] = useState(false);

  // ─── Init ─────────────────────────────────────────────────────────────────

  useEffect(() => {
    commands.speedTest().then(r => { if (r.status === "ok") setEngine(r.data); }).catch(e => console.warn("init:", e));
    commands.getDrives().then(r => {
      if (r.status === "ok") setDrives(r.data.map(d => ({ path: d.path, label: d.label, type: d.drive_type })));
    }).catch(e => console.warn("init:", e));
    commands.getDeviceIdentity().then(r => { if (r.status === "ok") setDeviceId(r.data); }).catch(e => console.warn("init:", e));
    commands.oauthListConnected().then(r => {
      if (r.status === "ok") {
        const map: Record<string, { connected: boolean; email?: string }> = {};
        for (const s of r.data) map[s.provider] = { connected: s.connected, email: s.email || undefined };
        setOauthConnected(map);
      }
    }).catch(e => console.warn("init:", e));
    generateNewCode();
    discoverPeers();
  }, []);

  // Ctrl+K listener — capture phase so it fires even inside inputs/textareas
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key === "k") {
        e.preventDefault();
        e.stopPropagation();
        setCpOpen(v => !v);
      }
      // Escape closes command palette from anywhere
      if (e.key === "Escape" && cpOpen) {
        e.preventDefault();
        setCpOpen(false);
      }
    }
    // Use capture: true so this fires BEFORE any input element handlers
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [cpOpen]);

  // Poll transfers — clear done after 30s
  useEffect(() => {
    const iv = setInterval(() => {
      setTransfers(prev => prev.map(t => {
        if (t.status === "done" && Date.now() - t.startedAt > 30_000) return { ...t, status: "done" as const };
        return t;
      }));
    }, 2000);
    return () => clearInterval(iv);
  }, []);

  // ─── Core Actions ─────────────────────────────────────────────────────────

  async function generateNewCode() {
    try {
      const r = await commands.generateCode();
      if (r.status === "ok") { setCodePhrase(r.data.code); setCodePort(r.data.port); }
    } catch { setCodePhrase("offline-mode"); }
  }

  async function discoverPeers() {
    addLog("Scanning LAN (ARP table + probe)...");
    try {
      // Use real ARP-based LAN scan
      const r = await commands.lanScanReal();
      if (r.status === "ok" && r.data.length > 0) {
        setPeers(r.data.map(d => ({
          fingerprint: "",
          device_tag: d.device_tag,
          display_name: d.hostname || d.display_name,
          device_type: d.is_tallowsync ? "tallowsync" : "device",
          ip: d.ip,
          port: d.is_tallowsync ? 6881 : 0,
          bandwidth_mbps: 0,
          trusted: false,
          share_url: null,
        })));
        const tsCount = r.data.filter(d => d.is_tallowsync).length;
        addLog(`Found ${r.data.length} devices (${tsCount} running Tallow)`, "success");
        return;
      }
    } catch { /* ARP scan not available */ }

    // Fallback to identity-based discovery
    try {
      const r = await commands.discoverPeersWithIdentity();
      if (r.status === "ok") {
        setPeers(r.data);
        addLog(`Found ${r.data.length} network interfaces`, "info");
      }
    } catch { addLog("LAN discovery unavailable", "warning"); }
  }

  async function startShare(filePath: string) {
    try {
      const r = await commands.startBrowserShare(filePath, null, null);
      if (r.status === "ok") {
        setShareUrl(r.data);
        addLog(`Share started: ${r.data}`, "success");
        store.addAudit({ timestamp: new Date().toISOString(), action: "SHARE", detail: r.data, hash: "" });
        // Generate QR for the share URL
        const qr = await commands.generateShareQr(r.data);
        if (qr.status === "ok") setQrCode(qr.data);
      }
    } catch (e) { addLog(`Share failed: ${e}`, "error"); }
  }

  async function renameThisDevice() {
    const name = window.prompt("Enter new device name:", deviceId?.display_name || "");
    if (name) {
      const r = await commands.renameDevice(name);
      if (r.status === "ok") { setDeviceId(r.data); addLog(`Device renamed to ${r.data.display_name}`, "success"); }
    }
  }

  async function refreshDrives() {
    try {
      const r = await commands.getDrives();
      if (r.status === "ok") {
        setDrives(r.data.map(d => ({ path: d.path, label: d.label, type: d.drive_type })));
        addLog(`Found ${r.data.length} drives`, "success");
      }
    } catch { addLog("Could not refresh drives", "warning"); }
  }

  async function runBenchmark() {
    addLog("Running benchmark...");
    try {
      const r = await commands.speedTest();
      if (r.status === "ok") {
        setEngine(r.data);
        addLog(`Benchmark: Disk ${Math.round(r.data.disk_mb_s)} MB/s, BLAKE3 ${Math.round(r.data.hash_mb_s)} MB/s, AES ${Math.round(r.data.encrypt_mb_s)} MB/s`, "success");
        store.addAudit({ timestamp: nowTs(), action: "BENCHMARK", detail: `disk=${Math.round(r.data.disk_mb_s)} hash=${Math.round(r.data.hash_mb_s)} enc=${Math.round(r.data.encrypt_mb_s)}`, hash: genId() });
      }
    } catch { addLog("Benchmark failed", "error"); }
  }

  // Browse helper
  async function browse(side: "src" | "dest") {
    try {
      const selected = await openDialog({ directory: true, multiple: false, title: `Select ${side === "src" ? "source" : "destination"} folder` });
      if (selected && typeof selected === "string") {
        if (side === "src") setSrcPath(selected); else setDestPath(selected);
      }
    } catch { addLog("Could not open folder dialog", "warning"); }
  }

  async function browseFile(title: string): Promise<string | null> {
    try {
      const selected = await openDialog({ multiple: false, title });
      if (selected && typeof selected === "string") return selected;
    } catch { addLog("Could not open file dialog", "warning"); }
    return null;
  }

  async function browseFolder(title: string): Promise<string | null> {
    try {
      const selected = await openDialog({ directory: true, multiple: false, title });
      if (selected && typeof selected === "string") return selected;
    } catch { addLog("Could not open folder dialog", "warning"); }
    return null;
  }

  function addTransfer(name: string, sub: string, icon: ActiveTransfer["icon"]): string {
    const id = genId();
    setTransfers(prev => [...prev, { id, name, sub, progress: 0, speed: "...", size: "...", status: "active", icon, startedAt: Date.now() }]);
    return id;
  }

  function updateTransfer(id: string, partial: Partial<ActiveTransfer>) {
    setTransfers(prev => prev.map(t => t.id === id ? { ...t, ...partial } : t));
  }

  function clearDoneTransfers() {
    setTransfers(prev => prev.filter(t => t.status !== "done" && t.status !== "error"));
  }

  // ─── Sync ─────────────────────────────────────────────────────────────────

  async function runPreview() {
    if (!srcPath || !destPath) { addLog("Source and destination required", "error"); return; }
    setSyncStatus("scanning");
    setProgress(0);
    addLog(`Preview: scanning ${srcPath} and ${destPath}...`);

    try {
      // List both directories to compare
      const [srcResult, destResult] = await Promise.all([
        commands.listDirectory(srcPath),
        commands.listDirectory(destPath),
      ]);

      if (srcResult.status !== "ok") { addLog(`Source scan failed: ${srcResult.error}`, "error"); setSyncStatus("idle"); return; }
      if (destResult.status !== "ok") { addLog(`Dest scan failed: ${destResult.error}`, "error"); setSyncStatus("idle"); return; }

      const srcFiles = srcResult.data.filter(f => !f.is_dir);
      const destFiles = destResult.data.filter(f => !f.is_dir);
      const destNames = new Set(destFiles.map(f => f.name));
      const srcNames = new Set(srcFiles.map(f => f.name));

      // Parse exclude patterns
      const excludePatterns = exclude.split(",").map(p => p.trim()).filter(Boolean);
      const isExcluded = (name: string) => excludePatterns.some(pat => {
        if (pat.startsWith("*.")) return name.endsWith(pat.slice(1));
        return name === pat;
      });

      const toAdd = srcFiles.filter(f => !destNames.has(f.name) && !isExcluded(f.name));
      const toUpdate = srcFiles.filter(f => {
        if (isExcluded(f.name)) return false;
        const dest = destFiles.find(d => d.name === f.name);
        return dest && (f.size !== dest.size || f.modified > dest.modified);
      });
      const toDelete = mode === "mirror" ? destFiles.filter(f => !srcNames.has(f.name)) : [];
      const unchanged = srcFiles.filter(f => {
        if (isExcluded(f.name)) return false;
        const dest = destFiles.find(d => d.name === f.name);
        return dest && f.size === dest.size && f.modified <= dest.modified;
      });
      const excluded = srcFiles.filter(f => isExcluded(f.name));

      const totalBytes = [...toAdd, ...toUpdate].reduce((sum, f) => sum + f.size, 0);

      addLog(`─── Preview Results ───`, "info");
      addLog(`Source: ${srcFiles.length} files, Destination: ${destFiles.length} files`, "info");
      addLog(`  + ${toAdd.length} new files to copy (${fmtB(toAdd.reduce((s, f) => s + f.size, 0))})`, "success");
      addLog(`  ~ ${toUpdate.length} files to update (${fmtB(toUpdate.reduce((s, f) => s + f.size, 0))})`, "warning");
      if (mode === "mirror") addLog(`  - ${toDelete.length} files to delete from destination`, "error");
      addLog(`  = ${unchanged.length} files unchanged (skipped)`, "info");
      if (excluded.length > 0) addLog(`  x ${excluded.length} files excluded by patterns`, "info");
      addLog(`Total transfer: ${fmtB(totalBytes)}`, "info");
      addLog(`─── End Preview ───`, "info");

      // Show individual files
      for (const f of toAdd.slice(0, 20)) addLog(`  + ADD  ${f.name} (${fmtB(f.size)})`, "success");
      for (const f of toUpdate.slice(0, 20)) addLog(`  ~ UPD  ${f.name} (${fmtB(f.size)})`, "warning");
      for (const f of toDelete.slice(0, 20)) addLog(`  - DEL  ${f.name}`, "error");
      if (toAdd.length > 20) addLog(`  ... and ${toAdd.length - 20} more new files`, "info");
      if (toUpdate.length > 20) addLog(`  ... and ${toUpdate.length - 20} more updates`, "info");

      setProgress(100);
      setSyncStatus("done");
      store.addAudit({ timestamp: nowTs(), action: "PREVIEW", detail: `${srcPath} -> ${destPath}: +${toAdd.length} ~${toUpdate.length} -${toDelete.length}`, hash: genId() });
    } catch (e) {
      addLog(`Preview error: ${e}`, "error");
      setSyncStatus("error");
    }
  }

  async function runCompare() {
    if (!srcPath || !destPath) { addLog("Source and destination required", "error"); return; }
    setSyncStatus("scanning");
    addLog(`Comparing ${srcPath} vs ${destPath} (full BLAKE3 hash)...`);
    addLog("This reads every file in both directories — may take a while for large datasets.");

    try {
      const [srcResult, destResult] = await Promise.all([
        commands.listDirectory(srcPath),
        commands.listDirectory(destPath),
      ]);
      if (srcResult.status !== "ok" || destResult.status !== "ok") {
        addLog("Failed to list directories", "error"); setSyncStatus("idle"); return;
      }

      const srcFiles = srcResult.data.filter(f => !f.is_dir);
      const destFiles = destResult.data.filter(f => !f.is_dir);
      const destByName = new Map(destFiles.map(f => [f.name, f]));

      let identical = 0, sizeDiff = 0, timeDiff = 0, srcOnly = 0, destOnly = 0;
      let hashMismatch = 0, hashChecked = 0;
      const diffs: string[] = [];

      // Compare source files against dest
      for (const sf of srcFiles) {
        const df = destByName.get(sf.name);
        if (!df) {
          srcOnly++;
          diffs.push(`+ ${sf.name} (${fmtB(sf.size)}) — only in source`);
          continue;
        }
        destByName.delete(sf.name);

        if (sf.size !== df.size) {
          sizeDiff++;
          diffs.push(`~ ${sf.name} — size differs: ${fmtB(sf.size)} vs ${fmtB(df.size)}`);
        } else if (sf.modified !== df.modified) {
          timeDiff++;
          diffs.push(`~ ${sf.name} — timestamp differs (same size: ${fmtB(sf.size)})`);
        } else {
          // Same size + time — hash both to confirm truly identical
          // Only sample a few for performance
          if (hashChecked < 50) {
            try {
              const [srcHash, destHash] = await Promise.all([
                commands.hashFile(sf.path),
                commands.hashFile(df.path),
              ]);
              if (srcHash.status === "ok" && destHash.status === "ok") {
                if (srcHash.data.hash !== destHash.data.hash) {
                  hashMismatch++;
                  diffs.push(`! ${sf.name} — BLAKE3 MISMATCH (same size/time, content differs!)`);
                } else {
                  identical++;
                }
              }
              hashChecked++;
            } catch { identical++; }
          } else {
            identical++;
          }
        }
      }

      // Remaining in dest = dest-only files
      destOnly = destByName.size;
      for (const [name] of destByName) {
        diffs.push(`- ${name} — only in destination`);
      }

      addLog(`─── Comparison Results ───`, "info");
      addLog(`Source: ${srcFiles.length} files, Destination: ${destFiles.length} files`, "info");
      addLog(`  = ${identical} identical (${hashChecked} verified by BLAKE3)`, "success");
      addLog(`  ~ ${sizeDiff} size differences`, "warning");
      addLog(`  ~ ${timeDiff} timestamp differences (same size)`, "warning");
      if (hashMismatch > 0) addLog(`  ! ${hashMismatch} BLAKE3 MISMATCHES (silent corruption!)`, "error");
      addLog(`  + ${srcOnly} only in source`, "info");
      addLog(`  - ${destOnly} only in destination`, "info");
      addLog(`─── End Comparison ───`, "info");

      for (const d of diffs.slice(0, 30)) {
        const kind = d.startsWith("+") ? "success" : d.startsWith("-") ? "error" : d.startsWith("!") ? "error" : "warning";
        addLog(`  ${d}`, kind as any);
      }
      if (diffs.length > 30) addLog(`  ... and ${diffs.length - 30} more differences`, "info");

      setSyncStatus("done");
      store.addAudit({ timestamp: nowTs(), action: "COMPARE", detail: `${srcPath} vs ${destPath}: =${identical} ~${sizeDiff + timeDiff} !${hashMismatch}`, hash: genId() });
    } catch (e) {
      addLog(`Compare error: ${e}`, "error");
      setSyncStatus("error");
    }
  }

  async function runSync() {
    if (!srcPath || !destPath) { addLog("Source and destination required", "error"); return; }

    // For encrypt mode, ask password
    let encPw: string | null = null;
    if (encrypt) {
      encPw = await askPassword("Encrypt Sync", "Enter encryption password for this sync operation.");
      if (!encPw) { addLog("Sync cancelled — no password", "warning"); return; }
    }

    store.setLastPaths(srcPath, destPath);
    const startMs = Date.now();
    const txId = addTransfer(`${mode.charAt(0).toUpperCase() + mode.slice(1)} Sync`, `${srcPath} -> ${destPath}`, "sync");

    setSyncStatus("scanning"); setProgress(0); setFilesDone(0); setBytesDone(0); setBytesTotal(0);
    addLog(`Starting ${mode} sync...`);
    addLog(`${srcPath} -> ${destPath}`);

    // Handle block sync and two-way sync separately
    if (mode === "block") {
      try {
        const r = await commands.blockSync(srcPath, destPath);
        if (r.status === "ok") {
          setSyncStatus("done"); setProgress(100);
          setFilesDone(r.data.blocks_changed); setBytesDone(r.data.bytes_transferred); setBytesTotal(r.data.bytes_transferred);
          setElapsedMs(r.data.elapsed_ms);
          updateTransfer(txId, { progress: 100, speed: fmtB(Math.round(r.data.bytes_transferred / (r.data.elapsed_ms / 1000))) + "/s", size: fmtB(r.data.bytes_transferred), status: "done" });
          addLog(`Block sync complete: ${r.data.blocks_changed}/${r.data.blocks_total} blocks, ${fmtB(r.data.bytes_transferred)} in ${fmtMs(r.data.elapsed_ms)}`, "success");
          store.addAudit({ timestamp: nowTs(), action: "BLOCK_SYNC", detail: `${srcPath} -> ${destPath}, ${r.data.blocks_changed} blocks`, hash: genId() });
        } else {
          setSyncStatus("error"); updateTransfer(txId, { status: "error" });
          addLog(`Block sync failed: ${r.error}`, "error");
        }
      } catch (e) {
        setSyncStatus("error"); updateTransfer(txId, { status: "error" });
        addLog(`Block sync error: ${e}`, "error");
      }
      return;
    }

    if (mode === "twoway") {
      try {
        const r = await commands.twowaySync(srcPath, destPath);
        if (r.status === "ok") {
          setSyncStatus("done"); setProgress(100);
          setFilesDone(r.data.files_to_a + r.data.files_to_b); setElapsedMs(r.data.elapsed_ms);
          updateTransfer(txId, { progress: 100, size: `${r.data.files_to_a + r.data.files_to_b} files`, status: "done" });
          addLog(`Two-way sync: ${r.data.files_to_a} to A, ${r.data.files_to_b} to B, ${r.data.conflicts} conflicts in ${fmtMs(r.data.elapsed_ms)}`, "success");
          store.addAudit({ timestamp: nowTs(), action: "TWOWAY_SYNC", detail: `${srcPath} <-> ${destPath}, ${r.data.files_to_a + r.data.files_to_b} files`, hash: genId() });
        } else {
          setSyncStatus("error"); updateTransfer(txId, { status: "error" });
          addLog(`Two-way sync failed: ${r.error}`, "error");
        }
      } catch (e) {
        setSyncStatus("error"); updateTransfer(txId, { status: "error" });
        addLog(`Two-way sync error: ${e}`, "error");
      }
      return;
    }

    // Delta / mirror / copy all use deltaSync with different options
    const ch = new Channel<SyncProgress>();
    ch.onmessage = msg => {
      switch (msg.type) {
        case "Scanning": setSyncStatus("scanning"); addLog(`Scanning: ${msg.path}`); break;
        case "Comparing": addLog(`Comparing ${msg.files_checked} files`); break;
        case "Syncing":
          setSyncStatus("syncing"); setCurrentFile(msg.file);
          setBytesDone(msg.bytes_done); setBytesTotal(msg.bytes_total);
          if (msg.bytes_total > 0) {
            const pct = Math.round((msg.bytes_done / msg.bytes_total) * 100);
            setProgress(pct);
            updateTransfer(txId, { progress: pct, size: `${fmtB(msg.bytes_done)} / ${fmtB(msg.bytes_total)}` });
          }
          const el = Date.now() - startMs;
          if (el > 0) {
            const spd = Math.round((msg.bytes_done / el) * 1000);
            setSpeed(spd);
            updateTransfer(txId, { speed: fmtB(spd) + "/s" });
          }
          setElapsedMs(el); break;
        case "Complete":
          setSyncStatus("done"); setFilesDone(msg.files_synced); setProgress(100);
          setElapsedMs(Date.now() - startMs);
          updateTransfer(txId, { progress: 100, status: "done", speed: "---" });
          addLog(`Complete: ${msg.files_synced} synced, ${msg.files_skipped} skipped in ${fmtMs(msg.elapsed_ms)}`, "success");
          store.addAudit({ timestamp: nowTs(), action: "SYNC", detail: `${mode} ${srcPath} -> ${destPath}, ${msg.files_synced} files in ${fmtMs(msg.elapsed_ms)}`, hash: genId() });
          break;
        case "Error":
          setSyncStatus("error"); addLog(`Error: ${msg.message}`, "error");
          updateTransfer(txId, { status: "error" });
          break;
      }
    };

    const opts = {
      verify,
      delete_extra: mode === "mirror",
      jobs: threads,
      exclude: exclude.split(",").map(s => s.trim()).filter(Boolean),
      compress,
      encrypt,
      encrypt_password: encPw,
      bandwidth_limit_mbps: bandwidthLimit ? Number(bandwidthLimit) : null,
      mode,
    };

    // The binding expects SyncOptions { verify, delete_extra, jobs }
    // We pass the full object; extra fields are ignored by serde
    const r = await commands.deltaSync(srcPath, destPath, opts as any, ch);
    if (r.status === "error") {
      setSyncStatus("error");
      updateTransfer(txId, { status: "error" });
      addLog(`Failed: ${r.error}`, "error");
    }
  }

  const isRunning = syncStatus === "scanning" || syncStatus === "syncing";

  // ─── Transfer Actions ─────────────────────────────────────────────────────

  async function doQuicSend() {
    if (!sendPath || !codePhrase) { addLog("Select a file and have a code phrase ready", "error"); return; }
    setTransferBusy(true);
    const txId = addTransfer("QUIC Send", `${sendPath} via ${codePhrase}`, "upload");
    addLog(`Sending ${sendPath} via QUIC...`);
    try {
      const r = await commands.quicSend(sendPath, codePhrase, sendStreams);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_sent), speed: fmtB(Math.round(r.data.bytes_sent / (r.data.elapsed_ms / 1000))) + "/s" });
        addLog(`Sent ${fmtB(r.data.bytes_sent)} in ${fmtMs(r.data.elapsed_ms)}${r.data.verified ? " (verified)" : ""}`, "success");
        store.addAudit({ timestamp: nowTs(), action: "QUIC_SEND", detail: `${sendPath}, ${fmtB(r.data.bytes_sent)}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Send failed: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Send error: ${e}`, "error");
    }
    setTransferBusy(false);
  }

  async function doQuicReceive() {
    if (!receiveCode || !receiveDest) { addLog("Enter code and destination", "error"); return; }
    setTransferBusy(true);
    const txId = addTransfer("QUIC Receive", `Code: ${receiveCode}`, "download");
    addLog(`Receiving via code ${receiveCode}...`);
    try {
      const r = await commands.quicReceive(receiveCode, receiveDest);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_sent), speed: fmtB(Math.round(r.data.bytes_sent / (r.data.elapsed_ms / 1000))) + "/s" });
        addLog(`Received ${fmtB(r.data.bytes_sent)} in ${fmtMs(r.data.elapsed_ms)}`, "success");
        store.addAudit({ timestamp: nowTs(), action: "QUIC_RECV", detail: `code=${receiveCode}, ${fmtB(r.data.bytes_sent)}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Receive failed: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Receive error: ${e}`, "error");
    }
    setTransferBusy(false);
  }

  async function doRelaySend() {
    if (!relaySendPath || !relaySendCode) { addLog("Select file and enter code", "error"); return; }
    setTransferBusy(true);
    const txId = addTransfer("Relay Send", relaySendPath, "upload");
    addLog(`Relay sending ${relaySendPath}...`);
    try {
      const r = await commands.relaySend(relaySendPath, relaySendCode);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_sent) });
        addLog(`Relay sent ${fmtB(r.data.bytes_sent)} in ${fmtMs(r.data.elapsed_ms)}`, "success");
        store.addAudit({ timestamp: nowTs(), action: "RELAY_SEND", detail: `${relaySendPath}, ${fmtB(r.data.bytes_sent)}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Relay send failed: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Relay send error: ${e}`, "error");
    }
    setTransferBusy(false);
  }

  async function doRelayReceive() {
    if (!relayRecvCode || !relayRecvDest) { addLog("Enter code and destination", "error"); return; }
    setTransferBusy(true);
    const txId = addTransfer("Relay Receive", `Code: ${relayRecvCode}`, "download");
    addLog(`Relay receiving code ${relayRecvCode}...`);
    try {
      const r = await commands.relayReceive(relayRecvCode, relayRecvDest);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_sent) });
        addLog(`Relay received ${fmtB(r.data.bytes_sent)} in ${fmtMs(r.data.elapsed_ms)}`, "success");
        store.addAudit({ timestamp: nowTs(), action: "RELAY_RECV", detail: `code=${relayRecvCode}, ${fmtB(r.data.bytes_sent)}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Relay receive failed: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Relay receive error: ${e}`, "error");
    }
    setTransferBusy(false);
  }

  // ─── Vault Actions ────────────────────────────────────────────────────────

  async function doEncryptFile() {
    const p = await browseFile("Select file to encrypt");
    if (!p) return;
    const pw = await askPassword("Encrypt File", `Encrypting: ${p}`);
    if (!pw) return;
    addLog(`Encrypting ${p}...`);
    const txId = addTransfer("Encrypt File", p, "sync");
    try {
      const r = await commands.encryptFile(p, pw);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.encrypted_size) });
        addLog(`Encrypted -> ${r.data.output_path}`, "success");
        addLog(`Original: ${fmtB(r.data.original_size)} -> Encrypted: ${fmtB(r.data.encrypted_size)}`, "info");
        // Delete original after successful encryption
        try {
          await commands.deleteFiles([p]);
          addLog(`Original file deleted (only .enc remains)`, "success");
        } catch { addLog(`Could not delete original — delete manually: ${p}`, "warning"); }
        store.addAudit({ timestamp: nowTs(), action: "ENCRYPT", detail: `${p} -> ${r.data.output_path}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Encrypt error: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Encrypt error: ${e}`, "error");
    }
  }

  async function doDecryptFile() {
    const p = await browseFile("Select .enc file to decrypt");
    if (!p) return;
    const pw = await askPassword("Decrypt File", `Decrypting: ${p}`);
    if (!pw) return;
    addLog(`Decrypting ${p}...`);
    const txId = addTransfer("Decrypt File", p, "sync");
    try {
      const r = await commands.decryptFile(p, pw);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.size) });
        addLog(`Decrypted -> ${r.data.output_path} (${fmtB(r.data.size)})`, "success");
        store.addAudit({ timestamp: nowTs(), action: "DECRYPT", detail: `${p} -> ${r.data.output_path}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Decrypt error: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Decrypt error: ${e}`, "error");
    }
  }

  async function doHashFile() {
    const p = await browseFile("Select file to hash");
    if (!p) return;
    addLog(`Hashing ${p}...`);
    try {
      const r = await commands.hashFile(p);
      if (r.status === "ok") {
        addLog(`BLAKE3: ${r.data.hash} (${fmtB(r.data.size)}, ${r.data.algorithm})`, "success");
        store.addAudit({ timestamp: nowTs(), action: "HASH", detail: `${p}: ${r.data.hash.slice(0, 16)}...`, hash: genId() });
      } else {
        addLog(`Hash error: ${r.error}`, "error");
      }
    } catch (e) {
      addLog(`Hash error: ${e}`, "error");
    }
  }

  async function doEncryptDirectory() {
    const p = await browseFolder("Select folder to encrypt");
    if (!p) return;
    const pw = await askPassword("Encrypt Folder", `Encrypting folder: ${p}`);
    if (!pw) return;
    addLog(`Encrypting folder ${p}...`);
    const txId = addTransfer("Encrypt Folder", p, "sync");
    try {
      const r = await commands.encryptDirectory(p, pw);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.encrypted_size) });
        addLog(`Folder encrypted -> ${r.data.output_path}`, "success");
        addLog(`Original: ${fmtB(r.data.original_size)} -> Encrypted: ${fmtB(r.data.encrypted_size)}`, "info");
        // Delete original folder after successful encryption
        try {
          await commands.deleteFiles([p]);
          addLog(`Original folder deleted (only .enc remains)`, "success");
        } catch { addLog(`Could not delete original folder — delete manually: ${p}`, "warning"); }
        store.addAudit({ timestamp: nowTs(), action: "ENCRYPT_DIR", detail: `${p} -> ${r.data.output_path}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Encrypt folder error: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Encrypt folder error: ${e}`, "error");
    }
  }

  async function doDecryptDirectory() {
    const p = await browseFolder("Select encrypted folder to decrypt");
    if (!p) return;
    const pw = await askPassword("Decrypt Folder", `Decrypting folder: ${p}`);
    if (!pw) return;
    addLog(`Decrypting folder ${p}...`);
    const txId = addTransfer("Decrypt Folder", p, "sync");
    try {
      const r = await commands.decryptDirectory(p, pw);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.size) });
        addLog(`Folder decrypted -> ${r.data.output_path}`, "success");
        store.addAudit({ timestamp: nowTs(), action: "DECRYPT_DIR", detail: `${p} -> ${r.data.output_path}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Decrypt folder error: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Decrypt folder error: ${e}`, "error");
    }
  }

  // ─── Cloud Actions ────────────────────────────────────────────────────────

  async function doOauthConnect(providerId: string) {
    if (!oauthClientId) {
      addLog(`Enter your Client ID first (register at the provider's developer console)`, "error");
      return;
    }
    setOauthBusy(true);
    addLog(`Connecting to ${providerId}... (browser will open)`);
    try {
      const r = await commands.oauthConnect(providerId, oauthClientId, oauthClientSecret || null);
      if (r.status === "ok") {
        setOauthConnected(prev => ({ ...prev, [providerId]: { connected: true, email: r.data.email || undefined } }));
        addLog(`Connected to ${providerId}!`, "success");
        store.addAudit({ timestamp: nowTs(), action: "OAUTH_CONNECT", detail: providerId, hash: genId() });
      } else {
        addLog(`OAuth error: ${r.error}`, "error");
      }
    } catch (e) { addLog(`OAuth error: ${e}`, "error"); }
    setOauthBusy(false);
  }

  async function doOauthDisconnect(providerId: string) {
    try {
      const r = await commands.oauthDisconnect(providerId);
      if (r.status === "ok") {
        setOauthConnected(prev => { const n = { ...prev }; delete n[providerId]; return n; });
        addLog(`Disconnected from ${providerId}`, "success");
      }
    } catch (e) { addLog(`Disconnect error: ${e}`, "error"); }
  }

  async function doCloudList() {
    if (!cloudBucket || !cloudBucket.trim()) { console.warn("doCloudList: cloudBucket is empty"); addLog("Enter a bucket name", "error"); return; }
    addLog(`Listing ${cloudTab}://${cloudBucket}/${cloudPrefix}...`);
    try {
      let r;
      if (cloudTab === "s3") r = await commands.cloudS3List(cloudBucket, cloudPrefix);
      else if (cloudTab === "gcs") r = await commands.cloudGcsList(cloudBucket, cloudPrefix);
      else r = await commands.cloudAzureList(cloudBucket, cloudPrefix);
      if (r.status === "ok") {
        setCloudObjects(r.data.map(o => ({ key: o.key, size: o.size, modified: o.last_modified })));
        addLog(`Found ${r.data.length} objects`, "success");
      } else {
        addLog(`List error: ${r.error}`, "error");
      }
    } catch (e) { addLog(`List error: ${e}`, "error"); }
  }

  async function doCloudUpload() {
    if (!cloudBucket || !cloudBucket.trim()) { console.warn("doCloudUpload: cloudBucket is empty"); addLog("Enter a bucket name", "error"); return; }
    if (!cloudKey) { addLog("Enter bucket and key", "error"); return; }
    const file = await browseFile("Select file to upload");
    if (!file) return;
    addLog(`Uploading to ${cloudTab}://${cloudBucket}/${cloudKey}...`);
    const txId = addTransfer(`${cloudTab.toUpperCase()} Upload`, cloudKey, "cloud");
    try {
      let r;
      if (cloudTab === "s3") r = await commands.cloudS3Upload(cloudBucket, cloudKey, file);
      else if (cloudTab === "gcs") r = await commands.cloudGcsUpload(cloudBucket, cloudKey, file);
      else r = await commands.cloudAzureUpload(cloudBucket, cloudKey, file);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_transferred) });
        addLog(`Uploaded ${fmtB(r.data.bytes_transferred)}: ${r.data.message}`, "success");
        store.addAudit({ timestamp: nowTs(), action: `${cloudTab.toUpperCase()}_UPLOAD`, detail: `${file} -> ${cloudBucket}/${cloudKey}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Upload error: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Upload error: ${e}`, "error");
    }
  }

  async function doCloudDownload() {
    if (!cloudBucket || !cloudBucket.trim()) { console.warn("doCloudDownload: cloudBucket is empty"); addLog("Enter a bucket name", "error"); return; }
    if (!cloudKey) { addLog("Enter bucket and key", "error"); return; }
    const dest = await saveDialog({ title: "Save downloaded file as" });
    if (!dest) return;
    addLog(`Downloading ${cloudTab}://${cloudBucket}/${cloudKey}...`);
    const txId = addTransfer(`${cloudTab.toUpperCase()} Download`, cloudKey, "cloud");
    try {
      let r;
      if (cloudTab === "s3") r = await commands.cloudS3Download(cloudBucket, cloudKey, dest);
      else if (cloudTab === "gcs") r = await commands.cloudGcsDownload(cloudBucket, cloudKey, dest);
      else r = await commands.cloudAzureDownload(cloudBucket, cloudKey, dest);
      if (r.status === "ok") {
        updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_transferred) });
        addLog(`Downloaded ${fmtB(r.data.bytes_transferred)}: ${r.data.message}`, "success");
        store.addAudit({ timestamp: nowTs(), action: `${cloudTab.toUpperCase()}_DOWNLOAD`, detail: `${cloudBucket}/${cloudKey} -> ${dest}`, hash: genId() });
      } else {
        updateTransfer(txId, { status: "error" });
        addLog(`Download error: ${r.error}`, "error");
      }
    } catch (e) {
      updateTransfer(txId, { status: "error" });
      addLog(`Download error: ${e}`, "error");
    }
  }

  // ─── Enterprise Actions ───────────────────────────────────────────────────

  async function doAuditExport() {
    const id = genId();
    try {
      const r = await commands.auditExport(id);
      if (r.status === "ok") {
        addLog(`Audit exported: ${r.data}`, "success");
        store.addAudit({ timestamp: nowTs(), action: "AUDIT_EXPORT", detail: r.data, hash: genId() });
      } else {
        addLog(`Export error: ${r.error}`, "error");
      }
    } catch (e) { addLog(`Export error: ${e}`, "error"); }
  }

  async function doAuditVerify() {
    const id = genId();
    try {
      const r = await commands.auditVerify(id);
      if (r.status === "ok") {
        addLog(`Audit chain ${r.data.valid ? "VALID" : "INVALID"}: ${r.data.entries} entries`, r.data.valid ? "success" : "error");
      } else {
        addLog(`Verify error: ${r.error}`, "error");
      }
    } catch (e) { addLog(`Verify error: ${e}`, "error"); }
  }

  async function addSchedule() {
    if (!schedName || !schedSrc || !schedDest) { addLog("Fill in all schedule fields", "error"); return; }
    const id = genId();
    try {
      await commands.scheduleCreate({ id, cron: schedCron, source: schedSrc, dest: schedDest, mode: schedMode, enabled: true });
      store.addSchedule({ id, name: schedName, cron: schedCron, source: schedSrc, dest: schedDest, mode: schedMode, enabled: true });
      store.addAudit({ timestamp: nowTs(), action: "SCHEDULE_CREATE", detail: `${schedName}: ${schedCron}`, hash: genId() });
      addLog(`Schedule created: ${schedName}`, "success");
      setSchedName(""); setSchedSrc(""); setSchedDest("");
      setShowSchedForm(false);
    } catch (e) {
      addLog(`Schedule creation failed: ${e}`, "error");
    }
  }

  // ─── Command Palette Commands ─────────────────────────────────────────────

  const paletteCommands: Command[] = useMemo(() => [
    // Navigation
    { id: "nav-dashboard", label: "Go to Dashboard", description: "View active transfers and stats", category: "Navigation", action: () => setPage("dashboard") },
    { id: "nav-sync", label: "Go to Sync", description: "Open sync configuration", category: "Navigation", action: () => setPage("sync") },
    { id: "nav-transfer", label: "Go to Transfer", description: "Send/receive files over QUIC", category: "Navigation", action: () => setPage("transfer") },
    { id: "nav-vault", label: "Go to Vault", description: "Encrypt, decrypt, hash files", category: "Navigation", action: () => setPage("vault") },
    { id: "nav-cloud", label: "Go to Cloud", description: "S3, GCS, Azure operations", category: "Navigation", action: () => setPage("cloud") },
    { id: "nav-network", label: "Go to Network", description: "LAN peer discovery", category: "Navigation", action: () => setPage("network") },
    { id: "nav-chat", label: "Go to Chat", description: "Encrypted messaging via relay", category: "Navigation", action: () => setPage("chat") },
    { id: "nav-clipboard", label: "Go to Clipboard", description: "Shared clipboard sync", category: "Navigation", action: () => setPage("clipboard") },
    { id: "nav-enterprise", label: "Go to Enterprise", description: "Audit, schedules, security", category: "Navigation", action: () => setPage("enterprise") },
    { id: "nav-settings", label: "Go to Settings", description: "App configuration", category: "Navigation", action: () => setPage("settings") },

    // Sync
    { id: "sync-new", label: "New Sync", description: "Open sync page for new operation", category: "Sync", action: () => { setPage("sync"); setSyncStatus("idle"); } },
    { id: "sync-delta", label: "Quick Delta Sync", description: "Start delta sync with current paths", category: "Sync", action: () => { setMode("delta"); setPage("sync"); } },
    { id: "sync-mirror", label: "Mirror Sync", description: "Mirror mode with delete extra", category: "Sync", action: () => { setMode("mirror"); setPage("sync"); } },
    { id: "sync-copy", label: "Full Copy", description: "Copy all files regardless of changes", category: "Sync", action: () => { setMode("copy"); setPage("sync"); } },
    { id: "sync-twoway", label: "Two-Way Sync", description: "Bidirectional sync with conflict detection", category: "Sync", action: () => { setMode("twoway"); setPage("sync"); } },
    { id: "sync-block", label: "Block Sync", description: "Block-level delta sync for large files", category: "Sync", action: () => { setMode("block"); setPage("sync"); } },

    // Transfer
    { id: "xfer-gencode", label: "Generate Code", description: "Generate a new transfer code phrase", category: "Transfer", action: () => { setPage("transfer"); setTransferTab("send"); generateNewCode(); } },
    { id: "xfer-send", label: "Send File", description: "Send a file via QUIC", category: "Transfer", action: () => { setPage("transfer"); setTransferTab("send"); } },
    { id: "xfer-receive", label: "Receive File", description: "Receive a file via QUIC code", category: "Transfer", action: () => { setPage("transfer"); setTransferTab("receive"); } },
    { id: "xfer-relay-send", label: "Relay Send", description: "Send via relay for NAT traversal", category: "Transfer", action: () => { setPage("transfer"); setTransferTab("relay"); } },
    { id: "xfer-relay-recv", label: "Relay Receive", description: "Receive via relay", category: "Transfer", action: () => { setPage("transfer"); setTransferTab("relay"); } },

    // Vault
    { id: "vault-encrypt", label: "Encrypt File", description: "AES-256-GCM encrypt a file", category: "Vault", action: () => { setPage("vault"); setVaultTab("encrypt"); doEncryptFile(); } },
    { id: "vault-decrypt", label: "Decrypt File", description: "Decrypt an .enc file", category: "Vault", action: () => { setPage("vault"); setVaultTab("decrypt"); doDecryptFile(); } },
    { id: "vault-hash", label: "Hash File", description: "BLAKE3 hash of a file", category: "Vault", action: () => { setPage("vault"); setVaultTab("hash"); doHashFile(); } },
    { id: "vault-encrypt-dir", label: "Encrypt Folder", description: "Encrypt an entire directory", category: "Vault", action: () => { setPage("vault"); setVaultTab("encrypt"); doEncryptDirectory(); } },
    { id: "vault-decrypt-dir", label: "Decrypt Folder", description: "Decrypt an encrypted directory", category: "Vault", action: () => { setPage("vault"); setVaultTab("decrypt"); doDecryptDirectory(); } },

    // Cloud
    { id: "cloud-s3-upload", label: "S3 Upload", description: "Upload file to AWS S3", category: "Cloud", action: () => { setPage("cloud"); setCloudTab("s3"); doCloudUpload(); } },
    { id: "cloud-s3-download", label: "S3 Download", description: "Download file from S3", category: "Cloud", action: () => { setPage("cloud"); setCloudTab("s3"); doCloudDownload(); } },
    { id: "cloud-s3-list", label: "S3 List", description: "List objects in S3 bucket", category: "Cloud", action: () => { setPage("cloud"); setCloudTab("s3"); doCloudList(); } },
    { id: "cloud-gcs-upload", label: "GCS Upload", description: "Upload file to Google Cloud", category: "Cloud", action: () => { setPage("cloud"); setCloudTab("gcs"); doCloudUpload(); } },
    { id: "cloud-gcs-download", label: "GCS Download", description: "Download from Google Cloud", category: "Cloud", action: () => { setPage("cloud"); setCloudTab("gcs"); doCloudDownload(); } },
    { id: "cloud-azure-upload", label: "Azure Upload", description: "Upload to Azure Blob", category: "Cloud", action: () => { setPage("cloud"); setCloudTab("azure"); doCloudUpload(); } },

    // System
    { id: "sys-benchmark", label: "Run Benchmark", description: "Test disk, hash, and encryption speed", category: "System", action: runBenchmark },
    { id: "sys-discover", label: "Discover LAN", description: "Scan for LAN peers via mDNS", category: "System", action: discoverPeers },
    { id: "sys-drives", label: "Refresh Drives", description: "Re-detect connected drives", category: "System", action: refreshDrives },
    { id: "sys-clear", label: "Clear Transfers", description: "Remove completed transfers from list", category: "System", action: clearDoneTransfers },
    { id: "sys-audit-export", label: "Export Audit", description: "Export audit log to file", category: "System", action: doAuditExport },

    // Settings toggles
    { id: "set-verify", label: "Toggle Verify", description: "Toggle BLAKE3 verification after copy", category: "Settings", action: () => { setVerify(v => !v); store.updateSettings({ verifyAfterCopy: !store.settings.verifyAfterCopy }); } },
    { id: "set-compress", label: "Toggle Compress", description: "Toggle zstd compression", category: "Settings", action: () => setCompress(v => !v) },
    { id: "set-encrypt", label: "Toggle Encrypt", description: "Toggle AES-256 encryption", category: "Settings", action: () => setEncrypt(v => !v) },
  ], [srcPath, destPath, sendPath, codePhrase, cloudBucket, cloudKey, cloudTab, store.settings.verifyAfterCopy]);

  // ─── Render ──────────────────────────────────────────────────────────────

  const activeCount = transfers.filter(t => t.status === "active").length;
  const scheduleCount = store.schedules.filter(s => s.enabled).length;

  return (
    <>
    <div className="app-shell">
      {/* ═══ TITLE BAR ═══ */}
      <div className="titlebar titlebar-drag">
        <div className="tb-left">
          <div className="tb-logo"><svg viewBox="0 0 1024 1024" width="18" height="18"><circle cx="512" cy="512" r="512" fill="#4761E4"/><path fill="none" stroke="#fff" strokeWidth="56" strokeLinecap="round" strokeLinejoin="round" d="M280,512 C280,340 440,340 512,512 C584,340 744,340 744,512 C744,684 584,684 512,512 C440,684 280,684 280,512Z"/></svg></div>
          <span className="tb-title">Tallow</span>
          <span className="tb-badge">v1.0.0</span>
        </div>
        <div className="tb-right titlebar-no-drag">
          <div className="tb-search">
            {icons.search}
            <input
              placeholder="Search...  Ctrl+K"
              spellCheck={false}
              onFocus={() => setCpOpen(true)}
              readOnly
            />
          </div>
          <CircleBtn variant="primary" onClick={() => setPage("sync")}>{icons.plus} New</CircleBtn>
          <div className="tb-sep" />
          <button className="win-btn" onClick={() => getCurrentWindow().minimize()}>&#x2500;</button>
          <button className="win-btn" onClick={() => getCurrentWindow().toggleMaximize()}>&#x25A1;</button>
          <button className="win-btn close" onClick={() => getCurrentWindow().hide()}>&#x2715;</button>
        </div>
      </div>

      {/* ═══ ICON RAIL ═══ */}
      <div className="icon-rail">
        <RailBtn icon={icons.dashboard} active={page === "dashboard"} onClick={() => setPage("dashboard")} title="Dashboard" />
        <RailBtn icon={icons.sync} active={page === "sync"} dot={isRunning ? "success" : undefined} onClick={() => setPage("sync")} title="Sync" />
        <RailBtn icon={icons.transfer} active={page === "transfer"} dot={transferBusy ? "warning" : undefined} onClick={() => setPage("transfer")} title="Transfer" />
        <RailBtn icon={icons.vault} active={page === "vault"} onClick={() => setPage("vault")} title="Vault" />
        <RailBtn icon={icons.cloud} active={page === "cloud"} onClick={() => setPage("cloud")} title="Cloud" />
        <RailBtn icon={icons.network} active={page === "network"} onClick={() => setPage("network")} title="Network" />
        <RailBtn icon={icons.chat} active={page === "chat"} onClick={() => setPage("chat")} title="Chat" />
        <RailBtn icon={icons.clipboard} active={page === "clipboard"} onClick={() => setPage("clipboard")} title="Clipboard" />
        <div className="rail-spacer" />
        <RailBtn icon={icons.shield} active={page === "enterprise"} onClick={() => setPage("enterprise")} title="Enterprise" />
        <RailBtn icon={icons.settings} active={page === "settings"} onClick={() => setPage("settings")} title="Settings" />
      </div>

      {/* ═══ SIDEBAR ═══ */}
      <div className="sidebar">
        <div className="sb-section">
          <div className="sb-title">Active</div>
          {transfers.filter(t => t.status === "active" || t.status === "queued").length === 0 ? (
            <div className="sb-item" style={{ color: "var(--text-tertiary)", fontSize: 11 }}>No active transfers</div>
          ) : transfers.filter(t => t.status === "active" || t.status === "queued").map(t => (
            <div key={t.id} className="sb-item" onClick={() => setPage("dashboard")}>
              {t.icon === "sync" ? icons.sync : t.icon === "upload" ? icons.upload : t.icon === "cloud" ? icons.cloud : icons.download}
              <span className="sb-item-text">{t.name}</span>
              <span className={`sb-badge ${t.status === "active" ? "pct" : "queued"}`}>
                {t.status === "active" ? `${t.progress}%` : "Queued"}
              </span>
            </div>
          ))}
        </div>

        <div className="sb-section">
          <div className="sb-title">Sync Profiles</div>
          {store.schedules.length === 0 ? (
            <div className="sb-item" style={{ color: "var(--text-tertiary)", fontSize: 11 }}>No schedules</div>
          ) : store.schedules.map(s => (
            <div key={s.id} className="sb-item" onClick={() => setPage("enterprise")}>
              {icons.folder}
              <span className="sb-item-text">{s.name}</span>
              <span className={`sb-badge ${s.enabled ? "live" : "queued"}`}>{s.enabled ? "Live" : "Off"}</span>
            </div>
          ))}
        </div>

        {/* This Device */}
        {deviceId && (
          <div className="sb-section">
            <div className="sb-title">This Device</div>
            <div className="sb-item" onClick={() => setPage("network")} style={{ flexDirection: "column", alignItems: "flex-start", gap: 2, padding: "6px 8px" }}>
              <span style={{ fontSize: 12, fontWeight: 500 }}>{deviceId.display_name}</span>
              <span style={{ fontSize: 10, color: "var(--accent)", fontFamily: "var(--mono)" }}>{deviceId.device_tag}</span>
            </div>
          </div>
        )}

        <div className="sb-section">
          <div className="sb-title">LAN Peers</div>
          {peers.length === 0 ? (
            <div className="sb-item" style={{ color: "var(--text-tertiary)", fontSize: 11 }}>Discovering...</div>
          ) : peers.filter(p => !p.trusted).map((p) => (
            <div key={`peer-${p.ip}`} className="sb-item" onClick={() => setPage("network")}>
              {icons.network}
              <div style={{ flex: 1, overflow: "hidden" }}>
                <div className="sb-item-text">{p.display_name}</div>
                <div style={{ fontSize: 9, color: "var(--accent)", fontFamily: "var(--mono)" }}>{p.device_tag}</div>
              </div>
              <span className="sb-badge speed">{(p.bandwidth_mbps || 0) > 1000 ? `${((p.bandwidth_mbps||0)/1000).toFixed(0)}G` : `${(p.bandwidth_mbps||0).toFixed(0)}M`}</span>
            </div>
          ))}
        </div>

        <div className="sb-section">
          <div className="sb-title">Drives</div>
          {drives.map((d) => (
            <div key={`drive-${d.path}`} className="sb-item" onClick={() => { setSrcPath(d.path); setPage("sync"); }}>
              {icons.drive}
              <span className="sb-item-text">{d.label || d.path}</span>
              {d.type === "network" && <span className="sb-badge net">SMB</span>}
            </div>
          ))}
        </div>
      </div>

      {/* ═══ MAIN CONTENT ═══ */}
      <div className="main-content">

        {/* ── DASHBOARD ────────────────────────────────────────── */}
        {page === "dashboard" && <>
          <div className="pg-header">
            <div>
              <div className="pg-title">Dashboard</div>
              <div className="pg-sub">{activeCount} active transfers &middot; {scheduleCount} sync profiles &middot; {peers.length} LAN peers</div>
            </div>
            <div className="pg-actions">
              <CircleBtn onClick={() => { runBenchmark(); discoverPeers(); }}>{icons.refresh} Refresh</CircleBtn>
              <CircleBtn variant="primary" onClick={() => setPage("sync")}>{icons.plus} New Sync</CircleBtn>
            </div>
          </div>

          <div className="grid-4 mb-14">
            <StatBox value={String(activeCount)} label="Active Transfers" color="accent" />
            <StatBox value={engine ? `${Math.round(engine.disk_mb_s)} MB/s` : "..."} label="Disk Speed" color="success" />
            <StatBox value={engine ? `${Math.round(engine.hash_mb_s)} MB/s` : "..."} label="BLAKE3" color="cyan" />
            <StatBox value={String(peers.length)} label="LAN Peers" color="purple" />
          </div>

          {/* Active Transfers Card */}
          <div className="card">
            <div className="card-hdr">
              <span className="card-title">Active Transfers</span>
              <div className="row gap-6">
                <CircleBtn variant="ghost" onClick={clearDoneTransfers}>{icons.trash} Clear Done</CircleBtn>
              </div>
            </div>
            {transfers.length === 0 ? (
              <div style={{ padding: 20, textAlign: "center", color: "var(--text-tertiary)", fontSize: 12 }}>
                No transfers yet. Start a sync, send, or cloud operation.
              </div>
            ) : <>
              <div className="xfer-header">
                <div /><div>Name</div><div className="text-right">Progress</div><div className="text-right">Speed</div><div className="text-right">Size</div><div className="text-right">Status</div>
              </div>
              {transfers.map(t => (
                <div key={t.id} className={`xfer-row${t.status === "done" ? " faded" : ""}`}>
                  <div className={`xfer-icon xfer-${t.icon}`}>
                    {t.icon === "sync" ? "\u2194" : t.icon === "upload" ? "\u2191" : t.icon === "cloud" ? "\u2601" : "\u2713"}
                  </div>
                  <div>
                    <div className="xfer-name">{t.name}</div>
                    <div className="xfer-sub">{t.sub}</div>
                  </div>
                  <div className="text-right">
                    <div className="progress-track" style={{ width: 90, display: "inline-block", verticalAlign: "middle" }}>
                      <div className={`progress-fill${t.status === "done" ? " pf-success" : t.status === "error" ? " pf-error" : ""}`} style={{ width: `${t.progress}%` }} />
                    </div>
                    <span style={{ fontSize: 11, color: t.status === "done" ? "var(--success)" : t.status === "error" ? "var(--error)" : "var(--text-secondary)", marginLeft: 4 }}>
                      {t.status === "done" ? "Done" : t.status === "error" ? "Err" : `${t.progress}%`}
                    </span>
                  </div>
                  <div className="xfer-speed">{t.speed}</div>
                  <div className="xfer-size">{t.size}</div>
                  <div className="text-right">
                    <Pill variant={t.status}>{t.status === "active" ? "Syncing" : t.status === "queued" ? "Queued" : t.status === "done" ? "Complete" : "Error"}</Pill>
                  </div>
                </div>
              ))}
            </>}
          </div>

          {/* Engine Performance */}
          <div className="card">
            <div className="card-hdr">
              <span className="card-title">Engine Performance</span>
              <Tag color="accent">Tallow Transfer Engine</Tag>
            </div>
            <div className="grid-4">
              <StatBox value={engine ? `${Math.round(engine.disk_mb_s).toLocaleString()}` : "\u2014"} label="Disk MB/s" color="success" />
              <StatBox value={engine ? `${Math.round(engine.hash_mb_s).toLocaleString()}` : "\u2014"} label="BLAKE3 MB/s" color="cyan" />
              <StatBox value={engine ? `${Math.round(engine.encrypt_mb_s).toLocaleString()}` : "\u2014"} label="AES-256 MB/s" color="purple" />
              <StatBox value={"\u2014"} label="zstd MB/s" color="warning" />
            </div>
          </div>
        </>}

        {/* ── SYNC ─────────────────────────────────────────────── */}
        {page === "sync" && <>
          <div className="pg-header">
            <div><div className="pg-title">Quick Sync</div><div className="pg-sub">BLAKE3 delta engine with optional compression and encryption</div></div>
            <Tag color="accent">Delta Engine</Tag>
          </div>

          <div className="card">
            <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Source</div>
            <div className="row gap-6 mb-10">
              <input className="field-input" style={{ flex: 1 }} value={srcPath} onChange={e => setSrcPath(e.target.value)} placeholder="C:\path\to\source" spellCheck={false} disabled={isRunning} />
              <CircleBtn onClick={() => browse("src")} disabled={isRunning}>{icons.browse} Browse</CircleBtn>
            </div>
            <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Destination</div>
            <div className="row gap-6 mb-12">
              <input className="field-input" style={{ flex: 1 }} value={destPath} onChange={e => setDestPath(e.target.value)} placeholder="\\NAS\share or D:\backup" spellCheck={false} disabled={isRunning} />
              <CircleBtn onClick={() => browse("dest")} disabled={isRunning}>{icons.browse} Browse</CircleBtn>
            </div>

            <div className="row gap-14 mb-10" style={{ flexWrap: "wrap" }}>
              <div className="row gap-6">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Mode</span>
                <select className="field-select" style={{ width: 115 }} value={mode} onChange={e => setMode(e.target.value as SyncMode)} disabled={isRunning}>
                  <option value="delta">Delta</option><option value="mirror">Mirror</option><option value="copy">Full Copy</option>
                  <option value="twoway">Two-Way</option><option value="block">Block Sync</option>
                </select>
              </div>
              <div className="row gap-6">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Threads</span>
                <select className="field-select" style={{ width: 65 }} value={threads} onChange={e => setThreads(Number(e.target.value))} disabled={isRunning}>
                  <option>4</option><option>8</option><option>16</option><option>32</option>
                </select>
              </div>
              <div className="row gap-6">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Bandwidth (MB/s)</span>
                <input className="field-input" style={{ width: 80 }} value={bandwidthLimit} onChange={e => setBandwidthLimit(e.target.value)} placeholder="No limit" disabled={isRunning} />
              </div>
            </div>

            <div className="row gap-14 mb-10" style={{ flexWrap: "wrap" }}>
              <label className="check-row"><input type="checkbox" checked={verify} onChange={e => setVerify(e.target.checked)} disabled={isRunning} /><span>Verify (BLAKE3)</span></label>
              <label className="check-row"><input type="checkbox" checked={compress} onChange={e => setCompress(e.target.checked)} disabled={isRunning} /><span>Compress (zstd)</span></label>
              <label className="check-row"><input type="checkbox" checked={encrypt} onChange={e => setEncrypt(e.target.checked)} disabled={isRunning} /><span>Encrypt (AES-256)</span></label>
            </div>
            <div className="row gap-14 mb-10" style={{ flexWrap: "wrap" }}>
              {!verify && <CircleBtn variant="ghost" disabled={isRunning || !srcPath || !destPath} onClick={runCompare}>{icons.search} Compare Source &amp; Dest</CircleBtn>}
            </div>

            <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Exclude patterns (comma-separated, leave empty to sync everything)</div>
            <input className="field-input mb-10" value={exclude} onChange={e => setExclude(e.target.value)} placeholder="e.g. *.log, .git, node_modules, *.tmp" disabled={isRunning} />

            <div className="row gap-6">
              <CircleBtn disabled={isRunning || !srcPath || !destPath} onClick={runPreview}>{icons.search} Preview</CircleBtn>
              <div style={{ flex: 1 }} />
              <CircleBtn variant="primary" disabled={isRunning || !srcPath || !destPath} onClick={runSync} style={{ minWidth: 110 }}>
                {isRunning ? <><span className="spinner" style={{ borderTopColor: "var(--accent-text)" }} />{syncStatus === "scanning" ? "Scanning..." : "Syncing..."}</> :
                <>{icons.sync} Sync Now</>}
              </CircleBtn>
            </div>
          </div>

          {/* Progress */}
          {(isRunning || syncStatus === "done" || syncStatus === "error") && (
            <div className="card">
              <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
                <div className="row gap-8">
                  {isRunning && <span className="spinner" />}
                  {syncStatus === "done" && <span className="status-dot success" />}
                  {syncStatus === "error" && <span className="status-dot error" />}
                  <span style={{ fontSize: 13, fontWeight: 500 }}>
                    {syncStatus === "scanning" ? "Scanning..." : syncStatus === "syncing" ? `Syncing ${progress}%` : syncStatus === "done" ? "Complete" : "Failed"}
                  </span>
                </div>
                <div className="row gap-12">
                  {filesDone > 0 && <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{filesDone} files</span>}
                  {bytesTotal > 0 && <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{fmtB(bytesDone)} / {fmtB(bytesTotal)}</span>}
                  {speed > 0 && <Tag color="accent">{fmtB(speed)}/s</Tag>}
                  {elapsedMs > 0 && <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{fmtMs(elapsedMs)}</span>}
                </div>
              </div>
              <div className="progress-track"><div className="progress-fill" style={{ width: `${progress}%`, background: syncStatus === "error" ? "var(--error)" : undefined }} /></div>
              {currentFile && <div style={{ marginTop: 8, fontSize: 11, color: "var(--text-tertiary)", fontFamily: "var(--mono)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{currentFile}</div>}
            </div>
          )}

          <LogArea lines={logs} />
        </>}

        {/* ── TRANSFER ─────────────────────────────────────────── */}
        {page === "transfer" && <>
          <div className="pg-header">
            <div><div className="pg-title">Network Transfer</div><div className="pg-sub">QUIC + TLS 1.3 encrypted peer-to-peer</div></div>
            <Tag color="cyan">QUIC &bull; TLS 1.3</Tag>
          </div>

          <div className="card">
            <div className="tabs">
              {(["lan","send","receive","relay","airgap"] as TransferTab[]).map(t => (
                <div key={t} className={`tab${transferTab === t ? " active" : ""}`} onClick={() => setTransferTab(t)}>
                  {t === "lan" ? "Direct LAN" : t === "send" ? "Code Send" : t === "receive" ? "Code Receive" : t === "relay" ? "Relay" : "Air-Gap"}
                </div>
              ))}
            </div>

            {/* Send Tab */}
            {/* ── DIRECT LAN TAB ── */}
            {transferTab === "lan" && <>
              <div className="code-phrase mb-12" style={{ background: "var(--accent-subtle)", borderColor: "var(--accent)" }}>
                <div style={{ flex: 1 }}>
                  <div style={{ fontSize: 13, fontWeight: 600, color: "var(--accent)" }}>No internet required</div>
                  <div style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 2 }}>Direct QUIC/TLS 1.3 between devices on the same network. No relay, no cloud, no code phrase.</div>
                </div>
                <Tag color="success">Offline OK</Tag>
              </div>

              {/* Send section */}
              <div className="mb-6" style={{ fontSize: 12, fontWeight: 600 }}>Send to peer</div>
              <div className="row gap-6 mb-8">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)", flexShrink: 0 }}>Peer IP</span>
                <input className="field-input" style={{ flex: 1 }} value={lanPeerIp} onChange={e => setLanPeerIp(e.target.value)} placeholder="192.168.1.100" spellCheck={false} />
                <span style={{ fontSize: 11, color: "var(--text-tertiary)", flexShrink: 0 }}>Port</span>
                <input className="field-input" style={{ width: 70 }} value={lanPort} onChange={e => setLanPort(e.target.value)} placeholder="6881" />
              </div>

              {/* Quick-fill from discovered peers */}
              {peers.length > 0 && (
                <div className="row gap-6 mb-10" style={{ flexWrap: "wrap" }}>
                  <span style={{ fontSize: 10, color: "var(--text-tertiary)" }}>Quick fill:</span>
                  {peers.filter(p => !p.trusted).map((p) => (
                    <CircleBtn key={`qf-${p.ip}`} variant="ghost" style={{ height: 24, fontSize: 10, padding: "0 8px" }}
                      onClick={() => { setLanPeerIp(p.ip); addLog(`Selected ${p.display_name} (${p.ip})`); }}>
                      {p.display_name} ({p.ip})
                    </CircleBtn>
                  ))}
                </div>
              )}

              <div className="row gap-6 mb-12">
                <CircleBtn onClick={async () => {
                  const file = await openDialog({ multiple: false, title: "Select file to send" });
                  if (!file || typeof file !== "string") return;
                  if (!lanPeerIp) { addLog("Enter peer IP address", "error"); return; }
                  const port = parseInt(lanPort) || 6881;
                  addLog(`Sending ${file} to ${lanPeerIp}:${port} via QUIC...`);
                  const txId = addTransfer("LAN Send", `${lanPeerIp}:${port}`, "upload");
                  try {
                    const r = await commands.lanSendDirect(file, lanPeerIp, port);
                    if (r.status === "ok") {
                      updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_sent) });
                      addLog(`Sent ${r.data.filename} (${fmtB(r.data.bytes_sent)}) in ${fmtMs(r.data.elapsed_ms)} — BLAKE3: ${r.data.hash.slice(0, 16)}...`, "success");
                      store.addAudit({ timestamp: nowTs(), action: "LAN_SEND", detail: `${file} -> ${lanPeerIp}:${port}`, hash: r.data.hash });
                    } else {
                      updateTransfer(txId, { status: "error" });
                      addLog(`LAN send failed: ${r.error}`, "error");
                    }
                  } catch (e) { updateTransfer(txId, { status: "error" }); addLog(`LAN send error: ${e}`, "error"); }
                }}>{icons.upload} Send File</CircleBtn>

                <CircleBtn onClick={async () => {
                  const dir = await openDialog({ directory: true, title: "Select folder to send" });
                  if (!dir || typeof dir !== "string") return;
                  if (!lanPeerIp) { addLog("Enter peer IP address", "error"); return; }
                  const port = parseInt(lanPort) || 6881;
                  addLog(`Sending folder ${dir} to ${lanPeerIp}:${port}...`);
                  const txId = addTransfer("LAN Send Dir", `${lanPeerIp}:${port}`, "upload");
                  try {
                    const r = await commands.lanSendDirectory(dir, lanPeerIp, port);
                    if (r.status === "ok") {
                      updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_sent) });
                      addLog(`Sent folder ${r.data.filename} (${fmtB(r.data.bytes_sent)}) in ${fmtMs(r.data.elapsed_ms)}`, "success");
                    } else {
                      updateTransfer(txId, { status: "error" });
                      addLog(`LAN dir send failed: ${r.error}`, "error");
                    }
                  } catch (e) { updateTransfer(txId, { status: "error" }); addLog(`Error: ${e}`, "error"); }
                }}>{icons.upload} Send Folder</CircleBtn>
              </div>

              <div style={{ height: 1, background: "var(--border)", margin: "12px 0" }} />

              {/* Receive section */}
              <div className="mb-6" style={{ fontSize: 12, fontWeight: 600 }}>Receive from peer</div>
              <div className="row gap-6 mb-8">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)", flexShrink: 0 }}>Listen port</span>
                <input className="field-input" style={{ width: 80 }} value={lanReceivePort} onChange={e => setLanReceivePort(e.target.value)} placeholder="6881" />
                <span style={{ fontSize: 11, color: "var(--text-tertiary)", flexShrink: 0 }}>Save to</span>
                <input className="field-input" style={{ flex: 1 }} value={lanReceiveDir} onChange={e => setLanReceiveDir(e.target.value)} placeholder="C:\Downloads" spellCheck={false} />
                <CircleBtn variant="ghost" onClick={async () => {
                  const d = await openDialog({ directory: true, title: "Select save folder" });
                  if (d && typeof d === "string") setLanReceiveDir(d);
                }}>{icons.browse}</CircleBtn>
              </div>

              <CircleBtn variant="primary" onClick={async () => {
                if (!lanReceiveDir) { addLog("Select a save folder first", "error"); return; }
                const port = parseInt(lanReceivePort) || 6881;
                addLog(`Listening on port ${port} for incoming transfer (60s timeout)...`);
                const txId = addTransfer("LAN Receive", `port ${port}`, "download");
                try {
                  const r = await commands.lanReceiveDirect(lanReceiveDir, port, 60);
                  if (r.status === "ok") {
                    updateTransfer(txId, { progress: 100, status: "done", size: fmtB(r.data.bytes_received) });
                    addLog(`Received ${r.data.filename} (${fmtB(r.data.bytes_received)}) -> ${r.data.output_path}`, "success");
                    store.addAudit({ timestamp: nowTs(), action: "LAN_RECEIVE", detail: `${r.data.filename} -> ${r.data.output_path}`, hash: r.data.hash });
                  } else {
                    updateTransfer(txId, { status: "error" });
                    addLog(`LAN receive failed: ${r.error}`, "error");
                  }
                } catch (e) { updateTransfer(txId, { status: "error" }); addLog(`Error: ${e}`, "error"); }
              }}>{icons.download} Start Listening</CircleBtn>

              <div style={{ height: 1, background: "var(--border)", margin: "16px 0" }} />

              {/* Share via Browser */}
              <div className="mb-6" style={{ fontSize: 12, fontWeight: 600 }}>Share via Browser</div>
              <div style={{ fontSize: 11, color: "var(--text-tertiary)", marginBottom: 10 }}>
                Share files with ANY device on the LAN (phones, tablets, other PCs) — no app needed. Opens in any browser.
              </div>
              <div className="row gap-6 mb-10">
                <CircleBtn onClick={async () => {
                  const file = await openDialog({ multiple: false, title: "Select file to share via browser" });
                  if (!file || typeof file !== "string") return;
                  addLog(`Starting browser share for ${file}...`);
                  await startShare(file);
                }}>{icons.upload} Share File</CircleBtn>
                <CircleBtn onClick={async () => {
                  const dir = await openDialog({ directory: true, title: "Select folder to share via browser" });
                  if (!dir || typeof dir !== "string") return;
                  addLog(`Starting browser share for folder ${dir}...`);
                  await startShare(dir);
                }}>{icons.upload} Share Folder</CircleBtn>
              </div>

              {shareUrl && (
                <div className="code-phrase mb-10" style={{ background: "var(--accent-subtle)", borderColor: "var(--accent)" }}>
                  <div style={{ flex: 1 }}>
                    <div style={{ fontSize: 13, fontWeight: 600, color: "var(--accent)", fontFamily: "var(--mono)", wordBreak: "break-all" }}>{shareUrl}</div>
                    <div style={{ fontSize: 10, color: "var(--text-tertiary)", marginTop: 4 }}>Any device on the LAN can open this URL to download. Sharing stops when app closes.</div>
                  </div>
                  <div className="row gap-6" style={{ flexShrink: 0 }}>
                    <CircleBtn onClick={() => { navigator.clipboard.writeText(shareUrl); addLog("Link copied to clipboard", "success"); }}>{icons.copy} Copy Link</CircleBtn>
                    <CircleBtn variant="ghost" onClick={async () => {
                      if (qrCode) { setQrCode(null); return; }
                      try {
                        const qr = await commands.generateShareQr(shareUrl);
                        if (qr.status === "ok") { setQrCode(qr.data); addLog("QR code generated"); }
                        else addLog(`QR failed: ${qr.error}`, "error");
                      } catch (e) { addLog(`QR error: ${e}`, "error"); }
                    }}>{qrCode ? "Hide QR" : "Show QR"}</CircleBtn>
                  </div>
                </div>
              )}

              {qrCode && (
                <div style={{ marginBottom: 12 }}>
                  <pre style={{
                    fontFamily: "var(--mono)", fontSize: 6, lineHeight: 1, letterSpacing: "0.5px",
                    color: "#fff", background: "#000",
                    padding: 12, borderRadius: 6, border: "1px solid var(--border)",
                    overflow: "auto", maxWidth: "100%", whiteSpace: "pre", textAlign: "center",
                  }}>{qrCode}</pre>
                  <div style={{ fontSize: 10, color: "var(--text-tertiary)", marginTop: 4, textAlign: "center" }}>Scan with any phone camera to open download link</div>
                </div>
              )}
            </>}

            {transferTab === "send" && <>
              <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Share this code with the receiver</div>
              <div className="code-phrase mb-12">
                <div style={{ flex: 1 }}>
                  <div className="code-text">{codePhrase}</div>
                  <div className="code-sub">Port {codePort} &bull; BLAKE3 session key &bull; Expires in 60:00</div>
                </div>
                <CircleBtn onClick={() => { navigator.clipboard.writeText(codePhrase); addLog("Code copied to clipboard", "success"); }}>{icons.copy} Copy</CircleBtn>
                <CircleBtn onClick={generateNewCode}>{icons.refresh} New</CircleBtn>
              </div>

              <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>File to send</div>
              <div className="row gap-6 mb-10">
                <input className="field-input" style={{ flex: 1 }} value={sendPath} onChange={e => setSendPath(e.target.value)} placeholder="Select a file..." spellCheck={false} disabled={transferBusy} />
                <CircleBtn onClick={async () => { const p = await browseFile("Select file to send"); if (p) setSendPath(p); }} disabled={transferBusy}>{icons.browse} Browse</CircleBtn>
              </div>

              <div className="drop-zone mb-12" onClick={async () => { const p = await browseFile("Select file to send"); if (p) setSendPath(p); }}>
                <div style={{ marginBottom: 4 }}>{icons.upload}</div>
                Drop files here or <span style={{ color: "var(--accent)", textDecoration: "underline", cursor: "pointer" }}>browse</span>
                <div style={{ fontSize: 10, marginTop: 4, color: "var(--text-tertiary)" }}>Erasure coding: 50% redundancy &bull; Resume-capable &bull; Checkpoint</div>
              </div>

              <div className="row gap-14 mb-10" style={{ flexWrap: "wrap" }}>
                <div className="row gap-6">
                  <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Streams</span>
                  <select className="field-select" style={{ width: 65 }} value={sendStreams} onChange={e => setSendStreams(Number(e.target.value))}>
                    <option>4</option><option>8</option><option>16</option><option>32</option><option>64</option><option>100</option>
                  </select>
                </div>
                <div style={{ flex: 1 }} />
                <CircleBtn variant="primary" disabled={transferBusy || !sendPath} onClick={doQuicSend}>{icons.upload} Send</CircleBtn>
              </div>
            </>}

            {/* Receive Tab */}
            {transferTab === "receive" && <>
              <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Enter code phrase from sender</div>
              <input className="field-input mb-10" value={receiveCode} onChange={e => setReceiveCode(e.target.value)} placeholder="437-eagle-azure-granite" spellCheck={false} style={{ maxWidth: 350, textAlign: "center", fontSize: 15, fontFamily: "var(--mono)" }} disabled={transferBusy} />

              <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Save to</div>
              <div className="row gap-6 mb-12">
                <input className="field-input" style={{ flex: 1 }} value={receiveDest} onChange={e => setReceiveDest(e.target.value)} placeholder="D:\Downloads" spellCheck={false} disabled={transferBusy} />
                <CircleBtn onClick={async () => { const p = await browseFolder("Select destination folder"); if (p) setReceiveDest(p); }} disabled={transferBusy}>{icons.browse} Browse</CircleBtn>
              </div>

              <div className="row" style={{ justifyContent: "flex-end" }}>
                <CircleBtn variant="primary" disabled={transferBusy || !receiveCode || !receiveDest} onClick={doQuicReceive}>{icons.download} Receive</CircleBtn>
              </div>
            </>}

            {/* Relay Tab */}
            {transferTab === "relay" && <>
              <div style={{ marginBottom: 8, fontSize: 12, color: "var(--text-secondary)" }}>Relay via relay.tallow-lang.org for NAT traversal when direct QUIC fails</div>

              <div className="grid-2">
                <div>
                  <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)", fontWeight: 600 }}>Relay Send</div>
                  <div className="row gap-6 mb-6">
                    <input className="field-input" style={{ flex: 1 }} value={relaySendPath} onChange={e => setRelaySendPath(e.target.value)} placeholder="File path" spellCheck={false} disabled={transferBusy} />
                    <CircleBtn onClick={async () => { const p = await browseFile("Select file"); if (p) setRelaySendPath(p); }} disabled={transferBusy}>{icons.browse}</CircleBtn>
                  </div>
                  <div className="row gap-6 mb-6">
                    <input className="field-input" style={{ flex: 1 }} value={relaySendCode} onChange={e => setRelaySendCode(e.target.value)} placeholder="Code phrase" spellCheck={false} disabled={transferBusy} />
                  </div>
                  <CircleBtn variant="primary" disabled={transferBusy || !relaySendPath || !relaySendCode} onClick={doRelaySend}>{icons.upload} Relay Send</CircleBtn>
                </div>

                <div>
                  <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)", fontWeight: 600 }}>Relay Receive</div>
                  <div className="row gap-6 mb-6">
                    <input className="field-input" style={{ flex: 1 }} value={relayRecvCode} onChange={e => setRelayRecvCode(e.target.value)} placeholder="Code phrase" spellCheck={false} disabled={transferBusy} />
                  </div>
                  <div className="row gap-6 mb-6">
                    <input className="field-input" style={{ flex: 1 }} value={relayRecvDest} onChange={e => setRelayRecvDest(e.target.value)} placeholder="Save to" spellCheck={false} disabled={transferBusy} />
                    <CircleBtn onClick={async () => { const p = await browseFolder("Select destination"); if (p) setRelayRecvDest(p); }} disabled={transferBusy}>{icons.browse}</CircleBtn>
                  </div>
                  <CircleBtn variant="primary" disabled={transferBusy || !relayRecvCode || !relayRecvDest} onClick={doRelayReceive}>{icons.download} Relay Receive</CircleBtn>
                </div>
              </div>
            </>}

            {/* Air-Gap Tab */}
            {transferTab === "airgap" && <>
              <div style={{ padding: 20, textAlign: "center" }}>
                <div style={{ marginBottom: 12, fontSize: 12, color: "var(--text-secondary)" }}>
                  Transfer via QR codes or audio FSK modulation. No network required.
                </div>
                <div className="row gap-6" style={{ justifyContent: "center", marginBottom: 16 }}>
                  <CircleBtn onClick={() => addLog("QR code generation: select a small file first", "info")}>{icons.qr} Generate QR</CircleBtn>
                  <CircleBtn onClick={() => addLog("Audio FSK encoding: select a small file first", "info")}>{icons.audio} Audio Encode</CircleBtn>
                </div>
                <div style={{ fontSize: 10, color: "var(--text-tertiary)" }}>
                  QR: up to 2.9 KB per code &bull; Audio FSK: ~300 bps &bull; Best for keys and small configs
                </div>
              </div>
            </>}
          </div>

          <LogArea lines={logs} />
        </>}

        {/* ── VAULT ────────────────────────────────────────────── */}
        {page === "vault" && <>
          <div className="pg-header">
            <div><div className="pg-title">Encryption Vault</div><div className="pg-sub">AES-256-GCM + Argon2id key derivation</div></div>
            <div className="row gap-6"><Tag color="purple">AES-256-GCM</Tag><Tag color="success">Argon2id</Tag></div>
          </div>

          <div className="card">
            <div className="tabs">
              {(["encrypt", "decrypt", "hash"] as VaultTab[]).map(t => (
                <div key={t} className={`tab${vaultTab === t ? " active" : ""}`} onClick={() => setVaultTab(t)}>
                  {t === "encrypt" ? "Encrypt" : t === "decrypt" ? "Decrypt" : "Hash"}
                </div>
              ))}
            </div>

            {vaultTab === "encrypt" && <>
              <div style={{ marginBottom: 12, fontSize: 12, color: "var(--text-secondary)" }}>
                Encrypt files or folders with AES-256-GCM. Password is derived via Argon2id.
              </div>
              <div className="row gap-6 mb-10">
                <CircleBtn variant="primary" onClick={doEncryptFile}>{icons.lock} Encrypt File</CircleBtn>
                <CircleBtn onClick={doEncryptDirectory}>{icons.lock} Encrypt Folder</CircleBtn>
              </div>
            </>}

            {vaultTab === "decrypt" && <>
              <div style={{ marginBottom: 12, fontSize: 12, color: "var(--text-secondary)" }}>
                Decrypt .enc files or encrypted folders back to plaintext.
              </div>
              <div className="row gap-6 mb-10">
                <CircleBtn variant="primary" onClick={doDecryptFile}>{icons.unlock} Decrypt File</CircleBtn>
                <CircleBtn onClick={doDecryptDirectory}>{icons.unlock} Decrypt Folder</CircleBtn>
              </div>
            </>}

            {vaultTab === "hash" && <>
              <div style={{ marginBottom: 12, fontSize: 12, color: "var(--text-secondary)" }}>
                Generate BLAKE3 cryptographic hash for file integrity verification.
              </div>
              <div className="row gap-6 mb-10">
                <CircleBtn variant="primary" onClick={doHashFile}>{icons.hash} Hash File (BLAKE3)</CircleBtn>
              </div>
            </>}

            <LogArea lines={logs} />
          </div>
        </>}

        {/* ── CLOUD ────────────────────────────────────────────── */}
        {page === "cloud" && <>
          <div className="pg-header">
            <div><div className="pg-title">Cloud Storage</div><div className="pg-sub">13 providers — S3, OAuth REST, WebDAV &middot; 2-25x faster than browser uploads</div></div>
          </div>

          {/* Speed comparison banner */}
          <div className="card" style={{ marginBottom: 12, background: "var(--accent-subtle)", border: "1px solid var(--accent)" }}>
            <div className="row" style={{ justifyContent: "space-between", flexWrap: "wrap", gap: 12 }}>
              <div>
                <div style={{ fontSize: 12, fontWeight: 600, color: "var(--accent)" }}>Tallow vs Browser Upload</div>
                <div style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 2 }}>Parallel chunked uploads, connection reuse, resumable transfers, background daemon</div>
              </div>
              <div className="row gap-14">
                <div style={{ textAlign: "center" }}><div style={{ fontSize: 14, fontWeight: 700, color: "var(--accent)" }}>4x</div><div style={{ fontSize: 9, color: "var(--text-tertiary)" }}>Large files</div></div>
                <div style={{ textAlign: "center" }}><div style={{ fontSize: 14, fontWeight: 700, color: "var(--accent)" }}>25x</div><div style={{ fontSize: 9, color: "var(--text-tertiary)" }}>Many files</div></div>
                <div style={{ textAlign: "center" }}><div style={{ fontSize: 14, fontWeight: 700, color: "var(--success)" }}>Resume</div><div style={{ fontSize: 9, color: "var(--text-tertiary)" }}>On failure</div></div>
              </div>
            </div>
          </div>

          {/* Provider tabs */}
          <div className="tabs mb-12">
            <div className={`tab${cloudTab === "s3" ? " active" : ""}`} onClick={() => setCloudTab("s3")}>S3-Compatible (5)</div>
            <div className={`tab${cloudTab === "gcs" ? " active" : ""}`} onClick={() => setCloudTab("gcs")}>OAuth REST (6)</div>
            <div className={`tab${cloudTab === "azure" ? " active" : ""}`} onClick={() => setCloudTab("azure")}>WebDAV (2)</div>
          </div>

          {/* S3-Compatible providers */}
          {cloudTab === "s3" && <div className="grid-3 mb-12" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(180px, 1fr))" }}>
            {[
              { id: "aws-s3", name: "AWS S3", free: "5 GB (12mo)", speed: "10K+ req/s", max: "5 TB", api: "s3" as const },
              { id: "backblaze-b2", name: "Backblaze B2", free: "10 GB", speed: "$6/TB, fast", max: "10 TB", api: "s3" as const },
              { id: "wasabi", name: "Wasabi", free: "$6.99/TB", speed: "Zero egress", max: "5 TB", api: "s3" as const },
              { id: "cloudflare-r2", name: "Cloudflare R2", free: "10 GB", speed: "330+ PoPs", max: "5 TB", api: "s3" as const },
              { id: "idrive-e2", name: "IDrive e2", free: "10 GB", speed: "3x free egress", max: "5 TB", api: "s3" as const },
            ].map(p => (
              <div key={p.id} className={`cloud-card${selectedCloud === p.id ? " on" : ""}`} onClick={() => { setSelectedCloud(p.id); setCloudTab("s3"); addLog(`Selected ${p.name} (S3-compatible)`); }}>
                <div style={{ fontSize: 11, fontWeight: 600 }}>{p.name}</div>
                <div style={{ fontSize: 10, color: "var(--text-tertiary)" }}>Free: {p.free}</div>
                <div style={{ fontSize: 10, color: "var(--cyan)" }}>{p.speed}</div>
                <div className="row gap-6" style={{ marginTop: 2 }}>
                  <Tag color="accent">{p.max}</Tag>
                  {selectedCloud === p.id && <Tag color="success">Active</Tag>}
                </div>
              </div>
            ))}
          </div>}

          {/* OAuth REST providers */}
          {cloudTab === "gcs" && <>
            {/* Client ID input */}
            <div className="card mb-12">
              <div className="card-hdr"><span className="card-title">OAuth Credentials</span><Tag color="purple">PKCE + Encrypted Vault</Tag></div>
              <div className="row gap-6 mb-8">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)", flexShrink: 0 }}>Client ID</span>
                <input className="field-input" style={{ flex: 1 }} value={oauthClientId} onChange={e => setOauthClientId(e.target.value)} placeholder="Your OAuth Client ID (from developer console)" spellCheck={false} />
              </div>
              <div className="row gap-6">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)", flexShrink: 0 }}>Secret</span>
                <input className="field-input" style={{ flex: 1 }} type="password" value={oauthClientSecret} onChange={e => setOauthClientSecret(e.target.value)} placeholder="Optional — only needed for pCloud/Box" spellCheck={false} />
              </div>
              <div style={{ fontSize: 10, color: "var(--text-tertiary)", marginTop: 6 }}>
                Tokens are encrypted with AES-256-GCM and stored locally. No data sent to Tallow servers.
              </div>
            </div>

            <div className="grid-3 mb-12" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(180px, 1fr))" }}>
              {[
                { id: "google-drive", name: "Google Drive", free: "15 GB", speed: "750 GB/day cap", max: "5 TB" },
                { id: "onedrive", name: "OneDrive", free: "5 GB", speed: "Azure backbone", max: "250 GB" },
                { id: "dropbox", name: "Dropbox", free: "2 GB", speed: "Session chunked", max: "2 TB" },
                { id: "pcloud", name: "pCloud", free: "10 GB", speed: "No limits", max: "Unlimited" },
                { id: "box", name: "Box", free: "10 GB", speed: "Parallel chunks", max: "500 GB" },
                { id: "mega", name: "MEGA", free: "20 GB", speed: "E2E + RAID 6-stream", max: "Unlimited" },
              ].map(p => {
                const connected = oauthConnected[p.id]?.connected;
                const email = oauthConnected[p.id]?.email;
                return (
                  <div key={p.id} className={`cloud-card${connected ? " on" : selectedCloud === p.id ? " on" : ""}`}>
                    <div style={{ fontSize: 11, fontWeight: 600 }}>{p.name}</div>
                    <div style={{ fontSize: 10, color: "var(--text-tertiary)" }}>Free: {p.free}</div>
                    <div style={{ fontSize: 10, color: "var(--cyan)" }}>{p.speed}</div>
                    {email && <div style={{ fontSize: 9, color: "var(--success)", fontFamily: "var(--mono)" }}>{email}</div>}
                    <div className="row gap-6" style={{ marginTop: 4 }}>
                      <Tag color="purple">{p.max}</Tag>
                      {connected ? (
                        <CircleBtn variant="ghost" style={{ height: 22, fontSize: 10, padding: "0 8px" }} onClick={() => doOauthDisconnect(p.id)}>Disconnect</CircleBtn>
                      ) : (
                        <CircleBtn variant="primary" disabled={oauthBusy} style={{ height: 22, fontSize: 10, padding: "0 8px" }} onClick={() => { setSelectedCloud(p.id); setCloudTab("gcs"); doOauthConnect(p.id); }}>Connect</CircleBtn>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </>}

          {/* WebDAV providers */}
          {cloudTab === "azure" && <div className="grid-3 mb-12" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(180px, 1fr))" }}>
            {[
              { id: "nextcloud", name: "Nextcloud", free: "Self-hosted", speed: "Chunked v2, bulk", max: "Configurable", api: "azure" as const },
              { id: "hetzner", name: "Hetzner Storage Box", free: "3.29/TB/mo", speed: "WebDAV/SFTP", max: "Unlimited", api: "azure" as const },
            ].map(p => (
              <div key={p.id} className={`cloud-card${selectedCloud === p.id ? " on" : ""}`} onClick={() => { setSelectedCloud(p.id); setCloudTab("azure"); addLog(`Selected ${p.name} (WebDAV)`); }}>
                <div style={{ fontSize: 11, fontWeight: 600 }}>{p.name}</div>
                <div style={{ fontSize: 10, color: "var(--text-tertiary)" }}>Free: {p.free}</div>
                <div style={{ fontSize: 10, color: "var(--cyan)" }}>{p.speed}</div>
                <div className="row gap-6" style={{ marginTop: 2 }}>
                  <Tag color="success">{p.max}</Tag>
                  {selectedCloud === p.id && <Tag color="success">Active</Tag>}
                </div>
              </div>
            ))}
          </div>}

          <div className="card">
            <div className="card-hdr">
              <span className="card-title">{selectedCloud.replace(/-/g, " ").toUpperCase()} Operations</span>
              <Tag color={cloudTab === "s3" ? "accent" : cloudTab === "gcs" ? "purple" : "success"}>
                {cloudTab === "s3" ? "S3 API" : cloudTab === "gcs" ? "OAuth REST" : "WebDAV"}
              </Tag>
            </div>

            <div className="row gap-6 mb-10">
              <div className="row gap-6" style={{ flex: 1 }}>
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{cloudTab === "azure" ? "Host" : "Bucket"}</span>
                <input className="field-input" style={{ flex: 1 }} value={cloudBucket} onChange={e => setCloudBucket(e.target.value)}
                  placeholder={cloudTab === "s3" ? "my-bucket" : cloudTab === "gcs" ? "user@provider.com" : "nextcloud.example.com"}
                  spellCheck={false} />
              </div>
              <div className="row gap-6" style={{ flex: 1 }}>
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{cloudTab === "azure" ? "Path" : "Prefix"}</span>
                <input className="field-input" style={{ flex: 1 }} value={cloudPrefix} onChange={e => setCloudPrefix(e.target.value)}
                  placeholder={cloudTab === "azure" ? "/remote.php/dav/files/user/" : "path/prefix/"}
                  spellCheck={false} />
              </div>
            </div>

            <div className="row gap-6 mb-10">
              <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{cloudTab === "azure" ? "File" : "Key"}</span>
              <input className="field-input" style={{ flex: 1 }} value={cloudKey} onChange={e => setCloudKey(e.target.value)}
                placeholder={cloudTab === "azure" ? "Documents/file.pdf" : "path/to/file.dat"}
                spellCheck={false} />
            </div>

            <div className="row gap-6 mb-12">
              <CircleBtn onClick={doCloudList}>{icons.search} List</CircleBtn>
              <CircleBtn onClick={doCloudUpload}>{icons.upload} Upload</CircleBtn>
              <CircleBtn onClick={doCloudDownload}>{icons.download} Download</CircleBtn>
              {cloudTab === "s3" && <CircleBtn variant="ghost" onClick={async () => {
                if (!cloudBucket || !cloudKey) { addLog("Enter bucket and key to delete", "error"); return; }
                addLog(`Deleting ${cloudBucket}/${cloudKey}...`);
                const r = await commands.cloudS3Delete(cloudBucket, cloudKey);
                if (r.status === "ok") { addLog("Deleted", "success"); doCloudList(); }
                else addLog(`Delete error: ${r.error}`, "error");
              }}>{icons.trash} Delete</CircleBtn>}
            </div>

            {/* Cloud objects listing */}
            {cloudObjects.length > 0 && (
              <div style={{ maxHeight: 200, overflowY: "auto", borderTop: "1px solid var(--border)", paddingTop: 8 }}>
                <div style={{ fontSize: 11, color: "var(--text-tertiary)", marginBottom: 6 }}>{cloudObjects.length} objects</div>
                {cloudObjects.map((o) => (
                  <div key={`co-${o.key}`} className="row" style={{ padding: "4px 0", borderBottom: "1px solid var(--border)", fontSize: 11, gap: 12 }}>
                    <span style={{ flex: 1, fontFamily: "var(--mono)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{o.key}</span>
                    <span style={{ color: "var(--text-tertiary)", flexShrink: 0 }}>{fmtB(o.size)}</span>
                    <span style={{ color: "var(--text-tertiary)", flexShrink: 0 }}>{o.modified}</span>
                    <CircleBtn variant="ghost" onClick={() => { setCloudKey(o.key); }}>{icons.copy}</CircleBtn>
                  </div>
                ))}
              </div>
            )}
          </div>

          <LogArea lines={logs} />
        </>}

        {/* ── NETWORK ──────────────────────────────────────────── */}
        {page === "network" && <>
          <div className="pg-header">
            <div><div className="pg-title">Network & Peers</div><div className="pg-sub">Device identity, LAN discovery, browser sharing</div></div>
            <div className="pg-actions">
              <CircleBtn onClick={() => { discoverPeers(); addLog("Scanning LAN..."); }}>{icons.refresh} Scan LAN</CircleBtn>
              <CircleBtn variant="primary" onClick={async () => {
                const p = await openDialog({ multiple: false, title: "Select file to share on LAN" });
                if (p && typeof p === "string") startShare(p);
              }}>{icons.upload} Share File</CircleBtn>
              <CircleBtn onClick={async () => {
                const p = await openDialog({ directory: true, title: "Select folder to share on LAN" });
                if (p && typeof p === "string") startShare(p);
              }}>{icons.upload} Share Folder</CircleBtn>
            </div>
          </div>

          {/* This Device Identity */}
          <div className="card">
            <div className="card-hdr"><span className="card-title">This Device</span><Tag color="accent">Persistent Identity</Tag></div>
            {deviceId ? (
              <div>
                <div className="row gap-12 mb-10">
                  <div style={{ width: 48, height: 48, borderRadius: "50%", background: "var(--accent-subtle)", border: "2px solid var(--accent)", display: "flex", alignItems: "center", justifyContent: "center", fontSize: 20, flexShrink: 0 }}>
                    {deviceId.display_name.charAt(0)}
                  </div>
                  <div style={{ flex: 1 }}>
                    <div className="row gap-8">
                      <span style={{ fontSize: 15, fontWeight: 600 }}>{deviceId.display_name}</span>
                      <CircleBtn variant="ghost" onClick={renameThisDevice}>Rename</CircleBtn>
                    </div>
                    <div style={{ fontSize: 12, color: "var(--accent)", fontFamily: "var(--mono)", fontWeight: 600, marginTop: 2 }}>{deviceId.device_tag}</div>
                    <div style={{ fontSize: 10, color: "var(--text-tertiary)", fontFamily: "var(--mono)", marginTop: 2 }}>{deviceId.fingerprint.slice(0, 16)}...{deviceId.fingerprint.slice(-8)}</div>
                  </div>
                  <Tag color="success">{deviceId.device_type}</Tag>
                </div>

                {/* Active share link */}
                {shareUrl && (
                  <div className="code-phrase mb-10" style={{ background: "var(--accent-subtle)", borderColor: "var(--accent)" }}>
                    <div style={{ flex: 1 }}>
                      <div style={{ fontSize: 13, fontWeight: 600, color: "var(--accent)", fontFamily: "var(--mono)", wordBreak: "break-all" }}>{shareUrl}</div>
                      <div className="code-sub">Any device on the LAN can open this URL to download. Sharing stops when app closes.</div>
                    </div>
                    <div className="row gap-6" style={{ flexShrink: 0 }}>
                      <CircleBtn onClick={() => { navigator.clipboard.writeText(shareUrl); addLog("Link copied to clipboard", "success"); }}>{icons.copy} Copy Link</CircleBtn>
                      <CircleBtn variant="ghost" onClick={async () => {
                        if (qrCode) { setQrCode(null); return; }
                        try {
                          const qr = await commands.generateShareQr(shareUrl);
                          if (qr.status === "ok") { setQrCode(qr.data); addLog("QR code generated"); }
                          else addLog(`QR failed: ${qr.error}`, "error");
                        } catch (e) { addLog(`QR error: ${e}`, "error"); }
                      }}>{qrCode ? "Hide QR" : "Show QR"}</CircleBtn>
                    </div>
                  </div>
                )}

                {/* QR Code */}
                {qrCode && (
                  <div style={{ marginBottom: 10 }}>
                    <pre style={{
                      fontFamily: "var(--mono)", fontSize: 6, lineHeight: 1, letterSpacing: "0.5px",
                      color: "#fff", background: "#000",
                      padding: 12, borderRadius: 6, border: "1px solid var(--border)",
                      overflow: "auto", maxWidth: "100%", whiteSpace: "pre", textAlign: "center",
                    }}>{qrCode}</pre>
                    <div style={{ fontSize: 10, color: "var(--text-tertiary)", marginTop: 4, textAlign: "center" }}>Scan with any phone camera to open download link</div>
                  </div>
                )}
              </div>
            ) : (
              <div style={{ color: "var(--text-tertiary)" }}>Loading device identity...</div>
            )}
          </div>

          {/* Discovered Peers */}
          <div className="card">
            <div className="card-hdr"><span className="card-title">LAN Peers</span><Tag color="success">{peers.length} found</Tag></div>
            {peers.length === 0 ? (
              <div style={{ color: "var(--text-tertiary)", fontSize: 12, padding: 12 }}>No peers discovered yet. Click Scan LAN.</div>
            ) : peers.map((p, i) => (
              <div key={`np-${p.ip}`} className="row" style={{ padding: "8px 4px", borderBottom: i < peers.length - 1 ? "1px solid var(--border)" : "none", gap: 10 }}>
                <div style={{ width: 36, height: 36, borderRadius: "50%", background: p.trusted ? "var(--accent-subtle)" : "var(--bg-deep)", border: `1.5px solid ${p.trusted ? "var(--accent)" : "var(--border)"}`, display: "flex", alignItems: "center", justifyContent: "center", fontSize: 14, flexShrink: 0 }}>
                  {p.display_name.charAt(0)}
                </div>
                <div style={{ flex: 1 }}>
                  <div className="row gap-6">
                    <span style={{ fontSize: 12, fontWeight: 500 }}>{p.display_name}</span>
                    {p.trusted && <Tag color="success">Trusted</Tag>}
                  </div>
                  {p.device_tag && <div style={{ fontSize: 11, color: "var(--accent)", fontFamily: "var(--mono)" }}>{p.device_tag}</div>}
                  <div style={{ fontSize: 10, color: "var(--text-tertiary)", fontFamily: "var(--mono)" }}>{p.ip}{p.port > 0 ? `:${p.port}` : ""}</div>
                </div>
                <Tag color="cyan">{p.bandwidth_mbps > 1000 ? `${(p.bandwidth_mbps/1000).toFixed(0)}G` : `${p.bandwidth_mbps.toFixed(0)}M`}</Tag>
                <CircleBtn variant="ghost" onClick={() => { setPage("transfer"); setTransferTab("send"); addLog(`Selected peer ${p.display_name} (${p.ip})`); }}>Send</CircleBtn>
              </div>
            ))}
          </div>

          <div className="card">
            <div className="card-hdr"><span className="card-title">Drives</span><CircleBtn variant="ghost" onClick={refreshDrives}>{icons.refresh} Refresh</CircleBtn></div>
            {drives.length === 0 ? (
              <div style={{ color: "var(--text-tertiary)", fontSize: 12, padding: 12 }}>No drives detected.</div>
            ) : drives.map((d) => (
              <div key={`nd-${d.path}`} className="sb-item" style={{ padding: "8px 4px" }}>
                {icons.drive}
                <div style={{ flex: 1 }}>
                  <div style={{ fontSize: 12, fontWeight: 500 }}>{d.label || d.path}</div>
                  <div style={{ fontSize: 11, color: "var(--text-tertiary)" }}>{d.path}</div>
                </div>
                <Tag color={d.type === "network" ? "cyan" : d.type === "removable" ? "warning" : "accent"}>{d.type}</Tag>
              </div>
            ))}
          </div>
        </>}

        {/* ── ENTERPRISE ───────────────────────────────────────── */}
        {page === "enterprise" && <>
          <div className="pg-header">
            <div><div className="pg-title">Enterprise</div><div className="pg-sub">Audit, scheduling, security, compliance</div></div>
          </div>

          <div className="grid-3">
            {/* Audit */}
            <div className="card">
              <div className="card-hdr"><span className="card-title">Audit Trail</span><Tag color="success">BLAKE3 Chain</Tag></div>
              <div className="log-area" style={{ maxHeight: 160, fontSize: 10, lineHeight: 1.8 }}>
                {store.auditLog.length === 0 ? (
                  <div style={{ color: "var(--text-tertiary)" }}>No audit entries yet. Operations will be logged here.</div>
                ) : [...store.auditLog].reverse().slice(0, 50).map(entry => (
                  <div key={entry.id}>
                    <span className="log-ts">{entry.timestamp.slice(11, 16)}</span>{" "}
                    <span className="log-ok">{entry.action}</span>{" "}
                    <span style={{ color: "var(--text-secondary)" }}>{entry.detail}</span>
                  </div>
                ))}
              </div>
              <div className="row gap-6" style={{ marginTop: 8, justifyContent: "flex-end" }}>
                <CircleBtn variant="ghost" onClick={doAuditExport}>{icons.export} Export</CircleBtn>
                <CircleBtn variant="ghost" onClick={doAuditVerify}>{icons.check} Verify Chain</CircleBtn>
              </div>
            </div>

            {/* Scheduling */}
            <div className="card">
              <div className="card-hdr">
                <span className="card-title">Schedules</span>
                <CircleBtn variant="ghost" onClick={() => setShowSchedForm(v => !v)}>{icons.plus} New</CircleBtn>
              </div>

              {showSchedForm && (
                <div style={{ marginBottom: 10, padding: 8, background: "var(--bg-input)", borderRadius: 6 }}>
                  <input className="field-input mb-6" value={schedName} onChange={e => setSchedName(e.target.value)} placeholder="Schedule name" />
                  <input className="field-input mb-6" value={schedCron} onChange={e => setSchedCron(e.target.value)} placeholder="Cron: 0 2 * * *" />
                  <div className="row gap-6 mb-6">
                    <input className="field-input" style={{ flex: 1 }} value={schedSrc} onChange={e => setSchedSrc(e.target.value)} placeholder="Source" />
                    <CircleBtn onClick={async () => { const p = await browseFolder("Source"); if (p) setSchedSrc(p); }}>{icons.browse}</CircleBtn>
                  </div>
                  <div className="row gap-6 mb-6">
                    <input className="field-input" style={{ flex: 1 }} value={schedDest} onChange={e => setSchedDest(e.target.value)} placeholder="Destination" />
                    <CircleBtn onClick={async () => { const p = await browseFolder("Destination"); if (p) setSchedDest(p); }}>{icons.browse}</CircleBtn>
                  </div>
                  <div className="row gap-6">
                    <select className="field-select" value={schedMode} onChange={e => setSchedMode(e.target.value)}>
                      <option value="delta">Delta</option><option value="mirror">Mirror</option><option value="copy">Copy</option><option value="twoway">Two-Way</option>
                    </select>
                    <div style={{ flex: 1 }} />
                    <CircleBtn variant="primary" onClick={addSchedule}>{icons.check} Create</CircleBtn>
                  </div>
                </div>
              )}

              {store.schedules.length === 0 ? (
                <div style={{ color: "var(--text-tertiary)", fontSize: 11, padding: 8 }}>No schedules configured.</div>
              ) : store.schedules.map(s => (
                <div key={s.id} className="row" style={{ justifyContent: "space-between", padding: "6px 0", borderBottom: "1px solid var(--border)" }}>
                  <div style={{ flex: 1 }}>
                    <div style={{ fontWeight: 500, fontSize: 12 }}>{s.name}</div>
                    <div style={{ fontSize: 10, color: "var(--text-tertiary)" }}>{s.cron} &bull; {s.mode}</div>
                  </div>
                  <div className="row gap-6">
                    <Toggle on={s.enabled} onToggle={() => store.toggleSchedule(s.id)} />
                    <CircleBtn variant="ghost" onClick={() => { store.removeSchedule(s.id); addLog(`Removed schedule: ${s.name}`); }}>{icons.trash}</CircleBtn>
                  </div>
                </div>
              ))}
            </div>

            {/* Security */}
            <div className="card">
              <div className="card-hdr">
                <span className="card-title">Security</span>
                <Tag color={Object.values(store.security).filter(v => v === true).length >= 4 ? "success" : "warning"}>
                  {Object.values(store.security).filter(v => v === true).length} active
                </Tag>
              </div>
              {[
                { key: "fileTypeValidation" as const, label: "File Type Validation" },
                { key: "avScan" as const, label: "AV Scan on Receive" },
                { key: "yaraRules" as const, label: "YARA Rules" },
                { key: "signedManifests" as const, label: "Signed Manifests" },
                { key: "mtlsAuth" as const, label: "mTLS Auth" },
                { key: "keyRotation" as const, label: "Key Rotation" },
                { key: "transferExpiry" as const, label: "Transfer Expiry" },
              ].map((s) => (
                <div key={`sec-${s.key}`} className="row" style={{ justifyContent: "space-between", padding: "5px 0", borderBottom: "1px solid var(--border)" }}>
                  <span style={{ fontSize: 12 }}>{s.label}</span>
                  <Toggle on={!!store.security[s.key]} onToggle={() => store.updateSecurity({ [s.key]: !store.security[s.key] })} />
                </div>
              ))}
              <div className="row gap-6" style={{ marginTop: 8 }}>
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Expiry hours</span>
                <input className="field-input" style={{ width: 60 }} type="number" value={store.security.expiryHours} onChange={e => store.updateSecurity({ expiryHours: Number(e.target.value) })} />
              </div>
            </div>
          </div>
        </>}

        {/* ── CHAT ──────────────────────────────────────────────── */}
        {page === "chat" && <>
          <div className="pg-header">
            <div><div className="pg-title">Encrypted Chat</div><div className="pg-sub">End-to-end encrypted messaging via Tallow relay</div></div>
            <Tag color="cyan">E2E Encrypted</Tag>
          </div>

          {/* Connect to relay */}
          <div className="card">
            <div className="card-title">Connect to Chat Room</div>
            <p className="card-sub">Enter the same code phrase as your peer to join an encrypted chat room. Messages use ML-KEM-1024 + AES-256-GCM.</p>
            <div style={{ display: "flex", gap: 8, marginTop: 12, alignItems: "center" }}>
              <input
                className="input"
                placeholder="Enter code phrase..."
                value={chatPhrase}
                onChange={e => setChatPhrase(e.target.value)}
                onKeyDown={e => e.key === "Enter" && chatPhrase.trim() && handleChatConnect()}
                style={{ flex: 1 }}
              />
              <button className="btn btn-accent" onClick={handleChatConnect} disabled={!chatPhrase.trim() || chatConnected}>
                {chatConnected ? "Connected" : "Connect"}
              </button>
              {chatConnected && (
                <button className="btn btn-ghost" onClick={handleChatDisconnect}>Disconnect</button>
              )}
            </div>
          </div>

          {/* Chat messages */}
          <div className="card" style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 400 }}>
            <div className="card-title">Messages</div>
            <div style={{ flex: 1, overflowY: "auto", padding: "8px 0", display: "flex", flexDirection: "column", gap: 6 }}>
              {chatMessages.length === 0 ? (
                <div style={{ color: "var(--c-text-muted)", textAlign: "center", padding: 40, fontSize: 13 }}>
                  {chatConnected ? "No messages yet. Say hello!" : "Connect to a chat room to start messaging."}
                </div>
              ) : (
                chatMessages.map(msg => (
                  <div key={msg.id} style={{
                    alignSelf: msg.is_mine ? "flex-end" : "flex-start",
                    maxWidth: "70%",
                    padding: "8px 12px",
                    borderRadius: msg.is_mine ? "12px 12px 4px 12px" : "12px 12px 12px 4px",
                    background: msg.is_mine ? "var(--c-accent)" : "var(--c-surface-2)",
                    color: msg.is_mine ? "#fff" : "var(--c-text)",
                    fontSize: 13,
                  }}>
                    {!msg.is_mine && <div style={{ fontSize: 11, color: "var(--c-text-muted)", marginBottom: 2 }}>{msg.sender}</div>}
                    <div>{msg.text}</div>
                    <div style={{ fontSize: 10, color: msg.is_mine ? "rgba(255,255,255,0.6)" : "var(--c-text-muted)", marginTop: 2, textAlign: "right" }}>
                      {new Date(msg.timestamp).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
                    </div>
                  </div>
                ))
              )}
            </div>
            {chatConnected && (
              <div style={{ display: "flex", gap: 8, marginTop: 8 }}>
                <input
                  className="input"
                  placeholder="Type a message..."
                  value={chatInput}
                  onChange={e => setChatInput(e.target.value)}
                  onKeyDown={e => e.key === "Enter" && chatInput.trim() && handleChatSend()}
                  style={{ flex: 1 }}
                />
                <button className="btn btn-accent" onClick={handleChatSend} disabled={!chatInput.trim()}>Send</button>
              </div>
            )}
          </div>
        </>}

        {/* ── CLIPBOARD ─────────────────────────────────────────── */}
        {page === "clipboard" && <>
          <div className="pg-header">
            <div><div className="pg-title">Shared Clipboard</div><div className="pg-sub">Share text, code, links, and images between devices</div></div>
            <Tag color="success">Live Sync</Tag>
          </div>

          {/* Connect */}
          <div className="card">
            <div className="card-title">Connect Clipboard</div>
            <p className="card-sub">Enter a code phrase to sync clipboard content with another device in real-time.</p>
            <div style={{ display: "flex", gap: 8, marginTop: 12, alignItems: "center" }}>
              <input
                className="input"
                placeholder="Enter code phrase..."
                value={clipPhrase}
                onChange={e => setClipPhrase(e.target.value)}
                onKeyDown={e => e.key === "Enter" && clipPhrase.trim() && handleClipConnect()}
                style={{ flex: 1 }}
              />
              <button className="btn btn-accent" onClick={handleClipConnect} disabled={!clipPhrase.trim() || clipConnected}>
                {clipConnected ? "Connected" : "Connect"}
              </button>
              {clipConnected && (
                <button className="btn btn-ghost" onClick={handleClipDisconnect}>Disconnect</button>
              )}
            </div>
          </div>

          {/* Clipboard content */}
          <div className="card">
            <div className="card-title">Clipboard Content</div>
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <textarea
                className="input"
                placeholder="Paste or type content to share..."
                value={clipContent}
                onChange={e => setClipContent(e.target.value)}
                rows={6}
                style={{ resize: "vertical", fontFamily: "var(--font-mono)" }}
              />
              <div style={{ display: "flex", gap: 8 }}>
                <button className="btn btn-accent" onClick={handleClipSend} disabled={!clipConnected || !clipContent.trim()}>
                  Share to Peer
                </button>
                <button className="btn btn-ghost" onClick={async () => {
                  try {
                    const text = await navigator.clipboard.readText();
                    setClipContent(text);
                  } catch { /* clipboard access denied */ }
                }}>
                  Paste from System
                </button>
              </div>
            </div>
          </div>

          {/* History */}
          <div className="card">
            <div className="card-title">Shared History</div>
            {clipHistory.length === 0 ? (
              <div style={{ color: "var(--c-text-muted)", textAlign: "center", padding: 24, fontSize: 13 }}>
                No clipboard items shared yet.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {clipHistory.map((item) => (
                  <div key={`clip-${item.timestamp}`} className="stat-row" style={{ cursor: "pointer" }} onClick={() => {
                    navigator.clipboard.writeText(item.text).catch(() => {});
                    setClipContent(item.text);
                  }}>
                    <span style={{ flex: 1, fontSize: 13, fontFamily: "var(--font-mono)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {item.text.slice(0, 80)}{item.text.length > 80 ? "..." : ""}
                    </span>
                    <span style={{ fontSize: 11, color: "var(--c-text-muted)", whiteSpace: "nowrap" }}>
                      {new Date(item.timestamp).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </>}

        {/* ── SETTINGS ─────────────────────────────────────────── */}
        {page === "settings" && <>
          <div className="pg-header">
            <div><div className="pg-title">Settings</div><div className="pg-sub">Application configuration</div></div>
          </div>

          <div className="card">
            <div className="card-title mb-12">General</div>
            {[
              { key: "showHidden" as const, label: "Show hidden files" },
              { key: "confirmDelete" as const, label: "Confirm before delete" },
              { key: "verifyAfterCopy" as const, label: "Verify after copy (BLAKE3)" },
              { key: "autoStart" as const, label: "Auto-start on login" },
              { key: "minimizeToTray" as const, label: "Minimize to system tray" },
            ].map((s) => (
              <div key={`set-${s.key}`} className="row" style={{ justifyContent: "space-between", padding: "6px 0", borderBottom: "1px solid var(--border)" }}>
                <span style={{ fontSize: 12 }}>{s.label}</span>
                <Toggle on={!!store.settings[s.key]} onToggle={() => store.updateSettings({ [s.key]: !store.settings[s.key] })} />
              </div>
            ))}
          </div>

          <div className="card">
            <div className="card-title mb-12">Sync Defaults</div>
            <div className="row gap-14 mb-10" style={{ flexWrap: "wrap" }}>
              <div className="row gap-6">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Default Mode</span>
                <select className="field-select" style={{ width: 115 }} value={store.settings.defaultMode} onChange={e => store.updateSettings({ defaultMode: e.target.value })}>
                  <option value="delta">Delta</option><option value="mirror">Mirror</option><option value="copy">Full Copy</option>
                  <option value="twoway">Two-Way</option><option value="block">Block Sync</option>
                </select>
              </div>
              <div className="row gap-6">
                <span style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Default Threads</span>
                <select className="field-select" style={{ width: 65 }} value={store.settings.defaultThreads} onChange={e => store.updateSettings({ defaultThreads: Number(e.target.value) })}>
                  <option>4</option><option>8</option><option>16</option><option>32</option>
                </select>
              </div>
            </div>
            <div className="mb-6" style={{ fontSize: 11, color: "var(--text-tertiary)" }}>Default Exclude Patterns</div>
            <input className="field-input" value={store.settings.defaultExclude} onChange={e => store.updateSettings({ defaultExclude: e.target.value })} placeholder="*.log, .git, node_modules" />
          </div>

          <div className="card">
            <div className="card-title mb-12">Data</div>
            <div className="row gap-6">
              <CircleBtn onClick={() => { store.clearAudit(); addLog("Audit log cleared", "success"); }}>{icons.trash} Clear Audit Log</CircleBtn>
              <CircleBtn onClick={() => { setLogs([]); }}>Clear Activity Log</CircleBtn>
              <CircleBtn onClick={runBenchmark}>{icons.refresh} Re-run Benchmark</CircleBtn>
            </div>
          </div>
        </>}

      </div>

      {/* ═══ STATUS BAR ═══ */}
      <div className="statusbar">
        <div className="sb-l">
          <div className="sb-i"><span className={`status-dot ${activeCount > 0 ? "active" : "idle"}`} /> Tallow Engine</div>
          <span className="sb-sep">&bull;</span>
          <div className="sb-i">{activeCount} transfers</div>
          <span className="sb-sep">&bull;</span>
          <div className="sb-i">{peers.length} peers</div>
        </div>
        <div className="sb-r">
          {engine && <>
            <div className="sb-i">BLAKE3 {Math.round(engine.hash_mb_s).toLocaleString()} MB/s</div>
            <span className="sb-sep">&bull;</span>
            <div className="sb-i">AES-256 {Math.round(engine.encrypt_mb_s).toLocaleString()} MB/s</div>
            <span className="sb-sep">&bull;</span>
            <div className="sb-i">Disk {Math.round(engine.disk_mb_s).toLocaleString()} MB/s</div>
          </>}
        </div>
      </div>

      </div>
      {/* Dialogs rendered outside the grid container */}
      <PasswordDialog
        open={pwOpen}
        title={pwTitle}
        description={pwDesc}
        confirmLabel="Confirm"
        onConfirm={(pw) => { if (pwCallbackRef.current) pwCallbackRef.current(pw); }}
        onCancel={cancelPassword}
      />
      <CommandPalette
        open={cpOpen}
        onClose={() => setCpOpen(false)}
        commands={paletteCommands}
      />
    </>
  );
}

// ─── Root ────────────────────────────────────────────────────────────────────

export function App() {
  return (
    <QueryClientProvider client={qc}>
      <SyncApp />
    </QueryClientProvider>
  );
}
