param(
    [string]$RootDir = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\\..\\..")).Path
}

$LegalDir = Join-Path $RootDir "hackthecart\\legal"
if (-not (Test-Path $LegalDir)) {
    throw "[support-inbox] legal directory not found at $LegalDir"
}

$failures = New-Object System.Collections.Generic.List[string]

function Add-Failure {
    param([string]$Message)
    $script:failures.Add($Message)
}

function Read-Doc {
    param([string]$RelativePath)
    $path = Join-Path $LegalDir $RelativePath
    if (-not (Test-Path $path)) {
        Add-Failure("${RelativePath}: missing file")
        return ""
    }
    return Get-Content -Path $path -Raw
}

function Assert-ContainsLiteral {
    param(
        [string]$RelativePath,
        [string]$Needle,
        [string]$Reason
    )
    $content = Read-Doc -RelativePath $RelativePath
    if ([string]::IsNullOrEmpty($content)) {
        return
    }
    if ($content.IndexOf($Needle, [System.StringComparison]::Ordinal) -lt 0) {
        Add-Failure("${RelativePath}: missing '$Needle' ($Reason)")
    }
}

function Assert-ContainsRegex {
    param(
        [string]$RelativePath,
        [string]$Pattern,
        [string]$Reason
    )
    $content = Read-Doc -RelativePath $RelativePath
    if ([string]::IsNullOrEmpty($content)) {
        return
    }
    if ($content -notmatch $Pattern) {
        Add-Failure("${RelativePath}: missing pattern '$Pattern' ($Reason)")
    }
}

$requiredAliases = @(
    "support@hackthecart.app",
    "privacy@hackthecart.app",
    "dmca@hackthecart.app",
    "legal@hackthecart.app",
    "security@hackthecart.app",
    "abuse@hackthecart.app"
)

foreach ($alias in $requiredAliases) {
    Assert-ContainsLiteral -RelativePath "INBOX_ROUTING.md" -Needle $alias -Reason "required inbox alias must be listed"
}

# Runbook section checks.
$requiredHeadings = @{
    "INBOX_ROUTING.md" = @("## Objective", "## Required Inboxes", "## Rotation", "## Escalation")
    "SUPPORT_INBOX_MONITORING_RUNBOOK.md" = @(
        "## Objective",
        "## Daily Monitoring",
        "## Weekly Workflow Reminder",
        "## Monthly Workflow Reminder",
        "## Automation",
        "## Escalation"
    )
    "DMCA_RUNBOOK.md" = @(
        "## Objective",
        "## Intake",
        "## Validation",
        "## Action",
        "## Counter-Notice",
        "## SLA Targets",
        "## Staffing",
        "## Evidence Retention"
    )
    "CEASE_AND_DESIST_RUNBOOK.md" = @(
        "## Objective",
        "## Intake",
        "## Triage",
        "## Containment",
        "## Decision",
        "## SLA Targets",
        "## Ownership"
    )
    "MAP_TAKEDOWN_RUNBOOK.md" = @(
        "## Purpose",
        "## Intake",
        "## Review",
        "## Action",
        "## Audit",
        "## Staffing"
    )
    "SECURITY_ONCALL_ROTATION.md" = @(
        "## Rotation Model",
        "## Coverage",
        "## Responsibilities",
        "## Handoffs"
    )
}

foreach ($entry in $requiredHeadings.GetEnumerator()) {
    foreach ($heading in $entry.Value) {
        Assert-ContainsLiteral -RelativePath $entry.Key -Needle $heading -Reason "runbook structure check"
    }
}

# Alias coverage checks across routing + owning docs.
$aliasCoverage = @{
    "support@hackthecart.app" = @("INBOX_ROUTING.md", "DMCA_RUNBOOK.md", "SUPPORT_INBOX_MONITORING_RUNBOOK.md")
    "privacy@hackthecart.app" = @("INBOX_ROUTING.md", "PRIVACY_POLICY.md", "SUPPORT_INBOX_MONITORING_RUNBOOK.md")
    "dmca@hackthecart.app" = @("INBOX_ROUTING.md", "DMCA_RUNBOOK.md")
    "legal@hackthecart.app" = @("INBOX_ROUTING.md", "CEASE_AND_DESIST_RUNBOOK.md", "MAP_TAKEDOWN_RUNBOOK.md")
    "security@hackthecart.app" = @("INBOX_ROUTING.md", "SECURITY_ONCALL_ROTATION.md", "SUPPORT_INBOX_MONITORING_RUNBOOK.md")
    "abuse@hackthecart.app" = @("INBOX_ROUTING.md", "MAP_TAKEDOWN_RUNBOOK.md", "ACCEPTABLE_USE.md")
}

foreach ($entry in $aliasCoverage.GetEnumerator()) {
    $alias = $entry.Key
    foreach ($doc in $entry.Value) {
        Assert-ContainsLiteral -RelativePath $doc -Needle $alias -Reason "alias coverage check"
    }
}

# Routing monitoring commitments.
Assert-ContainsLiteral -RelativePath "INBOX_ROUTING.md" -Needle "08:00-20:00 America/Chicago" -Reason "primary response window"
Assert-ContainsLiteral -RelativePath "INBOX_ROUTING.md" -Needle "48 hours" -Reason "acknowledgement SLA"

# Domain drift check for operational runbooks.
$domainDriftPattern = "@hackthecart\.com"
$domainDriftFiles = @(
    "INBOX_ROUTING.md",
    "SUPPORT_INBOX_MONITORING_RUNBOOK.md",
    "DMCA_RUNBOOK.md",
    "CEASE_AND_DESIST_RUNBOOK.md",
    "MAP_TAKEDOWN_RUNBOOK.md",
    "SECURITY_ONCALL_ROTATION.md"
)

foreach ($doc in $domainDriftFiles) {
    $content = Read-Doc -RelativePath $doc
    if ([string]::IsNullOrEmpty($content)) {
        continue
    }
    if ($content -match $domainDriftPattern) {
        Add-Failure("${doc}: contains @hackthecart.com (expected @hackthecart.app aliases)")
    }
}

if ($failures.Count -gt 0) {
    Write-Host "[support-inbox] failed: $($failures.Count) issue(s)"
    foreach ($failure in $failures) {
        Write-Host " - $failure"
    }
    exit 1
}

Write-Host "[support-inbox] OK: alias routing + runbook monitoring checks passed"
