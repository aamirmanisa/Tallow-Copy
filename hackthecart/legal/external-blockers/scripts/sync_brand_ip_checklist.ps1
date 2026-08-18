[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$ChecklistPath = "",
    [string]$BasePath = "",
    [string]$ValidationReportPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$scriptRoot = if ([string]::IsNullOrWhiteSpace($PSScriptRoot)) {
    Split-Path -Parent $MyInvocation.MyCommand.Path
} else {
    $PSScriptRoot
}

if ([string]::IsNullOrWhiteSpace($BasePath)) {
    $BasePath = Split-Path -Parent $scriptRoot
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $externalBlockersDir = [System.IO.Path]::GetFullPath($BasePath)
    $legalDir = Split-Path -Parent $externalBlockersDir
    $RepoRoot = Split-Path -Parent $legalDir
}

if ([string]::IsNullOrWhiteSpace($ChecklistPath)) {
    $ChecklistPath = Join-Path $RepoRoot "legal\\LAUNCH_CHECKLIST.md"
}

if ([string]::IsNullOrWhiteSpace($ValidationReportPath)) {
    $ValidationReportPath = Join-Path $RepoRoot "legal\\launch-evidence\\generated\\brand-ip\\latest_brand_ip_validation.json"
}

$validatorPath = Join-Path $scriptRoot "validate_brand_ip_evidence.ps1"
if (-not (Test-Path -LiteralPath $validatorPath)) {
    throw "Validator script not found: $validatorPath"
}
if (-not (Test-Path -LiteralPath $ChecklistPath)) {
    throw "Checklist not found: $ChecklistPath"
}

& powershell -ExecutionPolicy Bypass -File $validatorPath -BasePath $BasePath -ReportJsonPath $ValidationReportPath | Out-Host
$validatorExit = $LASTEXITCODE
if ($validatorExit -ne 0) {
    Write-Host ("Brand/IP validator exited with non-zero status: " + $validatorExit + ". Checklist sync will still apply fail-safe unchecked states.")
}

if (-not (Test-Path -LiteralPath $ValidationReportPath)) {
    throw "Validation report not found: $ValidationReportPath"
}

$report = Get-Content -LiteralPath $ValidationReportPath -Raw | ConvertFrom-Json
$blockerState = @{}
foreach ($blocker in @($report.blockers)) {
    $blockerState[$blocker.blocker_id] = $blocker.status
}

function ShouldCheck {
    param([string[]]$Ids)
    foreach ($id in $Ids) {
        if (-not $blockerState.ContainsKey($id)) { return $false }
        if ($blockerState[$id] -ne "pass") { return $false }
    }
    return $true
}

$lineRules = @(
    @{ pattern = '(?m)^- \[[ xX]\] \*\*BLOCKER\*\* Trademark cleared by licensed attorney \(see \[TRADEMARK_SEARCH\.md\]\(TRADEMARK_SEARCH\.md\)\)\s*$'; ids = @("BRIP-001") },
    @{ pattern = '(?m)^- \[[ xX]\] USPTO ITU application filed in Class 42\s*$'; ids = @("BRIP-002") },
    @{ pattern = '(?m)^- \[[ xX]\] Domain registered \(e\.g\., hackthecart\.app or chosen alternative\)\s*$'; ids = @("BRIP-003") },
    @{ pattern = '(?m)^- \[[ xX]\] Defensive domains registered \(\.com, \.io, common typos\)\s*$'; ids = @("BRIP-003") },
    @{ pattern = '(?m)^- \[[ xX]\] iOS and Google Play developer accounts created\s*$'; ids = @("BRIP-004", "BRIP-005") },
    @{ pattern = '(?m)^- \[[ xX]\] App store name reserved\s*$'; ids = @("BRIP-006") },
    @{ pattern = '(?m)^- \[[ xX]\] Logo and wordmark finalized\s*$'; ids = @("BRIP-007") }
)

$content = Get-Content -LiteralPath $ChecklistPath -Raw

foreach ($rule in $lineRules) {
    $targetMark = if (ShouldCheck -Ids $rule.ids) { "x" } else { " " }
    $content = [Regex]::Replace(
        $content,
        $rule.pattern,
        { param($m)
            return ($m.Value -replace '^- \[[ xX]\]', "- [$targetMark]")
        }
    )
}

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($ChecklistPath, $content, $utf8NoBom)

$checkedCount = 0
foreach ($rule in $lineRules) {
    if (ShouldCheck -Ids $rule.ids) { $checkedCount++ }
}

Write-Host ("Checklist synced: " + $ChecklistPath)
Write-Host ("Brand/IP lines checked: " + $checkedCount + " / " + $lineRules.Count)
Write-Host ("Validation report used: " + $ValidationReportPath)
