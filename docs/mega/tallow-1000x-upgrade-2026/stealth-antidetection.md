# Tallow Stealth / Anti-Detection Stack Audit — Benchmark vs Camoufox

**Scope:** Read-only audit of Tallow's stealth stack (`/mnt/Personal/Nixe`), benchmarked against Camoufox (Firefox fork with C++-level fingerprint spoofing). No build/commit/git changes.

**Method:** Every claim below cites `file:line` from actual source. Capabilities are classified **REAL** (implemented, wired, working), **REAL-but-weak** (implemented but fundamentally limited by the JS/CDP approach), **FEATURE-GATED** (code exists but disabled by default cargo feature), or **STUB** (informational data table / no-op / `todo!()`).

> **File-name note:** The task's file list is partially stale. `src/browser/fingerprint.rs`, `tls_profile.rs` do NOT exist; their logic lives in `src/browser/fingerprint_coherence.rs`, `fingerprint_validator.rs`, `src/stdlib/fingerprint.rs`, and `src/stdlib/tls_profile.rs`. `dpi_bypass.rs` exists at `src/browser/dpi_bypass.rs`. The `.tl` files are at `stdlib/*.tl` (not `src/stdlib`).

---

## 1. Stealth vector audit (REAL vs STUB)

### navigator (platform/vendor/languages/hwConcurrency/deviceMemory/maxTouchPoints/webdriver/UA/ClientHints)
**REAL.** Three layers:
- `stealth.rs:160-215` `WEBDRIVER_EVASION` hides `navigator.webdriver`; `472-500` `navigator_overrides_script` overrides platform/vendor/hardwareConcurrency/deviceMemory/maxTouchPoints/languages.
- `stealth.rs:625-707` `apply_stealth_ua` uses `Network.setUserAgentOverride` **with** `userAgentMetadata` so `Sec-CH-UA*` headers stay coherent with the spoofed JS `navigator.userAgentData`.
- `stealth_v2.rs:315-376` `client_hints_script` patches the `navigator.userAgentData` JS API + `getHighEntropyValues`.
- Injection is into the **main world** (`stealth.rs:559-593`, comment at `563-566` explicitly notes isolated-world leaves FingerprintJS/DataDome/PX/Akamai probes unpatched).

### canvas
**REAL (mature) / REAL-but-inconsistent (legacy).**
- Mature path `stealth.rs:391-469` `canvas_evasion_script`: content-keyed FNV-1a hash XOR per-profile seed → **deterministic** per-read noise (stable bytes across reads — the anti-"stateful PRNG" tell is explicitly engineered out, see `stealth.rs:395-398`, tests `896-919`).
- **Legacy path `src/stdlib/fingerprint.rs:146-162`** uses a weak `img.data[i] ^= (noise>>(i%8))&1` XOR with a constant, and audio uses `Math.random()` (`fingerprint.rs:185`) — **non-deterministic**, directly contradicting the deterministic principle. Two divergent engines exist.

### WebGL
**REAL-but-weak.**
- `stealth.rs:443-462` overrides `WebGLRenderingContext.getParameter` for `VENDOR(0x1F00)/RENDERER(0x1F01)/UNMASKED_VENDOR(0x9245)/UNMASKED_RENDERER(0x9246)`, plus WebGL2 (`453-462`).
- **GAP:** `getExtension('WEBGL_debug_renderer_info')` is **not** blocked anywhere in `src/browser/` (grep returns zero hits). The real GPU leaks via the debug extension. It is only blocked in the *legacy* `stdlib/fingerprint.rs:172-176`, which the browser/CDP path does not use. Also no `OffscreenCanvas`/worker-context handling.

### AudioContext
**REAL-but-weak.**
- `stealth_v2.rs:426-528` `audio_context_evasion_script`: patches `OfflineAudioContext.startRendering` (sample perturbation keyed on seed+channel+index), `BaseAudioContext.createOscillator` frequency jitter, and `AnalyserNode.getFloatFrequencyData`/`getByteFrequencyData`. All deterministic (`__tallowHash`+`__tallowMulberry32`).
- **GAP:** no `AudioWorklet` / `AudioWorkletNode` / `getChannelData`-on-pre-rendered-buffer coverage; `AudioWorklet.addModule` is a known bypass.

### screen
**REAL.**
- `stealth_v2.rs:47-73` `screen_dimensions_script` (outerWidth/Height, innerWidth/Height, screen.width/height/availWidth/availHeight/pixelDepth/colorDepth/orientation).
- Backed by CDP `Emulation.setDeviceMetricsOverride` (`emulation.rs:63-89`) and `setTouchEmulationEnabled` (`emulation.rs:95-117`).

### fonts
**REAL-but-weak (fundamental).**
- `stealth_v2.rs:616-756` `font_enumeration_evasion_script`: intercepts `document.fonts.check()` with an OS-appropriate allowlist (`619-652`) + sub-pixel measurement noise on `offsetWidth/offsetHeight/getBoundingClientRect` (`708-751`).
- **Fundamental limit:** this cannot change which fonts the OS/Chromium actually rasterizes. Canvas `measureText`/`getBoundingClientRect` on real glyphs still reveals the host's true font set. This is the single largest JS-vs-engine gap.

### WebRTC
**REAL-but-weak.**
- `stealth_v2.rs:236-256` `WEBRTC_LEAK_PREVENTION`: wraps `RTCPeerConnection` in a `Proxy` forcing `iceServers=[]` + `iceTransportPolicy='relay'`.
- **Limits:** (a) the `Proxy` wrapper is itself a CreepJS detection vector; (b) with no TURN server, "relay" cannot actually complete — real ICE candidate generation is untouched at the engine level; (c) does not reach workers/cross-origin iframes.

### TLS / JA3 / JA4
**REAL (non-browser path only), STUB-as-data elsewhere.**
- **Real path:** `src/stdlib/stealth_http.rs:35-41` builds a `wreq::Client` with BoringSSL `Emulation` (Chrome137/136/135/131, Firefox139/136/128, Safari18, Edge134/131). Enabled by default via `stealth-http` feature (`Cargo.toml:190` `default = ["stealth-http"]`, `208`). This produces Chrome-identical ClientHello for the **raw HTTP** path (`http.rs:417,476`).
- **Data-only (STUB-as-engine):** `src/stdlib/tls_profile.rs:47-143` is a hardcoded table of JA4 strings / cipher suites / groups. `to_curl_args()` (`160-167`) merely **emits a curl command string** — it performs no handshake. `src/stdlib/net.rs:80-129` `get_known_profile` likewise stores hardcoded `ja3_hash`/`ja4_hash` strings (informational, never verified against a live handshake).
- **Browser/CDP path:** uses *real* Chrome → real JA3/JA4 (correct by construction), but only as long as the UA/CH version matches the real Chrome version (see `stealth.rs:753-783` `update_chrome_version`, comment `751-752` explicitly calls out JA4/UA mismatch).

### HTTP/2 fingerprint
**REAL code, FEATURE-GATED + PARTIAL.**
- `src/browser/http2_fingerprint.rs`: full Chrome/Firefox/Safari SETTINGS presets (`84-127`), wire-order SETTINGS (`134-164`), pseudo-header order (`187-210`), Akamai fingerprint string (`223-235`), byte-exact SETTINGS/payload/preface encoders (`318-371`).
- **Gated:** the real `h2` client `apply()` (`296-308`) and `send_request_h2()` (`399-457`) are behind `#[cfg(feature = "http2-fingerprint")]`, and that feature is **OFF by default** (`Cargo.toml:213`).
- **Partial:** even when on, the module's own docs admit `h2` serializes SETTINGS in its own fixed order and cannot omit settings (`http2_fingerprint.rs:34-40`, `291-295`) — byte-exact Firefox/Safari requires manual raw framing (`encode_settings_frame`).

### Other REAL vectors (network / DPI / behavior / coherence)
- **TCP fingerprint (TTL/scale):** `network_stealth.rs:66-107` `apply_tcp_profile` — REAL `setsockopt` TTL + TCP_FASTOPEN.
- **DPI bypass / TLS fragmentation:** `network_stealth.rs:313-391` `TlsFragmenter`; `dpi_bypass.rs:149-273` `execute_strategy`. **Partial STUB:** `CorruptChecksum`, `TamperFlags`, `Drop`, `SendRst`, `Ipv6ExtHeader` all no-op with `eprintln!("...requires raw socket... skipping")` (`dpi_bypass.rs:200-269`).
- **ECH:** `dpi_bypass.rs:283-475` — REAL (DNS HTTPS record + Cloudflare DoH fallback).
- **REALITY:** `advanced_stealth.rs:217-268`, `src/browser/reality.rs` — REAL config structs.
- **Behavioral human simulation:** `behavior.rs:73-118` `PersonaBehavior::from_seed` — REAL, deterministic per-persona.
- **Cross-vector coherence:** `fingerprint_validator.rs:233-329` (`validate`/`auto_fix`) and `fingerprint_coherence.rs:620-1061` (`CoherenceValidator`) — REAL, geo↔timezone↔locale↔TLS↔UA↔screen↔touch↔GPU checks. `TlsBrowser` enum (`fingerprint_coherence.rs:187`) cross-references JA4 browser vs Sec-CH-UA.
- **Anti-bot orchestrator:** `antibot.rs` — REAL (proxy rotation, warmup, cookie farm, rate limit, captcha solve).

### STUB / divergence inventory
| Item | Location | Class |
|---|---|---|
| `.tl` `Fingerprint` struct only exposes UA/platform/language/screen/timezone | `stdlib/fingerprint.tl:7-14` | **STUB (incomplete surface)** |
| `.tl` `TLSProfile` is a 26-line header declaration | `stdlib/tls_profile.tl:6-14` | **STUB (declaration only)** |
| Legacy `fast_random()` = `subsec_nanos()` (poor entropy) | `stdlib/fingerprint.rs:206-211` | **REAL-but-weak / divergent** |
| Legacy canvas XOR + `Math.random()` audio | `stdlib/fingerprint.rs:146-190` | **REAL-but-weak / divergent** |
| `to_curl_args()` emits string, no handshake | `stdlib/tls_profile.rs:160-167` | **STUB-as-engine** |
| JA3/JA4 hashes hardcoded, never verified | `stdlib/net.rs:84-115` | **STUB-as-data** |
| HTTP/2 client feature off by default | `Cargo.toml:213` | **FEATURE-GATED** |
| DPI `CorruptChecksum`/`SendRst`/`Ipv6ExtHeader` etc. | `dpi_bypass.rs:200-269` | **STUB (no-op)** |

---

## 2. What Camoufox spoofs at C++/binary level that Tallow's Chromium+JS approach cannot replicate

Camoufox patches Firefox's compiled C++ (NSS for TLS, gfx/thebes for canvas/fonts, dom/ for navigator/WebRTC, js for intrinsics). The effects are engine-wide and *not* visible to JS introspection. Tallow's equivalents are all `Object.defineProperty`/`Proxy` injections in the main JS world via CDP `Page.addScriptToEvaluateOnNewDocument` (`stealth.rs:513-614`), which have structural limits:

1. **Canvas 2D rasterization.** Camoufox perturbs the actual C++ rasterizer; Tallow overrides `HTMLCanvasElement.prototype.toDataURL` (`stealth.rs:423`). Bypassable by reading `getImageData` directly, `toBlob`, `OffscreenCanvas`, or worker canvases — none of which Tallow patches.

2. **WebGL GPU info.** Camoufox rewrites GL strings + genuinely removes `WEBGL_debug_renderer_info`. Tallow only overrides `getParameter` (`stealth.rs:445-451`) and leaves `getExtension('WEBGL_debug_renderer_info')` live → real GPU leaks.

3. **Fonts.** Camoufox alters the fontconfig/gfx font list so rasterized glyphs match the spoofed set. Tallow can only JS-intercept `document.fonts.check()` + add measurement noise (`stealth_v2.rs:616-756`); real glyph rendering is unchanged and detectable via canvas measure.

4. **AudioContext.** Camoufox applies DSP noise at the native `AudioStream`/`AudioWorklet` layer. Tallow patches a handful of prototype methods (`stealth_v2.rs:426-528`); `AudioWorklet` and pre-rendered buffers bypass it.

5. **WebRTC.** Camoufox rewrites ICE candidate generation at the network layer (mDNS obfuscation, forced proxy). Tallow only JS-proxies `RTCPeerConnection` (`stealth_v2.rs:236-256`), which is detectable and cannot truly force relay.

6. **Native descriptor fidelity.** Camoufox's patches produce non-configurable getters on the real prototype (indistinguishable from native). Tallow's `Object.defineProperty` leaves `configurable:true` (`stealth.rs:487-489`), which CreepJS detects. `stealth_v3.rs` `PROXY_REFLECT_BYPASS` (`287-393`) and `FUNCTION_TOSTRING_CLOAKING` (`31-72`) try to fake this in JS, but a JS patch of `Object.getOwnPropertyDescriptor` is itself a detectable tell.

7. **Timezone/DST.** Camoufox swaps real ICU tzdata. Tallow's `timezone_consistency_script` (`stealth_v2.rs:383-417`) monkeypatches `Intl.DateTimeFormat` and `Date.prototype.getTimezoneOffset` with a **hardcoded offset map** (`401-409`) that has no DST awareness — winter/summer offsets are wrong for e.g. `America/New_York` (hardcoded 300 vs 240 EDT).

8. **Cross-origin iframes / workers.** Camoufox is engine-wide. Tallow's main-world injection does not reach cross-origin iframes (only same-origin iframe chrome fixup at `stealth_v2.rs:288-308`) or dedicated workers, where fingerprinting increasingly runs.

9. **TLS/JA3 for non-Chrome emulation.** Camoufox *is* Firefox, so its NSS handshake is byte-exact Firefox. Tallow's browser path can only present real-Chrome TLS; its Firefox/Safari emulation is via `wreq`/BoringSSL (`stealth_http.rs:15-30`), which is approximate and not byte-identical to Firefox NSS or Safari's stack.

---

## 3. Ranked highest-impact stealth gaps

1. **Fonts are only JS-spoofed, not rasterization-level** (`stealth_v2.rs:616-756`). Real font fingerprint remains the host machine's — highest-signal, hardest to fake, and Camoufox's #1 structural advantage.
2. **WebGL `getExtension('WEBGL_debug_renderer_info')` unpatched in the browser path** (absent from `src/browser/`; only legacy `stdlib/fingerprint.rs:172-176`). Real GPU leaks despite `getParameter` spoofing.
3. **Timezone/DST incorrectness** (`stealth_v2.rs:401-413`): hardcoded offsets with no DST → winter/summer mismatch, an instant DataDome/Cloudflare flag. Also not tied to `Emulation.setTimezoneOverride` beyond a static map.
4. **WebRTC is a JS Proxy, not engine-level** (`stealth_v2.rs:236-256`): detectable Proxy + no true relay enforcement + doesn't reach workers/iframes. Critical for Tor/residential IP-hiding use cases.
5. **Two divergent fingerprint engines** (`src/browser/stealth*.rs` vs `src/stdlib/fingerprint.rs`): legacy path uses `subsec_nanos()` entropy (`fingerprint.rs:206-211`) and `Math.random()` audio (`fingerprint.rs:185`) — non-deterministic, a known tell. Any code path invoking `tallow.fingerprint.generate()` (`.tl`) undermines the mature deterministic engine.
6. **JS-patch detectability** (configurable descriptors `stealth.rs:487`, `Proxy` wrappers `stealth_v2.rs:250`, and the self-referential `PROXY_REFLECT_BYPASS` `stealth_v3.rs:287-393`): CreepJS-class detectors still flag JS-level overrides regardless of `toString` cloaking.
7. **HTTP/2 fingerprint off by default** (`Cargo.toml:213`) and byte-inexact even when on (`http2_fingerprint.rs:34-40`); only affects the non-browser HTTP path (real Chrome's own H2 fingerprint is fine for CDP).
8. **AudioContext incomplete** (`stealth_v2.rs:426-528`): no `AudioWorklet`/worker coverage.
9. **No HTTP/3 / QUIC (Alt-Svc / `h3` ALPN) fingerprinting** anywhere in `src/browser/` (grep: only unrelated comment hits). Camoufox-class parity would require QUIC-level spoofing.
10. **`.tl` surface is a thin stub** (`stdlib/fingerprint.tl:7-14`, `stdlib/tls_profile.tl:6-14`) and `tls_profile.rs:160-167` `to_curl_args` is a string emitter, not an impersonation engine — the *real* TLS work happens only in `stealth_http.rs` (wreq), leaving the stdlib TLS surface misleading.

### Net assessment
Tallow's **mature browser path is genuinely REAL and unusually thorough for a Chromium/CDP tool** — canvas/audio are engineered to be *stable-per-read* (a sophistication most stealth stacks miss), Client Hints are kept coherent at both JS and header level, and cross-vector coherence is actively validated+auto-fixed. The **critical structural ceiling is the JS/CDP injection model itself**: fonts, WebGL-debug, WebRTC, timezone/DST, worker/iframe isolation, and descriptor-native fidelity are exactly the surfaces Camoufox closes at the C++ layer and that no amount of additional `addScriptToEvaluateOnNewDocument` JS can fully close. The 1000x parity plan should treat **font rasterization, WebRTC/ICE, and timezone/DST** as engine-level (patch/rebuild) targets, and retire or gate the divergent `stdlib/fingerprint.rs` legacy engine.
