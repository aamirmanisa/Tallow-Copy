<!--
  VoiceInput — microphone button using the Web Speech API. Spec W4-T6.
  Emits `voicequery` with the final transcript. Supports EN and ES
  (auto-selected from the `locale` prop). Gracefully degrades on
  browsers without SpeechRecognition (hides itself).
-->
<script lang="ts">
  import { t, type Locale } from '../lib/i18n';

  interface Props {
    locale?: Locale;
    /** Called when the user finishes speaking. */
    onvoicequery?: (query: string) => void;
  }

  let { locale = 'en', onvoicequery }: Props = $props();

  let listening = $state(false);
  let error = $state<string | null>(null);
  let supported = $state(true);
  let recognition: SpeechRecognitionLike | null = null;

  // Minimal local type so we don't need the DOM lib for SpeechRecognition.
  interface SpeechRecognitionLike {
    lang: string;
    interimResults: boolean;
    continuous: boolean;
    onresult: ((event: SpeechRecognitionEventLike) => void) | null;
    onerror: ((event: { error: string }) => void) | null;
    onend: (() => void) | null;
    start(): void;
    stop(): void;
  }
  interface SpeechRecognitionEventLike {
    results: ArrayLike<{
      readonly length: number;
      readonly isFinal: boolean;
      0: { transcript: string };
    }>;
  }

  function getRecognitionCtor(): (new () => SpeechRecognitionLike) | null {
    if (typeof window === 'undefined') return null;
    const w = window as unknown as {
      SpeechRecognition?: new () => SpeechRecognitionLike;
      webkitSpeechRecognition?: new () => SpeechRecognitionLike;
    };
    return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
  }

  $effect(() => {
    supported = getRecognitionCtor() !== null;
  });

  function startListening() {
    if (listening) {
      recognition?.stop();
      return;
    }
    const Ctor = getRecognitionCtor();
    if (!Ctor) {
      error = t('voice.unsupported', locale);
      supported = false;
      return;
    }
    error = null;
    listening = true;
    recognition = new Ctor();
    recognition.lang = locale === 'es' ? 'es-US' : 'en-US';
    recognition.interimResults = false;
    recognition.continuous = false;
    recognition.onresult = (event) => {
      const last = event.results[event.results.length - 1];
      if (last.isFinal) {
        const query = last[0].transcript.trim();
        if (query.length > 0) {
          onvoicequery?.(query);
        }
      }
    };
    recognition.onerror = (event) => {
      if (event.error === 'not-allowed' || event.error === 'service-not-allowed') {
        error = t('voice.denied', locale);
      } else {
        error = t('error.generic', locale);
      }
      listening = false;
    };
    recognition.onend = () => {
      listening = false;
    };
    recognition.start();
  }

  const label = $derived(listening ? t('voice.listening', locale) : t('voice.start', locale));
</script>

{#if supported}
  <button
    type="button"
    class="voice-btn"
    class:listening
    onclick={startListening}
    aria-pressed={listening}
    aria-label={label}
    title={label}
  >
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="9" y="2" width="6" height="12" rx="3" />
      <path d="M5 10a7 7 0 0 0 14 0" />
      <line x1="12" y1="17" x2="12" y2="22" />
      <line x1="8" y1="22" x2="16" y2="22" />
    </svg>
  </button>
  {#if error}
    <div class="voice-error" role="status">{error}</div>
  {/if}
{/if}

<style>
  .voice-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 2.5rem;
    height: 2.5rem;
    border-radius: 9999px;
    background: #f1f5f9;
    color: #0f172a;
    border: 1px solid #e2e8f0;
    cursor: pointer;
    transition: background 0.15s ease, transform 0.15s ease;
  }
  .voice-btn:hover {
    background: #e2e8f0;
  }
  .voice-btn.listening {
    background: #dc2626;
    color: #fff;
    border-color: #b91c1c;
    animation: pulse 1.2s ease-in-out infinite;
  }
  .voice-error {
    font-size: 0.75rem;
    color: #b91c1c;
    margin-top: 0.25rem;
  }
  @keyframes pulse {
    0%, 100% { transform: scale(1); }
    50%      { transform: scale(1.08); }
  }
  @media (prefers-color-scheme: dark) {
    .voice-btn {
      background: #1e293b;
      color: #e2e8f0;
      border-color: #334155;
    }
    .voice-btn:hover {
      background: #334155;
    }
  }
</style>
