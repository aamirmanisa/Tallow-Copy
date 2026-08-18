[CmdletBinding()]
param(
    [string]$RootDir = "",
    [string]$PacketName = "",
    [switch]$Force
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}

$packageRoot = Join-Path $RootDir "hackthecart\legal\privacy-ops"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "privacy-ops package not found: $packageRoot"
}

if ([string]::IsNullOrWhiteSpace($PacketName)) {
    $PacketName = (Get-Date).ToUniversalTime().ToString("yyyyMMdd-HHmmss")
}

$instancesRoot = Join-Path $packageRoot "instances"
New-Item -ItemType Directory -Force -Path $instancesRoot | Out-Null

$packetRoot = Join-Path $instancesRoot $PacketName
if ((Test-Path -LiteralPath $packetRoot) -and -not $Force) {
    throw "packet already exists: $packetRoot"
}

if ($Force -and (Test-Path -LiteralPath $packetRoot)) {
    Remove-Item -LiteralPath $packetRoot -Recurse -Force
}

New-Item -ItemType Directory -Force -Path $packetRoot | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "dpa") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "dmca") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "eu-rep") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "evidence") | Out-Null

Copy-Item -LiteralPath (Join-Path $packageRoot "DPA_VENDOR_TRACKER.csv") -Destination (Join-Path $packetRoot "DPA_VENDOR_TRACKER.csv") -Force
Copy-Item -LiteralPath (Join-Path $packageRoot "DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv") -Destination (Join-Path $packetRoot "DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv") -Force
Copy-Item -LiteralPath (Join-Path $packageRoot "EU_REP_APPOINTMENT_TRACKER.csv") -Destination (Join-Path $packetRoot "EU_REP_APPOINTMENT_TRACKER.csv") -Force

Copy-Item -LiteralPath (Join-Path $packageRoot "templates\DPA_EXECUTION_PACKET_TEMPLATE.md") -Destination (Join-Path $packetRoot "dpa\DPA_EXECUTION_PACKET.md") -Force
Copy-Item -LiteralPath (Join-Path $packageRoot "templates\DMCA_REGISTRATION_PACKET_TEMPLATE.md") -Destination (Join-Path $packetRoot "dmca\DMCA_REGISTRATION_PACKET.md") -Force
Copy-Item -LiteralPath (Join-Path $packageRoot "templates\EU_REP_APPOINTMENT_PACKET_TEMPLATE.md") -Destination (Join-Path $packetRoot "eu-rep\EU_REP_APPOINTMENT_PACKET.md") -Force

$relativePacketPath = Join-Path "instances" $PacketName

$statusDoc = @"
# Privacy Ops Packet Status

Packet: $PacketName
Generated UTC: $((Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ"))

## Required Controls

- DMCA-001: DMCA designated agent registration complete
- DPA-001..DPA-006: required vendor DPAs signed
- EUREP-001: EU representative completed or waived per applicability

## Next Steps

1. Update all tracker rows with owner, dates, and next action.
2. Add signed artifacts under evidence/.
3. Run:
   powershell -File hackthecart/legal/privacy-ops/scripts/validate_privacy_ops_packet.ps1 -PacketPath "$relativePacketPath"
4. Run strict gate:
   powershell -File hackthecart/legal/privacy-ops/scripts/validate_privacy_ops_packet.ps1 -PacketPath "$relativePacketPath" -RequireComplete
"@
$statusDoc | Set-Content -LiteralPath (Join-Path $packetRoot "PACKET_STATUS.md") -Encoding ascii

$manifest = [ordered]@{
    schema_version    = "hackthecart.privacy_ops_packet.v1"
    packet_name       = $PacketName
    generated_at_utc  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    packet_root       = $packetRoot
    files             = @(
        "DPA_VENDOR_TRACKER.csv",
        "DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv",
        "EU_REP_APPOINTMENT_TRACKER.csv",
        "dpa/DPA_EXECUTION_PACKET.md",
        "dmca/DMCA_REGISTRATION_PACKET.md",
        "eu-rep/EU_REP_APPOINTMENT_PACKET.md",
        "PACKET_STATUS.md"
    )
}
$manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $packetRoot "manifest.json") -Encoding ascii

$latestPath = Join-Path $packageRoot "LATEST_PACKET.txt"
$relativePacketPath | Set-Content -LiteralPath $latestPath -Encoding ascii

Write-Host "privacy-ops packet created: $packetRoot"
