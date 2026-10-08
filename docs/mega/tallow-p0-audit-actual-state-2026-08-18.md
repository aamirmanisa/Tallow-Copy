# Tallow P0 Audit — Actual State (Aug 18 2026)

> **Purpose.** The skills (`tallow-codebase`, `tallow-security`) and the upgrade plan document
> several "P0 bugs" (sticky-session deletion, Tor-mode fingerprint contradiction, http2-fingerprint
> off by default). This audit verifies each against the **live codebase** and records what actually
> needs fixing vs. what is already correct or a deliberate design decision.
>
> **Method:** direct source inspection + targeted `cargo test`. Findings below are the authoritative
> current state; where a skill line-number reference is stale, this document supersedes it.

---

## Verified findings

### 1. Sticky-session deletion bug — ✅ ALREADY FIXED (skill warning is stale)

- **Skill claim:** `antibot.rs:405` deletes the sticky session every call, defeating per-domain stickiness.
- **Actual:** `select_proxy_for_domain` (`src/browser/antibot.rs:425`) **reuses** a valid sticky
  binding and only removes it when dead/banned/expired/worse-tier (`:451`). The invalidation at
  `:754` is **intentional** — it fires only on CAPTCHA-solve failure (soft block) to pick a fresh proxy.
- **Test:** `browser::antibot::tests::per_domain_sticky_selection` passes — a regression guard that
  asserts a domain stays pinned to one egress across selections (`:996-1018`).
- **Verdict:** no action. The skill's line-405 reference predates the fix.

### 2. Tor-mode fingerprint contradiction — ✅ ALREADY FIXED

- **Skill claim:** Tor mode ships a Firefox JS profile on a Chromium engine (cross-layer inconsistency).
- **Actual:** `main.rs:5827-5840` matches the stealth profile to the **backend**:
  Camoufox backend → `tor_browser_profile()` (Firefox); Chromium backend under `--tor` →
  `tor_chrome_profile()` (Chrome-consistent: UTC, canvas/WebGL blocked). `StealthProfile::randomize()`
  (`stealth.rs:161`) explicitly preserves engine-consistent fields (`is_firefox_profile`, UA, viewport,
  WebGL) so per-session rotation never reintroduces a JS/engine contradiction.
- **Tests:** `browser::stealth::tests::randomize_rotates_identity_keeps_engine`,
  `tor_stealth.rs` tor-chrome-consistency tests.
- **Verdict:** no action. The `.tl` `StealthProfile.create` profiles are user-selected named profiles
  (firefox_windows vs edge_windows) and internally consistent by construction.

### 3. http2-fingerprint off by default — ⚠️ DELIBERATE DESIGN, not a bug

- **Skill claim:** real HTTP/2 fingerprints exist but the feature is off; shipping HTTP/1.1 is a tell.
- **Actual:** the feature is **intentionally** off. `Cargo.toml:211-212`: *"OFF by default so the ureq
  HTTP/1.1 path used by the interpreter/runtime stays byte-for-byte unchanged."* The real h2 client
  (`Http2ConnConfig`, `send_request_h2`) is gated behind `http2-fingerprint = ["dep:h2"]`.
- **Verdict:** enabling it globally is a **behavioral change with tradeoffs**, not an obvious fix.
  Options: (a) keep default off, document as a deployment choice; (b) expose it as a per-run flag;
  (c) enable by default and verify the full interpreter test suite still passes. **Needs a decision,
  not a blind flip.**

### 4. TrafficShaper dead code — ⚠️ REAL gap, but wiring is non-trivial

- **Actual:** `crates/tallow-net/src/privacy/traffic_analysis.rs::TrafficShaper` is complete (rate
  limiting, packet padding/unpadding) and re-exported (`privacy/mod.rs:11`) but has **zero runtime
  callers** on the transport path.
- **Caveat:** `ProxiedTcpTlsTransport::send` (`transport/proxied.rs:132`) uses a **length-prefixed
  framing** protocol (4-byte BE length + payload). Blindly padding packets there would **break
  framing** — the receiver reads the exact length. Shaping must be applied *above* the framing layer
  or the protocol must learn to carry shaped frames.
- **Verdict:** real improvement opportunity, but requires protocol-aware integration. Not a 5-minute fix.

### 5. Interpreter stack overflow — ⚠️ REAL, but large refactor

- **Actual:** recursive `eval_expr` can overflow the stack (each frame ≈300KB Rust stack). The skill
  notes a 128MB thread stack in main.rs mitigates production use but the recursive design remains.
- **Verdict:** VM trampoline is the correct fix but is a **large, risky refactor** to a 2MB `interp.rs`.
  Must be scheduled as its own task with the full interpreter test suite as the gate.

---

## Corrected P0 list (what actually needs doing)

| Priority | Item | Effort | Risk |
|---|---|---|---|
| **P0** | Interpreter stack overflow (VM trampoline) | Large | High — needs full test suite gate |
| **P1** | TrafficShaper protocol-aware wiring | Medium | Medium — must respect length-prefix framing |
| **P1** | http2-fingerprint enablement decision | Small | Medium — changes default fetch behavior |
| **P2** | Wire mobile/residential tiers fully into live egress | Medium | Low-Medium |
| **P2** | Population-level anti-correlation across instances | Medium | Medium |

**Items already fixed (no action):** sticky-session bug, Tor-mode fingerprint contradiction.

**P0 fix applied (2026-08-18):** rand 0.9 deprecations fixed (3 sites) — `stealth.rs`
(`thread_rng()`→`rng()`, `r#gen()`→`random()`) and `tallow-protocol/src/room/code.rs`
(`thread_rng()`→`rng()`). Compiles clean; removes API deprecations that would break on the
rand 0.10 upgrade already in the lockfile.

---

## Recommendation

The most valuable, lowest-risk next step is **not** a risky surgery on Tallow's working 2MB
interpreter/transport. It's:
1. **Omnix Phase 1** (greenfield — build the trust-score SDK, JS agent, L0/L1 cascade) — no risk to
   Tallow's build, and it exercises the adversary-detection-signals feature registry directly.
2. **Tallow P0s** get scheduled as **isolated, well-tested changes** (VM trampoline first), each gated
   on the full interpreter test suite — not done inline while building Omnix.
