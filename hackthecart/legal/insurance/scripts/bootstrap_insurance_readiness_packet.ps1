param(
    [string]$RootDir = "",
    [string]$PacketName = "",
    [switch]$Force
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}

$packageRoot = Join-Path $RootDir "hackthecart\legal\insurance"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "insurance package not found at $packageRoot"
}

if ([string]::IsNullOrWhiteSpace($PacketName)) {
    $PacketName = (Get-Date).ToUniversalTime().ToString("yyyyMMdd-HHmmss")
}

$instancesRoot = Join-Path $packageRoot "instances"
$packetRoot = Join-Path $instancesRoot $PacketName
if ((Test-Path -LiteralPath $packetRoot) -and -not $Force) {
    throw "Packet already exists: $packetRoot. Re-run with -Force to overwrite."
}

New-Item -ItemType Directory -Force -Path $packetRoot | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "general-liability") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "cyber-liability") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "eo-liability") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "broker-notes") | Out-Null

$baselineFiles = @(
    "INSURANCE_COVERAGE_TRACKER.csv",
    "INSURANCE_LIMITS_REQUIREMENTS.csv",
    "CLAIMS_CONTACTS_AND_NOTICES.md"
)

foreach ($fileName in $baselineFiles) {
    $src = Join-Path $packageRoot $fileName
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
        throw "Missing baseline file: $src"
    }
    $dest = Join-Path $packetRoot $fileName
    Copy-Item -LiteralPath $src -Destination $dest -Force
}

$templateFiles = @(
    "GENERAL_LIABILITY_EVIDENCE_TEMPLATE.md",
    "CYBER_LIABILITY_EVIDENCE_TEMPLATE.md",
    "ERRORS_AND_OMISSIONS_EVIDENCE_TEMPLATE.md"
)
$templateDestRoot = Join-Path $packetRoot "templates"
New-Item -ItemType Directory -Force -Path $templateDestRoot | Out-Null
foreach ($templateFile in $templateFiles) {
    $src = Join-Path $packageRoot "templates\$templateFile"
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
        throw "Missing template file: $src"
    }
    Copy-Item -LiteralPath $src -Destination (Join-Path $templateDestRoot $templateFile) -Force
}

$statusPath = Join-Path $packetRoot "PACKET_STATUS.md"
$statusLines = @(
    "# Insurance Readiness Packet Status",
    "",
    "- Packet: $PacketName",
    "- Created (UTC): $((Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))",
    "- Source package: hackthecart/legal/insurance",
    "",
    "## Required Work",
    "",
    "- Update insurance coverage tracker rows with status, owner, and evidence paths.",
    "- Validate policy limits tracker rows.",
    "- Fill claims contacts and notices table.",
    "- Attach policy artifacts under packet subfolders.",
    "",
    "## Validation",
    "",
    '```powershell',
    "powershell -File hackthecart/legal/insurance/scripts/validate_insurance_readiness_packet.ps1 -PacketPath hackthecart/legal/insurance/instances/$PacketName",
    '```',
    "",
    "For launch-go validation:",
    "",
    '```powershell',
    "powershell -File hackthecart/legal/insurance/scripts/validate_insurance_readiness_packet.ps1 -PacketPath hackthecart/legal/insurance/instances/$PacketName -RequireComplete",
    '```'
)
$statusLines | Set-Content -LiteralPath $statusPath -Encoding ascii

$manifest = [ordered]@{
    schema_version    = "hackthecart.insurance_readiness_packet.v1"
    packet_name       = $PacketName
    generated_at_utc  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    packet_root       = $packetRoot
    baseline_files    = @($baselineFiles)
    template_files    = @($templateFiles)
    evidence_folders  = @(
        "general-liability",
        "cyber-liability",
        "eo-liability",
        "broker-notes"
    )
}

$manifestPath = Join-Path $packetRoot "manifest.json"
$manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $manifestPath -Encoding ascii

$latestPointerPath = Join-Path $packageRoot "LATEST_PACKET.txt"
$relativePacketPath = "hackthecart/legal/insurance/instances/$PacketName"
Set-Content -LiteralPath $latestPointerPath -Value $relativePacketPath -Encoding ascii

Write-Output "packet_path=$relativePacketPath"
Write-Output "manifest_path=hackthecart/legal/insurance/instances/$PacketName/manifest.json"
