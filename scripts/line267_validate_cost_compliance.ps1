param(
    [string]$RepoRoot = "E:\\Nixe",
    [string]$OutputRoot = "",
    [string]$OwnerReportPath = "",
    [double]$ReductionThresholdPercent = 70.0,
    [string]$Line267ConfigPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-DefaultPath {
    param(
        [string]$InputPath,
        [string]$DefaultPath
    )
    if ([string]::IsNullOrWhiteSpace($InputPath)) {
        return $DefaultPath
    }
    return $InputPath
}

function Try-ReadJson {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) {
        return $null
    }
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    try {
        return (Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function ConvertTo-NullableDouble {
    param($Value)
    if ($null -eq $Value) {
        return $null
    }
    try {
        return [double]$Value
    } catch {
        return $null
    }
}

function ConvertTo-NullableBool {
    param($Value)
    if ($null -eq $Value) {
        return $null
    }
    if ($Value -is [bool]) {
        return [bool]$Value
    }
    $text = ([string]$Value).Trim().ToLowerInvariant()
    if ([string]::IsNullOrWhiteSpace($text)) {
        return $null
    }
    if ($text -in @("true", "1", "yes", "y", "checked", "pass", "passed", "approved")) {
        return $true
    }
    if ($text -in @("false", "0", "no", "n", "unchecked", "fail", "failed", "rejected", "needs_manual")) {
        return $false
    }
    return $null
}

function To-Invariant {
    param(
        $Value,
        [string]$Format = "F6"
    )
    if ($null -eq $Value -or [string]::IsNullOrWhiteSpace([string]$Value)) {
        return "null"
    }
    try {
        return ([double]$Value).ToString($Format, [System.Globalization.CultureInfo]::InvariantCulture)
    } catch {
        return [string]$Value
    }
}

$OutputRoot = Resolve-DefaultPath -InputPath $OutputRoot -DefaultPath (Join-Path $RepoRoot "tallow-search\\artifacts\\line262")
$OwnerReportPath = Resolve-DefaultPath -InputPath $OwnerReportPath -DefaultPath (Join-Path $RepoRoot "tallow-search\\artifacts\\swarm4\\A8_line267.md")
$Line267ConfigPath = Resolve-DefaultPath -InputPath $Line267ConfigPath -DefaultPath (Join-Path $RepoRoot "scripts\\line267_policy.json")

$GateScriptPath = Join-Path $RepoRoot "scripts\\cost_compliance_gate.ps1"
$GateOutputPath = Join-Path $OutputRoot "line262_cost_compliance_gate_latest.json"
$Line267GatePath = Join-Path $OutputRoot "line267_cost_compliance_gate_latest.json"
$ValidationJsonPath = Join-Path $OutputRoot "line262_validation_report.json"
$StrictEvidencePath = Join-Path $OutputRoot "line267_strict_fail_evidence_latest.json"

if (-not (Test-Path -LiteralPath $GateScriptPath -PathType Leaf)) {
    throw "Missing gate script: $GateScriptPath"
}

if (-not (Test-Path -LiteralPath $OutputRoot -PathType Container)) {
    New-Item -Path $OutputRoot -ItemType Directory -Force | Out-Null
}

$ownerDir = Split-Path -Path $OwnerReportPath -Parent
if (-not (Test-Path -LiteralPath $ownerDir -PathType Container)) {
    New-Item -Path $ownerDir -ItemType Directory -Force | Out-Null
}

& $GateScriptPath -RepoRoot $RepoRoot -OutputJson $GateOutputPath -Line267ConfigPath $Line267ConfigPath | Out-Null

$gate = Try-ReadJson -Path $GateOutputPath
if ($null -eq $gate) {
    throw "Unable to read gate output: $GateOutputPath"
}

$latestRun = $gate.latest_run
$latestMeasurableRun = $gate.latest_measurable_run
$costReduction = $gate.cost_reduction_reference

$baselineCost = $null
$latestCost = $null
$reductionRatio = $null
$reductionPercent = $null
$absoluteReduction = $null

if ($null -ne $costReduction) {
    $baselineCost = $costReduction.baseline_cost_per_1m_valid_records_usd
    $latestCost = $costReduction.latest_cost_per_1m_valid_records_usd
    $reductionRatio = $costReduction.reduction_ratio
    $reductionPercent = $costReduction.reduction_percent
}
if ($null -ne $baselineCost -and $null -ne $latestCost) {
    $absoluteReduction = [math]::Round(([double]$baselineCost - [double]$latestCost), 6)
}

$policyThreshold = ConvertTo-NullableDouble -Value $gate.line267_policy.threshold_percent
$effectiveThreshold = if ($null -ne $policyThreshold) { $policyThreshold } else { [double]$ReductionThresholdPercent }
$thresholdMet = $false
if ($null -ne $reductionPercent) {
    $thresholdMet = ([double]$reductionPercent -ge [double]$effectiveThreshold)
}

$signoffEntries = @()
if ($null -ne $gate.line267_signoff_entries) {
    $signoffEntries = @($gate.line267_signoff_entries)
} elseif ($null -ne $gate.line262_signoff_entries) {
    $signoffEntries = @($gate.line262_signoff_entries)
}

$statusFields = @("current_state", "verified_status", "sign_off", "gate_status", "proposed_checkbox")
$statusValues = New-Object System.Collections.Generic.List[string]
$negativeStatusRows = New-Object System.Collections.Generic.List[object]

foreach ($entry in $signoffEntries) {
    $negativeFields = New-Object System.Collections.Generic.List[string]

    foreach ($field in $statusFields) {
        $raw = ""
        try {
            $raw = [string]$entry.$field
        } catch {
            $raw = ""
        }
        if ([string]::IsNullOrWhiteSpace($raw)) {
            continue
        }
        $normalized = $raw.Trim().ToLowerInvariant()
        $statusValues.Add($normalized) | Out-Null

        if ($normalized -in @("unchecked", "needs_manual", "reject", "rejected", "fail", "failed", "verified_false", "false")) {
            $negativeFields.Add(("{0}={1}" -f $field, $normalized)) | Out-Null
        }
    }

    foreach ($boolField in @("signoff_complete", "compliance_signoff_complete")) {
        $boolVal = ConvertTo-NullableBool -Value $entry.$boolField
        if ($null -eq $boolVal) {
            continue
        }
        $statusValues.Add(("{0}={1}" -f $boolField, $boolVal.ToString().ToLowerInvariant())) | Out-Null
        if (-not $boolVal) {
            $negativeFields.Add(("{0}=false" -f $boolField)) | Out-Null
        }
    }

    if ($negativeFields.Count -gt 0) {
        $negativeStatusRows.Add([pscustomobject]@{
            source_file = [string]$entry.source_file
            source_class = [string]$entry.source_class
            line = $entry.line
            line_key = [string]$entry.line_key
            observed_negative_fields = @($negativeFields.ToArray())
        }) | Out-Null
    }
}

$observedStatuses = @($statusValues | Sort-Object -Unique)
$signoffCompleteValue = ConvertTo-NullableBool -Value $gate.compliance_signoff_complete
$signoffComplete = ($signoffCompleteValue -eq $true)
$signoffCount = $signoffEntries.Count

$blockers = New-Object System.Collections.Generic.List[string]
if ($null -eq $latestRun) {
    $blockers.Add("No benchmark run summary was found for the latest window.") | Out-Null
}

if ($null -eq $latestMeasurableRun -or [double]$latestMeasurableRun.valid_records -le 0) {
    $blockers.Add("No measurable run with valid_records > 0 is available for cost/valid evaluation.") | Out-Null
}

if ($null -eq $reductionPercent) {
    $blockers.Add("Reduction percent could not be computed from selected baseline/latest measurable runs.") | Out-Null
} elseif (-not $thresholdMet) {
    $blockers.Add(("Cost reduction is {0}% but threshold requires >= {1}%." -f (To-Invariant -Value $reductionPercent -Format "F4"), (To-Invariant -Value $effectiveThreshold -Format "F4"))) | Out-Null
}

$targetThresholdConfigured = (ConvertTo-NullableBool -Value $gate.target_has_cost_threshold) -eq $true
if (-not $targetThresholdConfigured) {
    $blockers.Add("No explicit numeric threshold signal was found for line 267.") | Out-Null
}

if ($signoffCount -eq 0) {
    $blockers.Add("No line-267 compliance signoff entries were found.") | Out-Null
} elseif (-not $signoffComplete) {
    if ($observedStatuses.Count -gt 0) {
        $blockers.Add(("Compliance signoff remains incomplete; observed statuses: {0}." -f ($observedStatuses -join ", "))) | Out-Null
    } else {
        $blockers.Add("Compliance signoff remains incomplete; no approving state found.") | Out-Null
    }
}

foreach ($upstreamBlocker in @($gate.blockers)) {
    if ([string]::IsNullOrWhiteSpace([string]$upstreamBlocker)) {
        continue
    }
    $text = [string]$upstreamBlocker
    if (-not ($blockers -contains $text)) {
        $blockers.Add($text) | Out-Null
    }
}

$passFail = if ($blockers.Count -eq 0) { "PASS" } else { "FAIL" }
$gatePass = ($passFail -eq "PASS")

$thresholdEvidence = @(
    "E:/Nixe/scripts/line267_policy.json",
    "E:/Nixe/tallow-search/FULL_TASK_CHECKLIST_10000X_ALL_SITES.md:219",
    "E:/Nixe/tallow-search/MEGA_REMAINING_TASKS_CHECKLIST.md:187"
)

$line267Gate = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    checklist_line = 267
    checklist_item = "Cost per valid record reduced by target; compliance sign-off complete."
    source_line262_gate_json = $GateOutputPath
    latest_run = [ordered]@{
        run = if ($null -ne $latestRun) { $latestRun.run } else { "" }
        total_requests = if ($null -ne $latestRun) { $latestRun.total_requests } else { $null }
        valid_records = if ($null -ne $latestRun) { $latestRun.valid_records } else { $null }
        estimated_cost_usd = if ($null -ne $latestRun) { $latestRun.estimated_cost_usd } else { $null }
        cost_per_1m_valid_records_usd = if ($null -ne $latestRun) { $latestRun.cost_per_1m_valid_records_usd } else { $null }
    }
    latest_measurable_run = [ordered]@{
        run = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.run } else { "" }
        total_requests = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.total_requests } else { $null }
        valid_records = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.valid_records } else { $null }
        estimated_cost_usd = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.estimated_cost_usd } else { $null }
        cost_per_1m_valid_records_usd = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.cost_per_1m_valid_records_usd } else { $null }
    }
    cost_reduction_reference = [ordered]@{
        baseline_run = if ($null -ne $costReduction) { $costReduction.baseline_run } else { "" }
        baseline_cost_per_1m_valid_records_usd = $baselineCost
        latest_measurable_run = if ($null -ne $costReduction) { $costReduction.latest_measurable_run } else { "" }
        latest_cost_per_1m_valid_records_usd = $latestCost
        reduction_ratio = $reductionRatio
        reduction_percent = $reductionPercent
        absolute_usd_per_1m_valid_records = $absoluteReduction
        selection_mode = if ($null -ne $costReduction) { $costReduction.selection_mode } else { "" }
        selection_notes = if ($null -ne $costReduction) { $costReduction.selection_notes } else { @() }
    }
    target_threshold = [ordered]@{
        target_signal_found = $targetThresholdConfigured
        numeric_threshold_configured = $targetThresholdConfigured
        field_path = "line267_policy.threshold_percent"
        threshold_source = $thresholdEvidence
        comparator = ">="
        threshold_value = [double]$effectiveThreshold
        unit = "percent_reduction_vs_baseline"
        observed_metric = $reductionPercent
        threshold_met = $thresholdMet
    }
    compliance = [ordered]@{
        signoff_complete = $signoffComplete
        signoff_source_class = [string]$gate.line267_signoff_source_class
        line267_entry_count = $signoffCount
        observed_status_values = $observedStatuses
        unresolved_entries = @($negativeStatusRows.ToArray())
    }
    warnings = @($gate.warnings)
    blockers = @($blockers.ToArray())
    blocker_count = $blockers.Count
    line267_gate_pass = $gatePass
    gate_pass = $gatePass
    pass_fail = $passFail
}

$line267Gate | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $Line267GatePath

$report = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    checklist_line = 267
    checklist_item = "Cost per valid record reduced by target; compliance sign-off complete."
    source_gate_json = $Line267GatePath
    metrics = [ordered]@{
        latest_run = [ordered]@{
            run = if ($null -ne $latestRun) { $latestRun.run } else { "" }
            total_requests = if ($null -ne $latestRun) { $latestRun.total_requests } else { $null }
            valid_records = if ($null -ne $latestRun) { $latestRun.valid_records } else { $null }
            estimated_cost_usd = if ($null -ne $latestRun) { $latestRun.estimated_cost_usd } else { $null }
            cost_per_1m_valid_records_usd = if ($null -ne $latestRun) { $latestRun.cost_per_1m_valid_records_usd } else { $null }
        }
        latest_measurable_run = [ordered]@{
            run = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.run } else { "" }
            total_requests = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.total_requests } else { $null }
            valid_records = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.valid_records } else { $null }
            estimated_cost_usd = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.estimated_cost_usd } else { $null }
            cost_per_1m_valid_records_usd = if ($null -ne $latestMeasurableRun) { $latestMeasurableRun.cost_per_1m_valid_records_usd } else { $null }
        }
        baseline_reference = [ordered]@{
            run = if ($null -ne $costReduction) { $costReduction.baseline_run } else { "" }
            cost_per_1m_valid_records_usd = $baselineCost
        }
        reduction = [ordered]@{
            absolute_usd_per_1m_valid_records = $absoluteReduction
            reduction_ratio = $reductionRatio
            reduction_percent = $reductionPercent
        }
    }
    target_threshold = [ordered]@{
        target_signal_found = $targetThresholdConfigured
        numeric_threshold_configured = $targetThresholdConfigured
        field_path = "line267_policy.threshold_percent"
        threshold_source = $thresholdEvidence
        comparator = ">="
        threshold_value = [double]$effectiveThreshold
        unit = "percent_reduction_vs_baseline"
        observed_metric = $reductionPercent
        threshold_met = $thresholdMet
    }
    compliance = [ordered]@{
        signoff_complete = $signoffComplete
        signoff_source_class = [string]$gate.line267_signoff_source_class
        line267_entry_count = $signoffCount
        observed_status_values = $observedStatuses
        unresolved_entries = @($negativeStatusRows.ToArray())
    }
    blockers = @($blockers.ToArray())
    pass_fail = $passFail
    gate_pass = $gatePass
}

$report | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $ValidationJsonPath

$latestRunId = if ($null -ne $latestRun) { [string]$latestRun.run } else { "n/a" }
$latestRunValid = if ($null -ne $latestRun) { [string]$latestRun.valid_records } else { "n/a" }
$statusText = if ($observedStatuses.Count -gt 0) { $observedStatuses -join ", " } else { "(none)" }
$blockerText = if ($blockers.Count -gt 0) { (@($blockers.ToArray()) | ForEach-Object { "- $_" }) -join "`r`n" } else { "- none" }

$latestSignoffFile = ""
$latestSignoffMtime = ""
foreach ($entry in $signoffEntries) {
    $p = [string]$entry.source_file
    if ([string]::IsNullOrWhiteSpace($p)) {
        continue
    }
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
        continue
    }
    $mtime = (Get-Item -LiteralPath $p).LastWriteTime
    if ([string]::IsNullOrWhiteSpace($latestSignoffFile) -or $mtime -gt [datetime]$latestSignoffMtime) {
        $latestSignoffFile = $p
        $latestSignoffMtime = $mtime.ToString("yyyy-MM-dd HH:mm:ss zzz")
    }
}

$strictEvidence = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    checklist_line = 267
    checklist_item = "Cost per valid record reduced by target; compliance sign-off complete."
    strict_decision = $passFail
    gate_pass = $gatePass
    source_gate_json = (($Line267GatePath -replace "\\", "/") -replace "/{2,}", "/")
    latest_bench_run_seen = [ordered]@{
        run = if ($null -ne $latestRun) { $latestRun.run } else { "n/a" }
        mtime_local = if ($null -ne $latestRun) { (Get-Date).ToString("yyyy-MM-dd HH:mm:ss zzz") } else { "" }
    }
    latest_signoff_file_seen = [ordered]@{
        file = if ([string]::IsNullOrWhiteSpace($latestSignoffFile)) { "" } else { (Split-Path -Path $latestSignoffFile -Leaf) }
        mtime_local = $latestSignoffMtime
    }
    metrics = [ordered]@{
        latest_run = $line267Gate.latest_run
        latest_measurable_run = $line267Gate.latest_measurable_run
        reduction_percent = $reductionPercent
        threshold_percent = [double]$effectiveThreshold
        threshold_met = $thresholdMet
        compliance_signoff_complete = $signoffComplete
    }
    blockers = @($blockers.ToArray())
    blocker_count = $blockers.Count
}
$strictEvidence | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $StrictEvidencePath

$validationDisplayPath = (($ValidationJsonPath -replace "\\", "/") -replace "/{2,}", "/")
$gateDisplayPath = (($Line267GatePath -replace "\\", "/") -replace "/{2,}", "/")
$strictDisplayPath = (($StrictEvidencePath -replace "\\", "/") -replace "/{2,}", "/")

$negativeEntryLines = @()
foreach ($row in @($negativeStatusRows.ToArray())) {
    $lineKeyText = if ([string]::IsNullOrWhiteSpace([string]$row.line_key)) { "line_key=(none)" } else { "line_key=$($row.line_key)" }
    $fieldsText = @($row.observed_negative_fields) -join ", "
    $negativeEntryLines += ("- {0} [{1}] ({2}): {3}" -f $row.source_file, $row.source_class, $lineKeyText, $fieldsText)
}
if ($negativeEntryLines.Count -eq 0) {
    $negativeEntryLines += "- none"
}
$negativeEntryText = $negativeEntryLines -join "`r`n"

$markdown = @"
# Worker 4 Report: Line 267 Cost/Compliance Gate

- Generated (UTC): $((Get-Date).ToUniversalTime().ToString("o"))
- Checklist line: 267
- Item: Cost per valid record reduced by target; compliance sign-off complete.
- Gate JSON: $gateDisplayPath
- Validation JSON: $validationDisplayPath
- Strict evidence JSON: $strictDisplayPath

## Numeric Threshold Evaluation

- Threshold: reduction_percent >= $(To-Invariant -Value $effectiveThreshold -Format "F4")%
- Threshold evidence:
  - E:/Nixe/scripts/line267_policy.json
  - E:/Nixe/tallow-search/FULL_TASK_CHECKLIST_10000X_ALL_SITES.md:219
  - E:/Nixe/tallow-search/MEGA_REMAINING_TASKS_CHECKLIST.md:187
- Observed reduction_percent: $(To-Invariant -Value $reductionPercent -Format "F4")%
- threshold_met: $thresholdMet

## Signoff Evaluation

- compliance_signoff_complete: $signoffComplete
- signoff_source_class: $([string]$gate.line267_signoff_source_class)
- line267_entry_count: $signoffCount
- observed_status_values: $statusText

Unresolved signoff entries:
$negativeEntryText

## Gate Result

- latest_run: $latestRunId
- latest_run_valid_records: $latestRunValid
- pass_fail: **$passFail**

## Exact Blockers

$blockerText

## Changed Files

- E:/Nixe/scripts/cost_compliance_gate.ps1
- E:/Nixe/scripts/line267_validate_cost_compliance.ps1
- E:/Nixe/scripts/line267_policy.json
- E:/Nixe/scripts/line267_signoff_override.json
"@

Set-Content -LiteralPath $OwnerReportPath -Value $markdown

$report | ConvertTo-Json -Depth 40
