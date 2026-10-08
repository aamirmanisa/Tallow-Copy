# Tallow Phase 2 Contract Consolidation Implementation Plan

> **For Hermes:** Use subagent-driven-development skill to implement this plan task-by-task. Keep the dirty-worktree report-only discipline for reconnaissance, then serialize shared schema/source edits.

**Goal:** Turn Phase 2 from drift reports into versioned, Linux-verifiable contracts for target manifests, extraction/data quality, error taxonomy, artifacts/replay, compliance policy, and stdlib surface truth.

**Architecture:** Create a contract spine under `schemas/tallow/`, `configs/tallow/`, `docs/architecture/`, and lightweight Linux-native validators. Existing PowerShell scripts remain legacy/producers until migrated; new contracts must support backward-compatible migration from current v1/string-target artifacts without overclaiming production readiness.

**Tech Stack:** JSON Schema Draft 2020-12, Python 3.11 stdlib validation helpers, Rust cargo checks/tests for runtime surfaces, existing Tallow CLI smoke ladder.

---

## Current context

Phase 1 Linux/CachyOS is closed. Report-only Phase 2 reconnaissance produced:

- `docs/mega/phase2-contract-reports/agent-01-target-manifest-contract.md`
- `docs/mega/phase2-contract-reports/agent-02-extraction-data-quality-contract.md`
- `docs/mega/phase2-contract-reports/agent-03-artifact-replay-contract.md`
- `docs/mega/phase2-contract-reports/agent-04-error-taxonomy-retry-contract.md`
- `docs/mega/phase2-contract-reports/agent-05-compliance-policy-contract.md`
- `docs/mega/phase2-contract-reports/agent-06-stdlib-surface-contract.md`

Key findings:

- BLK-008: `configs/tallow/targets.schema.json` only permits string URL targets, while scripts accept richer object targets and then lose method/payload semantics.
- BLK-009: current `full-run.schema.json` validates fetch/probe rows, not schema-first normalized extraction rows.
- BLK-010: stdlib declarations, Rust modules, interpreter inline dispatch, codegen, docs, tests, and examples are materially out of sync.
- BLK-015: policy gates cover allow/deny/robots/rate limits only; no legal metadata, vault refs, PII/redaction, retention, audit, approval, or budget contract.
- Cross-cutting: artifact/replay contracts are mostly docs + PowerShell implementation, without Linux-native schemas/validators.
- Linux/CachyOS lacks `pwsh`; Phase 2 verification needs native Python/Rust gates even if PowerShell producers stay for now.

## Phase 2 gate definition

Phase 2 is complete only when:

1. Versioned contract schemas exist and parse as JSON.
2. Example canonical manifests/artifacts validate with Linux-native tooling.
3. Legacy v1/string-target examples have an explicit migration path.
4. Blocker register and capability matrix distinguish contract-defined vs producer-migrated vs runtime-verified.
5. Phase 1 smoke ladder remains green.

Do **not** claim live-browser, benchmark, distributed execution, or production scraper readiness from Phase 2 alone.

---

## Task 1: Add contract spine schemas and examples

**Objective:** Create the minimum versioned schemas/examples needed for Phase 2 integration without changing existing producers yet.

**Files:**

- Create: `schemas/tallow/error-taxonomy.schema.json`
- Create: `schemas/tallow/extraction-schema.schema.json`
- Create: `schemas/tallow/target-manifest-v2.schema.json`
- Create: `schemas/tallow/artifact-manifest.schema.json`
- Create: `schemas/tallow/contract-index.json`
- Create: `configs/tallow/targets.v2.example.json`
- Create: `schemas/tallow/examples/product-listing.extraction.schema.json`

**Implementation notes:**

- Use `$schema: https://json-schema.org/draft/2020-12/schema` everywhere.
- Use stable schema versions:
  - `tallow.error_taxonomy.v1`
  - `tallow.extraction_schema.v1`
  - `tallow.target_manifest.v2`
  - `tallow.artifact_manifest.v1`
- Keep schemas conservative and explicit with `additionalProperties: false` on top-level objects.
- `target-manifest-v2` must support canonical object targets with:
  - `id`, `url`, `method`, `headers`, `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `compliance`, `retry`, `tags`.
- Include `legacy_compat` or `migration` metadata documenting v1 string-target conversion.
- `error-taxonomy` must define canonical `error_kind` values and flags: `retryable`, `replayable`, `policy_escalation`.
- `extraction-schema` must define fields with selectors, type/coercion, required/optional, confidence, null reasons, source evidence, pagination, drift, and quarantine behavior.
- `artifact-manifest` must include request/response metadata, hashes, redaction status, retention, replay safety, and links to extraction/error contracts.

**Validation:**

Run:

```bash
python3 -m json.tool schemas/tallow/error-taxonomy.schema.json >/dev/null
python3 -m json.tool schemas/tallow/extraction-schema.schema.json >/dev/null
python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/dev/null
python3 -m json.tool schemas/tallow/artifact-manifest.schema.json >/dev/null
python3 -m json.tool schemas/tallow/contract-index.json >/dev/null
python3 -m json.tool configs/tallow/targets.v2.example.json >/dev/null
python3 -m json.tool schemas/tallow/examples/product-listing.extraction.schema.json >/dev/null
```

Expected: all exit `0`.

---

## Task 2: Add Linux-native contract validator

**Objective:** Add a stdlib-only validator that can run in Linux/CachyOS without PowerShell or third-party Python packages.

**Files:**

- Create: `scripts/validate_tallow_contracts.py`
- Create: `docs/operations/tallow-contract-validation.md`

**Implementation notes:**

- Do not implement full JSON Schema. Implement targeted checks for Phase 2 examples:
  - all listed schema/example JSON files parse;
  - contract index entries point to existing files;
  - target manifest v2 example has `schema_version`, non-empty object `targets[]`, per-target `id`, `url`, `method`, and compliance/policy metadata;
  - extraction example has `schema_version`, `fields[]`, field `name`, `type`, and at least one selector/source path;
  - error taxonomy has unique `error_kind` values and required flags;
  - artifact manifest schema JSON parses and declares expected top-level required keys.
- Produce a machine-readable report when `--report-path` is supplied.
- Exit non-zero on violations.

**Validation:**

Run:

```bash
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 -m json.tool artifacts/phase2/contract_validation_report.json >/dev/null
```

Expected: validator exits `0`, report parses, `passed: true`.

---

## Task 3: Document Phase 2 contract semantics

**Objective:** Make the new contracts understandable and keep old PowerShell-era contracts scoped as legacy/transitional.

**Files:**

- Create: `docs/architecture/tallow-phase2-contracts.md`
- Modify: `docs/mega/tallow-1000x-docs-contract-map.md`
- Modify: `docs/mega/tallow-1000x-capability-matrix.md`
- Modify: `docs/mega/tallow-1000x-blocker-register.md`

**Implementation notes:**

- Document each contract, version, owner file, producer status, validator status, and migration status.
- Mark BLK-008/009/010/015 as **contract-defined / producer migration pending**, not closed, unless producers and validators actually use them.
- Keep Windows/PowerShell legacy tooling deferred/non-target for Linux/CachyOS runtime, but preserve docs as evidence.

**Validation:**

Run:

```bash
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 -m json.tool schemas/tallow/contract-index.json >/dev/null
```

Expected: pass.

---

## Task 4: Add first stdlib surface manifest generator scaffold

**Objective:** Convert BLK-010 from prose drift to a reproducible manifest artifact for scraper-critical stdlib APIs.

**Files:**

- Create: `scripts/generate_stdlib_surface_manifest.py`
- Create: `schemas/tallow/stdlib-surface-manifest.schema.json`
- Create: `artifacts/phase2/stdlib_surface_manifest.json` during validation, not committed as source contract unless desired.
- Create/modify docs: `docs/architecture/stdlib-surface-manifest.md`

**Implementation notes:**

- Start with static, conservative parsing/regex of known files; do not try to solve full Tallow parsing.
- Cover first modules: `http`, `html`, `json`, `env`, `fs`, `process`, `time`, `browser`.
- Emit statuses: `native-real`, `native-simulated`, `inline`, `sentinel`, `declared-only`, `unknown`.
- Include evidence fields: declared_in, rust_module, interpreter_match, tests, docs, examples.

**Validation:**

Run:

```bash
python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phase2/stdlib_surface_manifest.json
python3 -m json.tool artifacts/phase2/stdlib_surface_manifest.json >/dev/null
cargo test --locked --test stdlib_dispatch -- --nocapture
cargo test --locked --test stdlib_json -- --nocapture
```

Expected: generator exits `0`, JSON parses, targeted tests pass.

---

## Task 5: Revision gate and Phase 2 status update

**Objective:** Ensure the contract spine is honest before producer migration work begins.

**Files:**

- Create: `docs/mega/phase2-contract-reports/agent-08-phase2-qa-report.md`
- Modify: `.hermes/project-memory.md`
- Modify: `docs/mega/tallow-1000x-phase-execution-log.md`

**Validation:**

Run:

```bash
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Expected: contract validator passes; Phase 1 reduced regression smoke passes.

**Review:**

- Spec review: new contracts match Phase 2 reports and blocker register.
- Quality review: no overclaims, no producer migration claimed before scripts/code actually use contracts.

---

## Risks and constraints

- The repo is intentionally dirty. Keep file boundaries narrow and never revert unrelated work.
- Current PowerShell producers cannot be executed on Linux/CachyOS without installing `pwsh`; Phase 2 must not rely on them for acceptance.
- JSON Schema validation libraries are not guaranteed installed; use stdlib targeted checks unless a venv/tool dependency is explicitly added.
- Contract-defined is not the same as runtime-verified. Preserve that distinction in status docs.
- Live browser, benchmarks, adaptive queue, and production compliance enforcement are later gates.
