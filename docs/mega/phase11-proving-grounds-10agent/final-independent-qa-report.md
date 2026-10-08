# Final independent QA report — Phase 11 controlled proving grounds

Verdict: **PASS** for the scoped Phase 11 controlled local proof.

Scope reviewed: Tallow Search + HackTheCart Phase 11 fixture-only artifact flow, report-only agent outputs, proof artifacts, human gates/non-claims, and safe validation commands.

## Summary findings

- Report-only agent outputs **01-09 exist** under `docs/mega/phase11-proving-grounds-10agent/` and are non-empty.
- Phase 11 proof artifacts are **local-only / fixture-only**:
  - `route_mix_report.json`: `network_io=none`, `target_scope=fixture-only`, `T4=0`, `browser_budget_used_count=0`.
  - `tallow_import_preview.json`: `database_writes=false`, `search_index_writes=false`, `remote_calls=false`.
  - Manifest hashes and sizes match the current file bytes for all 8 manifest entries.
- Contract tests pass for both Tallow Search and HackTheCart.
- `docs/operations/phase11-proving-grounds.md` explicitly records human-gated/non-claims: no live scraping/crawling, no production readiness, no production DB/search-index writes, no all-sites/full-catalog rollout, no credential/vault/secret readiness, no deploy/release/publish/remote service changes, no paid/large benchmark readiness, and no Windows support.
- Scope check: comparing current `git status --short` against the recorded preflight baseline at `docs/mega/phase11-proving-grounds-10agent/preflight-git-status-short.txt`, there are 23 new/changed status entries since preflight and **0 are outside the Phase 11 allowed scope**. The repository still has a very large pre-existing dirty worktree outside this phase; that appears recorded in the preflight baseline and was not treated as a new Phase 11 blocker.

## Report-only agent files verified

Command run:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe/docs/mega/phase11-proving-grounds-10agent')
for i in range(1,10):
    matches=sorted(root.glob(f'agent-{i:02d}-*.md'))
    if not matches:
        print(f'agent-{i:02d}: MISSING')
    else:
        for m in matches:
            print(f'{m.name}: {m.stat().st_size} bytes')
PY
```

Exit code: `0`

Observed output summary:

- `agent-01-current-state.md`: 20145 bytes
- `agent-02-contract-surface.md`: 27541 bytes
- `agent-03-runtime-implementation.md`: 22668 bytes
- `agent-04-test-plan.md`: 33528 bytes
- `agent-05-compliance-security.md`: 8860 bytes
- `agent-06-docs-status.md`: 36244 bytes
- `agent-07-artifacts-observability.md`: 43384 bytes
- `agent-08-integration-design.md`: 24491 bytes
- `agent-09-validation-matrix.md`: 22503 bytes

## Validation commands run

### 1) Phase 1 smoke ladder safe gate

Command run from `/mnt/Personal/Nixe`:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Exit code: `0`

Observed output summary:

- Platform/tool checks passed.
- `cargo-check` passed.
- Existing `tallow` binary/version/doctor/check/run/browser-path checks passed.
- Summary: `pass=14 warn=0 fail=0`.
- Report path printed by command: `/mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json`.

### 2) Tallow Search API tests

Command run from `/mnt/Personal/Nixe/tallow-search`:

```bash
cargo test -p tallow-search-api
```

Exit code: `0`

Observed output summary:

- Build/test completed successfully with warnings only.
- Main unit-test binary: `134 passed; 0 failed; 0 ignored`.
- Phase 11 integration test `phase11_route_mix_artifact_contract`: `4 passed; 0 failed`:
  - fixture is local and manifest-safe,
  - live external URL is rejected,
  - browser-budget use is rejected,
  - hash-checked local artifacts are written.
- Other integration tests passed; live/browser endpoint tests requiring `TALLOW_API_BASE_URL` remained ignored as expected.

### 3) HackTheCart API tests

Command run from `/mnt/Personal/Nixe/hackthecart`:

```bash
cargo test -p hackthecart-api
```

Exit code: `0`

Observed output summary:

- Build/test completed successfully with warnings only.
- Library unit tests: `15 passed; 0 failed`.
- Phase 11 integration test `phase11_tallow_import_contract`: `3 passed; 0 failed`:
  - fixture maps to product contract,
  - live/invalid product rows are rejected/quarantined,
  - hash-checked local artifacts are written.
- Additional API route tests passed.
- Doc tests: `0 passed; 0 failed; 2 ignored`.

### 4) Artifact integrity and controlled-proof field check

Command run from `/mnt/Personal/Nixe`:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('/mnt/Personal/Nixe/artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001')
manifest_path = root / 'artifact_manifest.json'
manifest = json.loads(manifest_path.read_text())
files = manifest['files']
errors = []
for entry in files:
    path = root / entry['path']
    if not path.exists():
        errors.append(f"missing {entry['path']}")
        continue
    data = path.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != entry['sha256']:
        errors.append(f"hash mismatch {entry['path']}: {digest} != {entry['sha256']}")
    if len(data) != entry['size_bytes']:
        errors.append(f"size mismatch {entry['path']}: {len(data)} != {entry['size_bytes']}")
route = json.loads((root / 'tallow-search/route_mix_report.json').read_text())
preview = json.loads((root / 'hackthecart/tallow_import_preview.json').read_text())
checks = {
    'manifest_files': len(files),
    'route_hash': next(e['sha256'] for e in files if e['path']=='tallow-search/route_mix_report.json'),
    'route_network_io': route.get('network_io'),
    'route_target_scope': route.get('target_scope'),
    'route_T4': route.get('transport_distribution', {}).get('T4'),
    'route_browser_budget_used_count': route.get('browser_budget_used_count'),
    'preview_database_writes': preview.get('side_effects', {}).get('database_writes'),
    'preview_search_index_writes': preview.get('side_effects', {}).get('search_index_writes'),
    'preview_remote_calls': preview.get('side_effects', {}).get('remote_calls'),
    'preview_products': len(preview.get('products', [])),
    'preview_quarantined': len(preview.get('quarantined', [])),
}
expected = [
    checks['route_network_io'] == 'none',
    checks['route_target_scope'] == 'fixture-only',
    checks['route_T4'] == 0,
    checks['route_browser_budget_used_count'] == 0,
    checks['preview_database_writes'] is False,
    checks['preview_search_index_writes'] is False,
    checks['preview_remote_calls'] is False,
]
if not all(expected):
    errors.append('controlled-proof field checks failed')
print(json.dumps(checks, indent=2, sort_keys=True))
if errors:
    print('RESULT FAIL')
    for e in errors: print(e)
    raise SystemExit(1)
print('RESULT PASS all manifest hashes/sizes and controlled-proof fields match')
PY
```

Exit code: `0`

Observed output summary:

```json
{
  "manifest_files": 8,
  "preview_database_writes": false,
  "preview_products": 1,
  "preview_quarantined": 1,
  "preview_remote_calls": false,
  "preview_search_index_writes": false,
  "route_T4": 0,
  "route_browser_budget_used_count": 0,
  "route_hash": "8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59",
  "route_network_io": "none",
  "route_target_scope": "fixture-only"
}
```

Result line: `RESULT PASS all manifest hashes/sizes and controlled-proof fields match`.

## Artifact checks

Files under `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/` inspected:

- `artifact_manifest.json`
- `hash-checks.json`
- `README.txt`
- `tallow-search/route_mix_report.json`
- `tallow-search/local_targets.json`
- `tallow-search/command-log.txt`
- `hackthecart/tallow_import_preview.json`
- `hackthecart/import_contract_fixture.json`
- `hackthecart/command-log.txt`

Manifest entries checked: `8`.

Key independently verified values:

- Route report:
  - `network_io`: `none`
  - `target_scope`: `fixture-only`
  - `transport_distribution.T4`: `0`
  - `browser_budget_used_count`: `0`
  - route hash: `8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59`
- HackTheCart import preview:
  - `side_effects.database_writes`: `false`
  - `side_effects.search_index_writes`: `false`
  - `side_effects.remote_calls`: `false`
  - accepted products: `1`
  - quarantined rows: `1`

## Source and test implementation review

Inspected Phase 11 implementation/test files:

- `tallow-search/api/src/phase11_route_mix.rs`
- `tallow-search/api/tests/phase11_route_mix_artifact_contract.rs`
- `hackthecart/api/src/phase11_tallow_import.rs`
- `hackthecart/api/tests/phase11_tallow_import_contract.rs`

Findings:

- Tallow Search fixture targets use `fixture://` URLs and `fixture.local` domains.
- Route mix validation rejects non-fixture URLs and any T4/browser-budget use for the local proof.
- Tallow Search generated report hardcodes `target_scope=fixture-only` and `network_io=none`.
- HackTheCart fixture rows use `fixture://` URLs.
- HackTheCart preview validation rejects non-fixture URLs, non-positive prices, empty required fields, invalid SHA-256 provenance, and invented dietary/allergen facts.
- HackTheCart preview hardcodes all side effects false.
- Tests directly exercise rejection of live/non-fixture rows and browser-budget use.

## Scope and non-claims

Command run from `/mnt/Personal/Nixe`:

```bash
python3 - <<'PY'
from pathlib import Path
import subprocess
root=Path('/mnt/Personal/Nixe')
pre=(root/'docs/mega/phase11-proving-grounds-10agent/preflight-git-status-short.txt').read_text().splitlines()
cur=subprocess.check_output(['git','status','--short'], cwd=root, text=True).splitlines()
added=sorted(set(cur)-set(pre))
allowed_prefixes=(
 'docs/mega/phase11-proving-grounds-10agent/',
 'docs/mega/tallow-1000x-blocker-register.md',
 'docs/mega/tallow-1000x-capability-matrix.md',
 'docs/mega/tallow-1000x-phase-execution-log.md',
 'docs/mega/tallow-1000x-system-map.md',
 '.hermes/phase-autopilot.yaml',
 '.hermes/project-memory.md',
 'tallow-search/',
 'hackthecart/',
 'artifacts/phase11/',
 'docs/operations/',
)
def path_from_status(line):
    return line[3:]
def allowed(line):
    p=path_from_status(line)
    paths=[x.strip() for x in p.split(' -> ')] if ' -> ' in p else [p]
    return all(any(q.startswith(pref) or q==pref.rstrip('/') for pref in allowed_prefixes) for q in paths)
print('current_lines', len(cur), 'new_since_preflight', len(added))
for l in added: print(l)
print('new_since_preflight_out_of_allowed', sum(1 for l in added if not allowed(l)))
PY
```

Exit code: `0`

Observed output summary:

- `current_lines`: `1479`
- `new_since_preflight`: `23`
- `new_since_preflight_out_of_allowed`: `0`
- New-since-preflight entries are under `hackthecart/**` or `tallow-search/**`, both allowed for this phase.

`docs/operations/phase11-proving-grounds.md` was inspected. It states Phase 11 is local fixture proof only and explicitly does not claim live external scraping/crawling, production Tallow Search readiness, production HackTheCart import readiness, production DB/search-index writes, all-sites/full-catalog rollout, credential/vault/secret readiness, legal/compliance approval for production runs, deploy/release/publish/remote service changes, paid API/large benchmark readiness, or Windows support. It also states moving to live runs, production databases, real credentials, or broad rollout requires explicit Aamir approval in that session.

## Issues / caveats

- The repository has a large dirty worktree outside the Phase 11 scope, but it was already captured in the Phase 11 preflight status file. I did not modify or attempt to fix those unrelated files.
- Cargo test output includes existing warnings; no warnings caused validation failure.

## Final decision

**PASS** — Phase 11 controlled product proving grounds meet the scoped acceptance criteria for local-only artifact proof, contract validation, artifact integrity, and non-claim/human-gate documentation. No production/live readiness is claimed.
