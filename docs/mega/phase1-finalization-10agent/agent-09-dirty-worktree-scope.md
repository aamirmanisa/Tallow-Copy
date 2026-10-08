# Agent 09 - Dirty Worktree Scope and Unrelated Churn Risk Review

- Repository: `/mnt/Personal/Nixe`
- Branch observed: `master`
- Review time: `2026-06-12T08:40:05-05:00`
- Mode: report-only; no reset/stash; no staging; no files modified except this report.

## Scoped Phase 1 status

Command run:

```bash
git -C /mnt/Personal/Nixe status --short -- src/main.rs scripts/phase1_smoke_ladder.py docs/operations/tallow-doctor.md docs/operations/phase1-smoke-ladder.md docs/mega/phase1-linux-doctor-smoke-report.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-system-map.md .hermes/project-memory.md docs/mega/phase1-finalization-10agent/
```

Exact output:

```text
 M src/main.rs
?? .hermes/project-memory.md
?? docs/mega/phase1-finalization-10agent/
?? docs/mega/phase1-linux-doctor-smoke-report.md
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/mega/tallow-1000x-system-map.md
?? docs/operations/phase1-smoke-ladder.md
?? docs/operations/tallow-doctor.md
?? scripts/phase1_smoke_ladder.py
```

Notes:

- `src/main.rs` is the only tracked modified file in the requested Phase 1 scope.
- The other explicitly scoped Phase 1 files are untracked additions.
- The finalization directory is untracked as a directory in normal short status output.

Expanded finalization-directory status, for context:

```text
?? docs/mega/phase1-finalization-10agent/README.md
?? docs/mega/phase1-finalization-10agent/agent-01-full-smoke-rerun.md
?? docs/mega/phase1-finalization-10agent/agent-03-smoke-ladder-safety.md
?? docs/mega/phase1-finalization-10agent/agent-06-browser-discovery-live-safety.md
?? docs/mega/phase1-finalization-10agent/agent-09-dirty-worktree-scope.md
```

## Broader dirty worktree summary

Concise full-worktree status summary was gathered with `git status --short --untracked-files=all` and parsed without dumping the full output.

```text
total_status_entries=107672
by_status:
   D: 302
   M: 458
  ??: 106912
top_15_areas:
  tallow-search: 99464
  smbdealhunter-scraper: 2725
  openclaw-tallow: 1943
  hackthecart: 1277
  AamiFinancial: 625
  personal_database: 296
  .playwright-mcp: 243
  src: 213
  scripts: 136
  crates: 115
  apps: 106
  docs/codex: 44
  kroger_data: 42
  docs/mega: 39
  docs/reference-assets: 39
phase1_scope_entries=15
outside_phase1_scope_entries=107657
outside_top_10_areas:
  tallow-search: 99464
  smbdealhunter-scraper: 2725
  openclaw-tallow: 1943
  hackthecart: 1277
  AamiFinancial: 625
  personal_database: 296
  .playwright-mcp: 243
  src: 212
  scripts: 135
  crates: 115
```

## Scope assessment

Phase 1 work appears scoped when viewed through the requested pathspecs: the expected Phase 1 files are dirty, and the finalization reports are under the expected `docs/mega/phase1-finalization-10agent/` directory.

However, the repository as a whole is extremely dirty: `107657` status entries are outside the requested Phase 1 scope. This includes large untracked trees and additional dirty source/script/crate areas. The primary risk is not that the scoped Phase 1 pathspec is wrong; the primary risk is accidental inclusion of unrelated churn during staging, committing, review tooling, or IDE-assisted commits.

## Risks before commit/review

- **Very high accidental-staging risk:** `git add -A`, `git add .`, GUI/IDE "stage all", or broad commit commands would pull in massive unrelated churn.
- **Review noise risk:** any full-worktree diff/status view will be dominated by unrelated untracked directories such as `tallow-search`, `smbdealhunter-scraper`, `openclaw-tallow`, `hackthecart`, and others.
- **Adjacent source risk:** there are many dirty entries outside Phase 1 under `src`, `scripts`, `crates`, and `apps`; these should not be assumed related to Phase 1 without explicit review.
- **Concurrent finalization churn:** additional agent reports in `docs/mega/phase1-finalization-10agent/` are untracked and may continue to appear during the 10-agent finalization pass. This is expected but should be handled deliberately.

## Recommendations

- Stage/review only explicit Phase 1 pathspecs; do not use broad staging commands.
- Before commit, verify with:
  - `git status --short -- <explicit Phase 1 files/dirs>`
  - `git diff --name-only --cached` after staging
  - `git diff --cached --stat` for a concise staged review
- If producing a Phase 1-only commit, use an explicit staging list matching the Phase 1 scope plus desired finalization reports.
- Keep unrelated dirty-worktree cleanup separate from Phase 1 finalization; consider a later dedicated cleanup/gitignore pass for generated or scratch trees.
- Review `src/main.rs` as the only tracked modification in the scoped Phase 1 set; review all other scoped files as new additions.
