[CmdletBinding()]
param(
    [string]$RepoRoot = "E:/Nixe",
    [string]$ExtractorGateScriptPath = "",
    [string]$DriftReportPath = "",
    [string]$LiveCsvPath = "",
    [string]$OutputDir = "",
    [string]$SwarmReportPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function ConvertTo-BoolValue {
    param(
        [Parameter(Mandatory = $false)][object]$Value,
        [bool]$Default = $false
    )

    if ($null -eq $Value) {
        return $Default
    }

    $text = $Value.ToString().Trim().ToLowerInvariant()
    switch ($text) {
        "true" { return $true }
        "1" { return $true }
        "yes" { return $true }
        "y" { return $true }
        "false" { return $false }
        "0" { return $false }
        "no" { return $false }
        "n" { return $false }
        "" { return $false }
        default { return $Default }
    }
}

function ConvertTo-DoubleValue {
    param(
        [Parameter(Mandatory = $false)][object]$Value,
        [double]$Default = 0.0
    )

    if ($null -eq $Value) {
        return $Default
    }

    $parsed = 0.0
    if ([double]::TryParse($Value.ToString(), [System.Globalization.NumberStyles]::Float, [System.Globalization.CultureInfo]::InvariantCulture, [ref]$parsed)) {
        return $parsed
    }

    return $Default
}

function ConvertTo-U64Value {
    param(
        [Parameter(Mandatory = $false)][object]$Value,
        [UInt64]$Default = 0
    )

    if ($null -eq $Value) {
        return $Default
    }

    $parsed = [UInt64]0
    if ([UInt64]::TryParse($Value.ToString(), [ref]$parsed)) {
        return $parsed
    }

    return $Default
}

function Resolve-ExistingFile {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [Parameter(Mandatory = $true)][string]$Description
    )

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        throw "$Description not found: $PathValue"
    }

    return (Resolve-Path -LiteralPath $PathValue).Path
}

function Resolve-OptionalFile {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return $null
    }

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        throw "Optional file path does not exist: $PathValue"
    }

    return (Resolve-Path -LiteralPath $PathValue).Path
}

function Format-NullableText {
    param([Parameter(Mandatory = $false)][object]$Value)

    if ($null -eq $Value) {
        return "null"
    }

    $text = [string]$Value
    if ([string]::IsNullOrWhiteSpace($text)) {
        return "null"
    }

    return $text
}

$RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)

if ([string]::IsNullOrWhiteSpace($ExtractorGateScriptPath)) {
    $ExtractorGateScriptPath = Join-Path $RepoRoot "scripts/extractor_sla_gate.ps1"
}
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot "tallow-search/artifacts/line253"
}
if ([string]::IsNullOrWhiteSpace($SwarmReportPath)) {
    $SwarmReportPath = Join-Path $RepoRoot "tallow-search/artifacts/swarm3/U6_line253.md"
}

$ExtractorGateScriptPath = Resolve-ExistingFile -PathValue $ExtractorGateScriptPath -Description "Extractor gate script"
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
$SwarmReportPath = [System.IO.Path]::GetFullPath($SwarmReportPath)
$resolvedDriftPath = Resolve-OptionalFile -PathValue $DriftReportPath
$resolvedLiveCsvPath = Resolve-OptionalFile -PathValue $LiveCsvPath

if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

$swarmReportDir = Split-Path -Parent $SwarmReportPath
if (-not (Test-Path -LiteralPath $swarmReportDir -PathType Container)) {
    New-Item -ItemType Directory -Path $swarmReportDir -Force | Out-Null
}

$extractorArgs = @{
    WorkspaceRoot = $RepoRoot
}
if ($null -ne $resolvedDriftPath) {
    $extractorArgs["DriftReportPath"] = $resolvedDriftPath
}
if ($null -ne $resolvedLiveCsvPath) {
    $extractorArgs["LiveCsvPath"] = $resolvedLiveCsvPath
}

$rawGateJsonText = (& $ExtractorGateScriptPath @extractorArgs | Out-String).Trim()
if ([string]::IsNullOrWhiteSpace($rawGateJsonText)) {
    throw "extractor_sla_gate.ps1 returned no JSON output."
}

$gate = $rawGateJsonText | ConvertFrom-Json

$parseSuccessSla = ConvertTo-DoubleValue -Value $gate.thresholds.parse_success_sla -Default 0.99
$minSamplesForSla = ConvertTo-U64Value -Value $gate.thresholds.min_samples_for_sla -Default 100
$stableDomainCount = ConvertTo-U64Value -Value $gate.parse_outputs.stable_domain_count
$stableDomainAttempts = ConvertTo-U64Value -Value $gate.parse_outputs.stable_domain_attempts
$stableDomainSuccessCount = ConvertTo-U64Value -Value $gate.parse_outputs.stable_domain_parse_success_count
$stableParseRate = ConvertTo-DoubleValue -Value $gate.parse_outputs.stable_domain_parse_success_rate
$parseSlaMet = ConvertTo-BoolValue -Value $gate.parse_outputs.stable_domain_parse_success_sla_met

$driftReportFound = ConvertTo-BoolValue -Value $gate.drift_report.found
$driftReportMode = [string]$gate.drift_report.mode
$driftAlertCount = ConvertTo-U64Value -Value $gate.drift_report.drift_alert_count
$ticketHookCount = ConvertTo-U64Value -Value $gate.drift_report.ticket_hook_count
$ticketSlaViolationCount = ConvertTo-U64Value -Value $gate.drift_report.ticket_sla_violation_count
$driftSlaMet = ConvertTo-BoolValue -Value $gate.drift_report.stable_domain_drift_sla_met
$parseSourceFileCount = ConvertTo-U64Value -Value $gate.parse_inputs.source_file_count

$line253GateMet = ConvertTo-BoolValue -Value $gate.line_253_gate.gate_met
$gateStatus = if ($line253GateMet) { "PASS" } else { "FAIL" }

$blockingReasons = @()
if (-not $parseSlaMet) {
    if ($stableDomainCount -eq 0) {
        $blockingReasons += "No stable domains met min_samples_for_sla=$minSamplesForSla, so parse SLA cannot be satisfied."
    } else {
        $blockingReasons += ("Stable-domain parse success was {0:P3}, below SLA {1:P3}." -f $stableParseRate, $parseSuccessSla)
    }
}
if (-not $driftSlaMet) {
    if (-not $driftReportFound) {
        $blockingReasons += "No drift report artifact was found, so drift alert SLA cannot be validated."
    } elseif ($ticketSlaViolationCount -gt 0) {
        $blockingReasons += "Drift ticket SLA violations were observed."
    } else {
        $blockingReasons += "Drift SLA was not met according to drift report totals."
    }
}
if (($blockingReasons.Count -eq 0) -and (-not $line253GateMet)) {
    $blockingReasons += "Composite line 253 gate is false."
}

$domainRows = @()
foreach ($domainRow in @($gate.parse_outputs.domains)) {
    $attempts = ConvertTo-U64Value -Value $domainRow.attempts
    $successCount = ConvertTo-U64Value -Value $domainRow.parse_success_count
    $domainRate = ConvertTo-DoubleValue -Value $domainRow.parse_success_rate
    $domainRows += [PSCustomObject]@{
        domain = [string]$domainRow.domain
        attempts = $attempts
        parse_success_count = $successCount
        parse_success_rate = [math]::Round($domainRate, 6)
        parse_success_pct = [math]::Round($domainRate * 100.0, 3)
        stable_for_sla = ConvertTo-BoolValue -Value $domainRow.stable_for_sla
    }
}

$rawJsonPath = Join-Path $OutputDir "line253_gate_raw.json"
$summaryJsonPath = Join-Path $OutputDir "line253_gate_summary.json"
$domainsCsvPath = Join-Path $OutputDir "line253_domains.csv"

($gate | ConvertTo-Json -Depth 12) | Set-Content -LiteralPath $rawJsonPath -Encoding UTF8
$domainRows |
    Select-Object domain, attempts, parse_success_count, parse_success_rate, parse_success_pct, stable_for_sla |
    Export-Csv -LiteralPath $domainsCsvPath -NoTypeInformation -Encoding UTF8

$summary = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    checklist_line = 253
    requirement = ">=99% parse success on stable domains; drift alert SLA met"
    line_253_gate_met = $line253GateMet
    gate_status = $gateStatus
    parse = [ordered]@{
        parse_success_pct = [math]::Round($stableParseRate * 100.0, 3)
        parse_success_sla_pct = [math]::Round($parseSuccessSla * 100.0, 3)
        parse_success_sla_met = $parseSlaMet
        min_samples_for_sla = $minSamplesForSla
        stable_domain_count = $stableDomainCount
        stable_domain_attempts = $stableDomainAttempts
        stable_domain_parse_success_count = $stableDomainSuccessCount
        total_domains = ConvertTo-U64Value -Value $gate.parse_outputs.total_domains
        total_attempts = ConvertTo-U64Value -Value $gate.parse_outputs.total_attempts
    }
    drift = [ordered]@{
        drift_report_found = $driftReportFound
        drift_report_mode = $driftReportMode
        stable_domain_drift_sla_met = $driftSlaMet
        drift_alert_count = $driftAlertCount
        ticket_hook_count = $ticketHookCount
        ticket_sla_violation_count = $ticketSlaViolationCount
    }
    blocking_reasons = $blockingReasons
    inputs = [ordered]@{
        extractor_gate_script_path = $ExtractorGateScriptPath
        workspace_root = $gate.inputs.workspace_root
        live_parse_csv_path = $gate.inputs.live_parse_csv_path
        drift_report_path = $gate.inputs.drift_report_path
        parse_source_file_count = $parseSourceFileCount
    }
    evidence_files = [ordered]@{
        raw_gate_json = $rawJsonPath
        domains_csv = $domainsCsvPath
        summary_json = $summaryJsonPath
    }
}

($summary | ConvertTo-Json -Depth 12) | Set-Content -LiteralPath $summaryJsonPath -Encoding UTF8

$reportGeneratedAt = (Get-Date).ToUniversalTime().ToString("o")
$reportLines = @(
    "# U6 Line 253 Validation Report",
    "",
    '- Checklist line: `253`',
    ('- Generated (UTC): `{0}`' -f $reportGeneratedAt),
    '- Requirement: `>=99% parse success on stable domains; drift alert SLA met`',
    "",
    "## Gate Verdict",
    ('- line_253_gate_met: `{0}`' -f $line253GateMet),
    ('- gate_status: **{0}**' -f $gateStatus),
    "",
    "## Parse Success on Stable Domains",
    ('- parse_success_pct: `{0}%`' -f [math]::Round($stableParseRate * 100.0, 3)),
    ('- parse_success_sla_pct: `{0}%`' -f [math]::Round($parseSuccessSla * 100.0, 3)),
    ('- parse_success_sla_met: `{0}`' -f $parseSlaMet),
    ('- min_samples_for_sla: `{0}`' -f $minSamplesForSla),
    ('- stable_domain_count: `{0}`' -f $stableDomainCount),
    ('- stable_domain_attempts: `{0}`' -f $stableDomainAttempts),
    ('- stable_domain_parse_success_count: `{0}`' -f $stableDomainSuccessCount),
    "",
    "## Drift Alert SLA",
    ('- drift_report_found: `{0}`' -f $driftReportFound),
    ('- drift_report_mode: `{0}`' -f (Format-NullableText -Value $driftReportMode)),
    ('- stable_domain_drift_sla_met: `{0}`' -f $driftSlaMet),
    ('- drift_alert_count: `{0}`' -f $driftAlertCount),
    ('- ticket_hook_count: `{0}`' -f $ticketHookCount),
    ('- ticket_sla_violation_count: `{0}`' -f $ticketSlaViolationCount),
    "",
    "## Inputs Used",
    ('- extractor_gate_script_path: `{0}`' -f $ExtractorGateScriptPath),
    ('- live_parse_csv_path: `{0}`' -f (Format-NullableText -Value $gate.inputs.live_parse_csv_path)),
    ('- drift_report_path: `{0}`' -f (Format-NullableText -Value $gate.inputs.drift_report_path)),
    ('- parse_source_file_count: `{0}`' -f $parseSourceFileCount),
    "",
    "## Blocking Reasons"
)

if ($blockingReasons.Count -eq 0) {
    $reportLines += "- none"
} else {
    foreach ($reason in $blockingReasons) {
        $reportLines += ("- {0}" -f $reason)
    }
}

$reportLines += @(
    "",
    "## Evidence Files",
    ('- `{0}`' -f $rawJsonPath),
    ('- `{0}`' -f $summaryJsonPath),
    ('- `{0}`' -f $domainsCsvPath),
    "",
    "No checklist file edits were performed."
)

$reportLines | Set-Content -LiteralPath $SwarmReportPath -Encoding UTF8

Write-Host ("line253 gate status: {0}" -f $gateStatus)
Write-Host ("RAW: {0}" -f $rawJsonPath)
Write-Host ("SUM: {0}" -f $summaryJsonPath)
Write-Host ("CSV: {0}" -f $domainsCsvPath)
Write-Host ("MD:  {0}" -f $SwarmReportPath)
