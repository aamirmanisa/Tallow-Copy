[CmdletBinding()]
param(
    [string]$RepoRoot = "E:/Nixe",
    [string]$SmokeArtifactsDir = "",
    [string]$OutputDir = "",
    [string]$SwarmReportPath = "",
    [string]$EvidenceStamp = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Get-StampFromName {
    param(
        [Parameter(Mandatory = $true)][string]$FileName,
        [Parameter(Mandatory = $true)][string]$Prefix
    )

    $pattern = "^{0}(?<stamp>\d{{8}}_\d{{6}})\.[^.]+$" -f [regex]::Escape($Prefix)
    $match = [regex]::Match($FileName, $pattern)
    if ($match.Success) {
        return $match.Groups["stamp"].Value
    }
    return $null
}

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

function ConvertTo-IntValue {
    param(
        [Parameter(Mandatory = $false)][object]$Value,
        [int]$Default = 0
    )

    if ($null -eq $Value) {
        return $Default
    }

    $parsed = 0
    if ([int]::TryParse($Value.ToString(), [ref]$parsed)) {
        return $parsed
    }
    return $Default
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

$RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)

if ([string]::IsNullOrWhiteSpace($SmokeArtifactsDir)) {
    $SmokeArtifactsDir = Join-Path $RepoRoot "tallow-search/artifacts/smoke"
}
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot "tallow-search/artifacts/line134"
}
if ([string]::IsNullOrWhiteSpace($SwarmReportPath)) {
    $SwarmReportPath = Join-Path $RepoRoot "tallow-search/artifacts/swarm3/U3_line134.md"
}

$SmokeArtifactsDir = [System.IO.Path]::GetFullPath($SmokeArtifactsDir)
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
$SwarmReportPath = [System.IO.Path]::GetFullPath($SwarmReportPath)

if (-not (Test-Path -LiteralPath $SmokeArtifactsDir -PathType Container)) {
    throw "Smoke artifacts directory not found: $SmokeArtifactsDir"
}

if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}
$swarmDir = Split-Path -Parent $SwarmReportPath
if (-not (Test-Path -LiteralPath $swarmDir -PathType Container)) {
    New-Item -ItemType Directory -Path $swarmDir -Force | Out-Null
}

$evidenceFiles = @(Get-ChildItem -LiteralPath $SmokeArtifactsDir -File -Filter "section4_all_levels_evidence_*.json")
$metricsFiles = @(Get-ChildItem -LiteralPath $SmokeArtifactsDir -File -Filter "section4_all_levels_metrics_*.csv")

if ($evidenceFiles.Count -eq 0) {
    throw "No section4 evidence JSON files found in $SmokeArtifactsDir"
}
if ($metricsFiles.Count -eq 0) {
    throw "No section4 metrics CSV files found in $SmokeArtifactsDir"
}

$evidenceByStamp = @{}
foreach ($file in $evidenceFiles) {
    $stamp = Get-StampFromName -FileName $file.Name -Prefix "section4_all_levels_evidence_"
    if ($null -ne $stamp) {
        $evidenceByStamp[$stamp] = $file.FullName
    }
}

$metricsByStamp = @{}
foreach ($file in $metricsFiles) {
    $stamp = Get-StampFromName -FileName $file.Name -Prefix "section4_all_levels_metrics_"
    if ($null -ne $stamp) {
        $metricsByStamp[$stamp] = $file.FullName
    }
}

$commonStamps = @(
    $evidenceByStamp.Keys |
    Where-Object { $metricsByStamp.ContainsKey($_) } |
    Sort-Object -Descending
)

if ($commonStamps.Count -eq 0) {
    throw "No matching evidence/metrics stamp pairs found in $SmokeArtifactsDir"
}

$selectionMode = "latest_common_stamp"
$selectedStamp = ""
if (-not [string]::IsNullOrWhiteSpace($EvidenceStamp)) {
    $selectionMode = "explicit_stamp"
    if (-not ($evidenceByStamp.ContainsKey($EvidenceStamp) -and $metricsByStamp.ContainsKey($EvidenceStamp))) {
        throw "Requested EvidenceStamp '$EvidenceStamp' is not available as a complete JSON/CSV pair."
    }
    $selectedStamp = $EvidenceStamp
} else {
    $selectedStamp = [string]$commonStamps[0]
}

$selectedEvidencePath = [string]$evidenceByStamp[$selectedStamp]
$selectedMetricsPath = [string]$metricsByStamp[$selectedStamp]

$evidenceJson = Get-Content -LiteralPath $selectedEvidencePath -Raw | ConvertFrom-Json
$metricsRows = @(Import-Csv -LiteralPath $selectedMetricsPath)

$expectedLevels = @("L1Quick", "L2Standard", "L3Deep", "L4Complete", "L5Extreme")
$metricsByLevel = @{}
foreach ($row in $metricsRows) {
    $levelKey = [string]$row.level
    if (-not [string]::IsNullOrWhiteSpace($levelKey) -and -not $metricsByLevel.ContainsKey($levelKey)) {
        $metricsByLevel[$levelKey] = $row
    }
}

$normalizedLevelRows = @()
foreach ($level in $expectedLevels) {
    $sourceRowFound = $metricsByLevel.ContainsKey($level)
    $sourceRow = $null
    if ($sourceRowFound) {
        $sourceRow = $metricsByLevel[$level]
    }

    $exitCode = if ($sourceRowFound) { ConvertTo-IntValue -Value $sourceRow.exit_code -Default -1 } else { -1 }
    $statusHint = if ($sourceRowFound) { [string]$sourceRow.status_hint } else { "missing" }
    $success = if ($sourceRowFound) { ConvertTo-BoolValue -Value $sourceRow.success -Default $false } else { $false }
    $successRatePct = if ($sourceRowFound) { ConvertTo-DoubleValue -Value $sourceRow.success_rate_pct -Default 0.0 } else { 0.0 }
    $completenessPct = if ($sourceRowFound) { ConvertTo-DoubleValue -Value $sourceRow.completeness_pct -Default 0.0 } else { 0.0 }

    $meetsLevelCriteria = (
        $success -and
        ($completenessPct -gt 0.0) -and
        ($statusHint.Trim().ToLowerInvariant() -ne "missing")
    )

    $normalizedLevelRows += [PSCustomObject]@{
        level = $level
        source_row_found = $sourceRowFound
        exit_code = $exitCode
        status_hint = $statusHint
        success = $success
        success_rate_pct = [math]::Round($successRatePct, 3)
        completeness_pct = [math]::Round($completenessPct, 3)
        meets_level_criteria = $meetsLevelCriteria
    }
}

$smokeRunAttempted = ConvertTo-BoolValue -Value $evidenceJson.smoke_run_attempted -Default $false
$smokeExitCode = ConvertTo-IntValue -Value $evidenceJson.smoke_exit_code -Default -1
$smokeError = if ($null -eq $evidenceJson.smoke_error) { "" } else { [string]$evidenceJson.smoke_error }
$smokeSucceeded = (
    $smokeRunAttempted -and
    ($smokeExitCode -eq 0) -and
    [string]::IsNullOrWhiteSpace($smokeError)
)

$knownGoodLevels = @()
if ($evidenceJson.PSObject.Properties.Name -contains "known_good_levels" -and $null -ne $evidenceJson.known_good_levels) {
    $knownGoodLevels = @($evidenceJson.known_good_levels | ForEach-Object { [string]$_ })
}

$matrixGlobalCompletenessPct = ConvertTo-DoubleValue -Value $evidenceJson.matrix_global_completeness_pct -Default 0.0
$levelsPresentCount = @($normalizedLevelRows | Where-Object { $_.source_row_found }).Count
$levelsPassingCount = @($normalizedLevelRows | Where-Object { $_.meets_level_criteria }).Count
$allLevelsPresent = ($levelsPresentCount -eq $expectedLevels.Count)
$allLevelsPass = ($levelsPassingCount -eq $expectedLevels.Count)
$avgCompletenessPct = [math]::Round((@($normalizedLevelRows | Measure-Object -Property completeness_pct -Average).Average), 3)
$minCompletenessPct = [math]::Round((@($normalizedLevelRows | Measure-Object -Property completeness_pct -Minimum).Minimum), 3)
$maxCompletenessPct = [math]::Round((@($normalizedLevelRows | Measure-Object -Property completeness_pct -Maximum).Maximum), 3)

$line134GatePass = ($smokeSucceeded -and $allLevelsPresent -and $allLevelsPass)

$summary = [ordered]@{
    line_134_gate_pass = $line134GatePass
    smoke_run_attempted = $smokeRunAttempted
    smoke_exit_code = $smokeExitCode
    smoke_error = $smokeError
    levels_present_count = $levelsPresentCount
    levels_passing_count = $levelsPassingCount
    all_levels_present = $allLevelsPresent
    all_levels_pass = $allLevelsPass
    average_completeness_pct = $avgCompletenessPct
    min_completeness_pct = $minCompletenessPct
    max_completeness_pct = $maxCompletenessPct
    matrix_global_completeness_pct = [math]::Round($matrixGlobalCompletenessPct, 3)
    known_good_levels_count = $knownGoodLevels.Count
    known_good_levels = $knownGoodLevels
}

$csvOutputPath = Join-Path $OutputDir "line134_completeness_by_level.csv"
$jsonOutputPath = Join-Path $OutputDir "line134_completeness_evidence.json"

$normalizedLevelRows |
    Select-Object level, source_row_found, exit_code, status_hint, success, success_rate_pct, completeness_pct, meets_level_criteria |
    Export-Csv -LiteralPath $csvOutputPath -NoTypeInformation -Encoding UTF8

$jsonPayload = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    checklist_line = 134
    deterministic_selection = [ordered]@{
        selection_mode = $selectionMode
        selected_stamp = $selectedStamp
        common_stamps_desc = $commonStamps
    }
    inputs = [ordered]@{
        section4_all_levels_evidence_json = $selectedEvidencePath
        section4_all_levels_metrics_csv = $selectedMetricsPath
    }
    criteria = [ordered]@{
        smoke_must_succeed = "smoke_run_attempted=true AND smoke_exit_code=0 AND smoke_error is empty"
        level_must_be_complete = "success=true AND status_hint != 'missing' AND completeness_pct > 0"
        required_levels = $expectedLevels
    }
    summary = $summary
    levels = $normalizedLevelRows
}
$jsonPayload | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $jsonOutputPath -Encoding UTF8

$verdictLabel = if ($line134GatePass) { "PASS" } else { "FAIL" }
$verdictDetail = if ($line134GatePass) { "line 134 can be checked" } else { "keep line 134 unchecked" }

$tableLines = @(
    "| Level | Row Found | Success | Status Hint | Completeness % | Level Pass |",
    "|---|---:|---:|---|---:|---:|"
)
foreach ($row in $normalizedLevelRows) {
    $tableLines += ("| {0} | {1} | {2} | {3} | {4} | {5} |" -f `
        $row.level, `
        $row.source_row_found, `
        $row.success, `
        $row.status_hint, `
        ([math]::Round([double]$row.completeness_pct, 3)), `
        $row.meets_level_criteria)
}

$generatedUtc = (Get-Date).ToUniversalTime().ToString("o")
$reportLines = @(
    "# U3 Line 134 Completeness Report",
    "",
    '- Checklist line: `134`',
    ('- Generated (UTC): `{0}`' -f $generatedUtc),
    ('- Deterministic source stamp: `{0}`' -f $selectedStamp),
    "",
    "## Inputs",
    ('- section4 evidence JSON: `{0}`' -f $selectedEvidencePath),
    ('- section4 metrics CSV: `{0}`' -f $selectedMetricsPath),
    "",
    "## Pass Criteria",
    '- Smoke must succeed: `smoke_run_attempted=true`, `smoke_exit_code=0`, and empty `smoke_error`.',
    '- Each level (`L1Quick..L5Extreme`) must satisfy: `success=true`, `status_hint != missing`, and `completeness_pct > 0`.',
    "",
    "## Completeness by Level"
) + $tableLines + @(
    "",
    "## Summary",
    ('- average_completeness_pct: `{0}`' -f $avgCompletenessPct),
    ('- min_completeness_pct: `{0}`' -f $minCompletenessPct),
    ('- max_completeness_pct: `{0}`' -f $maxCompletenessPct),
    ('- matrix_global_completeness_pct: `{0}`' -f [math]::Round($matrixGlobalCompletenessPct, 3)),
    ('- levels_present_count: `{0}`/`{1}`' -f $levelsPresentCount, $expectedLevels.Count),
    ('- levels_passing_count: `{0}`/`{1}`' -f $levelsPassingCount, $expectedLevels.Count),
    ('- smoke_run_attempted: `{0}`' -f $smokeRunAttempted),
    ('- smoke_exit_code: `{0}`' -f $smokeExitCode),
    ('- known_good_levels_count: `{0}`' -f $knownGoodLevels.Count),
    "",
    "## Gate Verdict",
    ('- line_134_gate_pass: `{0}`' -f $line134GatePass),
    ('- Verdict: **{0}** (`{1}`)' -f $verdictLabel, $verdictDetail),
    "",
    "## Output Artifacts",
    ('- `{0}`' -f $csvOutputPath),
    ('- `{0}`' -f $jsonOutputPath),
    "",
    "No checklist file edits were performed."
)

$reportLines | Set-Content -LiteralPath $SwarmReportPath -Encoding UTF8

Write-Host ("line134 report generated with source stamp: {0}" -f $selectedStamp)
Write-Host ("CSV:  {0}" -f $csvOutputPath)
Write-Host ("JSON: {0}" -f $jsonOutputPath)
Write-Host ("MD:   {0}" -f $SwarmReportPath)
