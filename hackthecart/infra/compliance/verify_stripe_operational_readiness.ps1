param(
    [string]$RootDir = "",
    [string]$PacketPath = "",
    [switch]$RequireComplete,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}

$validator = Join-Path $RootDir "hackthecart\legal\payments-readiness\scripts\validate_payments_readiness_packet.ps1"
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
