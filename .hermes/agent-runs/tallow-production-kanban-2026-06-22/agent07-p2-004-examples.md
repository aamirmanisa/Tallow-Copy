# Agent 07 — P2-004 release-quality examples

## Scope

Task: inspect existing examples/request-plan artifacts/mock-server patterns and produce release-quality local examples for:

- `examples/public_source_get_batch.tl`
- `examples/request_plan_get_only/`
- `examples/request_plan_post_graphql/`
- `examples/extraction_schema_html/`
- `examples/browser_fallback_manual_gate/`

Hard boundaries observed: no public network, no secrets, no destructive actions, no deploys. The main worktree at `/mnt/Personal/Nixe` was dirty, so implementation work was done in isolated worktree `/home/aamir/nixe-agent07-p2-004`; the proposed repo changes are delivered as a patch.

## Inspection findings

Existing relevant patterns/artifacts inspected:

- `docs/plans/2026-06-22-tallow-production-kanban-workflow.md` P2-004 acceptance requires local/no-secret examples with README, exact command, expected output, fixture/mock server when network is involved, and explicit non-claims.
- `scripts/run_tallow_request_plan.py` supports local/mock execution, `--mock-base-url`, GET/POST JSON, GraphQL query metadata, extraction rows, and fail-closed browser fallback reporting.
- `tests/test_phase2_request_plan_runner.py` contains the loopback `ThreadingHTTPServer` pattern used as the basis for the examples fixture server.
- `schemas/tallow/examples/product-listing.extraction.schema.json` is the existing product-listing extraction schema and supports CSS selectors used by the HTML fixture.
- `artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json` proves current local GET/POST/GraphQL request-plan shape.
- `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl` proves current safe `http.batch` TL shape; `tallow check` now prefers canonical `import tallow.http` to avoid warnings.
- Existing `examples/*.tl` are mixed historical/language demos and do not provide the requested release-quality local fixture workflow.

## Proposed patch

Patch path:

```text
/mnt/Personal/Nixe/.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent07-p2-004-examples.patch
```

Patch status:

```text
git -C /mnt/Personal/Nixe apply --check .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent07-p2-004-examples.patch
# exit 0
```

Patch contents:

- `examples/fixtures/mock_server.py` — loopback-only deterministic fixture server.
- `examples/public_source_get_batch.tl` — canonical `http.batch` local fixture TL example.
- `examples/public_source_get_batch.README.md` — command, expected output, fixture, non-claims.
- `examples/request_plan_get_only/README.md`
- `examples/request_plan_get_only/target-manifest.v2.json`
- `examples/request_plan_get_only/request-plan.v1.json`
- `examples/request_plan_post_graphql/README.md`
- `examples/request_plan_post_graphql/request-plan.v1.json`
- `examples/extraction_schema_html/README.md`
- `examples/extraction_schema_html/request-plan.v1.json`
- `examples/browser_fallback_manual_gate/README.md`
- `examples/browser_fallback_manual_gate/request-plan.v1.json`
- `tests/test_examples.py` — local-only unittest coverage for the examples.

## Commands and expected outputs included in patch

### `public_source_get_batch.tl`

```bash
python3 examples/fixtures/mock_server.py --port 18080
./target/debug/tallow run examples/public_source_get_batch.tl
```

Expected output:

```text
public_source_get_batch planned=2
public_source_get_batch responses=2
```

Verification check:

```bash
./target/debug/tallow check examples/public_source_get_batch.tl
```

Expected output:

```text
check passed: 2 items, 0 warning(s)
```

### `request_plan_get_only`

```bash
rm -rf /tmp/tallow-examples/get-only
python3 -B scripts/run_tallow_request_plan.py \
  --plan examples/request_plan_get_only/request-plan.v1.json \
  --report-path /tmp/tallow-examples/get-only/execution_report.json \
  --output-dir /tmp/tallow-examples/get-only \
  --mock-base-url http://127.0.0.1:18080 \
  --timeout-seconds 5
```

Expected summary:

```text
{'planned': 2, 'executed': 2, 'succeeded': 2, 'failed': 0, 'blocked': 0, 'unsupported': 0}
```

### `request_plan_post_graphql`

```bash
rm -rf /tmp/tallow-examples/post-graphql
python3 -B scripts/run_tallow_request_plan.py \
  --plan examples/request_plan_post_graphql/request-plan.v1.json \
  --report-path /tmp/tallow-examples/post-graphql/execution_report.json \
  --output-dir /tmp/tallow-examples/post-graphql \
  --mock-base-url http://127.0.0.1:18080 \
  --timeout-seconds 5
```

Expected summary:

```text
{'planned': 1, 'executed': 1, 'succeeded': 1, 'failed': 0, 'blocked': 0, 'unsupported': 0}
POST Products
```

### `extraction_schema_html`

```bash
rm -rf /tmp/tallow-examples/extraction
python3 -B scripts/run_tallow_request_plan.py \
  --plan examples/extraction_schema_html/request-plan.v1.json \
  --report-path /tmp/tallow-examples/extraction/execution_report.json \
  --output-dir /tmp/tallow-examples/extraction \
  --mock-base-url http://127.0.0.1:18080 \
  --timeout-seconds 5
```

Expected summary:

```text
{'planned': 1, 'executed': 1, 'succeeded': 1, 'failed': 0, 'blocked': 0, 'unsupported': 0, 'extraction_rows': 2, 'extraction_quarantined': 0}
```

Rows are written to:

```text
/tmp/tallow-examples/extraction/extraction/rows.jsonl
```

### `browser_fallback_manual_gate`

```bash
rm -rf /tmp/tallow-examples/browser-gate
set +e
python3 -B scripts/run_tallow_request_plan.py \
  --plan examples/browser_fallback_manual_gate/request-plan.v1.json \
  --report-path /tmp/tallow-examples/browser-gate/execution_report.json \
  --output-dir /tmp/tallow-examples/browser-gate \
  --mock-base-url http://127.0.0.1:18080 \
  --timeout-seconds 5
echo "exit_code=$?"
set -e
```

Expected output:

```text
request plan refused: unsupported runtime fields
- fixture_manual_browser_gate: browser_fallback.mode: reasoned browser fallback is recognized but fail-closed until WebSocket CDP execution, artifact capture, budget, and challenge-classification proofs are implemented
exit_code=2
{'planned': 1, 'executed': 0, 'succeeded': 0, 'failed': 0, 'blocked': 1, 'unsupported': 1}
live_browser_fallback_not_enabled
```

## Verification run in isolated worktree

Working directory: `/home/aamir/nixe-agent07-p2-004`

Because the required request-plan runner/schema files are currently dirty/untracked in the main repo, I copied the current local runner/schema dependencies into the isolated worktree for verification only. They are not included in the patch.

Commands run:

```bash
TALLOW_BIN=/mnt/Personal/Nixe/target/debug/tallow python3 -B -m unittest tests.test_examples -v
/mnt/Personal/Nixe/target/debug/tallow check examples/public_source_get_batch.tl
git diff --check -- examples/public_source_get_batch.tl examples/public_source_get_batch.README.md examples/fixtures/mock_server.py examples/request_plan_get_only examples/request_plan_post_graphql examples/extraction_schema_html examples/browser_fallback_manual_gate tests/test_examples.py
git -C /mnt/Personal/Nixe apply --check /mnt/Personal/Nixe/.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent07-p2-004-examples.patch
```

Observed output:

```text
test_browser_fallback_manual_gate_fails_closed_before_fetch ... ok
test_each_example_readme_contains_command_expected_output_and_non_claims ... ok
test_extraction_schema_html_writes_rows ... ok
test_public_source_get_batch_typechecks_without_warnings ... ok
test_request_plan_get_only_runs_against_loopback_fixture ... ok
test_request_plan_post_graphql_preserves_post_body_semantics ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.582s

OK
check passed: 2 items, 0 warning(s)
```

`git diff --check` and `git apply --check` both exited 0.

## Non-claims preserved

Every README and report/test path explicitly avoids claiming:

- public internet/live scraping;
- secrets, cookies, auth headers, or real vault resolution;
- browser execution, stealth, CAPTCHA solving, challenge bypass, screenshots/HAR/DOM capture;
- production compliance gate readiness;
- benchmark/performance superiority.

## Issues / blockers

- I did not directly apply the patch to `/mnt/Personal/Nixe` because the main worktree is heavily dirty and P2-004's prerequisite runner/schema files are themselves untracked/dirty there.
- The patch is apply-check clean against `/mnt/Personal/Nixe` and can be applied once the coordinating agent decides to merge new example files into the dirty worktree.
