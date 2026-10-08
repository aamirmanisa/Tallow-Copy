# AGENTS.override.md

## Scope

This file applies to `scripts/` at the workspace root.

## What This Directory Is

`scripts/` is an operational tooling surface, not one coherent product module. It mixes:

- PowerShell helpers
- `.tl` programs
- a few Python utilities
- benchmark runners
- gate validators
- mockups and throwaway probes

## Working Rules

- Prefer the smallest relevant script. Do not scan or run broad unrelated helpers.
- Treat `tmp_*`, generated HTML, generated CSV/JSON, logs, and probe outputs as low-signal by default.
- Do not run deploy, full scrape, benchmark, or live-system scripts unless the task explicitly calls for it.
- Read any local `package.json`, config file, or nearby docs before assuming how a script should be invoked.
- When adding new helper scripts, keep them path-scoped and non-destructive by default unless the task explicitly requires side effects.

## Verification

- Prefer static inspection first for scripts that could hit live services or generate large outputs.
- If execution is needed, run the smallest realistic command and state any skipped live-system validation explicitly.
- Do not treat root Rust commands as the default verification loop for this directory.
