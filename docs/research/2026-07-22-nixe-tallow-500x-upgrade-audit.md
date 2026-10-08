# Nixe + Tallow: research-first “500x” upgrade audit

**Date:** 2026-07-22  
**Scope:** `/mnt/Personal/Nixe` and `/mnt/Personal/Tallow`  
**Mode:** no source edits; validation builds may have refreshed existing generated outputs; this report is the only intentional source-tree artifact  
**Recommendation:** **Do not release or deploy the current standalone Tallow tree until the P0 gates in this report are complete.**

---

## 1. Executive verdict

The biggest opportunity is not another wave of features. Both workspaces already contain unusually broad capability. The limiting factor is **trust density**: how much of the claimed behavior is committed, reproducible, secured, tested end-to-end, observable, and maintainable.

“500x better” should therefore mean:

1. **One truthful, releasable baseline** instead of thousands of mixed worktree changes and generated artifacts.
2. **Security properties enforced by protocol and tests**, not only described in documentation.
3. **Clear product boundaries** between:
   - the Tallow programming language/runtime in Nixe,
   - Tallow Search,
   - HackTheCart,
   - the standalone Tallow encrypted-transfer product.
4. **Evidence-native execution** for Nixe: every extraction result has provenance, policy, cost, replay, and quality evidence.
5. **A layered transfer protocol** for standalone Tallow: authenticated pairing, transport negotiation, encrypted session, chunk protocol, resume, and receipts are independently specified and tested.
6. **A small set of hard release gates** that cannot be bypassed by optimistic documentation or local generated output.

### Current scorecard

| Area | Current state | Target state |
|---|---|---|
| Product ambition | Exceptional breadth | Narrow, differentiated product contracts |
| Build reproducibility | Broken/inconsistent in key paths | Clean checkout builds on every supported target |
| Security posture | Strong primitives and substantial hardening, but a critical browser handshake mismatch | Audited protocol with PAKE/transcript binding and testable claims |
| Test volume | Large | Smaller number of authoritative unit, contract, integration, chaos, and interop gates |
| Repository hygiene | Critical | Clean, partitioned workspaces with external artifact/data storage |
| Data provenance | Partial and fragmented | Mandatory evidence envelope and lineage graph |
| Operational readiness | Uneven | SLOs, privacy-safe telemetry, readiness, capacity and fault tests |
| Documentation | Extensive but conflicting | Generated-from-contract docs plus canonical ADR/spec index |

---

## 2. What was inspected and verified

### Repository state

#### Nixe

- Root branch: `master`.
- Baseline observed: `a61f875` (`feat(stdlib): extend http html parity follow-up`).
- Remote identity observed as `tallowteam/tallow-app`, while root Cargo metadata points at `tallow-lang/tallow`.
- Approximately **40 GB**.
- Initial status audit found **1,591 porcelain entries**: 745 untracked, 544 modified, 302 deleted.
- The current source expansion is massive: the root diff includes roughly +36k/-11k lines under `src`, +21k/-21k under `crates`, +14k/-2k under `tallow-search`, and +21k/-14k under `hackthecart`.
- `tallow-search` had only 94 tracked files but about **99,415 untracked files** in the current tree.
- `hackthecart` had 481 tracked files and about **1,230 untracked files**.
- Embedded independent repositories include `heretic`, `hermes-agent`, `luma`, `luma/app`, and `firecrawl-self-hosted`; several other product trees are untracked by the Nixe root.

#### Standalone Tallow

- Branch: `feature/triune-agent-v0-v12`.
- Baseline observed: `c3063324baf1`.
- Remote: `tallowteam/Tallow`.
- Approximately **35 GB**, dominated by `target`, `tmp`, `archive`, and browser dependencies/artifacts.
- Audit status: **1,039 entries**: 736 deleted, 277 modified, 26 untracked.
- This is not a release candidate; baseline and current worktree behavior must be separated before judging regressions.

### Commands actually run

| Check | Result |
|---|---|
| Nixe `cargo metadata --no-deps` | Pass |
| Nixe `cargo check --locked --workspace` | Pass, with warnings |
| Nixe `cargo test --locked --workspace --lib` | Fail: platform-specific assertion and recursive interpreter stack overflow observed |
| Nixe full test enumeration | About 6,048 tests discovered; run aborted before a trustworthy final result |
| Focused Nixe interpreter/codegen tests | Fail in current tree |
| Tallow Search API `cargo test -p tallow-search-api` | Pass: 134 unit tests plus focused integration suites; 3 live/browser tests ignored |
| HackTheCart API `cargo test -p hackthecart-api` | Pass: unit and route suites; warnings and future-incompatibility warning remain |
| Tallow Search web `npm run check && npm run build` | Fail: missing Rollup native optional dependency in existing `node_modules` |
| HackTheCart web `npm run build` | Fail: missing `node_modules/astro/astro.js` |
| Standalone Tallow `cargo check --locked --workspace` | Fail |
| Standalone Tallow `cargo test --locked --workspace --no-run` | Fail |
| Standalone Tallow website type check | Pass |
| Standalone Tallow website unit tests | Pass: 454 tests |
| Standalone Tallow website build | Pass; generated large bundles |
| Standalone Tallow WASM/JS SRI hashes | Current checked-in files match the current manifest |

### Scope limitation

“Entire folder” was handled as a workspace audit, not a naïve line-by-line review of generated data, `target`, `node_modules`, browser profiles, screenshots, archives, vendored projects, and output artifacts. Those areas were inventoried and measured; first-party source, contracts, tests, workflows, security docs, and product boundaries received the deep review.

---

## 3. P0 findings — fix before release or expansion

## P0.1 Standalone Tallow’s browser pairing protocol does not match its security documentation

This is the highest-risk issue.

### Evidence

- `website/src/lib/hooks/use-transfer.ts:648-651` explicitly says:
  - `DUMMY PAKE — NOT REAL CPace`
  - random placeholder material is generated instead.
- The sender then accepts the peer KEM public key and derives a session key from the KEM result at `use-transfer.ts:665-675`.
- `docs/SECURITY_ARCHITECTURE.md:81-149` describes a CPace + hybrid KEM flow, transcript binding, role-separated confirmation, and says the TypeScript sender/receiver do **not** use dummy PAKE material.
- The docs and implementation are therefore directly contradictory.
- The manual 6-character code is estimated in source at roughly 37 bits. Hashing it before sending a room identifier hides the phrase from passive observation but does not, by itself, authenticate the peer against an active malicious rendezvous/relay.

### Risk

A malicious or compromised relay may be able to substitute handshake keys unless users independently verify safety numbers. “End-to-end encrypted” is not equivalent to “authenticated against an active relay.” Strong ML-KEM primitives do not repair an unauthenticated handshake.

### Required fix

1. Stop exporting a session key until an actual password-authenticated handshake succeeds.
2. Implement a reviewed PAKE such as CPace or OPAQUE in Rust/WASM, or use another mature, formally specified construction.
3. Bind into the transcript:
   - protocol version,
   - room identifier,
   - both roles,
   - both ephemeral/public KEM keys,
   - transport negotiation,
   - capabilities,
   - all nonces,
   - file/manifest commitment where appropriate.
4. Add explicit key confirmation in both directions.
5. Fail closed on downgrade, role confusion, malformed transcripts, duplicate peers, and “room crowded” conditions.
6. Increase manual phrase strength; use at least four words from an EFF/Diceware-scale list. QR/deep-link pairing may carry higher-entropy material while preserving a manual path.
7. Until fixed, change product copy to accurately say that relay authentication requires safety-number verification.

### Acceptance gate

- An active MITM relay test cannot establish two different authenticated sessions with the endpoints.
- Wrong-code, replay, downgrade, substituted-key, role-reflection, and duplicate-peer tests all fail closed.
- Browser and CLI interoperate from independent implementations using published vectors.
- The threat model and marketing copy are generated from the same versioned protocol property matrix.

---

## P0.2 Standalone Tallow has no trustworthy clean-checkout build baseline

### Evidence

- `cargo check --locked --workspace` fails in the current worktree.
- `crates/tallow-relay/src/main.rs` declares `mod hop_bridge;` and `crates/tallow-web/src/lib.rs` declares `pub mod kex;`.
- `crates/tallow-relay/src/hop_bridge.rs` and `crates/tallow-web/src/kex.rs` are absent from `HEAD` even though the current modified modules require them.
- `Cargo.lock` is modified, and a clean archived `HEAD` could not build with `--locked` because the committed lockfile was stale for the manifest.
- The current `hop_bridge.rs` also produced a Rust syntax error in the local check.

### Required fix

Create a clean stabilization branch from an explicit commit. Move changes in by coherent slices; never use the 1,039-entry worktree itself as the release source.

Mandatory gate from a fresh clone/archive:

```bash
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace
```

Then build the WASM and website using the exact documented toolchain.

### Acceptance gate

The tag’s source archive, a fresh clone, and CI all produce the same passing result and artifact digest.

---

## P0.3 WASM deployment can produce a deterministically unusable application

### Evidence

- Runtime SRI validation is real and currently works: the checked-in WASM and JS match `website/public/pkg/manifest.json`.
- Workflows rebuild and optimize WASM, but the inspected deploy paths do not reliably regenerate the SRI manifest after final optimization.
- `BUILD.md` says `wasm-bindgen-cli 0.2.114` must match `Cargo.lock`; CI/deploy installs `0.2.108`.
- `.github/workflows/deploy.yml` points npm caching at nonexistent `website/package-lock.json` and runs `npm ci`, while the actual website uses `pnpm-lock.yaml` and CI uses pnpm.
- `wasm-opt` is downloaded through an unverified `curl | tar` pattern.

SRI scope must also be stated honestly: because the hash manifest and binaries are served by the same origin, this protects against stale/partial deployment and single-object corruption, not a fully compromised origin/CDN that can replace both. Stronger distribution authenticity needs signed release metadata or an expected digest anchored outside that origin.

### Required fix

Build through one hermetic script used by local development, CI, deployment, and release:

1. Pin Rust by exact version, not `stable`.
2. Read the `wasm-bindgen` version from `Cargo.lock` and install that exact CLI.
3. Verify Binaryen download checksum/signature or use a pinned container/tool action.
4. Build WASM.
5. Generate bindings.
6. Optimize final bytes.
7. Compute SRI over the final JS and WASM.
8. Build the website with pnpm and frozen lockfile.
9. Run a browser smoke test that actually loads the built WASM with SRI.
10. Upload immutable artifacts; deployment consumes those artifacts rather than rebuilding.

### Acceptance gate

CI launches `website/dist`, loads the production SRI path, performs an authenticated handshake and small transfer, then verifies final file hash.

---

## P0.4 HackTheCart’s config validator can print production secrets

### Evidence

- `hackthecart/api/src/config.rs:3+` derives `Debug` on a config containing database URL, Stripe secret, webhook secret, email API key, session signing key, and magic-link secret.
- `hackthecart/api/src/main.rs:19-24` prints the entire config with `{:#?}` during `validate-config`.

### Required fix

- Remove derived `Debug` from secret-bearing types.
- Wrap secrets in `secrecy::SecretString` or equivalent redacting types.
- Implement an explicit redacted diagnostics view containing presence/validity only.
- Add a regression test that injects sentinel secrets and proves no stdout/stderr/log output contains them.
- Scan shell history, CI logs, deployment logs, screenshots, and captured artifacts; rotate exposed credentials if this command was run in a real environment.

### Acceptance gate

A log-capture test fails the build if any configured sentinel secret appears in diagnostics.

---

## P0.5 Untracked source and sensitive artifact paths require credential containment

### Evidence

- Untracked `src/bin/kroger_prices.rs:185-188` passes an apparent literal third-party client identifier and secret to `basic_auth`. The value was deliberately not copied into this report. The file is absent from `HEAD`, but an untracked credential is still an exposure risk.
- `tallow-search/jcad_cookies.txt` and the root `.ssh/` path were untracked and **not ignored**.
- The tracked tree contains screenshots with names such as `hetzner-token-reveal.jpg` and `hetzner-token-created.jpg`. Their contents were not inspected during this audit.

### Required fix

1. Treat the apparent hard-coded credential as compromised if it is real: revoke/rotate it before further use.
2. Move credentials to the designated secret provider/environment and prohibit literals in source.
3. Explicitly ignore local cookie, SSH, browser-profile and credential-export paths.
4. Run local history and artifact secret scanning without publishing matches into CI logs.
5. Add blocking pre-commit and CI secret scanning with reviewed allowlists.
6. Review tracked screenshots locally; remove them from current history where appropriate and rotate anything ever exposed.

### Acceptance gate

Secret-scanner canaries are detected, real secret paths are ignored, and no credential material appears in Git history, build artifacts, screenshots or logs.

---

## P0.6 Dirty Tallow Search authorization and SSRF controls are unsafe to merge

These findings apply to dirty working-tree code, not the tracked baseline.

### Evidence

- `tallow-search/api/src/routes/mod.rs:197-210` grants administrator behavior to the literal username `admin` before checking configured administrator identities.
- `tallow-search/api/src/routes/mod.rs:213-269` validates DNS-resolved addresses for SSRF protection, but downstream clients can resolve the hostname again when establishing the request. This creates DNS-rebinding/time-of-check-time-of-use exposure.

### Required fix

- Store authorization as immutable user IDs plus persisted roles/claims; deny by default and test signup, rename, case folding and privilege-escalation paths.
- Centralize outbound requests in one policy-enforcing client.
- Resolve once, validate every candidate address, connect to the validated socket address while preserving TLS hostname verification, and repeat validation for every redirect.
- Block private, loopback, link-local, multicast, metadata-service and operator-denied ranges for IPv4 and IPv6.

### Acceptance gate

Username selection cannot grant privileges, and DNS-rebinding/redirect tests cannot reach a prohibited address.

---

## P0.7 Repository state is too uncontrolled to support safe integration

### Evidence

- Nixe: 1,591 status entries; Tallow: 1,039.
- Nixe contains nested clones, browser profiles, screenshots, generated data, large product trees, and tens of thousands of untracked files.
- About 104 modified Nixe files appeared to be line-ending-only changes; no `.gitattributes` policy was found.
- Tracked noise includes hundreds of planning/playwright/screenshot artifacts.

### Required fix

1. Make immutable backups of both dirty worktrees before cleanup.
2. Produce a path-level ownership table: product, owner, source-of-truth repo, build command, test command, artifact policy.
3. Split independent repositories using normal clones/submodules/subtrees only when a deliberate dependency exists.
4. Move generated data, screenshots, browser profiles, benchmark outputs, and archives to content-addressed object storage or a local artifact registry.
5. Commit `.gitattributes`, `.editorconfig`, and canonical formatter/toolchain files.
6. Add pre-commit checks for oversized/generated/secret-like files.
7. Merge work in vertical slices that each pass clean-checkout gates.

### Acceptance gate

A fresh clone contains only source, fixtures small enough for review, lockfiles, schemas, docs, and reproducible generation instructions; `git status` remains clean after the complete validation command.

---

## 4. P1 findings — foundational architecture

## P1.1 Resolve the Tallow/Nixe product identity collision

There are two unrelated “Tallow” products:

- Nixe root: privacy-oriented programming language/compiler/runtime plus browser/data automation.
- Standalone `/mnt/Personal/Tallow`: encrypted file-transfer/chat product.

The Nixe remote, package repository metadata, root documentation, and embedded product names disagree. This creates release, discovery, dependency, and security-reporting confusion.

### Recommendation

Adopt a product taxonomy and enforce it in package names, repos, domains, docs, and telemetry. One practical arrangement:

- **Nixe** — evidence-native policy workflow platform.
- **Tallow Language** — DSL/runtime within Nixe.
- **Nixe Search** — data acquisition/search service.
- **HackTheCart** — grocery intelligence application.
- **Tallow Transfer** — encrypted transfer product.

Do not couple them by repository-relative source imports. Shared components should be independently versioned crates/packages with explicit compatibility matrices.

---

## P1.2 Turn Nixe into an evidence-native, policy-compiled workflow runtime

Competing directly as “another crawler,” “another dataframe,” or “another agent framework” wastes Nixe’s most interesting assets: policy passes, privacy controls, browser execution, domain workflows, and contract-validation work.

### Best differentiated position

**A typed workflow runtime where every external fact is accompanied by evidence, policy decisions, replay data, and quality status.**

A canonical result envelope should contain:

```text
value
source_url / source_id
retrieved_at
content_hash
extractor_id + version
schema_id + version
policy_decisions
transport_path
browser_escalation_reason
cost: bytes, requests, browser_seconds, tokens
quality assertions
lineage parents
redactions
artifact references
```

### Architecture

1. **Planner:** turns a typed Tallow program into a versioned execution plan.
2. **Policy compiler:** grants explicit network/filesystem/browser/secret capabilities.
3. **Durable executor:** appends events and checkpoints before side effects.
4. **Fetch ladder:** cache/API/HTTP first, browser only for reason-coded escalation.
5. **Extractor:** produces typed records plus evidence.
6. **Quality gate:** schema, freshness, completeness, cross-source agreement.
7. **Lineage store:** W3C PROV/OpenLineage-inspired run, dataset, source and transformation graph.
8. **Export layer:** Arrow record batches and Parquet for analytics; JSON only at boundaries.

This is more defensible than a generic scraping product.

---

## P1.3 Break up the root compiler/runtime megafiles

### Evidence

Tracked current source measurements found:

- `src/interp.rs`: about 52,438 lines.
- `src/codegen.rs`: about 26,592 lines.
- `src/main.rs`: about 15,253 lines.
- Several stdlib modules range from roughly 6k to 12k lines.
- The test suite can trigger recursive interpreter stack overflow.
- `src/browser/ml/embeddings.rs` references `feature = "real-ml"`, but Cargo does not define that feature; the “real” path is still a placeholder.

### Recommendation

Introduce explicit compiler stages and bounded interfaces:

```text
source -> lexer -> parser -> typed AST -> policy/consent passes
       -> HIR -> capability/effect IR -> execution IR
       -> interpreter | native backend | WASI component
```

- Replace recursive interpreter hot paths with an explicit VM stack/trampoline.
- Split builtins into capability-scoped registries.
- Create testable crates for parser/type system/IR/policy/runtime adapters.
- Keep a small CLI crate; move command implementations into libraries.
- Define recursion, memory, request, browser-time, and artifact budgets in execution context.
- Delete or implement undeclared/placeholder feature paths; CI must compile every declared feature combination that users can select.

### Acceptance gate

No first-party Rust source file exceeds an agreed threshold without an ADR; recursion fuzz/property tests cannot crash the process; compiler stage contracts have snapshot and compatibility tests.

---

## P1.4 Version contracts instead of adding routes directly

### Evidence

- Tallow Search grew from roughly 23 route modules in the tracked baseline to over 100 changed/untracked route surfaces.
- Dedicated Tallow Search test-path files were untracked rather than part of the trustworthy baseline.
- HackTheCart’s router had roughly 40 route literals while its OpenAPI document exposed roughly 11 paths.
- Frontends contain many direct URL strings and fallback base-URL conventions.

### Recommendation

- One authoritative OpenAPI/JSON Schema registry per service.
- Generate Rust DTOs where practical and TypeScript/Python/Rust clients.
- Add consumer-driven contract tests and compatibility snapshots.
- Require idempotency keys for mutation/job-start endpoints.
- Standardize errors using RFC 9457 Problem Details.
- Version async events and SSE messages as carefully as HTTP responses.
- Reject breaking changes unless an explicit compatibility/migration test exists.

### Acceptance gate

Every registered production route is present in OpenAPI; generated clients compile and pass against a test server; schema-diff CI blocks undocumented breaking changes.

---

## P1.5 Move all schema changes into migrations

### Evidence

Multiple Tallow Search request paths run `CREATE TABLE IF NOT EXISTS`, including election, lobbying, SEC, insider-trade, jet, and sentiment routes.

### Risk

Request-time DDL produces race conditions, hidden privilege requirements, unpredictable latency, schema drift, and deployments that appear healthy until a rarely used endpoint is hit.

### Required fix

- Use ordered, transactional migrations run as an explicit deployment stage.
- Give application identities DML-only privileges.
- Add migration checksum, forward-only policy, rollback/restore rehearsal, and ephemeral-database CI.
- Store data contract version separately from physical schema version.

---

## P1.6 Make browser execution a scarce, isolated capability

Research from Crawlee, Firecrawl, and Playwright supports a browser pool, session isolation, retries, and incremental crawling. Nixe should add stronger policy and evidence rather than merely more anti-bot tactics.

### Recommendation

- HTTP/API/cache-first route.
- Reason-coded escalation: JS-required, authenticated session, anti-bot challenge, rendered layout, interactive workflow.
- Isolated Playwright BrowserContexts per trust/session boundary.
- Per-domain budgets for requests, pages, bytes, retries, browser seconds, proxy spend and artifact retention.
- Robots policy per RFC 9309 plus operator allow/deny policy.
- Content-addressed cache and incremental recrawl using ETag/Last-Modified/content hash.
- Quarantine evasion/fingerprinting research from the normal product path.
- Preserve HAR/screenshot/DOM only by policy; redact tokens and personal data before persistence.

---

## P1.7 Add a durable local execution journal before adopting a heavy workflow engine

Temporal’s event-history replay is the relevant model, but adopting Temporal immediately would add a second complex control plane.

Start with:

- append-only run events,
- idempotency keys,
- checkpoint-before-side-effect,
- deterministic replay from stored inputs/content hashes,
- heartbeat and lease semantics,
- retry classes and dead-letter state,
- cancellation and compensation,
- parent/child run lineage.

Adopt Temporal only when distributed workers, multi-day workflows, external signals, and operational scale justify it.

---

## P1.8 Replace embedded/generated data code with columnar data assets

Large generated route/source catalogs and JSON/SQL snapshots should not live as giant source modules or untracked trees.

### Recommendation

- Arrow as the in-memory interchange contract.
- Parquet as the versioned dataset artifact.
- DuckDB for local analytical joins/querying.
- Polars lazy plans for optimized transformations.
- Data assets addressed by hash and described by schema, source, license, retrieval time and quality report.
- Small deterministic fixtures remain in Git; full snapshots go to artifact storage.

This gives predicate/projection pushdown, streaming, lower memory, faster tests, and interoperable data products without reinventing dataframe engines.

---

## 5. Standalone Tallow: product and protocol roadmap

## P1.9 Split the transfer protocol into independently versioned layers

The current product mixes room discovery, code authentication, KEM, transport, transfer framing, resume, chat, clipboard, storage, contacts and UI state.

Specify these layers independently:

1. **Rendezvous:** room creation/join, duplicate peer and occupancy rules.
2. **Authenticated pairing:** PAKE or high-entropy out-of-band secret.
3. **Transport negotiation:** WebRTC, WebTransport/QUIC, WebSocket relay, LAN.
4. **Encrypted session:** hybrid key establishment, transcript, confirmation, rekey.
5. **Transfer:** manifest, chunk identity, flow control, ACK/SACK, compression.
6. **Resume:** durable manifest, verified chunk bitmap, source revalidation.
7. **Receipts:** final whole-file hash, completion acknowledgement, audit-safe diagnostics.
8. **Optional messaging:** separate protocol/version and security claims.

Publish canonical binary encodings, state machines, limits, downgrade rules, test vectors and an interop harness.

Report transport paths truthfully. A WebSocket server forwarding encrypted bytes is a **WebSocket relay**, not peer-to-peer transport. Distinguish at least `direct-webrtc-host`, `direct-webrtc-srflx`, `turn-relay`, `webtransport-relay` and `websocket-relay` in UI, diagnostics and benchmarks.

---

## P1.10 Make resume real across disconnect, process crash and page reload

### Evidence

- Browser code writes resume checkpoints and can advance from `lastAckedIndex`.
- Source `File` handles remain in React refs and session keys are intentionally not persisted.
- OPFS initialization removes prior incomplete transfer data in some paths.
- Therefore current checkpointing can help reconnect within a live page but is not a complete crash/reload resume design.

### Required design

A durable resume record needs:

- protocol version,
- transfer and manifest IDs,
- file list with size/mtime/path policy and whole-file hash or robust fingerprint,
- chunk size and per-chunk hashes,
- verified receiver bitmap, not only a contiguous index,
- negotiated compression/encryption parameters,
- expiration,
- authenticated metadata,
- source-handle validity or explicit reselection flow.

Do **not** persist a reusable raw session key. On resume, perform a new authenticated handshake, derive new traffic keys, bind the previous manifest/transfer ID into the transcript, and revalidate retained chunks.

### Acceptance gate

Automated tests kill/reload sender, receiver and relay at random chunk boundaries, resume with new keys, and verify final whole-file hashes across Chrome, Firefox and Safari-compatible paths.

---

## P1.11 Correct file-size and performance claims

### Evidence

- README claims “any size” and 10 GB+ behavior.
- Current browser code sets `TRANSFER_BUNDLE_LIMIT_BYTES` to **1 GiB** in `website/src/lib/constants.ts:26-30` and the UI enforces it.
- Some large-transfer tests use reduced payloads under constrained conditions; benchmark prose includes estimates rather than reproducible published runs.
- Current build produced several app bundles around 350–440 KB minified plus WASM and other assets; the largest app surfaces deserve route-level budgeting.

### Recommendation

- Truthfully publish a browser/OS capability matrix.
- Define tested tiers: 100 MB, 1 GB, 10 GB, 100 GB where platforms permit.
- Benchmark loopback, LAN, WAN, relay, packet loss, high RTT, mobile thermal/memory pressure and background-tab throttling.
- Publish hardware, browser, versions, chunk size, transport, cipher, loss/RTT, sample count and p50/p95.
- Use adaptive chunk/window sizing based on bandwidth-delay product and backpressure.
- Add bundle budgets and lazy-load chat, diagnostics, settings, markdown/highlighting, docs search and optional crypto features.

Only claim a size/speed after its exact scenario passes as a scheduled benchmark.

---

## P1.12 Reduce cryptographic novelty and externalize review

Positive foundations include Rust crypto separation, zeroization work, Wycheproof/property/fuzz tests, SRI, CSP hardening, threat-model documents, and hybrid primitives. The problem is the gap between breadth and externally validated protocol composition.

### Recommendation

- Use standardized ML-KEM parameters from FIPS 203; benchmark whether ML-KEM-1024 is justified versus ML-KEM-768.
- Use a conservative hybrid combiner and document each security property separately.
- Do not imply PQ key establishment automatically provides PQ authentication, anonymity, traffic-analysis resistance, forward secrecy, or post-compromise security.
- Commission an independent protocol and implementation audit. Label the existing “Trail of Bits-inspired” report as an internal review, not third-party assurance.
- For group chat, use MLS (RFC 9420) rather than inventing a group ratchet. For simple ephemeral one-to-one transfer chat, keep the protocol small.
- Maintain one canonical threat model; remove conflicting case-variant documents.

---

## P1.13 Harden relay admission, byte budgets and capacity modeling

### Evidence

- The relay can start open when no password is configured.
- The container template limits memory to 512 MiB while the production template allows up to 5,000 rooms and describes room buffers large enough to make the theoretical allocation incompatible with that limit.
- `max_room_buffer_bytes` is defined/validated but is not consistently applied by the room manager.
- Messages up to 20 MiB are accepted.
- The configured global connection limit is enforced on QUIC, but WebSocket lacks an equivalent shared global admission gate.

### Required fix

- Require explicit `--allow-open-relay`; otherwise fail closed without authentication/tenant policy.
- Use one global semaphore across QUIC, WebSocket, WebTransport and presence.
- Enforce queued **bytes**, not only message counts, at per-room, per-peer, per-IP and global levels.
- Reject new rooms and shed load under memory/FD/event-loop pressure.
- Test the actual container limit with adversarial room/message distributions and slow consumers.

### Acceptance gate

The relay remains within memory/FD limits under maximum configured occupancy, slow-reader attacks and cross-transport connection floods.

---

## 6. P1/P2 engineering quality upgrades

## 6.1 Test architecture

Adopt five explicit layers:

1. **Unit/property/fuzz:** parsers, codecs, crypto invariants, policy decisions.
2. **Contract:** OpenAPI, JSON Schema, event schemas, language snapshots, wire vectors.
3. **Integration:** real Postgres/Meilisearch/relay/browser containers, migrations and auth.
4. **System/chaos:** process kills, loss, latency, reordering, full queues, disk pressure, stale schema, expired credentials.
5. **Benchmark/quality:** latency, throughput, memory, bundle size, extraction accuracy, source freshness, false-positive/false-negative rates.

A test that only recognizes fixture text is not evidence that the production path works. Track ignored/skipped tests as debt with owners and expiry dates.

## 6.2 CI and supply chain

Required gates:

- exact Rust, Node, pnpm, wasm-bindgen, Binaryen and browser versions;
- `cargo fmt`, check, clippy, tests for all targets/features;
- `cargo-deny` for licenses, bans, sources and advisories;
- RustSec and package audit as blocking gates with explicit time-bounded exceptions;
- action references pinned by commit SHA;
- SBOM in SPDX or CycloneDX;
- signed artifacts/images with Sigstore/Cosign;
- SLSA provenance;
- reproducible-build comparison;
- secret scan and generated/large-file policy;
- schema/API compatibility diff;
- WASM SRI production smoke test;
- release artifacts promoted from CI, never rebuilt later.

Current coverage gaps must be fixed as part of that gate:

- The tracked Nixe workflows do not test Tallow Search; ten apparent production/search workflows are untracked and therefore provide no protection.
- HackTheCart CI omits or incompletely covers workspace members including `migrate`, `fastembed` and `indexer`.
- Replace hand-maintained package loops with locked `--workspace --all-targets` commands and path-filtered frontend jobs.
- Tallow Search and HackTheCart frontend installs must use their committed lockfile and one package manager with no `npm ci || npm install` fallback.

## 6.3 Observability and SLOs

Standalone Tallow can preserve user privacy while observing service health. Relay metrics need no file names, room codes, IP addresses or message content.

Track low-cardinality:

- active connections/rooms,
- handshake success/failure class,
- duplicate/crowded-room rejection,
- transport selected/fallback reason,
- queue depth and backpressure,
- bytes accepted/rejected,
- disconnect reason,
- transfer duration buckets,
- event-loop lag, memory, file descriptors and CPU.

Add `/live`, `/ready`, and protected `/metrics`; JSON logs; privacy-safe correlation IDs; capacity dashboards; burn-rate alerts.

For Nixe, propagate one trace/run ID through planner, policy, HTTP/browser, extraction, quality, storage and export. Attach artifact/content hashes, never raw secrets or sensitive payloads.

The existing services do not yet provide this coherently: HackTheCart implements Sentry/OTLP setup in `api/src/observability.rs` but startup does not call it, while Tallow Search lacks a unified request-ID/metrics/tracing layer and constructs provider clients in multiple routes. Initialize telemetry once, retain/flush guards, and use shared provider clients with connection pools, deadlines, retries and circuit breakers.

## 6.4 Accessibility and UX

Tallow has good foundations: skip link, focus styles, reduced-motion support and accessibility tests. Strengthen evidence with:

- axe on every principal state,
- keyboard-only complete transfer,
- screen-reader announcements for handshake/progress/errors,
- focus restoration across panels/dialogs,
- 200% zoom/reflow,
- high contrast and forced colors,
- reduced motion,
- mobile viewport and touch target checks,
- real engine coverage rather than many branded Chromium profiles.

For both products, expose a “why” panel for every automatic decision: transport fallback, browser escalation, policy block, retry, quality rejection and resume limitation.

## 6.5 Capability-safe extension model for Nixe

Use two tiers:

1. **Out-of-process SDK** for normal connectors/providers via versioned OpenAPI/JSON Schema and async events.
2. **WASI Component Model plugins** for in-process transforms via WIT interfaces and host-granted capabilities.

Capabilities should cover exact domains, methods, secrets, filesystem paths, browser use, memory, CPU, time and output size. Deny ambient authority.

---

## 7. Competitive research translated into product decisions

| System/standard | Useful lesson | Nixe/Tallow application |
|---|---|---|
| Magic Wormhole | Human-readable codes should authenticate through PAKE, not merely name a room | Real PAKE and explicit relay-MITM tests |
| croc | Relay-assisted transfer, resume, multiple files, local relay and simple CLI are core expectations | Make resume and relay selection protocol-level, not UI-only |
| LocalSend | Local discovery and no-account cross-platform UX are powerful | LAN fast path and stable discovery spec; do not rely only on public relay |
| PairDrop/ShareDrop | Browser-native pairing is convenient but signaling/room semantics matter | Explicit duplicate-peer and room-occupancy rules; QR/high-entropy pairing |
| WebRTC data channels | SCTP has message-size, backpressure and negotiation constraints | Ordered/unordered policy, bufferedAmount backpressure, capability tests |
| WebTransport | Streams and datagrams over HTTP/3 can improve relay transport but support varies | Treat as negotiated transport, never sole path |
| Signal PQXDH | PQ key agreement must state authentication and forward-secrecy limitations precisely | Property-by-property threat model; avoid umbrella “post-quantum secure” claims |
| MLS RFC 9420 | Standardized asynchronous group key establishment | Use only if group messaging remains a strategic product |
| FIPS 203 | Standard ML-KEM parameter sets and requirements | Pin standard primitive/parameter, publish vectors and benchmark choice |
| SLSA | Provenance is a build property, not a release-note claim | Hermetic CI, signed provenance, immutable promotion |
| Crawlee | Request queues, sessions, autoscaling and browser lifecycle are mature crawler primitives | Reuse patterns/libraries; differentiate on policy/evidence |
| Firecrawl | Crawl/map/extract workflows and incremental discovery are commodity features | Avoid cloning breadth; own verifiable evidence and typed contracts |
| Playwright | BrowserContext isolation is the correct test/session primitive | Context per trust boundary and reusable browser pools |
| Arrow/Parquet | Standard columnar interchange avoids copies and schema drift | Canonical batch/dataset layer |
| Polars | Lazy optimization and streaming are better than ad hoc transformations | Compile Tallow transforms to lazy plans where possible |
| DuckDB | In-process analytics over Parquet/JSON is excellent for local evidence workflows | Local joins, quality checks and investigative querying |
| Temporal | Durable execution is event history plus deterministic replay | Build local journal first; adopt Temporal only at distributed scale |
| W3C PROV / OpenLineage | Provenance needs entities, activities, agents, runs and datasets | Nixe evidence graph and impact analysis |
| WASI Component Model | Typed component boundaries and capabilities | Sandboxed Nixe transform/plugin ABI |
| OpenTelemetry | Vendor-neutral traces, metrics and logs | End-to-end run/transfer observability with privacy controls |
| RFC 9309 | Robots behavior is standardized | Standards-compliant, auditable crawl policy |

---

## 8. Execution roadmap

## Phase 0 — Preserve and establish truth (days 0–7)

1. Snapshot both dirty worktrees and record hashes outside the repos.
2. Freeze release/deploy from standalone Tallow.
3. Revoke/rotate the apparent credential in untracked source if real; move it to the secret provider and secure local cookie/SSH/screenshot paths.
4. Fix HackTheCart secret-printing immediately and rotate any credential plausibly exposed through diagnostics.
5. Block the dirty Tallow Search username-admin and DNS-rebinding/SSRF paths from merge until fixed and tested.
6. Create path ownership/source-of-truth map.
7. Create clean stabilization branches from explicit commits.
8. Correct public Tallow security, P2P and size claims.
9. Commit exact toolchain/package-manager policy.
10. Turn clean-checkout build/test into required CI.

**Exit criteria:** clean branches build from archive; no secret output; no known false security claims.

## Phase 1 — Security and release spine (weeks 2–4)

1. Specify pairing/session protocol v1 with security property matrix.
2. Implement PAKE, transcript binding, confirmation and downgrade tests.
3. Consolidate WASM build/SRI pipeline.
4. Make audits blocking; add cargo-deny, SBOM, signatures and provenance.
5. Publish canonical threat model and wire vectors.
6. Add protected relay health/readiness/metrics and capacity tests.

**Exit criteria:** active-MITM suite passes; immutable CI artifact passes production smoke; external audit scope is ready.

## Phase 2 — Contract and repository spine (weeks 3–6, parallel)

1. Split/declare repo boundaries and clean generated artifacts.
2. Align names, metadata, root README, CODEOWNERS and support/security channels.
3. Make OpenAPI/schema registries authoritative.
4. Move all DDL to migrations.
5. Generate clients and compatibility tests.
6. Add line-ending/generated/large-file guards.

**Exit criteria:** route coverage is 100%; fresh database migration test passes; full validation leaves clean Git state.

## Phase 3 — Nixe evidence runtime (weeks 5–10)

1. Define evidence envelope, lineage graph and execution event schema.
2. Build durable local journal and replay.
3. Add HTTP-first/browser-escalation planner with budgets.
4. Standardize Arrow batches and Parquet artifacts.
5. Add content-addressed cache and incremental recrawl.
6. Introduce out-of-process SDK and first WASI transform prototype.

**Exit criteria:** one representative workflow can be deterministically replayed from content hashes, with complete provenance and no live network.

## Phase 4 — Transfer reliability (weeks 6–12)

1. Version protocol layers and build interop harness.
2. Implement durable manifest/verified-chunk resume.
3. Add WebRTC/WebTransport/WebSocket transport conformance.
4. Build chaos matrix: kill, reload, relay restart, loss, latency, reorder, backpressure.
5. Publish reproducible performance and capability matrix.
6. Split/lazy-load non-transfer UI.

**Exit criteria:** random-failure 10 GB test passes on supported platforms with final hash equality; all claims link to a reproducible benchmark/test.

## Phase 5 — Compiler/runtime modularization (months 3–6)

1. Define HIR/effect/execution IR.
2. Replace recursive interpreter stack with bounded VM/trampoline.
3. Extract capability-scoped stdlib adapters.
4. Split CLI from compiler/runtime libraries.
5. Add language spec conformance, differential and fuzz suites.
6. Publish stable compatibility and deprecation policy.

**Exit criteria:** no process-level stack overflow from user code; compiler stages are separately testable; supported language behavior has conformance IDs.

---

## 9. Prioritized backlog with impact and effort

| Rank | Initiative | Impact | Effort | Dependency |
|---:|---|---:|---:|---|
| 1 | Real PAKE + transcript-bound browser handshake | Critical | L | Protocol spec |
| 2 | Clean-checkout release baseline | Critical | M | Worktree preservation |
| 3 | Fix WASM/SRI build and package-manager drift | Critical | M | Clean baseline |
| 4 | Redact HackTheCart config diagnostics | Critical | S | None |
| 5 | Rotate/remove apparent credential; secure sensitive paths | Critical | S | None |
| 6 | Replace username admin and pin SSRF connections | Critical | M | Auth/outbound client design |
| 7 | Repository/source-of-truth partition | Critical | L | Backups/ownership |
| 8 | Canonical API/schema contracts | Very high | M | Product boundaries |
| 9 | Explicit migrations; no request-time DDL | Very high | M | Schema inventory |
| 10 | Evidence envelope + lineage | Very high | L | Contract registry |
| 11 | Durable execution journal/replay | Very high | L | Evidence schema |
| 12 | Durable transfer resume + chaos suite | Very high | L | Authenticated protocol |
| 13 | Relay admission and byte-budget hardening | Very high | M | Stable relay protocol |
| 14 | Browser escalation budgets and isolation | High | M | Planner/event journal |
| 15 | Arrow/Parquet/DuckDB data plane | High | M | Data contracts |
| 16 | Supply-chain provenance/signing/SBOM | High | M | Build spine |
| 17 | Relay/Nixe privacy-safe observability | High | M | Stable IDs/events |
| 18 | Compiler IR and stack-safe VM | High | XL | Stabilized language semantics |
| 19 | Capability-safe SDK/WASI plugin model | High | L | Versioned contracts |
| 20 | Bundle/performance budgets and claim matrix | Medium-high | M | Reliable benchmarks |
| 21 | MLS-based group messaging, only if strategic | Medium | XL | Core transfer stability |

---

## 10. What not to do

- Do not add more standalone Tallow social/chat features before authenticated pairing, release reproducibility and resume are trustworthy.
- Do not market “post-quantum secure” as a single blanket property.
- Do not merge the current dirty worktrees wholesale.
- Do not store full generated datasets, browser profiles, screenshots and run artifacts in Git.
- Do not create tables inside request handlers.
- Do not build another bespoke dataframe engine; compile to Arrow/Polars/DuckDB.
- Do not adopt Temporal, Kubernetes or a service mesh merely to look enterprise-ready.
- Do not make browser stealth/evasion the normal Nixe execution strategy.
- Do not publish performance numbers without scripts, environment and raw results.
- Do not treat internal security reviews as independent audits.
- Do not maintain two threat models or two package-manager paths.
- Do not let ignored tests silently underpin public claims.

---

## 11. Canonical release scorecard

A release is allowed only if every applicable item is green:

- [ ] Clean archive builds with locked dependencies.
- [ ] Format/check/clippy/tests pass for all supported targets and features.
- [ ] Browser production build loads final SRI assets.
- [ ] Pairing active-MITM/downgrade/replay suite passes.
- [ ] No plaintext secret appears in logs or artifacts.
- [ ] OpenAPI covers every route; compatibility diff is approved.
- [ ] Migrations pass on empty and previous-version databases.
- [ ] Dependency/license/advisory gates pass or have non-expired exceptions.
- [ ] SBOM, signed checksums/image and SLSA provenance exist.
- [ ] Required browser/relay/CLI interop scenarios pass.
- [ ] Accessibility gates pass.
- [ ] Bundle and performance budgets pass.
- [ ] Public claims map to test or benchmark IDs.
- [ ] Git remains clean after validation.

---

## 12. External sources

### Transfer, pairing, transport and messaging

- Magic Wormhole documentation: https://magic-wormhole.readthedocs.io/en/latest/welcome.html
- croc: https://github.com/schollz/croc
- LocalSend protocol: https://github.com/localsend/protocol
- PairDrop: https://github.com/schlagmichdoch/PairDrop
- WebRTC data channels (MDN): https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Using_data_channels
- WebTransport specification: https://www.w3.org/TR/webtransport/
- MLS, RFC 9420: https://www.rfc-editor.org/rfc/rfc9420.html
- Signal PQXDH: https://signal.org/docs/specifications/pqxdh/
- NIST FIPS 203 / ML-KEM: https://csrc.nist.gov/pubs/fips/203/final
- NIST PQC transition planning, IR 8547: https://csrc.nist.gov/pubs/ir/8547/ipd

### Crawling, data, workflow and provenance

- Crawlee: https://crawlee.dev/js/docs/introduction
- Firecrawl crawl documentation: https://docs.firecrawl.dev/features/crawl
- Playwright BrowserContext isolation: https://playwright.dev/docs/browser-contexts
- Polars lazy API: https://docs.pola.rs/user-guide/lazy/using/
- DuckDB data overview: https://duckdb.org/docs/current/data/overview
- Apache Arrow columnar format: https://arrow.apache.org/docs/format/Columnar.html
- Temporal workflow execution: https://docs.temporal.io/workflow-execution
- W3C PROV-DM: https://www.w3.org/TR/prov-dm/
- OpenLineage object model: https://openlineage.io/docs/spec/object-model/
- WASI Component Model: https://component-model.bytecodealliance.org/design/why-component-model.html
- OpenTelemetry specification: https://opentelemetry.io/docs/specs/otel/
- Robots Exclusion Protocol, RFC 9309: https://www.rfc-editor.org/rfc/rfc9309.html

### Supply chain

- SLSA specification: https://slsa.dev/spec/v1.2/

---

## 13. Final recommendation

The path to a dramatically better Nixe/Tallow is **convergence, not expansion**.

- For **standalone Tallow**, make authenticated, resumable, interoperable transfer the unquestionable core. Every cryptographic and performance claim must map to a protocol property and executable evidence.
- For **Nixe**, make evidence, policy, replay and lineage the core. Let mature systems handle browser automation, columnar computation and local analytics; Nixe should compile and govern them.
- For **both**, the next milestone is a clean, reproducible, security-gated baseline—not another hundred features.

That shift converts the existing breadth from a liability into a defensible platform.