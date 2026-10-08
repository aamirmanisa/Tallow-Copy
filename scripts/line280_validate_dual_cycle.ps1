[CmdletBinding()]
param(
    [string]$OldCycle1Path = "E:\Nixe\artifacts\dual_cycle\cycle1_old.json",
    [string]$NewCycle1Path = "E:\Nixe\artifacts\dual_cycle\cycle1_new.json",
    [string]$OldCycle2Path = "E:\Nixe\artifacts\dual_cycle\cycle2_old.json",
    [string]$NewCycle2Path = "E:\Nixe\artifacts\dual_cycle\cycle2_new.json",
    [string]$OutputDir = "E:\Nixe\artifacts\phase8_evidence",
    [string]$ReportPath = "E:\Nixe\tallow-search\artifacts\swarm4\A11_line280.md"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Test-EvidenceJsonFile {
    param([Parameter(Mandatory = $true)][string]$Path)

    $exists = Test-Path -LiteralPath $Path -PathType Leaf
    $jsonValid = $false
    $parseError = $null
    if ($exists) {
        try {
            $raw = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
            if (-not [string]::IsNullOrWhiteSpace($raw)) {
                $null = $raw | ConvertFrom-Json -ErrorAction Stop
                $jsonValid = $true
            }
            else {
                $parseError = "File is empty."
            }
        }
        catch {
            $parseError = $_.Exception.Message
        }
    }

    [PSCustomObject]@{
        exists = $exists
        json_valid = $jsonValid
        parse_error = $parseError
    }
}

if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

$reportDir = Split-Path -Parent $ReportPath
if (-not (Test-Path -LiteralPath $reportDir -PathType Container)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}

$timestamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
$generatedAt = [DateTime]::UtcNow.ToString("o")

$checks = @(
    @{ key = "cycle1_old"; path = $OldCycle1Path },
    @{ key = "cycle1_new"; path = $NewCycle1Path },
    @{ key = "cycle2_old"; path = $OldCycle2Path },
    @{ key = "cycle2_new"; path = $NewCycle2Path }
) | ForEach-Object {
    $probe = Test-EvidenceJsonFile -Path $_.path
    [PSCustomObject]@{
        key = $_.key
        path = $_.path
        exists = $probe.exists
        json_valid = $probe.json_valid
        parse_error = $probe.parse_error
    }
}

$missing = @($checks | Where-Object { -not $_.exists })
$invalid = @($checks | Where-Object { $_.exists -and -not $_.json_valid })
$pass = ($missing.Count -eq 0 -and $invalid.Count -eq 0)

$result = [ordered]@{
    generated_at_utc = $generatedAt
    owner = "A11"
    line = 280
    checklist_text = "Run dual old/new pipelines for 2 full cycles"
    required_files = $checks
    gate = [ordered]@{
        line280_gate_pass = $pass
        decision = $(if ($pass) { "PASS" } else { "FAIL" })
        missing_file_count = $missing.Count
        invalid_json_count = $invalid.Count
        missing_files = @($missing | ForEach-Object { $_.path })
        invalid_json_files = @($invalid | ForEach-Object { $_.path })
    }
}

$jsonStampPath = Join-Path $OutputDir ("line280_dual_cycle_validation_{0}.json" -f $timestamp)
$jsonLatestPath = Join-Path $OutputDir "line280_dual_cycle_validation_latest.json"
$json = $result | ConvertTo-Json -Depth 8
$json | Set-Content -LiteralPath $jsonStampPath -Encoding UTF8
$json | Set-Content -LiteralPath $jsonLatestPath -Encoding UTF8

$missingLines = @($missing | ForEach-Object { "- $($_.path)" })
if ($missingLines.Count -eq 0) {
    $missingLines = @("- None")
}

$invalidLines = @($invalid | ForEach-Object { "- $($_.path)" })
if ($invalidLines.Count -eq 0) {
    $invalidLines = @("- None")
}

$report = @(
    "# A11 line 280 report",
    "",
    "- Generated (UTC): $generatedAt",
    "- Line: 280",
    "- Decision: **$($result.gate.decision)**",
    "- Missing file count: $($result.gate.missing_file_count)",
    "- Invalid JSON count: $($result.gate.invalid_json_count)",
    "",
    "## Missing files",
    ""
)
$report += $missingLines
$report += @(
    "",
    "## Invalid JSON files",
    ""
)
$report += $invalidLines
$report += @(
    "",
    "## Evidence",
    "",
    "- $jsonStampPath",
    "- $jsonLatestPath"
)
$report -join "`r`n" | Set-Content -LiteralPath $ReportPath -Encoding UTF8

$json
