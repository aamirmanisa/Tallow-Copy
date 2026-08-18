param(
    [string]$RootDir = "",
    [string]$PacketName = "",
    [switch]$Force
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}

$packageRoot = Join-Path $RootDir "hackthecart\legal\payments-readiness"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "payments-readiness package not found at $packageRoot"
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
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "stripe-account-verification") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "sales-tax-registration") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "pci-saq-a") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $packetRoot "notes") | Out-Null

$baselineFiles = @(
    "STRIPE_ACCOUNT_VERIFICATION_PREREQUISITES.csv",
    "SALES_TAX_REGISTRATION_EVIDENCE.csv",
    "PCI_SAQ_A_CHECKLIST_ARTIFACTS.md"
)

foreach ($fileName in $baselineFiles) {
    $src = Join-Path $packageRoot $fileName
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
        throw "Missing baseline file: $src"
    }
    $dest = Join-Path $packetRoot $fileName
    Copy-Item -LiteralPath $src -Destination $dest -Force
}

$statusPath = Join-Path $packetRoot "PACKET_STATUS.md"
$statusLines = @(
    "# Payments Readiness Packet Status",
    "",
    "- Packet: $PacketName",
    "- Created (UTC): $((Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))",
    "- Source package: hackthecart/legal/payments-readiness",
    "",
    "## Required Work",
    "",
    "- Update Stripe prerequisite tracker rows with status, owner, and evidence paths.",
    "- Update sales tax tracker rows for all nexus jurisdictions.",
    "- Fill PCI SAQ A artifact table and checklist boxes.",
    "- Attach supporting files under packet subfolders.",
    "- Strict gate requires concrete evidence files:",
    "  - Stripe STR-001..STR-008 must be done with existing evidence files.",
    "  - Sales-tax registration-required rows must be resolved with existing evidence files.",
    "  - PCI artifact rows PCI-A-001..PCI-A-012 must be done with existing evidence files.",
    "",
    "## Validation",
    "",
    '```powershell',
    "powershell -File hackthecart/legal/payments-readiness/scripts/validate_payments_readiness_packet.ps1 -PacketPath hackthecart/legal/payments-readiness/instances/$PacketName",
    '```',
    "",
    "For launch-go validation:",
    "",
    '```powershell',
    "powershell -File hackthecart/legal/payments-readiness/scripts/validate_payments_readiness_packet.ps1 -PacketPath hackthecart/legal/payments-readiness/instances/$PacketName -RequireComplete",
    '```'
)
$statusLines | Set-Content -LiteralPath $statusPath -Encoding ascii

$manifest = [ordered]@{
    schema_version    = "hackthecart.payments_readiness_packet.v1"
    packet_name       = $PacketName
    generated_at_utc  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    packet_root       = $packetRoot
    baseline_files    = @($baselineFiles)
    evidence_folders  = @(
        "stripe-account-verification",
        "sales-tax-registration",
        "pci-saq-a",
        "notes"
    )
}

$manifestPath = Join-Path $packetRoot "manifest.json"
$manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $manifestPath -Encoding ascii

$latestPointerPath = Join-Path $packageRoot "LATEST_PACKET.txt"
$relativePacketPath = "hackthecart/legal/payments-readiness/instances/$PacketName"
Set-Content -LiteralPath $latestPointerPath -Value $relativePacketPath -Encoding ascii

Write-Output "packet_path=$relativePacketPath"
Write-Output "manifest_path=hackthecart/legal/payments-readiness/instances/$PacketName/manifest.json"
