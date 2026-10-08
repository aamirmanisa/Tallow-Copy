param(
    [string]$RepoRoot = "E:\\Nixe",
    [string]$OutputRoot = "",
    [string]$SwarmReportPath = ""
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

function Find-FirstCostThreshold {
    param(
        $Node,
        [string]$PathPrefix = ""
    )

    if ($null -eq $Node) {
        return $null
    }

    if ($Node -is [System.Management.Automation.PSCustomObject] -or $Node -is [System.Collections.IDictionary]) {
        $pairs = @()
        if ($Node -is [System.Collections.IDictionary]) {
            foreach ($key in $Node.Keys) {
                $pairs += [pscustomobject]@{
                    Name = [string]$key
                    Value = $Node[$key]
                }
            }
        } else {
            foreach ($prop in $Node.PSObject.Properties) {
                $pairs += [pscustomobject]@{
                    Name = $prop.Name
                    Value = $prop.Value
                }
            }
        }

        foreach ($pair in $pairs) {
            $name = [string]$pair.Name
            $value = $pair.Value
            $nameLower = $name.ToLowerInvariant()
            $path = if ([string]::IsNullOrWhiteSpace($PathPrefix)) { $name } else { "$PathPrefix.$name" }

            $doubleValue = 0.0
            if (
                $nameLower -match "cost_per_1m_valid_records_usd|cost_target|cost_threshold|target_cost|cost_reduction|reduction_percent|reduction_ratio" -and
                [double]::TryParse([string]$value, [ref]$doubleValue)
            ) {
                return [pscustomobject]@{
                    field_name = $name
                    field_path = $path
                    value = [math]::Round($doubleValue, 6)
                }
            }

            $childHit = Find-FirstCostThreshold -Node $value -PathPrefix $path
            if ($null -ne $childHit) {
                return $childHit
            }
        }

        return $null
    }

    if ($Node -is [System.Collections.IEnumerable] -and -not ($Node -is [string])) {
        $index = 0
        foreach ($item in $Node) {
            $path = if ([string]::IsNullOrWhiteSpace($PathPrefix)) { "[$index]" } else { "$PathPrefix[$index]" }
            $childHit = Find-FirstCostThreshold -Node $item -PathPrefix $path
            if ($null -ne $childHit) {
                return $childHit
            }
            $index += 1
        }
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
$SwarmReportPath = Resolve-DefaultPath -InputPath $SwarmReportPath -DefaultPath (Join-Path $RepoRoot "tallow-search\\artifacts\\swarm3\\U7_line262.md")

$GateScriptPath = Join-Path $RepoRoot "scripts\\cost_compliance_gate.ps1"
$GateOutputPath = Join-Path $OutputRoot "line262_cost_compliance_gate_latest.json"
$ValidationJsonPath = Join-Path $OutputRoot "line262_validation_report.json"

if (-not (Test-Path -LiteralPath $GateScriptPath -PathType Leaf)) {
    throw "Missing gate script: $GateScriptPath"
}

if (-not (Test-Path -LiteralPath $OutputRoot -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputRoot -Force | Out-Null
}

$swarmDir = Split-Path -Path $SwarmReportPath -Parent
if (-not (Test-Path -LiteralPath $swarmDir -PathType Container)) {
    New-Item -ItemType Directory -Path $swarmDir -Force | Out-Null
}

& $GateScriptPath -RepoRoot $RepoRoot -OutputJson $GateOutputPath | Out-Null

$gate = Try-ReadJson -Path $GateOutputPath
if ($null -eq $gate) {
    throw "Failed to read gate JSON: $GateOutputPath"
}

$targetObj = Try-ReadJson -Path ([string]$gate.target_table_path)
$thresholdCandidate = Find-FirstCostThreshold -Node $targetObj
$thresholdConfigured = $false
$thresholdFieldPath = ""
$thresholdValue = $null
$thresholdComparator = ""
$thresholdUnit = ""
$thresholdMet = $false
$thresholdObservedMetric = $null

if ($null -ne $thresholdCandidate) {
    $thresholdConfigured = $true
    $thresholdFieldPath = [string]$thresholdCandidate.field_path
    $thresholdValue = [double]$thresholdCandidate.value
    $fieldNameLower = ([string]$thresholdCandidate.field_name).ToLowerInvariant()

    if ($fieldNameLower -match "reduction_percent") {
        $thresholdComparator = ">="
        $thresholdUnit = "percent"
        $thresholdObservedMetric = $gate.cost_reduction_reference.reduction_percent
        if ($null -ne $thresholdObservedMetric) {
            $thresholdMet = ([double]$thresholdObservedMetric -ge $thresholdValue)
        }
    } elseif ($fieldNameLower -match "ratio") {
        $thresholdComparator = ">="
        $thresholdUnit = "ratio"
        $thresholdObservedMetric = $gate.cost_reduction_reference.reduction_ratio
        if ($null -ne $thresholdObservedMetric) {
            $thresholdMet = ([double]$thresholdObservedMetric -ge $thresholdValue)
        }
    } else {
        $thresholdComparator = "<="
        $thresholdUnit = "usd_per_1m_valid_records"
        $thresholdObservedMetric = $gate.latest_measurable_run.cost_per_1m_valid_records_usd
        if ($null -ne $thresholdObservedMetric) {
            $thresholdMet = ([double]$thresholdObservedMetric -le $thresholdValue)
        }
    }
}

$baselineCost = $gate.cost_reduction_reference.baseline_cost_per_1m_valid_records_usd
$latestCost = $gate.cost_reduction_reference.latest_cost_per_1m_valid_records_usd
$absoluteReduction = $null
if ($null -ne $baselineCost -and $null -ne $latestCost) {
    $absoluteReduction = [math]::Round(([double]$baselineCost - [double]$latestCost), 6)
}

$statusFields = @("current_state", "verified_status", "sign_off", "gate_status", "proposed_checkbox")
$statusValues = New-Object System.Collections.Generic.List[string]
foreach ($entry in @($gate.line262_signoff_entries)) {
    foreach ($field in $statusFields) {
        $value = ""
        try {
            $value = [string]$entry.$field
        } catch {
            $value = ""
        }
        if ([string]::IsNullOrWhiteSpace($value)) {
            continue
        }
        $statusValues.Add($value.Trim().ToLowerInvariant()) | Out-Null
    }
}
$observedStatuses = @($statusValues | Sort-Object -Unique)

$passFail = if ([bool]$gate.line262_gate_pass) { "PASS" } else { "FAIL" }

$report = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    checklist_line = 262
    checklist_item = "Cost per valid record reduced by target; compliance sign-off complete."
    source_gate_json = $GateOutputPath
    metrics = [ordered]@{
        latest_run = [ordered]@{
            run = $gate.latest_run.run
            total_requests = $gate.latest_run.total_requests
            valid_records = $gate.latest_run.valid_records
            estimated_cost_usd = $gate.latest_run.estimated_cost_usd
            cost_per_1m_valid_records_usd = $gate.latest_run.cost_per_1m_valid_records_usd
        }
        latest_measurable_run = [ordered]@{
            run = $gate.latest_measurable_run.run
            total_requests = $gate.latest_measurable_run.total_requests
            valid_records = $gate.latest_measurable_run.valid_records
            estimated_cost_usd = $gate.latest_measurable_run.estimated_cost_usd
            cost_per_1m_valid_records_usd = $gate.latest_measurable_run.cost_per_1m_valid_records_usd
        }
        baseline_reference = [ordered]@{
            run = $gate.cost_reduction_reference.baseline_run
            cost_per_1m_valid_records_usd = $gate.cost_reduction_reference.baseline_cost_per_1m_valid_records_usd
        }
        reduction = [ordered]@{
            absolute_usd_per_1m_valid_records = $absoluteReduction
            reduction_ratio = $gate.cost_reduction_reference.reduction_ratio
            reduction_percent = $gate.cost_reduction_reference.reduction_percent
        }
    }
    target_threshold = [ordered]@{
        target_signal_found = [bool]$gate.target_has_cost_threshold
        numeric_threshold_configured = $thresholdConfigured
        field_path = $thresholdFieldPath
        comparator = $thresholdComparator
        threshold_value = $thresholdValue
        unit = $thresholdUnit
        observed_metric = $thresholdObservedMetric
        threshold_met = $thresholdMet
    }
    compliance = [ordered]@{
        signoff_complete = [bool]$gate.compliance_signoff_complete
        line262_entry_count = @($gate.line262_signoff_entries).Count
        observed_status_values = $observedStatuses
    }
    blockers = @($gate.blockers)
    pass_fail = $passFail
}

$report | ConvertTo-Json -Depth 20 | Set-Content -Path $ValidationJsonPath

$thresholdLine = ""
if ($thresholdConfigured) {
    $thresholdLine = "- Threshold: $thresholdComparator $(To-Invariant -Value $thresholdValue -Format 'F6') $thresholdUnit; observed = $(To-Invariant -Value $thresholdObservedMetric -Format 'F6'); met = $thresholdMet"
} else {
    $thresholdLine = "- Threshold: not configured as numeric in uplift_target_table_v1.json (target_signal_found = $([bool]$gate.target_has_cost_threshold))."
}

$statusText = if ($observedStatuses.Count -gt 0) { ($observedStatuses -join ", ") } else { "(none)" }
$blockerLines = if (@($gate.blockers).Count -gt 0) {
    (@($gate.blockers) | ForEach-Object { "- $_" }) -join "`r`n"
} else {
    "- none"
}
$gateOutputDisplayPath = (($GateOutputPath -replace "\\", "/") -replace "/{2,}", "/")
$validationDisplayPath = (($ValidationJsonPath -replace "\\", "/") -replace "/{2,}", "/")

$markdown = @"
# U7 Line 262 Validation Report

- Line: 262
- Item: Cost per valid record reduced by target; compliance sign-off complete.
- Generated (UTC): $((Get-Date).ToUniversalTime().ToString("o"))
- Source gate JSON: $gateOutputDisplayPath
- Validation JSON: $validationDisplayPath

## Cost Metrics

- Latest run: $($gate.latest_run.run)  
  - valid_records = $($gate.latest_run.valid_records)  
  - estimated_cost_usd = $(To-Invariant -Value $gate.latest_run.estimated_cost_usd -Format 'F6')  
  - cost_per_1m_valid_records_usd = $(To-Invariant -Value $gate.latest_run.cost_per_1m_valid_records_usd -Format 'F6')
- Latest measurable run: $($gate.latest_measurable_run.run)  
  - valid_records = $($gate.latest_measurable_run.valid_records)  
  - cost_per_1m_valid_records_usd = $(To-Invariant -Value $gate.latest_measurable_run.cost_per_1m_valid_records_usd -Format 'F6')
- Baseline measurable run: $($gate.cost_reduction_reference.baseline_run)  
  - cost_per_1m_valid_records_usd = $(To-Invariant -Value $gate.cost_reduction_reference.baseline_cost_per_1m_valid_records_usd -Format 'F6')
- Reduction vs baseline:  
  - absolute_usd_per_1m_valid_records = $(To-Invariant -Value $absoluteReduction -Format 'F6')  
  - reduction_ratio = $(To-Invariant -Value $gate.cost_reduction_reference.reduction_ratio -Format 'F6')  
  - reduction_percent = $(To-Invariant -Value $gate.cost_reduction_reference.reduction_percent -Format 'F4')%

## Target Threshold

$thresholdLine

## Compliance Status

- compliance_signoff_complete = $([bool]$gate.compliance_signoff_complete)
- Observed status values: $statusText
- Line-262 signoff entry count: $(@($gate.line262_signoff_entries).Count)

## Gate Decision

- line262_gate_pass = $([bool]$gate.line262_gate_pass)
- **PASS/FAIL: $passFail**

## Blockers

$blockerLines
"@

Set-Content -Path $SwarmReportPath -Value $markdown

$report | ConvertTo-Json -Depth 20
