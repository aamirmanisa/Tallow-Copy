param(
    [string]$KpiJsonPath = "E:\Nixe\docs\mega\pilot_domain_class_kpi_dashboard_latest.json",
    [string]$BaselineJsonPath = "E:\Nixe\artifacts\bench\baseline\baseline_snapshot_latest.json",
    [string]$OutputMarkdownPath = "E:\Nixe\tallow-search\artifacts\swarm\C1_line222.md"
)

$ErrorActionPreference = "Stop"

function To-DoubleOrZero {
    param([object]$Value)
    if ($null -eq $Value -or $Value -eq "") { return 0.0 }
    return [double]$Value
}

if (-not (Test-Path -LiteralPath $KpiJsonPath)) {
    throw "KPI JSON not found: $KpiJsonPath"
}

$kpi = Get-Content -LiteralPath $KpiJsonPath -Raw | ConvertFrom-Json

$transportCounts = @{}
if ($null -ne $kpi.pilot_rollout -and $null -ne $kpi.pilot_rollout.transport_counts) {
    foreach ($prop in $kpi.pilot_rollout.transport_counts.PSObject.Properties) {
        $transportCounts[$prop.Name] = [int]$prop.Value
    }
}

$totalRouted = 0
if ($transportCounts.Count -gt 0) {
    $totalRouted = [int](($transportCounts.Values | Measure-Object -Sum).Sum)
}

$t1Count = if ($transportCounts.ContainsKey("T1")) { [int]$transportCounts["T1"] } else { 0 }
$t2Count = if ($transportCounts.ContainsKey("T2")) { [int]$transportCounts["T2"] } else { 0 }
$t1t2Count = $t1Count + $t2Count
$t1t2Share = if ($totalRouted -gt 0) { [double]$t1t2Count / [double]$totalRouted } else { 0.0 }

$routeTagCoverageCount = if ($null -ne $kpi.pilot_rollout.route_tag_coverage_count) { [int]$kpi.pilot_rollout.route_tag_coverage_count } else { 0 }
$pilotUniqueDomains = if ($null -ne $kpi.pilot_rollout.unique_domains) { [int]$kpi.pilot_rollout.unique_domains } else { 0 }
$routeTagCoverageShare = if ($pilotUniqueDomains -gt 0) { [double]$routeTagCoverageCount / [double]$pilotUniqueDomains } else { 0.0 }

$threshold = 0.8
if ($null -ne $kpi.kpi_dashboard.t1_t2_threshold) {
    $threshold = To-DoubleOrZero $kpi.kpi_dashboard.t1_t2_threshold
}

$baselineCompleteness = To-DoubleOrZero $kpi.kpi_dashboard.baseline_completeness_reference
$projectedCompleteness = To-DoubleOrZero $kpi.kpi_dashboard.projected_completeness
$completenessDelta = $projectedCompleteness - $baselineCompleteness

$baselineSource = "kpi_dashboard.baseline_completeness_reference"
if (($baselineCompleteness -eq 0.0) -and (Test-Path -LiteralPath $BaselineJsonPath)) {
    $baseline = Get-Content -LiteralPath $BaselineJsonPath -Raw | ConvertFrom-Json
    if ($null -ne $baseline.transport_baseline) {
        $totalRequests = 0.0
        $totalComplete = 0.0
        foreach ($row in $baseline.transport_baseline) {
            $req = To-DoubleOrZero $row.sample.request_count
            $complete = To-DoubleOrZero $row.sample.complete_records
            $totalRequests += $req
            $totalComplete += $complete
        }
        if ($totalRequests -gt 0) {
            $baselineCompleteness = $totalComplete / $totalRequests
            $completenessDelta = $projectedCompleteness - $baselineCompleteness
            $baselineSource = "baseline_snapshot.transport_baseline"
        }
    }
}

$completenessNoLoss = ($completenessDelta -ge 0.0)
$sharePass = ($t1t2Share -ge $threshold)
$overallPass = ($sharePass -and $completenessNoLoss)
$overallStatus = if ($overallPass) { "PASS" } else { "FAIL" }

$generatedAt = (Get-Date).ToUniversalTime().ToString("o")
$kpiGeneratedAt = if ($null -ne $kpi.generated_at_utc) { [string]$kpi.generated_at_utc } else { "unknown" }

$transportRows = @()
foreach ($name in ($transportCounts.Keys | Sort-Object)) {
    $count = [int]$transportCounts[$name]
    $share = if ($totalRouted -gt 0) { [double]$count / [double]$totalRouted } else { 0.0 }
    $transportRows += "| $name | $count | {0:P2} |" -f $share
}
if ($transportRows.Count -eq 0) {
    $transportRows += "| (none) | 0 | 0.00% |"
}

$routedStatus = if ($totalRouted -gt 0) { "PASS" } else { "FAIL" }
$coverageStatus = if ($routeTagCoverageShare -ge 1.0) { "PASS" } else { "WARN" }
$shareStatus = if ($sharePass) { "PASS" } else { "FAIL" }
$completenessStatus = if ($completenessNoLoss) { "PASS" } else { "FAIL" }

$rowPilotRouted = "| Pilot routed URLs | $totalRouted | >= 1 | $routedStatus |"
$rowCoverage = "| Route tag coverage | {0}/{1} ({2:P2}) | 100% expected for pilot | {3} |" -f $routeTagCoverageCount, $pilotUniqueDomains, $routeTagCoverageShare, $coverageStatus
$rowT1T2Count = "| T1+T2 routed URLs | $t1t2Count | >= 80% share of routed URLs | $shareStatus |"
$rowT1T2Share = "| T1+T2 share | {0:P2} | >= {1:P2} | {2} |" -f $t1t2Share, $threshold, $shareStatus
$rowBaselineCompleteness = "| Baseline completeness | {0:N4} | reference | INFO |" -f $baselineCompleteness
$rowProjectedCompleteness = "| Projected completeness | {0:N4} | >= baseline | {1} |" -f $projectedCompleteness, $completenessStatus
$rowCompletenessDelta = "| Completeness delta (projected - baseline) | {0:N4} | >= 0 | {1} |" -f $completenessDelta, $completenessStatus

$checkRows = @(
    $rowPilotRouted,
    $rowCoverage,
    $rowT1T2Count,
    $rowT1T2Share,
    $rowBaselineCompleteness,
    $rowProjectedCompleteness,
    $rowCompletenessDelta
)

$report = @"
# C1 Line 222 Routing Distribution Analysis

- generated_at_utc: $generatedAt
- source_kpi_json: $KpiJsonPath
- source_kpi_generated_at_utc: $kpiGeneratedAt
- source_baseline_json: $BaselineJsonPath
- baseline_source_used: $baselineSource
- line_222_target: >=80% of URLs routed to T1/T2 without completeness loss
- status: **$overallStatus**

## Metric Checks
| Metric | Value | Threshold | Result |
|---|---:|---:|---|
$(($checkRows -join "`n"))

## Transport Distribution (Pilot)
| Transport | Count | Share |
|---|---:|---:|
$(($transportRows -join "`n"))

## Notes
- This analysis uses route-tagged pilot KPI artifacts and baseline completeness references.
- Current scan rollup status in KPI artifact is `SKIPPED_NO_EXPORTS`; routing gate can pass while live extraction evidence remains incomplete for downstream gates.
"@

$outputDir = Split-Path -Parent $OutputMarkdownPath
if (-not (Test-Path -LiteralPath $outputDir)) {
    New-Item -Path $outputDir -ItemType Directory -Force | Out-Null
}

Set-Content -LiteralPath $OutputMarkdownPath -Value $report -Encoding UTF8

Write-Output "Wrote report: $OutputMarkdownPath"
Write-Output "overall_status=$overallStatus"
Write-Output ("t1_t2_share={0:P2}" -f $t1t2Share)
Write-Output ("completeness_delta={0:N4}" -f $completenessDelta)
