[CmdletBinding()]
param(
    [string]$OldCycle1Path = "E:\Nixe\artifacts\dual_cycle\cycle1_old.json",
    [string]$NewCycle1Path = "E:\Nixe\artifacts\dual_cycle\cycle1_new.json",
    [string]$OldCycle2Path = "E:\Nixe\artifacts\dual_cycle\cycle2_old.json",
    [string]$NewCycle2Path = "E:\Nixe\artifacts\dual_cycle\cycle2_new.json",
    [string]$OutputDir = "E:\Nixe\artifacts\phase8_evidence",
    [string]$ReportPath = "E:\Nixe\tallow-search\artifacts\swarm3\U10_line272.md"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

$timestamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")

$checks = @(
    [PSCustomObject]@{ key = "cycle1_old"; path = $OldCycle1Path; exists = (Test-Path -LiteralPath $OldCycle1Path -PathType Leaf) },
    [PSCustomObject]@{ key = "cycle1_new"; path = $NewCycle1Path; exists = (Test-Path -LiteralPath $NewCycle1Path -PathType Leaf) },
    [PSCustomObject]@{ key = "cycle2_old"; path = $OldCycle2Path; exists = (Test-Path -LiteralPath $OldCycle2Path -PathType Leaf) },
    [PSCustomObject]@{ key = "cycle2_new"; path = $NewCycle2Path; exists = (Test-Path -LiteralPath $NewCycle2Path -PathType Leaf) }
)

$missing = @($checks | Where-Object { -not $_.exists })
$pass = ($missing.Count -eq 0)

$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    line = 272
    checklist_text = "Run dual old/new pipelines for 2 full cycles"
    required_files = $checks
    gate = [ordered]@{
        line272_gate_pass = $pass
        decision = $(if ($pass) { "PASS" } else { "FAIL" })
        missing_file_count = $missing.Count
        missing_files = @($missing | ForEach-Object { $_.path })
    }
}

$jsonStampPath = Join-Path $OutputDir ("line272_dual_cycle_validation_{0}.json" -f $timestamp)
$jsonLatestPath = Join-Path $OutputDir "line272_dual_cycle_validation_latest.json"
$result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonStampPath -Encoding UTF8
$result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonLatestPath -Encoding UTF8

$reportDir = Split-Path -Parent $ReportPath
if (-not (Test-Path -LiteralPath $reportDir -PathType Container)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}

$missingLines = @($missing | ForEach-Object { "- $($_.path)" })
if ($missingLines.Count -eq 0) {
    $missingLines = @("- None")
}

$report = @(
    "# U10 line 272 report",
    "",
    "- Generated (UTC): $($result.generated_at_utc)",
    "- Line: 272",
    "- Decision: **$($result.gate.decision)**",
    "- Missing file count: $($result.gate.missing_file_count)",
    "",
    "## Missing files",
    ""
)
$report += $missingLines
$report += @(
    "",
    "## Evidence",
    "",
    "- $jsonStampPath",
    "- $jsonLatestPath"
)
$report -join "`r`n" | Set-Content -LiteralPath $ReportPath -Encoding UTF8

$result | ConvertTo-Json -Depth 8
