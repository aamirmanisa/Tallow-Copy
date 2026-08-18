param(
    [string]$RootDir = "",
    [string]$PacketPath = "",
    [switch]$RequireComplete,
    [string]$OutputJsonPath = "hackthecart/legal/insurance/checks/insurance_readiness_local.json",
    [string]$OutputTextPath = "hackthecart/legal/insurance/checks/insurance_readiness_local.txt"
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}

$validator = Join-Path $RootDir "hackthecart\legal\insurance\scripts\validate_insurance_readiness_packet.ps1"
if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
    throw "validator script not found: $validator"
}

$invokeParams = @{
    RootDir = $RootDir
}

if (-not [string]::IsNullOrWhiteSpace($PacketPath)) {
    $invokeParams["PacketPath"] = $PacketPath
}
if ($RequireComplete) {
    $invokeParams["RequireComplete"] = $true
}
if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $invokeParams["OutputJsonPath"] = $OutputJsonPath
}
if (-not [string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $invokeParams["OutputTextPath"] = $OutputTextPath
}

& $validator @invokeParams
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
