<script lang="ts">
  import { onMount, onDestroy } from 'svelte';

  let videoEl: HTMLVideoElement;
  let stream: MediaStream | null = null;
  let detector: any = null;
  let scanning = false;
  let torchOn = $state(false);
  let torchSupported = $state(false);
  let error = $state<string | null>(null);
  let lastCode = $state<string | null>(null);

  async function startCamera() {
    try {
      stream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: { ideal: 'environment' } },
        audio: false,
      });
      videoEl.srcObject = stream;
      await videoEl.play();
      const track = stream.getVideoTracks()[0];
      const caps: any = track.getCapabilities ? track.getCapabilities() : {};
      torchSupported = !!caps.torch;
    } catch (err: any) {
      error = err?.message || 'Camera access denied';
    }
  }

  async function initDetector() {
    if ('BarcodeDetector' in window) {
      detector = new (window as any).BarcodeDetector({
        formats: ['ean_13', 'ean_8', 'upc_a', 'upc_e', 'code_128'],
      });
      return;
    }
    try {
      const mod: any = await import('@zxing/browser');
      const Reader = mod.BrowserMultiFormatReader;
      const reader = new Reader();
      detector = {
        async detect(video: HTMLVideoElement) {
          try {
            const result = await reader.decodeOnceFromVideoElement(video);
            return result ? [{ rawValue: result.getText() }] : [];
          } catch {
            return [];
          }
        },
      };
    } catch {
      error = 'Barcode detection not supported in this browser';
    }
  }

  async function scanLoop() {
    if (!scanning || !detector || !videoEl) return;
    try {
      const barcodes = await detector.detect(videoEl);
      if (barcodes && barcodes.length > 0) {
        const code = barcodes[0].rawValue;
        if (code && code !== lastCode) {
          lastCode = code;
          if (typeof navigator.vibrate === 'function') navigator.vibrate(50);
          onDetected(code);
          return;
        }
      }
    } catch {
      /* ignore frame errors */
    }
    requestAnimationFrame(scanLoop);
  }

  async function toggleTorch() {
    if (!stream) return;
    const track = stream.getVideoTracks()[0];
    const caps: any = track.getCapabilities ? track.getCapabilities() : {};
    if (!caps.torch) return;
    torchOn = !torchOn;
    try {
      await track.applyConstraints({ advanced: [{ torch: torchOn }] as any });
    } catch (err) {
      console.warn('torch toggle failed', err);
    }
  }

  function onDetected(code: string) {
    scanning = false;
    const evt = new CustomEvent('barcode', { detail: { code }, bubbles: true });
    window.dispatchEvent(evt);
    window.location.href = `/product/search?upc=${encodeURIComponent(code)}`;
  }

  function cleanup() {
    scanning = false;
    if (stream) {
      stream.getTracks().forEach((t) => t.stop());
      stream = null;
    }
  }

  onMount(async () => {
    await initDetector();
    await startCamera();
    if (!error) {
      scanning = true;
      scanLoop();
    }
  });

  onDestroy(cleanup);
</script>

<div class="scanner">
  <video bind:this={videoEl} class="video" autoplay playsinline muted></video>

  <div class="overlay" aria-hidden="true">
    <div class="reticle">
      <span class="corner tl"></span>
      <span class="corner tr"></span>
      <span class="corner bl"></span>
      <span class="corner br"></span>
    </div>
    <p class="hint">Align the barcode inside the box</p>
  </div>

  {#if torchSupported}
    <button class="torch" type="button" onclick={toggleTorch} aria-label="Toggle flashlight" aria-pressed={torchOn}>
      {torchOn ? '🔦 On' : '🔦 Off'}
    </button>
  {/if}

  {#if error}
    <div class="error" role="alert">{error}</div>
  {/if}
</div>

<style>
  .scanner {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 100dvh;
    background: #000;
    overflow: hidden;
  }
  .video {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    pointer-events: none;
  }
  .reticle {
    position: relative;
    width: min(70vw, 320px);
    height: 160px;
    border-radius: 1rem;
  }
  .corner {
    position: absolute;
    width: 28px;
    height: 28px;
    border-color: #38bdf8;
    border-style: solid;
    border-width: 0;
  }
  .tl { top: 0; left: 0; border-top-width: 3px; border-left-width: 3px; border-top-left-radius: 0.75rem; }
  .tr { top: 0; right: 0; border-top-width: 3px; border-right-width: 3px; border-top-right-radius: 0.75rem; }
  .bl { bottom: 0; left: 0; border-bottom-width: 3px; border-left-width: 3px; border-bottom-left-radius: 0.75rem; }
  .br { bottom: 0; right: 0; border-bottom-width: 3px; border-right-width: 3px; border-bottom-right-radius: 0.75rem; }
  .hint {
    margin-top: 1.5rem;
    color: #fafafa;
    font-family: Inter, system-ui, sans-serif;
    text-shadow: 0 1px 4px rgba(0,0,0,0.6);
  }
  .torch {
    position: absolute;
    bottom: 1.5rem;
    right: 1.5rem;
    padding: 0.75rem 1rem;
    background: rgba(255,255,255,0.12);
    color: #fafafa;
    border: 1px solid rgba(255,255,255,0.2);
    border-radius: 999px;
    font-weight: 600;
    cursor: pointer;
    backdrop-filter: blur(8px);
  }
  .torch:hover { background: rgba(255,255,255,0.2); }
  .error {
    position: absolute;
    top: 1rem;
    left: 1rem;
    right: 1rem;
    padding: 1rem;
    background: rgba(220, 38, 38, 0.9);
    color: white;
    border-radius: 0.5rem;
    text-align: center;
  }
</style>
