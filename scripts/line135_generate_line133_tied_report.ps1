[CmdletBinding()]
param(
    [string]$RepoRoot = "E:/Nixe",
    [string]$Line133Dir = "",
    [string]$OutputDir = "",
    [string]$SwarmReportPath = "",
    [string]$RunStamp = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Get-StampFromName {
    param(
        [Parameter(Mandatory = $true)][string]$FileName,
        [Parameter(Mandatory = $true)][string]$Prefix
    )

    $pattern = "^{0}(?<stamp>\d{{8}}_\d{{6}})\.json$" -f [regex]::Escape($Prefix)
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

    if ($Value -is [bool]) {
        return [bool]$Value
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

    if ($Value -is [int]) {
        return [int]$Value
    }

    $parsed = 0
    if ([int]::TryParse($Value.ToString(), [ref]$parsed)) {
        return $parsed
    }

    return $Default
}

function Get-BlockerImpact {
    param(
        [Parameter(Mandatory = $true)][string]$CheckName
    )

    switch ($CheckName) {
        "env_snapshot_api_token" { return "Blocks authenticated smoke/auth probe; line 133 known-good execution cannot start." }
        "env_database_url" { return "Blocks API runtime readiness; line 133 cannot pass required preflight readiness." }
        "api_health" { return "Blocks API readiness at http://127.0.0.1:3001; line 133 execution path unavailable." }
        "api_presets" { return "Blocks preset contract fetch; level execution cannot validate level presets." }
        "api_auth_probe" { return "Blocks authenticated job submission for known-good request." }
        "sample_url_probe" { return "Blocks known-good source reachability guarantee for line 133 execution." }
        default { return "Blocks line 133 readiness chain." }
    }
}

$RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)
if ([string]::IsNullOrWhiteSpace($Line133Dir)) {
    $Line133Dir = Join-Path $RepoRoot "tallow-search/artifacts/line133"
}
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot "tallow-search/artifacts/line134"
}
if ([string]::IsNullOrWhiteSpace($SwarmReportPath)) {
    $SwarmReportPath = Join-Path $RepoRoot "tallow-search/artifacts/swarm6/W6_A2_line135.md"
}

$Line133Dir = [System.IO.Path]::GetFullPath($Line133Dir)
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
$SwarmReportPath = [System.IO.Path]::GetFullPath($SwarmReportPath)

if (-not (Test-Path -LiteralPath $Line133Dir -PathType Container)) {
    throw "line133 artifacts directory not found: $Line133Dir"
}
if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
    New-Item -Path $OutputDir -ItemType Directory -Force | Out-Null
}
$swarmDir = Split-Path -Parent $SwarmReportPath
if (-not (Test-Path -LiteralPath $swarmDir -PathType Container)) {
    New-Item -Path $swarmDir -ItemType Directory -Force | Out-Null
}

$runSummaryFiles = @(Get-ChildItem -LiteralPath $Line133Dir -File -Filter "line133_run_summary_*.json")
if ($runSummaryFiles.Count -eq 0) {
    throw "No line133 run summary JSON files found in $Line133Dir"
}

$completeByStamp = @{}
foreach ($file in $runSummaryFiles) {
    $stamp = Get-StampFromName -FileName $file.Name -Prefix "line133_run_summary_"
    if ($null -eq $stamp) {
        continue
    }

    $preflightPath = Join-Path $Line133Dir ("line133_preflight_summary_{0}.json" -f $stamp)
    $levelMatrixPath = Join-Path $Line133Dir ("line133_level_matrix_{0}.csv" -f $stamp)

    if ((Test-Path -LiteralPath $preflightPath -PathType Leaf) -and (Test-Path -LiteralPath $levelMatrixPath -PathType Leaf)) {
        $completeByStamp[$stamp] = [PSCustomObject]@{
            run_summary_json = $file.FullName
            preflight_summary_json = $preflightPath
            level_matrix_csv = $levelMatrixPath
        }
    }
}

$completeStampsDesc = @($completeByStamp.Keys | Sort-Object -Descending)
if ($completeStampsDesc.Count -eq 0) {
    throw "No complete line133 stamp set found (run_summary + preflight_summary + level_matrix)."
}

$selectionMode = "latest_complete_line133_stamp"
$selectedStamp = ""
if ([string]::IsNullOrWhiteSpace($RunStamp)) {
    $selectedStamp = [string]$completeStampsDesc[0]
} else {
    $selectionMode = "explicit_stamp"
    if (-not $completeByStamp.ContainsKey($RunStamp)) {
        throw "Requested RunStamp '$RunStamp' is not a complete line133 stamp set."
    }
    $selectedStamp = $RunStamp
}

$selectedSet = $completeByStamp[$selectedStamp]
$runSummaryPath = [string]$selectedSet.run_summary_json
$preflightSummaryPath = [string]$selectedSet.preflight_summary_json
$levelMatrixPath = [string]$selectedSet.level_matrix_csv

$runSummary = Get-Content -LiteralPath $runSummaryPath -Raw | ConvertFrom-Json
$preflightSummary = Get-Content -LiteralPath $preflightSummaryPath -Raw | ConvertFrom-Json
$levelMatrix = @(Import-Csv -LiteralPath $levelMatrixPath)

$expectedLevels = @("L1Quick", "L2Standard", "L3Deep", "L4Complete", "L5Extreme")
$matrixByLevel = @{}
foreach ($row in $levelMatrix) {
    $key = [string]$row.level
    if (-not [string]::IsNullOrWhiteSpace($key) -and -not $matrixByLevel.ContainsKey($key)) {
        $matrixByLevel[$key] = $row
    }
}

$normalizedRows = @()
foreach ($level in $expectedLevels) {
    $rowFound = $matrixByLevel.ContainsKey($level)
    $row = $null
    if ($rowFound) {
        $row = $matrixByLevel[$level]
    }

    $preflightPassed = if ($rowFound) { ConvertTo-BoolValue -Value $row.preflight_passed -Default $false } else { $false }
    $executed = if ($rowFound) { ConvertTo-BoolValue -Value $row.executed -Default $false } else { $false }
    $success = if ($rowFound) { ConvertTo-BoolValue -Value $row.success -Default $false } else { $false }
    $statusHint = if ($rowFound) { [string]$row.status_hint } else { "missing_row" }
    $notes = if ($rowFound) { [string]$row.notes } else { "missing_line133_level_matrix_row" }
    $exitCode = if ($rowFound) { ConvertTo-IntValue -Value $row.exit_code -Default -1 } else { -1 }
    $completenessPct = if ($executed -and $success) { 100 } else { 0 }

    $levelPass = (
        $rowFound -and
        $preflightPassed -and
        $executed -and
        $success -and
        ($statusHint.Trim().ToLowerInvariant() -ne "blocked_preflight") -and
        ($completenessPct -gt 0)
    )

    $blockingCheck = "none"
    if (-not $levelPass) {
        if (-not $rowFound) {
            $blockingCheck = "missing_line133_level_row"
        } elseif ($statusHint.Trim().ToLowerInvariant() -eq "blocked_preflight") {
            $blockingCheck = "line133_preflight_gate"
        } elseif (-not $executed) {
            $blockingCheck = "line133_not_executed"
        } elseif (-not $success) {
            $blockingCheck = "line133_execution_failed"
        } else {
            $blockingCheck = "line133_incomplete"
        }
    }

    $normalizedRows += [PSCustomObject]@{
        level = $level
        source_row_found = $rowFound
        preflight_passed = $preflightPassed
        executed = $executed
        success = $success
        exit_code = $exitCode
        status_hint = $statusHint
        completeness_pct = $completenessPct
        level_pass = $levelPass
        blocking_check = $blockingCheck
        notes = $notes
    }
}

$line133RequiredReadinessPassed = $false
if ($runSummary.PSObject.Properties.Name -contains "preflight" -and $null -ne $runSummary.preflight) {
    if ($runSummary.preflight.PSObject.Properties.Name -contains "required_readiness_passed") {
        $line133RequiredReadinessPassed = ConvertTo-BoolValue -Value $runSummary.preflight.required_readiness_passed -Default $false
    }
}
$line133AllLevelsSuccessful = ConvertTo-BoolValue -Value $runSummary.all_levels_successful -Default $false
$line133SuccessfulLevelCount = ConvertTo-IntValue -Value $runSummary.successful_level_count -Default 0

$levelsTotal = $expectedLevels.Count
$levelsPresent = @($normalizedRows | Where-Object { $_.source_row_found }).Count
$levelsExecuted = @($normalizedRows | Where-Object { $_.executed }).Count
$levelsSuccessful = @($normalizedRows | Where-Object { $_.success }).Count
$levelsPassing = @($normalizedRows | Where-Object { $_.level_pass }).Count
$avgCompleteness = [math]::Round((@($normalizedRows | Measure-Object -Property completeness_pct -Average).Average), 3)
$minCompleteness = [math]::Round((@($normalizedRows | Measure-Object -Property completeness_pct -Minimum).Minimum), 3)
$maxCompleteness = [math]::Round((@($normalizedRows | Measure-Object -Property completeness_pct -Maximum).Maximum), 3)

$line133GatePass = ($line133RequiredReadinessPassed -and $line133AllLevelsSuccessful -and ($line133SuccessfulLevelCount -eq $levelsTotal))
$line135GatePass = ($line133GatePass -and ($levelsPassing -eq $levelsTotal))

$failedChecks = @($preflightSummary.checks | Where-Object { -not (ConvertTo-BoolValue -Value $_.passed -Default $false) })
$blockerChain = @()
$blockerIndex = 1

if (-not $line133GatePass) {
    $blockerChain += [PSCustomObject]@{
        index = $blockerIndex
        blocker_id = "line133_preflight_gate"
        source = $runSummaryPath
        evidence = ("required_readiness_passed={0}; all_levels_successful={1}; successful_level_count={2}/{3}" -f `
            $line133RequiredReadinessPassed, $line133AllLevelsSuccessful, $line133SuccessfulLevelCount, $levelsTotal)
        blocks_next = "Line 133 known-good requests did not execute successfully for all levels."
    }
    $blockerIndex += 1
}

foreach ($check in $failedChecks) {
    $checkName = [string]$check.name
    $actual = ""
    if ($check.PSObject.Properties.Name -contains "actual" -and $null -ne $check.actual) {
        $actual = [string]$check.actual
    }

    $message = ""
    if ($check.PSObject.Properties.Name -contains "message" -and $null -ne $check.message) {
        $message = [string]$check.message
    }

    $evidenceText = $message
    if (-not [string]::IsNullOrWhiteSpace($actual)) {
        $evidenceText = "{0}; actual={1}" -f $message, $actual
    }

    $blockerChain += [PSCustomObject]@{
        index = $blockerIndex
        blocker_id = ("line133_preflight.{0}" -f $checkName)
        source = $preflightSummaryPath
        evidence = $evidenceText
        blocks_next = (Get-BlockerImpact -CheckName $checkName)
    }
    $blockerIndex += 1
}

$blockedLevels = @($normalizedRows | Where-Object { $_.status_hint.Trim().ToLowerInvariant() -eq "blocked_preflight" })
if ($blockedLevels.Count -gt 0) {
    $blockedList = ($blockedLevels | ForEach-Object { $_.level }) -join ", "
    $blockerChain += [PSCustomObject]@{
        index = $blockerIndex
        blocker_id = "line133_level_matrix.blocked_preflight"
        source = $levelMatrixPath
        evidence = ("status_hint=blocked_preflight for: {0}" -f $blockedList)
        blocks_next = "No per-level extraction run outputs exist to verify completeness."
    }
    $blockerIndex += 1
}

if (-not $line135GatePass) {
    $blockerChain += [PSCustomObject]@{
        index = $blockerIndex
        blocker_id = "line135_strict_fail"
        source = $levelMatrixPath
        evidence = ("levels_passing={0}/{1}; avg_completeness_pct={2}" -f $levelsPassing, $levelsTotal, $avgCompleteness)
        blocks_next = "Checklist line 135 cannot be closed."
    }
    $blockerIndex += 1
}

$csvOutputPath = Join-Path $OutputDir "line135_completeness_by_level.csv"
$jsonOutputPath = Join-Path $OutputDir "line135_completeness_evidence.json"

$normalizedRows |
    Select-Object level, source_row_found, preflight_passed, executed, success, exit_code, status_hint, completeness_pct, level_pass, blocking_check, notes |
    Export-Csv -LiteralPath $csvOutputPath -NoTypeInformation -Encoding UTF8

$jsonPayload = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    owner = "W6-A2"
    checklist_line = 135
    deterministic_selection = [ordered]@{
        selection_mode = $selectionMode
        selected_stamp = $selectedStamp
        complete_stamps_desc = $completeStampsDesc
    }
    inputs = [ordered]@{
        line133_run_summary_json = $runSummaryPath
        line133_preflight_summary_json = $preflightSummaryPath
        line133_level_matrix_csv = $levelMatrixPath
    }
    criteria = [ordered]@{
        line133_gate = "required_readiness_passed=true AND all_levels_successful=true AND successful_level_count=5"
        line135_level_completeness = "For each level L1Quick..L5Extreme: executed=true AND success=true AND status_hint != blocked_preflight"
    }
    summary = [ordered]@{
        line133_gate_pass = $line133GatePass
        line135_gate_pass = $line135GatePass
        strict_verdict = if ($line135GatePass) { "PASS" } else { "FAIL" }
        levels_total = $levelsTotal
        levels_present = $levelsPresent
        levels_executed = $levelsExecuted
        levels_successful = $levelsSuccessful
        levels_passing = $levelsPassing
        average_completeness_pct = $avgCompleteness
        min_completeness_pct = $minCompleteness
        max_completeness_pct = $maxCompleteness
    }
    levels = $normalizedRows
    blocker_chain = $blockerChain
}

$jsonPayload | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $jsonOutputPath -Encoding UTF8

$verdictLabel = if ($line135GatePass) { "PASS" } else { "STRICT FAIL" }

$tableLines = @(
    "| Level | Row Found | Preflight Passed | Executed | Success | Status Hint | Completeness % | Level Pass |",
    "|---|---:|---:|---:|---:|---|---:|---:|"
)
foreach ($row in $normalizedRows) {
    $tableLines += ("| {0} | {1} | {2} | {3} | {4} | {5} | {6} | {7} |" -f `
        $row.level, `
        $row.source_row_found, `
        $row.preflight_passed, `
        $row.executed, `
        $row.success, `
        $row.status_hint, `
        $row.completeness_pct, `
        $row.level_pass)
}

$chainLines = @()
foreach ($b in $blockerChain | Sort-Object index) {
    $chainLines += ('{0}. `{1}`' -f $b.index, $b.blocker_id)
    $chainLines += ('   - Source: `{0}`' -f $b.source)
    $chainLines += ('   - Evidence: `{0}`' -f $b.evidence)
    $chainLines += ('   - Blocks: `{0}`' -f $b.blocks_next)
}

$reportLines = @(
    "# W6-A2 Line 135 Extraction Completeness Report",
    "",
    ("- Verdict: **{0}**" -f $verdictLabel),
    '- Checklist line: `FULL_TASK_CHECKLIST_IN_DEPTH.md:135`',
    '- Dependency line: `FULL_TASK_CHECKLIST_IN_DEPTH.md:133`',
    ('- Generated (UTC): `{0}`' -f (Get-Date).ToUniversalTime().ToString("o")),
    ('- Deterministic line133 stamp: `{0}`' -f $selectedStamp),
    "",
    "## Regeneration Command",
    '```powershell',
    ("powershell -NoProfile -ExecutionPolicy Bypass -File {0} -RepoRoot E:/Nixe -OutputDir E:/Nixe/tallow-search/artifacts/line134 -SwarmReportPath E:/Nixe/tallow-search/artifacts/swarm6/W6_A2_line135.md" -f $MyInvocation.MyCommand.Path),
    '```',
    "",
    "## Deterministic Inputs",
    ('- `{0}`' -f $runSummaryPath),
    ('- `{0}`' -f $preflightSummaryPath),
    ('- `{0}`' -f $levelMatrixPath),
    "",
    "## Pass Criteria",
    '- Line 133 gate: `required_readiness_passed=true`, `all_levels_successful=true`, `successful_level_count=5`.',
    '- Line 135 gate: each level (`L1Quick..L5Extreme`) must have `executed=true`, `success=true`, and `status_hint != blocked_preflight`.',
    "",
    "## Per-Level Completeness"
) + $tableLines + @(
    "",
    "## Exact Blocker Chain (Tied To Line 133)"
) + $chainLines + @(
    "",
    "## Summary",
    ('- line133_gate_pass: `{0}`' -f $line133GatePass),
    ('- line135_gate_pass: `{0}`' -f $line135GatePass),
    ('- levels_present: `{0}/{1}`' -f $levelsPresent, $levelsTotal),
    ('- levels_executed: `{0}/{1}`' -f $levelsExecuted, $levelsTotal),
    ('- levels_successful: `{0}/{1}`' -f $levelsSuccessful, $levelsTotal),
    ('- levels_passing: `{0}/{1}`' -f $levelsPassing, $levelsTotal),
    ('- average_completeness_pct: `{0}`' -f $avgCompleteness),
    ('- min_completeness_pct: `{0}`' -f $minCompleteness),
    ('- max_completeness_pct: `{0}`' -f $maxCompleteness),
    "",
    "## Output Artifacts",
    ('- `{0}`' -f $csvOutputPath),
    ('- `{0}`' -f $jsonOutputPath),
    ('- `{0}`' -f $SwarmReportPath),
    "",
    "No checklist file edits were performed."
)

$reportLines | Set-Content -LiteralPath $SwarmReportPath -Encoding UTF8

Write-Host ("line135 report generated with line133 stamp: {0}" -f $selectedStamp)
Write-Host ("CSV:  {0}" -f $csvOutputPath)
Write-Host ("JSON: {0}" -f $jsonOutputPath)
Write-Host ("MD:   {0}" -f $SwarmReportPath)
