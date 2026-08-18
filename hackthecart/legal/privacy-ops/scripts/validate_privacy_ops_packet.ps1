param(
    [string]$RootDir = "",
    [string]$PacketPath = "",
    [switch]$RequireComplete,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

$ErrorActionPreference = "Stop"

function Add-Finding {
    param(
        [string]$Category,
        [string]$Severity,
        [string]$Item,
        [string]$Message
    )
    $script:Findings.Add([pscustomobject]@{
            category = $Category
            severity = $Severity
            item     = $Item
            message  = $Message
        }) | Out-Null
}

function Resolve-InputPath {
    param(
        [string]$BasePath,
        [string]$InputPath
    )

    if ([string]::IsNullOrWhiteSpace($InputPath)) {
        return $BasePath
    }

    if ([System.IO.Path]::IsPathRooted($InputPath)) {
        return (Resolve-Path -LiteralPath $InputPath).Path
    }

    $candidate = Join-Path $BasePath $InputPath
    if (Test-Path -LiteralPath $candidate) {
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    $fromRoot = Join-Path $script:RepoRoot $InputPath
    if (Test-Path -LiteralPath $fromRoot) {
        return (Resolve-Path -LiteralPath $fromRoot).Path
    }

    throw "Path not found: $InputPath"
}

function Test-HasColumns {
    param(
        [string[]]$RequiredColumns,
        [object[]]$Rows,
        [string]$Category,
        [string]$Item
    )

    if ($Rows.Count -eq 0) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "no rows found"
        return
    }

    $actual = @($Rows[0].PSObject.Properties.Name)
    foreach ($column in $RequiredColumns) {
        if ($actual -notcontains $column) {
            Add-Finding -Category $Category -Severity "error" -Item $Item -Message "missing required column '$column'"
        }
    }
}

function Is-ValidDateValue {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }
    [datetime]$parsed = [datetime]::MinValue
    return [datetime]::TryParse($Value, [ref]$parsed)
}

function Test-EvidenceRef {
    param(
        [string]$Value,
        [string]$Category,
        [string]$Item
    )

    $raw = [string]$Value
    if ([string]::IsNullOrWhiteSpace($raw)) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence_path is required"
        return
    }

    $evidence = $raw.Trim()
    if ($evidence -match "(?i)^(todo|tbd|pending|n/a)$") {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence_path uses placeholder value '$evidence'"
        return
    }

    if ($evidence -match "^(https?)://") {
        return
    }

    $candidate = if ([System.IO.Path]::IsPathRooted($evidence)) {
        $evidence
    } else {
        Join-Path $script:RepoRoot $evidence
    }

    if (-not (Test-Path -LiteralPath $candidate)) {
        Add-Finding -Category $Category -Severity "warning" -Item $Item -Message "evidence path does not exist: $evidence"
    }
}

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}
$script:RepoRoot = $RootDir
$script:Findings = New-Object System.Collections.Generic.List[object]

$packageRoot = Join-Path $RootDir "hackthecart\legal\privacy-ops"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "privacy-ops package not found at $packageRoot"
}

$targetRoot = Resolve-InputPath -BasePath $packageRoot -InputPath $PacketPath

$requiredFiles = [ordered]@{
    dpa   = "DPA_VENDOR_TRACKER.csv"
    dmca  = "DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv"
    eurep = "EU_REP_APPOINTMENT_TRACKER.csv"
}

$resolvedFiles = @{}
foreach ($key in $requiredFiles.Keys) {
    $fullPath = Join-Path $targetRoot $requiredFiles[$key]
    $resolvedFiles[$key] = $fullPath
    if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) {
        Add-Finding -Category "package" -Severity "error" -Item $requiredFiles[$key] -Message "required file is missing"
    }
}

$allowedStatuses = @("open", "in_progress", "blocked", "done", "waived")

if (Test-Path -LiteralPath $resolvedFiles["dpa"] -PathType Leaf) {
    $dpaRows = @(Import-Csv -LiteralPath $resolvedFiles["dpa"])
    $dpaColumns = @(
        "control_id",
        "processor_id",
        "processor_name",
        "dpa_required",
        "status",
        "owner",
        "target_signature_date",
        "signed_date",
        "counterparty_legal_entity",
        "counterparty_signer",
        "evidence_path",
        "last_review_utc",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $dpaColumns -Rows $dpaRows -Category "dpa" -Item "DPA_VENDOR_TRACKER.csv"

    $requiredProcessors = @(
        "stripe",
        "cloudflare",
        "resend",
        "postgres-host",
        "backblaze-b2",
        "plausible"
    )

    $seen = @{}
    foreach ($row in $dpaRows) {
        $controlId = ([string]$row.control_id).Trim()
        $processorId = ([string]$row.processor_id).Trim().ToLowerInvariant()
        $requiredFlag = ([string]$row.dpa_required).Trim().ToLowerInvariant()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $targetDate = ([string]$row.target_signature_date).Trim()
        $signedDate = ([string]$row.signed_date).Trim()
        $legalEntity = ([string]$row.counterparty_legal_entity).Trim()
        $signer = ([string]$row.counterparty_signer).Trim()
        $evidence = ([string]$row.evidence_path).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()

        if ([string]::IsNullOrWhiteSpace($controlId)) {
            Add-Finding -Category "dpa" -Severity "error" -Item "<missing-control-id>" -Message "control_id is required"
        }
        if ([string]::IsNullOrWhiteSpace($processorId)) {
            Add-Finding -Category "dpa" -Severity "error" -Item $controlId -Message "processor_id is required"
            continue
        }
        if ($seen.ContainsKey($processorId)) {
            Add-Finding -Category "dpa" -Severity "warning" -Item $processorId -Message "duplicate processor row"
        }
        $seen[$processorId] = $true

        if ($requiredFlag -ne "yes") {
            Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "dpa_required must be 'yes' for required vendor rows"
        }

        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "invalid status '$status'"
        }
        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "owner is required"
        }
        if (-not (Is-ValidDateValue -Value $targetDate)) {
            Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "target_signature_date is required and must be a valid date"
        }

        if ($status -eq "done") {
            if (-not (Is-ValidDateValue -Value $signedDate)) {
                Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "done rows require signed_date"
            }
            if ([string]::IsNullOrWhiteSpace($legalEntity)) {
                Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "done rows require counterparty_legal_entity"
            }
            if ([string]::IsNullOrWhiteSpace($signer)) {
                Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "done rows require counterparty_signer"
            }
            Test-EvidenceRef -Value $evidence -Category "dpa" -Item $processorId
        }

        if ($status -in @("open", "in_progress", "blocked")) {
            if ([string]::IsNullOrWhiteSpace($nextAction)) {
                Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "open/in_progress/blocked rows require next_action"
            }
        }

        if ($status -eq "waived") {
            if ([string]::IsNullOrWhiteSpace($notes)) {
                Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "waived rows require notes"
            }
            Test-EvidenceRef -Value $evidence -Category "dpa" -Item $processorId
        }

        if ($RequireComplete -and $status -ne "done") {
            Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "not launch-ready (status=$status)"
        }
    }

    foreach ($processorId in $requiredProcessors) {
        if (-not $seen.ContainsKey($processorId)) {
            Add-Finding -Category "dpa" -Severity "error" -Item $processorId -Message "required vendor row missing"
        }
    }
}

if (Test-Path -LiteralPath $resolvedFiles["dmca"] -PathType Leaf) {
    $dmcaRows = @(Import-Csv -LiteralPath $resolvedFiles["dmca"])
    $dmcaColumns = @(
        "control_id",
        "status",
        "owner",
        "target_registration_date",
        "registration_number",
        "registration_effective_date",
        "renewal_due_date",
        "evidence_path",
        "last_review_utc",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $dmcaColumns -Rows $dmcaRows -Category "dmca" -Item "DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv"

    if ($dmcaRows.Count -ne 1) {
        Add-Finding -Category "dmca" -Severity "error" -Item "DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv" -Message "must contain exactly one row (DMCA-001)"
    }

    foreach ($row in $dmcaRows) {
        $controlId = ([string]$row.control_id).Trim()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $targetDate = ([string]$row.target_registration_date).Trim()
        $registrationNumber = ([string]$row.registration_number).Trim()
        $registrationEffectiveDate = ([string]$row.registration_effective_date).Trim()
        $renewalDueDate = ([string]$row.renewal_due_date).Trim()
        $evidence = ([string]$row.evidence_path).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()

        if ($controlId -ne "DMCA-001") {
            Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "control_id must be DMCA-001"
        }
        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "invalid status '$status'"
        }
        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "owner is required"
        }
        if (-not (Is-ValidDateValue -Value $targetDate)) {
            Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "target_registration_date is required and must be valid"
        }

        if ($status -eq "done") {
            if ([string]::IsNullOrWhiteSpace($registrationNumber)) {
                Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "done rows require registration_number"
            }
            if (-not (Is-ValidDateValue -Value $registrationEffectiveDate)) {
                Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "done rows require registration_effective_date"
            }
            if (-not (Is-ValidDateValue -Value $renewalDueDate)) {
                Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "done rows require renewal_due_date"
            }
            Test-EvidenceRef -Value $evidence -Category "dmca" -Item $controlId
        }

        if ($status -in @("open", "in_progress", "blocked")) {
            if ([string]::IsNullOrWhiteSpace($nextAction)) {
                Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "open/in_progress/blocked rows require next_action"
            }
        }

        if ($status -eq "waived") {
            if ([string]::IsNullOrWhiteSpace($notes)) {
                Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "waived rows require notes"
            }
            Test-EvidenceRef -Value $evidence -Category "dmca" -Item $controlId
        }

        if ($RequireComplete -and $status -ne "done") {
            Add-Finding -Category "dmca" -Severity "error" -Item $controlId -Message "not launch-ready (status=$status)"
        }
    }
}

if (Test-Path -LiteralPath $resolvedFiles["eurep"] -PathType Leaf) {
    $euRows = @(Import-Csv -LiteralPath $resolvedFiles["eurep"])
    $euColumns = @(
        "control_id",
        "eu_users_expected",
        "status",
        "owner",
        "target_appointment_date",
        "representative_legal_name",
        "representative_country",
        "appointment_effective_date",
        "service_contract_ref",
        "public_notice_path",
        "evidence_path",
        "last_review_utc",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $euColumns -Rows $euRows -Category "eu_rep" -Item "EU_REP_APPOINTMENT_TRACKER.csv"

    if ($euRows.Count -ne 1) {
        Add-Finding -Category "eu_rep" -Severity "error" -Item "EU_REP_APPOINTMENT_TRACKER.csv" -Message "must contain exactly one row (EUREP-001)"
    }

    foreach ($row in $euRows) {
        $controlId = ([string]$row.control_id).Trim()
        $euExpected = ([string]$row.eu_users_expected).Trim().ToLowerInvariant()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $targetDate = ([string]$row.target_appointment_date).Trim()
        $repName = ([string]$row.representative_legal_name).Trim()
        $repCountry = ([string]$row.representative_country).Trim()
        $effectiveDate = ([string]$row.appointment_effective_date).Trim()
        $serviceRef = ([string]$row.service_contract_ref).Trim()
        $publicNoticePath = ([string]$row.public_notice_path).Trim()
        $evidence = ([string]$row.evidence_path).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()

        if ($controlId -ne "EUREP-001") {
            Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "control_id must be EUREP-001"
        }
        if (($euExpected -ne "yes") -and ($euExpected -ne "no")) {
            Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "eu_users_expected must be yes or no"
        }
        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "invalid status '$status'"
        }
        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "owner is required"
        }
        if (-not (Is-ValidDateValue -Value $targetDate)) {
            Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "target_appointment_date is required and must be valid"
        }

        if ($euExpected -eq "yes" -and $status -eq "done") {
            if ([string]::IsNullOrWhiteSpace($repName)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "done rows with eu_users_expected=yes require representative_legal_name"
            }
            if ([string]::IsNullOrWhiteSpace($repCountry)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "done rows with eu_users_expected=yes require representative_country"
            }
            if (-not (Is-ValidDateValue -Value $effectiveDate)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "done rows with eu_users_expected=yes require appointment_effective_date"
            }
            if ([string]::IsNullOrWhiteSpace($serviceRef)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "done rows with eu_users_expected=yes require service_contract_ref"
            }
            if ([string]::IsNullOrWhiteSpace($publicNoticePath)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "done rows with eu_users_expected=yes require public_notice_path"
            }
            Test-EvidenceRef -Value $evidence -Category "eu_rep" -Item $controlId
        }

        if ($status -in @("open", "in_progress", "blocked")) {
            if ([string]::IsNullOrWhiteSpace($nextAction)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "open/in_progress/blocked rows require next_action"
            }
        }

        if ($status -eq "waived") {
            if ([string]::IsNullOrWhiteSpace($notes)) {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "waived rows require notes"
            }
            Test-EvidenceRef -Value $evidence -Category "eu_rep" -Item $controlId
        }

        if ($RequireComplete) {
            if ($euExpected -eq "yes" -and $status -ne "done") {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "EU users expected requires completed appointment (status=done)"
            }
            if ($euExpected -eq "no" -and $status -ne "waived") {
                Add-Finding -Category "eu_rep" -Severity "error" -Item $controlId -Message "EU users not expected requires waived status with documented evidence"
            }
        }
    }
}

$errorCount = @($script:Findings | Where-Object { $_.severity -eq "error" }).Count
$warningCount = @($script:Findings | Where-Object { $_.severity -eq "warning" }).Count
$status = if ($errorCount -eq 0) { "PASS" } else { "FAIL" }

$summary = [ordered]@{
    errors   = $errorCount
    warnings = $warningCount
}

$filesChecked = [ordered]@{
    dpa_tracker   = $resolvedFiles["dpa"]
    dmca_tracker  = $resolvedFiles["dmca"]
    eu_rep_tracker = $resolvedFiles["eurep"]
}

$result = [ordered]@{
    schema_version   = "hackthecart.privacy_ops_readiness_check.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    packet_path      = $targetRoot
    require_complete = [bool]$RequireComplete
    status           = $status
    summary          = $summary
    files_checked    = $filesChecked
    findings         = $script:Findings.ToArray()
}

$textLines = New-Object System.Collections.Generic.List[string]
$textLines.Add("status=$status") | Out-Null
$textLines.Add("require_complete=$([bool]$RequireComplete)") | Out-Null
$textLines.Add("packet_path=$targetRoot") | Out-Null
$textLines.Add("errors=$errorCount") | Out-Null
$textLines.Add("warnings=$warningCount") | Out-Null
if ($script:Findings.Count -gt 0) {
    foreach ($finding in $script:Findings) {
        $textLines.Add(("finding={0}|{1}|{2}|{3}" -f $finding.category, $finding.severity, $finding.item, $finding.message)) | Out-Null
    }
}

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $jsonTarget = if ([System.IO.Path]::IsPathRooted($OutputJsonPath)) {
        $OutputJsonPath
    } else {
        Join-Path $script:RepoRoot $OutputJsonPath
    }
    $jsonDir = Split-Path -Parent $jsonTarget
    if (-not [string]::IsNullOrWhiteSpace($jsonDir)) {
        New-Item -ItemType Directory -Force -Path $jsonDir | Out-Null
    }
    $result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonTarget -Encoding ascii
}

if (-not [string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $textTarget = if ([System.IO.Path]::IsPathRooted($OutputTextPath)) {
        $OutputTextPath
    } else {
        Join-Path $script:RepoRoot $OutputTextPath
    }
    $textDir = Split-Path -Parent $textTarget
    if (-not [string]::IsNullOrWhiteSpace($textDir)) {
        New-Item -ItemType Directory -Force -Path $textDir | Out-Null
    }
    $textLines | Set-Content -LiteralPath $textTarget -Encoding ascii
}

$result | ConvertTo-Json -Depth 8
if ($status -ne "PASS") {
    exit 1
}
