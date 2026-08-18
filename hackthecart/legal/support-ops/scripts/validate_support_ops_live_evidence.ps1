param(
    [string]$RootDir = "",
    [string]$EvidencePath = "",
    [switch]$RequireLaunchReady,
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

function Is-Blank {
    param([string]$Value)
    return [string]::IsNullOrWhiteSpace($Value)
}

function Contains-PlaceholderToken {
    param([string]$Text)
    if ([string]::IsNullOrWhiteSpace($Text)) {
        return $false
    }

    $lower = $Text.ToLowerInvariant()
    $tokens = @(
        "replace with",
        "placeholder",
        "pending-approver",
        "pending approver",
        "todo",
        "tbd",
        "<set",
        "<fill",
        "dummy"
    )

    foreach ($token in $tokens) {
        if ($lower.Contains($token)) {
            return $true
        }
    }
    return $false
}

function Test-IsoUtc {
    param([string]$Value)
    if (Is-Blank $Value) {
        return $false
    }
    try {
        [void][DateTime]::ParseExact(
            $Value,
            "yyyy-MM-ddTHH:mm:ssZ",
            [System.Globalization.CultureInfo]::InvariantCulture,
            [System.Globalization.DateTimeStyles]::AssumeUniversal -bor [System.Globalization.DateTimeStyles]::AdjustToUniversal
        )
        return $true
    }
    catch {
        return $false
    }
}

function Parse-IsoUtc {
    param([string]$Value)
    return [DateTime]::ParseExact(
        $Value,
        "yyyy-MM-ddTHH:mm:ssZ",
        [System.Globalization.CultureInfo]::InvariantCulture,
        [System.Globalization.DateTimeStyles]::AssumeUniversal -bor [System.Globalization.DateTimeStyles]::AdjustToUniversal
    )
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

function Check-EvidenceFileContent {
    param(
        [string]$Category,
        [string]$Item,
        [string]$Candidate,
        [switch]$Required
    )

    if (-not (Test-Path -LiteralPath $Candidate)) {
        return
    }

    $entry = Get-Item -LiteralPath $Candidate -ErrorAction SilentlyContinue
    if ($null -eq $entry) {
        if ($Required) {
            Add-Finding -Category $Category -Severity "error" -Item $Item -Message ("could not inspect evidence path: " + $Candidate)
        }
        return
    }

    if ($entry.PSIsContainer) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence path must reference a file, not a directory"
        return
    }

    if ($Required -and $entry.Length -lt 8) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence file is too small to be launch-ready"
    }

    $raw = ""
    try {
        $raw = Get-Content -LiteralPath $Candidate -Raw -ErrorAction Stop
    }
    catch {
        if ($Required) {
            Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence file could not be read"
        }
        return
    }

    if ($Required -and [string]::IsNullOrWhiteSpace($raw)) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence file is empty"
        return
    }

    if (Contains-PlaceholderToken -Text $raw) {
        $sev = if ($Required) { "error" } else { "warning" }
        Add-Finding -Category $Category -Severity $sev -Item $Item -Message "evidence file contains placeholder tokens"
    }
}

function Check-EvidencePath {
    param(
        [string]$Category,
        [string]$Item,
        [string]$Value,
        [switch]$Required
    )
    if (Is-Blank $Value) {
        if ($Required) {
            Add-Finding -Category $Category -Severity "error" -Item $Item -Message "missing evidence path"
        }
        return
    }

    if (-not (Test-PathLikeEvidence -Value $Value)) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "evidence path must be a local path"
        return
    }

    $candidate = if ([System.IO.Path]::IsPathRooted($Value)) {
        $Value
    }
    else {
        Join-Path $script:RepoRoot $Value
    }

    if (-not (Test-Path -LiteralPath $candidate)) {
        $severity = if ($Required) { "error" } else { "warning" }
        Add-Finding -Category $Category -Severity $severity -Item $Item -Message ("evidence path does not exist: " + $Value)
        return
    }

    if ($Required -or $script:RequireLaunchReadyMode) {
        Check-EvidenceFileContent -Category $Category -Item $Item -Candidate $candidate -Required:$Required
    }
}

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}
$script:RepoRoot = $RootDir
$script:RequireLaunchReadyMode = [bool]$RequireLaunchReady

$packageRoot = Join-Path $RootDir "hackthecart\legal\support-ops"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "support-ops package not found at $packageRoot"
}

$schemaPath = Join-Path $packageRoot "support_ops_live_evidence.schema.json"
if (-not (Test-Path -LiteralPath $schemaPath -PathType Leaf)) {
    throw "schema missing: $schemaPath"
}

if ([string]::IsNullOrWhiteSpace($EvidencePath)) {
    $latestPacketPath = Join-Path $packageRoot "LATEST_PACKET.txt"
    if (Test-Path -LiteralPath $latestPacketPath -PathType Leaf) {
        $packetName = (Get-Content -LiteralPath $latestPacketPath -Raw).Trim()
        if (-not [string]::IsNullOrWhiteSpace($packetName)) {
            $candidate = Join-Path $packageRoot ("instances\" + $packetName + "\support_ops_live_evidence.json")
            if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                $EvidencePath = $candidate
            }
        }
    }
}
if ([string]::IsNullOrWhiteSpace($EvidencePath)) {
    $EvidencePath = Join-Path $packageRoot "support_ops_live_evidence.template.json"
}
$resolvedEvidencePath = Resolve-InputPath -BasePath $packageRoot -InputPath $EvidencePath

$script:Findings = New-Object System.Collections.Generic.List[object]

try {
    $raw = Get-Content -LiteralPath $resolvedEvidencePath -Raw
    $doc = $raw | ConvertFrom-Json
}
catch {
    Add-Finding -Category "document" -Severity "error" -Item $resolvedEvidencePath -Message ("invalid JSON: " + $_.Exception.Message)
    $doc = $null
}

if ($null -ne $doc) {
    if ($doc.schema_version -ne "hackthecart.support_ops_live_evidence.v1") {
        Add-Finding -Category "document" -Severity "error" -Item "schema_version" -Message "must equal hackthecart.support_ops_live_evidence.v1"
    }
    if (-not (Test-IsoUtc $doc.generated_at_utc)) {
        Add-Finding -Category "document" -Severity "error" -Item "generated_at_utc" -Message "must be ISO-8601 UTC format (yyyy-MM-ddTHH:mm:ssZ)"
    }
    if (Is-Blank ([string]$doc.evidence_owner)) {
        Add-Finding -Category "document" -Severity "error" -Item "evidence_owner" -Message "is required"
    }
    if (@("production", "staging") -notcontains ([string]$doc.environment)) {
        Add-Finding -Category "document" -Severity "error" -Item "environment" -Message "must be one of: production, staging"
    }

    $coverage = $doc.coverage
    if ($null -eq $coverage) {
        Add-Finding -Category "coverage" -Severity "error" -Item "coverage" -Message "section missing"
    }
    else {
        if ([string]$coverage.region_timezone -ne "America/Chicago") {
            Add-Finding -Category "coverage" -Severity "error" -Item "region_timezone" -Message "must be America/Chicago"
        }
        if ([string]$coverage.primary_response_window -ne "08:00-20:00") {
            Add-Finding -Category "coverage" -Severity "error" -Item "primary_response_window" -Message "must be 08:00-20:00"
        }
        $ackSla = $coverage.ack_sla_hours
        if ($ackSla -isnot [int] -and $ackSla -isnot [long]) {
            Add-Finding -Category "coverage" -Severity "error" -Item "ack_sla_hours" -Message "must be an integer"
        }
        elseif ($ackSla -lt 1 -or $ackSla -gt 72) {
            Add-Finding -Category "coverage" -Severity "error" -Item "ack_sla_hours" -Message "must be between 1 and 72"
        }
        if ([int]$ackSla -gt 48) {
            Add-Finding -Category "coverage" -Severity "error" -Item "ack_sla_hours" -Message "must be <= 48 to meet checklist SLA"
        }
        if (Is-Blank ([string]$coverage.monitoring_system)) {
            Add-Finding -Category "coverage" -Severity "error" -Item "monitoring_system" -Message "is required"
        }
        if (-not (Test-IsoUtc $coverage.last_daily_check_utc)) {
            Add-Finding -Category "coverage" -Severity "error" -Item "last_daily_check_utc" -Message "must be ISO-8601 UTC format"
        }
        elseif ($RequireLaunchReady) {
            $ageHours = ((Get-Date).ToUniversalTime() - (Parse-IsoUtc $coverage.last_daily_check_utc)).TotalHours
            if ($ageHours -gt 36) {
                Add-Finding -Category "coverage" -Severity "error" -Item "last_daily_check_utc" -Message "must be within last 36 hours for launch-ready mode"
            }
        }
    }

    $support = $doc.support_inbox_monitoring
    if ($null -eq $support) {
        Add-Finding -Category "support_inbox" -Severity "error" -Item "support_inbox_monitoring" -Message "section missing"
    }
    else {
        if ([string]$support.alias -ne "support@hackthecart.app") {
            Add-Finding -Category "support_inbox" -Severity "error" -Item "alias" -Message "must equal support@hackthecart.app"
        }
        if (@("monitored", "degraded", "down") -notcontains ([string]$support.status)) {
            Add-Finding -Category "support_inbox" -Severity "error" -Item "status" -Message "must be one of: monitored, degraded, down"
        }
        $queueValue = $support.queue_unacked_over_48h
        if ($queueValue -isnot [int] -and $queueValue -isnot [long]) {
            Add-Finding -Category "support_inbox" -Severity "error" -Item "queue_unacked_over_48h" -Message "must be an integer"
        }
        elseif ([int]$queueValue -lt 0) {
            Add-Finding -Category "support_inbox" -Severity "error" -Item "queue_unacked_over_48h" -Message "must be >= 0"
        }
        if (-not (Test-IsoUtc $support.last_probe_utc)) {
            Add-Finding -Category "support_inbox" -Severity "error" -Item "last_probe_utc" -Message "must be ISO-8601 UTC format"
        }

        $supportEvidence = $support.monitoring_evidence
        if ($null -eq $supportEvidence) {
            Add-Finding -Category "support_inbox" -Severity "error" -Item "monitoring_evidence" -Message "section missing"
        }
        else {
            $requiredSupportPaths = @(
                "dashboard_path",
                "routing_rule_export_path",
                "probe_log_path",
                "runbook_path"
            )
            foreach ($key in $requiredSupportPaths) {
                $value = [string]$supportEvidence.$key
                Check-EvidencePath -Category "support_inbox" -Item $key -Value $value -Required:$RequireLaunchReady
            }
        }

        if ($RequireLaunchReady) {
            if ([string]$support.status -ne "monitored") {
                Add-Finding -Category "support_inbox" -Severity "error" -Item "status" -Message "must be monitored in launch-ready mode"
            }
            if ([int]$queueValue -ne 0) {
                Add-Finding -Category "support_inbox" -Severity "error" -Item "queue_unacked_over_48h" -Message "must be 0 in launch-ready mode"
            }
            if (Test-IsoUtc $support.last_probe_utc) {
                $probeAge = ((Get-Date).ToUniversalTime() - (Parse-IsoUtc $support.last_probe_utc)).TotalHours
                if ($probeAge -gt 24) {
                    Add-Finding -Category "support_inbox" -Severity "error" -Item "last_probe_utc" -Message "must be within last 24 hours in launch-ready mode"
                }
            }
        }
    }

    $requiredAliases = @(
        "privacy@hackthecart.app",
        "dmca@hackthecart.app",
        "legal@hackthecart.app",
        "security@hackthecart.app",
        "abuse@hackthecart.app"
    )

    if ($null -eq $doc.aliases) {
        Add-Finding -Category "aliases" -Severity "error" -Item "aliases" -Message "section missing"
    }
    else {
        $aliasRows = @($doc.aliases)
        if ($aliasRows.Count -ne 5) {
            Add-Finding -Category "aliases" -Severity "error" -Item "aliases" -Message ("must contain exactly 5 aliases, found " + $aliasRows.Count)
        }

        $seen = @{}
        foreach ($row in $aliasRows) {
            $alias = [string]$row.alias
            if (Is-Blank $alias) {
                Add-Finding -Category "aliases" -Severity "error" -Item "<blank>" -Message "alias is required"
                continue
            }
            if ($requiredAliases -notcontains $alias) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "alias is not in required set"
            }
            if ($seen.ContainsKey($alias)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "duplicate alias row"
            }
            else {
                $seen[$alias] = $true
            }

            if (Is-Blank ([string]$row.purpose)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "purpose is required"
            }
            if ($null -eq $row.live) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "live boolean is required"
            }
            if ($null -eq $row.routed) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "routed boolean is required"
            }
            if (Is-Blank ([string]$row.primary_destination)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "primary_destination is required"
            }
            if (Is-Blank ([string]$row.secondary_destination)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "secondary_destination is required"
            }
            if (@("group-route", "alias-forwarding", "helpdesk-rule") -notcontains ([string]$row.routing_method)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "routing_method must be group-route, alias-forwarding, or helpdesk-rule"
            }
            if (-not (Test-IsoUtc $row.last_probe_utc)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "last_probe_utc must be ISO-8601 UTC format"
            }
            if (-not (Test-IsoUtc $row.last_ack_test_utc)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "last_ack_test_utc must be ISO-8601 UTC format"
            }

            $evidence = $row.evidence
            if ($null -eq $evidence) {
                Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "evidence section missing"
            }
            else {
                $pathKeys = @(
                    "mail_admin_export_path",
                    "routing_rule_export_path",
                    "probe_log_path",
                    "ticket_ack_log_path"
                )
                foreach ($key in $pathKeys) {
                    $requiredPath = [bool]$RequireLaunchReady
                    if ($row.live -eq $true -and $row.routed -eq $true) {
                        $requiredPath = $true
                    }
                    Check-EvidencePath -Category "aliases" -Item ($alias + ":" + $key) -Value ([string]$evidence.$key) -Required:$requiredPath
                }
            }

            if ($RequireLaunchReady) {
                if ($row.live -ne $true) {
                    Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "must be live=true in launch-ready mode"
                }
                if ($row.routed -ne $true) {
                    Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "must be routed=true in launch-ready mode"
                }
                if (Test-IsoUtc $row.last_probe_utc) {
                    $probeAgeHours = ((Get-Date).ToUniversalTime() - (Parse-IsoUtc $row.last_probe_utc)).TotalHours
                    if ($probeAgeHours -gt 24) {
                        Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "last_probe_utc must be within 24 hours in launch-ready mode"
                    }
                }
                if (Test-IsoUtc $row.last_ack_test_utc) {
                    $ackAgeHours = ((Get-Date).ToUniversalTime() - (Parse-IsoUtc $row.last_ack_test_utc)).TotalHours
                    if ($ackAgeHours -gt 72) {
                        Add-Finding -Category "aliases" -Severity "error" -Item $alias -Message "last_ack_test_utc must be within 72 hours in launch-ready mode"
                    }
                }
            }
        }

        foreach ($requiredAlias in $requiredAliases) {
            if (-not $seen.ContainsKey($requiredAlias)) {
                Add-Finding -Category "aliases" -Severity "error" -Item $requiredAlias -Message "required alias missing"
            }
        }
    }

    $attestation = $doc.attestation
    if ($null -eq $attestation) {
        Add-Finding -Category "attestation" -Severity "error" -Item "attestation" -Message "section missing"
    }
    else {
        if (Is-Blank ([string]$attestation.prepared_by)) {
            Add-Finding -Category "attestation" -Severity "error" -Item "prepared_by" -Message "is required"
        }
        if (Is-Blank ([string]$attestation.approved_by)) {
            Add-Finding -Category "attestation" -Severity "error" -Item "approved_by" -Message "is required"
        }
        if (-not (Test-IsoUtc $attestation.approved_at_utc)) {
            Add-Finding -Category "attestation" -Severity "error" -Item "approved_at_utc" -Message "must be ISO-8601 UTC format"
        }
        if (Is-Blank ([string]$attestation.notes)) {
            Add-Finding -Category "attestation" -Severity "error" -Item "notes" -Message "is required"
        }
        elseif (Contains-PlaceholderToken -Text ([string]$attestation.notes)) {
            Add-Finding -Category "attestation" -Severity "error" -Item "notes" -Message "must not contain placeholder tokens"
        }

        if ($RequireLaunchReady) {
            if ([string]$attestation.approved_by -match "pending") {
                Add-Finding -Category "attestation" -Severity "error" -Item "approved_by" -Message "must reference an actual approver in launch-ready mode"
            }
        }
    }
}

$errorCount = @($script:Findings | Where-Object { $_.severity -eq "error" }).Count
$warningCount = @($script:Findings | Where-Object { $_.severity -eq "warning" }).Count
$status = if ($errorCount -eq 0) { "PASS" } else { "FAIL" }

$summary = New-Object "System.Collections.Hashtable"
$summary["errors"] = $errorCount
$summary["warnings"] = $warningCount

$result = New-Object "System.Collections.Hashtable"
$result["schema_version"] = "hackthecart.support_ops_live_check.v1"
$result["generated_at_utc"] = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
$result["evidence_path"] = $resolvedEvidencePath
$result["require_launch_ready"] = [bool]$RequireLaunchReady
$result["status"] = $status
$result["summary"] = $summary
$result["findings"] = $script:Findings.ToArray()

$textLines = New-Object System.Collections.Generic.List[string]
$textLines.Add("status=$status") | Out-Null
$textLines.Add("require_launch_ready=$([bool]$RequireLaunchReady)") | Out-Null
$textLines.Add("evidence_path=$resolvedEvidencePath") | Out-Null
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
    }
    else {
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
    }
    else {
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
