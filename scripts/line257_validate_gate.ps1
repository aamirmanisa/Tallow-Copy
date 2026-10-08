[CmdletBinding()]
param(
    [string]$RepoRoot = "E:/Nixe",
    [string]$Line253ValidatorScriptPath = "",
    [string]$OutputDir = "",
    [string]$SwarmReportPath = "",
    [string[]]$ExtraChangedFiles = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function ConvertTo-BoolValue {
    param(
        [Parameter(Mandatory = $false)][object]$Value,
        [bool]$Default = $false
    )

    if ($null -eq $Value) {
        return $Default
    }

    $text = $Value.ToString().Trim().ToLowerInvariant()
    switch ($text) {
        "true" { return $true }
        "1" { return $true }
        "yes" { return $true }
        "y" { return $true }
        "false" { return $false }
        "0" { return $false }
        "no" { return $false }
        "n" { return $false }
        "" { return $false }
        default { return $Default }
    }
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    if (-not (Test-Path -LiteralPath $PathValue -PathType Container)) {
        New-Item -ItemType Directory -Path $PathValue -Force | Out-Null
    }
}

function Resolve-ExistingFile {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [Parameter(Mandatory = $true)][string]$Description
    )

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        throw "$Description not found: $PathValue"
    }

    return (Resolve-Path -LiteralPath $PathValue).Path
}

function Get-FileStamp {
    param([string]$PathValue)

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return $null
    }

    return (Get-Item -LiteralPath $PathValue).LastWriteTimeUtc.ToString("o")
}

function Was-FileChanged {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [string]$BeforeStamp
    )

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return $false
    }

    $afterStamp = Get-FileStamp -PathValue $PathValue
    if ($null -eq $BeforeStamp) {
        return $true
    }
    return $afterStamp -ne $BeforeStamp
}

$RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)

if ([string]::IsNullOrWhiteSpace($Line253ValidatorScriptPath)) {
    $Line253ValidatorScriptPath = Join-Path $RepoRoot "scripts\line253_validate_gate.ps1"
}
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot "tallow-search\artifacts\line253"
}
if ([string]::IsNullOrWhiteSpace($SwarmReportPath)) {
    $SwarmReportPath = Join-Path $RepoRoot "tallow-search\artifacts\swarm7\A3_line257.md"
}

$Line253ValidatorScriptPath = Resolve-ExistingFile -PathValue $Line253ValidatorScriptPath -Description "line253 validator script"
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
$SwarmReportPath = [System.IO.Path]::GetFullPath($SwarmReportPath)

Ensure-Directory -PathValue $OutputDir
$swarmReportDir = Split-Path -Parent $SwarmReportPath
Ensure-Directory -PathValue $swarmReportDir

$summaryPath = Join-Path $OutputDir "line253_gate_summary.json"
$rawGatePath = Join-Path $OutputDir "line253_gate_raw.json"
$domainsPath = Join-Path $OutputDir "line253_domains.csv"
$driftPath = Join-Path $OutputDir "extractor_drift_report_latest.json"

$trackedPaths = @(
    $summaryPath,
    $rawGatePath,
    $domainsPath,
    $driftPath,
    $SwarmReportPath
)
$beforeStamps = @{}
foreach ($pathValue in $trackedPaths) {
    $beforeStamps[$pathValue] = Get-FileStamp -PathValue $pathValue
}

$powershellExe = (Get-Command -Name powershell -ErrorAction Stop).Source
$line253Command = "& `"$powershellExe`" -NoProfile -ExecutionPolicy Bypass -File `"$Line253ValidatorScriptPath`" -RepoRoot `"$RepoRoot`" -OutputDir `"$OutputDir`" -SwarmReportPath `"$SwarmReportPath`""
$line253Output = @(
    & $powershellExe -NoProfile -ExecutionPolicy Bypass -File $Line253ValidatorScriptPath -RepoRoot $RepoRoot -OutputDir $OutputDir -SwarmReportPath $SwarmReportPath 2>&1 |
        ForEach-Object { $_.ToString() }
)
$lastExitCodeVar = Get-Variable -Name LASTEXITCODE -Scope Global -ErrorAction SilentlyContinue
$line253Exit = if ($null -eq $lastExitCodeVar -or $null -eq $lastExitCodeVar.Value) { 0 } else { [int]$lastExitCodeVar.Value }
if ($line253Exit -ne 0) {
    throw "line253 validator exited with code $line253Exit"
}

$summaryPath = Resolve-ExistingFile -PathValue $summaryPath -Description "line253 summary artifact"
$rawGatePath = Resolve-ExistingFile -PathValue $rawGatePath -Description "line253 raw gate artifact"
$domainsPath = Resolve-ExistingFile -PathValue $domainsPath -Description "line253 domains artifact"

$summary = Get-Content -LiteralPath $summaryPath -Raw | ConvertFrom-Json

$parsePct = [double]$summary.parse.parse_success_pct
$parseSlaPct = [double]$summary.parse.parse_success_sla_pct
$parseSlaMet = ConvertTo-BoolValue -Value $summary.parse.parse_success_sla_met
$driftSlaMet = ConvertTo-BoolValue -Value $summary.drift.stable_domain_drift_sla_met
$line257GateMet = ConvertTo-BoolValue -Value $summary.line_253_gate_met
$line257Status = if ($line257GateMet) { "PASS" } else { "FAIL" }

$parseStatusLabel = if ($parseSlaMet) { "PASS" } else { "FAIL" }
$driftStatusLabel = if ($driftSlaMet) { "PASS" } else { "FAIL" }
$gateStatusLabel = if ($line257GateMet) { "PASS" } else { "FAIL" }

$changedFiles = New-Object System.Collections.Generic.List[string]

$selfScriptPath = (Resolve-Path -LiteralPath $PSCommandPath).Path
$changedFiles.Add($selfScriptPath) | Out-Null

foreach ($pathValue in $trackedPaths) {
    if (Was-FileChanged -PathValue $pathValue -BeforeStamp $beforeStamps[$pathValue]) {
        $resolved = (Resolve-Path -LiteralPath $pathValue).Path
        if ($changedFiles -notcontains $resolved) {
            $changedFiles.Add($resolved) | Out-Null
        }
    }
}

foreach ($extraPath in @($ExtraChangedFiles)) {
    if ([string]::IsNullOrWhiteSpace($extraPath)) {
        continue
    }
    if (Test-Path -LiteralPath $extraPath -PathType Leaf) {
        $resolved = (Resolve-Path -LiteralPath $extraPath).Path
        if ($changedFiles -notcontains $resolved) {
            $changedFiles.Add($resolved) | Out-Null
        }
    }
}

$snippetLines = @($line253Output | Select-Object -First 12)
if ($snippetLines.Count -eq 0) {
    $snippetLines = @("line253 validator produced no stdout lines")
}

$generatedAtUtc = (Get-Date).ToUniversalTime().ToString("o")
$reportLines = @(
    '# A3 Line 257 Validation Report',
    '',
    '- Checklist line: `257`',
    ('- Generated (UTC): `{0}`' -f $generatedAtUtc),
    '- Requirement: `>=99% parse success on stable domains; drift alert SLA met`',
    '- Gate evidence key: `line253` (`line253_gate_summary.json`)',
    '',
    '## Commands Run',
    '```powershell',
    $line253Command,
    ('$summary = Get-Content -LiteralPath "{0}" -Raw | ConvertFrom-Json' -f $summaryPath),
    '```',
    '',
    '## Validation Output Snippets',
    '```text'
)

$reportLines += $snippetLines
$reportLines += @(
    '```',
    '',
    '## Pass/Fail Metrics',
    ('- Parse success on stable domains: `{0}%` vs SLA `{1}%` -> **{2}**' -f [math]::Round($parsePct, 3), [math]::Round($parseSlaPct, 3), $parseStatusLabel),
    ('- Drift SLA (`stable_domain_drift_sla_met`): `{0}` -> **{1}**' -f $driftSlaMet, $driftStatusLabel),
    ('- Composite line257 gate (`line_253_gate_met`): `{0}` -> **{1}**' -f $line257GateMet, $gateStatusLabel),
    ('- stable_domain_count: `{0}`' -f $summary.parse.stable_domain_count),
    ('- stable_domain_attempts: `{0}`' -f $summary.parse.stable_domain_attempts),
    ('- stable_domain_parse_success_count: `{0}`' -f $summary.parse.stable_domain_parse_success_count),
    ('- drift_report_found: `{0}`' -f $summary.drift.drift_report_found),
    ('- drift_alert_count: `{0}`' -f $summary.drift.drift_alert_count),
    ('- ticket_hook_count: `{0}`' -f $summary.drift.ticket_hook_count),
    ('- ticket_sla_violation_count: `{0}`' -f $summary.drift.ticket_sla_violation_count),
    '',
    '## Evidence Files',
    ('- `{0}`' -f $rawGatePath),
    ('- `{0}`' -f $summaryPath),
    ('- `{0}`' -f $domainsPath)
)

if (Test-Path -LiteralPath $driftPath -PathType Leaf) {
    $reportLines += ('- `{0}`' -f (Resolve-Path -LiteralPath $driftPath).Path)
}

$reportLines += @(
    '',
    '## Changed Files'
)

foreach ($changedFile in $changedFiles) {
    $reportLines += ("- {0}" -f $changedFile)
}

$reportLines | Set-Content -LiteralPath $SwarmReportPath -Encoding UTF8

Write-Host ("line257 gate status: {0}" -f $line257Status)
Write-Host ("parse_success_pct={0}; parse_sla_pct={1}; parse_sla_met={2}" -f [math]::Round($parsePct, 3), [math]::Round($parseSlaPct, 3), $parseSlaMet)
Write-Host ("drift_sla_met={0}; drift_report_found={1}" -f $driftSlaMet, $summary.drift.drift_report_found)
Write-Host ("SUMMARY: {0}" -f $summaryPath)
Write-Host ("REPORT:  {0}" -f $SwarmReportPath)
