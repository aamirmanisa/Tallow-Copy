[CmdletBinding()]
param(
    [string]$BenchRunsRoot = "E:\Nixe\artifacts\bench\runs",
    [string]$OutputDir = "E:\Nixe\artifacts\phase7_evidence",
    [string]$SwarmReportPath = "E:\Nixe\tallow-search\artifacts\swarm7\A2_line246.md",
    [double]$NearLinearThreshold = 0.80
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
}

function To-NullableDouble {
    param($Value)
    if ($null -eq $Value) {
        return $null
    }
    try {
        return [double]$Value
    }
    catch {
        return $null
    }
}

function Round-Nullable {
    param($Value, [int]$Digits = 6)
    if ($null -eq $Value) {
        return $null
    }
    return [math]::Round([double]$Value, $Digits)
}

function Ratio-OrNull {
    param($Numerator, $Denominator)
    $n = To-NullableDouble $Numerator
    $d = To-NullableDouble $Denominator
    if ($null -eq $n -or $null -eq $d -or $d -le 0) {
        return $null
    }
    return $n / $d
}

function Format-Nullable {
    param($Value)
    if ($null -eq $Value) {
        return "n/a"
    }
    if ($Value -is [double] -or $Value -is [single] -or $Value -is [decimal]) {
        return ([double]$Value).ToString("0.######")
    }
    return [string]$Value
}

function Resolve-RunSortTimeUtc {
    param(
        [string]$RunRootPath,
        [DateTime]$FallbackUtc
    )
    if ([string]::IsNullOrWhiteSpace($RunRootPath)) {
        return $FallbackUtc
    }
    $leaf = Split-Path -Leaf $RunRootPath
    try {
        return [DateTime]::ParseExact(
            $leaf,
            "yyyyMMdd-HHmmssZ",
            [System.Globalization.CultureInfo]::InvariantCulture,
            [System.Globalization.DateTimeStyles]::AssumeUniversal -bor [System.Globalization.DateTimeStyles]::AdjustToUniversal
        )
    }
    catch {
        return $FallbackUtc
    }
}

function New-RowObject {
    param(
        [string]$Cohort,
        [int]$WorkerCount,
        [string]$RunLabel,
        [string]$Status,
        [string]$ReportJson,
        $RequestCount,
        $ElapsedMs,
        $RecordsPerMin,
        $SuccessRate,
        $Completeness,
        [string]$Error
    )

    return [PSCustomObject]@{
        cohort = $Cohort
        worker_count = $WorkerCount
        run_label = $RunLabel
        status = $Status
        report_json = $ReportJson
        request_count = To-NullableDouble $RequestCount
        elapsed_ms = Round-Nullable -Value (To-NullableDouble $ElapsedMs)
        records_per_min = Round-Nullable -Value (To-NullableDouble $RecordsPerMin)
        success_rate = Round-Nullable -Value (To-NullableDouble $SuccessRate)
        completeness = Round-Nullable -Value (To-NullableDouble $Completeness)
        speedup = $null
        linearity_ratio = $null
        near_linear_pass = $false
        error = $Error
    }
}

function Get-ConsolidatedCandidates {
    param([Parameter(Mandatory = $true)][string]$Root)
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        return @()
    }
    return @(
        Get-ChildItem -Path $Root -Recurse -File -Filter "pilot_scaling_s0s1_report.json" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTimeUtc -Descending
    )
}

function Get-RawPilotCandidates {
    param([Parameter(Mandatory = $true)][string]$Root)
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        return @()
    }

    $runDirs = @(
        Get-ChildItem -Path $Root -Directory -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTimeUtc -Descending
    )
    $candidates = New-Object System.Collections.Generic.List[object]
    foreach ($runDir in $runDirs) {
        $pilotRoot = Join-Path $runDir.FullName "pilot_scaling"
        if (-not (Test-Path -LiteralPath $pilotRoot -PathType Container)) {
            continue
        }
        $reportFiles = @(
            Get-ChildItem -Path $pilotRoot -Recurse -File -Filter "benchmark_batch_http_s*_w*_report.json" -ErrorAction SilentlyContinue
        )
        if ($reportFiles.Count -eq 0) {
            continue
        }
        $candidates.Add([PSCustomObject]@{
            run_root = $runDir.FullName
            pilot_root = $pilotRoot
            report_files = $reportFiles
            sort_time_utc = $runDir.LastWriteTimeUtc
        }) | Out-Null
    }
    return @($candidates.ToArray() | Sort-Object sort_time_utc -Descending)
}

function Parse-ConsolidatedCandidate {
    param([Parameter(Mandatory = $true)][IO.FileInfo]$File)

    $doc = Get-Content -LiteralPath $File.FullName -Raw | ConvertFrom-Json
    $rows = New-Object System.Collections.Generic.List[object]

    foreach ($r in @($doc.rows)) {
        $rows.Add((New-RowObject `
            -Cohort ([string]$r.cohort).ToUpperInvariant() `
            -WorkerCount ([int]$r.worker_count) `
            -RunLabel ([string]$r.run_label) `
            -Status ([string]$r.status).ToUpperInvariant() `
            -ReportJson ([string]$r.report_json) `
            -RequestCount $r.request_count `
            -ElapsedMs $r.elapsed_ms `
            -RecordsPerMin $r.records_per_min `
            -SuccessRate $r.success_rate `
            -Completeness $r.completeness `
            -Error ([string]$r.error)
        )) | Out-Null
    }

    $runRoot = Split-Path -Parent (Split-Path -Parent $File.FullName)
    $evidence = New-Object System.Collections.Generic.List[string]
    $evidence.Add($File.FullName) | Out-Null
    foreach ($row in @($rows.ToArray())) {
        if (-not [string]::IsNullOrWhiteSpace([string]$row.report_json)) {
            $evidence.Add([string]$row.report_json) | Out-Null
        }
    }

    $sortTime = Resolve-RunSortTimeUtc -RunRootPath $runRoot -FallbackUtc $File.LastWriteTimeUtc

    return [PSCustomObject]@{
        candidate_type = "consolidated_report"
        source_path = $File.FullName
        source_run_root = $runRoot
        sort_time_utc = $sortTime
        rows = @($rows.ToArray())
        evidence_paths = @($evidence.ToArray() | Select-Object -Unique)
        source_generated_at_utc = [string]$doc.generated_at_utc
    }
}

function Parse-RawCandidate {
    param([Parameter(Mandatory = $true)]$RawCandidate)

    $rows = New-Object System.Collections.Generic.List[object]
    $evidence = New-Object System.Collections.Generic.List[string]

    foreach ($file in @($RawCandidate.report_files | Sort-Object FullName)) {
        $match = [regex]::Match($file.Name, "^benchmark_batch_http_(s[01])_w([0-9]+)_report\.json$")
        if (-not $match.Success) {
            continue
        }
        $cohort = $match.Groups[1].Value.ToUpperInvariant()
        $workerCount = [int]$match.Groups[2].Value
        $runLabel = Split-Path -Leaf (Split-Path -Parent $file.FullName)

        $status = "FAIL"
        $requestCount = $null
        $elapsedMs = $null
        $recordsPerMin = $null
        $successRate = $null
        $completeness = $null
        $rowError = ""

        try {
            $doc = Get-Content -LiteralPath $file.FullName -Raw | ConvertFrom-Json
            $status = ([string]$doc.status).ToUpperInvariant()
            $requestCount = To-NullableDouble $doc.config.request_count
            $expectedStatusCount = To-NullableDouble $doc.metrics.expected_status_count
            $jsonOkCount = To-NullableDouble $doc.metrics.json_ok_count
            $elapsedMs = To-NullableDouble $doc.metrics.elapsed_ms

            if ($null -ne $elapsedMs -and $elapsedMs -gt 0 -and $null -ne $expectedStatusCount) {
                $recordsPerMin = ($expectedStatusCount * 60000.0) / $elapsedMs
            }
            $successRate = Ratio-OrNull -Numerator $expectedStatusCount -Denominator $requestCount
            $completeness = Ratio-OrNull -Numerator $jsonOkCount -Denominator $requestCount
            if ($status -ne "PASS") {
                $rowError = "report_status=$status"
            }
        }
        catch {
            $rowError = "report_parse_error=$($_.Exception.Message)"
        }

        $rows.Add((New-RowObject `
            -Cohort $cohort `
            -WorkerCount $workerCount `
            -RunLabel $runLabel `
            -Status $status `
            -ReportJson $file.FullName `
            -RequestCount $requestCount `
            -ElapsedMs $elapsedMs `
            -RecordsPerMin $recordsPerMin `
            -SuccessRate $successRate `
            -Completeness $completeness `
            -Error $rowError
        )) | Out-Null
        $evidence.Add($file.FullName) | Out-Null
    }

    $sortTime = Resolve-RunSortTimeUtc -RunRootPath $RawCandidate.run_root -FallbackUtc $RawCandidate.sort_time_utc

    return [PSCustomObject]@{
        candidate_type = "raw_pilot_scaling_root"
        source_path = $RawCandidate.pilot_root
        source_run_root = $RawCandidate.run_root
        sort_time_utc = $sortTime
        rows = @($rows.ToArray())
        evidence_paths = @($evidence.ToArray() | Select-Object -Unique)
        source_generated_at_utc = ""
    }
}

function Test-RequiredCoverage {
    param([Parameter(Mandatory = $true)][object[]]$Rows)
    foreach ($cohort in @("S0", "S1")) {
        $cohortRows = @($Rows | Where-Object { [string]$_.cohort -eq $cohort })
        if ($cohortRows.Count -eq 0) {
            return $false
        }
        $hasW1 = @($cohortRows | Where-Object { [int]$_.worker_count -eq 1 }).Count -gt 0
        $hasN = @($cohortRows | Where-Object { [int]$_.worker_count -gt 1 }).Count -gt 0
        if (-not $hasW1 -or -not $hasN) {
            return $false
        }
    }
    return $true
}

function Add-LinearityMetrics {
    param(
        [Parameter(Mandatory = $true)][object[]]$Rows,
        [double]$Threshold
    )

    $outRows = New-Object System.Collections.Generic.List[object]
    foreach ($row in $Rows) {
        $outRows.Add([PSCustomObject]@{
            cohort = [string]$row.cohort
            worker_count = [int]$row.worker_count
            run_label = [string]$row.run_label
            status = ([string]$row.status).ToUpperInvariant()
            report_json = [string]$row.report_json
            request_count = To-NullableDouble $row.request_count
            elapsed_ms = Round-Nullable -Value (To-NullableDouble $row.elapsed_ms)
            records_per_min = Round-Nullable -Value (To-NullableDouble $row.records_per_min)
            success_rate = Round-Nullable -Value (To-NullableDouble $row.success_rate)
            completeness = Round-Nullable -Value (To-NullableDouble $row.completeness)
            speedup = $null
            linearity_ratio = $null
            near_linear_pass = $false
            error = [string]$row.error
        }) | Out-Null
    }

    foreach ($cohort in @("S0", "S1")) {
        $cohortRows = @($outRows | Where-Object { $_.cohort -eq $cohort } | Sort-Object worker_count)
        if ($cohortRows.Count -eq 0) {
            continue
        }

        $baseline = @($cohortRows | Where-Object { $_.worker_count -eq 1 } | Select-Object -First 1)
        if ($baseline.Count -eq 0) {
            $baseline = @($cohortRows | Select-Object -First 1)
        }

        $baselineRpm = To-NullableDouble $baseline[0].records_per_min
        $baselineWorkers = To-NullableDouble $baseline[0].worker_count
        if ($null -eq $baselineWorkers -or $baselineWorkers -le 0) {
            $baselineWorkers = 1.0
        }

        foreach ($row in $cohortRows) {
            $rowRpm = To-NullableDouble $row.records_per_min
            $expectedLinear = Ratio-OrNull -Numerator $row.worker_count -Denominator $baselineWorkers
            $speedup = Ratio-OrNull -Numerator $rowRpm -Denominator $baselineRpm
            $linearity = Ratio-OrNull -Numerator $speedup -Denominator $expectedLinear

            $nearLinear = $false
            if ($row.status -eq "PASS" -and $row.worker_count -gt 1 -and $null -ne $linearity) {
                $nearLinear = ($linearity -ge $Threshold)
            }

            $row.speedup = Round-Nullable -Value $speedup
            $row.linearity_ratio = Round-Nullable -Value $linearity
            $row.near_linear_pass = $nearLinear
        }
    }

    $evaluatedRows = @($outRows | Where-Object { $_.status -eq "PASS" -and $_.worker_count -gt 1 -and $null -ne (To-NullableDouble $_.linearity_ratio) })
    $passRows = @($evaluatedRows | Where-Object { $_.near_linear_pass }).Count
    $overallPass = ($evaluatedRows.Count -gt 0 -and $passRows -eq $evaluatedRows.Count)

    return [PSCustomObject]@{
        rows = @($outRows.ToArray() | Sort-Object cohort, worker_count)
        total_rows = $outRows.Count
        evaluated_rows = $evaluatedRows.Count
        near_linear_pass_rows = $passRows
        near_linear_scaling_pass = $overallPass
    }
}

function Build-TableLines {
    param([Parameter(Mandatory = $true)][object[]]$Rows)
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("| cohort | workers | status | records_per_min | speedup_vs_w1 | linearity_ratio | near_linear_pass | success_rate | completeness | error |") | Out-Null
    $lines.Add("|---|---:|---|---:|---:|---:|---|---:|---:|---|") | Out-Null
    foreach ($row in @($Rows | Sort-Object cohort, worker_count)) {
        $safeError = ([string]$row.error).Replace("|", "\|")
        $lines.Add((
            "| {0} | {1} | {2} | {3} | {4} | {5} | {6} | {7} | {8} | {9} |" -f `
                $row.cohort, `
                $row.worker_count, `
                $row.status, `
                (Format-Nullable $row.records_per_min), `
                (Format-Nullable $row.speedup), `
                (Format-Nullable $row.linearity_ratio), `
                $row.near_linear_pass, `
                (Format-Nullable $row.success_rate), `
                (Format-Nullable $row.completeness), `
                $safeError
        )) | Out-Null
    }
    return @($lines.ToArray())
}

if (-not (Test-Path -LiteralPath $BenchRunsRoot -PathType Container)) {
    throw "Bench runs root not found: $BenchRunsRoot"
}

$allCandidates = New-Object System.Collections.Generic.List[object]
foreach ($file in Get-ConsolidatedCandidates -Root $BenchRunsRoot) {
    $allCandidates.Add((Parse-ConsolidatedCandidate -File $file)) | Out-Null
}
foreach ($raw in Get-RawPilotCandidates -Root $BenchRunsRoot) {
    $allCandidates.Add((Parse-RawCandidate -RawCandidate $raw)) | Out-Null
}

$sortedCandidates = @($allCandidates.ToArray() | Sort-Object sort_time_utc -Descending)
if ($sortedCandidates.Count -eq 0) {
    throw "No pilot scaling candidates found under $BenchRunsRoot"
}

$candidateAssessments = @($sortedCandidates | ForEach-Object {
    $coverage = Test-RequiredCoverage -Rows @($_.rows)
    $lin = Add-LinearityMetrics -Rows @($_.rows) -Threshold $NearLinearThreshold
    [PSCustomObject]@{
        candidate = $_
        coverage_ok = $coverage
        linearity = $lin
        admissible_rows = ($lin.evaluated_rows -gt 0)
    }
})

$selectedAssessment = @(
    $candidateAssessments |
        Where-Object { $_.coverage_ok -and $_.admissible_rows } |
        Select-Object -First 1
)
$selectionReason = "latest_with_required_coverage_and_admissible_rows"
if ($selectedAssessment.Count -eq 0) {
    $selectedAssessment = @(
        $candidateAssessments |
            Where-Object { $_.coverage_ok } |
            Select-Object -First 1
    )
    $selectionReason = "latest_with_required_coverage"
}
if ($selectedAssessment.Count -eq 0) {
    $selectedAssessment = @($candidateAssessments | Select-Object -First 1)
    $selectionReason = "latest_candidate_fallback"
}

$selectedCandidate = $selectedAssessment[0].candidate
$coverageOk = [bool]$selectedAssessment[0].coverage_ok
$linearity = $selectedAssessment[0].linearity

$blockers = New-Object System.Collections.Generic.List[string]
if (-not $coverageOk) {
    $blockers.Add("missing_required_worker_coverage_for_s0_s1") | Out-Null
}
if ($linearity.evaluated_rows -eq 0) {
    $blockers.Add("no_admissible_pass_rows_for_linearity") | Out-Null
}
if (-not $linearity.near_linear_scaling_pass) {
    $blockers.Add("near_linear_scaling_gate_failed") | Out-Null
}
$distinctStatuses = @($linearity.rows | ForEach-Object { [string]$_.status } | Sort-Object -Unique)
if ($distinctStatuses.Count -gt 1 -or ($distinctStatuses.Count -eq 1 -and $distinctStatuses[0] -ne "PASS")) {
    $blockers.Add(("pilot_statuses=" + ($distinctStatuses -join ","))) | Out-Null
}

$gateDecision = if ($linearity.near_linear_scaling_pass) { "PASS" } else { "FAIL" }
$generatedAtUtc = [DateTime]::UtcNow.ToString("o")

$result = [ordered]@{
    schema_version = "phase7.line246.scaling_gate.v1"
    generated_at_utc = $generatedAtUtc
    checklist_line = 246
    checklist_text = "Near-linear scaling from 1->N workers on S0/S1 pilot."
    near_linear_threshold = $NearLinearThreshold
    source = [ordered]@{
        candidate_type = $selectedCandidate.candidate_type
        source_path = $selectedCandidate.source_path
        source_run_root = $selectedCandidate.source_run_root
        source_generated_at_utc = $selectedCandidate.source_generated_at_utc
        selection_reason = $selectionReason
        candidate_count = $candidateAssessments.Count
        required_worker_coverage = $coverageOk
        bench_runs_root = $BenchRunsRoot
    }
    summary = [ordered]@{
        total_rows = $linearity.total_rows
        evaluated_rows = $linearity.evaluated_rows
        near_linear_pass_rows = $linearity.near_linear_pass_rows
        near_linear_scaling_pass = $linearity.near_linear_scaling_pass
        gate_decision = $gateDecision
    }
    rows = @($linearity.rows)
    blockers = @($blockers.ToArray() | Select-Object -Unique)
    evidence_paths = @($selectedCandidate.evidence_paths | Select-Object -Unique)
}

Ensure-Directory -Path $OutputDir
$swarmDir = Split-Path -Parent $SwarmReportPath
Ensure-Directory -Path $swarmDir

$stamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
$jsonVersioned = Join-Path $OutputDir ("line246_scaling_gate_evidence_{0}.json" -f $stamp)
$jsonLatest = Join-Path $OutputDir "line246_scaling_gate_evidence_latest.json"
$mdVersioned = Join-Path $OutputDir ("line246_scaling_gate_evidence_{0}.md" -f $stamp)
$mdLatest = Join-Path $OutputDir "line246_scaling_gate_evidence_latest.md"

$json = $result | ConvertTo-Json -Depth 16
Set-Content -LiteralPath $jsonVersioned -Value $json -Encoding UTF8
Set-Content -LiteralPath $jsonLatest -Value $json -Encoding UTF8

$tableLines = Build-TableLines -Rows @($linearity.rows)

$md = New-Object System.Collections.Generic.List[string]
$md.Add("# Line 246 Scaling Gate Evidence") | Out-Null
$md.Add("") | Out-Null
$md.Add(("generated_at_utc: {0}" -f $generatedAtUtc)) | Out-Null
$md.Add(("checklist_line: 246")) | Out-Null
$md.Add(("checklist_text: Near-linear scaling from 1->N workers on S0/S1 pilot.")) | Out-Null
$md.Add(("near_linear_threshold: {0}" -f $NearLinearThreshold)) | Out-Null
$md.Add(("source_candidate_type: {0}" -f $selectedCandidate.candidate_type)) | Out-Null
$md.Add(("source_path: {0}" -f $selectedCandidate.source_path)) | Out-Null
$md.Add(("source_run_root: {0}" -f $selectedCandidate.source_run_root)) | Out-Null
$md.Add(("selection_reason: {0}" -f $selectionReason)) | Out-Null
$md.Add(("required_worker_coverage: {0}" -f $coverageOk.ToString().ToLowerInvariant())) | Out-Null
$md.Add(("near_linear_scaling_pass: {0}" -f $linearity.near_linear_scaling_pass.ToString().ToLowerInvariant())) | Out-Null
$md.Add(("evaluated_rows: {0}" -f $linearity.evaluated_rows)) | Out-Null
$md.Add(("near_linear_pass_rows: {0}" -f $linearity.near_linear_pass_rows)) | Out-Null
$md.Add(("gate_decision: {0}" -f $gateDecision)) | Out-Null
$md.Add("") | Out-Null
$md.Add("## Scaling Table") | Out-Null
foreach ($line in $tableLines) {
    $md.Add([string]$line) | Out-Null
}
$md.Add("") | Out-Null
$md.Add("## Evidence Paths") | Out-Null
foreach ($path in @($selectedCandidate.evidence_paths | Sort-Object)) {
    $md.Add(("- {0}" -f $path)) | Out-Null
}
$md.Add("") | Out-Null
$md.Add("## Blockers") | Out-Null
if ($result.blockers.Count -eq 0) {
    $md.Add("- none") | Out-Null
}
else {
    foreach ($blocker in $result.blockers) {
        $md.Add(("- {0}" -f $blocker)) | Out-Null
    }
}
Set-Content -LiteralPath $mdVersioned -Value $md -Encoding UTF8
Set-Content -LiteralPath $mdLatest -Value $md -Encoding UTF8

$swarmLines = New-Object System.Collections.Generic.List[string]
$swarmLines.Add("# A2 Line 246 Scaling Gate (S0/S1 1->N)") | Out-Null
$swarmLines.Add("") | Out-Null
$swarmLines.Add("- Checklist line: 246") | Out-Null
$swarmLines.Add("- Generated at (UTC): $generatedAtUtc") | Out-Null
$swarmLines.Add("- Source candidate: $($selectedCandidate.candidate_type)") | Out-Null
$swarmLines.Add("- Source path: $($selectedCandidate.source_path)") | Out-Null
$swarmLines.Add("- Selection reason: $selectionReason") | Out-Null
$swarmLines.Add("- Near-linear threshold: $NearLinearThreshold") | Out-Null
$swarmLines.Add("- near_linear_scaling_pass: $($linearity.near_linear_scaling_pass)") | Out-Null
$swarmLines.Add("- evaluated_rows: $($linearity.evaluated_rows)") | Out-Null
$swarmLines.Add("- near_linear_pass_rows: $($linearity.near_linear_pass_rows)") | Out-Null
$swarmLines.Add("- Gate decision: **$gateDecision**") | Out-Null
$swarmLines.Add("") | Out-Null
$swarmLines.Add("## Scaling table") | Out-Null
foreach ($line in $tableLines) {
    $swarmLines.Add([string]$line) | Out-Null
}
$swarmLines.Add("") | Out-Null
$swarmLines.Add("## Evidence paths") | Out-Null
$swarmLines.Add("- $jsonLatest") | Out-Null
$swarmLines.Add("- $mdLatest") | Out-Null
foreach ($path in @($selectedCandidate.evidence_paths | Sort-Object)) {
    $swarmLines.Add("- $path") | Out-Null
}
$swarmLines.Add("") | Out-Null
$swarmLines.Add("## Gate outcome") | Out-Null
$swarmLines.Add("- Required: near-linear scaling from 1->N workers on S0/S1 pilot.") | Out-Null
$swarmLines.Add("- Actual: near_linear_scaling_pass=$($linearity.near_linear_scaling_pass) with evaluated_rows=$($linearity.evaluated_rows).") | Out-Null
$swarmLines.Add("- Result: **$gateDecision**.") | Out-Null
Set-Content -LiteralPath $SwarmReportPath -Value $swarmLines -Encoding UTF8

Write-Output "line246 scaling validation complete"
Write-Output ("json={0}" -f $jsonVersioned)
Write-Output ("json_latest={0}" -f $jsonLatest)
Write-Output ("md={0}" -f $mdVersioned)
Write-Output ("md_latest={0}" -f $mdLatest)
Write-Output ("swarm_report={0}" -f $SwarmReportPath)

