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

function Resolve-EvidencePath {
    param(
        [string]$EvidencePath,
        [string]$ContextRoot
    )

    if ([string]::IsNullOrWhiteSpace($EvidencePath)) {
        return $null
    }

    $trimmed = $EvidencePath.Trim()
    if ($trimmed -match "^(https?|s3|gs)://") {
        return $null
    }

    if ([System.IO.Path]::IsPathRooted($trimmed)) {
        return $trimmed
    }

    # Evidence paths can be packet-relative (preferred) or repo-relative.
    $fromPacket = Join-Path $ContextRoot $trimmed
    if (Test-Path -LiteralPath $fromPacket -PathType Leaf) {
        return $fromPacket
    }

    return (Join-Path $script:RepoRoot $trimmed)
}

function Test-ExistingEvidenceFile {
    param(
        [string]$EvidencePath,
        [string]$ContextRoot
    )

    $resolved = Resolve-EvidencePath -EvidencePath $EvidencePath -ContextRoot $ContextRoot
    if ([string]::IsNullOrWhiteSpace($resolved)) {
        return $false
    }

    return (Test-Path -LiteralPath $resolved -PathType Leaf)
}

function Parse-PciArtifactRows {
    param([string]$PciRaw)

    $rows = New-Object System.Collections.Generic.List[object]
    $lines = $PciRaw -split "`r?`n"
    $inSection = $false

    foreach ($line in $lines) {
        if ($line -match "^##\s+SAQ A Evidence Artifacts\s*$") {
            $inSection = $true
            continue
        }
        if (-not $inSection) {
            continue
        }
        if ($line -match "^##\s+") {
            break
        }
        if ($line.Trim().StartsWith("|") -and -not $line.Contains("---")) {
            $parts = @($line.Trim() -split "\|")
            if ($parts.Count -lt 8) {
                continue
            }

            # split keeps empty sentinel cols; trim to the expected 6 payload columns.
            $cells = @($parts[1..6] | ForEach-Object { $_.Trim() })
            if ($cells[0] -eq "Artifact ID") {
                continue
            }

            $rows.Add([pscustomobject]@{
                    artifact_id   = $cells[0]
                    requirement   = $cells[1]
                    owner         = $cells[2]
                    evidence_path = $cells[3]
                    last_updated  = $cells[4]
                    status        = $cells[5]
                }) | Out-Null
        }
    }

    return $rows.ToArray()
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

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}
$script:RepoRoot = $RootDir

$packageRoot = Join-Path $RootDir "hackthecart\legal\payments-readiness"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "payments-readiness package not found at $packageRoot"
}

$script:Findings = New-Object System.Collections.Generic.List[object]
$targetRoot = Resolve-InputPath -BasePath $packageRoot -InputPath $PacketPath

$requiredFiles = [ordered]@{
    stripe_tracker = "STRIPE_ACCOUNT_VERIFICATION_PREREQUISITES.csv"
    tax_tracker    = "SALES_TAX_REGISTRATION_EVIDENCE.csv"
    pci_checklist  = "PCI_SAQ_A_CHECKLIST_ARTIFACTS.md"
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
$completionStatuses = @("done", "waived")

if (Test-Path -LiteralPath $resolvedFiles["stripe_tracker"] -PathType Leaf) {
    $stripeRows = @(Import-Csv -LiteralPath $resolvedFiles["stripe_tracker"])
    $stripeColumns = @(
        "id",
        "prerequisite",
        "status",
        "owner",
        "due_date",
        "evidence_path",
        "last_review_utc",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $stripeColumns -Rows $stripeRows -Category "stripe_prereqs" -Item "STRIPE_ACCOUNT_VERIFICATION_PREREQUISITES.csv"

    $expectedStripeIds = @(
        "STR-001", "STR-002", "STR-003", "STR-004",
        "STR-005", "STR-006", "STR-007", "STR-008"
    )
    $stripeIdSet = @($stripeRows | ForEach-Object { [string]$_.id })
    foreach ($expectedId in $expectedStripeIds) {
        if ($stripeIdSet -notcontains $expectedId) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $expectedId -Message "required prerequisite row is missing"
        }
    }

    foreach ($row in $stripeRows) {
        $id = [string]$row.id
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $evidence = ([string]$row.evidence_path).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()

        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "invalid status '$status'"
        }

        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "owner is required"
        }

        if ($status -eq "done" -and [string]::IsNullOrWhiteSpace($evidence)) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "done rows require evidence_path"
        }

        if (-not [string]::IsNullOrWhiteSpace($evidence) -and -not (Test-ExistingEvidenceFile -EvidencePath $evidence -ContextRoot $targetRoot)) {
            $severity = if ($RequireComplete) { "error" } else { "warning" }
            Add-Finding -Category "stripe_prereqs" -Severity $severity -Item $id -Message "evidence file does not exist: $evidence"
        }

        if (($status -in @("open", "in_progress", "blocked")) -and [string]::IsNullOrWhiteSpace($nextAction)) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "open/in_progress/blocked rows require next_action"
        }

        if ($status -eq "waived" -and [string]::IsNullOrWhiteSpace($notes)) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "waived rows require notes"
        }

        if ($RequireComplete -and ($status -ne "done")) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "not launch-ready (status=$status). strict mode requires done"
        }

        if ($RequireComplete -and [string]::IsNullOrWhiteSpace($evidence)) {
            Add-Finding -Category "stripe_prereqs" -Severity "error" -Item $id -Message "strict mode requires evidence_path"
        }
    }
}

if (Test-Path -LiteralPath $resolvedFiles["tax_tracker"] -PathType Leaf) {
    $taxRows = @(Import-Csv -LiteralPath $resolvedFiles["tax_tracker"])
    $taxColumns = @(
        "state_or_jurisdiction",
        "nexus_basis",
        "registration_required",
        "status",
        "registration_id",
        "effective_date",
        "evidence_path",
        "last_review_utc",
        "owner",
        "next_action",
        "notes"
    )
    Test-HasColumns -RequiredColumns $taxColumns -Rows $taxRows -Category "sales_tax" -Item "SALES_TAX_REGISTRATION_EVIDENCE.csv"

    $seenJurisdictions = New-Object System.Collections.Generic.HashSet[string]
    $allowedRequiredValues = @("yes", "no", "conditional")
    foreach ($row in $taxRows) {
        $jurisdiction = ([string]$row.state_or_jurisdiction).Trim()
        $required = ([string]$row.registration_required).Trim().ToLowerInvariant()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $registrationId = ([string]$row.registration_id).Trim()
        $effectiveDate = ([string]$row.effective_date).Trim()
        $evidence = ([string]$row.evidence_path).Trim()
        $nextAction = ([string]$row.next_action).Trim()
        $notes = ([string]$row.notes).Trim()

        if ([string]::IsNullOrWhiteSpace($jurisdiction)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item "<blank-jurisdiction>" -Message "state_or_jurisdiction is required"
            continue
        }

        if (-not $seenJurisdictions.Add($jurisdiction)) {
            Add-Finding -Category "sales_tax" -Severity "warning" -Item $jurisdiction -Message "duplicate jurisdiction row"
        }

        if ($allowedRequiredValues -notcontains $required) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "invalid registration_required value '$required'"
        }

        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "invalid status '$status'"
        }

        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "owner is required"
        }

        if (($status -eq "done") -and [string]::IsNullOrWhiteSpace($evidence)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "done rows require evidence_path"
        }

        if (($status -eq "done") -and ($required -in @("yes", "conditional"))) {
            if ([string]::IsNullOrWhiteSpace($registrationId)) {
                Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "done rows with required registration must include registration_id"
            }
            if ([string]::IsNullOrWhiteSpace($effectiveDate)) {
                Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "done rows with required registration must include effective_date"
            }
        }

        if (($status -in @("open", "in_progress", "blocked")) -and [string]::IsNullOrWhiteSpace($nextAction)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "open/in_progress/blocked rows require next_action"
        }

        if ($status -eq "waived" -and [string]::IsNullOrWhiteSpace($notes)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "waived rows require notes"
        }

        if (-not [string]::IsNullOrWhiteSpace($evidence) -and -not (Test-ExistingEvidenceFile -EvidencePath $evidence -ContextRoot $targetRoot)) {
            $severity = if ($RequireComplete) { "error" } else { "warning" }
            Add-Finding -Category "sales_tax" -Severity $severity -Item $jurisdiction -Message "evidence file does not exist: $evidence"
        }

        if ($RequireComplete -and ($required -eq "yes") -and ($status -ne "done")) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "registration-required jurisdiction must be done in strict mode (status=$status)"
        }

        if ($RequireComplete -and ($required -eq "conditional") -and ($completionStatuses -notcontains $status)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "conditional nexus row must be resolved (done/waived) in strict mode (status=$status)"
        }

        if ($RequireComplete -and ($required -in @("yes", "conditional")) -and [string]::IsNullOrWhiteSpace($evidence)) {
            Add-Finding -Category "sales_tax" -Severity "error" -Item $jurisdiction -Message "strict mode requires evidence_path for registration-required/conditional jurisdictions"
        }

    }
}

if (Test-Path -LiteralPath $resolvedFiles["pci_checklist"] -PathType Leaf) {
    $pciRaw = Get-Content -LiteralPath $resolvedFiles["pci_checklist"] -Raw
    $requiredSections = @(
        "## Scope Declaration",
        "## SAQ A Evidence Artifacts",
        "## Annual Attestation"
    )
    foreach ($section in $requiredSections) {
        if ($pciRaw -notmatch [regex]::Escape($section)) {
            Add-Finding -Category "pci_saq_a" -Severity "error" -Item "PCI_SAQ_A_CHECKLIST_ARTIFACTS.md" -Message "missing section '$section'"
        }
    }

    $checkItemCount = ([regex]::Matches($pciRaw, "(?m)^- \[[ xX]\] ")).Count
    if ($checkItemCount -lt 8) {
        Add-Finding -Category "pci_saq_a" -Severity "error" -Item "PCI_SAQ_A_CHECKLIST_ARTIFACTS.md" -Message "insufficient checklist items"
    }

    $pciRows = @(Parse-PciArtifactRows -PciRaw $pciRaw)
    if ($pciRows.Count -eq 0) {
        Add-Finding -Category "pci_saq_a" -Severity "error" -Item "PCI_SAQ_A_CHECKLIST_ARTIFACTS.md" -Message "no parseable artifact rows found"
    } else {
        $expectedPciIds = @(
            "PCI-A-001", "PCI-A-002", "PCI-A-003", "PCI-A-004",
            "PCI-A-005", "PCI-A-006", "PCI-A-007", "PCI-A-008",
            "PCI-A-009", "PCI-A-010", "PCI-A-011", "PCI-A-012"
        )
        $pciIdSet = @($pciRows | ForEach-Object { [string]$_.artifact_id })
        foreach ($expectedId in $expectedPciIds) {
            if ($pciIdSet -notcontains $expectedId) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $expectedId -Message "required artifact row is missing"
            }
        }

        foreach ($row in $pciRows) {
            $artifactId = ([string]$row.artifact_id).Trim()
            $status = ([string]$row.status).Trim().ToLowerInvariant()
            $owner = ([string]$row.owner).Trim()
            $evidence = ([string]$row.evidence_path).Trim()

            if ($allowedStatuses -notcontains $status) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $artifactId -Message "invalid status '$status'"
            }
            if ([string]::IsNullOrWhiteSpace($owner)) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $artifactId -Message "owner is required"
            }
            if ($status -eq "done" -and [string]::IsNullOrWhiteSpace($evidence)) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $artifactId -Message "done rows require evidence_path"
            }
            if ($status -eq "waived" -and [string]::IsNullOrWhiteSpace(([string]$row.requirement).Trim())) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $artifactId -Message "waived rows require rationale in requirement column"
            }

            if (-not [string]::IsNullOrWhiteSpace($evidence) -and -not (Test-ExistingEvidenceFile -EvidencePath $evidence -ContextRoot $targetRoot)) {
                $severity = if ($RequireComplete) { "error" } else { "warning" }
                Add-Finding -Category "pci_saq_a" -Severity $severity -Item $artifactId -Message "evidence file does not exist: $evidence"
            }

            if ($RequireComplete -and ($status -ne "done")) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $artifactId -Message "strict mode requires done status"
            }
            if ($RequireComplete -and [string]::IsNullOrWhiteSpace($evidence)) {
                Add-Finding -Category "pci_saq_a" -Severity "error" -Item $artifactId -Message "strict mode requires evidence_path"
            }
        }
    }

    if ($RequireComplete) {
        $unchecked = ([regex]::Matches($pciRaw, "(?m)^- \[ \] ")).Count
        if ($unchecked -gt 0) {
            Add-Finding -Category "pci_saq_a" -Severity "error" -Item "PCI_SAQ_A_CHECKLIST_ARTIFACTS.md" -Message "unchecked items remain ($unchecked)"
        }
    }
}

$errorCount = @($script:Findings | Where-Object { $_.severity -eq "error" }).Count
$warningCount = @($script:Findings | Where-Object { $_.severity -eq "warning" }).Count
$status = if ($errorCount -eq 0) { "PASS" } else { "FAIL" }

$summary = New-Object "System.Collections.Hashtable"
$summary["errors"] = $errorCount
$summary["warnings"] = $warningCount

$filesChecked = New-Object "System.Collections.Hashtable"
$filesChecked["stripe_prerequisites"] = $resolvedFiles["stripe_tracker"]
$filesChecked["sales_tax_tracker"] = $resolvedFiles["tax_tracker"]
$filesChecked["pci_saq_a_checklist"] = $resolvedFiles["pci_checklist"]

$result = New-Object "System.Collections.Hashtable"
$result["schema_version"] = "hackthecart.stripe_operational_readiness_check.v2"
$result["generated_at_utc"] = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
$result["packet_path"] = $targetRoot
$result["require_complete"] = [bool]$RequireComplete
$result["status"] = $status
$result["summary"] = $summary
$result["files_checked"] = $filesChecked
$result["findings"] = $script:Findings.ToArray()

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
