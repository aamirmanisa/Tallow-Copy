[CmdletBinding()]
param(
    [string]$BenchRoot = "E:\Nixe\artifacts\bench",
    [string]$BenchmarkReportPath = "",
    [string]$BaselineSnapshotPath = "",
    [string]$TargetTablePath = "",
    [string]$OutputDir = "E:\Nixe\artifacts\phase7_evidence",
    [string]$WaveTag = "wave2",
    [switch]$RequireLiveEvidenceForUpliftClaim = $true
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
}

function Try-ReadJsonFile {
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

function Test-HasProperty {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string]$Name
    )
    if ($null -eq $Object) {
        return $false
    }
    return $null -ne ($Object.PSObject.Properties | Where-Object { $_.Name -eq $Name } | Select-Object -First 1)
}

function To-NullableDouble {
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

function To-Boolean {
    param($Value)
    if ($null -eq $Value) {
        return $false
    }
    if ($Value -is [bool]) {
        return [bool]$Value
    }
    $text = ([string]$Value).Trim().ToLowerInvariant()
    return @("1", "true", "yes", "y").Contains($text)
}

function Round-Nullable {
    param(
        [Parameter(Mandatory = $false)]$Value,
        [int]$Digits = 6
    )
    if ($null -eq $Value) {
        return $null
    }
    return [math]::Round([double]$Value, $Digits)
}

function Ratio-OrNull {
    param(
        [Parameter(Mandatory = $false)]$Numerator,
        [Parameter(Mandatory = $false)]$Denominator
    )
    $n = To-NullableDouble $Numerator
    $d = To-NullableDouble $Denominator
    if ($null -eq $n -or $null -eq $d -or $d -le 0) {
        return $null
    }
    return $n / $d
}

function Higher-Better-Uplift {
    param(
        [Parameter(Mandatory = $false)]$Current,
        [Parameter(Mandatory = $false)]$Baseline
    )
    return Ratio-OrNull -Numerator $Current -Denominator $Baseline
}

function Lower-Better-Uplift {
    param(
        [Parameter(Mandatory = $false)]$Current,
        [Parameter(Mandatory = $false)]$Baseline
    )
    return Ratio-OrNull -Numerator $Baseline -Denominator $Current
}

function New-LineResult {
    param(
        [Parameter(Mandatory = $true)][string]$LineKey,
        [Parameter(Mandatory = $true)][string]$Section,
        [Parameter(Mandatory = $true)][string]$ItemText,
        [Parameter(Mandatory = $true)][ValidateSet("verified_true", "verified_false", "needs_manual")][string]$VerifiedStatus,
        [string[]]$Evidence = @(),
        [string]$Notes = ""
    )
    [PSCustomObject]@{
        line_key = $LineKey
        section = $Section
        item_text = $ItemText
        verified_status = $VerifiedStatus
        proposed_checkbox = $(if ($VerifiedStatus -eq "verified_true") { "x" } else { " " })
        evidence = @($Evidence | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
        notes = $Notes
    }
}

function Resolve-LatestBenchmarkReportPath {
    param(
        [string]$BenchRootPath,
        [string]$ExplicitPath
    )
    if (-not [string]::IsNullOrWhiteSpace($ExplicitPath)) {
        return $ExplicitPath
    }
    $runsRoot = Join-Path $BenchRootPath "runs"
    if (-not (Test-Path -LiteralPath $runsRoot -PathType Container)) {
        return ""
    }
    $candidates = @(Get-ChildItem -Path $runsRoot -Recurse -File -Filter "benchmark_all_sites_report.json" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTimeUtc -Descending)
    if ($candidates.Count -eq 0) {
        return ""
    }
    return $candidates[0].FullName
}

function Resolve-LatestBaselineSnapshotPath {
    param(
        [string]$BenchRootPath,
        [string]$ExplicitPath
    )
    if (-not [string]::IsNullOrWhiteSpace($ExplicitPath)) {
        return $ExplicitPath
    }
    $latestPath = Join-Path (Join-Path $BenchRootPath "baseline") "baseline_snapshot_latest.json"
    if (Test-Path -LiteralPath $latestPath -PathType Leaf) {
        return $latestPath
    }
    $candidates = @(Get-ChildItem -Path (Join-Path $BenchRootPath "baseline") -File -Filter "baseline_snapshot_*.json" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTimeUtc -Descending)
    if ($candidates.Count -eq 0) {
        return ""
    }
    return $candidates[0].FullName
}

function Resolve-LatestRunRoot {
    param([string]$BenchRootPath)
    $runsRoot = Join-Path $BenchRootPath "runs"
    if (-not (Test-Path -LiteralPath $runsRoot -PathType Container)) {
        return ""
    }
    $dirs = @(Get-ChildItem -Path $runsRoot -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending)
    if ($dirs.Count -eq 0) {
        return ""
    }
    return $dirs[0].FullName
}

function Find-BaselineTransportRow {
    param(
        [Parameter(Mandatory = $false)]$BaselineSnapshot,
        [Parameter(Mandatory = $true)][string]$Transport
    )
    if ($null -eq $BaselineSnapshot -or $null -eq $BaselineSnapshot.transport_baseline) {
        return $null
    }
    foreach ($row in $BaselineSnapshot.transport_baseline) {
        if ([string]$row.transport -eq $Transport) {
            return $row
        }
    }
    return $null
}

function Build-ComparisonFromRunReports {
    param(
        [Parameter(Mandatory = $true)][string]$RunRoot,
        [Parameter(Mandatory = $false)]$BaselineSnapshot
    )

    $reportFiles = @()
    if (Test-Path -LiteralPath $RunRoot -PathType Container) {
        $reportFiles = @(Get-ChildItem -Path $RunRoot -Recurse -File -Filter "benchmark_batch_http_t*_report.json" -ErrorAction SilentlyContinue |
            Sort-Object FullName)
    }

    $transportRows = New-Object System.Collections.Generic.List[object]
    $runEntries = New-Object System.Collections.Generic.List[object]

    foreach ($file in $reportFiles) {
        $m = [regex]::Match($file.Name, "benchmark_batch_http_(t[1-4])_report\.json$")
        if (-not $m.Success) {
            continue
        }
        $transport = $m.Groups[1].Value.ToUpperInvariant()
        $transportName = switch ($transport) {
            "T1" { "api_http" }
            "T2" { "static_http" }
            "T3" { "rendered_http" }
            "T4" { "browser" }
            default { "unknown" }
        }

        $runReport = Try-ReadJsonFile -Path $file.FullName
        if ($null -eq $runReport) {
            continue
        }

        $requestCount = To-NullableDouble $runReport.config.request_count
        $validRecords = To-NullableDouble $runReport.metrics.expected_status_count
        $completeRecords = To-NullableDouble $runReport.metrics.json_ok_count
        $elapsedMs = To-NullableDouble $runReport.metrics.elapsed_ms
        $estimatedCostUsd = To-NullableDouble $runReport.metrics.estimated_cost_usd

        $urlsPerMin = $null
        $recordsPerMin = $null
        if ($null -ne $elapsedMs -and $elapsedMs -gt 0) {
            $urlsPerMin = Ratio-OrNull -Numerator ($requestCount * 60000.0) -Denominator $elapsedMs
            $recordsPerMin = Ratio-OrNull -Numerator ($validRecords * 60000.0) -Denominator $elapsedMs
        }
        $successRate = Ratio-OrNull -Numerator $validRecords -Denominator $requestCount
        $completeness = Ratio-OrNull -Numerator $completeRecords -Denominator $requestCount
        $costPer1M = $null
        if ($null -ne $estimatedCostUsd -and $null -ne $validRecords -and $validRecords -gt 0) {
            $costPer1M = ($estimatedCostUsd / $validRecords) * 1000000.0
        }

        $baselineRow = Find-BaselineTransportRow -BaselineSnapshot $BaselineSnapshot -Transport $transport
        $baselineMetrics = if ($null -ne $baselineRow) { $baselineRow.metrics } else { $null }

        $upliftUrls = Higher-Better-Uplift -Current $urlsPerMin -Baseline ($baselineMetrics.urls_per_min)
        $upliftRecords = Higher-Better-Uplift -Current $recordsPerMin -Baseline ($baselineMetrics.records_per_min)
        $upliftCost = Lower-Better-Uplift -Current $costPer1M -Baseline ($baselineMetrics.cost_per_1m_valid_records_usd)
        $upliftSuccess = Higher-Better-Uplift -Current $successRate -Baseline ($baselineMetrics.success_rate)
        $upliftCompleteness = Higher-Better-Uplift -Current $completeness -Baseline ($baselineMetrics.completeness)
        $measured = $upliftRecords

        $transportRows.Add([PSCustomObject]@{
            transport = $transport
            transport_name = $transportName
            class_key = if ($null -ne $baselineRow) { [string]$baselineRow.class_key } else { "" }
            sample = [PSCustomObject]@{
                runs = 1
                request_count = $requestCount
                valid_records = $validRecords
                complete_records = $completeRecords
            }
            current_metrics = [PSCustomObject]@{
                urls_per_min = Round-Nullable -Value $urlsPerMin
                records_per_min = Round-Nullable -Value $recordsPerMin
                cost_per_1m_valid_records_usd = Round-Nullable -Value $costPer1M
                success_rate = Round-Nullable -Value $successRate
                completeness = Round-Nullable -Value $completeness
            }
            baseline_metrics = if ($null -ne $baselineMetrics) { [PSCustomObject]@{
                urls_per_min = Round-Nullable -Value $baselineMetrics.urls_per_min
                records_per_min = Round-Nullable -Value $baselineMetrics.records_per_min
                cost_per_1m_valid_records_usd = Round-Nullable -Value $baselineMetrics.cost_per_1m_valid_records_usd
                success_rate = Round-Nullable -Value $baselineMetrics.success_rate
                completeness = Round-Nullable -Value $baselineMetrics.completeness
            } } else { $null }
            uplift_ratio = [PSCustomObject]@{
                urls_per_min = Round-Nullable -Value $upliftUrls
                records_per_min = Round-Nullable -Value $upliftRecords
                cost_per_1m_valid_records_usd = Round-Nullable -Value $upliftCost
                success_rate = Round-Nullable -Value $upliftSuccess
                completeness = Round-Nullable -Value $upliftCompleteness
                measured_uplift_ratio = Round-Nullable -Value $measured
            }
        }) | Out-Null

        $runEntries.Add([PSCustomObject]@{
            run_label = if (Test-HasProperty -Object $runReport -Name "run_label") { [string]$runReport.run_label } else { $transport + "-run-01" }
            status = if (Test-HasProperty -Object $runReport -Name "status") { [string]$runReport.status } else { "UNKNOWN" }
            fallback_used = if (Test-HasProperty -Object $runReport -Name "fallback_used") { To-Boolean $runReport.fallback_used } else { $false }
            report_json = $file.FullName
        }) | Out-Null
    }

    $rows = @($transportRows.ToArray() | Sort-Object transport)
    $runs = @($runEntries.ToArray() | Sort-Object run_label)
    $measuredVals = @($rows | ForEach-Object { To-NullableDouble $_.uplift_ratio.measured_uplift_ratio } | Where-Object { $null -ne $_ })
    $avgMeasured = if ($measuredVals.Count -gt 0) { ($measuredVals | Measure-Object -Average).Average } else { $null }

    return [PSCustomObject]@{
        transport_rows = $rows
        run_entries = $runs
        measured_uplift_ratio = $avgMeasured
        non_null_measured_count = $measuredVals.Count
    }
}

Ensure-Directory -Path $OutputDir
$timestamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")

$lineResults = New-Object System.Collections.Generic.List[object]
$blockers = New-Object System.Collections.Generic.List[string]

$reportPath = Resolve-LatestBenchmarkReportPath -BenchRootPath $BenchRoot -ExplicitPath $BenchmarkReportPath
$reportObj = Try-ReadJsonFile -Path $reportPath

$resolvedBaselinePath = ""
if (-not [string]::IsNullOrWhiteSpace($BaselineSnapshotPath)) {
    $resolvedBaselinePath = $BaselineSnapshotPath
} elseif ($null -ne $reportObj -and (Test-HasProperty -Object $reportObj -Name "baseline") -and (Test-HasProperty -Object $reportObj.baseline -Name "path")) {
    $resolvedBaselinePath = [string]$reportObj.baseline.path
}
if ([string]::IsNullOrWhiteSpace($resolvedBaselinePath) -or -not (Test-Path -LiteralPath $resolvedBaselinePath -PathType Leaf)) {
    $resolvedBaselinePath = Resolve-LatestBaselineSnapshotPath -BenchRootPath $BenchRoot -ExplicitPath $resolvedBaselinePath
}
$baselineSnapshot = Try-ReadJsonFile -Path $resolvedBaselinePath

$resolvedTargetPath = ""
if (-not [string]::IsNullOrWhiteSpace($TargetTablePath)) {
    $resolvedTargetPath = $TargetTablePath
} elseif ($null -ne $reportObj -and (Test-HasProperty -Object $reportObj -Name "target_table") -and (Test-HasProperty -Object $reportObj.target_table -Name "path")) {
    $resolvedTargetPath = [string]$reportObj.target_table.path
} else {
    $resolvedTargetPath = Join-Path (Join-Path $BenchRoot "targets") "uplift_target_table_v1.json"
}

$comparisonSource = "none"
$transportRows = @()
$runRows = @()
$measuredUpliftRatio = $null

if ($null -ne $reportObj -and (Test-HasProperty -Object $reportObj -Name "transport_results")) {
    $candidateRows = @($reportObj.transport_results)
    $nonnull = @($candidateRows | ForEach-Object { To-NullableDouble $_.uplift_ratio.measured_uplift_ratio } | Where-Object { $null -ne $_ })
    if ($candidateRows.Count -gt 0 -and $nonnull.Count -gt 0) {
        $comparisonSource = "aggregate_report"
        $transportRows = $candidateRows
        if ((Test-HasProperty -Object $reportObj -Name "runs")) {
            $runRows = @($reportObj.runs)
        }
        $measuredUpliftRatio = To-NullableDouble $reportObj.summary.measured_uplift_ratio
        if ($null -eq $measuredUpliftRatio) {
            $measuredUpliftRatio = ($nonnull | Measure-Object -Average).Average
        }
    }
}

if ($comparisonSource -eq "none") {
    $runRoot = ""
    if ($null -ne $baselineSnapshot -and (Test-HasProperty -Object $baselineSnapshot -Name "source") -and (Test-HasProperty -Object $baselineSnapshot.source -Name "report_root")) {
        $runRoot = [string]$baselineSnapshot.source.report_root
    }
    if ([string]::IsNullOrWhiteSpace($runRoot) -or -not (Test-Path -LiteralPath $runRoot -PathType Container)) {
        $runRoot = Resolve-LatestRunRoot -BenchRootPath $BenchRoot
    }

    $derived = Build-ComparisonFromRunReports -RunRoot $runRoot -BaselineSnapshot $baselineSnapshot
    if (@($derived.transport_rows).Count -gt 0) {
        $comparisonSource = "derived_from_transport_reports"
        $transportRows = @($derived.transport_rows)
        $runRows = @($derived.run_entries)
        $measuredUpliftRatio = To-NullableDouble $derived.measured_uplift_ratio
    }
}

if ($comparisonSource -eq "none") {
    $latestBaselinePath = Resolve-LatestBaselineSnapshotPath -BenchRootPath $BenchRoot -ExplicitPath ""
    if (-not [string]::IsNullOrWhiteSpace($latestBaselinePath) -and ($latestBaselinePath -ne $resolvedBaselinePath)) {
        $latestBaseline = Try-ReadJsonFile -Path $latestBaselinePath
        if ($null -ne $latestBaseline) {
            $latestRunRoot = ""
            if ((Test-HasProperty -Object $latestBaseline -Name "source") -and (Test-HasProperty -Object $latestBaseline.source -Name "report_root")) {
                $latestRunRoot = [string]$latestBaseline.source.report_root
            }
            if ([string]::IsNullOrWhiteSpace($latestRunRoot) -or -not (Test-Path -LiteralPath $latestRunRoot -PathType Container)) {
                $latestRunRoot = Resolve-LatestRunRoot -BenchRootPath $BenchRoot
            }
            $latestDerived = Build-ComparisonFromRunReports -RunRoot $latestRunRoot -BaselineSnapshot $latestBaseline
            if (@($latestDerived.transport_rows).Count -gt 0) {
                $comparisonSource = "derived_from_transport_reports_latest_baseline"
                $transportRows = @($latestDerived.transport_rows)
                $runRows = @($latestDerived.run_entries)
                $measuredUpliftRatio = To-NullableDouble $latestDerived.measured_uplift_ratio
                $baselineSnapshot = $latestBaseline
                $resolvedBaselinePath = $latestBaselinePath
            }
        }
    }
}

$metricSchema = $null
if ($null -ne $reportObj -and (Test-HasProperty -Object $reportObj -Name "metric_schema")) {
    $metricSchema = $reportObj.metric_schema
}
if ($null -eq $metricSchema -and $null -ne $baselineSnapshot -and (Test-HasProperty -Object $baselineSnapshot -Name "metric_schema")) {
    $metricSchema = $baselineSnapshot.metric_schema
}

$requiredMetricKeys = @(
    "urls_per_min",
    "records_per_min",
    "cost_per_1m_valid_records_usd",
    "success_rate",
    "completeness"
)

$transportSet = @($transportRows | ForEach-Object { [string]$_.transport } | Sort-Object -Unique)
$missingTransports = @(@("T1", "T2", "T3", "T4") | Where-Object { $transportSet -notcontains $_ })
$missingMetricSchemaKeys = @()
foreach ($k in $requiredMetricKeys) {
    if ($null -eq $metricSchema -or -not (Test-HasProperty -Object $metricSchema -Name $k)) {
        $missingMetricSchemaKeys += $k
    }
}

$transportMetricCoverageOk = $true
foreach ($row in $transportRows) {
    if (-not (Test-HasProperty -Object $row -Name "current_metrics")) {
        $transportMetricCoverageOk = $false
        continue
    }
    foreach ($k in $requiredMetricKeys) {
        if (-not (Test-HasProperty -Object $row.current_metrics -Name $k)) {
            $transportMetricCoverageOk = $false
            break
        }
    }
}

$baselineMetricLineStatus = if ($missingMetricSchemaKeys.Count -eq 0 -and $missingTransports.Count -eq 0 -and $transportMetricCoverageOk) { "verified_true" } else { "verified_false" }
$baselineMetricNotes = @()
if ($missingMetricSchemaKeys.Count -gt 0) {
    $baselineMetricNotes += ("Missing metric_schema keys: " + ($missingMetricSchemaKeys -join ", "))
}
if ($missingTransports.Count -gt 0) {
    $baselineMetricNotes += ("Missing transport rows: " + ($missingTransports -join ", "))
}
if (-not $transportMetricCoverageOk) {
    $baselineMetricNotes += "One or more transport rows are missing required current_metrics keys."
}
if ($baselineMetricNotes.Count -eq 0) {
    $baselineMetricNotes += ("Metrics verified using comparison_source=" + $comparisonSource + ".")
}

$lineResults.Add((New-LineResult `
    -LineKey "7.phase_a.define_baseline_metrics_t1_t4" `
    -Section "7) P2 10,000x Program Foundations (Deep Plan) > Phase A: Metrics/Baseline (Mandatory)" `
    -ItemText "Define baseline metrics per transport (T1..T4): URLs/min, records/min, $/1M valid records, success rate, completeness." `
    -VerifiedStatus $baselineMetricLineStatus `
    -Evidence @($reportPath, $resolvedBaselinePath) `
    -Notes ($baselineMetricNotes -join " "))) | Out-Null

$baselineVersionPresent = $null -ne $baselineSnapshot -and (Test-HasProperty -Object $baselineSnapshot -Name "snapshot_version") -and -not [string]::IsNullOrWhiteSpace([string]$baselineSnapshot.snapshot_version)
$baselineSchemaOk = $null -ne $baselineSnapshot -and (Test-HasProperty -Object $baselineSnapshot -Name "schema_version") -and [string]$baselineSnapshot.schema_version -eq "bench.baseline.v1"
$baselineVersionedPathOk = -not [string]::IsNullOrWhiteSpace($resolvedBaselinePath) -and ([IO.Path]::GetFileName($resolvedBaselinePath) -match "^baseline_snapshot_.+\.json$")
$baselineLineStatus = if ($baselineVersionPresent -and $baselineSchemaOk -and $baselineVersionedPathOk) { "verified_true" } else { "verified_false" }
$baselineNotes = @()
if (-not (Test-Path -LiteralPath $resolvedBaselinePath -PathType Leaf)) {
    $baselineNotes += "Baseline snapshot path does not exist."
}
if (-not $baselineSchemaOk) {
    $baselineNotes += "Baseline schema_version is missing or not bench.baseline.v1."
}
if (-not $baselineVersionPresent) {
    $baselineNotes += "snapshot_version is missing."
}
if (-not $baselineVersionedPathOk) {
    $baselineNotes += "Baseline file name does not match baseline_snapshot_<version>.json."
}
if ($baselineNotes.Count -eq 0) {
    $baselineNotes += "Baseline snapshot is present, versioned, and schema-qualified."
}

$lineResults.Add((New-LineResult `
    -LineKey "7.phase_a.store_baseline_snapshot_versioned_json" `
    -Section "7) P2 10,000x Program Foundations (Deep Plan) > Phase A: Metrics/Baseline (Mandatory)" `
    -ItemText "Store baseline snapshot in versioned JSON." `
    -VerifiedStatus $baselineLineStatus `
    -Evidence @($resolvedBaselinePath) `
    -Notes ($baselineNotes -join " "))) | Out-Null

$targetRows = @()
if ($null -ne $reportObj -and (Test-HasProperty -Object $reportObj -Name "target_table") -and (Test-HasProperty -Object $reportObj.target_table -Name "rows")) {
    $targetRows = @($reportObj.target_table.rows)
}
if ($targetRows.Count -eq 0) {
    $targetObj = Try-ReadJsonFile -Path $resolvedTargetPath
    if ($null -ne $targetObj -and (Test-HasProperty -Object $targetObj -Name "target_table")) {
        $targetRows = @($targetObj.target_table)
    } elseif ($null -ne $baselineSnapshot -and (Test-HasProperty -Object $baselineSnapshot -Name "target_table")) {
        $targetRows = @($baselineSnapshot.target_table)
    }
}

$target10000Row = $null
foreach ($row in $targetRows) {
    $uplift = To-NullableDouble $row.target_uplift_ratio
    $flag = To-Boolean $row.target_10000x_configured
    if ($null -ne $uplift -and $uplift -ge 10000 -and $flag) {
        $target10000Row = $row
        break
    }
}
$targetLineStatus = if ($null -ne $target10000Row) { "verified_true" } else { "verified_false" }
$targetNotes = if ($null -ne $target10000Row) {
    "Found class target with target_uplift_ratio >= 10000 and target_10000x_configured=true."
} else {
    "Did not find class target row with target_uplift_ratio >= 10000 and target_10000x_configured=true."
}

$lineResults.Add((New-LineResult `
    -LineKey "7.phase_a.define_target_table_10000x_ratio_by_class" `
    -Section "7) P2 10,000x Program Foundations (Deep Plan) > Phase A: Metrics/Baseline (Mandatory)" `
    -ItemText "Define explicit target table including 10,000x ratio by class." `
    -VerifiedStatus $targetLineStatus `
    -Evidence @($resolvedTargetPath, $resolvedBaselinePath, $reportPath) `
    -Notes $targetNotes)) | Out-Null

$comparisonRowsPresent = $transportRows.Count -gt 0
$comparisonFieldsOk = $true
$nonNullMeasuredCount = 0
foreach ($row in $transportRows) {
    if (-not (Test-HasProperty -Object $row -Name "baseline_metrics")) {
        $comparisonFieldsOk = $false
        continue
    }
    if (-not (Test-HasProperty -Object $row -Name "uplift_ratio")) {
        $comparisonFieldsOk = $false
        continue
    }
    if (-not (Test-HasProperty -Object $row.uplift_ratio -Name "measured_uplift_ratio")) {
        $comparisonFieldsOk = $false
        continue
    }
    if ($null -ne (To-NullableDouble $row.uplift_ratio.measured_uplift_ratio)) {
        $nonNullMeasuredCount++
    }
}

$runnerCompareLineStatus = if ($comparisonRowsPresent -and $comparisonFieldsOk -and $nonNullMeasuredCount -gt 0) { "verified_true" } else { "verified_false" }
$runnerCompareNotes = @()
if (-not $comparisonRowsPresent) {
    $runnerCompareNotes += "No transport comparison rows found."
}
if (-not $comparisonFieldsOk) {
    $runnerCompareNotes += "One or more comparison rows are missing baseline_metrics or uplift_ratio fields."
}
if ($nonNullMeasuredCount -eq 0) {
    $runnerCompareNotes += "No non-null measured_uplift_ratio values found in transport results."
}
if ($runnerCompareNotes.Count -eq 0) {
    $runnerCompareNotes += ("Comparison rows validated via " + $comparisonSource + ".")
}

$runnerCompareEvidence = @($reportPath, $resolvedBaselinePath) + @($runRows | ForEach-Object { [string]$_.report_json })

$lineResults.Add((New-LineResult `
    -LineKey "7.phase_a.add_automated_benchmark_runner_compares_against_baseline" `
    -Section "7) P2 10,000x Program Foundations (Deep Plan) > Phase A: Metrics/Baseline (Mandatory)" `
    -ItemText "Add automated benchmark runner that compares against baseline." `
    -VerifiedStatus $runnerCompareLineStatus `
    -Evidence $runnerCompareEvidence `
    -Notes ($runnerCompareNotes -join " "))) | Out-Null

$upliftFieldPresent = $false
if ($transportRows.Count -gt 0) {
    $upliftFieldPresent = $true
    foreach ($row in $transportRows) {
        if (-not (Test-HasProperty -Object $row -Name "uplift_ratio") -or -not (Test-HasProperty -Object $row.uplift_ratio -Name "measured_uplift_ratio")) {
            $upliftFieldPresent = $false
            break
        }
    }
}
$upliftLineStatus = if ($upliftFieldPresent) { "verified_true" } else { "verified_false" }
$upliftLineNotes = if ($upliftFieldPresent) {
    ("measured_uplift_ratio field is present in transport comparison rows (source=" + $comparisonSource + ").")
} else {
    "measured_uplift_ratio field is missing from comparison rows."
}

$upliftFieldEvidence = @($reportPath) + @($runRows | ForEach-Object { [string]$_.report_json })

$lineResults.Add((New-LineResult `
    -LineKey "7.phase_a.acceptance.benchmark_report_measured_uplift_ratio_field" `
    -Section "7) P2 10,000x Program Foundations (Deep Plan) > Phase A Acceptance Gate" `
    -ItemText "Benchmark report includes measured uplift ratio field." `
    -VerifiedStatus $upliftLineStatus `
    -Evidence $upliftFieldEvidence `
    -Notes $upliftLineNotes)) | Out-Null

$runCount = $runRows.Count
$fallbackRunCount = @($runRows | Where-Object { To-Boolean $_.fallback_used }).Count
$failedRunCount = @($runRows | Where-Object {
    $s = ([string]$_.status).Trim().ToUpperInvariant()
    $s -eq "FAIL" -or $s -eq "ERROR"
}).Count

$measurementMode = "unknown_no_runs"
if ($runCount -gt 0) {
    if ($failedRunCount -gt 0) {
        $measurementMode = "failed_or_incomplete"
    } elseif ($fallbackRunCount -gt 0) {
        $measurementMode = "synthetic_fallback_or_mixed"
    } else {
        $measurementMode = "live_primary"
    }
}

$hasNumericUplift = $null -ne (To-NullableDouble $measuredUpliftRatio)
$upliftClaimEligible = $false
if ($RequireLiveEvidenceForUpliftClaim.IsPresent) {
    $upliftClaimEligible = ($measurementMode -eq "live_primary") -and $hasNumericUplift
} else {
    $upliftClaimEligible = $hasNumericUplift
}

if ($measurementMode -ne "live_primary") {
    $blockers.Add(("measurement_mode=" + $measurementMode + " (uplift claim blocked until live primary runs complete without fallback).")) | Out-Null
}
if (-not $hasNumericUplift) {
    $blockers.Add("measured_uplift_ratio_value_missing_or_non_numeric") | Out-Null
}

foreach ($line in $lineResults) {
    if ($line.verified_status -eq "verified_false") {
        $blockers.Add(("check_failed:" + $line.line_key)) | Out-Null
    }
    if ($line.verified_status -eq "needs_manual") {
        $blockers.Add(("check_needs_manual:" + $line.line_key)) | Out-Null
    }
}

$lineResultsArray = @($lineResults.ToArray())
$blockersArray = @($blockers.ToArray() | Select-Object -Unique)
$runRowsArray = @($runRows)

$result = [ordered]@{
    schema_version = "phase7.evidence.v2"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    wave_tag = $WaveTag
    section = "7) P2 10,000x Program Foundations (Deep Plan) > Phase A"
    measurement = [ordered]@{
        comparison_source = $comparisonSource
        benchmark_report_path = $reportPath
        baseline_snapshot_path = $resolvedBaselinePath
        target_table_path = $resolvedTargetPath
        mode = $measurementMode
        uplift_claim_eligible = $upliftClaimEligible
        measured_uplift_ratio = Round-Nullable -Value $measuredUpliftRatio
        runs = $runRowsArray
    }
    line_results = $lineResultsArray
    blockers = $blockersArray
}

$baseName = "phase7_baseline_uplift_evidence_{0}" -f $WaveTag
$jsonVersioned = Join-Path $OutputDir ("{0}_{1}.json" -f $baseName, $timestamp)
$jsonLatestWave = Join-Path $OutputDir ("{0}_latest.json" -f $baseName)
$jsonLatestGeneric = Join-Path $OutputDir "phase7_baseline_uplift_evidence_latest.json"
$mdVersioned = Join-Path $OutputDir ("{0}_{1}.md" -f $baseName, $timestamp)
$mdLatestWave = Join-Path $OutputDir ("{0}_latest.md" -f $baseName)
$mdLatestGeneric = Join-Path $OutputDir "phase7_baseline_uplift_evidence_latest.md"

$json = $result | ConvertTo-Json -Depth 16
Set-Content -LiteralPath $jsonVersioned -Value $json -Encoding UTF8
Set-Content -LiteralPath $jsonLatestWave -Value $json -Encoding UTF8
Set-Content -LiteralPath $jsonLatestGeneric -Value $json -Encoding UTF8

$mdLines = New-Object System.Collections.Generic.List[string]
$mdLines.Add("# Phase 7 Baseline/Uplift Evidence") | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add(("generated_at_utc: {0}" -f $result.generated_at_utc)) | Out-Null
$mdLines.Add(("wave_tag: {0}" -f $WaveTag)) | Out-Null
$mdLines.Add(("comparison_source: {0}" -f $comparisonSource)) | Out-Null
$mdLines.Add(("benchmark_report_path: {0}" -f $reportPath)) | Out-Null
$mdLines.Add(("baseline_snapshot_path: {0}" -f $resolvedBaselinePath)) | Out-Null
$mdLines.Add(("target_table_path: {0}" -f $resolvedTargetPath)) | Out-Null
$mdLines.Add(("measurement_mode: {0}" -f $measurementMode)) | Out-Null
$mdLines.Add(("uplift_claim_eligible: {0}" -f $upliftClaimEligible.ToString().ToLowerInvariant())) | Out-Null
$mdLines.Add(("measured_uplift_ratio: {0}" -f $(if ($null -eq $measuredUpliftRatio) { "null" } else { Round-Nullable -Value $measuredUpliftRatio }))) | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add("## Checklist Results") | Out-Null
foreach ($line in $lineResultsArray) {
    $mdLines.Add(("- [{0}] {1} ({2})" -f $(if ($line.proposed_checkbox -eq "x") { "x" } else { " " }), $line.item_text, $line.verified_status)) | Out-Null
    $mdLines.Add(("  - line_key: {0}" -f $line.line_key)) | Out-Null
    $mdLines.Add(("  - notes: {0}" -f $line.notes)) | Out-Null
}
$mdLines.Add("") | Out-Null
$mdLines.Add("## Blockers") | Out-Null
if ($blockersArray.Count -eq 0) {
    $mdLines.Add("- none") | Out-Null
} else {
    foreach ($blocker in $blockersArray) {
        $mdLines.Add(("- {0}" -f $blocker)) | Out-Null
    }
}

Set-Content -LiteralPath $mdVersioned -Value $mdLines -Encoding UTF8
Set-Content -LiteralPath $mdLatestWave -Value $mdLines -Encoding UTF8
Set-Content -LiteralPath $mdLatestGeneric -Value $mdLines -Encoding UTF8

Write-Host ("Phase 7 evidence JSON: {0}" -f $jsonVersioned)
Write-Host ("Phase 7 evidence JSON (wave latest): {0}" -f $jsonLatestWave)
Write-Host ("Phase 7 evidence JSON (generic latest): {0}" -f $jsonLatestGeneric)
Write-Host ("Phase 7 evidence MD: {0}" -f $mdVersioned)
Write-Host ("Phase 7 evidence MD (wave latest): {0}" -f $mdLatestWave)
Write-Host ("Phase 7 evidence MD (generic latest): {0}" -f $mdLatestGeneric)
