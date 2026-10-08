[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$GateJsonPath = "",
    [string]$ValidationJsonPath = "",
    [string]$ReportPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-DefaultPath {
    param(
        [string]$InputPath,
        [string]$DefaultPath
    )
    if ([string]::IsNullOrWhiteSpace($InputPath)) {
        return $DefaultPath
    }
    return $InputPath
}

function Ensure-ParentDirectory {
    param([string]$Path)
    $parent = Split-Path -Path $Path -Parent
    if (-not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
}

$line275ValidatorPath = Join-Path $RepoRoot "scripts\line275_validate_full_run_slo.ps1"
if (-not (Test-Path -LiteralPath $line275ValidatorPath -PathType Leaf)) {
    throw "Required script not found: $line275ValidatorPath"
}

$defaultGateJsonPath = Join-Path $RepoRoot "artifacts\phase8_evidence\line284_full_run_slo_gate_latest.json"
$defaultValidationJsonPath = Join-Path $RepoRoot "artifacts\phase8_evidence\line284_full_run_slo_validation_latest.json"
$defaultReportPath = Join-Path $RepoRoot "tallow-search\artifacts\swarm7\A5_line284.md"

$GateJsonPath = Resolve-DefaultPath -InputPath $GateJsonPath -DefaultPath $defaultGateJsonPath
$ValidationJsonPath = Resolve-DefaultPath -InputPath $ValidationJsonPath -DefaultPath $defaultValidationJsonPath
$ReportPath = Resolve-DefaultPath -InputPath $ReportPath -DefaultPath $defaultReportPath

Ensure-ParentDirectory -Path $GateJsonPath
Ensure-ParentDirectory -Path $ValidationJsonPath
Ensure-ParentDirectory -Path $ReportPath

& $line275ValidatorPath `
    -RepoRoot $RepoRoot `
    -GateJsonPath $GateJsonPath `
    -ValidationJsonPath $ValidationJsonPath `
    -ReportPath $ReportPath `
    -GateMode "line284"
