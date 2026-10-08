[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$DatabaseUrl = "",
    [ValidateRange(1, 720)]
    [int]$WindowHours = 24,
    [ValidateRange(0, 1)]
    [double]$MaxDuplicateRatio = 0.10,
    [ValidateRange(0, 1)]
    [double]$MaxFailureRatio = 0.20,
    [string]$SqlScriptPath = "",
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = "",
    [string]$AdminSection2SignoffPath = "",
    [string]$AdminSection10SignoffPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false

$EXIT_PASS = 0
$EXIT_FAIL = 1

function Ensure-ParentDirectory {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    $parent = Split-Path -Parent $PathValue
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
}

function Format-InvariantNumber {
    param([double]$Value)
    return $Value.ToString("0.################", [System.Globalization.CultureInfo]::InvariantCulture)
}

function Parse-JsonOrNull {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue) -or -not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return $null
    }

    try {
        return Get-Content -LiteralPath $PathValue -Raw | ConvertFrom-Json -ErrorAction Stop
    }
    catch {
        return $null
    }
}

function Normalize-AbsolutePath {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return ""
    }

    try {
        return [System.IO.Path]::GetFullPath($PathValue)
    }
    catch {
        return $PathValue
    }
}

function Test-JsonHasLineKey {
    param(
        $JsonObject,
        [string]$LineKey
    )

    if ($null -eq $JsonObject) {
        return $false
    }

    if (-not ($JsonObject.PSObject.Properties.Name -contains "line_signoff")) {
        return $false
    }

    if ([string]::IsNullOrWhiteSpace($LineKey)) {
        return @($JsonObject.line_signoff).Count -gt 0
    }

    $row = @($JsonObject.line_signoff | Where-Object { ([string]$_.line_key) -eq $LineKey } | Select-Object -First 1)
    return $row.Count -gt 0
}

function Resolve-LatestSignoffPath {
    param(
        [string]$InputPath,
        [string]$DefaultPath,
        [string]$SignoffRoot,
        [string[]]$Patterns,
        [string]$ExpectedLineKey
    )

    $candidateMap = @{}

    function Add-Candidate {
        param(
            [hashtable]$Map,
            [string]$PathValue,
            [string]$Source
        )

        if ([string]::IsNullOrWhiteSpace($PathValue)) {
            return
        }

        $normalized = Normalize-AbsolutePath -PathValue $PathValue
        if ([string]::IsNullOrWhiteSpace($normalized)) {
            return
        }

        if ($Map.ContainsKey($normalized)) {
            return
        }

        $exists = Test-Path -LiteralPath $normalized -PathType Leaf
        $lastWriteUtc = $null
        if ($exists) {
            try {
                $lastWriteUtc = (Get-Item -LiteralPath $normalized -ErrorAction Stop).LastWriteTimeUtc
            }
            catch {
                $lastWriteUtc = $null
            }
        }

        $Map[$normalized] = [pscustomobject]@{
            path = $normalized
            exists = $exists
            source = $Source
            last_write_utc = $lastWriteUtc
        }
    }

    Add-Candidate -Map $candidateMap -PathValue $InputPath -Source "explicit"
    Add-Candidate -Map $candidateMap -PathValue $DefaultPath -Source "default"

    if (-not [string]::IsNullOrWhiteSpace($SignoffRoot) -and (Test-Path -LiteralPath $SignoffRoot -PathType Container)) {
        foreach ($pattern in @($Patterns)) {
            if ([string]::IsNullOrWhiteSpace($pattern)) {
                continue
            }
            $files = @(Get-ChildItem -Path $SignoffRoot -File -Filter $pattern -ErrorAction SilentlyContinue)
            foreach ($file in $files) {
                Add-Candidate -Map $candidateMap -PathValue $file.FullName -Source ("search:{0}" -f $pattern)
            }
            $recursiveFiles = @(Get-ChildItem -Path $SignoffRoot -File -Filter $pattern -Recurse -ErrorAction SilentlyContinue)
            foreach ($file in $recursiveFiles) {
                Add-Candidate -Map $candidateMap -PathValue $file.FullName -Source ("search_recursive:{0}" -f $pattern)
            }
        }
    }

    $allCandidates = @($candidateMap.Values)
    $existing = @($allCandidates | Where-Object { $_.exists } | Sort-Object @{ Expression = "last_write_utc"; Descending = $true }, @{ Expression = "path"; Descending = $true })
    $explicitPath = Normalize-AbsolutePath -PathValue $InputPath
    $explicitExists = (-not [string]::IsNullOrWhiteSpace($explicitPath)) -and (Test-Path -LiteralPath $explicitPath -PathType Leaf)

    $selected = $null
    $resolutionMode = ""

    $freshest = if ($existing.Count -gt 0) { $existing[0] } else { $null }
    $latestAliasCandidates = @($existing | Where-Object {
            $fileName = [System.IO.Path]::GetFileNameWithoutExtension([string]$_.path)
            return $fileName -match "(?i)_latest($|_)"
        })
    $latestAlias = if ($latestAliasCandidates.Count -gt 0) { $latestAliasCandidates[0] } else { $null }
    $latestAliasSkewMinutes = $null
    if ($null -ne $freshest -and $null -ne $latestAlias -and $null -ne $freshest.last_write_utc -and $null -ne $latestAlias.last_write_utc) {
        $latestAliasSkewMinutes = [math]::Round([math]::Abs(($freshest.last_write_utc - $latestAlias.last_write_utc).TotalMinutes), 6)
    }

    $lineKeyCandidates = New-Object System.Collections.Generic.List[object]
    foreach ($candidate in $existing) {
        $json = Parse-JsonOrNull -PathValue $candidate.path
        if (Test-JsonHasLineKey -JsonObject $json -LineKey $ExpectedLineKey) {
            $lineKeyCandidates.Add($candidate) | Out-Null
        }
    }
    $lineKeySorted = @($lineKeyCandidates.ToArray() | Sort-Object @{ Expression = "last_write_utc"; Descending = $true }, @{ Expression = "path"; Descending = $true })
    $lineKeyFreshest = if ($lineKeySorted.Count -gt 0) { $lineKeySorted[0] } else { $null }
    $lineKeyLatestAliasCandidates = @($lineKeySorted | Where-Object {
            $fileName = [System.IO.Path]::GetFileNameWithoutExtension([string]$_.path)
            return $fileName -match "(?i)_latest($|_)"
        })
    $lineKeyLatestAlias = if ($lineKeyLatestAliasCandidates.Count -gt 0) { $lineKeyLatestAliasCandidates[0] } else { $null }
    $lineKeyLatestAliasSkewMinutes = $null
    if ($null -ne $lineKeyFreshest -and $null -ne $lineKeyLatestAlias -and $null -ne $lineKeyFreshest.last_write_utc -and $null -ne $lineKeyLatestAlias.last_write_utc) {
        $lineKeyLatestAliasSkewMinutes = [math]::Round([math]::Abs(($lineKeyFreshest.last_write_utc - $lineKeyLatestAlias.last_write_utc).TotalMinutes), 6)
    }

    if ($explicitExists) {
        $selected = $candidateMap[$explicitPath]
        $resolutionMode = "explicit"
    }
    else {
        if ($lineKeySorted.Count -gt 0) {
            if ($null -ne $lineKeyLatestAlias -and ($null -eq $lineKeyLatestAliasSkewMinutes -or $lineKeyLatestAliasSkewMinutes -le 60.0)) {
                $selected = $lineKeyLatestAlias
                $resolutionMode = if ([string]::IsNullOrWhiteSpace($InputPath)) { "auto_latest_linekey_alias" } else { "fallback_latest_linekey_alias" }
            }
            else {
                $selected = $lineKeyFreshest
                $resolutionMode = if ([string]::IsNullOrWhiteSpace($InputPath)) { "auto_latest_linekey" } else { "fallback_latest_linekey" }
            }
        }
        elseif ($existing.Count -gt 0) {
            if ($null -ne $latestAlias -and ($null -eq $latestAliasSkewMinutes -or $latestAliasSkewMinutes -le 60.0)) {
                $selected = $latestAlias
                $resolutionMode = if ([string]::IsNullOrWhiteSpace($InputPath)) { "auto_latest_alias_no_linekey" } else { "fallback_latest_alias_no_linekey" }
            } else {
                $selected = $freshest
                $resolutionMode = if ([string]::IsNullOrWhiteSpace($InputPath)) { "auto_latest" } else { "fallback_latest" }
            }
        }
    }

    if ($null -eq $selected) {
        if (-not [string]::IsNullOrWhiteSpace($InputPath)) {
            $selected = [pscustomobject]@{
                path = $explicitPath
                exists = $false
                source = "explicit_missing"
                last_write_utc = $null
            }
            $resolutionMode = "explicit_missing"
        }
        else {
            $defaultAbs = Normalize-AbsolutePath -PathValue $DefaultPath
            $selected = [pscustomobject]@{
                path = $defaultAbs
                exists = $false
                source = "default_missing"
                last_write_utc = $null
            }
            $resolutionMode = "default_missing"
        }
    }

    $candidateRows = @()
    foreach ($candidate in @($allCandidates | Sort-Object path)) {
        $candidateRows += [ordered]@{
            path = $candidate.path
            exists = [bool]$candidate.exists
            source = [string]$candidate.source
            last_write_utc = if ($null -ne $candidate.last_write_utc) { $candidate.last_write_utc.ToString("o") } else { "" }
        }
    }

    return [pscustomobject]@{
        selected_path = [string]$selected.path
        selected_exists = [bool]$selected.exists
        selected_source = [string]$selected.source
        selected_last_write_utc = if ($null -ne $selected.last_write_utc) { $selected.last_write_utc.ToString("o") } else { "" }
        resolution_mode = $resolutionMode
        freshest_path = if ($null -ne $freshest) { [string]$freshest.path } else { "" }
        freshest_last_write_utc = if ($null -ne $freshest -and $null -ne $freshest.last_write_utc) { $freshest.last_write_utc.ToString("o") } else { "" }
        latest_alias_path = if ($null -ne $latestAlias) { [string]$latestAlias.path } else { "" }
        latest_alias_last_write_utc = if ($null -ne $latestAlias -and $null -ne $latestAlias.last_write_utc) { $latestAlias.last_write_utc.ToString("o") } else { "" }
        latest_alias_skew_minutes = $latestAliasSkewMinutes
        freshest_linekey_path = if ($null -ne $lineKeyFreshest) { [string]$lineKeyFreshest.path } else { "" }
        freshest_linekey_last_write_utc = if ($null -ne $lineKeyFreshest -and $null -ne $lineKeyFreshest.last_write_utc) { $lineKeyFreshest.last_write_utc.ToString("o") } else { "" }
        latest_alias_linekey_path = if ($null -ne $lineKeyLatestAlias) { [string]$lineKeyLatestAlias.path } else { "" }
        latest_alias_linekey_last_write_utc = if ($null -ne $lineKeyLatestAlias -and $null -ne $lineKeyLatestAlias.last_write_utc) { $lineKeyLatestAlias.last_write_utc.ToString("o") } else { "" }
        latest_alias_linekey_skew_minutes = $lineKeyLatestAliasSkewMinutes
        candidate_count = $candidateRows.Count
        candidates = $candidateRows
    }
}

function Get-AdminSignoffStatusByLineKey {
    param(
        [string]$PathValue,
        [string]$LineKey
    )

    if ([string]::IsNullOrWhiteSpace($PathValue) -or [string]::IsNullOrWhiteSpace($LineKey)) {
        return ""
    }

    $json = Parse-JsonOrNull -PathValue $PathValue
    if ($null -eq $json) {
        return ""
    }

    if ($json.PSObject.Properties.Name -contains "line_signoff") {
        $row = @($json.line_signoff | Where-Object { ([string]$_.line_key) -eq $LineKey } | Select-Object -First 1)
        if ($row.Count -gt 0) {
            if ($row[0].PSObject.Properties.Name -contains "status") {
                return [string]$row[0].status
            }
            if ($row[0].PSObject.Properties.Name -contains "sign_off") {
                return [string]$row[0].sign_off
            }
        }
    }

    return ""
}

function Is-ApprovedAdminSignoff {
    param([string]$StatusValue)
    $normalized = if ([string]::IsNullOrWhiteSpace($StatusValue)) { "" } else { $StatusValue.Trim().ToLowerInvariant() }
    return @("approve", "approved", "pass", "passed") -contains $normalized
}

function New-FailureDetail {
    param(
        [Parameter(Mandatory = $true)][string]$FailureClass,
        [Parameter(Mandatory = $true)][string]$Message,
        [string[]]$RemediationSteps = @(),
        [string[]]$EvidencePaths = @()
    )

    return [ordered]@{
        failure_class     = $FailureClass
        message           = $Message
        remediation_steps = @($RemediationSteps)
        evidence_paths    = @($EvidencePaths)
    }
}

function Classify-PsqlFailure {
    param(
        [int]$ExitCode,
        [string]$OutputText,
        [string]$SqlScriptPathValue
    )

    $normalized = if ([string]::IsNullOrWhiteSpace($OutputText)) { "" } else { $OutputText.ToLowerInvariant() }

    if ($normalized -match "could not translate host name") {
        return New-FailureDetail -FailureClass "db_dns_resolution_failure" -Message "Postgres host could not be resolved." -RemediationSteps @(
            "Verify DATABASE_URL host value and DNS record.",
            "From this host, run: Resolve-DnsName <db-host>.",
            "If private DNS is required, ensure VPN/network context is active."
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "connection timed out|timeout expired") {
        return New-FailureDetail -FailureClass "db_connection_timeout" -Message "Database connection timed out." -RemediationSteps @(
            "Validate firewall/security-group rules for Postgres port.",
            "Confirm DB instance is accepting connections from this source IP.",
            "Test raw connectivity: Test-NetConnection <db-host> -Port <db-port>."
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "connection refused") {
        return New-FailureDetail -FailureClass "db_connection_refused" -Message "Database host refused TCP connection." -RemediationSteps @(
            "Confirm Postgres is running on the target host/port.",
            "Check pg_hba.conf and listen_addresses for external access.",
            "Re-test with psql once service status is healthy."
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "password authentication failed|authentication failed") {
        return New-FailureDetail -FailureClass "db_authentication_failed" -Message "Database credentials were rejected." -RemediationSteps @(
            "Rotate or correct DATABASE_URL username/password.",
            "Verify credential has access to target database.",
            "Retry with: psql ""$env:DATABASE_URL"" -c ""select 1;"""
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "database .* does not exist") {
        return New-FailureDetail -FailureClass "db_database_not_found" -Message "Database name in DATABASE_URL does not exist." -RemediationSteps @(
            "Correct database name in DATABASE_URL.",
            "If expected, create database and apply required migrations."
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "ssl|certificate|tls") {
        return New-FailureDetail -FailureClass "db_tls_failure" -Message "TLS negotiation/certificate validation failed." -RemediationSteps @(
            "Verify sslmode and cert requirements in DATABASE_URL.",
            "Install/update trusted root certificates for the DB endpoint.",
            "Use DB provider recommended TLS connection string."
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "no route to host|network is unreachable") {
        return New-FailureDetail -FailureClass "db_network_unreachable" -Message "Network path to database is unreachable." -RemediationSteps @(
            "Validate routing/VPN to DB network.",
            "Verify host-level firewall policy allows egress to DB host/port."
        ) -EvidencePaths @($SqlScriptPathValue)
    }
    if ($normalized -match "could not connect to server|server closed the connection unexpectedly") {
        return New-FailureDetail -FailureClass "db_connection_unreachable" -Message "Postgres server is not reachable from this environment." -RemediationSteps @(
            "Check DB service health and endpoint reachability.",
            "Validate network policy and auth configuration for this runner."
        ) -EvidencePaths @($SqlScriptPathValue)
    }

    return New-FailureDetail -FailureClass "db_query_execution_failed" -Message ("psql command failed with exit code {0}." -f $ExitCode) -RemediationSteps @(
        "Review raw psql output in this report for precise error text.",
        "Run the same query with verbose psql flags in this environment.",
        "Fix upstream DB/runtime issue and rerun DB quality gate."
    ) -EvidencePaths @($SqlScriptPathValue)
}

function Build-ChecklistLineResult {
    param(
        [string]$LineKey,
        [string]$Section,
        [string]$ItemText,
        [bool]$Condition,
        [string]$AdminSignoffStatus,
        [string[]]$EvidencePaths,
        [string]$Notes
    )

    $verifiedStatus = if ($Condition) { "verified_true" } else { "verified_false" }
    $proposedCheckbox = if ($Condition -and (Is-ApprovedAdminSignoff -StatusValue $AdminSignoffStatus)) { "x" } else { " " }

    return [ordered]@{
        line_key             = $LineKey
        section              = $Section
        item_text            = $ItemText
        verified_status      = $verifiedStatus
        admin_signoff_status = $AdminSignoffStatus
        proposed_checkbox    = $proposedCheckbox
        evidence             = @($EvidencePaths)
        notes                = $Notes
    }
}

function Write-ReportArtifacts {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Report,
        [Parameter(Mandatory = $true)][string]$JsonPath,
        [Parameter(Mandatory = $true)][string]$TextPath
    )

    Ensure-ParentDirectory -PathValue $JsonPath
    Ensure-ParentDirectory -PathValue $TextPath

    ($Report | ConvertTo-Json -Depth 16) | Set-Content -LiteralPath $JsonPath -Encoding UTF8

    $textLines = New-Object System.Collections.Generic.List[string]
    $textLines.Add(("snapshot_db_quality_gate status={0}" -f $Report.status)) | Out-Null
    $textLines.Add(("generated_at_utc={0}" -f $Report.generated_at_utc)) | Out-Null
    $textLines.Add(("failure_class={0}" -f $Report.failure_class)) | Out-Null
    $textLines.Add(("message={0}" -f $Report.message)) | Out-Null
    $textLines.Add(("window_hours={0}" -f $Report.window_hours)) | Out-Null
    $textLines.Add(("max_duplicate_ratio={0}" -f $Report.thresholds.max_duplicate_ratio)) | Out-Null
    $textLines.Add(("max_failure_ratio={0}" -f $Report.thresholds.max_failure_ratio)) | Out-Null
    $textLines.Add(("database_url_present={0}" -f $Report.database_url_present)) | Out-Null
    $textLines.Add(("psql_available={0}" -f $Report.psql_available)) | Out-Null
    if ($null -ne $Report.gate_flags) {
        $textLines.Add(("gate_overall_pass={0}" -f $Report.gate_flags.overall_pass)) | Out-Null
        $textLines.Add(("pass_duplicate_ratio={0}" -f $Report.gate_flags.pass_duplicate_ratio)) | Out-Null
        $textLines.Add(("pass_failure_ratio={0}" -f $Report.gate_flags.pass_failure_ratio)) | Out-Null
        $textLines.Add(("pass_non_zero_rows={0}" -f $Report.gate_flags.pass_non_zero_rows)) | Out-Null
        $textLines.Add(("pass_zacks_rows_present={0}" -f $Report.gate_flags.pass_zacks_rows_present)) | Out-Null
    }
    if ($null -ne $Report.metrics) {
        $textLines.Add(("duplicate_ratio={0}" -f $Report.metrics.duplicate_ratio)) | Out-Null
        $textLines.Add(("failure_ratio={0}" -f $Report.metrics.failure_ratio)) | Out-Null
        $textLines.Add(("total_rows={0}" -f $Report.metrics.total_rows)) | Out-Null
        $textLines.Add(("zacks_rows={0}" -f $Report.metrics.zacks_rows)) | Out-Null
    }
    foreach ($row in @($Report.checklist_line_results)) {
        $textLines.Add(("checklist={0}|section={1}|verified_status={2}|admin={3}|proposed_checkbox={4}" -f $row.line_key, $row.section, $row.verified_status, $row.admin_signoff_status, $row.proposed_checkbox)) | Out-Null
    }

    Set-Content -LiteralPath $TextPath -Value $textLines -Encoding UTF8
}

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
}
else {
    $RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)
}

if ([string]::IsNullOrWhiteSpace($SqlScriptPath)) {
    $SqlScriptPath = Join-Path $RepoRoot "tallow-search\api\scripts\snapshot_quality_checks.sql"
}
if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $RepoRoot "tallow-search\docs\signoff\snapshot_db_quality_gate_latest.json"
}
if ([string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $OutputTextPath = Join-Path $RepoRoot "tallow-search\docs\signoff\snapshot_db_quality_gate_latest.txt"
}

$defaultAdminSection2SignoffPath = Join-Path $RepoRoot "tallow-search\docs\signoff\admin1_sections0_2_signoff_2026-04-22_v2.json"
$defaultAdminSection10SignoffPath = Join-Path $RepoRoot "tallow-search\docs\signoff\teamD_admin_sections9_10_signoff_wave2_2026-04-22.json"
$signoffRoot = Join-Path $RepoRoot "tallow-search\docs\signoff"

$adminSection2Resolution = Resolve-LatestSignoffPath `
    -InputPath $AdminSection2SignoffPath `
    -DefaultPath $defaultAdminSection2SignoffPath `
    -SignoffRoot $signoffRoot `
    -Patterns @("teamA_admin_sections0_2_signoff*.json", "admin1_sections0_2_signoff*.json", "*sections0_2*signoff*.json") `
    -ExpectedLineKey "S2-025"

$adminSection10Resolution = Resolve-LatestSignoffPath `
    -InputPath $AdminSection10SignoffPath `
    -DefaultPath $defaultAdminSection10SignoffPath `
    -SignoffRoot $signoffRoot `
    -Patterns @("teamD_admin_sections9_10_signoff*.json", "*sections9_10*signoff*.json") `
    -ExpectedLineKey "S10-L310"

$AdminSection2SignoffPath = $adminSection2Resolution.selected_path
$AdminSection10SignoffPath = $adminSection10Resolution.selected_path

$SqlScriptPath = [System.IO.Path]::GetFullPath($SqlScriptPath)
$OutputJsonPath = [System.IO.Path]::GetFullPath($OutputJsonPath)
$OutputTextPath = [System.IO.Path]::GetFullPath($OutputTextPath)
$AdminSection2SignoffPath = Normalize-AbsolutePath -PathValue $AdminSection2SignoffPath
$AdminSection10SignoffPath = Normalize-AbsolutePath -PathValue $AdminSection10SignoffPath

if ([string]::IsNullOrWhiteSpace($DatabaseUrl)) {
    $DatabaseUrl = [Environment]::GetEnvironmentVariable("DATABASE_URL", "Process")
}
if ([string]::IsNullOrWhiteSpace($DatabaseUrl)) {
    $DatabaseUrl = [Environment]::GetEnvironmentVariable("DATABASE_URL", "User")
}
if ([string]::IsNullOrWhiteSpace($DatabaseUrl)) {
    $DatabaseUrl = [Environment]::GetEnvironmentVariable("DATABASE_URL", "Machine")
}
$databaseUrlPresent = -not [string]::IsNullOrWhiteSpace($DatabaseUrl)

$psqlCmd = Get-Command -Name "psql" -ErrorAction SilentlyContinue
$psqlAvailable = $null -ne $psqlCmd
$psqlPath = if ($psqlAvailable) { [string]$psqlCmd.Source } else { "" }
$psqlVersion = ""
if ($psqlAvailable) {
    try {
        $psqlVersion = ((& $psqlPath --version 2>&1) | Out-String).Trim()
    }
    catch {
        $psqlVersion = ""
    }
}

$sqlScriptExists = Test-Path -LiteralPath $SqlScriptPath -PathType Leaf
$sqlScriptSha256 = ""
if ($sqlScriptExists) {
    try {
        $sqlScriptSha256 = (Get-FileHash -LiteralPath $SqlScriptPath -Algorithm SHA256).Hash
    }
    catch {
        $sqlScriptSha256 = ""
    }
}

$generatedAt = [DateTime]::UtcNow.ToString("o")
$thresholds = [ordered]@{
    max_duplicate_ratio = [double](Format-InvariantNumber -Value $MaxDuplicateRatio)
    max_failure_ratio   = [double](Format-InvariantNumber -Value $MaxFailureRatio)
}

$failureDetails = New-Object System.Collections.Generic.List[object]
if (-not $databaseUrlPresent) {
    $failureDetails.Add((New-FailureDetail -FailureClass "env_database_url_missing" -Message "DATABASE_URL is missing or empty." -RemediationSteps @(
                "Set DATABASE_URL in the same shell/session used to run this gate.",
                "Validate env visibility with: [Environment]::GetEnvironmentVariable('DATABASE_URL','Process').",
                "Re-run gate after confirming non-empty value."
            ) -EvidencePaths @($OutputJsonPath, $OutputTextPath))) | Out-Null
}
if (-not $psqlAvailable) {
    $failureDetails.Add((New-FailureDetail -FailureClass "dependency_psql_missing" -Message "psql command not found in PATH." -RemediationSteps @(
                "Install PostgreSQL client tools (psql) on this machine.",
                "Add psql bin directory to PATH for the executing shell.",
                "Verify with: psql --version."
            ) -EvidencePaths @($OutputJsonPath, $OutputTextPath))) | Out-Null
}
if (-not $sqlScriptExists) {
    $failureDetails.Add((New-FailureDetail -FailureClass "sql_script_missing" -Message "snapshot_quality_checks.sql is missing." -RemediationSteps @(
                "Restore or regenerate tallow-search/api/scripts/snapshot_quality_checks.sql.",
                "Confirm script path is correct via -SqlScriptPath."
            ) -EvidencePaths @($SqlScriptPath))) | Out-Null
}

$metrics = $null
$runInfo = $null
$gateFlags = $null
$rawQueryRow = $null
$failureClass = ""
$message = ""
$queryDiagnostics = [ordered]@{
    attempted     = $false
    command       = if ($psqlAvailable) { "psql --set ON_ERROR_STOP=1 --tuples-only --no-align --command <inline-query>" } else { "" }
    exit_code     = $null
    duration_ms   = 0
    output_tail   = @()
}

if ($failureDetails.Count -gt 0) {
    $failureClass = if ($failureDetails.Count -eq 1) { [string]$failureDetails[0].failure_class } else { "multiple_prerequisite_failures" }
    $message = "DB quality gate prerequisites are not satisfied."
}
else {
    $windowHoursSql = [int]$WindowHours
    $dupRatioSql = Format-InvariantNumber -Value $MaxDuplicateRatio
    $failRatioSql = Format-InvariantNumber -Value $MaxFailureRatio

    $query = @"
WITH params AS (
    SELECT
        now() - make_interval(hours => $windowHoursSql) AS window_start,
        $dupRatioSql::numeric AS max_duplicate_ratio,
        $failRatioSql::numeric AS max_failure_ratio
),
recent_runs AS (
    SELECT
        r.id AS run_id,
        r.provider,
        r.universe,
        r.status AS run_status,
        r.created_at,
        r.completed_at,
        (r.metadata ->> 'job_id')::uuid AS job_id
    FROM ingestion_runs r, params p
    WHERE r.mode = 'one_time_snapshot'
      AND r.created_at >= p.window_start
),
rows_by_run AS (
    SELECT
        rr.run_id,
        rr.provider,
        rr.universe,
        rr.run_status,
        rr.created_at,
        rr.completed_at,
        rr.job_id,
        count(sr.id) AS total_rows,
        count(*) FILTER (
            WHERE sr.status_code IS NULL
               OR sr.status_code >= 400
        ) AS failed_rows,
        count(*) FILTER (
            WHERE sr.url ILIKE '%zacks.com%'
               OR sr.extracted ->> 'source' = 'zacks_hardcoded_extractor'
        ) AS zacks_rows,
        count(DISTINCT COALESCE(NULLIF(sr.body_hash, ''), sr.url)) AS unique_keys
    FROM recent_runs rr
    LEFT JOIN scrape_results sr
        ON sr.job_id = rr.job_id
    GROUP BY
        rr.run_id,
        rr.provider,
        rr.universe,
        rr.run_status,
        rr.created_at,
        rr.completed_at,
        rr.job_id
),
latest AS (
    SELECT
        run_id,
        provider,
        universe,
        run_status,
        created_at,
        completed_at,
        job_id,
        total_rows,
        zacks_rows,
        failed_rows,
        CASE
            WHEN total_rows = 0 THEN 1.0
            ELSE round((total_rows - unique_keys)::numeric / total_rows, 4)
        END AS duplicate_ratio,
        CASE
            WHEN total_rows = 0 THEN 1.0
            ELSE round(failed_rows::numeric / total_rows, 4)
        END AS failure_ratio,
        (total_rows > 0) AS pass_non_zero_rows,
        (zacks_rows > 0) AS pass_zacks_rows_present,
        (
            CASE
                WHEN total_rows = 0 THEN 1.0
                ELSE (total_rows - unique_keys)::numeric / total_rows
            END
            <= (SELECT max_duplicate_ratio FROM params)
        ) AS pass_duplicate_ratio,
        (
            CASE
                WHEN total_rows = 0 THEN 1.0
                ELSE failed_rows::numeric / total_rows
            END
            <= (SELECT max_failure_ratio FROM params)
        ) AS pass_failure_ratio
    FROM rows_by_run
    ORDER BY created_at DESC
    LIMIT 1
)
SELECT row_to_json(latest)::text
FROM latest;
"@

    $queryDiagnostics.attempted = $true
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $queryOutputLines = @()
    try {
        $queryOutputLines = & $psqlPath `
            "--no-psqlrc" `
            "--set=ON_ERROR_STOP=1" `
            "--quiet" `
            "--tuples-only" `
            "--no-align" `
            "--dbname" $DatabaseUrl `
            "--command" $query 2>&1
    }
    finally {
        $sw.Stop()
        $queryDiagnostics.duration_ms = $sw.ElapsedMilliseconds
        $queryDiagnostics.exit_code = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
    }

    $queryOutputText = ""
    if ($null -ne $queryOutputLines -and @($queryOutputLines).Count -gt 0) {
        $queryOutputText = (@($queryOutputLines) | ForEach-Object { [string]$_ }) -join [Environment]::NewLine
    }

    $tailLines = @()
    if (-not [string]::IsNullOrWhiteSpace($queryOutputText)) {
        $tailLines = @($queryOutputText.Split([Environment]::NewLine) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
        if ($tailLines.Count -gt 20) {
            $tailLines = $tailLines[($tailLines.Count - 20)..($tailLines.Count - 1)]
        }
    }
    $queryDiagnostics.output_tail = @($tailLines)

    if ($queryDiagnostics.exit_code -ne 0) {
        $classifiedFailure = Classify-PsqlFailure -ExitCode $queryDiagnostics.exit_code -OutputText $queryOutputText -SqlScriptPathValue $SqlScriptPath
        $failureDetails.Add($classifiedFailure) | Out-Null
        $failureClass = [string]$classifiedFailure.failure_class
        $message = [string]$classifiedFailure.message
    }
    else {
        $jsonLine = @($queryOutputText.Split([Environment]::NewLine) | ForEach-Object { $_.Trim() } | Where-Object { $_ -match "^\{.*\}$" } | Select-Object -Last 1)
        if ($jsonLine.Count -eq 0) {
            $noDataFailure = New-FailureDetail -FailureClass "db_no_recent_snapshot_runs" -Message "No one_time_snapshot runs were found in the requested window." -RemediationSteps @(
                "Run snapshot ingestion before evaluating DB quality gate.",
                ("Increase -WindowHours if recent runs are older than {0} hours." -f $WindowHours)
            ) -EvidencePaths @($SqlScriptPath)
            $failureDetails.Add($noDataFailure) | Out-Null
            $failureClass = [string]$noDataFailure.failure_class
            $message = [string]$noDataFailure.message
        }
        else {
            try {
                $rawQueryRow = $jsonLine[0] | ConvertFrom-Json -ErrorAction Stop
            }
            catch {
                $parseFailure = New-FailureDetail -FailureClass "db_query_parse_failed" -Message ("Failed to parse DB gate query output as JSON: {0}" -f $_.Exception.Message) -RemediationSteps @(
                        "Inspect query output tail in this report.",
                        "Run the inline query manually with psql to confirm output format."
                    ) -EvidencePaths @($SqlScriptPath)
                $failureDetails.Add($parseFailure) | Out-Null
                $failureClass = [string]$parseFailure.failure_class
                $message = [string]$parseFailure.message
            }
        }
    }
}

if ($null -ne $rawQueryRow) {
    $metrics = [ordered]@{
        total_rows       = [int]$rawQueryRow.total_rows
        zacks_rows       = [int]$rawQueryRow.zacks_rows
        failed_rows      = [int]$rawQueryRow.failed_rows
        duplicate_ratio  = [double]$rawQueryRow.duplicate_ratio
        failure_ratio    = [double]$rawQueryRow.failure_ratio
    }

    $gateFlags = [ordered]@{
        pass_non_zero_rows      = [bool]$rawQueryRow.pass_non_zero_rows
        pass_zacks_rows_present = [bool]$rawQueryRow.pass_zacks_rows_present
        pass_duplicate_ratio    = [bool]$rawQueryRow.pass_duplicate_ratio
        pass_failure_ratio      = [bool]$rawQueryRow.pass_failure_ratio
    }
    $gateFlags["overall_pass"] = [bool]($gateFlags.pass_non_zero_rows -and $gateFlags.pass_zacks_rows_present -and $gateFlags.pass_duplicate_ratio -and $gateFlags.pass_failure_ratio)

    $runInfo = [ordered]@{
        run_id       = [string]$rawQueryRow.run_id
        provider     = [string]$rawQueryRow.provider
        universe     = [string]$rawQueryRow.universe
        run_status   = [string]$rawQueryRow.run_status
        created_at   = [string]$rawQueryRow.created_at
        completed_at = [string]$rawQueryRow.completed_at
        job_id       = [string]$rawQueryRow.job_id
    }

    if (-not [bool]$gateFlags.overall_pass) {
        $failureClass = "db_quality_threshold_failed"
        $message = ("DB quality gate failed thresholds for run_id={0}." -f $runInfo.run_id)
        $failureDetails.Add((New-FailureDetail -FailureClass $failureClass -Message $message -RemediationSteps @(
                    "Inspect duplicate_ratio/failure_ratio and row-volume metrics in this report.",
                    "Investigate scrape failures for the selected run_id/job_id.",
                    "Re-run ingestion and rerun DB gate after remediation."
                ) -EvidencePaths @($SqlScriptPath, $OutputJsonPath))) | Out-Null
    }
    elseif ([string]::IsNullOrWhiteSpace($message)) {
        $message = ("DB quality gate passed for run_id={0}." -f $runInfo.run_id)
    }
}

$status = if ([string]::IsNullOrWhiteSpace($failureClass)) { "PASS" } else { "FAIL" }
if ($status -eq "PASS") {
    $failureClass = "none"
}
elseif ($failureDetails.Count -gt 1 -and $failureClass -ne "multiple_prerequisite_failures" -and $failureClass -ne "db_quality_threshold_failed") {
    $failureClass = "multiple_failures"
}

$passOverall = ($status -eq "PASS") -and ($null -ne $gateFlags) -and [bool]$gateFlags.overall_pass
$passDuplicate = ($null -ne $gateFlags) -and [bool]$gateFlags.pass_duplicate_ratio
$passFailure = ($null -ne $gateFlags) -and [bool]$gateFlags.pass_failure_ratio
$passNonZeroRows = ($null -ne $gateFlags) -and [bool]$gateFlags.pass_non_zero_rows -and [bool]$gateFlags.pass_zacks_rows_present

$adminS2_025 = Get-AdminSignoffStatusByLineKey -PathValue $AdminSection2SignoffPath -LineKey "S2-025"
$adminS2_026 = Get-AdminSignoffStatusByLineKey -PathValue $AdminSection2SignoffPath -LineKey "S2-026"
$adminS2_027 = Get-AdminSignoffStatusByLineKey -PathValue $AdminSection2SignoffPath -LineKey "S2-027"
$adminS2_028 = Get-AdminSignoffStatusByLineKey -PathValue $AdminSection2SignoffPath -LineKey "S2-028"
$adminS10_DB = Get-AdminSignoffStatusByLineKey -PathValue $AdminSection10SignoffPath -LineKey "S10-L310"

$checklistEvidence = @($OutputJsonPath, $SqlScriptPath)

$checklistLineResults = @(
    (Build-ChecklistLineResult -LineKey "S2-025" -Section "2.4" -ItemText "DB quality gate PASS (snapshot_quality_checks.sql)." -Condition $passOverall -AdminSignoffStatus $adminS2_025 -EvidencePaths $checklistEvidence -Notes ("status={0}; failure_class={1}; overall_pass={2}" -f $status, $failureClass, $passOverall)),
    (Build-ChecklistLineResult -LineKey "S2-026" -Section "2.4" -ItemText "duplicate ratio threshold" -Condition $passDuplicate -AdminSignoffStatus $adminS2_026 -EvidencePaths $checklistEvidence -Notes ("duplicate_ratio={0}; threshold={1}; pass_duplicate_ratio={2}" -f $(if ($null -ne $metrics) { $metrics.duplicate_ratio } else { "n/a" }), $MaxDuplicateRatio, $passDuplicate)),
    (Build-ChecklistLineResult -LineKey "S2-027" -Section "2.4" -ItemText "failure ratio threshold" -Condition $passFailure -AdminSignoffStatus $adminS2_027 -EvidencePaths $checklistEvidence -Notes ("failure_ratio={0}; threshold={1}; pass_failure_ratio={2}" -f $(if ($null -ne $metrics) { $metrics.failure_ratio } else { "n/a" }), $MaxFailureRatio, $passFailure)),
    (Build-ChecklistLineResult -LineKey "S2-028" -Section "2.4" -ItemText "non-zero total/zacks rows" -Condition $passNonZeroRows -AdminSignoffStatus $adminS2_028 -EvidencePaths $checklistEvidence -Notes ("total_rows={0}; zacks_rows={1}; pass_non_zero_rows={2}; pass_zacks_rows_present={3}" -f $(if ($null -ne $metrics) { $metrics.total_rows } else { "n/a" }), $(if ($null -ne $metrics) { $metrics.zacks_rows } else { "n/a" }), $(if ($null -ne $gateFlags) { $gateFlags.pass_non_zero_rows } else { "n/a" }), $(if ($null -ne $gateFlags) { $gateFlags.pass_zacks_rows_present } else { "n/a" }))),
    (Build-ChecklistLineResult -LineKey "S10-L310" -Section "10" -ItemText 'DB quality gate `PASS`' -Condition $passOverall -AdminSignoffStatus $adminS10_DB -EvidencePaths $checklistEvidence -Notes ("status={0}; failure_class={1}; overall_pass={2}" -f $status, $failureClass, $passOverall))
)

$report = [ordered]@{
    schema_version            = 2
    generated_at_utc          = $generatedAt
    status                    = $status
    failure_class             = $failureClass
    message                   = $message
    window_hours              = $WindowHours
    thresholds                = $thresholds
    database_url_present      = $databaseUrlPresent
    psql_available            = $psqlAvailable
    psql_path                 = $psqlPath
    psql_version              = $psqlVersion
    sql_script_path           = $SqlScriptPath
    sql_script_exists         = $sqlScriptExists
    sql_script_sha256         = $sqlScriptSha256
    query_execution           = $queryDiagnostics
    run                       = $runInfo
    metrics                   = $metrics
    gate_flags                = $gateFlags
    raw_query_row             = $rawQueryRow
    failure_details           = @($failureDetails.ToArray())
    admin_signoff_sources     = [ordered]@{
        section2_signoff_path  = $AdminSection2SignoffPath
        section10_signoff_path = $AdminSection10SignoffPath
        section2_resolution = $adminSection2Resolution
        section10_resolution = $adminSection10Resolution
    }
    checklist_line_results    = @($checklistLineResults)
}

Write-ReportArtifacts -Report $report -JsonPath $OutputJsonPath -TextPath $OutputTextPath

Write-Host ("DB quality gate status: {0}" -f $status)
Write-Host ("failure_class: {0}" -f $failureClass)
Write-Host ("json_report: {0}" -f $OutputJsonPath)
Write-Host ("text_report: {0}" -f $OutputTextPath)

if ($status -eq "PASS") {
    exit $EXIT_PASS
}

exit $EXIT_FAIL
