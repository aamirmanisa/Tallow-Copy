[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$OutputRoot = "E:\Nixe\artifacts\phase7_evidence",
    [string]$BaselineSnapshotPath = "E:\Nixe\artifacts\bench\baseline\baseline_snapshot_20260422-201316Z.json",
    [double]$GateThreshold = 10.0,
    [switch]$SkipBenchmarkRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
}

function Read-JsonFile {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "JSON file not found: $Path"
    }
    return (Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json)
}

function Write-JsonFile {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)]$Value
    )
    $Value | ConvertTo-Json -Depth 64 | Set-Content -LiteralPath $Path -Encoding UTF8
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
    return ($n / $d)
}

function Get-RecordsPerMinute {
    param(
        [Parameter(Mandatory = $false)]$ValidRecords,
        [Parameter(Mandatory = $false)]$ElapsedMs
    )
    $valid = To-NullableDouble $ValidRecords
    $elapsed = To-NullableDouble $ElapsedMs
    if ($null -eq $valid -or $null -eq $elapsed -or $elapsed -le 0) {
        return $null
    }
    return (($valid * 60000.0) / $elapsed)
}

function Get-TransportSnapshotRow {
    param(
        [Parameter(Mandatory = $true)]$BaselineSnapshot,
        [Parameter(Mandatory = $true)][string]$Transport
    )
    foreach ($row in @($BaselineSnapshot.transport_baseline)) {
        if ([string]$row.transport -eq $Transport) {
            return $row
        }
    }
    return $null
}

function Get-RunRootsWithT1T2 {
    param([Parameter(Mandatory = $true)][string]$RunsRoot)
    if (-not (Test-Path -LiteralPath $RunsRoot -PathType Container)) {
        return @()
    }

    $dirs = @(Get-ChildItem -LiteralPath $RunsRoot -Directory | Sort-Object Name -Descending)
    $matching = New-Object System.Collections.Generic.List[object]
    foreach ($dir in $dirs) {
        $t1Path = Join-Path (Join-Path $dir.FullName "T1-run-01") "benchmark_batch_http_t1_report.json"
        $t2Path = Join-Path (Join-Path $dir.FullName "T2-run-01") "benchmark_batch_http_t2_report.json"
        if ((Test-Path -LiteralPath $t1Path -PathType Leaf) -and (Test-Path -LiteralPath $t2Path -PathType Leaf)) {
            $matching.Add($dir) | Out-Null
        }
    }

    return @($matching.ToArray())
}

function Get-LatestRunRootWithT1T2 {
    param([Parameter(Mandatory = $true)][string]$RunsRoot)
    $matches = @(Get-RunRootsWithT1T2 -RunsRoot $RunsRoot)
    if ($matches.Count -eq 0) {
        return ""
    }
    return [string]$matches[0].FullName
}

function Write-CommandLog {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $false)]$Lines
    )

    $content = @()
    if ($null -ne $Lines) {
        $content = @($Lines | ForEach-Object {
            if ($null -eq $_) { "" } else { [string]$_ }
        })
    }
    if ($content.Count -eq 0) {
        $content = @("(no benchmark output captured)")
    }
    $content | Set-Content -LiteralPath $Path -Encoding UTF8
}

function Get-HardwareFingerprint {
    $cpuName = ""
    $cpuCores = $null
    $cpuLogical = $null
    $osCaption = ""
    $osVersion = ""

    try {
        $cpu = Get-CimInstance -ClassName Win32_Processor -ErrorAction Stop | Select-Object -First 1
        if ($null -ne $cpu) {
            $cpuName = [string]$cpu.Name
            $cpuCores = [int]$cpu.NumberOfCores
            $cpuLogical = [int]$cpu.NumberOfLogicalProcessors
        }
    }
    catch {
    }

    try {
        $os = Get-CimInstance -ClassName Win32_OperatingSystem -ErrorAction Stop
        if ($null -ne $os) {
            $osCaption = [string]$os.Caption
            $osVersion = [string]$os.Version
        }
    }
    catch {
    }

    return [ordered]@{
        computer_name = $env:COMPUTERNAME
        os = [ordered]@{
            caption = $osCaption
            version = $osVersion
        }
        cpu = [ordered]@{
            name = $cpuName
            cores = $cpuCores
            logical_processors = $cpuLogical
        }
    }
}

function Read-TransportRun {
    param(
        [Parameter(Mandatory = $true)][string]$Transport,
        [Parameter(Mandatory = $true)][string]$ReportPath
    )
    $report = Read-JsonFile -Path $ReportPath
    $elapsedMs = To-NullableDouble $report.metrics.elapsed_ms
    $validRecords = To-NullableDouble $report.metrics.expected_status_count
    $requestCount = To-NullableDouble $report.config.request_count
    $recordsPerMin = Get-RecordsPerMinute -ValidRecords $validRecords -ElapsedMs $elapsedMs

    return [ordered]@{
        transport = $Transport
        report_path = $ReportPath
        status = [string]$report.status
        fallback_used = [bool]$report.fallback_used
        request_count = $requestCount
        valid_records = $validRecords
        elapsed_ms = $elapsedMs
        records_per_min = $recordsPerMin
    }
}

Ensure-Directory -Path $OutputRoot

$benchmarkScriptPath = Join-Path $RepoRoot "scripts\benchmark_all_sites.ps1"
if (-not (Test-Path -LiteralPath $benchmarkScriptPath -PathType Leaf)) {
    throw "benchmark_all_sites.ps1 not found: $benchmarkScriptPath"
}

$currentBenchRoot = Join-Path $OutputRoot "line233_bench"
$currentRunsRoot = Join-Path $OutputRoot "line233_runs"
Ensure-Directory -Path $currentBenchRoot
Ensure-Directory -Path $currentRunsRoot

$timestampTag = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
$commandLogPath = Join-Path $OutputRoot ("line233_benchmark_command_{0}.log" -f $timestampTag)

$benchmarkRunStatus = "not_run"
$benchmarkRunError = ""
$preexistingRunRoots = @(Get-RunRootsWithT1T2 -RunsRoot $currentRunsRoot | ForEach-Object { [string]$_.FullName })
$freshRunRoot = ""
$runBenchmark = -not [bool]$SkipBenchmarkRun
if ($runBenchmark) {
    try {
        $benchmarkArgs = @(
            "-NoProfile",
            "-ExecutionPolicy", "Bypass",
            "-File", $benchmarkScriptPath,
            "-RepoRoot", $RepoRoot,
            "-BenchRoot", $currentBenchRoot,
            "-ReportRoot", $currentRunsRoot,
            "-BaselineSnapshotPath", $BaselineSnapshotPath,
            "-Runs", "1",
            "-UseFallbackOnly"
        )
        $benchmarkOutput = & powershell.exe @benchmarkArgs 2>&1
        $benchmarkExitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
        Write-CommandLog -Path $commandLogPath -Lines $benchmarkOutput
        if ($benchmarkExitCode -ne 0) {
            throw ("benchmark_all_sites exited with code {0}" -f $benchmarkExitCode)
        }
        $benchmarkRunStatus = "completed"
    }
    catch {
        $benchmarkRunStatus = "failed"
        $benchmarkRunError = $_.Exception.Message
        Write-CommandLog -Path $commandLogPath -Lines @(
            "benchmark invocation failed",
            ("error={0}" -f $benchmarkRunError)
        )
    }

    $postRunRoots = @(Get-RunRootsWithT1T2 -RunsRoot $currentRunsRoot | ForEach-Object { [string]$_.FullName })
    $freshCandidates = @($postRunRoots | Where-Object { $preexistingRunRoots -notcontains $_ })
    if ($freshCandidates.Count -gt 0) {
        $freshRunRoot = [string]$freshCandidates[0]
    }
    elseif ($benchmarkRunStatus -eq "completed") {
        $benchmarkRunStatus = "failed"
        $benchmarkRunError = "Benchmark run completed without producing a fresh T1/T2 run directory."
        Write-CommandLog -Path $commandLogPath -Lines @(
            "benchmark invocation produced no fresh run root",
            ("runs_root={0}" -f $currentRunsRoot)
        )
    }
}

$currentRunRoot = if (-not [string]::IsNullOrWhiteSpace($freshRunRoot)) {
    $freshRunRoot
}
else {
    Get-LatestRunRootWithT1T2 -RunsRoot $currentRunsRoot
}

if ($runBenchmark -and [string]::IsNullOrWhiteSpace($freshRunRoot)) {
    throw ("Benchmark invocation did not produce fresh T1/T2 run artifacts. status={0}; error={1}" -f $benchmarkRunStatus, $benchmarkRunError)
}

if ([string]::IsNullOrWhiteSpace($currentRunRoot)) {
    throw "No T1/T2 run artifacts found under: $currentRunsRoot"
}

$baselineSnapshot = Read-JsonFile -Path $BaselineSnapshotPath
$baselineRunRoot = ""
if ($null -ne $baselineSnapshot.source -and $null -ne $baselineSnapshot.source.report_root) {
    $baselineRunRoot = [string]$baselineSnapshot.source.report_root
}
if ([string]::IsNullOrWhiteSpace($baselineRunRoot) -or -not (Test-Path -LiteralPath $baselineRunRoot -PathType Container)) {
    throw "Baseline source report_root is missing or not found: $baselineRunRoot"
}

$transports = @("T1", "T2")
$transportRows = New-Object System.Collections.Generic.List[object]

foreach ($transport in $transports) {
    $tLower = $transport.ToLowerInvariant()
    $baselineReportPath = Join-Path (Join-Path $baselineRunRoot ("{0}-run-01" -f $transport)) ("benchmark_batch_http_{0}_report.json" -f $tLower)
    $currentReportPath = Join-Path (Join-Path $currentRunRoot ("{0}-run-01" -f $transport)) ("benchmark_batch_http_{0}_report.json" -f $tLower)

    $baselineRun = Read-TransportRun -Transport $transport -ReportPath $baselineReportPath
    $currentRun = Read-TransportRun -Transport $transport -ReportPath $currentReportPath
    $snapshotRow = Get-TransportSnapshotRow -BaselineSnapshot $baselineSnapshot -Transport $transport
    $snapshotRecordsPerMin = $null
    if ($null -ne $snapshotRow -and $null -ne $snapshotRow.metrics) {
        $snapshotRecordsPerMin = To-NullableDouble $snapshotRow.metrics.records_per_min
    }

    $upliftRatio = Ratio-OrNull -Numerator $currentRun.records_per_min -Denominator $baselineRun.records_per_min
    $transportRows.Add([ordered]@{
        transport = $transport
        baseline = $baselineRun
        current = $currentRun
        baseline_snapshot_records_per_min = $snapshotRecordsPerMin
        uplift_ratio_records_per_min = $upliftRatio
        meets_threshold = if ($null -ne $upliftRatio) { $upliftRatio -ge $GateThreshold } else { $false }
    }) | Out-Null
}

$transportRowsArray = @($transportRows.ToArray())
$upliftValues = @($transportRowsArray | ForEach-Object { To-NullableDouble $_.uplift_ratio_records_per_min } | Where-Object { $null -ne $_ })
$suiteAvg = if ($upliftValues.Count -gt 0) { ($upliftValues | Measure-Object -Average).Average } else { $null }
$suiteMin = if ($upliftValues.Count -gt 0) { ($upliftValues | Measure-Object -Minimum).Minimum } else { $null }

$allTransportsMet = ($transportRowsArray.Count -eq $transports.Count) -and (@($transportRowsArray | Where-Object { -not $_.meets_threshold }).Count -eq 0)
$suiteAvgMet = ($null -ne $suiteAvg) -and ($suiteAvg -ge $GateThreshold)
$pass = $allTransportsMet -and $suiteAvgMet
$verdict = if ($pass) { "PASS" } else { "FAIL" }

$hardware = Get-HardwareFingerprint
$currentRunId = Split-Path -Leaf $currentRunRoot

$rawTimingRows = @($transportRowsArray | ForEach-Object {
    [PSCustomObject]@{
        transport = $_.transport
        baseline_elapsed_ms = Round-Nullable -Value $_.baseline.elapsed_ms -Digits 3
        baseline_valid_records = $_.baseline.valid_records
        baseline_records_per_min = Round-Nullable -Value $_.baseline.records_per_min
        current_elapsed_ms = Round-Nullable -Value $_.current.elapsed_ms -Digits 3
        current_valid_records = $_.current.valid_records
        current_records_per_min = Round-Nullable -Value $_.current.records_per_min
        uplift_ratio_records_per_min = Round-Nullable -Value $_.uplift_ratio_records_per_min
        meets_threshold = $_.meets_threshold
    }
})

$evidenceJsonPath = Join-Path $OutputRoot ("line233_t1t2_uplift_evidence_{0}.json" -f $timestampTag)
$evidenceMdPath = Join-Path $OutputRoot ("line233_t1t2_uplift_evidence_{0}.md" -f $timestampTag)
$rawTimingsCsvPath = Join-Path $OutputRoot ("line233_t1t2_raw_timings_{0}.csv" -f $timestampTag)
$latestJsonPath = Join-Path $OutputRoot "line233_t1t2_uplift_evidence_latest.json"
$latestMdPath = Join-Path $OutputRoot "line233_t1t2_uplift_evidence_latest.md"
$latestRawCsvPath = Join-Path $OutputRoot "line233_t1t2_raw_timings_latest.csv"

$rawTimingRows | Export-Csv -LiteralPath $rawTimingsCsvPath -NoTypeInformation -Encoding UTF8
Copy-Item -LiteralPath $rawTimingsCsvPath -Destination $latestRawCsvPath -Force

$evidenceObj = [ordered]@{
    schema_version = "line233.t1t2.uplift.evidence.v1"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    gate = [ordered]@{
        checklist_line = 233
        requirement = ">=10x uplift on same hardware for T1/T2 benchmark suite"
        threshold_ratio = $GateThreshold
        criterion = "PASS only if each transport uplift_ratio_records_per_min >= threshold and suite average >= threshold"
    }
    benchmark_invocation = [ordered]@{
        script_path = $benchmarkScriptPath
        status = $benchmarkRunStatus
        error = $benchmarkRunError
        command_log_path = $commandLogPath
        mode = "UseFallbackOnly=true, Runs=1, EnableS0S1PilotScaling=default"
    }
    baseline = [ordered]@{
        snapshot_path = $BaselineSnapshotPath
        snapshot_version = [string]$baselineSnapshot.snapshot_version
        source_report_root = $baselineRunRoot
        source_command = if ($null -ne $baselineSnapshot.source) { [string]$baselineSnapshot.source.command } else { "" }
    }
    current = [ordered]@{
        run_root = $currentRunRoot
        run_id = $currentRunId
    }
    hardware = [ordered]@{
        current = $hardware
        same_hardware_inference = "Baseline and current artifacts are local workspace runs on this machine (same host path root and local binary path lineage)."
    }
    transport_results = $transportRowsArray
    summary = [ordered]@{
        suite_uplift_avg = Round-Nullable -Value $suiteAvg
        suite_uplift_min = Round-Nullable -Value $suiteMin
        all_transports_meet_threshold = $allTransportsMet
        suite_average_meets_threshold = $suiteAvgMet
        pass = $pass
        verdict = $verdict
    }
    artifacts = [ordered]@{
        evidence_json = $evidenceJsonPath
        evidence_markdown = $evidenceMdPath
        raw_timings_csv = $rawTimingsCsvPath
    }
}

Write-JsonFile -Path $evidenceJsonPath -Value $evidenceObj
Copy-Item -LiteralPath $evidenceJsonPath -Destination $latestJsonPath -Force

$md = New-Object System.Collections.Generic.List[string]
$md.Add("# Line 233 T1/T2 Uplift Evidence") | Out-Null
$md.Add("") | Out-Null
$md.Add(("- Generated at (UTC): {0}" -f $evidenceObj.generated_at_utc)) | Out-Null
$md.Add("- Checklist line: 233") | Out-Null
$md.Add("- Requirement: >=10x uplift on same hardware for T1/T2 benchmark suite") | Out-Null
$md.Add(("- Baseline snapshot: {0}" -f $BaselineSnapshotPath)) | Out-Null
$md.Add(("- Current run root: {0}" -f $currentRunRoot)) | Out-Null
$md.Add("") | Out-Null
$md.Add("## Raw timings and computed uplift") | Out-Null
$md.Add("") | Out-Null
$md.Add("| transport | baseline_elapsed_ms | baseline_valid_records | baseline_records_per_min | current_elapsed_ms | current_valid_records | current_records_per_min | uplift_ratio_records_per_min | >=10x |") | Out-Null
$md.Add("|---|---:|---:|---:|---:|---:|---:|---:|---|") | Out-Null
foreach ($row in $rawTimingRows) {
    $md.Add((
        "| {0} | {1} | {2} | {3} | {4} | {5} | {6} | {7} | {8} |" -f `
            $row.transport, `
            $row.baseline_elapsed_ms, `
            $row.baseline_valid_records, `
            $row.baseline_records_per_min, `
            $row.current_elapsed_ms, `
            $row.current_valid_records, `
            $row.current_records_per_min, `
            $row.uplift_ratio_records_per_min, `
            $(if ($row.meets_threshold) { "yes" } else { "no" })
    )) | Out-Null
}
$md.Add("") | Out-Null
$md.Add("## Summary") | Out-Null
$md.Add("") | Out-Null
$md.Add(("- Suite average uplift ratio: {0}" -f $evidenceObj.summary.suite_uplift_avg)) | Out-Null
$md.Add(("- Suite minimum uplift ratio: {0}" -f $evidenceObj.summary.suite_uplift_min)) | Out-Null
$md.Add(("- Threshold: {0}x" -f $GateThreshold)) | Out-Null
$md.Add(("- Pass: {0}" -f $evidenceObj.summary.pass.ToString().ToLowerInvariant())) | Out-Null
$md.Add(("- Verdict: {0}" -f $evidenceObj.summary.verdict)) | Out-Null
$md.Add("") | Out-Null
$md.Add("## Evidence files") | Out-Null
$md.Add("") | Out-Null
$md.Add(("- JSON: {0}" -f $evidenceJsonPath)) | Out-Null
$md.Add(("- Raw timings CSV: {0}" -f $rawTimingsCsvPath)) | Out-Null
$md.Add(("- Benchmark command log: {0}" -f $commandLogPath)) | Out-Null

$md | Set-Content -LiteralPath $evidenceMdPath -Encoding UTF8
Copy-Item -LiteralPath $evidenceMdPath -Destination $latestMdPath -Force

Write-Host ("Line 233 verdict: {0}" -f $verdict)
Write-Host ("Evidence JSON: {0}" -f $evidenceJsonPath)
Write-Host ("Evidence MD:   {0}" -f $evidenceMdPath)
Write-Host ("Raw CSV:       {0}" -f $rawTimingsCsvPath)
