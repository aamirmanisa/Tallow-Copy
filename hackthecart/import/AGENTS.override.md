# AGENTS.override.md

## Scope

This file applies to `hackthecart/import/`.

## What This Directory Is

This is a separate Rust crate for import and normalization work. It is not the same workflow as the main `hackthecart/` workspace crates.

## Priorities

- Dataset correctness and attribution beat throughput.
- Prefer small fixtures and targeted samples over full external dataset runs.
- Do not pull or process large upstream dumps unless the task explicitly requires it.

## Working Rules

- Treat Open Food Facts and USDA-derived data as licensed/reference inputs with attribution constraints.
- Prefer synthetic or reduced fixtures when writing or debugging tests.
- Avoid regenerating full import outputs unless the task is specifically about a full import flow.
- Keep searches scoped; large data artifacts near this crate are low-signal unless the task is about them.

## Verification

- Default verification loop: `cd hackthecart/import && cargo test`
- Use smaller targeted crate checks when possible.
- If a task depends on a full external dataset run and you do not execute it, state that gap explicitly.
