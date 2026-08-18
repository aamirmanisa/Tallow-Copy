[CmdletBinding()]
param(
    [string]$ChecklistPath,
    [string]$BasePath,
    [string]$ReportJsonPath
)

$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
if ([string]::IsNullOrWhiteSpace($BasePath)) {
    $BasePath = Split-Path -Parent $scriptRoot
}
if ([string]::IsNullOrWhiteSpace($ChecklistPath)) {
    $ChecklistPath = Join-Path $BasePath "BRAND_IP_CHECKLIST_TRACKER.csv"
}
if ([string]::IsNullOrWhiteSpace($ReportJsonPath)) {
    $ReportJsonPath = Join-Path $BasePath "checks\\brand_ip_validation_report.json"
}

if (-not (Test-Path -LiteralPath $ChecklistPath)) {
    Write-Error "Checklist tracker file not found: $ChecklistPath"
    exit 1
}

$rows = Import-Csv -LiteralPath $ChecklistPath
if (-not $rows -or $rows.Count -eq 0) {
    Write-Error "Checklist tracker is empty: $ChecklistPath"
    exit 1
}

$requiredColumns = @(
    "blocker_id",
    "workstream",
    "task",
    "status",
    "priority",
    "owner",
    "target_date",
    "depends_on",
    "evidence_link",
    "next_action",
    "last_updated",
    "notes"
)

$missingColumns = @()
foreach ($col in $requiredColumns) {
    if (-not ($rows[0].PSObject.Properties.Name -contains $col)) {
        $missingColumns += $col
    }
}

if ($missingColumns.Count -gt 0) {
    Write-Error ("Missing required columns: " + ($missingColumns -join ", "))
    exit 1
}

function IsBlank {
    param([string]$Value)
    return [string]::IsNullOrWhiteSpace($Value)
}

function ParseDate {
    param([string]$Value)
    if (IsBlank $Value) {
        return $null
    }
    try {
        return [DateTime]::ParseExact($Value, "yyyy-MM-dd", [System.Globalization.CultureInfo]::InvariantCulture)
    }
    catch {
        return $null
    }
}

function Get-FileText {
    param([string]$Path)
    try {
        return Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    }
    catch {
        return Get-Content -LiteralPath $Path -Raw
    }
}

function Test-PlaceholderText {
    param(
        [string]$Path,
        [string]$Content
    )

    $issues = @()
    $lowerPath = $Path.ToLowerInvariant()
    $trim = $Content.Trim()

    if ([string]::IsNullOrWhiteSpace($trim)) {
        $issues += "file-is-empty"
    }

    if ($trim -match '(?im)\btemplate\b') {
        $issues += "contains-template-word"
    }
    if ($trim -match '(?im)\bplaceholder\b') {
        $issues += "contains-placeholder-word"
    }
    if ($trim -match '<sha256>') {
        $issues += "contains-sha-placeholder"
    }
    if ($trim -match '(?m)^-\s+[^:]+:\s*$') {
        $issues += "contains-empty-bullet-fields"
    }
    if ($trim -match '(?i)example\.(com|io|net|org|app)') {
        $issues += "contains-example-domain"
    }
    if ($trim -match '(?m)^\|\s*\|\s*\|\s*\|\s*\|\s*\|\s*\|\s*\|') {
        $issues += "contains-empty-table-row"
    }

    if ($lowerPath.EndsWith(".csv")) {
        $lines = $trim -split "`r?`n"
        if ($lines.Count -lt 2) {
            $issues += "csv-missing-data-rows"
        }
    }

    if ($lowerPath.EndsWith(".sha256")) {
        if ($trim -notmatch '^[a-fA-F0-9]{64}\s{2,}.+$') {
            $issues += "invalid-sha256-format"
        }
    }

    if ($lowerPath.EndsWith(".txt") -and $lowerPath -like "*uspto-serial-number*") {
        if ($trim -notmatch '(?i)\bserial\b') {
            $issues += "missing-serial-reference"
        }
        if ($trim -notmatch '\d{7,9}') {
            $issues += "missing-uspto-serial-digits"
        }
    }

    return $issues
}

$allowedStatus = @("open", "in_progress", "blocked", "done", "waived")
$invalidStatusRows = $rows | Where-Object { $allowedStatus -notcontains $_.status }

$expectedIds = @(
    "BRIP-001",
    "BRIP-002",
    "BRIP-003",
    "BRIP-004",
    "BRIP-005",
    "BRIP-006",
    "BRIP-007"
)
$missingIds = $expectedIds | Where-Object { $rows.blocker_id -notcontains $_ }

$duplicates = $rows | Group-Object blocker_id | Where-Object { $_.Count -gt 1 }

$today = (Get-Date).Date
$invalidDates = @()
$overdue = @()
$missingOperational = @()
foreach ($row in $rows) {
    if (IsBlank $row.owner -or IsBlank $row.target_date -or IsBlank $row.next_action -or IsBlank $row.last_updated) {
        $missingOperational += $row
    }

    $targetDate = ParseDate $row.target_date
    $updatedDate = ParseDate $row.last_updated

    if ($null -eq $targetDate -or $null -eq $updatedDate) {
        $invalidDates += $row
    }
    elseif (($row.status -ne "done") -and ($row.status -ne "waived") -and ($targetDate.Date -lt $today)) {
        $overdue += $row
    }
}

$requiredEvidenceMap = @{
    "BRIP-001" = @(
        "evidence/trademark/counsel-clearance-memo.md",
        "evidence/trademark/knockout-search-summary.md"
    )
    "BRIP-002" = @(
        "evidence/uspto/teas-filing-receipt.pdf",
        "evidence/uspto/uspto-serial-number.txt"
    )
    "BRIP-003" = @(
        "evidence/domains/domain-portfolio.csv",
        "evidence/domains/registrar-control-proof.md"
    )
    "BRIP-004" = @(
        "evidence/app-store/apple-developer-account-proof.md"
    )
    "BRIP-005" = @(
        "evidence/app-store/google-play-account-proof.md"
    )
    "BRIP-006" = @(
        "evidence/app-store/name-reservation-proof.md"
    )
    "BRIP-007" = @(
        "evidence/brand/logo-wordmark-finalization.md",
        "evidence/brand/logo-package.sha256"
    )
}

$missingEvidence = @()
$invalidEvidence = @()
$doneWithoutEvidenceLink = @()
$baseResolved = (Resolve-Path -Path $BasePath).Path
$evidenceByBlocker = @{}
$allRequiredPresent = $true

foreach ($row in $rows) {
    $id = $row.blocker_id
    $evidenceByBlocker[$id] = [ordered]@{
        status = "pass"
        required = @()
        present = @()
        missing = @()
        invalid = @()
    }

    if (-not $requiredEvidenceMap.ContainsKey($id)) {
        $missingEvidence += [PSCustomObject]@{
            blocker_id = $id
            required_path = "<required-evidence-map-missing>"
        }
        $evidenceByBlocker[$id].status = "fail"
        $evidenceByBlocker[$id].missing += "<required-evidence-map-missing>"
        $allRequiredPresent = $false
        continue
    }

    foreach ($relativePath in $requiredEvidenceMap[$id]) {
        $evidenceByBlocker[$id].required += $relativePath
        $fullPath = Join-Path $baseResolved $relativePath
        if (-not (Test-Path -LiteralPath $fullPath)) {
            $missingEvidence += [PSCustomObject]@{
                blocker_id = $id
                required_path = $relativePath
            }
            $evidenceByBlocker[$id].status = "fail"
            $evidenceByBlocker[$id].missing += $relativePath
            $allRequiredPresent = $false
            continue
        }

        $evidenceByBlocker[$id].present += $relativePath
        $item = Get-Item -LiteralPath $fullPath
        if ($item.Length -le 0) {
            $invalidEvidence += [PSCustomObject]@{
                blocker_id = $id
                required_path = $relativePath
                reason = "empty-file"
            }
            $evidenceByBlocker[$id].status = "fail"
            $evidenceByBlocker[$id].invalid += ($relativePath + " (empty-file)")
            $allRequiredPresent = $false
            continue
        }

        if ($relativePath.ToLowerInvariant().EndsWith(".pdf") -and $item.Length -lt 1024) {
            $invalidEvidence += [PSCustomObject]@{
                blocker_id = $id
                required_path = $relativePath
                reason = "pdf-too-small"
            }
            $evidenceByBlocker[$id].status = "fail"
            $evidenceByBlocker[$id].invalid += ($relativePath + " (pdf-too-small)")
            $allRequiredPresent = $false
            continue
        }

        if ($relativePath -notmatch '\.pdf$') {
            $content = Get-FileText -Path $fullPath
            $issues = Test-PlaceholderText -Path $fullPath -Content $content
            foreach ($issue in $issues) {
                $invalidEvidence += [PSCustomObject]@{
                    blocker_id = $id
                    required_path = $relativePath
                    reason = $issue
                }
                $evidenceByBlocker[$id].status = "fail"
                $evidenceByBlocker[$id].invalid += ($relativePath + " (" + $issue + ")")
                $allRequiredPresent = $false
            }
        }
    }

    if ($row.status -eq "done" -and (IsBlank $row.evidence_link)) {
        $doneWithoutEvidenceLink += $row
    }
}

foreach ($row in $rows) {
    if ($row.status -eq "done" -and -not (IsBlank $row.evidence_link)) {
        $fullEvidenceLinkPath = Join-Path $baseResolved $row.evidence_link
        if (-not (Test-Path -LiteralPath $fullEvidenceLinkPath)) {
            $invalidEvidence += [PSCustomObject]@{
                blocker_id = $row.blocker_id
                required_path = $row.evidence_link
                reason = "evidence_link_path_missing"
            }
            $evidenceByBlocker[$row.blocker_id].status = "fail"
            $evidenceByBlocker[$row.blocker_id].invalid += ($row.evidence_link + " (evidence_link_path_missing)")
            $allRequiredPresent = $false
        }
    }
}

Write-Host "Strict Brand/IP Evidence Validation"
Write-Host "-----------------------------------"
Write-Host ("Checklist rows: " + $rows.Count)
Write-Host ("Missing expected IDs: " + $missingIds.Count)
Write-Host ("Duplicate IDs: " + $duplicates.Count)
Write-Host ("Rows with invalid status: " + $invalidStatusRows.Count)
Write-Host ("Rows missing operational fields: " + $missingOperational.Count)
Write-Host ("Rows with invalid dates: " + $invalidDates.Count)
Write-Host ("Overdue rows: " + $overdue.Count)
Write-Host ("Missing required evidence files: " + $missingEvidence.Count)
Write-Host ("Invalid evidence files: " + $invalidEvidence.Count)
Write-Host ("Done rows missing evidence_link: " + $doneWithoutEvidenceLink.Count)

if ($missingIds.Count -gt 0) {
    Write-Host ""
    Write-Host "Missing checklist IDs:" 
    $missingIds | ForEach-Object { Write-Host ("- " + $_) }
}

if ($duplicates.Count -gt 0) {
    Write-Host ""
    Write-Host "Duplicate checklist IDs:" 
    $duplicates | ForEach-Object { Write-Host ("- " + $_.Name + " (" + $_.Count + ")") }
}

if ($invalidStatusRows.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows with invalid status:" 
    $invalidStatusRows | Select-Object blocker_id, status | Format-Table -AutoSize
}

if ($missingOperational.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows missing required operational fields:" 
    $missingOperational | Select-Object blocker_id, owner, target_date, next_action, last_updated | Format-Table -AutoSize
}

if ($invalidDates.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows with invalid date format (must be yyyy-MM-dd):" 
    $invalidDates | Select-Object blocker_id, target_date, last_updated | Format-Table -AutoSize
}

if ($overdue.Count -gt 0) {
    Write-Host ""
    Write-Host "Overdue rows:" 
    $overdue | Select-Object blocker_id, owner, target_date, status | Format-Table -AutoSize
}

if ($missingEvidence.Count -gt 0) {
    Write-Host ""
    Write-Host "Missing required evidence files:" 
    $missingEvidence | Sort-Object blocker_id, required_path | Format-Table -AutoSize
}

if ($invalidEvidence.Count -gt 0) {
    Write-Host ""
    Write-Host "Invalid evidence files:"
    $invalidEvidence | Sort-Object blocker_id, required_path, reason | Format-Table -AutoSize
}

if ($doneWithoutEvidenceLink.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows marked done but missing evidence_link:" 
    $doneWithoutEvidenceLink | Select-Object blocker_id, task | Format-Table -AutoSize
}

$hasErrors = ($missingIds.Count -gt 0) -or
             ($duplicates.Count -gt 0) -or
             ($invalidStatusRows.Count -gt 0) -or
             ($missingOperational.Count -gt 0) -or
             ($invalidDates.Count -gt 0) -or
             ($overdue.Count -gt 0) -or
             ($missingEvidence.Count -gt 0) -or
             ($invalidEvidence.Count -gt 0) -or
             ($doneWithoutEvidenceLink.Count -gt 0)

$report = [ordered]@{
    schema = "hackthecart.brand_ip.validation.v2"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    checklist_path = $ChecklistPath
    base_path = $baseResolved
    summary = [ordered]@{
        checklist_rows = $rows.Count
        missing_expected_ids = $missingIds.Count
        duplicate_ids = $duplicates.Count
        invalid_status_rows = $invalidStatusRows.Count
        rows_missing_operational_fields = $missingOperational.Count
        rows_invalid_dates = $invalidDates.Count
        overdue_rows = $overdue.Count
        missing_required_evidence_files = $missingEvidence.Count
        invalid_evidence_files = $invalidEvidence.Count
        done_rows_missing_evidence_link = $doneWithoutEvidenceLink.Count
        all_required_evidence_present = $allRequiredPresent
        validation_passed = (-not $hasErrors)
    }
    blockers = @()
}

foreach ($id in $expectedIds) {
    $entry = $evidenceByBlocker[$id]
    $report.blockers += [ordered]@{
        blocker_id = $id
        status = $entry.status
        required_files = @($entry.required)
        present_files = @($entry.present)
        missing_files = @($entry.missing)
        invalid_files = @($entry.invalid)
    }
}

$reportDir = Split-Path -Parent $ReportJsonPath
if (-not [string]::IsNullOrWhiteSpace($reportDir) -and -not (Test-Path -LiteralPath $reportDir)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}
$report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $ReportJsonPath -Encoding UTF8
Write-Host ("Validation report written: " + $ReportJsonPath)

if ($hasErrors) {
    Write-Error "Strict Brand/IP evidence validation failed."
    exit 1
}

Write-Host ""
Write-Host "Strict Brand/IP evidence validation passed."
exit 0
