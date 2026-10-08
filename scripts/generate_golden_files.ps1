[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LaunchPath,

    [Parameter(Mandatory = $true)]
    [string]$OutputRoot,

    [string]$GoldenPath = "",

    [switch]$Verify,

    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Get-FileSha256 {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-FirstFile {
    param([string]$Dir, [string]$Filter)
    $items = @(Get-ChildItem -LiteralPath $Dir -Filter $Filter -File -ErrorAction SilentlyContinue | Sort-Object Name)
    if ($items.Count -eq 0) { return $null }
    return $items[0].FullName
}

$launchDir = (Resolve-Path -LiteralPath $LaunchPath).Path
$launchName = Split-Path -Leaf $launchDir
$outDir = Join-Path ([System.IO.Path]::GetFullPath($OutputRoot)) $launchName
New-Item -ItemType Directory -Path $outDir -Force | Out-Null

$reportPath = Join-Path $launchDir "launch_report.json"
$runDirs = @(Get-ChildItem -LiteralPath $launchDir -Directory -Filter "run_*" -ErrorAction SilentlyContinue | Sort-Object Name)

$runs = @()
foreach ($runDir in $runDirs) {
    $csvPath = Get-FirstFile -Dir $runDir.FullName -Filter "*.csv"
    $summaryPath = Get-FirstFile -Dir $runDir.FullName -Filter "*summary*.txt"
    $fullPath = Get-FirstFile -Dir $runDir.FullName -Filter "*full*.json"

    $csvHeader = $null
    $csvRows = 0
    if ($csvPath) {
        $lines = @(Get-Content -LiteralPath $csvPath)
        if ($lines.Count -gt 0) {
            $csvHeader = $lines[0]
            $csvRows = [Math]::Max(0, $lines.Count - 1)
        }
    }

    $summaryKv = [ordered]@{}
    if ($summaryPath) {
        foreach ($line in Get-Content -LiteralPath $summaryPath) {
            if ($line -match '^([^=]+)=(.*)$') {
                $summaryKv[$Matches[1]] = $Matches[2]
            }
        }
    }

    $runs += [ordered]@{
        run = $runDir.Name
        csv_header = $csvHeader
        csv_rows = $csvRows
        csv_sha256 = if ($csvPath) { Get-FileSha256 $csvPath } else { $null }
        summary_sha256 = if ($summaryPath) { Get-FileSha256 $summaryPath } else { $null }
        full_sha256 = if ($fullPath) { Get-FileSha256 $fullPath } else { $null }
        summary = $summaryKv
    }
}

$golden = [ordered]@{
    schema_version = "tallow.golden.v1"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    launch_name = $launchName
    launch_report_sha256 = Get-FileSha256 $reportPath
    run_count = $runDirs.Count
    runs = $runs
}

$targetGolden = if ([string]::IsNullOrWhiteSpace($GoldenPath)) {
    Join-Path $outDir "golden_summary.json"
} else {
    [System.IO.Path]::GetFullPath($GoldenPath)
}

if ($Verify) {
    if (-not (Test-Path -LiteralPath $targetGolden -PathType Leaf)) {
        throw "GoldenPath not found for verification: $targetGolden"
    }

    $currentJson = ($golden | ConvertTo-Json -Depth 16)
    $existing = Get-Content -LiteralPath $targetGolden -Raw | ConvertFrom-Json
    $existing.generated_at_utc = $golden.generated_at_utc
    $existingJson = ($existing | ConvertTo-Json -Depth 16)
    $passed = ($currentJson -eq $existingJson)
    $verifyReport = [ordered]@{
        schema_version = "tallow.golden.verify.v1"
        generated_at_utc = [DateTime]::UtcNow.ToString("o")
        golden_path = $targetGolden
        launch_path = $launchDir
        passed = $passed
    }
    $verifyPath = Join-Path $outDir "golden_verify_report.json"
    $verifyReport | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $verifyPath -Encoding UTF8
    Write-Host "[generate_golden_files] verify passed=$passed report=$verifyPath"
    if (-not $passed) { exit 1 }
    exit 0
}

if ((Test-Path -LiteralPath $targetGolden) -and -not $Force) {
    throw "Golden already exists: $targetGolden. Pass -Force to overwrite."
}

$golden | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $targetGolden -Encoding UTF8
Write-Host "[generate_golden_files] wrote $targetGolden"

