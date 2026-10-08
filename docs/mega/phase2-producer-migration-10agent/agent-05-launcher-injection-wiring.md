Summary

The first safe Linux-native producer migration slice should stop at the producer/adapter boundary: emit canonical target_manifest.v2 JSON, and optionally emit a generated legacy .tl target-list script only when the manifest can be losslessly downgraded to the current http.batch(urls, concurrency, headers) model. Do not change launcher execution semantics yet.

Reason: the current launcher/injection chain is PowerShell/Windows-shaped and legacy-http-batch-shaped. It runs a .tl script through tallow run; it does not consume v2 target objects, per-target body, method semantics, browser fallback decisions, or per-target/per-domain routing. Browser runtime plumbing exists and has tests, but it is not yet wired to manifest-driven producer execution. On this Linux/CachyOS host, pwsh is not installed, while Chromium is present at /usr/bin/chromium.

Recommended boundary for Phase 2 slice 1:
- Add a Linux-native normalizer/adapter that reads legacy targets and emits tallow.target_manifest.v2 JSON.
- Add an optional legacy-TL emitter guarded by downgrade checks:
  - allowed: method GET only, no body/payload, global headers only, wave_concurrency mappable to l1/l2/l3.
  - blocked/deferred: POST/PUT/PATCH/DELETE, body/payload, GraphQL body execution, per-target/per-domain headers, browser_fallback execution, artifact policy execution, strict robots/rate policy execution.
- Keep scripts/launch_tallow_parallel.ps1 and existing template semantics unchanged until a Linux-native launcher plus Rust/browser manifest executor are ready.

Evidence reviewed

Files inspected:
- scripts/inject_manifest_into_tl.ps1
  - Accepts ManifestPath or ConfigPath.
  - Replaces target_urls, headers, and l1/l2/l3 concurrency in a template.
  - Only builds a flat URL list and global headers map.
  - Detects non-GET/payload but warns that current template cannot execute per-target method/payload.
  - Detects per-domain header overrides but cannot represent them in the generated global headers map.
- scripts/prepare_tallow_run_config.ps1
  - Emits schema_version = tallow.launch.config.v1.
  - Normalizes targets into url/method and preserves only a field named payload, not v2 body.
  - Produces run.script_path for the legacy launcher.
- scripts/launch_tallow_parallel.ps1
  - Default BinaryPath is .tallow-bin\\tallow.exe.
  - Launches N workers with ArgumentList = @('run', $resolvedScriptPath).
  - Uses PowerShell Start-Process and writes launch_report.json even in DryRun.
  - Consumes config for workers/connections/script path, not for manifest target semantics.
- scripts/queue_dispatcher.ps1
  - Relevant because it wires shards to inject and launch.
  - Emits tallow.launch.config.v1 shard configs.
  - Hard-codes powershell in generated commands.
  - Normalizes object targets using url/method/payload, not target_manifest.v2 body.
- scripts/tallow_max_scraper_graphql_json_parallel_v2.tl
  - Current generated-target template uses http.batch(target_urls, l1_concurrency, headers) and retry waves of URL arrays.
- configs/tallow/targets.example.json and configs/tallow/targets.schema.json
  - Legacy v1-style input: targets are URL strings plus optional headers/retry/per_domain/policy.
- configs/tallow/targets.v2.example.json and schemas/tallow/target-manifest-v2.schema.json
  - Canonical v2 shape: schema_version tallow.target_manifest.v2, object targets with id/url/method/compliance, optional body/graphql, defaults.browser_fallback, artifact policy, policy.
  - v2 example includes a POST GraphQL target with body, which current injector/prepare scripts do not know how to execute.
- Relevant .tl scrape examples:
  - examples/smbdealhunter_scraper.tl uses explicit fetch() loops and writes JSONL.
  - examples/smbdealhunter_public_max_graphjson.tl uses fetch()/parallel_map style and writes business/post/graph JSONL.
  - smbdealhunter-scraper/tl/sources.tl is a declarative source DSL, not directly compatible with the current http.batch target template.
  - tallow-search/scripts/probe_browser_new_page.tl and probe_browser_page_ops.tl use Browser.launch(true), browser.new_page(), page.goto(), page.title(), and artifact/status outputs.
- Browser runtime/tests:
  - src/runtime/browser.rs compiled runtime FFI uses BrowserFullConfig::resolve_launch_config(Some(headless != 0)) for browser launch.
  - src/browser/process.rs has Linux Chrome lookup for google-chrome, google-chrome-stable, chromium, chromium-browser.
  - tests/browser_codegen_integration.rs checks type/codegen boundaries for fetch vs browser.goto and browser FFI declarations/calls without requiring Chrome/network.
  - tests/browser_flow_runtime_integration.rs gates the live browser test on TALLOW_RUN_BROWSER_LIVE_TESTS.

Commands run and exact outputs

1) Initial broad repository state / pwsh probe

Command:

git -C /mnt/Personal/Nixe status --short && printf '\n--- pwsh version ---\n' && pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'

Output note:
The terminal tool returned a very large dirty-worktree listing and truncated the result. I did not use the truncated listing as primary evidence. It did show the expected blocker at the end:

--- pwsh version ---
/usr/bin/bash: line 3: pwsh: command not found

2) Scoped repository state / pwsh probe

Command:

printf '%s\n' '--- scoped git status ---'; git -C /mnt/Personal/Nixe status --short -- scripts/inject_manifest_into_tl.ps1 scripts/launch_tallow_parallel.ps1 scripts/prepare_tallow_run_config.ps1 scripts/tallow_max_scraper_graphql_json_parallel_v2.tl configs/tallow/targets.example.json configs/tallow/targets.v2.example.json configs/tallow/targets.schema.json schemas/tallow/target-manifest-v2.schema.json tests/browser_codegen_integration.rs tests/browser_flow_runtime_integration.rs src/runtime/browser.rs tallow-search/scripts/probe_browser_new_page.tl tallow-search/scripts/probe_browser_page_ops.tl examples/smbdealhunter_scraper.tl examples/smbdealhunter_public_max_graphjson.tl smbdealhunter-scraper/tl/sources.tl; printf '%s\n' '--- pwsh probe ---'; command -v pwsh || true; pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()' 2>&1 || true

Exact output:

--- scoped git status ---
 M src/runtime/browser.rs
 M tests/browser_codegen_integration.rs
?? configs/tallow/targets.example.json
?? configs/tallow/targets.schema.json
?? configs/tallow/targets.v2.example.json
?? examples/smbdealhunter_public_max_graphjson.tl
?? examples/smbdealhunter_scraper.tl
?? schemas/tallow/target-manifest-v2.schema.json
?? scripts/inject_manifest_into_tl.ps1
?? scripts/launch_tallow_parallel.ps1
?? scripts/prepare_tallow_run_config.ps1
?? scripts/tallow_max_scraper_graphql_json_parallel_v2.tl
?? smbdealhunter-scraper/tl/sources.tl
?? tallow-search/scripts/probe_browser_new_page.tl
?? tallow-search/scripts/probe_browser_page_ops.tl
?? tests/browser_flow_runtime_integration.rs
--- pwsh probe ---
/usr/bin/bash: line 5: pwsh: command not found

3) Browser binary and key semantic probes

Command:

printf '%s\n' '--- browser binary probes ---'; for b in google-chrome google-chrome-stable chromium chromium-browser; do if command -v "$b" >/dev/null 2>&1; then printf '%s=%s\n' "$b" "$(command -v "$b")"; else printf '%s=NOT_FOUND\n' "$b"; fi; done; printf '%s\n' '--- key file schema/semantics probe ---'; python3 - <<'PY'
from pathlib import Path
import json, re
root=Path('/mnt/Personal/Nixe')
files={
'inject':'scripts/inject_manifest_into_tl.ps1',
'prepare':'scripts/prepare_tallow_run_config.ps1',
'launch':'scripts/launch_tallow_parallel.ps1',
'queue':'scripts/queue_dispatcher.ps1',
'template':'scripts/tallow_max_scraper_graphql_json_parallel_v2.tl',
'v1example':'configs/tallow/targets.example.json',
'v2example':'configs/tallow/targets.v2.example.json',
'v2schema':'schemas/tallow/target-manifest-v2.schema.json',
'browser_runtime':'src/runtime/browser.rs',
'browser_process':'src/browser/process.rs',
'browser_codegen_tests':'tests/browser_codegen_integration.rs',
'browser_flow_tests':'tests/browser_flow_runtime_integration.rs',
}
for k,p in files.items():
    path=root/p
    print(f'{k}: exists={path.exists()} size={path.stat().st_size if path.exists() else "NA"}')
with open(root/files['v1example']) as f: v1=json.load(f)
with open(root/files['v2example']) as f: v2=json.load(f)
print(f'v1example.targets_type={type(v1["targets"][0]).__name__} count={len(v1["targets"])}')
print(f'v2example.schema_version={v2.get("schema_version")} targets_type={type(v2["targets"][0]).__name__} methods={[t.get("method") for t in v2["targets"]]} browser_fallback_default={v2["defaults"].get("browser_fallback",{}).get("mode")}')
checks=[
('inject','Current template uses http.batch', 'non_get warning'),
('inject','Build-TargetUrlsBlock', 'target url list injection'),
('prepare','schema_version = "tallow.launch.config.v1"', 'launch config v1 output'),
('prepare','payload', 'payload preserved in config target'),
('launch','ArgumentList = @(\'run\', $resolvedScriptPath)', 'launcher invokes tallow run script only'),
('queue','powershell', 'queue hard-codes powershell'),
('template','http.batch(target_urls, l1_concurrency, headers)', 'legacy http.batch template'),
('browser_runtime','resolve_launch_config(Some(headless != 0))', 'compiled runtime uses unified browser config'),
('browser_process','#[cfg(target_os = "linux")]', 'linux browser binary lookup exists'),
('browser_flow_tests','TALLOW_RUN_BROWSER_LIVE_TESTS', 'live browser test gated'),
]
for key, needle, label in checks:
    path=root/files[key]
    lines=path.read_text(errors='replace').splitlines()
    hits=[i+1 for i,l in enumerate(lines) if needle in l]
    print(f'{label}: {key}:{hits[:5]}')
PY

Exact output:

--- browser binary probes ---
google-chrome=NOT_FOUND
google-chrome-stable=NOT_FOUND
chromium=/usr/bin/chromium
chromium-browser=NOT_FOUND
--- key file schema/semantics probe ---
inject: exists=True size=24706
prepare: exists=True size=8313
launch: exists=True size=13622
queue: exists=True size=26628
template: exists=True size=14937
v1example: exists=True size=2121
v2example: exists=True size=3991
v2schema: exists=True size=10229
browser_runtime: exists=True size=68583
browser_process: exists=True size=44182
browser_codegen_tests: exists=True size=12967
browser_flow_tests: exists=True size=16360
v1example.targets_type=str count=5
v2example.schema_version=tallow.target_manifest.v2 targets_type=dict methods=['GET', 'POST'] browser_fallback_default=reasoned
non_get warning: inject:[687]
target url list injection: inject:[330, 635]
launch config v1 output: prepare:[222]
payload preserved in config target: prepare:[168, 169, 170]
launcher invokes tallow run script only: launch:[306]
queue hard-codes powershell: queue:[439, 452]
legacy http.batch template: template:[74]
compiled runtime uses unified browser config: browser_runtime:[43]
linux browser binary lookup exists: browser_process:[766, 869, 909]
live browser test gated: browser_flow_tests:[425, 437]

4) v2 body vs legacy payload field probe

Command:

python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for rel, needles in {
 'schemas/tallow/target-manifest-v2.schema.json':['"body"','"method"','"browserFallback"'],
 'configs/tallow/targets.v2.example.json':['"body"','"method": "POST"','"browser_fallback"'],
 'scripts/prepare_tallow_run_config.ps1':['-Name "payload"','-Name "body"'],
 'scripts/inject_manifest_into_tl.ps1':['-Name "payload"','-Name "body"','Non-GET/payload targets were detected'],
}.items():
    lines=(root/rel).read_text(errors='replace').splitlines()
    print(f'--- {rel} ---')
    for needle in needles:
        hits=[i+1 for i,l in enumerate(lines) if needle in l]
        print(f'{needle}: {hits[:10] if hits else []}')
PY

Exact output:

--- schemas/tallow/target-manifest-v2.schema.json ---
"body": [80, 319]
"method": [69, 302, 313]
"browserFallback": [161]
--- configs/tallow/targets.v2.example.json ---
"body": [65]
"method": "POST": [64]
"browser_fallback": [24]
--- scripts/prepare_tallow_run_config.ps1 ---
-Name "payload": [169]
-Name "body": []
--- scripts/inject_manifest_into_tl.ps1 ---
-Name "payload": [236]
-Name "body": []
Non-GET/payload targets were detected: [687]

Recommended serial edits

1) Add a Linux-native producer normalizer, but do not hook it into the launcher as an execution path yet.

Recommended artifact boundary:
- Input: legacy configs/tallow/targets.schema.json shape and/or existing target_manifest.v2 JSON.
- Output A: canonical tallow.target_manifest.v2 JSON validated against schemas/tallow/target-manifest-v2.schema.json.
- Output B, optional: generated legacy .tl script using scripts/tallow_max_scraper_graphql_json_parallel_v2.tl semantics, only when downgrade-safe.

Implementation shape:
- Prefer a Linux-native script/CLI with no PowerShell dependency for this first slice, e.g. a stdlib Python adapter or a small Rust CLI. Keep it producer-side and deterministic.
- It should treat legacy URL strings as v2 target objects with generated id, method GET, default compliance/policy fields, and no body/graphql.
- It should preserve v2-only fields in JSON even when they are not executable by the legacy launcher.

2) Add strict downgrade checks before emitting legacy .tl.

Allowed for generated .tl:
- every target.method == GET
- no target.body
- no legacy target.payload
- no target.graphql requiring POST body execution
- no per-target headers
- no per-domain header overrides
- global headers only
- optional retry.wave_concurrency/defaults can map to l1/l2/l3 only

Blocked from generated .tl, but preserved in v2 JSON:
- POST/PUT/PATCH/DELETE/HEAD semantics
- body/payload execution
- GraphQL body execution
- per-target/per-domain headers/auth/retry
- browser_fallback execution
- screenshots/HAR/artifact policy behavior
- strict policy execution beyond what Phase 1 already validates

On blocked downgrade, fail closed with a clear message such as:
manifest contains POST/body/browser_fallback fields that are preserved in v2 JSON but cannot be represented in legacy http.batch TL; generated TL not emitted.

3) Leave launcher semantics unchanged in this slice.

Do not edit scripts/launch_tallow_parallel.ps1 to consume v2 JSON directly. It currently launches tallow run <script.tl> and records launch metadata. Changing it now would blur producer migration with runtime execution semantics and risk Phase 1 regressions.

Do not route v2 manifests directly to scripts/inject_manifest_into_tl.ps1 unless the normalizer has already downgraded them safely. Current injector looks for payload, not v2 body, and flattens to target_urls + global headers.

Do not rely on scripts/queue_dispatcher.ps1 for Linux-native execution yet. It hard-codes powershell and generates legacy launch.config.v1 shards.

4) Add focused tests for the normalizer/adapter only.

Minimum cases:
- legacy targets.example.json -> valid target_manifest.v2 JSON, all targets become GET object targets.
- valid target_manifest.v2 JSON -> stable canonical output with no loss.
- v2 GET-only/no-body manifest -> generated .tl contains expected target_urls and headers.
- v2 POST/body manifest -> JSON output succeeds, .tl generation is refused with a deterministic error.
- per-domain headers -> JSON output succeeds, .tl generation is refused or warns/fails according to the chosen fail-closed policy.

5) Later serial slice, not this one: Linux-native launcher.

Only after the adapter gates pass, introduce a Linux-native launcher/wrapper that invokes the local tallow binary directly and records launch reports without PowerShell. Keep it script-path oriented first. Then, after Rust/browser wiring is green, introduce manifest-driven execution of method/body/browser_fallback.

Validation/gate commands

For the first safe slice, recommended gates after implementation:

1) No-PowerShell host sanity:
command -v pwsh || true
command -v chromium || command -v google-chrome || command -v google-chrome-stable || command -v chromium-browser

2) JSON/schema sanity for examples and generated output:
python3 -m json.tool configs/tallow/targets.v2.example.json >/dev/null
python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/dev/null
python3 <normalizer-test-or-one-shot-validation> ...

3) Adapter tests:
python3 -m pytest <normalizer-tests>  # if Python tests are added
or
cargo test <normalizer module/tests> -- --nocapture  # if Rust tests are added

4) Existing browser compile/runtime boundaries, when build/test writes are allowed:
cargo test --test browser_codegen_integration -- --nocapture
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture
TALLOW_RUN_BROWSER_LIVE_TESTS=1 cargo test --test browser_flow_runtime_integration live_browser_launch_new_page_goto_title_data_url -- --nocapture

5) Legacy launcher/inject gates, only in an environment with PowerShell available and when artifact writes are allowed:
pwsh -NoProfile -File scripts/prepare_tallow_run_config.ps1 -ManifestPath configs/tallow/targets.example.json -OutputConfigPath artifacts/generated_tl/launch_config.audit.json -DryRun
pwsh -NoProfile -File scripts/inject_manifest_into_tl.ps1 -ManifestPath configs/tallow/targets.example.json -OutputPath artifacts/generated_tl/audit_legacy.tl -DryRun
pwsh -NoProfile -File scripts/launcher_integration_test.ps1 -RepoRoot /mnt/Personal/Nixe

Do not run scripts/launch_tallow_parallel.ps1 DryRun as a no-side-effect check: it creates launch directories and writes launch_report.json even in DryRun.

Blockers / risks

- PowerShell is not installed on this Linux/CachyOS host: pwsh: command not found.
- Existing launcher defaults are Windows-shaped: .tallow-bin\\tallow.exe, Start-Process, and backslash paths.
- queue_dispatcher.ps1 hard-codes powershell in generated commands, not pwsh or a Linux-native runner.
- Current injector/prepare scripts understand legacy payload but not target_manifest.v2 body. Feeding the v2 POST GraphQL example directly into legacy wiring would lose body execution semantics.
- Current generated template executes http.batch(urls, concurrency, headers): URL list plus global headers only. It cannot represent target-specific method/body/header/auth/browser fallback/policy decisions.
- Per-domain header overrides are known-unrepresentable in the injector and currently only produce a warning.
- Browser runtime support exists, but manifest-driven browser_fallback execution is not wired. Browser live tests are gated by TALLOW_RUN_BROWSER_LIVE_TESTS and should not be treated as always-on CI until intentionally enabled.
- Worktree is very dirty; many reviewed files are untracked or modified. Edits must be narrow and avoid broad staging/reset/stash.

Confidence

High for the recommended boundary: producer normalizer + optional guarded legacy .tl emission, with launcher semantics frozen.

Medium-high for Linux/browser readiness assessment: Chromium is present and Rust browser runtime/tests show relevant plumbing, but I did not run cargo tests or launcher integrations because this task was report-only and those commands may write build/artifact outputs. PowerShell-dependent scripts cannot run on the current host without installing pwsh.
