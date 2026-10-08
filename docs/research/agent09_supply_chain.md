# Tallow — Software Supply-Chain & Secure-Update Research Report

**Agent:** agent09 · **Date:** 2026-08-15 · **Scope:** dependency management + software delivery chain at `/mnt/Personal/Nixe`
**Method:** ground-truth inspection of `src/signing.rs`, `src/sbom.rs`, `src/supply_chain.rs`, `src/merkle_audit.rs`, `src/pkg/*`, `src/main.rs` CLI dispatch, `Cargo.toml`/`Cargo.lock`, `deny.toml`, `.github/workflows/*`, `install.sh`/`install.ps1`, `SECURITY.md`, `.cargo/config.toml`, git history/tags. External primary sources: SLSA, in-toto, sigstore/cosign, TUF, NIST SSDF (SP 800-218), OWASP dependency-check. ~323K LOC Rust, 789 crates in `Cargo.lock`.

---

## 1. Executive Summary

Tallow ships a **genuinely implemented** supply-chain/secure-update foundation: Ed25519 package signing + SLSA provenance v1 (`signing.rs`), real Sigstore Fulcio+Rekor *keyless signing* (`signing.rs::sigstore_sign`), CycloneDX 1.6 / SPDX 2.3 / SPDX 3.0 / CBOM SBOM generation (`sbom.rs`), TOFU author-key pinning + a `tallow audit --supply-chain` command (`supply_chain.rs`), a content-addressed BLAKE3 lockfile + global store with integrity verification (`pkg/{lockfile,cache,resolver,registry,hosted_registry}.rs`), a tamper-evident Merkle audit log (`merkle_audit.rs`), and CI jobs for `cargo-audit` (RustSec) + `cargo-deny`.

But the **delivery chain around this foundation is unsecured**, and trust is concentrated in exactly one person. The single most important finding:

> **YES — compromising one Tallow developer (today, the only contributor) can silently compromise every user.**

Reasons, concretely:
1. **Single developer, single signing key, no code-signing.** All 728 commits are from `Aamir <aamir@nixe-lang.org>`. There is **no GPG commit/tag signing** (`commit.gpgsign` unset; tags `v0.2/v0.3/v1.0.0` are lightweight/unsigned). Release packages are signed with an Ed25519 key that lives **on the developer's machine** (`tallow sign` reads a raw key file — `main.rs:8438`). One compromised laptop = one key that can sign "legitimate" releases for everyone.
2. **Installers do no verification at all.** `install.sh` (`curl … | tar xz`) and `install.ps1` (`Invoke-WebRequest` + `Expand-Archive`) download the release binary from GitHub over TLS-only and install it **without checking a checksum or signature**. TLS only proves *which server* sent the bytes — it does not prove Tallow's maintainer produced them. A compromised release credential, a takeover of the repo/account, or a tampered mirror ships malware to every user silently.
3. **Shallow Sigstore verify (confirmed).** `sigstore_verify` (`signing.rs:391`) checks the artifact hash and that the certificate *string* contains `-----BEGIN CERTIFICATE-----`. It does **not** validate the Fulcio certificate chain/expiry, does **not** verify the signature against the certificate's public key, does **not** check the Rekor transparency-log inclusion proof, and does **not** bind the OIDC identity to the expected maintainer. It would accept an attacker's self-issued-looking cert.
4. **The SLSA provenance is documentary-only (L1, self-asserted).** `slsa_provenance()` hardcodes `level: 1`, `simulation: true`, and a `builder.id` of `tallow-lang.org/builder/v1/…` that no external build platform attests to. `resolvedDependencies` is empty/fake in `sign_package()`. Nothing ties a release to the actual CI build, source commit, or toolchain. The provenance is a label, not evidence.
5. **CI builds the wrong artifact for the installer.** `release.yml` builds a **Tauri app (`tallowsync`)**; nothing builds the `tallow` compiler binary that `install.sh`/`install.ps1` expect (`tallow-${platform}-${arch}-musl.tar.gz`). The shipped "release" and the installer do not match — the binary distribution path is effectively manual and unsigned.
6. **The in-repo vuln scanner is a toy.** `pkg_audit_deps` (`enterprise.rs`) checks against a **static list of 8 bundled advisories** — not the live RustSec/NVD feeds. (CI's `cargo-audit` is real, but `cargo-deny` runs `continue-on-error`.)
7. **Author-key pinning is dead code.** `run_supply_chain_audit_cmd` instantiates an **empty** `KeyPinStore` with the comment "empty for now — future: read from tallow.toml or .tallow-pins" (`main.rs:10842`). `pin_author_key`/`check_maintainer_change` are never persisted or exposed. TOFU is not wired.
8. **No self-update / rollback protection.** There is no update framework; updates are "download the new binary and replace it." No TUF-style signed metadata, no rollback/freeze/mix-and-match protection, no update verification at runtime.
9. **No dependency pinning in the manifest.** `Cargo.toml` uses caret ranges (`version = "4"`, `"1"`, `"0.10"`, `"0.0.8"`…). Only `Cargo.lock` pins the build, which is good but **not committed to the release path / not enforced with `--locked`** everywhere, and it is bypassable by any developer (and by the one trusted key).

**Bottom line:** Tallow has *built the right primitives* (signing, SBOM, SLSA, content-addressing, audit log) but has **not connected them into a trust chain** that survives a single compromised developer, and has **not secured the install/update path** users actually hit. The fixes below close that gap.

---

## 2. Ground-Truth Inventory — What Tallow Already Has

| Capability | Where | Status | Trust value |
|---|---|---|---|
| Ed25519 artifact signing + verify | `signing.rs::sign_artifact/verify_artifact/sign_package/verify_package` | REAL, wired to `tallow sign`/`tallow verify` | Good — but key is single+on-dev |
| SLSA provenance v1 (in-toto stmt) | `signing.rs::generate_slsa_provenance/slsa_provenance` | REAL but **L1, self-asserted, `simulation:true`** | Low — not evidence |
| Sigstore keyless sign (Fulcio+Rekor) | `signing.rs::sigstore_sign` | REAL protocol calls | High (signing side) |
| Sigstore verify | `signing.rs::sigstore_verify` | **SHALLOW** — no chain/sig/Rekor/identity check | **Low / broken** |
| CycloneDX 1.6 SBOM | `sbom.rs::generate_cyclonedx` | REAL, `tallow sbom` | High |
| SPDX 2.3 / SPDX 3.0 SBOM | `sbom.rs` | REAL | High |
| CRA CycloneDX + VEX | `sbom.rs::generate_cyclonedx_cra` | REAL | High |
| CBOM (crypto inventory) | `sbom.rs::scan_crypto_usage/generate_cbom` | REAL | High |
| Lockfile (BLAKE3 content hash) | `pkg/lockfile.rs` | REAL, deterministic | Good (pkg mgr only) |
| Content-addressed global cache + verify | `pkg/cache.rs` (`store_from_archive`, `store_verify`) | REAL, BLAKE3 CA store | Good (pkg mgr only) |
| PubGrub resolver | `pkg/resolver.rs` | REAL | Good |
| TOFU author-key pinning | `supply_chain.rs::KeyPinStore` | **DEAD CODE** — never persisted/CLI-exposed | None |
| `tallow audit --supply-chain` | `supply_chain.rs` + `main.rs:10825` | REAL but reports L1/empty-pins/hardcoded signing | Diagnostic only |
| `tallow audit --cra` (VEX) | `sbom.rs` + `main.rs:9847` | REAL | High |
| `tallow audit deps` vuln scan | `pkg/enterprise.rs::pkg_audit_deps` | **8 static advisories** | **Low** |
| Merkle audit log (BLAKE3 hash chain) | `merkle_audit.rs` | REAL | Medium (not yet wired to delivery) |
| `cargo-audit` (RustSec) CI job | `.github/workflows/ci.yml` `audit` | REAL | High |
| `cargo-deny` CI job | `ci.yml` `deny` | REAL but **`continue-on-error:true`** | Medium |
| `deny.toml` (wildcards/regs/licenses) | root | REAL — wildcards=deny, unknown reg/git=deny | High (policy) |
| Cargo.lock (789 crates) | root | REAL | Good (build pinning) |
| Install scripts | `install.sh`, `install.ps1` | **No checksum, no signature** | **Critical gap** |
| Release CI | `.github/workflows/release.yml` | Builds **tallowsync Tauri app**, not compiler | Mismatch |
| Self-update / rollback | none | **Absent** | **Critical gap** |

---

## 3. Software Delivery-Chain Walkthrough (as-is)

```
 developer Aamir ──(no GPG)──> git commit/tag ──> GitHub repo (single owner)
      │
      │  Ed25519 signing key (raw file, on-laptop)
      │        │
      │        ▼
      │  `tallow sign` -> .sig + .provenance.json   [L1, self-asserted]
      │        │
      ▼        ▼
 CI (release.yml) -> builds tallowsync Tauri bundles ONLY
      │
      │  (compiler binary NOT built in CI — install.sh artifacts unmatched)
      ▼
 GitHub Release (unsigned / L1-label)
      │
      ▼
 install.sh  curl ... | tar xz   (NO checksum, NO signature)
 install.ps1 Invoke-WebRequest    (NO checksum, NO signature)
      │
      ▼
  USER BINARY  ── (no self-update; user re-downloads manually)
```

Every link from *author identity → commit → tag → release → installer → running binary* is unverified. The single developer is the root of trust and the only keyholder.

---

## 4. Trust-Concentration Analysis

**Question:** *Could compromising one Tallow developer silently compromise every user?*

**Answer: YES.** Attacker compromises the one developer (phishing, laptop malware, credential theft, coercion). Because:
- Commits/tags are unsigned → attacker can push a malicious commit that *is* a future "official" release.
- The release-signing Ed25519 key is on the same machine → attacker can run `tallow sign` on a backdoored binary and produce a `.sig` + provenance that *verify* cleanly against the pinned public key.
- The install script ignores signatures anyway → even the key isn't needed to distribute a malicious binary under the official release URL.
- The one developer has sole GitHub write access → attacker publishes the malicious release and the "verify everything works" step is the attacker.

**No independent party, no transparency log check, no second signature, no reproducible-build cross-check, and no runtime update verification exists to stop or even detect this.**

### How to reduce the trust concentration
1. **Move release signing off the laptop into CI with Sigstore keyless (OIDC)** — so signing requires the *workflow* identity (`refs/tags/v*` on the official repo), not a human secret. Steal the laptop ≠ ability to sign. (Reduces single-human → single-repo; pairs with #2.)
2. **Require 2-of-N independent reviewer approvals + protected branches for release tags** — a malicious commit needs ≥2 independent humans.
3. **Publish to a transparency log (Rekor) and verify at install time** — makes a malicious release *detectable* and auditable, not silent.
4. **Enable reproducible builds + a second, independent CI build whose checksums must match** — a backdoored build diverges and is caught.
5. **Runtime verified self-update (TUF)** — users' updates are signed and rollback-protected; a bad update is rejected by *every* user, not installed silently.

---

## 5. Mechanism-by-Mechanism Analysis

For each: **existing state → problem → proposed architecture → integration point/file → dependencies → effect → tradeoffs → migration difficulty → validation.**

### 5.1 SBOMs (Software Bill of Materials)
- **Existing:** Excellent. `sbom.rs` emits CycloneDX 1.6, SPDX 2.3, SPDX 3.0, CRA+CycloneDX+VEX, and a CBOM, parsed from `Cargo.lock` + `tallow.lock`, wired to `tallow sbom` and `tallow audit --cra`. SBOM generation is confirmed real and functional.
- **Problem:** SBOMs are produced but **not shipped/signed alongside releases**, not linked into the provenance, and the *Tallow ecosystem* SBOM (from `tallow.lock`) and the *Rust* SBOM (from `Cargo.lock`) are produced separately with no machine-readable link to the release artifact.
- **Proposed architecture:** (a) Generate one composite SBOM at release time and **sign it with the same key as the artifact**; (b) reference the SBOM digest as a `resolvedDependency`/subject in the SLSA provenance so SBOM→artifact binding is verifiable; (c) ship `.sbom.json` as a release asset; (d) `tallow sbom --verify` cross-checks the installed binary's SBOM digest.
- **Integration point/file:** `src/sbom.rs` (already exists) + `release.yml` step + `run_sign` (`src/main.rs:8432`) to emit a signed SBOM.
- **Dependencies:** none new (pure Rust, already `serde_json`/`toml`). Release-side: a small signing hook.
- **Effect:** users/regulators can know exactly what is in a given binary and verify it wasn't tampered. Required for CRA/NIS2 (Tallow already claims `annex_i_compliant`).
- **Tradeoffs:** SBOM is only as accurate as the lockfile; if `--locked` isn't enforced the SBOM may not match the build.
- **Migration difficulty:** **Low** (code exists; add wiring + signing).
- **Validation:** `tallow sbom` output parseable by CycloneDX tools; digest of emitted SBOM equals the provenance reference; tamper test.

### 5.2 Provenance Attestations (SLSA)
- **Existing:** `slsa_provenance()` emits in-toto Statement v1 + SLSA provenance v1, **honestly** claiming `level: 1`, `simulation: true`, with a self-asserted `builder.id`. `resolvedDependencies` is empty in `sign_package()`.
- **Problem:** L1 provenance is documentary-only. It is generated by the *same* developer on their machine, references a builder ID nobody independently attests, and lists no real build inputs. It provides **no** tamper resistance (SLSA L3+) and no non-repudiation. An attacker who controls the laptop also controls the provenance.
- **Proposed architecture:** Reach SLSA **L3** for the *compiler binary*:
  - Build in CI on GitHub-hosted runners (already the case for `tallowsync`) using the **slsa-github-generator** (`slsa-framework/slsa-github-generator`) to produce non-forgeable provenance signed by Sigstore OIDC (workflow identity = `tallow-lang/tallow@refs/tags/v*`).
  - Fill `resolvedDependencies` with real digests: source commit (`git SHA`), `Cargo.lock` digest, toolchain (`rustc`/`cargo` version + `rust-toolchain.toml`), and the SBOM.
  - Ship the signed provenance as a `.provenance` release asset; `tallow verify` downloads and checks it against the artifact + the expected workflow identity.
- **Integration point/file:** `release.yml` (add slsa-generator steps); `src/signing.rs::slsa_provenance` to accept real materials; `src/pkg/cli.rs`/`src/main.rs::run_verify` to verify provenance.
- **Dependencies:** CI action `slsa-framework/slsa-github-generator`; Rust-side none (already emits the format). For verification, `cosign` or the `sigstore-rs` crate.
- **Effect:** A malicious/compromised local build cannot forge L3 provenance; the "builder" is a tamper-evident CI pipeline; users can verify *what* built the artifact and *which commit*.
- **Tradeoffs:** L3 requires GitHub-hosted (or otherwise hardened) builds; hermetic deps (L4) is harder. The current honest-L1 code is fine to keep for *local* `tallow package build`; the *release* path should be L3.
- **Migration difficulty:** **Medium** — CI wiring plus a provenance-verification path; the generation code largely exists.
- **Validation:** Generate provenance from CI, verify it with cosign/sigstore-rs against the expected workflow identity; attempt to tamper with `builder.id`/digests and confirm rejection.

### 5.3 Signed Releases / Artifact Signing
- **Existing:** `tallow sign`/`tallow verify` (Ed25519) produce `.sig` + `.provenance.json`; `signing.rs::verify_package` checks the Ed25519 signature over the SHA-256 and the provenance subject digest. Real. **But:** the signing key is a raw file on the developer's laptop, and the **installer never calls verify**.
- **Problem:** The signing infrastructure is **decoupled from distribution**. Users download via `install.sh`/`install.ps1` which verify **nothing**. So even though Tallow *can* sign, users never benefit. And the single on-laptop key is the weak root.
- **Proposed architecture:**
  - **Publish the public key out-of-band** (e.g. `KEY.gpg`/`.tallow-pubkeys` pinned in-repo, served over HTTPS, ideally via Sigstore Fulcio so the identity is OIDC-bound rather than a bare key).
  - **Sign in CI (keyless)** so the release is signed by workflow identity, not a human secret.
  - **Verify in the installer:** `install.sh`/`install.ps1` must, after download, (1) fetch `.sig` + `.provenance`, (2) verify the Ed25519/Sigstore signature against the published key / Fulcio identity, (3) compare SHA-256. Fail closed on any mismatch.
- **Integration point/file:** `install.sh`, `install.ps1` (verify step); `src/pkg/cli.rs`/`src/main.rs::run_verify` (reuse); `release.yml` (sign assets).
- **Dependencies:** shell/PowerShell verification — either a tiny bundled `tallow verify` call, or `cosign verify-blob` / `cosign verify-blob --keyless` if Sigstore. No new Rust deps.
- **Effect:** Turns the current *capability* into a real guarantee: users cannot be silently fed a non-maintainer binary. Compromise requires the OIDC identity (i.e. the repo) *and* is visible in the transparency log.
- **Tradeoffs:** Adds installer complexity and a dependency on network availability of `.sig`/`.provenance`; key-rotation discipline required. Bare Ed25519 key is simpler but weaker than keyless (no revocation/transparency).
- **Migration difficulty:** **Low–Medium** — verification logic exists in Rust; add a shell/PowerShell wrapper + CI signing.
- **Validation:** `sha256sum`/`cosign verify-blob` on a freshly installed binary; a tampered binary must cause installer to abort; revoked-key test.

### 5.4 Reproducible Builds
- **Existing:** None. `Cargo.toml [profile.release]` sets `lto="thin"`, `codegen-units=16`, `incremental=true` — the latter two are **anti-deterministic** (parallel codegen ordering) and would need to be fixed (`codegen-units=1`, `incremental=false`) for reproducibility. `strip=true`, `panic="abort"` are fine.
- **Problem:** Without reproducible builds there is **no independent cross-check** that the released binary matches the source. A single compromised build (or build server) can ship divergent code undetected.
- **Proposed architecture:** Enable a `--profile reproducible` (inherits release, `codegen-units=1`, `lto="fat"`, `incremental=false`, fixed `debug` path settings, `RUSTFLAGS` pinned). Build the **same commit twice** in CI (e.g. two independent runners / two CI providers, or the slsa-github-generator's separate build provenance step) and **require identical SHA-256**. Publish the expected checksums. Optionally later: build in a hermetic Docker/Nix image pinned to a `rust-toolchain.toml`.
- **Integration point/file:** `Cargo.toml` (add `[profile.reproducible]`); `.github/workflows/repro.yml` (double-build + compare); `rust-toolchain.toml` (pin toolchain).
- **Dependencies:** none beyond CI; optionally a pinned container.
- **Effect:** An attacker who compromises one build server or the main build is detected the moment checksums diverge; also enables bit-for-bit user builds.
- **Tradeoffs:** `codegen-units=1`/`lto=fat` is slower to build and may slightly change perf profile; full hermetic reproducibility (including libc, linker, timestamps) is a longer effort.
- **Migration difficulty:** **Medium** — new profile + a CI job; achieving *actual* byte-identical builds takes iteration.
- **Validation:** Two independent CI builds of the same commit produce identical SHA-256; CI gate fails on divergence.

### 5.5 Hermetic / Isolated Builds
- **Existing:** CI builds on GitHub-hosted runners; `rust-toolchain@stable` — i.e. **floating** toolchain, mutable host. `.cargo/config.toml` sets sparse registry. No vendoring of the 789-crate tree in the release path (a `vendor/` dir exists but only contains `axe-core` — not the Rust deps).
- **Problem:** A floating `stable` toolchain + non-hermetic host means a build can change (or be subverted) without source changes. The 789 transitive crates come from crates.io over TLS — a compromised crates.io dependency is ingested silently (mitigated only by the lockfile + `cargo audit`, not by origin pinning beyond `deny.toml`).
- **Proposed architecture:** (a) Pin the toolchain with `rust-toolchain.toml` (channel + components) so builds are stable; (b) build in a pinned container (`container: ghcr.io/…/rust:1.xx-pinned`) or `actions/runner-images` snapshot; (c) for the *compiler* release, consider `cargo vendor`-ing the exact `Cargo.lock` tree and building `--offline --locked` so CI never re-resolves (guards against a mutated upstream); (d) keep `deny.toml` `unknown-registry=deny`/`unknown-git=deny` (already set) and add **exact-version pinning policy**.
- **Integration point/file:** `rust-toolchain.toml` (new); `Cargo.toml` (consider `cargo vendor` config); `release.yml`/`repro.yml` (container image, `--offline --locked`); `deny.toml` (tighten `multiple-versions` to `deny` or add `bans` for high-risk crates).
- **Dependencies:** none new at runtime.
- **Effect:** Stable, auditable, rebuildable builds; reduces "it built differently / it was silently swapped" risk at the source.
- **Tradeoffs:** Vendoring adds repo size; pinning a toolchain delays upgrades; hermetic containers add CI complexity.
- **Migration difficulty:** **Low–Medium**.
- **Validation:** `cargo build --locked --offline` succeeds in CI with the pinned toolchain; a forced registry/upstream change fails the build.

### 5.6 Dependency Auditing & Automated Vuln Scanning
- **Existing:** CI runs `rustsec/audit-check` (real RustSec DB) and `EmbarkStudios/cargo-deny-action` with `--all-features`. `deny.toml` denies wildcards, unknown registries, unlicensed packages, copyleft. In-repo `pkg_audit_deps` (`enterprise.rs`) has a **static 8-advisory list**.
- **Problem:** (a) The in-repo `tallow audit deps` scanner is effectively **cosmetic** — 8 hardcoded advisories will never track the live RustSec/NVD/CVE ecosystem, so users relying on it get false confidence. (b) `cargo-deny` runs with `continue-on-error: true` in CI, so `yanked`/`unmaintained`/`multiple-versions` warnings **do not block** a release. (c) 789 transitive crates need continuous, automated, *fresh* scanning — not a snapshot.
- **Proposed architecture:** (a) Replace the static list with a **live feed**: run `cargo audit` against the RustSec advisory-db (either shell out in `pkg_audit_deps` when network is available, or fetch the advisory-db and parse `RUSTSEC-*`), with an offline cache + freshness warning; (b) set CI `cargo-deny`/`cargo-audit` to **fail-closed** for `vulnerability` (severity ≥ high), `yanked`, and `unmaintained` on the *release* path (keep warnings on dev PRs); (c) add a scheduled nightly scan job (`schedule: cron`) that files/pings on new CVEs; (d) optionally integrate `OWASP dependency-check` for the non-Rust surface (Tauri/npm in `apps/tallowsync`, browser), or at least `npm audit` for `apps/tallowsync`.
- **Integration point/file:** `src/pkg/enterprise.rs::pkg_audit_deps` (live feed); `.github/workflows/ci.yml` `deny` job (`continue-on-error:false` on release, or a separate `release-gates.yml`); new `cron` workflow; `deny.toml`.
- **Dependencies:** `cargo-audit`/`rustsec-advisory-db` (already in CI), network; optional OWASP dep-check (Java runtime).
- **Effect:** Vulnerable/abandoned transitive deps are caught and **block** releases instead of being reported and ignored.
- **Tradeoffs:** Fail-closed can block releases on noisy low-sev advisories → needs a triage/VEX policy (Tallow already has VEX plumbing in `sbom.rs` — use it for `not_affected`).
- **Migration difficulty:** **Low** — mostly CI policy + one function.
- **Validation:** Introduce a known-vulnerable pin in a test branch → CI `audit`/`deny` fails; `pkg_audit_deps` returns a real RustSec CVE with a version ≤ current.

### 5.7 CI/CD Trust, Release Credentials, Protected Branches
- **Existing:** CI is standard Actions; `release.yml` runs on tag push `v*` + `workflow_dispatch`, `permissions: contents: write`. No `actions/checkout@v4`/`tauri-action`/`dtolnay` commit-pins (they float at `@v4`/`@v0`/`@stable`). No branch protection enforcement (beyond what GitHub defaults provide). No OIDC scoping for releases.
- **Problem:** (a) Third-party actions referenced by mutable tags (`@v4`, `@v0`) are themselves supply-chain risk (a compromised action version or tag move injects into CI). (b) `contents: write` + `workflow_dispatch` means anyone who can push a tag (or trigger dispatch) can create a release. (c) One developer with full write = no review barrier.
- **Proposed architecture:** (a) **Pin all third-party actions to full commit SHAs** (`actions/checkout@<sha>`), with a dependabot/renovate PR for upgrades — closes action-supply-chain attacks (the classic `tj-actions/changed-files` class of incident). (b) Scope release `permissions` minimally (`contents: write` only for the release step; `id-token: write` only for Sigstore signing). (c) Enable **branch protection on `main`**: require ≥2 approvals, require status checks (`check`, `test-*`, `clippy`, `fmt`, `audit`, `deny`, `repro`), require signed commits (deploy a repo commit-signing key + `commit.gpgsign`). (d) **Protect the release tag pattern** (`v*`) so only authorized actors can push tags; require a dedicated release workflow input/approval. (e) Store any non-keyless release secret (none should exist after keyless) in an org-level secret with restricted environments.
- **Integration point/file:** `.github/workflows/*.yml` (pin SHAs, scope perms); GitHub repo settings (branch protection, tag protection, required approvals) — document in `CONTRIBUTING.md`/`SECURITY.md`.
- **Dependencies:** none (repo settings).
- **Effect:** A single stolen account/credential can no longer push a tag + release + bypass review; action compromise is pinned out; a malicious commit needs multiple human approvals + signed commit.
- **Tradeoffs:** Signed commits/approvals add friction for a solo project; SHA-pinning must be maintained (automate with Dependabot).
- **Migration difficulty:** **Low** (settings + YAML edits) — the highest *process* leverage.
- **Validation:** A test PR from a non-owner cannot merge; a tag pushed by a non-owner is rejected; CI uses only pinned action SHAs (`gh` check).

### 5.8 Update Verification & Secure Update Framework (TUF)
- **Existing:** **None.** No self-updater, no update metadata, no rollback protection. Users re-download via the unverified installer.
- **Problem:** Without an update framework, every update is a fresh unverified download (risk 5.3), and there is **no protection against rollback attacks** (downgrade to a vulnerable older version), **freeze attacks** (attacker suppresses the "there's an update" signal), **mix-and-match** (attacker combines metadata from different versions), or **arbitrary software installation** on a compromised mirror.
- **Proposed architecture:** Adopt **TUF (The Update Framework)** for the update path. Minimal viable version:
  - A `tallow self-update` subcommand that: fetches signed TUF metadata (`root`, `timestamp`, `snapshot`, `targets`) over HTTPS; verifies the chain from a **pinned root key** (shipped in the binary); enforces version ordering (no rollback), snapshot freshness (no freeze), and per-target hashes (no mix-and-match); then downloads the new binary and verifies its Ed25519/Sigstore signature.
  - Signing keys: **root** (offline, split 2-of-N), `targets` (CI/online), `timestamp`/`snapshot` (online). This directly mitigates key compromise: even if the online `targets`/`timestamp` keys are stolen, an attacker cannot forge root or rollback below the last signed version.
  - Ship a default TUF root key; allow enterprise override.
- **Integration point/file:** new `src/pkg/self_update.rs` (or `src/updater/`); `src/pkg/cli.rs` (`SelfUpdate` subcommand); `tallow main.rs` dispatch; release pipeline to generate & sign TUF metadata (can reuse the Rust `tough` crate — a maintained TUF implementation).
- **Dependencies:** `tough` (Rust TUF client) — or implement a thin subset of TUF over existing `ed25519-dalek`/`serde_json`. Sigstore for target signing.
- **Effect:** Updates become **verified and rollback-resistant** for every user; a compromised developer still cannot silently force a malicious or old version onto existing installations; the install-time gap (5.3) is closed at runtime.
- **Tradeoffs:** TUF adds a metadata server + key-management discipline; a full TUF repo is real infrastructure. A thin subset (root+targets+timestamp, offline root, online targets) captures ~80% of the benefit for far less work.
- **Migration difficulty:** **High** (new subsystem + release infra + key ceremony) — but it is the definitive fix for "one dev compromises everyone." A staged subset (offline root + signed targets + rollback check) is **Medium**.
- **Validation:** Test rollback (serve an older signed target → must reject), freeze (stale timestamp → reject), and tamper (altered target hash → reject); key-rotation drill.

### 5.9 Reproducible/Provenance + SBOM + Signed-Release Conformance vs. NIST SSDF (SP 800-218)
- **Existing:** Tallow already satisfies many SSDF tasks partially: SBOM (RV.3.x), vuln scanning (PW.6.x), `tallow audit` (PO/PS/RV). Gaps map cleanly to the mechanisms above: **PO.3.3** (verify third-party components by provenance — needs L3 provenance + SBOM signing), **PS.2.1/2.2** (integrity/authenticity of build artifacts — needs signed releases + reproducible builds + CI trust), **RV.1.x** (verifiable builds).
- **Proposed architecture:** Frame the 5.x work as an SSDF conformance matrix (Section 6, below) so progress is auditable for CRA/NIS2 evidence.
- **Integration point/file:** new `docs/research/agent09_supply_chain.md` (this report) + a `docs/operations/supply-chain-ssdf.md` conformance ledger.
- **Migration difficulty:** Low (documentation), but *achieving* the practices is the Medium/High work above.

---

## 6. Recommended Top-5 Supply-Chain Fixes (prioritized)

1. **Secure the install/update path (highest leverage).** Add **checksum + Ed25519/Sigstore signature verification** to `install.sh` and `install.ps1` (fail closed), and ship a `tallow self-update` using **TUF-lite** (offline root key, signed targets, rollback + freeze + mix-and-match protection). *Kills the direct "silently serve malware to every user" vector.*
2. **Move release signing to CI with Sigstore keyless (OIDC) and fix `sigstore_verify`.** Sign releases in `release.yml` via the GitHub OIDC identity (`slsa-github-generator`/`cosign`), so a stolen laptop/secret can't sign; make `sigstore_verify` actually validate the Fulcio chain, the artifact signature against the cert key, Rekor inclusion, expiry, and the expected OIDC identity. *Removes the single on-laptop signing key as root of trust.*
3. **Add a second, independent, reproducible build that must match.** Add `[profile.reproducible]` (`codegen-units=1`, `incremental=false`), pin the toolchain (`rust-toolchain.toml`), build the same commit on two independent runners, and **fail the release if SHA-256 diverges**. *Detects a compromised build server/source.*
4. **Harden CI/CD trust.** Pin every third-party action to a commit SHA, scope release permissions minimally, enable **branch protection (≥2 approvals, required checks, signed commits)** and **tag protection on `v*`**, and add a scheduled vuln-scan cron. *Makes a single compromised account insufficient and keeps dependencies continuously scanned.*
5. **Make provenance real (SLSA L3) + sign SBOMs and wire author-key pinning.** Generate non-forgeable provenance in CI, fill `resolvedDependencies` with real digests, sign the SBOM and reference it in provenance; persist and CLI-expose `KeyPinStore` (SCI-05 TOFU). *Turns documentary labels into verifiable evidence and activates the dormant pinning defense.*

---

## 7. Flags (risks / open questions)

- **CRITICAL — Single point of trust:** 1 developer, 1 on-laptop signing key, no GPG on commits/tags, no second reviewer. This is the crux of the entire report.
- **CRITICAL — Installer verifies nothing:** `install.sh`/`install.ps1` are the exact place every user is compromised, and they do zero verification.
- **HIGH — `sigstore_verify` is shallow** (confirmed): accepts any string containing `BEGIN CERTIFICATE`; no chain/identity/signature/Rekor check. Documented in `signing.rs:391`.
- **HIGH — Release CI builds the wrong artifact:** `release.yml` produces `tallowsync` Tauri bundles; `install.sh` expects `tallow-<os>-<arch>-musl.tar.gz`, which no workflow builds. The compiler binary is effectively distributed manually/unsigned.
- **HIGH — SLSA is self-asserted L1** (`simulation:true`, empty `resolvedDependencies`, unverifiable `builder.id`); not evidence.
- **MEDIUM — Author-key pinning is dead code** (empty `KeyPinStore` at `main.rs:10842`, never persisted/exposed).
- **MEDIUM — In-repo vuln scanner is a static 8-advisory toy**; `cargo-deny` runs `continue-on-error`.
- **MEDIUM — No self-update / no rollback protection** (TUF absent).
- **MEDIUM — `Cargo.toml` caret ranges not `--locked`-enforced across the release path; 789 transitive crates** rely on the lockfile + `cargo audit` (which must be kept fail-closed).
- **LOW — Floating `stable` toolchain + non-hermetic CI host; mutable-tag third-party actions.**
- **OPEN Q —** Is the Ed25519 release public key published anywhere out-of-band and pinned? (Not evident in repo; if not, signing is unverifiable by users.)
- **OPEN Q —** Intended distribution channel for the compiler binary (release asset vs. installer vs. package manager) is undefined/inconsistent — clarify before building the update framework.

---

## 8. References (primary sources)

- SLSA: Framework & levels — https://slsa.dev/ ; Requirements — https://slsa.dev/spec/v1.0/levels ; slsa-github-generator (keyless OIDC provenance) — https://github.com/slsa-framework/slsa-github-generator
- in-toto attestation framework (Statement v1) — https://in-toto.io/ ; https://github.com/in-toto/attestation
- Sigstore: cosign (keyless signing/verify-blob) — https://github.com/sigstore/cosign ; sigstore-rs — https://github.com/sigstore/sigstore-rs
- TUF (The Update Framework): spec & security model — https://theupdateframework.io/ ; Rust client `tough` — https://github.com/awslabs/tough
- NIST SSDF SP 800-218 v1.1 (secure software development framework; PO/PS/PW/RV practices) — https://csrc.nist.gov/pubs/sp/800/218/final
- OWASP dependency-check — https://owasp.org/www-project-dependency-check/
- RustSec advisory-db & cargo-audit — https://github.com/rustsec/advisory-db ; cargo-deny — https://github.com/EmbarkStudios/cargo-deny
- CycloneDX / SPDX SBOM formats — https://cyclonedx.org/ ; https://spdx.dev/
