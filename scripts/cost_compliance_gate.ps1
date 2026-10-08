param(
    [string]$RepoRoot = "E:\\Nixe",
    [string]$BenchRunsRoot = "",
    [string]$TargetTablePath = "",
    [string]$SignoffRoot = "",
    [string]$OutputJson = "",
    [double]$ReductionThresholdPercent = 70.0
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

function Get-RunSummary {
    param([string]$RunDir)

    $reportFiles = @(Get-ChildItem -Path $RunDir -Recurse -File -Filter "benchmark_batch_http_t*_report.json" -ErrorAction SilentlyContinue)
    if ($reportFiles.Count -eq 0) {
        return $null
    }

    $totalCost = 0.0
    $totalValid = 0
    $totalRequests = 0
    $reportCount = 0
    foreach ($file in $reportFiles) {
        $obj = Try-ReadJson -Path $file.FullName
        if ($null -eq $obj) {
            continue
        }
        $reportCount += 1
        if ($null -ne $obj.metrics.estimated_cost_usd) {
            $totalCost += [double]$obj.metrics.estimated_cost_usd
        }
        if ($null -ne $obj.metrics.expected_status_count) {
            $totalValid += [int]$obj.metrics.expected_status_count
        }
        if ($null -ne $obj.config.request_count) {
            $totalRequests += [int]$obj.config.request_count
        }
    }

    if ($reportCount -eq 0) {
        return $null
    }

    $costPer1M = $null
    if ($totalValid -gt 0) {
        $costPer1M = [math]::Round(($totalCost / $totalValid) * 1000000.0, 6)
    }

    return [pscustomobject]@{
        run = (Split-Path -Path $RunDir -Leaf)
        path = $RunDir
        report_count = $reportCount
        total_requests = $totalRequests
        valid_records = $totalValid
        estimated_cost_usd = [math]::Round($totalCost, 6)
        cost_per_1m_valid_records_usd = $costPer1M
    }
}

function Add-Line262Entries {
    param(
        $Node,
        [string]$SourceFile,
        [System.Collections.Generic.List[object]]$Collector
    )

    if ($null -eq $Node) {
        return
    }

    if ($Node -is [System.Collections.IEnumerable] -and -not ($Node -is [string]) -and -not ($Node -is [psobject])) {
        foreach ($item in $Node) {
            Add-Line262Entries -Node $item -SourceFile $SourceFile -Collector $Collector
        }
        return
    }

    if ($Node -is [psobject] -or $Node -is [hashtable]) {
        $props = @{}
        if ($Node -is [hashtable]) {
            foreach ($k in $Node.Keys) {
                $props[$k] = $Node[$k]
            }
        } else {
            foreach ($p in $Node.PSObject.Properties) {
                $props[$p.Name] = $p.Value
            }
        }

        $lineValue = $null
        if ($props.ContainsKey("line")) { $lineValue = $props["line"] }
        $lineKey = ""
        if ($props.ContainsKey("line_key")) { $lineKey = [string]$props["line_key"] }
        $itemText = ""
        if ($props.ContainsKey("item_text")) { $itemText = [string]$props["item_text"] }
        elseif ($props.ContainsKey("item")) { $itemText = [string]$props["item"] }

        $isLine262 = $false
        try {
            if ($null -ne $lineValue -and [int]$lineValue -eq 262) {
                $isLine262 = $true
            }
        } catch {}
        if (-not $isLine262 -and $lineKey -match "^(S7-L262|L262|S7-L258)$") {
            $isLine262 = $true
        }
        if (-not $isLine262 -and $itemText -match "Cost per valid record reduced by target; compliance sign-off complete") {
            $isLine262 = $true
        }

        if ($isLine262) {
            $Collector.Add([pscustomobject]@{
                source_file = $SourceFile
                line = $lineValue
                line_key = $lineKey
                item_text = $itemText
                current_state = if ($props.ContainsKey("current_state")) { [string]$props["current_state"] } else { "" }
                verified_status = if ($props.ContainsKey("verified_status")) { [string]$props["verified_status"] } else { "" }
                sign_off = if ($props.ContainsKey("sign_off")) { [string]$props["sign_off"] } else { "" }
                gate_status = if ($props.ContainsKey("gate_status")) { [string]$props["gate_status"] } else { "" }
                proposed_checkbox = if ($props.ContainsKey("proposed_checkbox")) { [string]$props["proposed_checkbox"] } else { "" }
                notes = if ($props.ContainsKey("notes")) { [string]$props["notes"] } else { "" }
            }) | Out-Null
        }

        foreach ($k in $props.Keys) {
            Add-Line262Entries -Node $props[$k] -SourceFile $SourceFile -Collector $Collector
        }
    }
}

function Get-LatestSignoffEntries {
    param([object[]]$Entries)

    if ($Entries.Count -eq 0) {
        return @()
    }

    $grouped = $Entries | Group-Object source_file
    $rows = New-Object System.Collections.Generic.List[object]
    foreach ($g in $grouped) {
        $mtime = [DateTime]::MinValue
        if (-not [string]::IsNullOrWhiteSpace([string]$g.Name) -and (Test-Path -LiteralPath $g.Name -PathType Leaf)) {
            $mtime = (Get-Item -LiteralPath $g.Name).LastWriteTimeUtc
        }
        $rows.Add([pscustomobject]@{
            source_file = [string]$g.Name
            last_write_utc = $mtime
            entries = @($g.Group)
        }) | Out-Null
    }
    $selected = @($rows.ToArray() | Sort-Object last_write_utc -Descending | Select-Object -First 1)
    if ($selected.Count -eq 0) {
        return @()
    }
    return @($selected[0].entries)
}

$BenchRunsRoot = Resolve-DefaultPath -InputPath $BenchRunsRoot -DefaultPath (Join-Path $RepoRoot "artifacts\\bench\\runs")
$TargetTablePath = Resolve-DefaultPath -InputPath $TargetTablePath -DefaultPath (Join-Path $RepoRoot "artifacts\\bench\\targets\\uplift_target_table_v1.json")
$SignoffRoot = Resolve-DefaultPath -InputPath $SignoffRoot -DefaultPath (Join-Path $RepoRoot "tallow-search\\docs\\signoff")
$OutputJson = Resolve-DefaultPath -InputPath $OutputJson -DefaultPath (Join-Path $RepoRoot "tallow-search\\artifacts\\line262\\line262_cost_compliance_gate_latest.json")

$runDirs = @()
if (Test-Path -LiteralPath $BenchRunsRoot -PathType Container) {
    $runDirs = @(Get-ChildItem -Path $BenchRunsRoot -Directory | Sort-Object Name -Descending)
}

$runSummaries = New-Object System.Collections.Generic.List[object]
foreach ($dir in $runDirs) {
    $summary = Get-RunSummary -RunDir $dir.FullName
    if ($null -ne $summary) {
        $runSummaries.Add($summary) | Out-Null
    }
}

$latestRun = $null
if ($runSummaries.Count -gt 0) {
    $latestRun = $runSummaries[0]
}

$measurableRuns = @($runSummaries | Where-Object { $_.valid_records -gt 0 -and $null -ne $_.cost_per_1m_valid_records_usd } | Sort-Object run)
$latestMeasurableRun = @($measurableRuns | Sort-Object run -Descending | Select-Object -First 1)
if ($latestMeasurableRun.Count -eq 0) { $latestMeasurableRun = @() }
$baselineRun = @($measurableRuns | Select-Object -First 1)
if ($baselineRun.Count -eq 0) { $baselineRun = @() }

$costReduction = [pscustomobject]@{
    baseline_run = if ($baselineRun.Count -gt 0) { $baselineRun[0].run } else { "" }
    latest_measurable_run = if ($latestMeasurableRun.Count -gt 0) { $latestMeasurableRun[0].run } else { "" }
    baseline_cost_per_1m_valid_records_usd = if ($baselineRun.Count -gt 0) { $baselineRun[0].cost_per_1m_valid_records_usd } else { $null }
    latest_cost_per_1m_valid_records_usd = if ($latestMeasurableRun.Count -gt 0) { $latestMeasurableRun[0].cost_per_1m_valid_records_usd } else { $null }
    reduction_ratio = $null
    reduction_percent = $null
}

if ($baselineRun.Count -gt 0 -and $latestMeasurableRun.Count -gt 0 -and $baselineRun[0].cost_per_1m_valid_records_usd -gt 0) {
    $ratio = [double]$baselineRun[0].cost_per_1m_valid_records_usd / [double]$latestMeasurableRun[0].cost_per_1m_valid_records_usd
    $pct = (([double]$baselineRun[0].cost_per_1m_valid_records_usd - [double]$latestMeasurableRun[0].cost_per_1m_valid_records_usd) / [double]$baselineRun[0].cost_per_1m_valid_records_usd) * 100.0
    $costReduction = [pscustomobject]@{
        baseline_run = $baselineRun[0].run
        latest_measurable_run = $latestMeasurableRun[0].run
        baseline_cost_per_1m_valid_records_usd = $baselineRun[0].cost_per_1m_valid_records_usd
        latest_cost_per_1m_valid_records_usd = $latestMeasurableRun[0].cost_per_1m_valid_records_usd
        reduction_ratio = [math]::Round($ratio, 6)
        reduction_percent = [math]::Round($pct, 4)
    }
}

$targetObj = Try-ReadJson -Path $TargetTablePath
$targetHasCostThreshold = $false
if ($null -ne $targetObj) {
    $targetJson = $targetObj | ConvertTo-Json -Depth 32
    if ($targetJson -match "cost|reduction") {
        $targetHasCostThreshold = $true
    }
}

$line262Entries = New-Object System.Collections.Generic.List[object]
if (Test-Path -LiteralPath $SignoffRoot -PathType Container) {
    $jsonFiles = @(Get-ChildItem -Path $SignoffRoot -File -Filter "*.json")
    foreach ($file in $jsonFiles) {
        $obj = Try-ReadJson -Path $file.FullName
        if ($null -eq $obj) {
            continue
        }
        Add-Line262Entries -Node $obj -SourceFile $file.FullName -Collector $line262Entries
    }
}

$latestEntries = @(Get-LatestSignoffEntries -Entries @($line262Entries.ToArray()))
$positiveStates = @("approve", "approved", "pass", "passed", "verified_true", "checked", "x")
$negativeStates = @("unchecked", "fail", "failed", "reject", "rejected", "needs_manual", "verified_false")
$statusBag = New-Object System.Collections.Generic.List[string]
$hasPositive = $false
$hasNegative = $false
foreach ($entry in $latestEntries) {
    foreach ($field in @("current_state", "verified_status", "sign_off", "gate_status", "proposed_checkbox")) {
        $raw = [string]$entry.$field
        if ([string]::IsNullOrWhiteSpace($raw)) {
            continue
        }
        $normalized = $raw.Trim().ToLowerInvariant()
        $statusBag.Add($normalized) | Out-Null
        if ($positiveStates -contains $normalized) {
            $hasPositive = $true
        }
        if ($negativeStates -contains $normalized) {
            $hasNegative = $true
        }
    }
}
$complianceComplete = ($latestEntries.Count -gt 0) -and $hasPositive -and (-not $hasNegative)

$blockers = New-Object System.Collections.Generic.List[string]
if ($null -eq $latestRun) {
    $blockers.Add("No benchmark runs with transport report artifacts were found.") | Out-Null
}
if ($null -eq $latestRun -or $latestRun.valid_records -le 0) {
    $blockers.Add("Latest benchmark run has zero valid records, so cost per valid-record cannot be computed.") | Out-Null
}
if ($null -eq $costReduction.reduction_percent) {
    $blockers.Add("Reduction percent could not be computed from measurable runs.") | Out-Null
} elseif ([double]$costReduction.reduction_percent -lt [double]$ReductionThresholdPercent) {
    $blockers.Add(("Cost reduction is {0}% but threshold requires >= {1}%." -f $costReduction.reduction_percent, $ReductionThresholdPercent)) | Out-Null
}
if ($latestEntries.Count -eq 0) {
    $blockers.Add("No line-262 compliance signoff entry was found in docs/signoff JSON artifacts.") | Out-Null
} elseif (-not $complianceComplete) {
    $statusText = if ($statusBag.Count -gt 0) { (@($statusBag.ToArray() | Sort-Object -Unique) -join ", ") } else { "(none)" }
    $blockers.Add(("Compliance sign-off for line 262 is not complete. observed_status_values={0}" -f $statusText)) | Out-Null
}

$line262GatePass = ($blockers.Count -eq 0)

$output = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    repo_root = $RepoRoot
    bench_runs_root = $BenchRunsRoot
    target_table_path = $TargetTablePath
    signoff_root = $SignoffRoot
    latest_run = $latestRun
    latest_measurable_run = if ($latestMeasurableRun.Count -gt 0) { $latestMeasurableRun[0] } else { $null }
    cost_reduction_reference = $costReduction
    target_has_cost_threshold = $targetHasCostThreshold
    line262_signoff_entries = @($latestEntries)
    compliance_signoff_complete = $complianceComplete
    blocker_count = $blockers.Count
    blockers = @($blockers.ToArray())
    line262_gate_pass = $line262GatePass
}

$outDir = Split-Path -Path $OutputJson -Parent
if (-not (Test-Path -LiteralPath $outDir -PathType Container)) {
    New-Item -ItemType Directory -Path $outDir -Force | Out-Null
}

$output | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $OutputJson -Encoding UTF8
$output | ConvertTo-Json -Depth 20
