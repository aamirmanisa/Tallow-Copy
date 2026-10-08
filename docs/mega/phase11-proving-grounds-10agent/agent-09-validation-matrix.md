# Agent 09 — Phase 11 validation matrix report

Phase: `phase11-proving-grounds` — Tallow Search and HackTheCart controlled proving grounds  
Role: report-only validation matrix  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase11-proving-grounds-10agent/agent-09-validation-matrix.md`  
Write scope used: this file only

## Executive verdict

**Phase 11 is not currently acceptable.** BLK-017 and BLK-018 remain open until a tiny local Tallow Search route-mix proof and a formal HackTheCart artifact-to-product fixture proof exist under `artifacts/phase11/**`, hash-verify, and all required gates pass.

Important gate-location finding: as written with workdir `/mnt/Personal/Nixe`, both Rust package gates fail immediately because the root `Cargo.toml` workspace does **not** include `tallow-search/api` or `hackthecart/api`.

- Root command `cargo test -p tallow-search-api` exited `101`: package ID did not match any root workspace package.
- Root command `cargo test -p hackthecart-api` exited `101`: package ID did not match any root workspace package.
- The same command names are structurally plausible from their subworkspace roots:
  - `/mnt/Personal/Nixe/tallow-search` for `tallow-search-api`.
  - `/mnt/Personal/Nixe/hackthecart` for `hackthecart-api`.

Phase 1 smoke is root-runnable. I ran a safe probe with `--report-path /tmp/phase11-agent09-phase1-smoke-probe.json` to avoid writing the default repo report path from a report-only agent. That probe passed: `pass=14 warn=0 fail=0`.

## Scope guard / non-actions

I did not edit shared source/docs, did not create Phase 11 proof artifacts, did not run live scraping/crawling, did not use secrets/vaults/remote credentials, did not run destructive migrations/deletes/purges, did not deploy/publish, did not use paid APIs, did not write any production DB, and did not attempt an all-sites rollout.

One caveat: an initial root `cargo test -p ...` probe caused Cargo to download several crates before returning the package-not-found error. This did not modify repo source, but it may have populated the user Cargo cache.

## Evidence inspected

Key files/areas inspected via read/search tooling:

- Phase 11 instructions: `docs/mega/phase11-proving-grounds-10agent/README.md`.
- Existing failure note: `docs/mega/phase11-proving-grounds-10agent/gate-failure-report.md`.
- Root workspace: `Cargo.toml`.
- Tallow Search workspace/package: `tallow-search/Cargo.toml`, `tallow-search/api/Cargo.toml`, `tallow-search/AGENTS.md`.
- HackTheCart workspace/package: `hackthecart/Cargo.toml`, `hackthecart/api/Cargo.toml`, `hackthecart/AGENTS.md`.
- Phase 1 smoke docs/script: `docs/operations/phase1-smoke-ladder.md`, `scripts/phase1_smoke_ladder.py`.
- Blocker register: `docs/mega/tallow-1000x-blocker-register.md`.
- Existing reports: `agent-01-current-state.md`, `agent-04-test-plan.md`, `agent-07-artifacts-observability.md`.
- Existing tests under `tallow-search/api/tests/*.rs` and `hackthecart/api/tests/*.rs`.
- Artifact root probe: `artifacts/phase11` had zero files in search results.

Observed structural facts:

- Root `Cargo.toml` package is `tallow`; root workspace members are only `crates/tallow-crypto`, `crates/tallow-net`, `crates/tallow-protocol`, `crates/tallow-daemon`, and `crates/tallow-copy-engine`.
- `tallow-search/Cargo.toml` is its own workspace with member `api`; `tallow-search/api/Cargo.toml` package name is `tallow-search-api`.
- `hackthecart/Cargo.toml` is its own workspace with member `api`; `hackthecart/api/Cargo.toml` package name is `hackthecart-api`.
- `scripts/phase1_smoke_ladder.py` always writes a JSON report; default path is `artifacts/phase1/phase1_smoke_ladder_report.json`.
- Search for `routing_distribution_report|transport_distribution|pilot_metrics|t1_t2_share` under `tallow-search/api/tests` returned no matches, so direct route-mix report contract coverage still appears missing.
- Search for `phase11|tallow_import|TallowProduct|artifact-to-product|artifact_to_product|product_store_projection` under `hackthecart` returned no matches, so a formal Phase 11 Tallow artifact-to-product fixture/contract still appears missing.

## Exact lightweight probes run and outputs observed

### Probe 1 — workspace/package structure plus initial root gate attempt

Command:

```bash
pwd
python3 - <<'PY'
import tomllib
from pathlib import Path
for rel in ['Cargo.toml','tallow-search/Cargo.toml','hackthecart/Cargo.toml']:
    data = tomllib.loads(Path(rel).read_text())
    package = data.get('package', {}).get('name')
    members = data.get('workspace', {}).get('members')
    print(f'{rel}: package={package!r}; workspace_members={members!r}')
PY
cargo test -p tallow-search-api
cargo test -p hackthecart-api
python3 scripts/phase1_smoke_ladder.py --help
python3 - <<'PY'
from pathlib import Path
import os
for rel in ['scripts/phase1_smoke_ladder.py','target/debug/tallow']:
    p = Path(rel)
    print(f'{rel}: exists={p.exists()} is_file={p.is_file()} executable={os.access(p, os.X_OK)}')
PY
```

Workdir: `/mnt/Personal/Nixe`  
Overall shell exit code: `0` because the last command succeeded.

Output:

```text
/mnt/Personal/Nixe
Cargo.toml: package='tallow'; workspace_members=['crates/tallow-crypto', 'crates/tallow-net', 'crates/tallow-protocol', 'crates/tallow-daemon', 'crates/tallow-copy-engine']
tallow-search/Cargo.toml: package=None; workspace_members=['api']
hackthecart/Cargo.toml: package=None; workspace_members=['api', 'core', 'storage', 'jobs', 'mailer', 'importers', 'geo', 'ml', 'ocr', 'content', 'migrate', 'fastembed', 'indexer']
 Downloading crates ...
  Downloaded file-id v0.2.3
  Downloaded axum-macros v0.5.1
  Downloaded hash32 v0.2.1
  Downloaded notify-debouncer-full v0.5.0
  Downloaded heapless v0.7.17
  Downloaded zerocopy-derive v0.8.40
  Downloaded proptest v1.11.0
error: package ID specification `tallow-search-api` did not match any packages
error: package ID specification `hackthecart-api` did not match any packages
usage: phase1_smoke_ladder.py [-h] [--tallow-binary TALLOW_BINARY]
                              [--report-path REPORT_PATH] [--skip-build]
                              [--skip-targeted-tests]

Run Linux/CachyOS Phase 1 Tallow smoke ladder

options:
  -h, --help            show this help message and exit
  --tallow-binary TALLOW_BINARY
                        Tallow binary to smoke test
  --report-path REPORT_PATH
                        JSON report output path
  --skip-build          Do not run cargo build --bin tallow before binary
                        checks
  --skip-targeted-tests
                        Skip targeted browser/codegen regression tests
scripts/phase1_smoke_ladder.py: exists=True is_file=True executable=True
target/debug/tallow: exists=True is_file=True executable=True
```

Interpretation:

- This confirms the root workspace package mismatch for both Rust gates.
- It also confirms the smoke ladder script and current root Tallow binary exist and are executable.
- Because the two cargo failures were followed by later successful commands, Probe 2 reran them with explicit exit-code capture.

### Probe 2 — root gate exit codes and safe Phase 1 smoke probe

Command:

```bash
set +e
printf 'COMMAND: cargo test -p tallow-search-api\n'
cargo test -p tallow-search-api
printf 'EXIT: %s\n' "$?"
printf '\nCOMMAND: cargo test -p hackthecart-api\n'
cargo test -p hackthecart-api
printf 'EXIT: %s\n' "$?"
printf '\nCOMMAND: python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests --report-path /tmp/phase11-agent09-phase1-smoke-probe.json\n'
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests --report-path /tmp/phase11-agent09-phase1-smoke-probe.json
printf 'EXIT: %s\n' "$?"
printf '\nCOMMAND: python3 - <<PY ... report probe summary\n'
python3 - <<'PY'
from pathlib import Path
p = Path('/tmp/phase11-agent09-phase1-smoke-probe.json')
print(f'report_exists={p.exists()} size={p.stat().st_size if p.exists() else 0}')
if p.exists():
    import json
    data=json.loads(p.read_text())
    print(f"passed={data.get('passed')} summary={data.get('summary')} active_blockers={data.get('active_blockers')}")
    for r in data.get('results', []):
        if r.get('status') != 'pass':
            print(f"nonpass {r.get('name')}: status={r.get('status')} blockers={r.get('blocker_ids')} message={r.get('message')}")
PY
printf 'EXIT: %s\n' "$?"
```

Workdir: `/mnt/Personal/Nixe`  
Overall shell exit code: `0` because `set +e` was used and the final summary command succeeded.

Output:

```text
COMMAND: cargo test -p tallow-search-api
error: package ID specification `tallow-search-api` did not match any packages
EXIT: 101

COMMAND: cargo test -p hackthecart-api
error: package ID specification `hackthecart-api` did not match any packages
EXIT: 101

COMMAND: python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests --report-path /tmp/phase11-agent09-phase1-smoke-probe.json
Tallow Phase 1 smoke ladder — Linux/CachyOS
Repo: /mnt/Personal/Nixe
Binary: /mnt/Personal/Nixe/target/debug/tallow
[PASS] platform:uname: command completed
[PASS] tool:cargo: command completed
[PASS] tool:rustc: command completed
[PASS] tool:git: command completed
[PASS] tool:node: command completed
[PASS] tool:npm: command completed
[PASS] cargo-check: command completed
[PASS] tallow-binary-present: found executable: /mnt/Personal/Nixe/target/debug/tallow
[PASS] tallow---version: command completed
[PASS] tallow-version: command completed
[PASS] tallow-doctor: command completed
[PASS] tallow-check-hello: command completed
[PASS] tallow-run-hello: command completed
[PASS] tallow-browser-path: command completed

Summary: pass=14 warn=0 fail=0
Report: /tmp/phase11-agent09-phase1-smoke-probe.json
EXIT: 0

COMMAND: python3 - <<PY ... report probe summary
report_exists=True size=19000
passed=True summary={'pass': 14, 'warn': 0, 'fail': 0} active_blockers=[]
EXIT: 0
```

Interpretation:

- Required cargo commands are **not root-runnable** in the current repository structure.
- Phase 1 smoke with skipped build/targeted tests is root-runnable and passed when its report was redirected to `/tmp`.
- The exact manifest command without `--report-path` is likely to pass, but it will write `artifacts/phase1/phase1_smoke_ladder_report.json`; final integration/QA should account for that write explicitly.

## Required gate matrix

Legend: PASS = required for Phase 11 acceptance; BLOCKED = cannot be accepted until resolved; WARN = acceptable only if documented and not replacing a required gate; N/A = not claimable in Phase 11.

| ID | Gate | Command as listed | Root result now | Correct/likely runnable workdir | Acceptance requirement | Current disposition |
|---|---|---|---|---|---|---|
| G1 | Phase 1 smoke regression | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | Not run exactly because default writes `artifacts/phase1/**`; safe `/tmp` report probe passed with exit `0`, summary `pass=14 warn=0 fail=0`. | `/mnt/Personal/Nixe` | Final QA must run exact required command or an explicitly approved equivalent report path; exit `0`; no failed rungs; no live-browser claim. | **Likely PASS from root**, but exact final gate still required. |
| G2 | Tallow Search API package gate | `cargo test -p tallow-search-api` | Exit `101`, package ID did not match root workspace. | `/mnt/Personal/Nixe/tallow-search` | Must pass from the Tallow Search subworkspace, or manifest must be corrected to use `--manifest-path tallow-search/Cargo.toml`; no live crawling/credentials. | **BLOCKED if run from root**; expected root failure is a gate-workdir issue, not test evidence. |
| G3 | HackTheCart API package gate | `cargo test -p hackthecart-api` | Exit `101`, package ID did not match root workspace. | `/mnt/Personal/Nixe/hackthecart` | Must pass from the HackTheCart subworkspace, or manifest must be corrected to use `--manifest-path hackthecart/Cargo.toml`; no production DB/remote credentials. | **BLOCKED if run from root**; expected root failure is a gate-workdir issue, not test evidence. |
| G4 | BLK-017 proof artifact | No required command yet beyond package gate. | No `artifacts/phase11/**` proof found. | Local fixture/proof runner only. | Tiny controlled route-mix artifact exists, has command log, route rows, manifest, and hash verification. | **BLOCKED**. |
| G5 | BLK-018 import contract fixture | No required command yet beyond package gate. | No formal Phase 11 Tallow artifact-to-product contract found by search. | Local fixture/proof runner only. | Mapping contract plus input/output fixture exists, product/store fields validated, no production DB writes. | **BLOCKED**. |

## Focused probes / narrower tests for Phase 11

These probes should run before full package gates when implementing the corresponding closure slice. They do not replace the required full gates.

| Area | Command | Workdir | Purpose | Required outcome |
|---|---|---|---|---|
| Tallow Search route fallback | `cargo test -p tallow-search-api --test route_fallback_escalation` | `/mnt/Personal/Nixe/tallow-search` | Narrow proof that route ladder/fallback behavior remains stable. | Exit `0` before claiming route-mix semantics. |
| Tallow Search artifact behavior | `cargo test -p tallow-search-api --test execute_artifact_behavior` | `/mnt/Personal/Nixe/tallow-search` | Confirms local/temp artifact behavior and capture level expectations. | Exit `0` if Phase 11 route proof relies on existing artifact writers. |
| Tallow Search policy/router | `cargo test -p tallow-search-api --test policy_router_contracts` | `/mnt/Personal/Nixe/tallow-search` | Guards job start/stop and policy alias behavior. | Exit `0` if route execution/policy changes. |
| Tallow Search runtime wiring | `cargo test -p tallow-search-api --test runtime_wiring_smoke` | `/mnt/Personal/Nixe/tallow-search` | Checks execute/runtime wiring at the narrowest existing level. | Exit `0` before broader API gate if execution code changes. |
| New BLK-017 contract probe | `cargo test -p tallow-search-api --test phase11_route_mix_artifact_contract` | `/mnt/Personal/Nixe/tallow-search` | Should validate `schema_version`, offline/local scope, tiny target set, route counts, fallback metadata, non-claims, bytes/hash fields. | Must exist and pass before closing BLK-017. |
| HackTheCart search route | `cargo test -p hackthecart-api --test route_search -- --nocapture` | `/mnt/Personal/Nixe/hackthecart` | Validates product/search response shape used by downstream proof. | Exit `0` if product projection feeds API/search shape. |
| HackTheCart router smoke | `cargo test -p hackthecart-api --test routes -- --nocapture` | `/mnt/Personal/Nixe/hackthecart` | Checks broader API route surface after state/router changes. | Exit `0` if API surface changes. |
| HackTheCart importer primitives | `cargo test -p hackthecart-importers` | `/mnt/Personal/Nixe/hackthecart` | Covers canonical IDs, normalization, parsing, merge primitives if reused by contract mapper. | Recommended for BLK-018; failure must be recorded, not bypassed. |
| New BLK-018 contract probe | `cargo test -p hackthecart-api --test phase11_tallow_import_contract` | `/mnt/Personal/Nixe/hackthecart` | Should validate pure fixture-to-product projection with no DB writes and no invented nutrition/dietary/allergen/equivalence fields. | Must exist and pass before closing BLK-018. |

## Artifact integrity checks required for acceptance

Phase 11 proof artifacts should live only under `artifacts/phase11/**` and should not replace runtime caches or production export paths as acceptance evidence.

Minimum required artifact bundles:

1. `artifacts/phase11/tallow-search-route-mix-local/`
   - `command-log.txt`
   - local/tiny route plan or fixture input
   - route-attempt rows, e.g. `route_mix.jsonl`
   - `routing_distribution_report.json` or Phase 11 equivalent
   - validation report with `network_scope=local_fixture_only` / `offline-fixture`
   - `artifact_manifest.json`
   - `manifest_hash_verification.json`
2. `artifacts/phase11/hackthecart-import-contract-local/`
   - `command-log.txt`
   - Tallow source artifact fixture
   - explicit mapping contract
   - mapped product/store/price projection
   - reject/quarantine log, even if empty
   - product validation report
   - `artifact_manifest.json`
   - `manifest_hash_verification.json`

Mandatory integrity criteria:

- Manifest uses compatible artifact classes, preferably `tallow.artifact_manifest.v1` classes: `manifest`, `normalized_rows`, `metrics`, `logs`, `quarantine`, `other` as applicable.
- Every listed file path is relative, remains inside its proof directory, exists, and has byte count plus SHA-256.
- `manifest_hash_verification.json` hashes the finalized `artifact_manifest.json` and all listed files. Avoid self-hash ambiguity inside `artifact_manifest.json`.
- Scope/non-claim fields are machine-readable: no live external scraping, no credentials, no production DB writes, no paid API, no all-sites rollout, no Windows support claim, no production/live readiness claim.
- Hash verification must be rerun after final edits; stale hash files block acceptance.

Suggested final hash-verification command template:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
roots = [
    Path('artifacts/phase11/tallow-search-route-mix-local'),
    Path('artifacts/phase11/hackthecart-import-contract-local'),
]
for root in roots:
    manifest_path = root / 'artifact_manifest.json'
    manifest = json.loads(manifest_path.read_text())
    assert manifest.get('schema_version') == 'tallow.artifact_manifest.v1', manifest_path
    assert manifest.get('files'), manifest_path
    for entry in manifest['files']:
        rel = Path(entry['path'])
        assert not rel.is_absolute(), rel
        path = (root / rel).resolve()
        assert root.resolve() in path.parents or path == root.resolve(), path
        data = path.read_bytes()
        assert len(data) == entry['bytes'], (path, len(data), entry['bytes'])
        assert hashlib.sha256(data).hexdigest() == entry['sha256'], path
print('phase11 artifact manifests verified')
PY
```

Acceptance requires exit `0` and the success line. Any missing file, absolute/escaping path, byte mismatch, hash mismatch, wrong schema, or stale manifest blocks acceptance.

## QA criteria / stop rules

Final QA must record exact commands, workdirs, exit codes, and outputs for:

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` from `/mnt/Personal/Nixe` or an explicitly approved equivalent that preserves the required smoke semantics.
- `cargo test -p tallow-search-api` from `/mnt/Personal/Nixe/tallow-search` unless the root manifest is changed to include that package or the command is changed to `--manifest-path`.
- `cargo test -p hackthecart-api` from `/mnt/Personal/Nixe/hackthecart` unless the root manifest is changed to include that package or the command is changed to `--manifest-path`.
- Any focused probes used to validate BLK-017/BLK-018 implementation.
- Artifact hash verification for all Phase 11 proof bundles.

Stop and do not accept Phase 11 if any of these occur:

- Required gate exits nonzero.
- Required cargo gates are run from root and fail with package-not-found; that is not a real package-test result.
- A proof performs live external scraping/crawling without explicit human approval.
- Any proof uses real secrets, vault resolution, remote credentials, production DB writes, destructive migrations/deletes/purges, paid APIs, deploy/publish, Windows support, or all-sites rollout.
- Tallow Search route proof lacks per-route evidence for selected transport/tier, fallback, status/error class, stop reason, and route summary.
- HackTheCart import proof lacks explicit mapping from Tallow artifact fields to product/store/listing/price/search fields.
- Product fixture silently invents nutrition, dietary tags, allergens, SNAP eligibility, cross-store equivalence, prices, store provenance, or quality fields not present or deterministically/default-explicit in source data.
- Artifact manifests are missing, stale, outside `artifacts/phase11/**`, or fail byte/hash verification.
- Final docs imply production/live readiness, broad rollout, benchmark superiority, or product data-quality signoff beyond the controlled local fixture proof.

## Final acceptance matrix

| Acceptance item | Required evidence | Current status | Pass condition |
|---|---|---|---|
| Root Phase 1 smoke | Exact final gate output and JSON report | Safe `/tmp` probe passed; exact default-report command not run by Agent 09. | Exit `0`, `fail=0`, no live claim. |
| Tallow Search API gate | `cargo test -p tallow-search-api` output | Root run fails with package-not-found. | Run from `/mnt/Personal/Nixe/tallow-search` or manifest-path equivalent; exit `0`. |
| HackTheCart API gate | `cargo test -p hackthecart-api` output | Root run fails with package-not-found. | Run from `/mnt/Personal/Nixe/hackthecart` or manifest-path equivalent; exit `0`. |
| BLK-017 route-mix proof | Local/tiny Tallow Search artifact bundle | Not found. | Bundle exists under `artifacts/phase11/**`, validates route-mix contract, hash-verifies. |
| BLK-018 import contract | Local HackTheCart fixture/mapping bundle | Not found. | Contract maps Tallow artifact to product/store/price/search projection, no DB writes, hash-verifies. |
| Artifact integrity | `artifact_manifest.json` + `manifest_hash_verification.json` | No Phase 11 artifacts found. | All files exist, bytes/SHA-256 match, paths are relative/in-bundle. |
| Compliance/security | Scope guard/non-claims in command logs and manifests | Only report-only non-actions by Agent 09. | No forbidden/human-gated actions; no overclaims. |
| QA truthfulness | Final independent QA report | Not attempted by Agent 09. | Exact outputs recorded; pre-existing dirty state/gate failures separated from Phase 11 implementation changes. |

## Bottom line for parent/integration agent

The validation matrix should treat the two Rust gates as **workdir-sensitive required gates**. Running them from `/mnt/Personal/Nixe` currently produces deterministic false failures before any package tests execute. Final integration should either run them from their subworkspace roots or update the gate invocation to use explicit manifest paths. Even after that correction, Phase 11 remains blocked until the BLK-017 and BLK-018 local proof artifacts and focused contract probes exist and pass.
