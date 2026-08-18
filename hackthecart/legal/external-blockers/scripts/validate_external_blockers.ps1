[CmdletBinding()]
param(
    [string]$TrackerPath,
    [switch]$FailOnOpenBlockers
)

$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
if ([string]::IsNullOrWhiteSpace($TrackerPath)) {
    $TrackerPath = Join-Path (Split-Path -Parent $scriptRoot) "EXTERNAL_BLOCKERS_TRACKER.csv"
}

if (-not (Test-Path -LiteralPath $TrackerPath)) {
    Write-Error "Tracker file not found: $TrackerPath"
    exit 1
}

$rows = Import-Csv -LiteralPath $TrackerPath
if (-not $rows -or $rows.Count -eq 0) {
    Write-Error "Tracker is empty: $TrackerPath"
    exit 1
}

$required = @(
    "blocker_id",
    "workstream",
    "task",
    "status",
    "priority",
    "owner",
    "target_date",
    "next_action",
    "last_updated"
)

$missingColumns = @()
foreach ($col in $required) {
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

function ParseTrackerDate {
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

$allowedStatuses = @("open", "in_progress", "blocked", "done", "waived")
$invalidStatuses = $rows | Where-Object { $allowedStatuses -notcontains $_.status }

$missingCoreFields = $rows | Where-Object {
    (IsBlank $_.owner) -or
    (IsBlank $_.target_date) -or
    (IsBlank $_.next_action) -or
    (IsBlank $_.last_updated)
}

$doneWithoutEvidence = $rows | Where-Object {
    ($_.status -eq "done") -and (IsBlank $_.evidence_link)
}

$blockersOpen = $rows | Where-Object {
    ($_.priority -eq "BLOCKER") -and ($_.status -ne "done") -and ($_.status -ne "waived")
}

$today = Get-Date
$overdue = $rows | Where-Object {
    $dt = ParseTrackerDate $_.target_date
    if ($null -ne $dt) {
        return ($dt.Date -lt $today.Date) -and ($_.status -ne "done") -and ($_.status -ne "waived")
    }
    return $true
}

Write-Host "Validation summary"
Write-Host "------------------"
Write-Host ("Total rows: " + $rows.Count)
Write-Host ("Open BLOCKER rows: " + $blockersOpen.Count)
Write-Host ("Overdue rows: " + $overdue.Count)

if ($invalidStatuses.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows with invalid status:"
    $invalidStatuses | Select-Object blocker_id, status | Format-Table -AutoSize
}

if ($missingCoreFields.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows missing required operational fields:"
    $missingCoreFields | Select-Object blocker_id, owner, target_date, next_action, last_updated | Format-Table -AutoSize
}

if ($doneWithoutEvidence.Count -gt 0) {
    Write-Host ""
    Write-Host "Rows marked done but missing evidence_link:"
    $doneWithoutEvidence | Select-Object blocker_id, workstream, task | Format-Table -AutoSize
}

if ($blockersOpen.Count -gt 0) {
    Write-Host ""
    if ($FailOnOpenBlockers) {
        Write-Host "Open external BLOCKERS (failure mode enabled):"
    }
    else {
        Write-Host "Open external BLOCKERS (informational):"
    }
    $blockersOpen | Select-Object blocker_id, workstream, owner, target_date, status, next_action | Format-Table -AutoSize
}

if ($overdue.Count -gt 0) {
    Write-Host ""
    Write-Host "Overdue rows:"
    $overdue | Select-Object blocker_id, owner, target_date, status | Format-Table -AutoSize
}

$hasErrors = ($invalidStatuses.Count -gt 0) -or ($missingCoreFields.Count -gt 0) -or ($doneWithoutEvidence.Count -gt 0) -or ($overdue.Count -gt 0)
if ($FailOnOpenBlockers -and $blockersOpen.Count -gt 0) {
    $hasErrors = $true
}
if ($hasErrors) {
    Write-Error "External blocker validation failed."
    exit 1
}

Write-Host ""
Write-Host "External blocker validation passed."
exit 0
