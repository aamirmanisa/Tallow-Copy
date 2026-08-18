param(
    [string]$RootDir = "",
    [string]$PacketPath = "",
    [switch]$Strict,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}

$validator = Join-Path $RootDir "hackthecart\infra\security-readiness\scripts\validate_security_readiness_packet.ps1"
if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
    throw "validator script not found: $validator"
}

$invokeParams = @{
    RootDir = $RootDir
}

if (-not [string]::IsNullOrWhiteSpace($PacketPath)) {
    $invokeParams["PacketPath"] = $PacketPath
} elseif ($Strict) {
    # In strict mode, prefer the latest real packet under instances/ over the template default.
    $instancesDir = Join-Path $RootDir "hackthecart\infra\security-readiness\instances"
    if (Test-Path -LiteralPath $instancesDir -PathType Container) {
        $latestPacket = Get-ChildItem -LiteralPath $instancesDir -Recurse -File -Filter "security_readiness_packet.json" `
        | Sort-Object -Property LastWriteTimeUtc -Descending `
        | Select-Object -First 1

        if ($null -ne $latestPacket -and -not [string]::IsNullOrWhiteSpace($latestPacket.FullName)) {
            $invokeParams["PacketPath"] = $latestPacket.FullName
        }
    }
}
if ($Strict) {
    $invokeParams["Strict"] = $true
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
