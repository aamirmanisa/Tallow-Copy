[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$BaselineSummaryPath,
    [Parameter(Mandatory = $true)]
    [string]$CurrentSummaryPath,
    [double]$MaxSuccessRateDropPctPoints = 1.0,
    [double]$MaxUnresolvedIncreaseCount = 0.0,
    [string]$OutputJsonPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Read-JsonObject {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Missing JSON file: $Path"
    }

    $raw = Get-Content -LiteralPath $Path -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        throw "JSON file is empty: $Path"
    }

    try {
        return ($raw | ConvertFrom-Json)
    } catch {
        throw "Invalid JSON at $Path : $($_.Exception.Message)"
    }
}

function Get-ValueByPath {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Object,
        [Parameter(Mandatory = $true)]
        [string]$Path
    )

    $current = $Object
    foreach ($segment in ($Path -split '\.')) {
        if ($null -eq $current) {
            return $null
        }

        $prop = $current.PSObject.Properties | Where-Object { $_.Name -eq $segment } | Select-Object -First 1
        if ($null -eq $prop) {
            return $null
        }
        $current = $prop.Value
    }
    return $current
}

function Try-ParseNumber {
    param([object]$Value)

    if ($null -eq $Value) {
        return $null
    }
    if ($Value -is [bool]) {
        return $null
    }

    $parsed = $null
    try {
        $parsed = [double]$Value
    } catch {
        return $null
    }

    if ([double]::IsNaN($parsed) -or [double]::IsInfinity($parsed)) {
        return $null
    }
    return $parsed
}

function Get-FirstNumericMetric {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Object,
        [Parameter(Mandatory = $true)]
        [string[]]$CandidatePaths
    )

    foreach ($path in $CandidatePaths) {
        $value = Get-ValueByPath -Object $Object -Path $path
        $parsed = Try-ParseNumber -Value $value
        if ($null -ne $parsed) {
            return [pscustomobject]@{
                found = $true
                path = $path
                value = $parsed
            }
        }
    }

    return [pscustomobject]@{
        found = $false
        path = ""
        value = $null
    }
}

function Convert-ToPercent {
    param(
        [double]$Value,
        [string]$SourcePath
    )

    if ($SourcePath -match '(?i)(pct|percent|percentage)') {
        return $Value
    }
    if ($Value -ge 0.0 -and $Value -le 1.0) {
        return ($Value * 100.0)
    }
    return $Value
}

function Build-SummaryMetrics {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Summary,
        [Parameter(Mandatory = $true)]
        [string]$Label
    )

    $successRateCandidates = @(
        "success_rate_pct",
        "success_pct",
        "success_percent",
        "metrics.success_rate_pct",
        "metrics.success_rate",
        "summary.success_rate_pct",
        "summary.success_rate",
        "kpi.success_rate_pct",
        "kpi.success_rate"
    )
    $successCountCandidates = @(
        "targets_success_json",
        "aggregates.targets_success_json",
        "success_count",
        "successes",
        "metrics.ok_count",
        "metrics.expected_status_count",
        "summary.success_count",
        "counts.success",
        "totals.success"
    )
    $unresolvedCountCandidates = @(
        "targets_unresolved",
        "aggregates.targets_unresolved",
        "unresolved_count",
        "unresolved",
        "summary.unresolved_count",
        "counts.unresolved",
        "totals.unresolved"
    )
    $totalCountCandidates = @(
        "targets_total",
        "aggregates.targets_total",
        "total_targets",
        "total",
        "metrics.request_count",
        "config.request_count",
        "summary.total",
        "counts.total",
        "totals.total"
    )

    $successRateHit = Get-FirstNumericMetric -Object $Summary -CandidatePaths $successRateCandidates
    $successCountHit = Get-FirstNumericMetric -Object $Summary -CandidatePaths $successCountCandidates
    $unresolvedCountHit = Get-FirstNumericMetric -Object $Summary -CandidatePaths $unresolvedCountCandidates
    $totalCountHit = Get-FirstNumericMetric -Object $Summary -CandidatePaths $totalCountCandidates

    $successRatePct = $null
    if ($successRateHit.found) {
        $successRatePct = Convert-ToPercent -Value $successRateHit.value -SourcePath $successRateHit.path
    } elseif ($successCountHit.found -and $totalCountHit.found -and $totalCountHit.value -gt 0.0) {
        $successRatePct = ($successCountHit.value / $totalCountHit.value) * 100.0
    }

    $unresolvedRatePct = $null
    if ($unresolvedCountHit.found -and $totalCountHit.found -and $totalCountHit.value -gt 0.0) {
        $unresolvedRatePct = ($unresolvedCountHit.value / $totalCountHit.value) * 100.0
    }

    if ($null -eq $successRatePct) {
        throw "$Label summary does not expose success rate. Expected explicit success-rate fields or success/total counts."
    }
    if (-not $unresolvedCountHit.found) {
        throw "$Label summary does not expose unresolved count. Expected fields like targets_unresolved or unresolved_count."
    }

    return [pscustomobject]@{
        success_rate_pct = [math]::Round($successRatePct, 6)
        success_count = if ($successCountHit.found) { [math]::Round($successCountHit.value, 6) } else { $null }
        unresolved_count = [math]::Round($unresolvedCountHit.value, 6)
        unresolved_rate_pct = if ($null -ne $unresolvedRatePct) { [math]::Round($unresolvedRatePct, 6) } else { $null }
        total_count = if ($totalCountHit.found) { [math]::Round($totalCountHit.value, 6) } else { $null }
        metric_sources = [ordered]@{
            success_rate = if ($successRateHit.found) { $successRateHit.path } elseif ($successCountHit.found -and $totalCountHit.found) { "derived:success_count/total_count" } else { "" }
            success_count = if ($successCountHit.found) { $successCountHit.path } else { "" }
            unresolved_count = $unresolvedCountHit.path
            total_count = if ($totalCountHit.found) { $totalCountHit.path } else { "" }
        }
    }
}

$baselineSummaryPathAbs = [System.IO.Path]::GetFullPath($BaselineSummaryPath)
$currentSummaryPathAbs = [System.IO.Path]::GetFullPath($CurrentSummaryPath)
$outputJsonPathAbs = $null
if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $outputJsonPathAbs = [System.IO.Path]::GetFullPath($OutputJsonPath)
}

$baselineObj = Read-JsonObject -Path $baselineSummaryPathAbs
$currentObj = Read-JsonObject -Path $currentSummaryPathAbs

$baselineMetrics = Build-SummaryMetrics -Summary $baselineObj -Label "Baseline"
$currentMetrics = Build-SummaryMetrics -Summary $currentObj -Label "Current"

$successRateDropPctPoints = [math]::Round(($baselineMetrics.success_rate_pct - $currentMetrics.success_rate_pct), 6)
$unresolvedIncreaseCount = [math]::Round(($currentMetrics.unresolved_count - $baselineMetrics.unresolved_count), 6)
$unresolvedRateIncreasePctPoints = $null
if ($null -ne $baselineMetrics.unresolved_rate_pct -and $null -ne $currentMetrics.unresolved_rate_pct) {
    $unresolvedRateIncreasePctPoints = [math]::Round(($currentMetrics.unresolved_rate_pct - $baselineMetrics.unresolved_rate_pct), 6)
}

$successRateGatePass = ($successRateDropPctPoints -le $MaxSuccessRateDropPctPoints)
$unresolvedGatePass = ($unresolvedIncreaseCount -le $MaxUnresolvedIncreaseCount)
$gatePass = ($successRateGatePass -and $unresolvedGatePass)

$blockingReasons = New-Object System.Collections.Generic.List[string]
if (-not $successRateGatePass) {
    $blockingReasons.Add(
        ("success_rate_drop_pct_points={0} exceeds threshold={1}" -f $successRateDropPctPoints, $MaxSuccessRateDropPctPoints)
    ) | Out-Null
}
if (-not $unresolvedGatePass) {
    $blockingReasons.Add(
        ("unresolved_increase_count={0} exceeds threshold={1}" -f $unresolvedIncreaseCount, $MaxUnresolvedIncreaseCount)
    ) | Out-Null
}

$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    gate_name = "no_regression"
    gate_pass = $gatePass
    status = if ($gatePass) { "PASS" } else { "FAIL" }
    thresholds = [ordered]@{
        max_success_rate_drop_pct_points = $MaxSuccessRateDropPctPoints
        max_unresolved_increase_count = $MaxUnresolvedIncreaseCount
    }
    baseline = [ordered]@{
        summary_path = $baselineSummaryPathAbs
        metrics = $baselineMetrics
    }
    current = [ordered]@{
        summary_path = $currentSummaryPathAbs
        metrics = $currentMetrics
    }
    deltas = [ordered]@{
        success_rate_drop_pct_points = $successRateDropPctPoints
        unresolved_increase_count = $unresolvedIncreaseCount
        unresolved_rate_increase_pct_points = $unresolvedRateIncreasePctPoints
    }
    checks = @(
        [ordered]@{
            name = "success_rate_no_regression"
            passed = $successRateGatePass
            metric = $successRateDropPctPoints
            threshold = $MaxSuccessRateDropPctPoints
            comparison = "drop_pct_points <= threshold"
        },
        [ordered]@{
            name = "unresolved_count_no_regression"
            passed = $unresolvedGatePass
            metric = $unresolvedIncreaseCount
            threshold = $MaxUnresolvedIncreaseCount
            comparison = "increase_count <= threshold"
        }
    )
    blocking_reasons = @($blockingReasons.ToArray())
}

$resultJson = $result | ConvertTo-Json -Depth 16

if (-not [string]::IsNullOrWhiteSpace($outputJsonPathAbs)) {
    $outputDir = Split-Path -Parent $outputJsonPathAbs
    if (-not [string]::IsNullOrWhiteSpace($outputDir)) {
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    }
    Set-Content -LiteralPath $outputJsonPathAbs -Value $resultJson -Encoding UTF8
}

$resultJson

if (-not $gatePass) {
    exit 1
}
