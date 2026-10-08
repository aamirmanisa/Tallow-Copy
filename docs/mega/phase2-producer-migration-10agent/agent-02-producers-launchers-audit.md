Summary

Audited the legacy target-manifest producers, injectors, launchers, validators, and TL examples in /mnt/Personal/Nixe for Phase 2 target manifest migration paths.

Main finding: the repository already has a canonical v2 schema and example with object targets containing id/url/method/body/graphql/extraction_schema_ref/compliance/artifact_policy/retry fields, but the active legacy producer/inject/launcher path still reduces targets to either URL strings or a small legacy object shape. The only per-target request fields retained by prepare_tallow_run_config.ps1 and queue_dispatcher.ps1 are url, method, and legacy payload. inject_manifest_into_tl.ps1 then collapses that further to URL-only target_urls for the TL template and emits only warnings for non-GET/payload targets. The TL templates execute http.batch(urls, concurrency, headers), so method/body/graphql/extraction/compliance/artifact intent is not executed. launch_tallow_parallel.ps1 does not consume config.input.targets at all; it only uses ConfigPath for run.script_path and limits. policy_manifest_validate.ps1 validates only URL/policy coverage and drops all per-target v2 detail into normalized url/host records.

Where fields are lost:

- id: not preserved by prepare_tallow_run_config.ps1 or queue_dispatcher.ps1 normalized config input; not injected into TL; not in outputs.
- method: preserved in prepare/queue config as method, counted in inject_manifest_into_tl.ps1 if non-GET, but not injected/executed by TL; only GET-like http.batch behavior remains.
- body: v2 field is not recognized by prepare/queue/inject; legacy payload is preserved by prepare/queue and counted by inject, but not injected/executed. v2 GraphQL POST body is therefore lost unless pre-encoded into the URL.
- graphql: v2 graphql metadata is not read by prepare/queue/inject/launch/policy; TL only heuristically classifies responses by URL containing graphql or operationName.
- extraction_schema_ref: not read, normalized, injected, executed, or emitted.
- compliance: v2 per-target compliance is not read by prepare/queue/inject/launch/policy. policy_manifest_validate.ps1 validates top-level policy only. TL has a static @legal annotation but no target-level compliance enforcement.
- artifact_policy: v2 defaults/target artifact_policy is not read. TL writes full bodies into *_full.json regardless of capture_body/redaction rules.
- target-specific headers/auth: top-level headers/auth are merged globally by inject_manifest_into_tl.ps1. per_domain headers are only detected and warned as not representable; per-target headers from v2 are not handled.

Evidence reviewed

Files read/reviewed:
- /mnt/Personal/Nixe/scripts/prepare_tallow_run_config.ps1
- /mnt/Personal/Nixe/scripts/inject_manifest_into_tl.ps1
- /mnt/Personal/Nixe/scripts/launch_tallow_parallel.ps1
- /mnt/Personal/Nixe/scripts/policy_manifest_validate.ps1
- /mnt/Personal/Nixe/scripts/run_e2e_mock_targets.ps1
- /mnt/Personal/Nixe/scripts/launcher_integration_test.ps1
- /mnt/Personal/Nixe/scripts/queue_dispatcher.ps1
- /mnt/Personal/Nixe/scripts/tallow_max_scraper_graphql_json_parallel_v2.tl
- /mnt/Personal/Nixe/scripts/tallow_max_scraper_graphql_json_parallel.tl
- /mnt/Personal/Nixe/scripts/tallow_max_stealth_parallel_graphql_json_scraper.tl
- /mnt/Personal/Nixe/scripts/benchmark_batch_http.tl
- /mnt/Personal/Nixe/schemas/tallow/target-manifest-v2.schema.json
- /mnt/Personal/Nixe/configs/tallow/targets.v2.example.json
- /mnt/Personal/Nixe/configs/tallow/targets.example.json
- /mnt/Personal/Nixe/configs/tallow/targets.schema.json

Key evidence:
- prepare_tallow_run_config.ps1 Normalize-Targets accepts strings or objects; for objects it emits only url, method, and legacy payload into config.input.targets. It does not copy id/body/graphql/extraction_schema_ref/compliance/artifact_policy/target headers.
- queue_dispatcher.ps1 has the same normalization into shard configs. It preserves full unknown fields only in shard manifest copies, but the generated launch config input.targets contains only url/method/payload.
- inject_manifest_into_tl.ps1 Add-TargetsFromArray extracts only URL; method and payload are only counted. It rewrites TL target_urls and headers blocks only. It explicitly warns that non-GET/payload targets cannot be represented by current http.batch(urls, concurrency, headers).
- launch_tallow_parallel.ps1 reads ConfigPath only to infer run.script_path and limits.workers/connections; it never reads or passes config.input.targets/headers/method/body/graphql.
- policy_manifest_validate.ps1 Get-NormalizedTargets returns only index/url/host; top-level policy validation ignores target method/body/graphql/extraction/compliance/artifact fields.
- run_e2e_mock_targets.ps1 bypasses manifests entirely; it injects URL/concurrency/waves through BENCHMARK_CONFIG_JSON into benchmark_batch_http.tl.
- launcher_integration_test.ps1 verifies launcher report/artifact presence only, not manifest migration field preservation.
- tallow_max_scraper_graphql_json_parallel_v2.tl uses let target_urls = [...] and http.batch(target_urls, l1_concurrency, headers); output rows contain URL/status/body/is_graphql heuristic but no target id/method/body/graphql/extraction/compliance/artifact policy.
- target-manifest-v2.schema.json defines the intended v2 contract: target objects require id, url, method, compliance and optionally body, graphql, extraction_schema_ref, artifact_policy, retry, headers, tags.
- configs/tallow/targets.v2.example.json demonstrates the migration gap with a POST GraphQL target using body/graphql/extraction_schema_ref/compliance.

Commands run and exact outputs

Command:
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks={
'scripts/prepare_tallow_run_config.ps1':[122,133,154,168,221,250],
'scripts/inject_manifest_into_tl.ps1':[183,227,235,340,642,676,686],
'scripts/launch_tallow_parallel.ps1':[152,162,168,218,304],
'scripts/policy_manifest_validate.ps1':[261,301,587,631],
'scripts/run_e2e_mock_targets.ps1':[274,285,296],
'scripts/launcher_integration_test.ps1':[99,170,239,252],
'scripts/queue_dispatcher.ps1':[200,250,255,293,342,350,377,659],
'scripts/tallow_max_scraper_graphql_json_parallel_v2.tl':[28,36,74,153,369,371,378],
'scripts/benchmark_batch_http.tl':[16,57,142,173],
'schemas/tallow/target-manifest-v2.schema.json':[296,299,313,319,322,329,335,338],
'configs/tallow/targets.v2.example.json':[40,62,64,65,76,83,84],
'configs/tallow/targets.example.json':[2,9,35],
}
for rel, lines in checks.items():
    data=(root/rel).read_text(errors='replace').splitlines()
    print(f'--- {rel} ---')
    for n in lines:
        text=data[n-1].rstrip()
        if len(text)>160:
            text=text[:157]+'...'
        print(f'{n}: {text}')
PY

Exact output:
--- scripts/prepare_tallow_run_config.ps1 ---
122: function Normalize-Targets {
133:             $normalized += [ordered]@{
154:         $methodValue = $null
168:         $payloadValue = $null
221: $config = [ordered]@{
250:     input = [ordered]@{
--- scripts/inject_manifest_into_tl.ps1 ---
183: function Add-TargetsFromArray {
227:         $methodValue = $null
235:         $payloadValue = $null
340:     [void]$lines.Add("    let target_urls = [")
642: $generated = Replace-SinglePattern -Content $generated -Pattern '^\s*let\s+target_urls\s*=\s*\[.*?^\s*\]\s*' -Replacement ($targetUrlsBlock + $newLine + $new...
676:     non_get_targets_detected = $nonGetTargets
686: if ($nonGetTargets -gt 0 -or $payloadTargets -gt 0) {
--- scripts/launch_tallow_parallel.ps1 ---
152: if (-not [string]::IsNullOrWhiteSpace($ConfigPath)) {
162:     if ([string]::IsNullOrWhiteSpace($ScriptPath)) {
168:     if ($null -ne $cfg.limits) {
218: $resolvedScriptPath = Resolve-AbsolutePath -Path $ScriptPath -BaseDir $repoRoot -MustExist
304:         $startParams = @{
--- scripts/policy_manifest_validate.ps1 ---
261: function Get-NormalizedTargets {
301:         $targets += [pscustomobject]@{
587:         $allowedPolicyProperties = @("allowlist", "denylist", "robots", "rate_limits")
631: $report = [ordered]@{
--- scripts/run_e2e_mock_targets.ps1 ---
274:     $benchmarkConfig = [ordered]@{
285:     $oldConfigEnv = [System.Environment]::GetEnvironmentVariable('BENCHMARK_CONFIG_JSON', 'Process')
296:             ArgumentList = @('run', $resolvedBenchmarkScript)
--- scripts/launcher_integration_test.ps1 ---
99: function Assert-ReportSchema {
170:         if ($ExpectArtifacts) {
239:     Write-Host '[INFO] Running launcher dry-run integration check...'
252:     Write-Host '[INFO] Running launcher live tiny integration check...'
--- scripts/queue_dispatcher.ps1 ---
200: function Normalize-Target {
250:     $entry = [ordered]@{
255:     $payloadValue = $null
293: function New-ShardManifest {
342:     $normalizedTargets = @()
350:         schema_version = "tallow.launch.config.v1"
377:         input = [ordered]@{
659:         $shardManifest = New-ShardManifest -Manifest $manifest -Targets $shardTargets
--- scripts/tallow_max_scraper_graphql_json_parallel_v2.tl ---
28:     let target_urls = [
36:     let headers = {
74:     let l1_responses = http.batch(target_urls, l1_concurrency, headers)
153:         all_rows = all_rows.push({
369:     let full = {
371:         "target_urls": target_urls,
378:     write_file("tallow_max_scraper_graphql_json_parallel_full.json", json.stringify(full))
--- scripts/benchmark_batch_http.tl ---
16:     let raw_config = env.get("BENCHMARK_CONFIG_JSON")
57:     let responses = http.batch(request_urls, cfg_concurrency)
142:     let report = {
173:     write_file(cfg_output_prefix + "_report.json", json.stringify(report))
--- schemas/tallow/target-manifest-v2.schema.json ---
296:     "target": {
299:       "required": [
313:         "method": {
319:         "body": {
322:         "graphql": {
329:         "extraction_schema_ref": {
335:         "artifact_policy": {
338:         "compliance": {
--- configs/tallow/targets.v2.example.json ---
40:   "targets": [
62:       "id": "example_products_graphql",
64:       "method": "POST",
65:       "body": {
76:       "graphql": {
83:       "extraction_schema_ref": "schemas/tallow/examples/product-listing.extraction.schema.json",
84:       "compliance": {
--- configs/tallow/targets.example.json ---
2:   "targets": [
9:   "headers": {
35:   "per_domain": {

Command:
git status --short -- docs/mega/phase2-producer-migration-10agent/agent-02-producers-launchers-audit.md

Exact output:
?? docs/mega/phase2-producer-migration-10agent/agent-02-producers-launchers-audit.md

Recommended serial edits

1. Add an explicit manifest contract adapter layer before producers.
   - Detect schema_version=tallow.target_manifest.v2 versus legacy targets.schema.json/string targets.
   - Normalize into a single internal target request object that preserves id, url, method, headers, body, graphql, auth_ref, extraction_schema_ref, browser_fallback, artifact_policy, compliance, retry, tags, and original_index.
   - Define legacy mapping: string target -> generated id, method GET, body kind none, inherited defaults/policy/compliance/artifact_policy.

2. Update prepare_tallow_run_config.ps1.
   - Replace Normalize-Targets with a v2-aware Normalize-TargetRequest that preserves all v2 fields.
   - Emit config schema_version v2 or tallow.launch.config.v2 and include defaults/policy plus input.targets as full objects.
   - Prefer body over legacy payload; if supporting payload for compatibility, map payload to body.kind=json or body.kind=text only through an explicit migration rule.

3. Update queue_dispatcher.ps1 next, after prepare behavior is settled.
   - Preserve full target request objects in shard config input.targets, not just url/method/payload.
   - Keep shard manifests as full v2 manifests with target subset and unchanged top-level defaults/policy/migration/schedule/tags.
   - Ensure shard launch commands call the updated injector and validate unsupported methods before launching.

4. Update inject_manifest_into_tl.ps1 and TL templates together.
   - Stop injecting only target_urls. Inject a target_requests/request_plan block with id/url/method/headers/body/graphql/extraction_schema_ref/artifact_policy/compliance metadata.
   - If current TL runtime cannot execute method/body, fail fast for non-GET/body targets instead of warning and silently issuing GET URL-only requests.
   - Preserve per-target and per-domain headers by merging in deterministic precedence: defaults.headers < manifest headers/legacy global < per_domain < target.headers < auth-derived headers.

5. Update tallow_max_scraper_graphql_json_parallel_v2.tl or create a v2 template.
   - Execute request_plan entries rather than target_urls when runtime support exists.
   - Include target_id, method, graphql.operation_name, extraction_schema_ref, artifact capture mode, compliance purpose/legal_basis/robots mode in row/full outputs.
   - Enforce artifact_policy.capture_body/redaction instead of always writing full response bodies.

6. Update launch_tallow_parallel.ps1.
   - Decide whether launcher should require pre-injected TL or run injection itself when ConfigPath has input.targets.
   - If it remains launcher-only, add a guard that ConfigPath input targets are not expected to affect the child process unless ScriptPath points to an injected TL.
   - Carry config manifest hash / target count into launch report for parity checks.

7. Update policy_manifest_validate.ps1.
   - Either validate against schemas/tallow/target-manifest-v2.schema.json directly or add native checks for v2 target required fields.
   - Validate per-target compliance and artifact_policy, and report unsupported method/body/graphql combinations clearly.
   - Do not collapse normalized targets to url/host only before checks that need target metadata.

8. Update tests/harnesses.
   - Add a fixture from configs/tallow/targets.v2.example.json containing POST GraphQL body and compliance/artifact_policy.
   - Add prepare/inject dry-run tests asserting id/method/body/graphql/extraction_schema_ref/compliance/artifact_policy survive to config/injected plan.
   - Extend launcher_integration_test.ps1 beyond artifact presence to validate a v2 manifest path and generated report metadata.
   - Extend run_e2e_mock_targets.ps1 or add a sibling v2 mock test with GET and POST endpoints to prove method/body execution or intentional fail-fast.

Validation/gate commands

After edits, recommended gates:

1. Static/schema validation:
   - python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/dev/null
   - python3 -m json.tool configs/tallow/targets.v2.example.json >/dev/null
   - pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/policy_manifest_validate.ps1 -ManifestPath configs/tallow/targets.v2.example.json

2. Producer dry runs:
   - pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/prepare_tallow_run_config.ps1 -ManifestPath configs/tallow/targets.v2.example.json -OutputConfigPath artifacts/tmp/phase2_v2.config.json -DryRun
   - pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/queue_dispatcher.ps1 -ManifestPath configs/tallow/targets.v2.example.json -ShardSize 1 -DryRun

3. Injector preservation/fail-fast gate:
   - pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/inject_manifest_into_tl.ps1 -ManifestPath configs/tallow/targets.v2.example.json -OutputPath artifacts/tmp/phase2_v2_injected.tl -DryRun
   - Expected behavior after migration: either emits a v2 request plan preserving POST/body/graphql, or exits non-zero with an explicit unsupported-method/body reason. It should not silently reduce to URL-only.

4. Launcher/report gate:
   - pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/launcher_integration_test.ps1 -LiveTimeoutMinutes 10
   - Add a v2-specific launcher integration once injection/launcher behavior is defined.

5. Mock execution gate:
   - pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/run_e2e_mock_targets.ps1 -Connections 4 -Waves 1
   - Add POST/body assertions after TL runtime supports method/body.

Blockers / risks

- The current TL examples use http.batch(urls, concurrency, headers). I did not verify whether the TL runtime exposes a lower-level method/body HTTP API; v2 execution depends on that capability or a new runtime binding.
- Current inject path warns on non-GET/payload and continues. This is a silent data-loss risk for v2 unless converted to fail-fast or full request execution.
- launch_tallow_parallel.ps1 can give a false sense that ConfigPath input controls execution; currently it only influences script_path/workers/connections.
- policy_manifest_validate.ps1 may pass manifests that are invalid under v2 target requirements because it only needs url plus top-level policy.
- Artifact policy is currently unenforced: TL full JSON writes include full response bodies, conflicting with v2 redaction/capture_body controls.
- The workspace is dirty by task statement; I did not run modifying tests or broad git operations.

Confidence

High for the audited script paths and field-loss assessment. Medium for runtime execution recommendations because the exact TL HTTP method/body API availability was not verified in this report-only audit.
