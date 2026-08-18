param(
    [string]$RootDir = "",
    [string]$ReportPath = "",
    [switch]$RequireChecklistPass,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}
if ([string]::IsNullOrWhiteSpace($ReportPath)) {
    $ReportPath = Join-Path $RootDir "hackthecart\legal\audit-reports\private-secret\latest_private_secret_compile_audit.json"
}

$failures = New-Object System.Collections.Generic.List[string]

function Add-Failure {
    param([string]$Message)
    $script:failures.Add($Message)
}

if (-not (Test-Path -LiteralPath $ReportPath -PathType Leaf)) {
    Add-Failure("missing report: $ReportPath")
}

$report = $null
if ($failures.Count -eq 0) {
    try {
        $report = Get-Content -LiteralPath $ReportPath -Raw | ConvertFrom-Json
    } catch {
        Add-Failure("invalid JSON in report '$ReportPath': $($_.Exception.Message)")
    }
}

$checklistPass = $false
$blockerCount = $null
$filesScanned = $null

if ($null -ne $report) {
    if (-not ($report.PSObject.Properties.Name -contains "totals")) {
        Add-Failure("report missing 'totals'")
    } else {
        if (-not ($report.totals.PSObject.Properties.Name -contains "checklist_pass")) {
            Add-Failure("report totals missing 'checklist_pass'")
        } else {
            $checklistPass = [bool]$report.totals.checklist_pass
        }
        if (-not ($report.totals.PSObject.Properties.Name -contains "checklist_blockers")) {
            Add-Failure("report totals missing 'checklist_blockers'")
        } else {
            $blockerCount = [int]$report.totals.checklist_blockers
        }
        if (-not ($report.totals.PSObject.Properties.Name -contains "tl_files_scanned")) {
            Add-Failure("report totals missing 'tl_files_scanned'")
        } else {
            $filesScanned = [int]$report.totals.tl_files_scanned
        }
    }
}

if ($RequireChecklistPass -and -not $checklistPass) {
    Add-Failure("checklist_pass=false for private/secret compile audit")
}

$result = [ordered]@{
    schema_version = "hackthecart.private_secret_audit_verification.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    require_checklist_pass = [bool]$RequireChecklistPass
    report_path = $ReportPath
    files_scanned = $filesScanned
    checklist_pass = $checklistPass
    checklist_blockers = $blockerCount
    status = if ($failures.Count -eq 0) { "PASS" } else { "FAIL" }
    summary = [ordered]@{
        errors = $failures.Count
    }
    findings = @($failures | ForEach-Object {
        [ordered]@{
            severity = "error"
            message = $_
        }
    })
}

$json = $result | ConvertTo-Json -Depth 10

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $dir = Split-Path -Parent $OutputJsonPath
    if (-not [string]::IsNullOrWhiteSpace($dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    $json | Set-Content -LiteralPath $OutputJsonPath -Encoding ascii
}

if (-not [string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $dir = Split-Path -Parent $OutputTextPath
    if (-not [string]::IsNullOrWhiteSpace($dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    $lines = @()
    $lines += "[private-secret-report] status: $($result.status)"
    $lines += "[private-secret-report] report: $ReportPath"
    if ($null -ne $filesScanned) { $lines += "[private-secret-report] files_scanned: $filesScanned" }
    if ($null -ne $blockerCount) { $lines += "[private-secret-report] checklist_blockers: $blockerCount" }
    if ($failures.Count -gt 0) {
        $lines += "[private-secret-report] failures:"
        $lines += $failures | ForEach-Object { " - $_" }
    }
    $lines -join [Environment]::NewLine | Set-Content -LiteralPath $OutputTextPath -Encoding ascii
}

Write-Output $json
if ($failures.Count -gt 0) {
    exit 1
}

