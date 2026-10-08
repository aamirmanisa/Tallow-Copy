# Agent 08 — Capability Status Schema

## Summary
Created a JSON Schema artifact for a single machine-readable Tallow 1000x capability status record. The schema is derived from `docs/mega/tallow-1000x-capability-matrix.md` and cross-references the blocker concepts in `docs/mega/tallow-1000x-blocker-register.md`.

## Schema path
`/mnt/Personal/Nixe/schemas/tallow/capability-status.schema.json`

## Design notes
- Root object validates one capability status record with required fields: `id`, `capability`, `category`, `status`, `confidence`, `evidence`, `verification`, `upgrade_need`, `blockers`, `owner_phase`, and `last_verified`.
- Status values are normalized to lowercase and include the required enum values: `implemented`, `partial`, `stubbed`, `documented`, `missing`, `unknown`.
- Confidence values are normalized to lowercase: `high`, `medium`, `low`.
- `evidence` is a required non-empty array, matching the matrix rule that production claims need concrete evidence. Each evidence item requires `type`, `path`, and `description` at minimum.
- Evidence type enum covers the matrix evidence forms: source, test, documentation, command, generated output, observed runtime, configuration, schema, artifact, blocker, and unknown.
- `verification` is structured as an object with required `status` and `summary`, plus optional `commands`, `artifacts`, and `last_run`.
- `blockers` supports either simple blocker IDs like `BLK-001` or structured blocker references with severity, area, owner phase, next action, and blocker status, reflecting the blocker register columns.
- `owner_phase` allows phase labels seen in the blocker register, including forms such as `Phase 1` and `Phase 0/2`, plus `Cross-phase`, `Unassigned`, and `TBD`.
- `last_verified` uses JSON Schema `format: date` for the matrix/review date.

## Validation
Validated the schema file as syntactically valid JSON with `python3 -m json.tool`. Per task instruction, no unavailable JSON Schema validator was required or used.

## Commands run and exact outputs
```sh
python3 -m json.tool /mnt/Personal/Nixe/schemas/tallow/capability-status.schema.json >/dev/null && printf 'valid JSON\n'
```

Exact output:
```text
valid JSON
```

## Files changed
- `/mnt/Personal/Nixe/schemas/tallow/capability-status.schema.json`
- `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-08-capability-status-schema.md`
