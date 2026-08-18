param(
    [string]$RootDir = "",
    [string]$PacketName = "",
    [switch]$Force
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}

$packageRoot = Join-Path $RootDir "hackthecart\legal\support-ops"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "support-ops package not found at $packageRoot"
}

if ([string]::IsNullOrWhiteSpace($PacketName)) {
    $PacketName = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
}

$packetDir = Join-Path $packageRoot ("instances\" + $PacketName)
if ((Test-Path -LiteralPath $packetDir) -and -not $Force) {
    throw "packet already exists: $packetDir (use -Force to overwrite)"
}

New-Item -ItemType Directory -Path $packetDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetDir "support") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetDir "aliases") -Force | Out-Null

$templatePath = Join-Path $packageRoot "support_ops_live_evidence.template.json"
if (-not (Test-Path -LiteralPath $templatePath -PathType Leaf)) {
    throw "template file not found: $templatePath"
}

$templateRaw = Get-Content -LiteralPath $templatePath -Raw
$materializedRaw = $templateRaw.Replace("__PACKET__", $PacketName)
$data = $materializedRaw | ConvertFrom-Json

$nowUtc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
$data.generated_at_utc = $nowUtc
$data.coverage.last_daily_check_utc = $nowUtc
$data.support_inbox_monitoring.last_probe_utc = $nowUtc
$data.attestation.prepared_by = if ([string]::IsNullOrWhiteSpace($env:USERNAME)) { "support-ops-owner" } else { $env:USERNAME }
$data.attestation.approved_by = "pending-approver"
$data.attestation.approved_at_utc = $nowUtc

foreach ($aliasRecord in $data.aliases) {
    $aliasRecord.last_probe_utc = $nowUtc
    $aliasRecord.last_ack_test_utc = $nowUtc
}

$jsonTarget = Join-Path $packetDir "support_ops_live_evidence.json"
$data | ConvertTo-Json -Depth 50 | Set-Content -LiteralPath $jsonTarget -Encoding ascii

function New-PlaceholderFile {
    param(
        [string]$RelativePath,
        [string]$Body
    )
    $absolute = Join-Path $RootDir $RelativePath
    $dir = Split-Path -Parent $absolute
    if (-not [string]::IsNullOrWhiteSpace($dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    if (-not (Test-Path -LiteralPath $absolute) -or $Force) {
        $Body | Set-Content -LiteralPath $absolute -Encoding ascii
    }
}

$supportEvidence = $data.support_inbox_monitoring.monitoring_evidence
New-PlaceholderFile -RelativePath $supportEvidence.dashboard_path -Body "Replace with real support dashboard capture/export."
New-PlaceholderFile -RelativePath $supportEvidence.routing_rule_export_path -Body "Replace with support alias routing rule export."
New-PlaceholderFile -RelativePath $supportEvidence.probe_log_path -Body "Replace with support inbox live probe log."

foreach ($aliasRecord in $data.aliases) {
    $alias = $aliasRecord.alias
    $safeAlias = $alias.Replace("@hackthecart.app", "")
    $evidence = $aliasRecord.evidence
    New-PlaceholderFile -RelativePath $evidence.mail_admin_export_path -Body "Replace with mailbox admin export for $alias."
    New-PlaceholderFile -RelativePath $evidence.routing_rule_export_path -Body "Replace with routing rules export for $alias."
    New-PlaceholderFile -RelativePath $evidence.probe_log_path -Body "Replace with live probe log for $alias."
    New-PlaceholderFile -RelativePath $evidence.ticket_ack_log_path -Body "Replace with ticket acknowledgement evidence for $alias."
    New-PlaceholderFile -RelativePath ("hackthecart/legal/support-ops/instances/$PacketName/aliases/$safeAlias-manifest.txt") -Body "owner=<set owner>\nnotes=<fill>"
}

$latestPath = Join-Path $packageRoot "LATEST_PACKET.txt"
$PacketName | Set-Content -LiteralPath $latestPath -Encoding ascii

Write-Host ("[support-ops] bootstrapped packet: " + $PacketName)
Write-Host ("[support-ops] evidence file: " + $jsonTarget)
