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

function Test-PathLikeEvidence {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }
    $trim = $Value.Trim()
    if ($trim -match "^(https?|s3|gs)://") {
        return $false
    }
    if ($trim -match "^[A-Za-z]:\\") {
        return $true
    }
    if ($trim.Contains("/") -or $trim.Contains("\")) {
        return $true
    }
    return $false
}

function Test-RequiredColumns {
    param(
        [object[]]$Rows,
        [string[]]$RequiredColumns,
        [string]$Category,
        [string]$Item
    )

    if ($Rows.Count -eq 0) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "no rows found"
        return
    }

    $actualColumns = @($Rows[0].PSObject.Properties.Name)
    foreach ($column in $RequiredColumns) {
        if ($actualColumns -notcontains $column) {
            Add-Finding -Category $Category -Severity "error" -Item $Item -Message "missing required column '$column'"
        }
    }
}

function Test-IsoTimestamp {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }
    try {
        [void][DateTimeOffset]::Parse($Value, [System.Globalization.CultureInfo]::InvariantCulture)
        return $true
    }
    catch {
        return $false
    }
}

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}
$script:RepoRoot = $RootDir

$packageRoot = Join-Path $RootDir "hackthecart\legal\signoff"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "signoff package not found: $packageRoot"
}

$script:Findings = New-Object System.Collections.Generic.List[object]

$targetRoot = $null
if ([string]::IsNullOrWhiteSpace($PacketPath)) {
    $latestPacketPointer = Join-Path $packageRoot "LATEST_PACKET.txt"
    if (Test-Path -LiteralPath $latestPacketPointer -PathType Leaf) {
        $latestRelative = (Get-Content -LiteralPath $latestPacketPointer -Raw).Trim()
        if (-not [string]::IsNullOrWhiteSpace($latestRelative)) {
            $latestCandidate = Join-Path $packageRoot $latestRelative
            if (Test-Path -LiteralPath $latestCandidate -PathType Container) {
                $targetRoot = (Resolve-Path -LiteralPath $latestCandidate).Path
            }
        }
    }
    if (-not $targetRoot) {
        $targetRoot = $packageRoot
    }
}
else {
    $targetRoot = Resolve-InputPath -BasePath $packageRoot -InputPath $PacketPath
}

$trackerPath = Join-Path $targetRoot "SIGNOFF_TRACKER.csv"
$ftcReviewPath = Join-Path $targetRoot "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md"

if (-not (Test-Path -LiteralPath $trackerPath -PathType Leaf)) {
    Add-Finding -Category "package" -Severity "error" -Item "SIGNOFF_TRACKER.csv" -Message "required file is missing"
}
if (-not (Test-Path -LiteralPath $ftcReviewPath -PathType Leaf)) {
    Add-Finding -Category "package" -Severity "error" -Item "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md" -Message "required file is missing"
}

$requiredIds = @("SIG-LEGAL", "SIG-CTO", "SIG-FOUNDER", "SIG-FTC")
$allowedStatuses = @("open", "in_progress", "blocked", "done", "waived")

if (Test-Path -LiteralPath $trackerPath -PathType Leaf) {
    $rows = @(Import-Csv -LiteralPath $trackerPath)
    $requiredColumns = @(
        "item_id",
        "checklist_item",
        "status",
        "owner",
        "approver",
        "due_date",
        "evidence_path",
        "last_updated_utc",
        "next_action",
        "notes"
    )
    Test-RequiredColumns -Rows $rows -RequiredColumns $requiredColumns -Category "tracker" -Item "SIGNOFF_TRACKER.csv"

    foreach ($requiredId in $requiredIds) {
        $matches = @($rows | Where-Object { ([string]$_.item_id).Trim() -eq $requiredId })
        if ($matches.Count -eq 0) {
            Add-Finding -Category "tracker" -Severity "error" -Item $requiredId -Message "required tracker row is missing"
        }
        elseif ($matches.Count -gt 1) {
            Add-Finding -Category "tracker" -Severity "error" -Item $requiredId -Message "duplicate tracker rows found"
        }
    }

    foreach ($row in $rows) {
        $id = ([string]$row.item_id).Trim()
        $status = ([string]$row.status).Trim().ToLowerInvariant()
        $owner = ([string]$row.owner).Trim()
        $approver = ([string]$row.approver).Trim()
        $dueDateRaw = ([string]$row.due_date).Trim()
        $evidencePath = ([string]$row.evidence_path).Trim()
        $updatedRaw = ([string]$row.last_updated_utc).Trim()
        $nextAction = ([string]$row.next_action).Trim()

        if ([string]::IsNullOrWhiteSpace($id)) {
            Add-Finding -Category "tracker" -Severity "error" -Item "<blank-id>" -Message "item_id is required"
            continue
        }

        if ($allowedStatuses -notcontains $status) {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "invalid status '$status'"
        }

        if ([string]::IsNullOrWhiteSpace($owner)) {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "owner is required"
        }
        if ([string]::IsNullOrWhiteSpace($approver)) {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "approver is required"
        }
        if ([string]::IsNullOrWhiteSpace($nextAction) -and $status -in @("open", "in_progress", "blocked")) {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "next_action is required for non-complete rows"
        }

        try {
            [void][DateTime]::ParseExact($dueDateRaw, "yyyy-MM-dd", [System.Globalization.CultureInfo]::InvariantCulture)
        }
        catch {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "due_date must be yyyy-MM-dd"
        }

        if (-not (Test-IsoTimestamp -Value $updatedRaw)) {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "last_updated_utc must be a valid timestamp"
        }

        if ($status -eq "done") {
            if ([string]::IsNullOrWhiteSpace($evidencePath)) {
                Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "done rows require evidence_path"
            }
            elseif (Test-PathLikeEvidence -Value $evidencePath) {
                $candidateA = if ([System.IO.Path]::IsPathRooted($evidencePath)) {
                    $evidencePath
                }
                else {
                    Join-Path $targetRoot $evidencePath
                }
                $candidateB = if ([System.IO.Path]::IsPathRooted($evidencePath)) {
                    $evidencePath
                }
                else {
                    Join-Path $script:RepoRoot $evidencePath
                }

                if ((-not (Test-Path -LiteralPath $candidateA)) -and (-not (Test-Path -LiteralPath $candidateB))) {
                    Add-Finding -Category "tracker" -Severity "warning" -Item $id -Message "evidence path does not exist: $evidencePath"
                }
            }
        }

        if ($RequireComplete -and ($requiredIds -contains $id) -and ($status -ne "done")) {
            Add-Finding -Category "tracker" -Severity "error" -Item $id -Message "required sign-off item not complete (status=$status)"
        }
    }
}

if (Test-Path -LiteralPath $ftcReviewPath -PathType Leaf) {
    $ftcRaw = Get-Content -LiteralPath $ftcReviewPath -Raw
    $requiredSections = @(
        "## Launch Announcement Metadata",
        "## FTC Review Checklist",
        "## Reviewer Decision",
        "## Evidence Artifacts"
    )
    foreach ($section in $requiredSections) {
        if ($ftcRaw -notmatch [regex]::Escape($section)) {
            Add-Finding -Category "ftc_review" -Severity "error" -Item "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md" -Message "missing section '$section'"
        }
    }

    $checkboxCount = ([regex]::Matches($ftcRaw, "(?m)^- \[[ xX]\] ")).Count
    if ($checkboxCount -lt 8) {
        Add-Finding -Category "ftc_review" -Severity "error" -Item "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md" -Message "insufficient checklist items"
    }

    if ($ftcRaw -notmatch [regex]::Escape("HackTheCart earns commission from this link.")) {
        Add-Finding -Category "ftc_review" -Severity "error" -Item "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md" -Message "required short disclosure text is missing"
    }

    if ($RequireComplete) {
        $unchecked = ([regex]::Matches($ftcRaw, "(?m)^- \[ \] ")).Count
        if ($unchecked -gt 0) {
            Add-Finding -Category "ftc_review" -Severity "error" -Item "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md" -Message "unchecked items remain ($unchecked)"
        }

        if ($ftcRaw -match "Decision\s*\(`approve` \| `reject` \| `conditional_approve`\):\s*$") {
            Add-Finding -Category "ftc_review" -Severity "error" -Item "FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md" -Message "reviewer decision is not filled"
        }
    }
}

if ($RequireComplete) {
    $requiredArtifacts = @(
        "artifacts/legal-counsel/LEGAL_COUNSEL_SIGNOFF.md",
        "artifacts/cto/CTO_SIGNOFF.md",
        "artifacts/founder/FOUNDER_SIGNOFF.md",
        "artifacts/ftc/FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md"
    )

    foreach ($relative in $requiredArtifacts) {
        $fullPath = Join-Path $targetRoot $relative
        if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) {
            Add-Finding -Category "artifacts" -Severity "error" -Item $relative -Message "required artifact file is missing"
            continue
        }

        $raw = Get-Content -LiteralPath $fullPath -Raw
        if ($raw -match "<[^>]+>") {
            Add-Finding -Category "artifacts" -Severity "error" -Item $relative -Message "placeholder markers remain"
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

$result = @{
    schema_version    = "hackthecart.signoff_readiness_check.v1"
    generated_at_utc  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    packet_path       = $targetRoot
    require_complete  = [bool]$RequireComplete
    status            = $status
    summary           = $summary
    findings          = $script:Findings.ToArray()
}

$textLines = New-Object System.Collections.Generic.List[string]
$textLines.Add("status=$status") | Out-Null
$textLines.Add("require_complete=$([bool]$RequireComplete)") | Out-Null
$textLines.Add("packet_path=$targetRoot") | Out-Null
$textLines.Add("errors=$errorCount") | Out-Null
$textLines.Add("warnings=$warningCount") | Out-Null
foreach ($finding in $script:Findings) {
    $textLines.Add(("finding={0}|{1}|{2}|{3}" -f $finding.category, $finding.severity, $finding.item, $finding.message)) | Out-Null
}

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $jsonTarget = if ([System.IO.Path]::IsPathRooted($OutputJsonPath)) {
        $OutputJsonPath
    }
    else {
        Join-Path $script:RepoRoot $OutputJsonPath
    }
    $jsonDir = Split-Path -Parent $jsonTarget
    if (-not [string]::IsNullOrWhiteSpace($jsonDir)) {
        New-Item -ItemType Directory -Path $jsonDir -Force | Out-Null
    }
    $result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonTarget -Encoding ascii
}

if (-not [string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $textTarget = if ([System.IO.Path]::IsPathRooted($OutputTextPath)) {
        $OutputTextPath
    }
    else {
        Join-Path $script:RepoRoot $OutputTextPath
    }
    $textDir = Split-Path -Parent $textTarget
    if (-not [string]::IsNullOrWhiteSpace($textDir)) {
        New-Item -ItemType Directory -Path $textDir -Force | Out-Null
    }
    $textLines | Set-Content -LiteralPath $textTarget -Encoding ascii
}

$result | ConvertTo-Json -Depth 8
if ($status -ne "PASS") {
    exit 1
}
