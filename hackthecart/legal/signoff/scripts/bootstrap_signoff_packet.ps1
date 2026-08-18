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

$packageRoot = Join-Path $RootDir "hackthecart\legal\signoff"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "signoff package not found: $packageRoot"
}

if ([string]::IsNullOrWhiteSpace($PacketName)) {
    $PacketName = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
}

$instancesRoot = Join-Path $packageRoot "instances"
New-Item -ItemType Directory -Path $instancesRoot -Force | Out-Null

$packetPath = Join-Path $instancesRoot $PacketName
if (Test-Path -LiteralPath $packetPath) {
    if (-not $Force) {
        throw "packet already exists: $packetPath (use -Force to replace)"
    }

    $resolvedInstancesRoot = (Resolve-Path -LiteralPath $instancesRoot).Path
    $resolvedPacketPath = [System.IO.Path]::GetFullPath($packetPath)
    if (-not $resolvedPacketPath.StartsWith($resolvedInstancesRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "refusing to delete path outside instances root: $resolvedPacketPath"
    }

    Remove-Item -LiteralPath $packetPath -Recurse -Force
}

New-Item -ItemType Directory -Path $packetPath -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "artifacts\legal-counsel") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "artifacts\cto") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "artifacts\founder") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "artifacts\ftc") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "notes") -Force | Out-Null

Copy-Item -LiteralPath (Join-Path $packageRoot "SIGNOFF_TRACKER.csv") -Destination (Join-Path $packetPath "SIGNOFF_TRACKER.csv")
Copy-Item -LiteralPath (Join-Path $packageRoot "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md") -Destination (Join-Path $packetPath "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md")
Copy-Item -LiteralPath (Join-Path $packageRoot "templates\LEGAL_COUNSEL_SIGNOFF_TEMPLATE.md") -Destination (Join-Path $packetPath "artifacts\legal-counsel\LEGAL_COUNSEL_SIGNOFF.md")
Copy-Item -LiteralPath (Join-Path $packageRoot "templates\CTO_SIGNOFF_TEMPLATE.md") -Destination (Join-Path $packetPath "artifacts\cto\CTO_SIGNOFF.md")
Copy-Item -LiteralPath (Join-Path $packageRoot "templates\FOUNDER_SIGNOFF_TEMPLATE.md") -Destination (Join-Path $packetPath "artifacts\founder\FOUNDER_SIGNOFF.md")
Copy-Item -LiteralPath (Join-Path $packageRoot "templates\FTC_LAUNCH_ANNOUNCEMENT_REVIEW_TEMPLATE.md") -Destination (Join-Path $packetPath "artifacts\ftc\FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md")

$manifest = [ordered]@{
    schema_version = "hackthecart.signoff_packet.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    packet_name = $PacketName
    packet_path = $packetPath
    required_items = @("SIG-LEGAL", "SIG-CTO", "SIG-FOUNDER", "SIG-FTC")
}
$manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $packetPath "manifest.json") -Encoding ascii

$status = @"
# Sign-Off Packet Status

- Packet name: $PacketName
- Created at (UTC): $((Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ"))
- Owner: assign in tracker

## Required Completion Targets

- Legal counsel sign-off: SIGNOFF_TRACKER.csv row SIG-LEGAL -> done
- CTO sign-off: SIGNOFF_TRACKER.csv row SIG-CTO -> done
- Founder sign-off: SIGNOFF_TRACKER.csv row SIG-FOUNDER -> done
- FTC launch announcement review: SIGNOFF_TRACKER.csv row SIG-FTC -> done

## Validation

Informational:
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_signoff_readiness.ps1 -RootDir . -PacketPath "$packetPath"

Strict launch gate:
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_signoff_readiness.ps1 -RootDir . -PacketPath "$packetPath" -RequireComplete
"@
$status | Set-Content -LiteralPath (Join-Path $packetPath "PACKET_STATUS.md") -Encoding ascii

$latestPointer = Join-Path $packageRoot "LATEST_PACKET.txt"
("instances/" + $PacketName) | Set-Content -LiteralPath $latestPointer -Encoding ascii

Write-Host "Created signoff packet: $packetPath"
