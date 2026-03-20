---
phase: 30-eu-regulatory-compliance-suite
verified: 2026-03-17T16:30:00Z
status: gaps_found
score: 4/5 success criteria verified
re_verification: false
gaps:
  - truth: "ROADMAP.md plans 30-02 and 30-03 marked as complete in plans list"
    status: partial
    reason: "Plans 30-02 and 30-03 are implemented and tested but ROADMAP.md still shows them as [ ] incomplete at line 297-298"
    artifacts:
      - path: ".planning/ROADMAP.md"
        issue: "Lines 297-298 show '- [ ] 30-02' and '- [ ] 30-03' but both plans are done"
    missing:
      - "Mark 30-02 and 30-03 as [x] in ROADMAP.md plans list (lines 297-298)"
human_verification:
  - test: "Run `tallow audit examples/showcase.tl --cra` against an actual .tl file"
    expected: "CRA Annex I compliance checklist printed with 4/5 PASS items, SBOM component count > 0"
    why_human: "Requires real filesystem run — audit reads Cargo.lock from the project directory"
  - test: "Run `tallow audit examples/pqc_crypto.tl --nis2` against the pqc_crypto fixture"
    expected: "Crypto algorithm inventory shows ml_kem_768 as Recommended; any classical algos trigger W2002"
    why_human: "Output readability and table formatting requires visual inspection"
  - test: "Run `tallow audit tests/fixtures/cra_valid.tl --dora`"
    expected: "DORA report shows Art.19 incident capability as 'available', notification timeline displayed"
    why_human: "Confirm DoraCitIncident detection logic in AST walker finds the fixture usage"
---

# Phase 30: EU Regulatory Compliance Suite — Verification Report

**Phase Goal:** Tallow enforces CRA, NIS2, and DORA compliance at compile time — SBOM generation, crypto policy mapping, incident logging, and algorithm warnings are built into the toolchain
**Verified:** 2026-03-17T16:30:00Z
**Status:** gaps_found (1 documentation gap; all code verified)
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths (from ROADMAP.md Success Criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `tallow audit --cra` generates CycloneDX/SPDX SBOM with vulnerability cross-references meeting CRA Annex I | VERIFIED | `src/main.rs:2164` calls `generate_cyclonedx_cra()` + `generate_spdx()`; Annex I checklist at line 2154 |
| 2 | `@cra_class(level)` annotation classifies software products; class II triggers additional security requirements | VERIFIED | `src/cra_pass.rs:114-125` validates class_ii/critical with E1901/E1903; 8 tests all pass |
| 3 | NIS2 Art.21 crypto policy mapping warns on non-compliant algorithm usage based on BSI TR-02102 | VERIFIED | `src/nis2_pass.rs` has 33-entry BSI table, E2000/W2000/W2002; 14 tests all pass |
| 4 | DORA ICT incident logging captures all required fields per Art.19 with automatic severity classification | VERIFIED | `src/interp.rs:3347` DoraCitIncident.new/classify/report/set_field sentinels; `dora_classify_severity()` at line 8491; 8 tests pass |
| 5 | ROADMAP.md reflects all 3 plans completed | FAILED | ROADMAP.md lines 297-298 still show `[ ]` for plans 30-02 and 30-03 despite both being implemented and tested |

**Score:** 4/5 success criteria verified (1 documentation gap)

---

## Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/cra_pass.rs` | @cra_class annotation pass with E19xx error codes | VERIFIED | 364 lines, substantive; exports `CraPass`; 8 unit tests |
| `src/nis2_pass.rs` | NIS2 crypto policy pass with BSI TR-02102 algorithm table | VERIFIED | 874 lines, substantive; exports `Nis2Pass`, `BsiStatus`, `AlgorithmPolicy`, `BSI_TR_02102_TABLE`; 14 unit tests |
| `src/sbom.rs` | SPDX 2.3 generation, vulnerability cross-references, VEX status | VERIFIED | 638 lines; exports `generate_spdx`, `generate_cyclonedx_cra`, `SbomVulnerability`; 8 unit tests |
| `src/lib.rs` | pub mod cra_pass + pub mod nis2_pass registration | VERIFIED | `pub mod cra_pass;` at line 3; `pub mod nis2_pass;` at line 44 |
| `src/main.rs` | --cra/--nis2/--dora audit flags + pipeline wiring | VERIFIED | Flags at lines 90/94/98; CraPass at line 525; Nis2Pass at line 528; handlers at 2049/2239/2450 |
| `src/interp.rs` | DoraCitIncident sentinel dispatch (new/classify/report/set_field) | VERIFIED | Sentinel at line 1297; dispatch at 3347-3441; `dora_classify_severity()` at 8491 |
| `stdlib/legal.tl` | CRA, NIS2, DORA type stubs | VERIFIED | 186 lines; all three EU framework sections present with complete type definitions |
| `tests/fixtures/cra_valid.tl` | Test fixture with @cra_class and DoraCitIncident usage | VERIFIED | 30 lines; includes @cra_class(.class_i), legacy sha1 hash, and DoraCitIncident full usage |

---

## Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `src/main.rs` | `src/cra_pass.rs` | `CraPass::new(&program).check()` at line 525 | WIRED | Import at line 8; invocation at line 525; diagnostics merged at line 598 |
| `src/main.rs` | `src/sbom.rs` | `generate_spdx()` at line 2173; `generate_cyclonedx_cra()` at line 2164 | WIRED | Both functions called in `run_cra_audit()` |
| `src/main.rs` | `src/nis2_pass.rs` | `Nis2Pass::new(&program).check()` at line 528 | WIRED | Import at line 31; invocation at line 528; diagnostics merged at line 601 |
| `src/main.rs` | `src/nis2_pass.rs` | `Nis2Pass::collect_crypto_inventory()` in `run_nis2_audit()` at line 2250 | WIRED | Used for crypto inventory in NIS2 audit report |
| `src/interp.rs` | DoraCitIncident sentinel | `call_function` dispatch matching `DoraCitIncident.*` patterns | WIRED | Module sentinel at line 1297; method dispatch at 3347-3441 |
| `src/main.rs` | `run_dora_audit()` | `--dora` flag triggers `run_dora_audit()` at line 650 | WIRED | Conditional at line 649; handler defined at line 2450 |

---

## Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|------------|-------------|--------|----------|
| CRA-01 | 30-01 | `tallow audit --cra` generates CycloneDX SBOM with vulnerability cross-references | SATISFIED | `generate_cyclonedx_cra()` called in `run_cra_audit()`; 5 RustSec advisories cross-referenced |
| CRA-02 | 30-01 | SPDX 2.3 generation for CRA compliance | SATISFIED | `generate_spdx()` called at main.rs:2173; `sbom_spdx_23_valid_format` test passes |
| CRA-03 | 30-01 | @cra_class annotation validates product classification | SATISFIED | `CraPass` validates default/class_i/class_ii/critical with E1900-E1903, W1900 |
| CRA-04 | 30-01 | Class II products trigger additional compile-time requirements | SATISFIED | `check_class_ii()` enforces @legal requirement; E1901 on missing annotation |
| CRA-05 | 30-01 | CRA Annex I compliance checklist in audit report | SATISFIED | `annex_i_checks` array at main.rs:2154 with 5 security requirement checks |
| NIS2-01 | 30-02 | BSI TR-02102 algorithm table with 30+ entries | SATISFIED | `BSI_TR_02102_TABLE` has 33 entries (verified by `test_bsi_table_size` requiring >=20) |
| NIS2-02 | 30-02 | Deprecated/forbidden algorithms produce diagnostics | SATISFIED | MD5 → E2000; SHA-1 → W2000; classical-where-PQC-exists → W2002 |
| NIS2-03 | 30-02 | `tallow audit --nis2` generates Art.21 compliance report | SATISFIED | `run_nis2_audit()` at main.rs:2239 with crypto inventory, measure checks, recommendations |
| DORA-01 | 30-03 | DoraCitIncident.new() creates struct with all Art.19 required fields | SATISFIED | 14 fields including id, detection_time, severity, affected_clients_pct, critical_function_impaired |
| DORA-02 | 30-03 | DoraCitIncident.classify() auto-classifies severity per DORA RTS criteria | SATISFIED | `dora_classify_severity()` at interp.rs:8491; critical/high/medium/low thresholds; 8 tests pass |
| DORA-03 | 30-03 | `tallow audit --dora` generates incident inventory with compliance checks | SATISFIED | `run_dora_audit()` at main.rs:2450 checks Art.17/Art.19/Art.21 with structured output |

**Orphaned requirements check:** REQUIREMENTS.md defines `REG-07` (NIS2 incident deadline enforcement) and `REG-08` (DORA ICT incident classification). REG-08 is marked `[x]` — covered by DORA-01..03. REG-07 is marked `[ ]` and is NOT covered by Phase 30 plans (it requires runtime deadline enforcement, planned as future work).

---

## Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `src/main.rs` | 2159 | `"Incident reporting", false, "DORA logging integration pending (Phase 30 Plan 03)"` | Info | The Annex I "Incident reporting" check is hardcoded `false` with a stale message — DORA Plan 03 IS complete. This check should be updated to detect DoraCitIncident usage in the program. |
| `.planning/ROADMAP.md` | 297-298 | `- [ ] 30-02` and `- [ ] 30-03` | Warning | Plans marked incomplete in ROADMAP but summaries confirm completion on 2026-03-17 |

---

## Human Verification Required

### 1. CRA Audit Live Run

**Test:** Run `cargo run -- audit examples/showcase.tl --cra` from the project root
**Expected:** Output shows CRA Product Class, components count from Cargo.lock, Annex I checklist with 4/5 PASS items (Incident reporting will show FAIL until the stale message is fixed), and "CRA Status: COMPLIANT"
**Why human:** Requires real filesystem execution to verify Cargo.lock parsing and component count are non-zero

### 2. NIS2 Audit with Crypto Inventory

**Test:** Run `cargo run -- audit examples/pqc_crypto.tl --nis2` from the project root
**Expected:** Crypto algorithm inventory shows any PQC algorithms as Recommended; if the file uses classical algorithms with explicit `algo:` argument, W2002 warnings appear; Art.21 measures show pass/fail breakdown
**Why human:** Report formatting and readability; also verifies AST walking correctly detects actual crypto call patterns in a real .tl file

### 3. DORA Report with Incident Detection

**Test:** Run `cargo run -- audit tests/fixtures/cra_valid.tl --dora` from the project root
**Expected:** Art.19 section shows DoraCitIncident as "available" and detected in the source file; Art.17 shows @legal annotations found; DORA Status: COMPLIANT
**Why human:** Verifies the AST identifier walker (`program_mentions_identifier()`) correctly detects DoraCitIncident usage in the fixture

---

## Gaps Summary

One code gap and one documentation gap were found:

**Documentation gap:** ROADMAP.md lines 297-298 still show plans 30-02 and 30-03 as `[ ]` incomplete. Both plans have SUMMARYs confirming completion on 2026-03-17, and all tests pass. The ROADMAP update was missed. Fix: change `- [ ] 30-02` and `- [ ] 30-03` to `- [x] 30-02` and `- [x] 30-03` with completion dates.

**Code gap (info severity):** The CRA Annex I "Incident reporting" check at main.rs:2159 is hardcoded `false` with the message "DORA logging integration pending (Phase 30 Plan 03)". Since Plan 03 is now complete, this should dynamically check whether DoraCitIncident is used in the program (same AST walker as `run_dora_audit()` uses). This causes `tallow audit --cra` to always show one FAIL on Annex I even for compliant programs. It is not a blocker for the phase goal but is an inaccuracy.

The phase goal is substantively achieved: all 11 requirements (CRA-01..05, NIS2-01..03, DORA-01..03) have passing tests, all artifacts are wired into the compiler pipeline, and the EU regulatory compliance infrastructure is live. The two gaps are fixable in minutes without new architecture.

---

_Verified: 2026-03-17T16:30:00Z_
_Verifier: Claude (gsd-verifier)_
