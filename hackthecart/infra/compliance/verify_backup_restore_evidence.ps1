param(
    [string]$RootDir = "",
    [string]$WorkflowPath = "",
    [string]$EvidenceReportPath = "",
    [string]$ExpectedArtifactName = "hackthecart-restore-drill-evidence",
    [string]$ExpectedArtifactReportPath = "/tmp/hackthecart_restore_drill_report.json",
    [string]$ExpectedBackupFileName = "hackthecart_restore_drill.dump",
    [int]$MaxReportAgeDays = 30,
    [switch]$SkipWorkflowValidation,
    [string]$OutputJsonPath = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}

if ([string]::IsNullOrWhiteSpace($WorkflowPath)) {
    $WorkflowPath = Join-Path $RootDir ".github\workflows\hackthecart-ci.yml"
}

if ([string]::IsNullOrWhiteSpace($EvidenceReportPath)) {
    $candidates = @(
        $ExpectedArtifactReportPath,
        (Join-Path $RootDir "hackthecart\legal\audit-reports\hackthecart_restore_drill_report.json"),
        (Join-Path $RootDir "hackthecart\legal\audit-reports\latest_restore_drill_report.json")
    )
    foreach ($candidate in $candidates) {
        if (-not [string]::IsNullOrWhiteSpace($candidate) -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            $EvidenceReportPath = (Resolve-Path -LiteralPath $candidate).Path
            break
        }
    }
}

if ([string]::IsNullOrWhiteSpace($EvidenceReportPath)) {
    throw "[backup-restore-evidence] no evidence report path provided/found; pass -EvidenceReportPath explicitly"
}

if (-not (Test-Path -LiteralPath $EvidenceReportPath -PathType Leaf)) {
    throw "[backup-restore-evidence] evidence report not found: $EvidenceReportPath"
}

$failures = New-Object System.Collections.Generic.List[string]

function Add-Failure {
    param([string]$Message)
    $script:failures.Add($Message)
}

function Assert-Condition {
    param(
        [bool]$Condition,
        [string]$FailureMessage
    )
    if (-not $Condition) {
        Add-Failure $FailureMessage
    }
}

function Has-Property {
    param(
        [object]$Object,
        [string]$PropertyName
    )
    if ($null -eq $Object) {
        return $false
    }
    return ($Object.PSObject.Properties.Name -contains $PropertyName)
}

function Is-NonNegativeInteger {
    param([object]$Value)
    if ($null -eq $Value) {
        return $false
    }
    return ([string]$Value) -match '^\d+$'
}

if (-not $SkipWorkflowValidation) {
    if (-not (Test-Path -LiteralPath $WorkflowPath -PathType Leaf)) {
        Add-Failure("workflow file not found: $WorkflowPath")
    } else {
        $workflowContent = Get-Content -LiteralPath $WorkflowPath -Raw
        $requiredWorkflowLiterals = @(
            "backup-restore-drill:",
            "name: Run restore drill",
            "name: Upload restore drill evidence",
            "name: $ExpectedArtifactName",
            "path: $ExpectedArtifactReportPath"
        )
        foreach ($literal in $requiredWorkflowLiterals) {
            if ($workflowContent.IndexOf($literal, [System.StringComparison]::Ordinal) -lt 0) {
                Add-Failure("workflow missing literal '$literal'")
            }
        }
    }
}

$reportRaw = Get-Content -LiteralPath $EvidenceReportPath -Raw
try {
    $report = $reportRaw | ConvertFrom-Json
} catch {
    throw "[backup-restore-evidence] invalid JSON in report '$EvidenceReportPath': $($_.Exception.Message)"
}

$requiredTopLevelFields = @(
    "schema_version",
    "status",
    "drill_timestamp_utc",
    "backup_file",
    "backup_file_name",
    "backup_sha256",
    "backup_size_bytes",
    "manifest_entries",
    "report_file",
    "report_file_name",
    "strict_evidence_mode",
    "source_db_url_provided",
    "source_parity_checked",
    "source_restore_match",
    "ci_conventions",
    "tables"
)

foreach ($field in $requiredTopLevelFields) {
    if (-not (Has-Property -Object $report -PropertyName $field)) {
        Add-Failure("missing top-level field '$field'")
    }
}

if (Has-Property -Object $report -PropertyName "schema_version") {
    Assert-Condition -Condition ($report.schema_version -eq 1) -FailureMessage "schema_version must equal 1"
}

if (Has-Property -Object $report -PropertyName "status") {
    Assert-Condition -Condition ($report.status -eq "pass") -FailureMessage "status must be 'pass'"
}

if (Has-Property -Object $report -PropertyName "drill_timestamp_utc") {
    $timestamp = [string]$report.drill_timestamp_utc
    [DateTimeOffset]$parsed = [DateTimeOffset]::MinValue
    $isTimestampParseable = [DateTimeOffset]::TryParse($timestamp, [ref]$parsed)
    Assert-Condition -Condition $isTimestampParseable -FailureMessage "drill_timestamp_utc is not parseable"
    Assert-Condition -Condition $timestamp.EndsWith("Z") -FailureMessage "drill_timestamp_utc must be UTC (end with 'Z')"
    if ($isTimestampParseable -and $MaxReportAgeDays -gt 0) {
        $age = [DateTimeOffset]::UtcNow - $parsed
        Assert-Condition -Condition ($age.TotalDays -le $MaxReportAgeDays) -FailureMessage "drill_timestamp_utc is older than $MaxReportAgeDays day(s)"
        Assert-Condition -Condition ($age.TotalSeconds -ge 0) -FailureMessage "drill_timestamp_utc is in the future"
    }
}

if (Has-Property -Object $report -PropertyName "backup_sha256") {
    Assert-Condition -Condition (([string]$report.backup_sha256) -match '^[a-f0-9]{64}$') -FailureMessage "backup_sha256 must be 64 lowercase hex chars"
}

if (Has-Property -Object $report -PropertyName "backup_file_name") {
    Assert-Condition -Condition ($report.backup_file_name -eq $ExpectedBackupFileName) -FailureMessage "backup_file_name must equal '$ExpectedBackupFileName'"
}

$expectedReportFileName = ($ExpectedArtifactReportPath -split '[/\\]')[-1]
if (Has-Property -Object $report -PropertyName "report_file_name") {
    Assert-Condition -Condition ($report.report_file_name -eq $expectedReportFileName) -FailureMessage "report_file_name must equal '$expectedReportFileName'"
}

if (Has-Property -Object $report -PropertyName "backup_size_bytes") {
    Assert-Condition -Condition (Is-NonNegativeInteger -Value $report.backup_size_bytes) -FailureMessage "backup_size_bytes must be a non-negative integer"
    if (Is-NonNegativeInteger -Value $report.backup_size_bytes) {
        Assert-Condition -Condition ([int64]$report.backup_size_bytes -gt 0) -FailureMessage "backup_size_bytes must be > 0"
    }
}

if (Has-Property -Object $report -PropertyName "manifest_entries") {
    Assert-Condition -Condition (Is-NonNegativeInteger -Value $report.manifest_entries) -FailureMessage "manifest_entries must be a non-negative integer"
    if (Is-NonNegativeInteger -Value $report.manifest_entries) {
        Assert-Condition -Condition ([int64]$report.manifest_entries -gt 0) -FailureMessage "manifest_entries must be > 0"
    }
}

if (Has-Property -Object $report -PropertyName "ci_conventions") {
    $ci = $report.ci_conventions
    foreach ($prop in @("artifact_name", "artifact_report_path", "backup_filename")) {
        if (-not (Has-Property -Object $ci -PropertyName $prop)) {
            Add-Failure("ci_conventions missing '$prop'")
        }
    }
    if (Has-Property -Object $ci -PropertyName "artifact_name") {
        Assert-Condition -Condition ($ci.artifact_name -eq $ExpectedArtifactName) -FailureMessage "ci_conventions.artifact_name must equal '$ExpectedArtifactName'"
    }
    if (Has-Property -Object $ci -PropertyName "artifact_report_path") {
        Assert-Condition -Condition ($ci.artifact_report_path -eq $ExpectedArtifactReportPath) -FailureMessage "ci_conventions.artifact_report_path must equal '$ExpectedArtifactReportPath'"
    }
    if (Has-Property -Object $ci -PropertyName "backup_filename") {
        Assert-Condition -Condition ($ci.backup_filename -eq $ExpectedBackupFileName) -FailureMessage "ci_conventions.backup_filename must equal '$ExpectedBackupFileName'"
    }
}

$boolFields = @("strict_evidence_mode", "source_db_url_provided", "source_parity_checked")
foreach ($field in $boolFields) {
    if (Has-Property -Object $report -PropertyName $field) {
        $value = $report.$field
        Assert-Condition -Condition (($value -is [bool]) -or (($value -is [string]) -and (($value -eq "true") -or ($value -eq "false")))) -FailureMessage "$field must be boolean"
    }
}

$strictEvidenceMode = $false
if (Has-Property -Object $report -PropertyName "strict_evidence_mode") {
    if ($report.strict_evidence_mode -is [bool]) {
        $strictEvidenceMode = [bool]$report.strict_evidence_mode
    } elseif ($report.strict_evidence_mode -is [string]) {
        $strictEvidenceMode = ([string]$report.strict_evidence_mode).ToLowerInvariant() -eq "true"
    }
    Assert-Condition -Condition $strictEvidenceMode -FailureMessage "strict_evidence_mode must be true"
}

$sourceDbProvided = $false
if (Has-Property -Object $report -PropertyName "source_db_url_provided") {
    if ($report.source_db_url_provided -is [bool]) {
        $sourceDbProvided = [bool]$report.source_db_url_provided
    } elseif ($report.source_db_url_provided -is [string]) {
        $sourceDbProvided = ([string]$report.source_db_url_provided).ToLowerInvariant() -eq "true"
    }
    Assert-Condition -Condition $sourceDbProvided -FailureMessage "source_db_url_provided must be true"
}

$sourceParityChecked = $false
if (Has-Property -Object $report -PropertyName "source_parity_checked") {
    if ($report.source_parity_checked -is [bool]) {
        $sourceParityChecked = [bool]$report.source_parity_checked
    } elseif ($report.source_parity_checked -is [string]) {
        $sourceParityChecked = ([string]$report.source_parity_checked).ToLowerInvariant() -eq "true"
    }
    Assert-Condition -Condition $sourceParityChecked -FailureMessage "source_parity_checked must be true"
}

if (Has-Property -Object $report -PropertyName "source_restore_match") {
    if ($sourceParityChecked) {
        Assert-Condition -Condition ($report.source_restore_match -eq $true) -FailureMessage "source_restore_match must be true when source_parity_checked=true"
    } else {
        Assert-Condition -Condition ($null -eq $report.source_restore_match) -FailureMessage "source_restore_match must be null when source_parity_checked=false"
    }
}

if (Has-Property -Object $report -PropertyName "tables") {
    $tables = $report.tables
    $requiredTables = @("users", "canonical_products", "price_observation")
    foreach ($tableName in $requiredTables) {
        if (-not (Has-Property -Object $tables -PropertyName $tableName)) {
            Add-Failure("tables missing '$tableName'")
            continue
        }
        $entry = $tables.$tableName
        foreach ($field in @("source_count", "restored_count")) {
            if (-not (Has-Property -Object $entry -PropertyName $field)) {
                Add-Failure("tables.$tableName missing '$field'")
            }
        }
        if (Has-Property -Object $entry -PropertyName "restored_count") {
            Assert-Condition -Condition (Is-NonNegativeInteger -Value $entry.restored_count) -FailureMessage "tables.$tableName.restored_count must be non-negative integer"
        }
        if (Has-Property -Object $entry -PropertyName "source_count") {
            if ($sourceParityChecked) {
                Assert-Condition -Condition (Is-NonNegativeInteger -Value $entry.source_count) -FailureMessage "tables.$tableName.source_count must be non-negative integer when source parity is checked"
                if ((Is-NonNegativeInteger -Value $entry.source_count) -and (Is-NonNegativeInteger -Value $entry.restored_count)) {
                    Assert-Condition -Condition ([int64]$entry.source_count -eq [int64]$entry.restored_count) -FailureMessage "tables.$tableName source/restored counts differ"
                }
            } else {
                Assert-Condition -Condition ($null -eq $entry.source_count) -FailureMessage "tables.$tableName.source_count must be null when source parity is not checked"
            }
        }
    }
}

if (Has-Property -Object $report -PropertyName "backup_file") {
    $backupPath = [string]$report.backup_file
    if ([string]::IsNullOrWhiteSpace($backupPath)) {
        Add-Failure("backup_file must be a non-empty file path")
    } elseif (-not (Test-Path -LiteralPath $backupPath -PathType Leaf)) {
        Add-Failure("backup_file path does not exist: $backupPath")
    } else {
        try {
            $backupFileInfo = Get-Item -LiteralPath $backupPath
            if (Has-Property -Object $report -PropertyName "backup_size_bytes" -and (Is-NonNegativeInteger -Value $report.backup_size_bytes)) {
                Assert-Condition -Condition ([int64]$backupFileInfo.Length -eq [int64]$report.backup_size_bytes) -FailureMessage "backup_size_bytes does not match actual file size"
            }
            if (Has-Property -Object $report -PropertyName "backup_sha256") {
                $actualSha = (Get-FileHash -LiteralPath $backupPath -Algorithm SHA256).Hash.ToLowerInvariant()
                Assert-Condition -Condition ($actualSha -eq ([string]$report.backup_sha256)) -FailureMessage "backup_sha256 does not match file hash"
            }
        } catch {
            Add-Failure("failed to validate backup_file hash/size: $($_.Exception.Message)")
        }
    }
}

if (Has-Property -Object $report -PropertyName "report_file") {
    $reportPathValue = [string]$report.report_file
    if ([string]::IsNullOrWhiteSpace($reportPathValue)) {
        Add-Failure("report_file must be a non-empty file path")
    } elseif (-not (Test-Path -LiteralPath $reportPathValue -PathType Leaf)) {
        Add-Failure("report_file path does not exist: $reportPathValue")
    }
}

$result = [ordered]@{
    status = if ($failures.Count -eq 0) { "pass" } else { "fail" }
    checked_at_utc = [DateTime]::UtcNow.ToString("o")
    workflow_path = $WorkflowPath
    evidence_report_path = $EvidenceReportPath
    expected_artifact_name = $ExpectedArtifactName
    expected_artifact_report_path = $ExpectedArtifactReportPath
    expected_backup_file_name = $ExpectedBackupFileName
    failure_count = $failures.Count
    failures = @($failures)
}

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $outDir = Split-Path -Path $OutputJsonPath -Parent
    if (-not [string]::IsNullOrWhiteSpace($outDir)) {
        New-Item -ItemType Directory -Path $outDir -Force | Out-Null
    }
    ($result | ConvertTo-Json -Depth 20) | Set-Content -LiteralPath $OutputJsonPath
}

if ($failures.Count -gt 0) {
    Write-Host "[backup-restore-evidence] failed: $($failures.Count) issue(s)"
    foreach ($failure in $failures) {
        Write-Host " - $failure"
    }
    exit 1
}

Write-Host "[backup-restore-evidence] OK: evidence report + CI convention checks passed"
