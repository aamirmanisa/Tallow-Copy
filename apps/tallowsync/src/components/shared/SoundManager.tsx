import {
  createContext,
  useCallback,
  useContext,
  useRef,
  type ReactNode,
} from "react";
import { useSettingsStore } from "@/lib/settings-store";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

export interface SoundFunctions {
  /** Ascending two-tone chime -- sync/transfer complete */
  playChime: () => void;
  /** Short click tick -- copy initiated */
  playTick: () => void;
  /** Descending tone -- error occurred */
  playTone: () => void;
}

// ---------------------------------------------------------------------------
// Audio synthesis helpers (Web Audio oscillator-based, no .mp3 files)
// ---------------------------------------------------------------------------

function getAudioContext(ref: React.MutableRefObject<AudioContext | null>) {
  if (!ref.current) {
    ref.current = new AudioContext();
  }
  // Resume if suspended (browser autoplay policy)
  if (ref.current.state === "suspended") {
    ref.current.resume();
  }
  return ref.current;
}

function playNote(
  ctx: AudioContext,
  frequency: number,
  startOffset: number,
  duration: number,
  type: OscillatorType = "sine",
  gain = 0.15,
) {
  const osc = ctx.createOscillator();
  const gainNode = ctx.createGain();

  osc.type = type;
  osc.frequency.value = frequency;
  gainNode.gain.value = gain;

  // Quick fade out to avoid clicks
  gainNode.gain.setValueAtTime(gain, ctx.currentTime + startOffset);
  gainNode.gain.exponentialRampToValueAtTime(
    0.001,
    ctx.currentTime + startOffset + duration,
  );

  osc.connect(gainNode);
  gainNode.connect(ctx.destination);

  osc.start(ctx.currentTime + startOffset);
  osc.stop(ctx.currentTime + startOffset + duration);
}

// ---------------------------------------------------------------------------
// Sound context
// ---------------------------------------------------------------------------

const SoundContext = createContext<SoundFunctions>({
  playChime: () => {},
  playTick: () => {},
  playTone: () => {},
});

// ---------------------------------------------------------------------------
// Provider
// ---------------------------------------------------------------------------

export function SoundProvider({ children }: { children: ReactNode }) {
  const audioCtxRef = useRef<AudioContext | null>(null);
  // Read directly from store to avoid stale closures
  const getSoundEnabled = () => useSettingsStore.getState().soundEnabled;

  const playChime = useCallback(() => {
    if (!getSoundEnabled()) return;
    const ctx = getAudioContext(audioCtxRef);
    // Ascending two-tone: C5 (523 Hz) -> E5 (659 Hz)
    playNote(ctx, 523.25, 0, 0.12, "sine", 0.12);
    playNote(ctx, 659.25, 0.1, 0.15, "sine", 0.12);
  }, []);

  const playTick = useCallback(() => {
    if (!getSoundEnabled()) return;
    const ctx = getAudioContext(audioCtxRef);
    // Single short click at 800 Hz, 30ms
    playNote(ctx, 800, 0, 0.03, "square", 0.08);
  }, []);

  const playTone = useCallback(() => {
    if (!getSoundEnabled()) return;
    const ctx = getAudioContext(audioCtxRef);
    // Descending: E4 (330 Hz) -> C4 (262 Hz)
    playNote(ctx, 329.63, 0, 0.15, "sine", 0.12);
    playNote(ctx, 261.63, 0.15, 0.2, "sine", 0.12);
  }, []);

  return (
    <SoundContext.Provider value={{ playChime, playTick, playTone }}>
      {children}
    </SoundContext.Provider>
  );
}

// ---------------------------------------------------------------------------
// Hook
// ---------------------------------------------------------------------------

export function useSounds(): SoundFunctions {
  return useContext(SoundContext);
}
