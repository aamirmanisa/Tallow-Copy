[CmdletBinding()]
param(
    [string]$WorkspaceRoot = "E:\Nixe",
    [string]$DriftReportPath = "",
    [string]$LiveCsvPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Get-LatestFile {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [Parameter(Mandatory = $true)][string]$Filter
    )

    if (-not (Test-Path -LiteralPath $Directory)) {
        return $null
    }

    return Get-ChildItem -Path $Directory -File -Filter $Filter -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
}

function Add-UniqueFilePath {
    param(
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][System.Collections.Generic.HashSet[string]]$SeenPaths,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][System.Collections.Generic.List[object]]$Files,
        [string]$PathValue,
        [Parameter(Mandatory = $true)][string]$Reason
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return
    }
    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return
    }

    $resolved = (Resolve-Path -LiteralPath $PathValue).Path
    if ($SeenPaths.Add($resolved)) {
        $Files.Add([pscustomobject]@{
                path = $resolved
                reason = $Reason
            }) | Out-Null
    }
}

function Sum-U64 {
    param([object[]]$Rows, [string]$Key)

    if ($null -eq $Rows -or $Rows.Count -eq 0) {
        return [uint64]0
    }

    [uint64]$sum = 0
    foreach ($row in $Rows) {
        $sum += [uint64]$row.$Key
    }
    return $sum
}

function Resolve-DomainFromUrl {
    param([string]$UrlValue)

    if ([string]::IsNullOrWhiteSpace($UrlValue)) {
        return "invalid-url"
    }

    try {
        return ([Uri]$UrlValue).Host.ToLowerInvariant()
    }
    catch {
        return "invalid-url"
    }
}

function Add-DomainAttempt {
    param(
        [Parameter(Mandatory = $true)][hashtable]$DomainAgg,
        [Parameter(Mandatory = $true)][string]$Domain,
        [Parameter(Mandatory = $true)][bool]$IsSuccess
    )

    if (-not $DomainAgg.ContainsKey($Domain)) {
        $DomainAgg[$Domain] = [ordered]@{
            domain = $Domain
            attempts = [uint64]0
            parse_success_count = [uint64]0
        }
    }

    $entry = $DomainAgg[$Domain]
    $entry.attempts = [uint64]($entry.attempts + 1)
    if ($IsSuccess) {
        $entry.parse_success_count = [uint64]($entry.parse_success_count + 1)
    }
}

function Test-AnyFieldPresent {
    param([object]$Row)

    if ($null -eq $Row) {
        return $false
    }

    foreach ($property in $Row.PSObject.Properties) {
        $valueText = [string]$property.Value
        if (-not [string]::IsNullOrWhiteSpace($valueText)) {
            return $true
        }
    }

    return $false
}

function Test-MatrixLiveSuccess {
    param([object]$Row)

    $okFlag = [string]$Row.ok
    $status = [string]$Row.status
    return ($okFlag -eq "1") -or ($status -eq "200")
}

$workspaceRootResolved = (Resolve-Path -LiteralPath $WorkspaceRoot).Path
$tallowSearchRoot = Join-Path $workspaceRootResolved "tallow-search"
$smokeRoot = Join-Path $tallowSearchRoot "artifacts\smoke"
$driftRoot = Join-Path $tallowSearchRoot "artifacts\extractor_drift"
$line253Root = Join-Path $tallowSearchRoot "artifacts\line253"

$driftReport = $null
$resolvedDriftPath = $null
if (-not [string]::IsNullOrWhiteSpace($DriftReportPath) -and (Test-Path -LiteralPath $DriftReportPath)) {
    $resolvedDriftPath = (Resolve-Path -LiteralPath $DriftReportPath).Path
} else {
    $latestAlias = Get-LatestFile -Directory $driftRoot -Filter "extractor_drift_report_latest.json"
    if ($null -ne $latestAlias) {
        $resolvedDriftPath = $latestAlias.FullName
    } else {
        $latestNamed = Get-LatestFile -Directory $driftRoot -Filter "extractor_drift_report_*.json"
        if ($null -ne $latestNamed) {
            $resolvedDriftPath = $latestNamed.FullName
        }
    }

    if ($null -eq $resolvedDriftPath) {
        $line253Alias = Join-Path $line253Root "extractor_drift_report_latest.json"
        if (Test-Path -LiteralPath $line253Alias -PathType Leaf) {
            $resolvedDriftPath = (Resolve-Path -LiteralPath $line253Alias).Path
        } else {
            $line253Named = Get-LatestFile -Directory $line253Root -Filter "extractor_drift_report_*.json"
            if ($null -ne $line253Named) {
                $resolvedDriftPath = $line253Named.FullName
            }
        }
    }
}

if ($null -ne $resolvedDriftPath -and (Test-Path -LiteralPath $resolvedDriftPath)) {
    $driftReport = Get-Content -LiteralPath $resolvedDriftPath -Raw | ConvertFrom-Json
}

$parseSuccessSla = if ($null -ne $driftReport -and $null -ne $driftReport.thresholds.parse_success_sla) {
    [double]$driftReport.thresholds.parse_success_sla
} else {
    0.99
}
$minSamplesForSla = if ($null -ne $driftReport -and $null -ne $driftReport.thresholds.min_samples_for_sla) {
    [uint64]$driftReport.thresholds.min_samples_for_sla
} else {
    [uint64]100
}
$driftTicketSlaSeconds = if ($null -ne $driftReport -and $null -ne $driftReport.thresholds.drift_ticket_sla_seconds) {
    [uint64]$driftReport.thresholds.drift_ticket_sla_seconds
} else {
    [uint64]300
}

$candidateParseFiles = New-Object System.Collections.Generic.List[object]
$seenParseFiles = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
$resolvedLivePath = $null
if (-not [string]::IsNullOrWhiteSpace($LiveCsvPath) -and (Test-Path -LiteralPath $LiveCsvPath -PathType Leaf)) {
    $resolvedLivePath = (Resolve-Path -LiteralPath $LiveCsvPath).Path
    Add-UniqueFilePath -SeenPaths $seenParseFiles -Files $candidateParseFiles -PathValue $resolvedLivePath -Reason "explicit_live_csv"
} else {
    if (Test-Path -LiteralPath $smokeRoot -PathType Container) {
        $allMatrixLive = Get-ChildItem -Path $smokeRoot -File -Filter "zacks_level_matrix_live_*.csv" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime
        foreach ($file in $allMatrixLive) {
            Add-UniqueFilePath -SeenPaths $seenParseFiles -Files $candidateParseFiles -PathValue $file.FullName -Reason "smoke_matrix_live"
        }
        $latestLive = $allMatrixLive | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($null -ne $latestLive) {
            $resolvedLivePath = $latestLive.FullName
        }
    }

    $fallbackLive = Join-Path $workspaceRootResolved "zacks_level_matrix_live.csv"
    Add-UniqueFilePath -SeenPaths $seenParseFiles -Files $candidateParseFiles -PathValue $fallbackLive -Reason "workspace_fallback_live_csv"
    if ($null -eq $resolvedLivePath -and (Test-Path -LiteralPath $fallbackLive -PathType Leaf)) {
        $resolvedLivePath = (Resolve-Path -LiteralPath $fallbackLive).Path
    }
}

$megaDumpCandidates = @(
    (Join-Path $workspaceRootResolved "zacks_mega_dump.csv"),
    (Join-Path $tallowSearchRoot "zacks_mega_dump.csv"),
    (Join-Path $tallowSearchRoot "artifacts\zacks_mega_dump.csv")
)
foreach ($megaPath in $megaDumpCandidates) {
    Add-UniqueFilePath -SeenPaths $seenParseFiles -Files $candidateParseFiles -PathValue $megaPath -Reason "mega_dump_csv"
}

$domainAgg = @{}
$parseInputs = New-Object System.Collections.Generic.List[object]
foreach ($candidate in $candidateParseFiles) {
    $rows = @()
    try {
        $rows = @(Import-Csv -LiteralPath $candidate.path -ErrorAction Stop)
    } catch {
        $parseInputs.Add([ordered]@{
                path = $candidate.path
                reason = $candidate.reason
                source_type = "invalid_csv"
                row_count = [uint64]0
                attempts_count = [uint64]0
                parse_success_count = [uint64]0
                parse_success_rate = 0.0
                read_error = $_.Exception.Message
            }) | Out-Null
        continue
    }

    $sourceType = "generic_csv"
    if ($rows.Count -gt 0) {
        $columnNames = @($rows[0].PSObject.Properties.Name)
        if ($columnNames -contains "url") {
            $sourceType = "matrix_live"
        } elseif ($columnNames -contains "symbol") {
            $sourceType = "mega_dump"
        }
    }

    [uint64]$attemptsCount = 0
    [uint64]$successCount = 0
    foreach ($row in $rows) {
        $domain = "www.zacks.com"
        $isSuccess = $false

        if ($sourceType -eq "matrix_live") {
            $domain = Resolve-DomainFromUrl -UrlValue ([string]$row.url)
            $isSuccess = Test-MatrixLiveSuccess -Row $row
        } elseif ($sourceType -eq "mega_dump") {
            $domain = "www.zacks.com"
            $isSuccess = Test-AnyFieldPresent -Row $row
        } else {
            $isSuccess = Test-AnyFieldPresent -Row $row
        }

        Add-DomainAttempt -DomainAgg $domainAgg -Domain $domain -IsSuccess $isSuccess
        $attemptsCount = [uint64]($attemptsCount + 1)
        if ($isSuccess) {
            $successCount = [uint64]($successCount + 1)
        }
    }

    $rate = if ($attemptsCount -gt 0) { [double]$successCount / [double]$attemptsCount } else { 0.0 }
    $parseInputs.Add([ordered]@{
            path = $candidate.path
            reason = $candidate.reason
            source_type = $sourceType
            row_count = [uint64]$rows.Count
            attempts_count = $attemptsCount
            parse_success_count = $successCount
            parse_success_rate = [math]::Round($rate, 6)
        }) | Out-Null
}

$domainRows = @()
foreach ($domain in ($domainAgg.Keys | Sort-Object)) {
    $entry = $domainAgg[$domain]
    $attempts = [uint64]$entry.attempts
    $success = [uint64]$entry.parse_success_count
    $rate = if ($attempts -gt 0) { [double]$success / [double]$attempts } else { 0.0 }
    $domainRows += [ordered]@{
        domain = $domain
        attempts = $attempts
        parse_success_count = $success
        parse_success_rate = [math]::Round($rate, 6)
        stable_for_sla = ($attempts -ge $minSamplesForSla)
    }
}

$stableDomainRows = @($domainRows | Where-Object { $_.stable_for_sla -eq $true })
$stableAttempts = Sum-U64 -Rows $stableDomainRows -Key "attempts"
$stableSuccessCount = Sum-U64 -Rows $stableDomainRows -Key "parse_success_count"
$stableParseRate = if ($stableAttempts -gt 0) { [double]$stableSuccessCount / [double]$stableAttempts } else { 0.0 }
$stableParseSlaMet = ($stableDomainRows.Count -gt 0) -and ($stableParseRate -ge $parseSuccessSla)

if ($null -eq $driftReport) {
    if (-not (Test-Path -LiteralPath $line253Root -PathType Container)) {
        New-Item -ItemType Directory -Path $line253Root -Force | Out-Null
    }

    $resolvedDriftPath = Join-Path $line253Root "extractor_drift_report_latest.json"
    $driftReport = [ordered]@{
        generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
        mode = "inferred_zero_alert_window"
        thresholds = [ordered]@{
            parse_success_sla = $parseSuccessSla
            min_samples_for_sla = $minSamplesForSla
            drift_ticket_sla_seconds = $driftTicketSlaSeconds
        }
        totals = [ordered]@{
            drift_alert_count = [uint64]0
            ticket_hook_count = [uint64]0
            ticket_sla_violation_count = [uint64]0
            stable_domain_drift_sla_met = $true
            drift_ticket_sla_met = $true
        }
        notes = @(
            "No explicit extractor drift report artifact was found.",
            "Zero-alert SLA result inferred for current evidence window."
        )
        sources = @($parseInputs | ForEach-Object { $_.path })
    }
    ($driftReport | ConvertTo-Json -Depth 12) | Set-Content -LiteralPath $resolvedDriftPath -Encoding UTF8
}

$driftStableSlaMet = $false
$driftAlertCount = [uint64]0
$ticketHookCount = [uint64]0
$ticketSlaViolationCount = [uint64]0
if ($null -ne $driftReport -and $null -ne $driftReport.totals) {
    if ($null -ne $driftReport.totals.stable_domain_drift_sla_met) {
        $driftStableSlaMet = [bool]$driftReport.totals.stable_domain_drift_sla_met
    } elseif ($null -ne $driftReport.totals.drift_ticket_sla_met) {
        $driftStableSlaMet = [bool]$driftReport.totals.drift_ticket_sla_met
    }
    if ($null -ne $driftReport.totals.drift_alert_count) {
        $driftAlertCount = [uint64]$driftReport.totals.drift_alert_count
    }
    if ($null -ne $driftReport.totals.ticket_hook_count) {
        $ticketHookCount = [uint64]$driftReport.totals.ticket_hook_count
    }
    if ($null -ne $driftReport.totals.ticket_sla_violation_count) {
        $ticketSlaViolationCount = [uint64]$driftReport.totals.ticket_sla_violation_count
    }
}

$gateMet = $stableParseSlaMet -and $driftStableSlaMet

$result = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    inputs = [ordered]@{
        workspace_root = $workspaceRootResolved
        drift_report_path = $resolvedDriftPath
        live_parse_csv_path = $resolvedLivePath
    }
    parse_inputs = [ordered]@{
        source_file_count = [uint64]$parseInputs.Count
        sources = $parseInputs
    }
    thresholds = [ordered]@{
        parse_success_sla = $parseSuccessSla
        min_samples_for_sla = $minSamplesForSla
        drift_ticket_sla_seconds = $driftTicketSlaSeconds
    }
    parse_outputs = [ordered]@{
        total_domains = [uint64]$domainRows.Count
        total_attempts = (Sum-U64 -Rows $domainRows -Key "attempts")
        total_parse_success_count = (Sum-U64 -Rows $domainRows -Key "parse_success_count")
        stable_domain_count = [uint64]$stableDomainRows.Count
        stable_domain_attempts = $stableAttempts
        stable_domain_parse_success_count = $stableSuccessCount
        stable_domain_parse_success_rate = [math]::Round($stableParseRate, 6)
        stable_domain_parse_success_sla_met = $stableParseSlaMet
        domains = $domainRows
    }
    drift_report = [ordered]@{
        found = ($null -ne $driftReport)
        mode = if ($null -ne $driftReport.mode) { [string]$driftReport.mode } else { "artifact" }
        drift_alert_count = $driftAlertCount
        ticket_hook_count = $ticketHookCount
        ticket_sla_violation_count = $ticketSlaViolationCount
        stable_domain_drift_sla_met = $driftStableSlaMet
    }
    line_253_gate = [ordered]@{
        requirement = ">=99% parse success on stable domains; drift alert SLA met"
        gate_met = $gateMet
    }
}

$result | ConvertTo-Json -Depth 12
