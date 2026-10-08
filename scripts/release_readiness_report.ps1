[CmdletBinding()]
param(
    [string]$ChecklistPath = "docs\tallow-scraper-full-task-list.md",
    [string]$OutputJsonPath = "",
    [string]$OutputMarkdownPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$checklist = if ([System.IO.Path]::IsPathRooted($ChecklistPath)) { $ChecklistPath } else { Join-Path $root $ChecklistPath }
$lines = Get-Content -LiteralPath $checklist

$sections = @()
$current = $null
foreach ($line in $lines) {
    if ($line -match '^##\s+(.+)$') {
        $current = [ordered]@{ name = $Matches[1]; done = 0; open = 0; tasks = @() }
        $sections += $current
        continue
    }
    if ($line -match '^- \[(x| )\]\s+(TSK-\d+)\s+(.+)$') {
        $done = ($Matches[1] -eq 'x')
        if ($done) { $current.done++ } else { $current.open++ }
        $current.tasks += [ordered]@{ id = $Matches[2]; done = $done; title = $Matches[3] }
    }
}

$totalDone = ($sections | Measure-Object done -Sum).Sum
$totalOpen = ($sections | Measure-Object open -Sum).Sum

$milestones = @(
    [ordered]@{ id = "M1"; task = "TSK-1701"; ready = $false; reason = "Runtime/toolchain tasks remain open." },
    [ordered]@{ id = "M2"; task = "TSK-1702"; ready = $false; reason = "Manifest/extraction tasks remain open." },
    [ordered]@{ id = "M3"; task = "TSK-1703"; ready = $false; reason = "Adaptive scheduling/dashboard tasks remain open." },
    [ordered]@{ id = "M4"; task = "TSK-1704"; ready = $false; reason = "Benchmark gates exist, but release gate integration remains open." },
    [ordered]@{ id = "M5"; task = "TSK-1705"; ready = $false; reason = "Production hardening and onboarding remain open." },
    [ordered]@{ id = "v1.0"; task = "TSK-1706"; ready = $false; reason = "Requires all milestone criteria to pass." }
)

$report = [ordered]@{
    schema_version = "tallow.release-readiness.v1"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    checklist_path = $checklist
    totals = [ordered]@{ done = $totalDone; open = $totalOpen }
    sections = $sections
    milestones = $milestones
}

if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $root "artifacts\release_readiness\release_readiness.json"
}
if ([string]::IsNullOrWhiteSpace($OutputMarkdownPath)) {
    $OutputMarkdownPath = Join-Path $root "artifacts\release_readiness\release_readiness.md"
}
New-Item -ItemType Directory -Path (Split-Path -Parent $OutputJsonPath) -Force | Out-Null
New-Item -ItemType Directory -Path (Split-Path -Parent $OutputMarkdownPath) -Force | Out-Null

$report | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $OutputJsonPath -Encoding UTF8

$md = New-Object System.Collections.Generic.List[string]
$md.Add("# Release Readiness") | Out-Null
$md.Add("") | Out-Null
$md.Add("Done: $totalDone") | Out-Null
$md.Add("Open: $totalOpen") | Out-Null
$md.Add("") | Out-Null
$md.Add("## Milestones") | Out-Null
foreach ($m in $milestones) {
    $md.Add("- $($m.id) ($($m.task)): ready=$($m.ready) - $($m.reason)") | Out-Null
}
$md.Add("") | Out-Null
$md.Add("## Sections") | Out-Null
foreach ($s in $sections) {
    $md.Add("- $($s.name): done=$($s.done) open=$($s.open)") | Out-Null
}
$md | Set-Content -LiteralPath $OutputMarkdownPath -Encoding UTF8

Write-Host "[release_readiness_report] done=$totalDone open=$totalOpen json=$OutputJsonPath"

