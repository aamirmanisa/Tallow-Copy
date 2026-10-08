Summary

- Audited Rust CLI/runtime/browser consumers in `src/` and Rust browser/codegen tests in `tests/` for BLK-008 target-manifest normalization and launcher/injection wiring opportunities.
- Finding: Rust has strong browser launch/runtime primitives, but no first-class target manifest consumer in CLI, runtime FFI, browser launch config, interpreter, or codegen.
- Current Rust launch surfaces are config-centric, not manifest-centric:
  - CLI `tallow browser open` loads `BrowserFullConfig`, applies flags, launches Chrome, optionally injects plugin/stealth JS, and navigates one URL.
  - Interpreter `Browser.launch` and compiled `tallow_browser_launch(i32)` resolve only browser launch config and a headless override.
  - Codegen emits a narrow browser FFI ABI; target objects, HTTP method, request body, GraphQL metadata, browser fallback policy, artifact policy, and compliance metadata have no route into compiled runtime.
- Recommendation: first BLK-008 integration should be Python-only Linux-native normalization/validation plus normalized v2 artifact output. Do not wire Rust runtime/browser execution yet. Add Rust CLI support only as a later thin wrapper/read-only validator after Python normalization semantics are stable.
- Lowest-risk immediate owned files are new/isolated producer-validation files, not `src/main.rs`, `src/interp.rs`, `src/codegen.rs`, or `src/runtime/browser.rs`.

Evidence reviewed

- `docs/mega/phase2-producer-migration-10agent/README.md`
  - Lines 7-11 define Linux/CachyOS Phase 2 scope and BLK-008: v1 string-target manifests -> v2 object-target normalization and launcher/injection wiring.
  - Lines 21-29 require report-only work, dirty-worktree caution, and distinction between source-present / contract-defined / producer-migrated / runtime-verified / production-gated.

- `docs/mega/phase2-contract-reports/agent-07-phase2-integration-plan.md`
  - Lines 97-114 state current Phase 2 is contract-defined only, and next BLK-008 implementation should add Linux-native manifest migration/validation, keep old v1 schema, and emit normalized v2 artifacts under `artifacts/phase2/`.

- `schemas/tallow/target-manifest-v2.schema.json`
  - Lines 8-13 require `schema_version`, `manifest_id`, `targets`, and `policy`.
  - Lines 69-79 define method values: GET/POST/PUT/PATCH/DELETE/HEAD.
  - Lines 80-110 define body kind/value/content_type/redaction.
  - Lines 111-135 define GraphQL operation metadata.
  - Lines 161-195 define `browser_fallback` mode/reasons/max_fallbacks_per_domain.
  - Lines 196-228 define `artifact_policy` body/screenshot/HAR/snippet controls.
  - Lines 230-295 define target compliance fields.
  - Lines 296-352 define the target object: id, url, method, headers, body, graphql, auth_ref, extraction_schema_ref, browser_fallback, artifact_policy, compliance, retry, tags.
  - Lines 392-440 define top-level policy.
  - Lines 441-457 define migration metadata.

- `scripts/validate_tallow_contracts.py`
  - Lines 18-27 include `schemas/tallow/target-manifest-v2.schema.json` and `configs/tallow/targets.v2.example.json` in the required contract spine.
  - Lines 105-136 validate only a targeted subset of the v2 example; this is a contract-spine validator, not a full producer normalizer.

- `src/main.rs`
  - Lines 103-170 show root commands: build/run `--target` is compilation-target terminology, not scraper target-manifest support.
  - Lines 1163-1222 define `BrowserAction`: install/list/remove/path/pool/devices/open/schedule/config. No target-manifest normalize/validate/run command exists.
  - Lines 6131-6235 implement `BrowserAction::Open`: loads browser config, applies CLI headless/Tor/proxy overrides, validates chrome path, launches `BrowserProcess`, creates one page, injects plugin/stealth JS via `page.evaluate_expression`, then navigates one URL. This is a useful launch wiring point but not a target manifest consumer.
  - Lines 6587-6683 implement `tallow browser config` operations over the 15 TOML browser config files. This can expose launch config but not target manifest normalization.

- `src/browser/config/mod.rs`
  - Lines 68-90 define `BrowserFullConfig` as 15 browser config TOML domains. There is no target manifest field.
  - Lines 125-146 document conversion from on-disk browser TOML to `BrowserConfig` for `BrowserProcess::launch`.
  - Lines 146-200 implement `to_launch_config`, merging browser, emulation, stealth, and pool proxy settings.
  - Lines 203-243 implement `resolve_launch_config`, used to avoid interpreter/compiled runtime drift. Precedence is browser config + headless override + `TALLOW_HEADLESS` + `TALLOW_TOR`/`TALLOW_PROXY`; no manifest input.

- `src/browser/config/browser_conf.rs`
  - Lines 22-49 define `BrowserToml`: chrome_path, headless, port, timeout, stealth, proxy, use_pipe, performance, extra_args, user_data_dir.
  - Lines 68-100 convert only those launch fields to `BrowserConfig`.

- `src/browser/config/loader.rs`
  - Lines 78-95 resolve config dir using `TALLOW_BROWSER_CONFIG_DIR` or `~/.tallow/browser/config`.
  - Lines 117-134 list the 15 browser config files. No target manifest config file is included.

- `src/browser/process.rs`
  - Lines 15-59 define `BrowserConfig`; it is launch-only and does not represent request targets or artifact/compliance policy.
  - Lines 177-266 implement `BrowserProcess::launch`: stale cleanup, port allocation, use_pipe rejection, extra-arg normalization, command construction, debug port, headless flag, performance flags, stealth flags, proxy, isolated user-data-dir, spawn, and ws URL parsing.
  - Lines 544-603 normalize/reject reserved launch args. This is a good test pattern for future manifest launch-policy validation but is not manifest-aware.
  - Lines 700-795 implement browser binary discovery for the active platform and other OSes.

- `src/runtime/browser.rs`
  - Lines 39-47 implement compiled-runtime FFI `tallow_browser_launch(headless: i32)`: resolves browser launch config from `BrowserFullConfig::resolve_launch_config(Some(headless != 0))`, launches `BrowserProcess`, and connects CDP.
  - Lines 88-96 create a page without target metadata.
  - Lines 110-128 implement `tallow_page_goto(page, url)` with URL only and fixed `WaitUntil::DomContentLoaded`; no method/body/headers/fallback/artifact policy is accepted.
  - Lines 984-986 apply a hardcoded stealth profile through the Page API, again independent of target manifest policy.

- `src/codegen.rs`
  - Lines 1086-1113 declare browser/fetch runtime FFI. Browser launch ABI is `declare ptr @tallow_browser_launch(i32)`.
  - Lines 4389-4415 lower `Browser.launch(headless?)` to `tallow_browser_launch(i32)`. The only launch argument is headless bool/int.
  - Lines 5866-5905 lower `Browser.new_page`, `Browser.close`, `Page.goto`, and `Page.navigate`; page navigation emits `tallow_page_goto(ptr, ptr)` with URL only.

- `src/interp.rs`
  - Lines 9561-9604 implement interpreter `Browser.launch` / `Browser.new`: parses optional headless, resolves `BrowserFullConfig`, launches `BrowserProcess`, and returns a `BrowserObject`. No manifest fields are accepted.
  - Lines 15304 onward dispatch browser object methods. Existing object dispatch is broad but target manifest policy is not a first-class input.

- `src/typeck.rs`
  - Lines 242-244 track browser navigation functions for stealth/legal analysis.
  - Lines 2054-2131 detect browser navigation by AST method names such as goto/navigate/new_page/new_context/launch. Detection is useful for policy enforcement but not connected to target manifest policy/compliance.
  - Lines 3322-3348 test browser goto/navigate/launch as network-touching operations.

- `tests/browser_codegen_integration.rs`
  - Lines 32-135 verify fetch/browser boundary and browser navigation tagging.
  - Lines 139-244 verify codegen emits `tallow_browser_launch`, `tallow_page_goto`, etc. with the current narrow ABI.
  - Lines 405-428 keep live interpreter/codegen parity ignored because Chrome is required.

- `tests/browser_flow_runtime_integration.rs`
  - Uses `BrowserConfig`, `BrowserProcess`, `CdpClient`, and mocked CDP flows.
  - Lines 441-445 show live browser launch is opt-in via `TALLOW_RUN_BROWSER_LIVE_TESTS` and constructs `BrowserConfig::default()` manually, not from a target manifest.

- Existing legacy producer context from focused search:
  - `scripts/inject_manifest_into_tl.ps1` reads `manifest.targets` and notes non-GET/payload counts, but current Rust consumers do not consume those semantics.
  - `scripts/policy_manifest_validate.ps1`, `scripts/prepare_tallow_run_config.ps1`, and `scripts/queue_dispatcher.ps1` are PowerShell/legacy producer paths, not active Linux-native Rust runtime consumers.

Commands run and exact outputs

1. Command:

```bash
git status --short && pwd
```

Exact output status:
- The worktree status output was very large and Hermes truncated it. The captured output showed a heavily dirty tree with many modified/deleted/untracked files and ended with `/mnt/Personal/Nixe`. No repository files were edited by this command.
- Because the exact full output was unavailable after truncation, I used scoped status verification after writing the report instead of relying on the broad status listing.

2. Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
paths = [
    'src/main.rs',
    'src/runtime/browser.rs',
    'src/browser/config/mod.rs',
    'src/browser/config/browser_conf.rs',
    'src/browser/config/loader.rs',
    'src/browser/process.rs',
    'src/codegen.rs',
    'src/interp.rs',
    'src/typeck.rs',
    'tests/browser_codegen_integration.rs',
    'tests/browser_flow_runtime_integration.rs',
    'schemas/tallow/target-manifest-v2.schema.json',
    'scripts/validate_tallow_contracts.py',
]
for rel in paths:
    p = root / rel
    print(f'{rel}: exists={p.exists()} size={p.stat().st_size if p.exists() else "NA"}')
PY
```

Exact output:

```text
src/main.rs: exists=True size=584852
src/runtime/browser.rs: exists=True size=68583
src/browser/config/mod.rs: exists=True size=24783
src/browser/config/browser_conf.rs: exists=True size=3414
src/browser/config/loader.rs: exists=True size=5645
src/browser/process.rs: exists=True size=44182
src/codegen.rs: exists=True size=1016473
src/interp.rs: exists=True size=2069805
src/typeck.rs: exists=True size=153583
tests/browser_codegen_integration.rs: exists=True size=12967
tests/browser_flow_runtime_integration.rs: exists=True size=16360
schemas/tallow/target-manifest-v2.schema.json: exists=True size=10229
scripts/validate_tallow_contracts.py: exists=True size=11679
```

Exit code: 0

3. Command:

```bash
python3 scripts/validate_tallow_contracts.py --report-path /tmp/nixe-agent03-contract-validation.json && python3 - <<'PY'
import json
from pathlib import Path
p = Path('/tmp/nixe-agent03-contract-validation.json')
data = json.loads(p.read_text())
print(f"report={p}")
print(f"passed={data.get('passed')} violations={len(data.get('violations', []))}")
PY
```

Exact output:

```text
contract validation passed
report=/tmp/nixe-agent03-contract-validation.json
passed=True violations=0
```

Exit code: 0

4. Command:

```bash
git status --short -- docs/mega/phase2-producer-migration-10agent/agent-03-rust-runtime-consumer-audit.md
```

Exact output:

```text
?? docs/mega/phase2-producer-migration-10agent/agent-03-rust-runtime-consumer-audit.md
```

Exit code: 0

Recommended serial edits

1. Start with Python-only Linux-native target manifest normalization/validation.
   - Add a new isolated script, for example `scripts/normalize_target_manifest.py` or `scripts/target_manifest_normalize.py`.
   - Inputs: v1 legacy manifest with string targets and current object targets; v2 manifest with object targets.
   - Output: deterministic normalized `tallow.target_manifest.v2` artifact under `artifacts/phase2/`, matching the Phase 2 integration plan.
   - Required behavior:
     - Convert string targets to objects with deterministic `id`, `url`, `method: GET`, merged/default headers, default retry/browser_fallback/artifact_policy where allowed, and explicit `migration` metadata.
     - Preserve object-target method/body/graphql/auth_ref/extraction_schema_ref/browser_fallback/artifact_policy/compliance fields when present.
     - Fail closed for invalid URL, duplicate id, non-HTTP(S), forbidden inline secrets, malformed body/graphql, and missing required compliance/policy fields in v2 strict mode.
     - Emit a machine-readable normalization report with warnings for legacy fields that cannot be executed yet.

2. Extend `scripts/validate_tallow_contracts.py` only after the normalizer exists.
   - Keep the current contract-spine validation intact.
   - Add a targeted normalized-manifest validation function that can validate the emitted artifact from the new normalizer.
   - Do not try to turn this script into a full JSON Schema engine unless the team explicitly chooses that path.

3. Wire legacy launcher/injection only to normalized artifacts, not directly to raw manifests.
   - Current PowerShell paths can remain compatibility producers, but serial integration should make them consume a normalized v2 artifact or a generated compatibility URL list derived from it.
   - For the first Linux gate, keep non-GET/body/GraphQL execution as explicit unsupported/warn-or-fail behavior rather than silently degrading to URL-only injection.

4. Defer Rust runtime/browser wiring until after normalized v2 artifacts are proven.
   - Do not change `tallow_browser_launch(i32)` or `tallow_page_goto(ptr, ptr)` first. The current ABI has no safe place for method/body/headers/artifact/compliance policy.
   - Do not push target manifest policy into `BrowserFullConfig`; it is launch configuration, not run-plan or target policy.
   - Later, add a target-aware planner/executor layer outside browser process launch, then decide whether it calls existing fetch/browser primitives or introduces a new runtime ABI.

5. Add Rust CLI support only as a second, thin exposure layer if needed.
   - If the team wants `tallow manifest normalize|validate`, keep Rust as a wrapper around the already-proven normalization semantics or implement a small read-only manifest module with golden parity tests against the Python normalizer.
   - Avoid placing heavy normalization logic directly in `src/main.rs`; if Rust support is chosen, use a new small module and a minimal dispatch hook.
   - Watch naming: root `Build`/`Run` already use `--target` for compilation targets, so scraper target-manifest commands should use `manifest`, `targets`, or `scraper manifest` wording to avoid ambiguity.

6. Lowest-risk owned files for first serial implementation.
   - Best first files:
     - `scripts/normalize_target_manifest.py` (new)
     - `scripts/validate_tallow_contracts.py` (small targeted extension only after new normalizer)
     - `configs/tallow/targets.v2.example.json` or new focused fixture/example files, if needed
     - New Python/golden fixtures under a clearly scoped Phase 2 location
   - Lower-risk Rust files only for later CLI exposure:
     - New `src/target_manifest.rs` or `src/cli/target_manifest.rs` style module, if integrated cleanly
     - Minimal `src/main.rs` command dispatch hook
     - New focused tests such as `tests/target_manifest_cli.rs`
   - Avoid as first edits:
     - `src/runtime/browser.rs` FFI ABI
     - `src/codegen.rs` browser lowering
     - `src/interp.rs` browser dispatch
     - `src/browser/process.rs` launch behavior
     - broad edits in `src/main.rs`

Validation/gate commands

Recommended after Python normalizer is implemented:

```bash
python3 -m py_compile scripts/normalize_target_manifest.py scripts/validate_tallow_contracts.py
python3 scripts/normalize_target_manifest.py --input configs/tallow/targets.example.json --output artifacts/phase2/targets.normalized.v2.json --report artifacts/phase2/target_manifest_normalization_report.json
python3 -m json.tool artifacts/phase2/targets.normalized.v2.json >/dev/null
python3 -m json.tool artifacts/phase2/target_manifest_normalization_report.json >/dev/null
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json --target-manifest artifacts/phase2/targets.normalized.v2.json
```

Recommended if Rust CLI support is later added:

```bash
cargo test --test target_manifest_cli -- --nocapture
cargo test --test browser_codegen_integration -- --nocapture
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture
cargo test test_normalize_user_args_rejects_remote_debugging_port --lib -- --nocapture
```

Recommended before any runtime/browser wiring is claimed:

```bash
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture
TALLOW_RUN_BROWSER_LIVE_TESTS=1 cargo test --test browser_flow_runtime_integration live_browser_launch_new_page_goto_title_data_url -- --nocapture
```

Blockers / risks

- Dirty worktree is very large. Any serial implementation must avoid reset/stash/revert and should use narrow diffs.
- Rust consumers are not target-manifest-aware today. Adding execution semantics in Rust before normalization is stable risks ABI churn across interpreter, codegen, runtime FFI, tests, and browser process launch.
- `src/main.rs`, `src/interp.rs`, and `src/codegen.rs` are very large and high-conflict. They are poor first-edit targets for BLK-008.
- Existing browser FFI only supports launch(headless) and goto(url). Method/body/headers/GraphQL/browser_fallback/artifact_policy/compliance cannot be represented without a new planning layer or ABI expansion.
- `BrowserFullConfig` is intentionally browser launch configuration. Mixing target policy into it would blur launch config, run-plan, compliance, and artifact contracts.
- `tallow browser open` currently injects plugin/stealth JS after page creation using `evaluate_expression`; target-manifest-level injection requirements may need pre-navigation/document-start semantics and should not be inferred from this path without tests.
- Legacy PowerShell scripts are useful evidence but are not the active Linux-native gate. They can silently degrade object targets to URL-only flows, so the first normalizer must make unsupported semantics explicit.
- The word `target` already means compilation target in root `build/run --target`; new CLI naming must avoid operator confusion.
- Live browser tests remain opt-in and should not be required for the first normalization-only gate.

Confidence

High.

The audit directly inspected the Rust CLI, browser config, process launcher, compiled runtime FFI, interpreter browser launch, codegen browser lowering, typechecker browser-nav detection, and browser/codegen tests. The evidence consistently shows source-present browser launch/runtime capabilities but no producer-migrated BLK-008 target-manifest consumer in Rust. The safest first integration is therefore Linux-native Python normalization/validation with artifact output, followed by optional thin Rust CLI exposure and only later runtime/browser execution wiring.
