param(
    [string]$RootDir = "",
    [string]$EvidencePath = "",
    [switch]$RequireLaunchReady,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}

$validator = Join-Path $RootDir "hackthecart\legal\support-ops\scripts\validate_support_ops_live_evidence.ps1"
if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
    throw "validator script not found: $validator"
}

if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = "hackthecart/legal/support-ops/checks/support_ops_live_check.json"
}
if ([string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $OutputTextPath = "hackthecart/legal/support-ops/checks/support_ops_live_check.txt"
}

$invokeParams = @{
    RootDir        = $RootDir
    OutputJsonPath = $OutputJsonPath
    OutputTextPath = $OutputTextPath
}

if (-not [string]::IsNullOrWhiteSpace($EvidencePath)) {
    $invokeParams["EvidencePath"] = $EvidencePath
}
if ($RequireLaunchReady) {
    $invokeParams["RequireLaunchReady"] = $true
}

& $validator @invokeParams
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

