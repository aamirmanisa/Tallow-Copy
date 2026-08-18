[CmdletBinding()]
param(
    [string]$BasePath,
    [string]$PacketName
)

$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
if ([string]::IsNullOrWhiteSpace($BasePath)) {
    $BasePath = Split-Path -Parent $scriptRoot
}
if ([string]::IsNullOrWhiteSpace($PacketName)) {
    $PacketName = Get-Date -Format "yyyyMMdd-HHmmss"
}

$baseResolved = Resolve-Path -Path $BasePath
$instancesRoot = Join-Path $baseResolved "instances"
$packetPath = Join-Path $instancesRoot $PacketName
$templateRoot = Join-Path $baseResolved "templates"

New-Item -ItemType Directory -Path $packetPath -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "trademark") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "uspto") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "domains") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "app-store") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "sign-off") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence\\trademark") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence\\uspto") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence\\domains") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence\\app-store") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence\\brand") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $packetPath "evidence\\templates") -Force | Out-Null

Copy-Item -LiteralPath (Join-Path $baseResolved "EXTERNAL_BLOCKERS_TRACKER.csv") -Destination (Join-Path $packetPath "EXTERNAL_BLOCKERS_TRACKER.csv")
Copy-Item -LiteralPath (Join-Path $baseResolved "BRAND_IP_CHECKLIST_TRACKER.csv") -Destination (Join-Path $packetPath "BRAND_IP_CHECKLIST_TRACKER.csv")
Copy-Item -LiteralPath (Join-Path $baseResolved "BLOCKER_STATUS_BOARD.md") -Destination (Join-Path $packetPath "BLOCKER_STATUS_BOARD.md")
Copy-Item -LiteralPath (Join-Path $templateRoot "TRADEMARK_CLEARANCE_TEMPLATE.md") -Destination (Join-Path $packetPath "trademark\TRADEMARK_CLEARANCE.md")
Copy-Item -LiteralPath (Join-Path $templateRoot "USPTO_ITU_FILING_TEMPLATE.md") -Destination (Join-Path $packetPath "uspto\USPTO_ITU_FILING.md")
Copy-Item -LiteralPath (Join-Path $templateRoot "DOMAIN_PORTFOLIO_TEMPLATE.md") -Destination (Join-Path $packetPath "domains\DOMAIN_PORTFOLIO.md")
Copy-Item -LiteralPath (Join-Path $templateRoot "APP_STORE_ACCOUNTS_AND_NAME_RESERVATION_TEMPLATE.md") -Destination (Join-Path $packetPath "app-store\APP_STORE_ACCOUNTS_AND_NAME_RESERVATION.md")
Copy-Item -LiteralPath (Join-Path $templateRoot "SIGN_OFF_COLLECTION_TEMPLATE.md") -Destination (Join-Path $packetPath "sign-off\SIGN_OFF_COLLECTION.md")
Copy-Item -LiteralPath (Join-Path $templateRoot "brand-ip-evidence\\*") -Destination (Join-Path $packetPath "evidence\\templates") -Recurse -Force

$createdUtc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
$manifest = @"
# External Blocker Packet

- Packet: $PacketName
- Created (UTC): $createdUtc
- Owner:
- Target launch date:

## Contents

- EXTERNAL_BLOCKERS_TRACKER.csv
- BRAND_IP_CHECKLIST_TRACKER.csv
- BLOCKER_STATUS_BOARD.md
- trademark/TRADEMARK_CLEARANCE.md
- uspto/USPTO_ITU_FILING.md
- domains/DOMAIN_PORTFOLIO.md
- app-store/APP_STORE_ACCOUNTS_AND_NAME_RESERVATION.md
- sign-off/SIGN_OFF_COLLECTION.md
- evidence/
- evidence/templates/

## First Actions

1. Assign owners and target dates for every `BLOCKER` row in the tracker.
2. Open each workstream template and add concrete next actions.
3. Create required Brand/IP evidence files from `evidence/templates/` at exact paths documented in `legal/external-blockers/evidence/README.md`.
4. Attach evidence artifacts as work completes.
"@

Set-Content -Path (Join-Path $packetPath "README.md") -Value $manifest -Encoding UTF8

Write-Host "Created external blockers packet:"
Write-Host $packetPath
