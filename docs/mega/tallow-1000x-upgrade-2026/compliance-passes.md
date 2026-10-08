# Tallow Semantic / Compliance Pass Audit

**Scope:** Read-only audit of `src/*_pass.rs` and the audit CLI in `src/main.rs`.
**Workspace:** `/mnt/Personal/Nixe` (worktree dirty, 728 changes — untouched).

---

## 1. Inventory: 29 pass files, ~23,804 LOC

`src/` contains **29** `*_pass.rs` files (measured `wc -l`):

| Pass (file) | LOC | Primary enforcement |
|---|---|---|
| `sast_pass.rs` | 1957 | Taint-flow: untrusted source → dangerous sink (SQL/shell/HTML/deserialization) |
| `agent_safety_pass.rs` | 3443 | L1–L5 autonomy ceilings (`@agent_task`) |
| `safety_pass.rs` | 1648 | DO-178C / ISO 26262 / IEC 61508 safety lattice (`@safety_critical`) |
| `agent_pass.rs` | 1527 | `@agent_task` permission boundaries (write/store/spawn/network/execute) |
| `constitution_pass.rs` | 1466 | Hierarchical constitution (global/TOML/local safety floors) |
| `legal_pass.rs` | 1259 | **Every network fn must have `@legal`** (E0100) + field validation |
| `privacy_pass.rs` | 943 | `private` type flow — no print/log without `.redact()`/`.hash()` |
| `sandbox_pass.rs` | 923 | `@sandbox` syscall allow-lists |
| `nis2_pass.rs` | 885 | BSI TR-02102 crypto-algo policy (E2000 forbidden algos) |
| `ai_act_pass.rs` | 878 | EU AI Act `@ai_risk_level` (prohibited/high-risk) |
| `consent_pass.rs` | 834 | `Consent<T>` access + `@jurisdiction(.eu)` data residency |
| `consttime_pass.rs` | 791 | Secret-dependent branches / variable-time access |
| `contract_pass.rs` | 744 | `@requires`/`@ensures`/`@invariant`/`@property` |
| `erasure_pass.rs` | 632 | `@erasable` copy tracking + purge verification |
| `crypto_policy_pass.rs` | 594 | PQC vs classical algorithm policy (E2700) |
| `opsec_pass.rs` | 586 | `@opsec(profile)` cross-profile isolation (E0900) |
| `dp_pass.rs` | 506 | DP budget: `@epsilon` + `add_noise` (E0500) |
| `stealth_pass.rs` | 477 | **Browser-nav fn must have `@stealth`** (E0400) |
| `zk_pass.rs` | 457 | `@zk` circuit purity (no I/O, no mutation) |
| `hw_safety_pass.rs` | 452 | ARM MTE / CHERI capability safety |
| `mpc_pass.rs` | 440 | `@mpc` threshold/protocol validation |
| `enclave_pass.rs` | 436 | `@enclave` no net/fs, valid platform (.sgx/.tdx/.sev) |
| `he_pass.rs` | 360 | `encrypted<T>` FHE type-flow (no branch/print) |
| `cra_pass.rs` | 364 | EU CRA `@cra_class` (class II/critical → `@legal`) |
| `pec_pass.rs` | 336 | MetaPrivate<T> / PEC context |
| `identity_pass.rs` | 283 | SPIFFE mTLS `@identity` |
| `lineage_pass.rs` | 235 | Provenance propagation for `@legal` functions |
| `otel_pass.rs` | 194 | `@observable` metric/SLO annotations |
| `detection_pass.rs` | 154 | `@detection` (detection_id / test_coverage) |

---

## 2. REAL vs STUB classification

Every pass is a **compiled, tested Rust module** with real diagnostic emission (each emits `E####`/`W####` codes via `Diagnostics::push` or `.error()`/`.warning()`). None is a literal no-op stub. The meaningful distinction is **enforcement trigger**:

### 2a. REAL — unconditional invariants (fire with zero opt-in)

These enforce a *default-on* rule; violations block the build.

| Pass | Rule | Cite |
|---|---|---|
| `legal_pass` | Network function without `@legal` → **E0100 error** | `legal_pass.rs:155,167` |
| `stealth_pass` | Browser-nav function without `@stealth` → **E0400 error** | `stealth_pass.rs:123` |
| `privacy_pass` | `private` value passed to print/log → **E0200 error** | `privacy_pass.rs:356` |
| `consttime_pass` | `secret` used in branch/index → **E1200 error** | `consttime_pass.rs:232` |
| `consent_pass` | Direct `Consent<T>` access → **E0502 error** | `consent_pass.rs:173` |
| `sast_pass` | Source→sink taint flow → error (SARIF-able) | `sast_pass.rs:311` |
| `nis2_pass` | Forbidden crypto algo (MD5-class) → **E2000 error** | `nis2_pass.rs:586` |

### 2b. REAL but OPT-IN — annotation-gated (no-op unless developer annotates)

These only inspect functions the author *chooses* to tag. A fully non-compliant program that adds no annotations passes them silently. 18 passes fall here: `agent_pass`, `agent_safety_pass`, `constitution_pass` (also TOML-driven), `ai_act_pass`, `cra_pass`, `detection_pass`, `dp_pass`, `enclave_pass`, `erasure_pass`, `he_pass`, `hw_safety_pass`, `identity_pass`, `lineage_pass`, `mpc_pass`, `opsec_pass`, `otel_pass`, `safety_pass`, `sandbox_pass`, `zk_pass`, `contract_pass`.

### 2c. STUB — declared & tested but NOT wired into the pipeline

Two passes are **dead code**: fully implemented with passing unit tests, declared `pub mod` in `lib.rs`, but **never instantiated anywhere in `main.rs`** (verified: zero references to `CryptoPolicyPass`, `PecPass`, `crypto_policy_pass`, `pec_pass` across all of `main.rs`).

| Pass | Declared | Evidence it is unwired |
|---|---|---|
| `crypto_policy_pass` | `lib.rs:20` | No `use`/call in `main.rs` |
| `pec_pass` | `lib.rs:47` | No `use`/call in `main.rs` |

Additional soft-stub: `crypto_policy_pass` defaults to `CryptoPolicy::Unrestricted`, and its `check()` **early-returns when Unrestricted** (`crypto_policy_pass.rs:300`, `:449`) — i.e. even if wired it would no-op until a policy is supplied (and there is no CLI/TOML path that sets `PqcRequired`/`PqcPreferred`).

---

## 3. Is the compliance gate wired, or cosmetic?

**Wired and functional — not cosmetic.** The 27 wired passes run *unconditionally* on every invocation (Build, Check, Run, Audit, Sast), then their diagnostics gate compilation:

- Phases 4–26 run all passes back-to-back: `main.rs:7543–7641` (legal → privacy → agent → agent_safety → constitution → stealth → dp → consent → erasure → opsec → identity → sandbox → lineage → consttime → contract → ai_act → cra → nis2 → zk → enclave → hw_safety → he → mpc → safety → sast → detection → otel).
- Diagnostics aggregated: `main.rs:7643–7728`.
- Error/warning counts computed: `main.rs:7736–7737`.
- **Errors block compilation**:
  - `Command::Check` → `exit(COMPILE_ERROR)` when `errors > 0` (`main.rs:7825–7832`).
  - `Command::Build` → `exit(COMPILE_ERROR)` when `errors > 0` (`main.rs:7866–7883`).
- No bypass flag exists (`--no-legal`, `--skip-*`, `unsafe_mode`, etc. all absent).

The `Audit` subcommand (`main.rs:169–217`, dispatch `7739–7793`) adds a *reporting layer* on top of the same diagnostics, with real report generators:
`run_audit` (`:9511`), `run_sast_report` SARIF (`:9394`), `run_detection_coverage_audit` (`:9432`), `run_cra_audit`/SBOM (`:9751`), `run_nis2_audit` (`:9995`), `run_dora_audit` (`:10272`), `run_ai_act_audit` (`:10499`), `run_supply_chain_audit_cmd` (`:10797`), `run_cloud_audit` (`:12974`).

**Caveat on "cosmetic vs real":** the gate is real at the *annotation/type* level, but most rules are compile-time checks over developer-declared annotations. They verify the *program's stated metadata*, not actual runtime behavior (see §4).

---

## 4. What's needed for *real* compliance enforcement

1. **Wire the two dead passes.** `crypto_policy_pass` and `pec_pass` are implemented and tested but never invoked (`lib.rs:20,47`; zero `main.rs` references). Add them to the phase chain (`main.rs:7543–7641`).

2. **Provide a policy input path.** `crypto_policy_pass` is a no-op under the default `Unrestricted` policy (`crypto_policy_pass.rs:300,449`) and there is no `tallow.toml`/CLI hook to select `PqcRequired`/`PqcPreferred`. Real enforcement needs a configurable, defaulted-on policy.

3. **Flip annotation-gated passes from opt-in to default-on.** 18+ passes only fire when the author tags functions. Real compliance requires deny-by-default semantics: mandatory DP budget for any `personal_data` flow, mandatory enclave/MPC/HE for `secret`/`encrypted` types, sandbox deny-default without `@sandbox`, etc. Today an un-annotated program is trivially "compliant."

4. **Close the compile-time vs runtime gap.** The passes prove metadata correctness, not behavior: `@enclave` doesn't provision SGX/TDX/SEV; `@mpc` doesn't execute a real protocol; `@zk` doesn't emit real proofs; `Consent<T>` withdrawal (`E0503`) is declared "runtime" but the enforcement lives in the interpreter/stdlib, not the pass. Auditing the *runtime* guarantees behind each annotation is required before claiming real compliance.

5. **Make "audit reports" evidence-backed, not annotation-derived.** `run_cra_audit` SBOM and `run_supply_chain_audit_cmd` (`main.rs:9751,10797`) build reports from `@legal`/`@cra_class` annotations, not from real SBOM/signing/SLSA provenance of actual dependencies. Real CRA/NIS2/DORA conformance needs real dependency scanning, build provenance, and vulnerability feeds.

6. **Severity calibration.** Several passes emit only `W####` warnings (e.g. `detection_pass.rs:70`, `lineage_pass.rs` W1200-only, `he_pass.rs` warnings-only, `nis2_pass` warns for deprecated-but-allowed). Warnings never block (`main.rs:7736–7737` only gates on `error_count`). Critical violations must be promoted to errors.

---

## Bottom line

- **29 passes**, ~23.8K LOC, all real Rust with tests and emitted diagnostics.
- **27 wired** into the compile pipeline (`main.rs:7543–7641`); **2 unwired dead passes** (`crypto_policy_pass`, `pec_pass`).
- **7 unconditional invariants** (legal, stealth, privacy, consttime, consent, sast, nis2) do real default-on enforcement; the other **20 are annotation-gated opt-in**.
- The gate is **wired, not cosmetic** — pass errors exit `COMPILE_ERROR` on Build/Check (`main.rs:7825–7832, 7866–7883`), with no bypass.
- The gap for "1000x" is not more passes — it's **(a)** wiring dead passes, **(b)** deny-by-default policies, **(c)** runtime guarantees behind annotations, and **(d)** evidence-backed (non-annotation-derived) audit reports.
