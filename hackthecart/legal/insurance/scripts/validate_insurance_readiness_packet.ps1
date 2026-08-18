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

function Test-PathLikeEvidence {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }

    $trim = $Value.Trim()
    if ($trim -match "^(https?|s3|gs)://") {
        return $true
    }

    if ($trim -match "^[A-Za-z]:\\") {
        return $true
    }

    if ($trim.Contains("/") -or $trim.Contains("\")) {
        return $true
    }

    return $false
}

function Test-IsoDate {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }
    $parsed = [datetime]::MinValue
    return [datetime]::TryParseExact(
        $Value.Trim(),
        "yyyy-MM-dd",
        [System.Globalization.CultureInfo]::InvariantCulture,
        [System.Globalization.DateTimeStyles]::None,
        [ref]$parsed
    )
}

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}
$script:RepoRoot = $RootDir

$packageRoot = Join-Path $RootDir "hackthecart\legal\insurance"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "insurance package not found at $packageRoot"
}

$script:Findings = New-Object System.Collections.Generic.List[object]
$targetRoot = Resolve-InputPath -BasePath $packageRoot -InputPath $PacketPath

$requiredFiles = [ordered]@{
    coverage_tracker = "INSURANCE_COVERAGE_TRACKER.csv"
    limits_tracker   = "INSURANCE_LIMITS_REQUIREMENTS.csv"
    claims_doc       = "CLAIMS_CONTACTS_AND_NOTICES.md"
    gl_template      = "templates\GENERAL_LIABILITY_EVIDENCE_TEMPLATE.md"
    cyber_template   = "templates\CYBER_LIABILITY_EVIDENCE_TEMPLATE.md"
    eo_template      = "templates\ERRORS_AND_OMISSIONS_EVIDENCE_TEMPLATE.md"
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
$completionStatuses = @("done")
$coverageMap = [ordered]@{
    "INS-GL-001" = "General liability"
    "INS-CY-001" = "Cyber liability / data breach"
    "INS-EO-001" = "E&O (errors and omissions)"
}

if (Test-Path -LiteralPath $resolvedFiles["coverage_tracker"] -PathType Leaf) {
    $coverageRows = @(Import-Csv -LiteralPath $resolvedFiles["coverage_tracker"])
    $coverageColumns = @(
        "id",
        "coverage_type",
        "check_item",
        "status",
        "carrier",
        "policy_number",
        "effective_date",
        "expiration_date",
        "broker_contact",
        "evidence_path",
        "last_review_utc",
        "owner",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $coverageColumns -Rows $coverageRows -Category "coverage_tracker" -Item "INSURANCE_COVERAGE_TRACKER.csv"

    $rowsById = @{}
    foreach ($row in $coverageRows) {
        $id = ([string]$row.id).Trim()
        if ([string]::IsNullOrWhiteSpace($id)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item "<blank-id>" -Message "id is required"
            continue
        }

        if ($rowsById.ContainsKey($id)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "duplicate id"
            continue
        }

        $rowsById[$id] = $row

        $coverageType = ([string]$row.coverage_type).Trim()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $carrier = ([string]$row.carrier).Trim()
        $policyNumber = ([string]$row.policy_number).Trim()
        $effectiveDate = ([string]$row.effective_date).Trim()
        $expirationDate = ([string]$row.expiration_date).Trim()
        $owner = ([string]$row.owner).Trim()
        $evidence = ([string]$row.evidence_path).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()

        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "invalid status '$status'"
        }

        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "owner is required"
        }

        if (-not [string]::IsNullOrWhiteSpace($effectiveDate) -and -not (Test-IsoDate -Value $effectiveDate)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "effective_date must be yyyy-MM-dd"
        }
        if (-not [string]::IsNullOrWhiteSpace($expirationDate) -and -not (Test-IsoDate -Value $expirationDate)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "expiration_date must be yyyy-MM-dd"
        }

        if ((Test-IsoDate -Value $effectiveDate) -and (Test-IsoDate -Value $expirationDate)) {
            $eff = [datetime]::ParseExact($effectiveDate, "yyyy-MM-dd", [System.Globalization.CultureInfo]::InvariantCulture)
            $exp = [datetime]::ParseExact($expirationDate, "yyyy-MM-dd", [System.Globalization.CultureInfo]::InvariantCulture)
            if ($exp -lt $eff) {
                Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "expiration_date is earlier than effective_date"
            }
        }

        if ($status -eq "done") {
            if ([string]::IsNullOrWhiteSpace($carrier)) {
                Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "done rows require carrier"
            }
            if ([string]::IsNullOrWhiteSpace($policyNumber)) {
                Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "done rows require policy_number"
            }
            if ([string]::IsNullOrWhiteSpace($effectiveDate) -or [string]::IsNullOrWhiteSpace($expirationDate)) {
                Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "done rows require effective_date and expiration_date"
            }
            if ([string]::IsNullOrWhiteSpace($evidence)) {
                Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "done rows require evidence_path"
            }
        }

        if (($status -in @("open", "in_progress", "blocked")) -and [string]::IsNullOrWhiteSpace($nextAction)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "open/in_progress/blocked rows require next_action"
        }

        if ($status -eq "waived" -and [string]::IsNullOrWhiteSpace($notes)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "waived rows require notes"
        }

        if (Test-PathLikeEvidence -Value $evidence -and -not ($evidence -match "^(https?|s3|gs)://")) {
            $candidate = if ([System.IO.Path]::IsPathRooted($evidence)) {
                $evidence
            } else {
                Join-Path $script:RepoRoot $evidence
            }
            if (-not (Test-Path -LiteralPath $candidate)) {
                Add-Finding -Category "coverage_tracker" -Severity "warning" -Item $id -Message "evidence path does not exist: $evidence"
            }
        }

        if ($RequireComplete -and ($completionStatuses -notcontains $status)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "not launch-ready (status=$status)"
        }

        if ($RequireComplete -and $status -eq "done" -and (Test-IsoDate -Value $expirationDate)) {
            $exp = [datetime]::ParseExact($expirationDate, "yyyy-MM-dd", [System.Globalization.CultureInfo]::InvariantCulture)
            if ($exp.Date -lt (Get-Date).Date) {
                Add-Finding -Category "coverage_tracker" -Severity "error" -Item $id -Message "policy is expired"
            }
        }
    }

    foreach ($entry in $coverageMap.GetEnumerator()) {
        if (-not $rowsById.ContainsKey($entry.Key)) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $entry.Key -Message "required coverage row is missing"
            continue
        }
        $rowCoverage = ([string]$rowsById[$entry.Key].coverage_type).Trim()
        if ($rowCoverage -ne $entry.Value) {
            Add-Finding -Category "coverage_tracker" -Severity "error" -Item $entry.Key -Message "coverage_type mismatch, expected '$($entry.Value)'"
        }
    }
}

if (Test-Path -LiteralPath $resolvedFiles["limits_tracker"] -PathType Leaf) {
    $limitRows = @(Import-Csv -LiteralPath $resolvedFiles["limits_tracker"])
    $limitColumns = @(
        "coverage_type",
        "minimum_limit_usd",
        "status",
        "evidence_path",
        "last_review_utc",
        "owner",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $limitColumns -Rows $limitRows -Category "limit_tracker" -Item "INSURANCE_LIMITS_REQUIREMENTS.csv"

    $expectedCoverageTypes = @($coverageMap.Values)
    $seenCoverage = New-Object System.Collections.Generic.HashSet[string]
    foreach ($row in $limitRows) {
        $coverageType = ([string]$row.coverage_type).Trim()
        $minimumLimit = ([string]$row.minimum_limit_usd).Trim()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()
        $evidence = ([string]$row.evidence_path).Trim()

        if ([string]::IsNullOrWhiteSpace($coverageType)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item "<blank-coverage>" -Message "coverage_type is required"
            continue
        }

        if (-not $seenCoverage.Add($coverageType)) {
            Add-Finding -Category "limit_tracker" -Severity "warning" -Item $coverageType -Message "duplicate coverage_type row"
        }

        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "invalid status '$status'"
        }

        [decimal]$parsedLimit = 0
        if (-not [decimal]::TryParse($minimumLimit, [ref]$parsedLimit) -or $parsedLimit -le 0) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "minimum_limit_usd must be a positive number"
        }

        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "owner is required"
        }

        if ($status -eq "done" -and [string]::IsNullOrWhiteSpace($evidence)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "done rows require evidence_path"
        }

        if (($status -in @("open", "in_progress", "blocked")) -and [string]::IsNullOrWhiteSpace($nextAction)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "open/in_progress/blocked rows require next_action"
        }

        if ($status -eq "waived" -and [string]::IsNullOrWhiteSpace($notes)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "waived rows require notes"
        }

        if (Test-PathLikeEvidence -Value $evidence -and -not ($evidence -match "^(https?|s3|gs)://")) {
            $candidate = if ([System.IO.Path]::IsPathRooted($evidence)) {
                $evidence
            } else {
                Join-Path $script:RepoRoot $evidence
            }
            if (-not (Test-Path -LiteralPath $candidate)) {
                Add-Finding -Category "limit_tracker" -Severity "warning" -Item $coverageType -Message "evidence path does not exist: $evidence"
            }
        }

        if ($RequireComplete -and ($completionStatuses -notcontains $status)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $coverageType -Message "not launch-ready (status=$status)"
        }
    }

    foreach ($expectedCoverageType in $expectedCoverageTypes) {
        if (-not $seenCoverage.Contains($expectedCoverageType)) {
            Add-Finding -Category "limit_tracker" -Severity "error" -Item $expectedCoverageType -Message "required coverage_type row is missing"
        }
    }
}

if (Test-Path -LiteralPath $resolvedFiles["claims_doc"] -PathType Leaf) {
    $claimsRaw = Get-Content -LiteralPath $resolvedFiles["claims_doc"] -Raw
    $requiredSections = @(
        "## Insurance Broker",
        "## Notice of Claim",
        "## Renewal Calendar",
        "## Escalation",
        "## Readiness Checklist"
    )
    foreach ($section in $requiredSections) {
        if ($claimsRaw -notmatch [regex]::Escape($section)) {
            Add-Finding -Category "claims_doc" -Severity "error" -Item "CLAIMS_CONTACTS_AND_NOTICES.md" -Message "missing section '$section'"
        }
    }

    foreach ($coverage in $coverageMap.Values) {
        if ($claimsRaw -notmatch [regex]::Escape($coverage)) {
            Add-Finding -Category "claims_doc" -Severity "error" -Item "CLAIMS_CONTACTS_AND_NOTICES.md" -Message "missing coverage mention '$coverage'"
        }
    }

    if ($RequireComplete) {
        $unchecked = ([regex]::Matches($claimsRaw, "(?m)^- \[ \] ")).Count
        if ($unchecked -gt 0) {
            Add-Finding -Category "claims_doc" -Severity "error" -Item "CLAIMS_CONTACTS_AND_NOTICES.md" -Message "unchecked readiness checklist items remain ($unchecked)"
        }
    }
}

$errorCount = @($script:Findings | Where-Object { $_.severity -eq "error" }).Count
$warningCount = @($script:Findings | Where-Object { $_.severity -eq "warning" }).Count
$status = if ($errorCount -eq 0) { "PASS" } else { "FAIL" }

$summary = @{
    errors   = $errorCount
    warnings = $warningCount
}

$filesChecked = @{
    coverage_tracker = $resolvedFiles["coverage_tracker"]
    limits_tracker   = $resolvedFiles["limits_tracker"]
    claims_doc       = $resolvedFiles["claims_doc"]
    gl_template      = $resolvedFiles["gl_template"]
    cyber_template   = $resolvedFiles["cyber_template"]
    eo_template      = $resolvedFiles["eo_template"]
}

$result = @{
    schema_version   = "hackthecart.insurance_readiness_check.v1"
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
