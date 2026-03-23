// Onboarding spotlight tour -- guides new users through 5-7 key areas in under 60 seconds
// Custom implementation (no react-joyride) using clip-path polygon for spotlight hole

import { useState, useEffect, useCallback, useRef } from "react";

// ---------------------------------------------------------------------------
// Tour step definitions
// ---------------------------------------------------------------------------

interface TourStep {
  /** CSS selector for the target element */
  target: string;
  title: string;
  description: string;
}

const TOUR_STEPS: TourStep[] = [
  {
    target: "[data-tour='icon-rail']",
    title: "Navigate sections",
    description:
      "Switch between Local files, Connected devices, People, and Vaults.",
  },
  {
    target: "[data-tour='destination-sidebar']",
    title: "Your destinations",
    description:
      "Drag files here to take action -- drop on a person to send, on a vault to encrypt.",
  },
  {
    target: "[data-tour='file-panel']",
    title: "Browse and select files",
    description:
      "Click to select, Ctrl+click for multi-select, then drag to a destination.",
  },
  {
    target: "[data-tour='surface-commands']",
    title: "Quick actions",
    description:
      "Copy, Sync, Send, and Chat -- the 4 commands you use most, always within reach.",
  },
  {
    target: "[data-tour='status-bar']",
    title: "Transfer progress",
    description: "Active transfers and status appear here and in the floating overlay.",
  },
  {
    target: "[data-tour='app-shell']",
    title: "Command palette",
    description:
      "Press Ctrl+K anytime to search all 24 commands. Right-click files for a context menu.",
  },
];

const STORAGE_KEY = "tallowsync-tour-completed";
const AUTO_ADVANCE_MS = 12_000; // 12s per step if no interaction

// ---------------------------------------------------------------------------
// SpotlightTour
// ---------------------------------------------------------------------------

export function SpotlightTour() {
  const [active, setActive] = useState(false);
  const [step, setStep] = useState(0);
  const [rect, setRect] = useState<DOMRect | null>(null);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Check if tour should show on first launch
  useEffect(() => {
    if (!localStorage.getItem(STORAGE_KEY)) {
      // Small delay so layout settles
      const t = setTimeout(() => setActive(true), 800);
      return () => clearTimeout(t);
    }
  }, []);

  // Locate the target element for the current step
  useEffect(() => {
    if (!active) return;
    const el = document.querySelector(TOUR_STEPS[step]?.target ?? "");
    if (el) {
      setRect(el.getBoundingClientRect());
    } else {
      setRect(null);
    }
  }, [active, step]);

  // Auto-advance timer
  useEffect(() => {
    if (!active) return;
    timerRef.current = setTimeout(() => {
      if (step < TOUR_STEPS.length - 1) {
        setStep((s) => s + 1);
      } else {
        finish();
      }
    }, AUTO_ADVANCE_MS);
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active, step]);

  const finish = useCallback(() => {
    setActive(false);
    localStorage.setItem(STORAGE_KEY, "true");
  }, []);

  const next = useCallback(() => {
    if (timerRef.current) clearTimeout(timerRef.current);
    if (step < TOUR_STEPS.length - 1) {
      setStep((s) => s + 1);
    } else {
      finish();
    }
  }, [step, finish]);

  if (!active) return null;

  const currentStep = TOUR_STEPS[step];
  const pad = 8; // padding around the spotlight hole

  // Build clip-path that covers entire viewport with a rectangular hole
  const clipPath = rect
    ? `polygon(
        0% 0%, 0% 100%, 100% 100%, 100% 0%, 0% 0%,
        ${rect.left - pad}px ${rect.top - pad}px,
        ${rect.left - pad}px ${rect.bottom + pad}px,
        ${rect.right + pad}px ${rect.bottom + pad}px,
        ${rect.right + pad}px ${rect.top - pad}px,
        ${rect.left - pad}px ${rect.top - pad}px
      )`
    : undefined;

  // Position tooltip near the target
  const tooltipStyle: React.CSSProperties = rect
    ? {
        position: "absolute",
        top: rect.bottom + pad + 12,
        left: Math.max(16, Math.min(rect.left, window.innerWidth - 320)),
        width: 300,
      }
    : { position: "absolute", top: "50%", left: "50%", transform: "translate(-50%, -50%)", width: 300 };

  return (
    <div className="fixed inset-0 z-[9999]">
      {/* Dark overlay with spotlight hole */}
      <div
        className="absolute inset-0"
        style={{
          background: "oklch(0.05 0.02 270 / 0.75)",
          clipPath,
        }}
        onClick={next}
      />

      {/* Tooltip card */}
      <div
        style={tooltipStyle}
        className="rounded-xl px-4 py-3 shadow-lg border"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.key === "Escape" && finish()}
        role="dialog"
        aria-label="Tour step"
      >
        <div
          className="rounded-xl px-4 py-3"
          style={{
            background: "oklch(0.14 0.01 270 / 0.95)",
            borderColor: "oklch(1 0 0 / 0.06)",
            backdropFilter: "blur(12px) saturate(180%)",
          }}
        >
          <div className="flex items-center justify-between mb-1">
            <span
              className="text-[10px] font-medium tabular-nums"
              style={{ color: "var(--accent-400)" }}
            >
              {step + 1} / {TOUR_STEPS.length}
            </span>
            <button
              onClick={finish}
              className="text-[10px] px-1.5 py-0.5 rounded transition-colors"
              style={{ color: "var(--text-tertiary)" }}
            >
              Skip tour
            </button>
          </div>

          <h3
            className="text-sm font-semibold mb-1"
            style={{ color: "var(--text-primary)", letterSpacing: "-0.02em" }}
          >
            {currentStep.title}
          </h3>
          <p className="text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
            {currentStep.description}
          </p>

          <div className="flex justify-end mt-3">
            <button
              onClick={next}
              className="text-xs font-medium px-3 py-1.5 rounded-lg transition-colors"
              style={{
                background: "var(--accent-600)",
                color: "var(--accent-50)",
              }}
            >
              {step < TOUR_STEPS.length - 1 ? "Next" : "Done"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
