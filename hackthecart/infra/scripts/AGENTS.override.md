# AGENTS.override.md

## Scope

This file applies to `hackthecart/infra/scripts/`.

## What This Directory Is

This is an operational script bucket with mixed runtimes and high side-effect risk.

It includes:

- Node / `.mjs` / `.js` / `.cjs` helpers
- scraper and enrichment scripts
- deploy and upload helpers
- generated outputs
- nested `node_modules/`

## Priorities

- Avoid unintended live-system side effects.
- Do not run broad scrapers, backfills, deploy helpers, or upload flows unless the task explicitly calls for them.
- Prefer the smallest targeted script or sample run.

## Working Rules

- Treat `node_modules/`, generated CSV/JSON dumps, and run-output artifacts as low-signal by default.
- Read any local `package.json` and the target script together before invoking anything.
- Be cautious with scripts that read or write repo-root data files; those are workflow-sensitive, not casual cleanup targets.
- Prefer static inspection when execution would hit live systems or generate large outputs.

## Verification

- Use the narrowest runnable command that proves the specific change.
- If you avoid executing a script because it would touch live systems, say so explicitly.
