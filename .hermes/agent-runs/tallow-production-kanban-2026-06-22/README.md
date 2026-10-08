# Tallow production kanban 10-agent run

Launched from Hermes on 2026-06-22.

Rules for workers:
- Repo root: /mnt/Personal/Nixe.
- Do not use real secrets, paid APIs, live scraping, destructive retention, or deploys.
- Keep behavior fail-closed by default.
- Because the main worktree is dirty, each worker must either:
  1. write only to its unique report file under this directory, or
  2. if implementing code, first create an isolated worktree/branch and report its path/branch/patch.
- Do not overwrite another worker's files.
- Include verification commands and outputs.
