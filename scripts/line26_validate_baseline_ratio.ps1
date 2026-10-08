[CmdletBinding()]
param(
    [string]$Phase7LatestJsonPath = "E:\Nixe\artifacts\phase7_evidence\phase7_baseline_uplift_evidence_latest.json",
    [string]$Line233LatestJsonPath = "E:\Nixe\artifacts\phase7_evidence\line233_t1t2_uplift_evidence_latest.json",
    [string]$OutputDir = "E:\Nixe\artifacts\phase7_evidence",
    [string]$ReportPath = "E:\Nixe\tallow-search\artifacts\swarm3\U1_line26.md"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Try-ReadJson {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    try {
        return (Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function To-NullableDouble {
    param($Value)
    if ($null -eq $Value) { return $null }
    try { return [double]$Value } catch { return $null }
}

if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

$timestamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
$phase7 = Try-ReadJson -Path $Phase7LatestJsonPath
$line233 = Try-ReadJson -Path $Line233LatestJsonPath

$phase7Ratio = $null
$phase7Eligible = $null
if ($null -ne $phase7) {
    if ($null -ne $phase7.measurement) {
        $phase7Ratio = To-NullableDouble $phase7.measurement.measured_uplift_ratio
        if ($null -ne $phase7.measurement.uplift_claim_eligible) {
            $phase7Eligible = [bool]$phase7.measurement.uplift_claim_eligible
        }
    }
}

$line233Ratio = $null
if ($null -ne $line233) {
    $line233DirectProp = $line233.PSObject.Properties["measured_suite_uplift_ratio"]
    if ($null -ne $line233DirectProp) {
        $line233Ratio = To-NullableDouble $line233DirectProp.Value
    }
    if ($null -eq $line233Ratio) {
        $summaryProp = $line233.PSObject.Properties["summary"]
        if ($null -ne $summaryProp -and $null -ne $summaryProp.Value) {
            $summaryRatioProp = $summaryProp.Value.PSObject.Properties["measured_suite_uplift_ratio"]
            if ($null -ne $summaryRatioProp) {
                $line233Ratio = To-NullableDouble $summaryRatioProp.Value
            }
            if ($null -eq $line233Ratio) {
                $suiteAvgProp = $summaryProp.Value.PSObject.Properties["suite_uplift_avg"]
                if ($null -ne $suiteAvgProp) {
                    $line233Ratio = To-NullableDouble $suiteAvgProp.Value
                }
            }
        }
    }
}

$resolvedRatio = $phase7Ratio
$resolvedFrom = "phase7.measurement.measured_uplift_ratio"
if ($null -eq $resolvedRatio -and $null -ne $line233Ratio) {
    $resolvedRatio = $line233Ratio
    $resolvedFrom = "line233.measured_suite_uplift_ratio"
}

$pass = $false
$reason = ""
if ($null -eq $resolvedRatio) {
    $reason = "No numeric uplift ratio was found in phase7 or line233 evidence."
} elseif ($resolvedRatio -le 1.0) {
    $reason = ("Resolved uplift ratio {0:N6} is not > 1.0x." -f $resolvedRatio)
} else {
    $pass = $true
    $reason = ("Resolved uplift ratio {0:N6} (>1.0x) from {1}." -f $resolvedRatio, $resolvedFrom)
}

$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    line = 26
    checklist_text = "Baseline-vs-current performance ratio evidence exists"
    inputs = [ordered]@{
        phase7_latest_json = $Phase7LatestJsonPath
        line233_latest_json = $Line233LatestJsonPath
    }
    observed = [ordered]@{
        phase7_ratio = $phase7Ratio
        phase7_uplift_claim_eligible = $phase7Eligible
        line233_suite_ratio = $line233Ratio
        resolved_ratio = $resolvedRatio
        resolved_ratio_source = $resolvedFrom
    }
    gate = [ordered]@{
        threshold = ">1.0x"
        line26_gate_pass = $pass
        decision = $(if ($pass) { "PASS" } else { "FAIL" })
        reason = $reason
    }
}

$jsonStampPath = Join-Path $OutputDir ("line26_baseline_ratio_validation_{0}.json" -f $timestamp)
$jsonLatestPath = Join-Path $OutputDir "line26_baseline_ratio_validation_latest.json"
$result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonStampPath -Encoding UTF8
$result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonLatestPath -Encoding UTF8

$reportDir = Split-Path -Parent $ReportPath
if (-not (Test-Path -LiteralPath $reportDir -PathType Container)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}

$report = @(
    "# U1 line 26 report",
    "",
    "- Generated (UTC): $($result.generated_at_utc)",
    "- Line: 26",
    "- Decision: **$($result.gate.decision)**",
    "- Reason: $($result.gate.reason)",
    "",
    "## Observed ratios",
    "",
    "- phase7 measured ratio: $($result.observed.phase7_ratio)",
    "- phase7 claim eligible: $($result.observed.phase7_uplift_claim_eligible)",
    "- line233 suite ratio: $($result.observed.line233_suite_ratio)",
    "- resolved ratio source: $($result.observed.resolved_ratio_source)",
    "",
    "## Evidence",
    "",
    "- $jsonStampPath",
    "- $jsonLatestPath"
)
$report -join "`r`n" | Set-Content -LiteralPath $ReportPath -Encoding UTF8

$result | ConvertTo-Json -Depth 8
