# Agent 06 — Browser discovery and live-safety boundary review

## Scope

Report-only review for Phase 1 browser discovery/path proof and live browser safety boundary. I did **not** launch a live browser test beyond `tallow browser path` and the allowed browser `--version` check.

## Commands run

- `pwd && git status --short`
  - Exit: 0
  - Output began with:

```text
/mnt/Personal/Nixe
 M .claude/commands/baseline-ui.md
 M .claude/commands/fixing-accessibility.md
 M .claude/commands/fixing-motion-performance.md
 M .claude/settings.json
 M .claude/settings.local.json
 M .github/workflows/hackthecart-ci.yml
 M .github/workflows/release.yml
 M .gitignore
 ...
```

  - Finding: worktree is already very dirty; I did not change anything except this assigned report file.

- `./target/debug/tallow browser path`
  - Exit: 0
  - Output:

```text
/usr/bin/chromium
```

- `/usr/bin/chromium --version`
  - Exit: 0
  - Output:

```text
Chromium 149.0.7827.53 Arch Linux
```

- Browser/live-test related inherited env check:

```bash
python - <<'PY'
import os
keys = [k for k in sorted(os.environ) if any(token in k.upper() for token in ['TALLOW', 'BROWSER', 'CHROME', 'CHROMIUM', 'PLAYWRIGHT', 'PUPPETEER'])]
if not keys:
    print('(no matching browser/tallow env vars)')
else:
    for k in keys:
        v = os.environ[k]
        print(f'{k}={v}')
PY
```

  - Exit: 0
  - Output:

```text
AGENT_BROWSER_EXECUTABLE_PATH=/usr/bin/chromium
BROWSER_INACTIVITY_TIMEOUT=120
```

  - Finding: no inherited `TALLOW_RUN_BROWSER_LIVE_TESTS` was present in this shell. The inherited browser executable path points at `/usr/bin/chromium`, consistent with the resolver result.

## Artifact evidence reviewed

### `artifacts/doctor/tallow_doctor_report.json`

Relevant entries:

- `tallow:browser-path`
  - `status`: `pass`
  - `command`: `/mnt/Personal/Nixe/target/debug/tallow browser path`
  - `exit_code`: 0
  - `message`: `Tallow browser path resolved`
  - `output`: `/usr/bin/chromium`
- `browser:resolver`
  - `status`: `pass`
  - `message`: `found: /usr/bin/chromium`
- `browser:version`
  - `status`: `pass`
  - `command`: `/usr/bin/chromium --version`
  - `exit_code`: 0
  - `output`: `Chromium 149.0.7827.53 Arch Linux`
- Report summary:
  - `passed`: true
  - `summary`: `pass=12 warn=0 fail=0`

### `artifacts/phase1/phase1_smoke_ladder_report.json`

Relevant entries:

- Report summary:
  - `passed`: true
  - `summary`: `pass=17 warn=0 fail=0`
  - `active_blockers`: `[]`
- `fresh_shell_metadata.path`: `/usr/local/sbin:/usr/local/bin:/usr/bin:/bin`
- `cargo-test-browser-flow-runtime`
  - `status`: `pass`
  - `required`: true
  - `command`: `cargo test --locked --test browser_flow_runtime_integration -- --nocapture --test-threads=1`
  - `exit_code`: 0
- `tallow-doctor`
  - `status`: `pass`
  - output includes `[PASS] tallow:browser-path`, `[PASS] browser:resolver`, and `[PASS] browser:version`
- `tallow-browser-path`
  - `status`: `pass`
  - `command`: `/mnt/Personal/Nixe/target/debug/tallow browser path`
  - `exit_code`: 0
  - `output`: `/usr/bin/chromium`

## Source gating reviewed

### `tests/browser_flow_runtime_integration.rs`

The live browser launch test is gated by `TALLOW_RUN_BROWSER_LIVE_TESTS`:

```rust
fn live_browser_tests_enabled() -> bool {
    match std::env::var("TALLOW_RUN_BROWSER_LIVE_TESTS") {
        Ok(value) => {
            let normalized = value.trim().to_ascii_lowercase();
            normalized == "1" || normalized == "true" || normalized == "yes"
        }
        Err(_) => false,
    }
}

#[tokio::test]
async fn live_browser_launch_new_page_goto_title_data_url() {
    if !live_browser_tests_enabled() {
        eprintln!("skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable");
        return;
    }

    let mut config = BrowserConfig::default();
    config.headless = true;
    config.timeout = Duration::from_secs(30);

    let mut process = BrowserProcess::launch(&config).expect("launch browser process");
    ...
}
```

Finding: live launch is opt-in only. Accepted enabling values are exactly normalized `1`, `true`, or `yes`. Missing env, empty env, or `0` skip the launch path.

### `scripts/phase1_smoke_ladder.py`

The Phase 1 smoke ladder explicitly prevents inherited live-test opt-in from affecting targeted browser tests:

```python
if not args.skip_targeted_tests:
    test_env = os.environ.copy()
    # Keep the default Phase 1 ladder non-live even if the caller's shell
    # exported the opt-in live browser flag. Browser launch proof is a
    # separate, explicit gate; this ladder verifies resolver/path behavior.
    test_env["TALLOW_RUN_BROWSER_LIVE_TESTS"] = "0"
    ladder.run(
        "cargo-test-browser-codegen-fetch",
        ...,
        env=test_env,
    )
    ladder.run(
        "cargo-test-browser-flow-runtime",
        ...,
        env=test_env,
    )
```

The ladder's browser proof rung is resolver/path only:

```python
ladder.run("tallow-browser-path", [binary, "browser", "path"], required=True, blocker_ids=["BLK-005"], timeout=120)
```

Finding: default smoke does not require or enable live browser launch. Even if the caller has `TALLOW_RUN_BROWSER_LIVE_TESTS=1` exported, the targeted browser-flow runtime test is run with `TALLOW_RUN_BROWSER_LIVE_TESTS=0` inside the smoke ladder.

## Findings

- Browser discovery/path proof passes.
  - Live command result: `./target/debug/tallow browser path` returned `/usr/bin/chromium` with exit 0.
  - Doctor artifact independently records `/usr/bin/chromium` and successful `/usr/bin/chromium --version`.
- Browser version check passes.
  - `/usr/bin/chromium --version` returned `Chromium 149.0.7827.53 Arch Linux` with exit 0.
- Phase 1 smoke remains non-live by default.
  - The smoke ladder runs browser resolver/path proof and targeted mock/integration tests, but explicitly sets `TALLOW_RUN_BROWSER_LIVE_TESTS=0` for targeted browser runtime tests.
- Live browser launch remains a later explicit gate, not a Phase 1 requirement.
  - `BrowserProcess::launch` in `live_browser_launch_new_page_goto_title_data_url` is reachable only after `live_browser_tests_enabled()` returns true.
  - `live_browser_tests_enabled()` only returns true for `TALLOW_RUN_BROWSER_LIVE_TESTS` values `1`, `true`, or `yes`.
- No accidental inherited env enabled live tests in my shell.
  - Present relevant env vars were `AGENT_BROWSER_EXECUTABLE_PATH=/usr/bin/chromium` and `BROWSER_INACTIVITY_TIMEOUT=120`.
  - `TALLOW_RUN_BROWSER_LIVE_TESTS` was not present.

## Gaps / caveats

- I did not execute the live browser test, per task boundary.
- I did not rerun the full Phase 1 smoke ladder because that would refresh artifacts in a dirty report-only worktree; I reviewed the existing artifacts and source gating instead.
- The existing phase1 smoke artifact records the test command but its embedded cargo output is truncated in JSON, so the artifact summary/pass state and source gating are the primary evidence for non-live safety.

## Confidence

High. Browser path resolution was verified live, browser version was verified live, doctor and Phase 1 artifacts agree, current inherited env does not opt into live tests, and the smoke ladder source explicitly overrides `TALLOW_RUN_BROWSER_LIVE_TESTS` to `0` for targeted browser runtime tests.
