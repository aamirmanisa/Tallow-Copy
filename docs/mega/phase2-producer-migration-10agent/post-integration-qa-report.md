# Post-Integration QA Report — Phase 2 BLK-008 Normalizer Slice

## Summary

QA reviewed the post-integration Phase 2 BLK-008 normalizer slice in `/mnt/Personal/Nixe`.

Narrow claim checked: Linux-native/stdlib-only v1/string-target -> `tallow.target_manifest.v2` object-target normalization plus validation with `--target-manifest`.

Result: the slice matches the narrow claim. The normalizer compiles, converts `configs/tallow/targets.example.json` into a deterministic v2 manifest with 5 object targets, uses `GET` for legacy string targets, synthesizes approval-required compliance in compat mode, emits a normalization report, and the extended validator accepts both the fresh `/tmp` artifact and the checked-in generated artifact. Strict mode fails closed when target-level compliance is absent unless synthesis is explicitly allowed.

Docs/status reviewed do not claim full BLK-008 closure, live browser proof, benchmark readiness, production scraper readiness, or Windows support. They consistently keep BLK-008 at Partial / partially open until launcher/injection/runtime object-target execution lands.

## Commands run and exact outputs

Command:

```text
python3 -m py_compile scripts/normalize_tallow_targets.py scripts/validate_tallow_contracts.py
```

Output:

```text
```

Exit code: 0.

Command:

```text
rm -f /tmp/qa-target-manifest.v2.json /tmp/qa-normalization-report.json; python3 scripts/normalize_tallow_targets.py --input configs/tallow/targets.example.json --output /tmp/qa-target-manifest.v2.json --report /tmp/qa-normalization-report.json
```

Output:

```text
normalization warnings: 9
target manifest normalized: /tmp/qa-target-manifest.v2.json
```

Exit code: 0.

Command:

```text
python3 scripts/validate_tallow_contracts.py --target-manifest /tmp/qa-target-manifest.v2.json
```

Output:

```text
contract validation passed
```

Exit code: 0.

Command:

```text
python3 scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
```

Output:

```text
contract validation passed
```

Exit code: 0.

Command:

```text
python3 - <<'PY'
import json
from pathlib import Path
paths = [
    Path('/tmp/qa-target-manifest.v2.json'),
    Path('/tmp/qa-normalization-report.json'),
    Path('artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json'),
    Path('artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json'),
]
for p in paths:
    data = json.loads(p.read_text(encoding='utf-8'))
    schema_version = data.get('schema_version') if isinstance(data, dict) else None
    if schema_version == 'tallow.target_manifest.v2':
        targets = data.get('targets', [])
        target_types = sorted({type(t).__name__ for t in targets})
        methods = sorted({t.get('method') for t in targets if isinstance(t, dict)})
        compliance_required = all(isinstance(t, dict) and isinstance(t.get('compliance'), dict) and t['compliance'].get('requires_approval') is True for t in targets)
        print(f'{p}: parse=ok schema_version={schema_version} targets={len(targets)} target_types={target_types} methods={methods} approval_required_all={compliance_required}')
    else:
        print(f'{p}: parse=ok schema_version={schema_version} passed={data.get("passed")} target_count={data.get("target_count")} warnings={len(data.get("warnings", []))} errors={len(data.get("errors", []))}')
PY
```

Output:

```text
/tmp/qa-target-manifest.v2.json: parse=ok schema_version=tallow.target_manifest.v2 targets=5 target_types=['dict'] methods=['GET'] approval_required_all=True
/tmp/qa-normalization-report.json: parse=ok schema_version=tallow.target_normalization_report.v1 passed=True target_count=5 warnings=9 errors=0
artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json: parse=ok schema_version=tallow.target_manifest.v2 targets=5 target_types=['dict'] methods=['GET'] approval_required_all=True
artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json: parse=ok schema_version=tallow.target_normalization_report.v1 passed=True target_count=5 warnings=9 errors=0
```

Exit code: 0.

Command:

```text
python3 - <<'PY'
from pathlib import Path
pairs = [
    (Path('/tmp/qa-target-manifest.v2.json'), Path('artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json')),
]
for left, right in pairs:
    print(f'{left} == {right}: {left.read_bytes() == right.read_bytes()}')
PY
sha256sum /tmp/qa-target-manifest.v2.json artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json /tmp/qa-normalization-report.json artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json
```

Output:

```text
/tmp/qa-target-manifest.v2.json == artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json: True
707ed2d9eab204ad321b55b111499da2e05270382ed90f382b6e3945d1877092  /tmp/qa-target-manifest.v2.json
707ed2d9eab204ad321b55b111499da2e05270382ed90f382b6e3945d1877092  artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
4e14d2a974d829ffa1e4ef542c5b5f015d5e28c880a99e724062097c3bc7256d  /tmp/qa-normalization-report.json
be9e66da259e31d53a6896033c24941661962915c47879c99df02af7f113ca48  artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json
```

Exit code: 0.

Note: the manifest bytes match exactly. The report hashes differ because the report records the output path and output hash, so `/tmp` regeneration intentionally differs from the checked-in artifact report.

Command:

```text
python3 scripts/normalize_tallow_targets.py --input configs/tallow/targets.example.json --mode strict --check; printf 'strict_exit=%s\n' "$?"
```

Output:

```text
- compliance.missing targets[0].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[1].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[2].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[3].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[4].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
target normalization failed: normalization failed with 5 error(s)
strict_exit=1
```

Command:

```text
sha256sum configs/tallow/targets.example.json
```

Output:

```text
36b7ab6a20ea24ad9d18777244876dcc8eed3fd49e5a1f6f7f473a2af1f5aaaf  configs/tallow/targets.example.json
```

Exit code: 0.

Command:

```text
git status --short -- configs/tallow/targets.example.json scripts/normalize_tallow_targets.py scripts/validate_tallow_contracts.py artifacts/phase2/normalized-targets docs/mega/phase2-producer-migration-10agent docs/operations/tallow-target-normalization.md docs/operations/tallow-contract-validation.md docs/architecture/tallow-phase2-contracts.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-phase-execution-log.md .hermes/project-memory.md
```

Output before writing this QA report:

```text
?? .hermes/project-memory.md
?? configs/tallow/targets.example.json
?? docs/architecture/tallow-phase2-contracts.md
?? docs/mega/phase2-producer-migration-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/operations/tallow-contract-validation.md
?? docs/operations/tallow-target-normalization.md
?? scripts/normalize_tallow_targets.py
?? scripts/validate_tallow_contracts.py
```

Exit code: 0.

## Spec/status findings

- `scripts/normalize_tallow_targets.py` is Linux-native/std-lib Python and explicitly documents that it does not execute requests or prove launcher/runtime support.
- The legacy example input is a v1-style manifest with `targets` as URL strings. Its source SHA-256 starts with `36b7ab6a20ea`, matching the generated artifact name.
- Fresh regeneration from `configs/tallow/targets.example.json` produced byte-identical manifest content to `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`.
- The generated manifest is `schema_version=tallow.target_manifest.v2`, has 5 targets, all targets are objects, all migrated legacy string targets use `method=GET`, and all synthesized compliance records are approval-required.
- The generated normalization report is `schema_version=tallow.target_normalization_report.v1`, `passed=True`, `target_count=5`, `warnings=9`, `errors=0`.
- Warnings are expected for this legacy input: scheduler-only `wave_concurrency` is dropped from the v2 target manifest, and missing target-level compliance is synthesized conservatively in compat mode.
- `scripts/validate_tallow_contracts.py --target-manifest` accepts both the regenerated `/tmp` manifest and the canonical generated artifact.
- Strict mode fails closed for the legacy input when compliance would be synthesized without explicit permission.
- Status/docs checked:
  - `docs/operations/tallow-target-normalization.md`
  - `docs/operations/tallow-contract-validation.md`
  - `docs/architecture/tallow-phase2-contracts.md`
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-docs-contract-map.md`
  - `docs/mega/tallow-1000x-phase-execution-log.md`
  - `.hermes/project-memory.md`
- These docs consistently frame the work as a narrow Linux/CachyOS BLK-008 normalizer/validation slice, with BLK-008 still Partial / partially open pending launcher/injection/runtime object-target execution.
- No reviewed status doc claims live browser proof, benchmark/performance readiness, production scraper readiness, or Windows support from this slice.
- Dirty-worktree check was path-scoped because the repository is intentionally very dirty. Relevant integration paths are untracked as expected for this working session; no reset/stash/revert/staging was performed.

## Issues requiring fixes

None for the narrow BLK-008 normalizer/validation slice.

Follow-up work remains, but it is outside this slice rather than a QA blocker:

- Wire normalized v2 object targets into launcher/injection/runtime paths.
- Preserve or fail fast for method/body/graphql/auth/compliance/artifact metadata instead of silently downgrading to URL-only GET.
- Add runtime proof for full object-target semantics before closing BLK-008.

## Verdict: APPROVED
