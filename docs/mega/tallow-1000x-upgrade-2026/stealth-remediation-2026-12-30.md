# Stealth anti-detection remediation — 2026-12-30

Follow-up to `stealth-antidetection.md` (the read-only audit). Closes the
JS-fixable gaps from its ranked list; engine-level items are called out as
remaining.

| # | gap | status | where |
|---|---|---|---|
| 2 | `WEBGL_debug_renderer_info` extension leaks the real GPU | **fixed** — `getExtension` returns a frozen `{UNMASKED_VENDOR_WEBGL:0x9245, UNMASKED_RENDERER_WEBGL:0x9246}` shim (getParameter already answers those enums), `getSupportedExtensions` still lists the name; WebGL1+2. Also `toBlob()` now runs the same content-keyed noise pass as `toDataURL()` | `src/browser/stealth.rs` `canvas_evasion_script` |
| 3 | Timezone/DST hardcoded (winter-only) offset map | **fixed** — `getTimezoneOffset` derives the offset from the IANA zone via `Intl.DateTimeFormat.formatToParts` + `Date.UTC`; verified: America/New_York 300 (Jan) / 240 (Jul), Europe/Berlin −60/−120, Asia/Tokyo −540 | `src/browser/stealth_v2.rs` `timezone_consistency_script` |
| 4 | WebRTC only JS-proxied, not engine-level | **partly fixed** — Chromium launch now applies `--force-webrtc-ip-handling-policy=disable_non_proxied_udp` (+ `--disable-quic`, `--dns-prefetch-disable`, `--no-pings`) whenever `stealth` is on, not just when a proxy is configured (`egress_hardening_args`); the JS Proxy stays for the `iceServers=[]` semantics | `src/browser/process.rs` |
| 5 | Divergent legacy fingerprint engine (non-deterministic canvas/audio) | **fixed** — legacy `inject_js` canvas switched to content-keyed FNV+seed noise (same algorithm as the mature engine), audio uses seeded hash instead of `Math.random()`, `getExtension` returns the shim instead of `null`, `fast_random()` is SplitMix32 over nanos^counter | `src/stdlib/fingerprint.rs` |
| 7 | HTTP/2 fingerprint feature off by default | **fixed** — `http2-fingerprint` added to default features (h2 already in the lockfile) | `Cargo.toml` |
| 8 | AudioContext incomplete (AudioWorklet, pre-rendered buffers) | **fixed** — `AudioBuffer.prototype.getChannelData` gets one-shot deterministic in-place noise; `AudioWorkletNode` gets a wrapper that capture-listens on `node.port` and perturbs Float32Array message payloads (module source untouched so relative imports still work) | `src/browser/stealth_v2.rs` `audio_context_evasion_script` |
| 1 | Fonts JS-spoofed only (rasterisation) | **open** — engine-level (fontconfig/gfx patch or Camoufox-class native build); cannot be closed from JS/CDP |
| 6 | JS-patch detectability (configurable descriptors, Proxy) | **open** — structural ceiling of the injection model |
| 9 | No HTTP/3 / QUIC fingerprint | **open** — needs a QUIC client; `--disable-quic` at least keeps Chrome from advertising Alt-Svc when hardened |
| 10 | `.tl` surface thin | **open** — `stdlib/fingerprint.tl` + `stdlib/tls_profile.tl` still thin declaration headers |

Tests added: DST assertions + no hardcoded-offset-table check, audio buffer/worklet coverage, canvas shim/toBlob assertions, `egress_hardening_args` unit tests, and `node --check` parse guards for the generated canvas + v2 scripts (silently skipped when node is absent).

Verified: `cargo check --lib` OK (default features); `cargo test --lib stealth` 113 passed; `cargo test --lib fingerprint` 98 passed; `cargo test --lib browser::process` 27 passed.
