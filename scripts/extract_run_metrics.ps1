[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [Alias("InputPath")]
    [string]$LaunchPath,
    [string]$OutputJsonPath = "",
    [string]$OutputMarkdownPath = "",
    [ValidateRange(0, 10)]
    [int]$RoundDigits = 6
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Info {
    param([string]$Message)
    Write-Host "[INFO] $Message"
}

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$BaseDir,
        [switch]$MustExist
    )

    $candidate = if ([System.IO.Path]::IsPathRooted($Path)) {
        $Path
    }
    else {
        Join-Path -Path $BaseDir -ChildPath $Path
    }

    if ($MustExist) {
        if (-not (Test-Path -LiteralPath $candidate)) {
            throw "Path not found: $candidate"
        }
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    return [System.IO.Path]::GetFullPath($candidate)
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
}

function To-IntOrNull {
    param($Value)
    if ($null -eq $Value) {
        return $null
    }
    try {
        return [int]$Value
    }
    catch {
        return $null
    }
}

function To-DoubleOrNull {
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

function To-BoolLike {
    param($Value)
    if ($null -eq $Value) {
        return $false
    }

    $text = "$Value".Trim().ToLowerInvariant()
    return @("1", "true", "yes", "y") -contains $text
}

function Round-Nullable {
    param(
        [Parameter(Mandatory = $false)]$Value,
        [int]$Digits = 6
    )
    if ($null -eq $Value) {
        return $null
    }

    if ($Value -is [System.Collections.IEnumerable] -and -not ($Value -is [string])) {
        $asArray = @($Value)
        if ($asArray.Count -eq 0) {
            return $null
        }
        $Value = $asArray[0]
    }

    try {
        return [math]::Round([double]$Value, $Digits)
    }
    catch {
        return $null
    }
}

function Ratio-OrNull {
    param(
        [Parameter(Mandatory = $false)]$Numerator,
        [Parameter(Mandatory = $false)]$Denominator
    )

    $n = To-DoubleOrNull $Numerator
    $d = To-DoubleOrNull $Denominator
    if ($null -eq $n -or $null -eq $d -or $d -le 0) {
        return $null
    }
    return $n / $d
}

function Get-Percentile {
    param(
        [Parameter(Mandatory = $true)][double[]]$Samples,
        [Parameter(Mandatory = $true)][double]$Percentile
    )

    if ($Samples.Count -eq 0) {
        return $null
    }

    $sorted = @($Samples | Sort-Object)
    $rank = [int][math]::Ceiling(($Percentile / 100.0) * $sorted.Count)
    $idx = [Math]::Min([Math]::Max($rank - 1, 0), $sorted.Count - 1)
    return $sorted[$idx]
}

function Parse-DateTimeUtcOrNull {
    param($Value)

    if ($null -eq $Value) {
        return $null
    }

    try {
        return ([DateTimeOffset]::Parse("$Value")).UtcDateTime
    }
    catch {
        return $null
    }
}

function Get-FirstFilePath {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [Parameter(Mandatory = $true)][string]$Filter
    )

    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        return $null
    }

    $items = Get-ChildItem -LiteralPath $Directory -Filter $Filter -File -ErrorAction SilentlyContinue |
        Sort-Object Name, FullName
    if (@($items).Count -eq 0) {
        return $null
    }
    return $items[0].FullName
}

function Read-KeyValueSummary {
    param([Parameter(Mandatory = $true)][string]$Path)

    $out = [ordered]@{}
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $out
    }

    $lines = Get-Content -LiteralPath $Path -ErrorAction Stop
    foreach ($line in $lines) {
        if ($line -match '^\s*([^=]+)=(.*)\s*$') {
            $k = $Matches[1].Trim()
            $v = $Matches[2].Trim()
            $out[$k] = $v
        }
    }
    return $out
}

function Get-LatencyValuesFromCsv {
    param([string]$CsvPath)

    $values = New-Object System.Collections.Generic.List[double]
    $columnsHit = New-Object System.Collections.Generic.HashSet[string]
    if ([string]::IsNullOrWhiteSpace($CsvPath) -or -not (Test-Path -LiteralPath $CsvPath -PathType Leaf)) {
        return [pscustomobject]@{
            values = @()
            columns = @()
        }
    }

    $latencyColumns = @(
        "latency_ms",
        "elapsed_ms",
        "duration_ms",
        "response_ms",
        "time_ms",
        "request_latency_ms"
    )

    $rows = Import-Csv -LiteralPath $CsvPath
    foreach ($row in $rows) {
        foreach ($col in $latencyColumns) {
            if ($row.PSObject.Properties.Name -contains $col) {
                $columnsHit.Add($col) | Out-Null
                $num = To-DoubleOrNull $row.$col
                if ($null -ne $num -and $num -ge 0) {
                    $values.Add([double]$num)
                }
            }
        }
    }

    return [pscustomobject]@{
        values = @($values)
        columns = @($columnsHit | Sort-Object)
    }
}

function Get-LatencyValuesFromFullJson {
    param([string]$JsonPath)

    $values = New-Object System.Collections.Generic.List[double]
    $fieldsHit = New-Object System.Collections.Generic.HashSet[string]
    if ([string]::IsNullOrWhiteSpace($JsonPath) -or -not (Test-Path -LiteralPath $JsonPath -PathType Leaf)) {
        return [pscustomobject]@{
            values = @()
            fields = @()
        }
    }

    try {
        $doc = Get-Content -LiteralPath $JsonPath -Raw | ConvertFrom-Json
    }
    catch {
        return [pscustomobject]@{
            values = @()
            fields = @()
        }
    }

    $latencyFields = @(
        "latency_ms",
        "elapsed_ms",
        "duration_ms",
        "response_ms",
        "time_ms",
        "request_latency_ms"
    )

    foreach ($name in @("rows", "responses")) {
        if ($doc.PSObject.Properties.Name -contains $name) {
            foreach ($entry in @($doc.$name)) {
                foreach ($field in $latencyFields) {
                    if ($entry.PSObject.Properties.Name -contains $field) {
                        $fieldsHit.Add("$name.$field") | Out-Null
                        $num = To-DoubleOrNull $entry.$field
                        if ($null -ne $num -and $num -ge 0) {
                            $values.Add([double]$num)
                        }
                    }
                }
            }
        }
    }

    foreach ($field in @("latencies_ms", "latency_samples_ms")) {
        if ($doc.PSObject.Properties.Name -contains $field) {
            foreach ($item in @($doc.$field)) {
                $fieldsHit.Add($field) | Out-Null
                $num = To-DoubleOrNull $item
                if ($null -ne $num -and $num -ge 0) {
                    $values.Add([double]$num)
                }
            }
        }
    }

    return [pscustomobject]@{
        values = @($values)
        fields = @($fieldsHit | Sort-Object)
    }
}

function Get-CsvStats {
    param([string]$CsvPath)

    if ([string]::IsNullOrWhiteSpace($CsvPath) -or -not (Test-Path -LiteralPath $CsvPath -PathType Leaf)) {
        return [pscustomobject]@{
            row_count = 0
            retry_attempts = 0
            error_kinds = [ordered]@{}
        }
    }

    $rows = Import-Csv -LiteralPath $CsvPath
    $retryAttempts = 0
    $errorKinds = @{}

    foreach ($row in $rows) {
        $isRetry = $false
        if ($row.PSObject.Properties.Name -contains "wave") {
            $wave = "$($row.wave)".Trim().ToUpperInvariant()
            if (-not [string]::IsNullOrWhiteSpace($wave) -and $wave -ne "L1") {
                $isRetry = $true
            }
        }
        if ($isRetry) {
            $retryAttempts++
        }

        if ($row.PSObject.Properties.Name -contains "error_kind") {
            $k = "$($row.error_kind)".Trim()
            if ([string]::IsNullOrWhiteSpace($k)) {
                $k = "unknown"
            }
            if (-not $errorKinds.ContainsKey($k)) {
                $errorKinds[$k] = 0
            }
            $errorKinds[$k] = [int]$errorKinds[$k] + 1
        }
    }

    $orderedErrors = [ordered]@{}
    foreach ($k in @($errorKinds.Keys | Sort-Object)) {
        $orderedErrors[$k] = [int]$errorKinds[$k]
    }

    return [pscustomobject]@{
        row_count = @($rows).Count
        retry_attempts = $retryAttempts
        error_kinds = $orderedErrors
    }
}

function Get-RunNumber {
    param([string]$RunName)

    if ("$RunName" -match '^run_(\d+)$') {
        return [int]$Matches[1]
    }
    return [int]::MaxValue
}

$scriptDir = if ([string]::IsNullOrWhiteSpace($PSScriptRoot)) { (Get-Location).Path } else { $PSScriptRoot }
$repoRoot = Resolve-AbsolutePath -Path ".." -BaseDir $scriptDir -MustExist
$resolvedLaunchPath = Resolve-AbsolutePath -Path $LaunchPath -BaseDir $repoRoot -MustExist

$launchReportPath = $null
$launchRoot = $null

if ((Test-Path -LiteralPath $resolvedLaunchPath -PathType Leaf) -and ([System.IO.Path]::GetFileName($resolvedLaunchPath).ToLowerInvariant() -eq "launch_report.json")) {
    $launchReportPath = $resolvedLaunchPath
    $launchRoot = Split-Path -Parent $launchReportPath
}
elseif (Test-Path -LiteralPath $resolvedLaunchPath -PathType Container) {
    $candidateReport = Join-Path -Path $resolvedLaunchPath -ChildPath "launch_report.json"
    if (-not (Test-Path -LiteralPath $candidateReport -PathType Leaf)) {
        throw "launch_report.json not found in directory: $resolvedLaunchPath"
    }
    $launchReportPath = $candidateReport
    $launchRoot = $resolvedLaunchPath
}
else {
    throw "LaunchPath must be a launch directory or launch_report.json file: $resolvedLaunchPath"
}

$launchDoc = Get-Content -LiteralPath $launchReportPath -Raw | ConvertFrom-Json

$launchRuns = @()
$launchMetadata = [ordered]@{}

if ($launchDoc -is [System.Array]) {
    $launchRuns = @($launchDoc)
    $launchMetadata["schema"] = "legacy_array"
}
else {
    if ($launchDoc.PSObject.Properties.Name -contains "runs") {
        $launchRuns = @($launchDoc.runs)
    }
    $launchMetadata["schema"] = "object"

    foreach ($field in @(
            "launched_at_utc",
            "started_at",
            "finished_at",
            "duration_ms",
            "workers",
            "connections",
            "preset",
            "binary_path",
            "binary_sha256",
            "binary_version",
            "script_path",
            "script_sha256",
            "git_commit",
            "config_hash",
            "config_sha256",
            "launcher_working_directory",
            "timed_out",
            "launch_root")) {
        if ($launchDoc.PSObject.Properties.Name -contains $field) {
            $launchMetadata[$field] = $launchDoc.$field
        }
    }
}

if ($launchRuns.Count -eq 0) {
    throw "No runs[] entries found in launch report: $launchReportPath"
}

if ($launchDoc -isnot [System.Array]) {
    if ($launchDoc.PSObject.Properties.Name -contains "launch_root" -and -not [string]::IsNullOrWhiteSpace("$($launchDoc.launch_root)")) {
        $launchRoot = Resolve-AbsolutePath -Path "$($launchDoc.launch_root)" -BaseDir $launchRoot -MustExist
    }
}

$resolvedOutputJsonPath = if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    Join-Path -Path $launchRoot -ChildPath "run_metrics.json"
}
else {
    Resolve-AbsolutePath -Path $OutputJsonPath -BaseDir $repoRoot
}

$resolvedOutputMarkdownPath = if ([string]::IsNullOrWhiteSpace($OutputMarkdownPath)) {
    Join-Path -Path $launchRoot -ChildPath "run_metrics.md"
}
else {
    Resolve-AbsolutePath -Path $OutputMarkdownPath -BaseDir $repoRoot
}

Ensure-Directory -Path (Split-Path -Parent $resolvedOutputJsonPath)
Ensure-Directory -Path (Split-Path -Parent $resolvedOutputMarkdownPath)

$launchStartUtc = $null
if ($launchMetadata.Contains("started_at")) {
    $launchStartUtc = Parse-DateTimeUtcOrNull $launchMetadata["started_at"]
}
if ($null -eq $launchStartUtc -and $launchMetadata.Contains("launched_at_utc")) {
    $launchStartUtc = Parse-DateTimeUtcOrNull $launchMetadata["launched_at_utc"]
}

$runMetrics = New-Object System.Collections.Generic.List[object]
$allLatencySamples = New-Object System.Collections.Generic.List[double]
$wallStartCandidates = New-Object System.Collections.Generic.List[DateTime]
$wallEndCandidates = New-Object System.Collections.Generic.List[DateTime]

$sortedRuns = @($launchRuns | Sort-Object @{ Expression = { Get-RunNumber -RunName "$($_.run)" }; Ascending = $true }, @{ Expression = { "$($_.run)" }; Ascending = $true })

foreach ($runEntry in $sortedRuns) {
    $runName = "$($runEntry.run)"
    $runDir = "$($runEntry.run_dir)"
    if ([string]::IsNullOrWhiteSpace($runDir)) {
        continue
    }
    $runDirAbs = Resolve-AbsolutePath -Path $runDir -BaseDir $launchRoot -MustExist

    $summaryPath = Get-FirstFilePath -Directory $runDirAbs -Filter "*summary*.txt"
    $csvPath = Get-FirstFilePath -Directory $runDirAbs -Filter "*.csv"
    $fullPath = Get-FirstFilePath -Directory $runDirAbs -Filter "*full*.json"
    $stdoutPath = Join-Path -Path $runDirAbs -ChildPath "stdout.log"
    $stderrPath = Join-Path -Path $runDirAbs -ChildPath "stderr.log"

    $summaryKv = if ($null -ne $summaryPath) { Read-KeyValueSummary -Path $summaryPath } else { [ordered]@{} }
    $csvStats = Get-CsvStats -CsvPath $csvPath

    $targetsTotal = To-IntOrNull $(if ($summaryKv.Contains("targets_total")) { $summaryKv["targets_total"] } else { $null })
    $targetsSuccessJson = To-IntOrNull $(if ($summaryKv.Contains("targets_success_json")) { $summaryKv["targets_success_json"] } else { $null })
    $targetsUnresolved = To-IntOrNull $(if ($summaryKv.Contains("targets_unresolved")) { $summaryKv["targets_unresolved"] } else { $null })

    $l1Total = To-IntOrNull $(if ($summaryKv.Contains("l1_total")) { $summaryKv["l1_total"] } else { $null })
    $l2Total = To-IntOrNull $(if ($summaryKv.Contains("l2_total")) { $summaryKv["l2_total"] } else { $null })
    $l3Total = To-IntOrNull $(if ($summaryKv.Contains("l3_total")) { $summaryKv["l3_total"] } else { $null })

    $attemptsTotal = $null
    if ($null -ne $l1Total -or $null -ne $l2Total -or $null -ne $l3Total) {
        $attemptsTotal = $(if ($null -ne $l1Total) { $l1Total } else { 0 }) +
            $(if ($null -ne $l2Total) { $l2Total } else { 0 }) +
            $(if ($null -ne $l3Total) { $l3Total } else { 0 })
    }
    elseif ($csvStats.row_count -gt 0) {
        $attemptsTotal = [int]$csvStats.row_count
    }

    $retryAttempts = $null
    if ($null -ne $attemptsTotal -and $null -ne $l1Total) {
        $retryAttempts = [Math]::Max(0, [int]$attemptsTotal - [int]$l1Total)
    }
    elseif ($csvStats.retry_attempts -ge 0) {
        $retryAttempts = [int]$csvStats.retry_attempts
    }

    $successRate = Ratio-OrNull -Numerator $targetsSuccessJson -Denominator $targetsTotal
    $retryRate = Ratio-OrNull -Numerator $retryAttempts -Denominator $attemptsTotal
    $retryPerTargetRate = Ratio-OrNull -Numerator $retryAttempts -Denominator $targetsTotal

    $runStartUtc = $null
    $runEndUtc = $null

    if ($runEntry.PSObject.Properties.Name -contains "started_at") {
        $runStartUtc = Parse-DateTimeUtcOrNull $runEntry.started_at
    }
    if ($runEntry.PSObject.Properties.Name -contains "finished_at") {
        $runEndUtc = Parse-DateTimeUtcOrNull $runEntry.finished_at
    }

    $durationSource = "artifact_mtime_proxy"
    if ($null -eq $runStartUtc) {
        $runStartUtc = $launchStartUtc
        if ($null -ne $runStartUtc) {
            $durationSource = "launch_start_plus_artifact_mtime_proxy"
        }
    }

    if ($null -eq $runEndUtc) {
        $maxUtc = $null
        foreach ($path in @($summaryPath, $csvPath, $fullPath, $stdoutPath, $stderrPath)) {
            if (-not [string]::IsNullOrWhiteSpace($path) -and (Test-Path -LiteralPath $path -PathType Leaf)) {
                $ts = (Get-Item -LiteralPath $path).LastWriteTimeUtc
                if ($null -eq $maxUtc -or $ts -gt $maxUtc) {
                    $maxUtc = $ts
                }
            }
        }
        $runEndUtc = $maxUtc
    }

    if (($runEntry.PSObject.Properties.Name -contains "started_at") -and ($runEntry.PSObject.Properties.Name -contains "finished_at")) {
        $durationSource = "run_started_at_finished_at"
    }

    $durationMsProxy = $null
    if ($null -ne $runStartUtc -and $null -ne $runEndUtc) {
        $rawMs = ($runEndUtc - $runStartUtc).TotalMilliseconds
        if ($rawMs -ge 0) {
            $durationMsProxy = [double]$rawMs
        }
    }

    $durationSecProxy = if ($null -ne $durationMsProxy -and $durationMsProxy -gt 0) { $durationMsProxy / 1000.0 } else { $null }

    $throughputTargetsPerSec = if ($null -ne $durationSecProxy -and $durationSecProxy -gt 0) { Ratio-OrNull -Numerator $targetsTotal -Denominator $durationSecProxy } else { $null }
    $throughputAttemptsPerSec = if ($null -ne $durationSecProxy -and $durationSecProxy -gt 0) { Ratio-OrNull -Numerator $attemptsTotal -Denominator $durationSecProxy } else { $null }
    $throughputSuccessJsonPerSec = if ($null -ne $durationSecProxy -and $durationSecProxy -gt 0) { Ratio-OrNull -Numerator $targetsSuccessJson -Denominator $durationSecProxy } else { $null }

    $csvLatency = Get-LatencyValuesFromCsv -CsvPath $csvPath
    $fullLatency = Get-LatencyValuesFromFullJson -JsonPath $fullPath

    $runLatencySamples = @()
    $runLatencySamples += @($csvLatency.values)
    $runLatencySamples += @($fullLatency.values)

    $latencySource = @()
    if (@($csvLatency.columns).Count -gt 0) {
        $latencySource += "csv:" + (@($csvLatency.columns) -join ",")
    }
    if (@($fullLatency.fields).Count -gt 0) {
        $latencySource += "full_json:" + (@($fullLatency.fields) -join ",")
    }

    $latencyP95 = $null
    $latencyStatus = "unavailable"
    $latencyReason = "No latency fields found in CSV/full JSON artifacts."
    if (@($runLatencySamples).Count -gt 0) {
        $latencyP95 = Get-Percentile -Samples ([double[]]@($runLatencySamples)) -Percentile 95.0
        $latencyStatus = "available"
        $latencyReason = $null
    }
    elseif ($summaryKv.Contains("p95_latency_ms")) {
        $fallbackP95 = To-DoubleOrNull $summaryKv["p95_latency_ms"]
        if ($null -ne $fallbackP95) {
            $latencyP95 = $fallbackP95
            $latencyStatus = "available_summary_fallback"
            $latencyReason = "Using p95_latency_ms from summary; raw latency samples absent."
            $latencySource += "summary:p95_latency_ms"
        }
    }

    foreach ($sample in @($runLatencySamples)) {
        $allLatencySamples.Add([double]$sample)
    }

    if ($null -ne $runStartUtc) { $wallStartCandidates.Add($runStartUtc) }
    if ($null -ne $runEndUtc) { $wallEndCandidates.Add($runEndUtc) }

    $runMetrics.Add([ordered]@{
            run = $runName
            run_dir = $runDirAbs
            validation_status = if ($summaryKv.Contains("validation_status")) { $summaryKv["validation_status"] } else { $null }
            counts = [ordered]@{
                targets_total = $targetsTotal
                targets_success_json = $targetsSuccessJson
                targets_unresolved = $targetsUnresolved
                attempts_total = $attemptsTotal
                retry_attempts = $retryAttempts
                csv_rows = [int]$csvStats.row_count
            }
            rates = [ordered]@{
                success_rate = Round-Nullable -Value $successRate -Digits $RoundDigits
                retry_rate = Round-Nullable -Value $retryRate -Digits $RoundDigits
                retry_per_target_rate = Round-Nullable -Value $retryPerTargetRate -Digits $RoundDigits
            }
            throughput_proxy = [ordered]@{
                targets_per_sec = Round-Nullable -Value $throughputTargetsPerSec -Digits $RoundDigits
                attempts_per_sec = Round-Nullable -Value $throughputAttemptsPerSec -Digits $RoundDigits
                success_json_per_sec = Round-Nullable -Value $throughputSuccessJsonPerSec -Digits $RoundDigits
            }
            latency = [ordered]@{
                p95_ms = Round-Nullable -Value $latencyP95 -Digits 3
                sample_count = @($runLatencySamples).Count
                status = $latencyStatus
                reason = $latencyReason
                source = if (@($latencySource).Count -gt 0) { @($latencySource | Sort-Object) } else { @() }
            }
            duration_proxy = [ordered]@{
                start_utc = if ($null -ne $runStartUtc) { $runStartUtc.ToString("o") } else { $null }
                end_utc = if ($null -ne $runEndUtc) { $runEndUtc.ToString("o") } else { $null }
                duration_ms = Round-Nullable -Value $durationMsProxy -Digits 3
                source = $durationSource
            }
            error_kinds = $csvStats.error_kinds
            artifacts = [ordered]@{
                summary_txt = $summaryPath
                csv = $csvPath
                full_json = $fullPath
                stdout_log = if (Test-Path -LiteralPath $stdoutPath -PathType Leaf) { $stdoutPath } else { $null }
                stderr_log = if (Test-Path -LiteralPath $stderrPath -PathType Leaf) { $stderrPath } else { $null }
            }
        }) | Out-Null
}

$totalTargets = 0
$totalSuccess = 0
$totalUnresolved = 0
$totalAttempts = 0
$totalRetries = 0
$hasTargets = $false
$hasSuccess = $false
$hasUnresolved = $false
$hasAttempts = $false
$hasRetries = $false
$sumRunDurationMs = 0.0
$runDurationCount = 0

foreach ($r in $runMetrics) {
    if ($null -ne $r.counts.targets_total) {
        $totalTargets += [int]$r.counts.targets_total
        $hasTargets = $true
    }
    if ($null -ne $r.counts.targets_success_json) {
        $totalSuccess += [int]$r.counts.targets_success_json
        $hasSuccess = $true
    }
    if ($null -ne $r.counts.targets_unresolved) {
        $totalUnresolved += [int]$r.counts.targets_unresolved
        $hasUnresolved = $true
    }
    if ($null -ne $r.counts.attempts_total) {
        $totalAttempts += [int]$r.counts.attempts_total
        $hasAttempts = $true
    }
    if ($null -ne $r.counts.retry_attempts) {
        $totalRetries += [int]$r.counts.retry_attempts
        $hasRetries = $true
    }
    if ($null -ne $r.duration_proxy.duration_ms) {
        $sumRunDurationMs += [double]$r.duration_proxy.duration_ms
        $runDurationCount++
    }
}

$aggSuccessRate = if ($hasSuccess -and $hasTargets) { Ratio-OrNull -Numerator $totalSuccess -Denominator $totalTargets } else { $null }
$aggRetryRate = if ($hasRetries -and $hasAttempts) { Ratio-OrNull -Numerator $totalRetries -Denominator $totalAttempts } else { $null }
$aggRetryPerTarget = if ($hasRetries -and $hasTargets) { Ratio-OrNull -Numerator $totalRetries -Denominator $totalTargets } else { $null }

$throughputByWorkerTimeTargets = $null
$throughputByWorkerTimeAttempts = $null
$throughputByWorkerTimeSuccess = $null
if ($sumRunDurationMs -gt 0) {
    $workerSec = $sumRunDurationMs / 1000.0
    $throughputByWorkerTimeTargets = Ratio-OrNull -Numerator $totalTargets -Denominator $workerSec
    $throughputByWorkerTimeAttempts = Ratio-OrNull -Numerator $totalAttempts -Denominator $workerSec
    $throughputByWorkerTimeSuccess = Ratio-OrNull -Numerator $totalSuccess -Denominator $workerSec
}

$wallClockStart = $null
$wallClockEnd = $null
$wallClockDurationMs = $null
if ($wallStartCandidates.Count -gt 0 -and $wallEndCandidates.Count -gt 0) {
    $wallClockStart = @($wallStartCandidates | Sort-Object)[0]
    $wallClockEnd = @($wallEndCandidates | Sort-Object)[-1]
    $dur = ($wallClockEnd - $wallClockStart).TotalMilliseconds
    if ($dur -ge 0) {
        $wallClockDurationMs = $dur
    }
}

$throughputWallclockTargets = $null
$throughputWallclockAttempts = $null
$throughputWallclockSuccess = $null
if ($null -ne $wallClockDurationMs -and $wallClockDurationMs -gt 0) {
    $wallSec = $wallClockDurationMs / 1000.0
    $throughputWallclockTargets = Ratio-OrNull -Numerator $totalTargets -Denominator $wallSec
    $throughputWallclockAttempts = Ratio-OrNull -Numerator $totalAttempts -Denominator $wallSec
    $throughputWallclockSuccess = Ratio-OrNull -Numerator $totalSuccess -Denominator $wallSec
}

$aggLatencyP95 = $null
$aggLatencyStatus = "unavailable"
$aggLatencyReason = "No latency fields found in run artifacts."
if ($allLatencySamples.Count -gt 0) {
    $aggLatencyP95 = Get-Percentile -Samples ([double[]]@($allLatencySamples)) -Percentile 95.0
    $aggLatencyStatus = "available"
    $aggLatencyReason = $null
}

$aggTargetsTotal = $null
if ($hasTargets) { $aggTargetsTotal = $totalTargets }

$aggTargetsSuccessJson = $null
if ($hasSuccess) { $aggTargetsSuccessJson = $totalSuccess }

$aggTargetsUnresolved = $null
if ($hasUnresolved) { $aggTargetsUnresolved = $totalUnresolved }

$aggAttemptsTotal = $null
if ($hasAttempts) { $aggAttemptsTotal = $totalAttempts }

$aggRetryAttempts = $null
if ($hasRetries) { $aggRetryAttempts = $totalRetries }

$wallclockStartUtcValue = $null
if ($null -ne $wallClockStart) {
    $wallclockStartUtcValue = $wallClockStart.ToString("o")
}

$wallclockEndUtcValue = $null
if ($null -ne $wallClockEnd) {
    $wallclockEndUtcValue = $wallClockEnd.ToString("o")
}

$aggSuccessRateRounded = Round-Nullable -Value $aggSuccessRate -Digits $RoundDigits
$aggRetryRateRounded = Round-Nullable -Value $aggRetryRate -Digits $RoundDigits
$aggRetryPerTargetRounded = Round-Nullable -Value $aggRetryPerTarget -Digits $RoundDigits

$throughputByWorkerTimeTargetsRounded = Round-Nullable -Value $throughputByWorkerTimeTargets -Digits $RoundDigits
$throughputByWorkerTimeAttemptsRounded = Round-Nullable -Value $throughputByWorkerTimeAttempts -Digits $RoundDigits
$throughputByWorkerTimeSuccessRounded = Round-Nullable -Value $throughputByWorkerTimeSuccess -Digits $RoundDigits
$workerTimeDurationMsRounded = Round-Nullable -Value $sumRunDurationMs -Digits 3

$throughputWallclockTargetsRounded = Round-Nullable -Value $throughputWallclockTargets -Digits $RoundDigits
$throughputWallclockAttemptsRounded = Round-Nullable -Value $throughputWallclockAttempts -Digits $RoundDigits
$throughputWallclockSuccessRounded = Round-Nullable -Value $throughputWallclockSuccess -Digits $RoundDigits
$wallclockDurationMsRounded = Round-Nullable -Value $wallClockDurationMs -Digits 3

$aggLatencyP95Rounded = $null
$aggLatencyP95Candidate = To-DoubleOrNull $aggLatencyP95
if ($null -eq $aggLatencyP95Candidate -and $aggLatencyP95 -is [System.Collections.IEnumerable] -and -not ($aggLatencyP95 -is [string])) {
    $firstLatency = @($aggLatencyP95) | Select-Object -First 1
    $aggLatencyP95Candidate = To-DoubleOrNull $firstLatency
}
if ($null -ne $aggLatencyP95Candidate) {
    try {
        $aggLatencyP95Rounded = [math]::Round([double]$aggLatencyP95Candidate, 3)
    }
    catch {
        $aggLatencyP95Rounded = $null
    }
}

$result = [ordered]@{}
$result["schema_version"] = "run-metrics.v1"

$launchObj = [ordered]@{}
$launchObj["launch_root"] = $launchRoot
$launchObj["launch_report"] = $launchReportPath
$launchObj["metadata"] = $launchMetadata
$result["launch"] = $launchObj

$countsObj = [ordered]@{}
$countsObj["targets_total"] = $aggTargetsTotal
$countsObj["targets_success_json"] = $aggTargetsSuccessJson
$countsObj["targets_unresolved"] = $aggTargetsUnresolved
$countsObj["attempts_total"] = $aggAttemptsTotal
$countsObj["retry_attempts"] = $aggRetryAttempts

$ratesObj = [ordered]@{}
$ratesObj["success_rate"] = $aggSuccessRateRounded
$ratesObj["retry_rate"] = $aggRetryRateRounded
$ratesObj["retry_per_target_rate"] = $aggRetryPerTargetRounded

$workerThroughputObj = [ordered]@{}
$workerThroughputObj["targets_per_sec"] = $throughputByWorkerTimeTargetsRounded
$workerThroughputObj["attempts_per_sec"] = $throughputByWorkerTimeAttemptsRounded
$workerThroughputObj["success_json_per_sec"] = $throughputByWorkerTimeSuccessRounded
$workerThroughputObj["worker_time_duration_ms"] = $workerTimeDurationMsRounded

$wallclockThroughputObj = [ordered]@{}
$wallclockThroughputObj["targets_per_sec"] = $throughputWallclockTargetsRounded
$wallclockThroughputObj["attempts_per_sec"] = $throughputWallclockAttemptsRounded
$wallclockThroughputObj["success_json_per_sec"] = $throughputWallclockSuccessRounded
$wallclockThroughputObj["wallclock_start_utc"] = $wallclockStartUtcValue
$wallclockThroughputObj["wallclock_end_utc"] = $wallclockEndUtcValue
$wallclockThroughputObj["wallclock_duration_ms"] = $wallclockDurationMsRounded

$throughputObj = [ordered]@{}
$throughputObj["by_worker_time"] = $workerThroughputObj
$throughputObj["by_wallclock"] = $wallclockThroughputObj

$latencyObj = [ordered]@{}
$latencyObj["p95_ms"] = $aggLatencyP95Rounded
$latencyObj["sample_count"] = $allLatencySamples.Count
$latencyObj["status"] = $aggLatencyStatus
$latencyObj["reason"] = $aggLatencyReason

$aggregateObj = [ordered]@{}
$aggregateObj["runs_analyzed"] = $runMetrics.Count
$aggregateObj["counts"] = $countsObj
$aggregateObj["rates"] = $ratesObj
$aggregateObj["throughput_proxy"] = $throughputObj
$aggregateObj["latency"] = $latencyObj
$result["aggregate"] = $aggregateObj

$runMetricsArray = @()
foreach ($entry in $runMetrics) {
    $runMetricsArray += $entry
}
$result["runs"] = $runMetricsArray

$json = $result | ConvertTo-Json -Depth 12
$json | Set-Content -LiteralPath $resolvedOutputJsonPath -Encoding UTF8

$md = New-Object System.Collections.Generic.List[string]
$aggP95Display = if ($null -eq $result.aggregate.latency.p95_ms) { "unavailable" } else { "$($result.aggregate.latency.p95_ms)" }
$md.Add("# Run Metrics Summary") | Out-Null
$md.Add("") | Out-Null
$md.Add(('- Launch root: `{0}`' -f $result.launch.launch_root)) | Out-Null
$md.Add(('- Launch report: `{0}`' -f $result.launch.launch_report)) | Out-Null
$md.Add(('- Runs analyzed: `{0}`' -f $result.aggregate.runs_analyzed)) | Out-Null
$md.Add(('- Success rate: `{0}`' -f $result.aggregate.rates.success_rate)) | Out-Null
$md.Add(('- Retry rate: `{0}`' -f $result.aggregate.rates.retry_rate)) | Out-Null
$md.Add(('- Aggregate p95 latency (ms): `{0}`' -f $aggP95Display)) | Out-Null
$md.Add(('- Latency status: `{0}`' -f $result.aggregate.latency.status)) | Out-Null
if ($null -ne $result.aggregate.latency.reason) {
    $md.Add(('- Latency note: `{0}`' -f $result.aggregate.latency.reason)) | Out-Null
}
$md.Add("") | Out-Null
$md.Add("## Throughput Proxies") | Out-Null
$md.Add("") | Out-Null
$md.Add(('- By worker-time targets/sec: `{0}`' -f $result.aggregate.throughput_proxy.by_worker_time.targets_per_sec)) | Out-Null
$md.Add(('- By worker-time attempts/sec: `{0}`' -f $result.aggregate.throughput_proxy.by_worker_time.attempts_per_sec)) | Out-Null
$md.Add(('- By wallclock targets/sec: `{0}`' -f $result.aggregate.throughput_proxy.by_wallclock.targets_per_sec)) | Out-Null
$md.Add(('- By wallclock attempts/sec: `{0}`' -f $result.aggregate.throughput_proxy.by_wallclock.attempts_per_sec)) | Out-Null
$md.Add("") | Out-Null
$md.Add("## Per-Run Metrics") | Out-Null
$md.Add("") | Out-Null
$md.Add("| run | targets_total | success_rate | retry_rate | duration_ms_proxy | targets_per_sec_proxy | p95_latency_ms | latency_status |") | Out-Null
$md.Add("|---|---:|---:|---:|---:|---:|---:|---|") | Out-Null

foreach ($r in $runMetrics) {
    $runP95Display = if ($null -eq $r.latency.p95_ms) { "unavailable" } else { "$($r.latency.p95_ms)" }
    $md.Add(
        "| $($r.run) | $($r.counts.targets_total) | $($r.rates.success_rate) | $($r.rates.retry_rate) | $($r.duration_proxy.duration_ms) | $($r.throughput_proxy.targets_per_sec) | $runP95Display | $($r.latency.status) |"
    ) | Out-Null
}

$md.Add("") | Out-Null
$md.Add("## Output Files") | Out-Null
$md.Add("") | Out-Null
$md.Add(('- JSON: `{0}`' -f $resolvedOutputJsonPath)) | Out-Null
$md.Add(('- Markdown: `{0}`' -f $resolvedOutputMarkdownPath)) | Out-Null

$md -join "`n" | Set-Content -LiteralPath $resolvedOutputMarkdownPath -Encoding UTF8

Write-Info "Wrote JSON metrics: $resolvedOutputJsonPath"
Write-Info "Wrote Markdown summary: $resolvedOutputMarkdownPath"
