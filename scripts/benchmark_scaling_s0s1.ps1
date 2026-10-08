[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$TallowCommand = "",
    [int[]]$WorkerCounts = @(1, 2),
    [int]$Waves = 80,
    [double]$NearLinearThreshold = 0.80,
    [string]$OutputRoot = "",
    [switch]$UseLocalMockServer = $true,
    [int]$MockServerPort = 18765,
    [int]$MockServerDelayMs = 20,
    [int]$MockServerStartupTimeoutSec = 10,
    [string[]]$S0PilotUrls = @(
        "https://api.github.com/",
        "https://httpbin.org/json"
    ),
    [string[]]$S1PilotUrls = @(
        "https://jsonplaceholder.typicode.com/todos/1",
        "https://jsonplaceholder.typicode.com/posts/1"
    )
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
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

function Round-Nullable {
    param($Value, [int]$Digits = 6)
    if ($null -eq $Value) {
        return $null
    }
    return [math]::Round([double]$Value, $Digits)
}

function Ratio-OrNull {
    param($Numerator, $Denominator)
    $n = To-DoubleOrNull $Numerator
    $d = To-DoubleOrNull $Denominator
    if ($null -eq $n -or $null -eq $d -or $d -le 0) {
        return $null
    }
    return $n / $d
}

function Resolve-PythonExecutable {
    $python = Get-Command -Name "python" -ErrorAction SilentlyContinue
    if ($null -ne $python) {
        return [string]$python.Source
    }

    $py = Get-Command -Name "py" -ErrorAction SilentlyContinue
    if ($null -ne $py) {
        return [string]$py.Source
    }

    throw "Python runtime not found in PATH (`python` or `py`)."
}

function Test-TcpPortOpen {
    param(
        [Parameter(Mandatory = $true)][string]$HostName,
        [Parameter(Mandatory = $true)][int]$Port
    )

    try {
        $client = New-Object System.Net.Sockets.TcpClient
        $iar = $client.BeginConnect($HostName, $Port, $null, $null)
        $connected = $iar.AsyncWaitHandle.WaitOne(300)
        if ($connected -and $client.Connected) {
            $client.EndConnect($iar)
            $client.Close()
            return $true
        }
        $client.Close()
        return $false
    }
    catch {
        return $false
    }
}

function Wait-TcpPortOpen {
    param(
        [Parameter(Mandatory = $true)][string]$HostName,
        [Parameter(Mandatory = $true)][int]$Port,
        [int]$TimeoutSec = 10
    )

    $deadline = (Get-Date).ToUniversalTime().AddSeconds($TimeoutSec)
    while ((Get-Date).ToUniversalTime() -lt $deadline) {
        if (Test-TcpPortOpen -HostName $HostName -Port $Port) {
            return $true
        }
        Start-Sleep -Milliseconds 150
    }
    return $false
}

function Start-Line246MockServer {
    param(
        [Parameter(Mandatory = $true)][string]$ScriptRoot,
        [Parameter(Mandatory = $true)][string]$OutputDir,
        [Parameter(Mandatory = $true)][int]$Port,
        [Parameter(Mandatory = $true)][int]$DelayMs,
        [int]$StartupTimeoutSec = 10
    )

    $mockScriptPath = Join-Path $ScriptRoot "line246_mock_server.py"
    if (-not (Test-Path -LiteralPath $mockScriptPath -PathType Leaf)) {
        throw "line246 mock server helper not found: $mockScriptPath"
    }

    $pythonExe = Resolve-PythonExecutable
    $stdoutPath = Join-Path $OutputDir "line246_mock_server_stdout.log"
    $stderrPath = Join-Path $OutputDir "line246_mock_server_stderr.log"
    $args = @($mockScriptPath, "--host", "127.0.0.1", "--port", $Port.ToString(), "--delay-ms", $DelayMs.ToString())

    $jobName = "line246_mock_server_{0}_{1}" -f $Port, ([DateTime]::UtcNow.ToString("HHmmssfff"))
    $job = Start-Job -Name $jobName -ScriptBlock {
        param(
            [string]$PythonExe,
            [string[]]$PythonArgs,
            [string]$StdoutPath,
            [string]$StderrPath
        )
        & $PythonExe @PythonArgs 1> $StdoutPath 2> $StderrPath
    } -ArgumentList $pythonExe, $args, $stdoutPath, $stderrPath

    if ($null -eq $job) {
        throw "Failed to start line246 mock server job."
    }

    $ready = Wait-TcpPortOpen -HostName "127.0.0.1" -Port $Port -TimeoutSec $StartupTimeoutSec
    if (-not $ready) {
        try {
            if ($null -ne $job) {
                Stop-Job -Job $job -ErrorAction SilentlyContinue
                Remove-Job -Job $job -Force -ErrorAction SilentlyContinue
            }
        }
        catch {
        }
        throw ("line246 mock server did not start within timeout. port={0}" -f $Port)
    }

    return [PSCustomObject]@{
        job = $job
        stdout_log = $stdoutPath
        stderr_log = $stderrPath
        base_url = ("http://127.0.0.1:{0}" -f $Port)
    }
}

function Stop-Line246MockServer {
    param($ServerHandle)
    if ($null -eq $ServerHandle -or $null -eq $ServerHandle.job) {
        return
    }

    try {
        $job = $ServerHandle.job
        if ($null -ne $job) {
            Stop-Job -Job $job -ErrorAction SilentlyContinue
            Remove-Job -Job $job -Force -ErrorAction SilentlyContinue
        }
    }
    catch {
    }
}

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
}

$benchmarkScriptPath = Join-Path $scriptRoot "benchmark_batch_http.tl"
if (-not (Test-Path -LiteralPath $benchmarkScriptPath -PathType Leaf)) {
    throw "Benchmark script not found: $benchmarkScriptPath"
}

if ([string]::IsNullOrWhiteSpace($TallowCommand)) {
    $localDebug = Join-Path $RepoRoot "target\debug\tallow.exe"
    $localRelease = Join-Path $RepoRoot "target\release\tallow.exe"
    if (Test-Path -LiteralPath $localDebug -PathType Leaf) {
        $TallowCommand = $localDebug
    }
    elseif (Test-Path -LiteralPath $localRelease -PathType Leaf) {
        $TallowCommand = $localRelease
    }
    else {
        $TallowCommand = "tallow"
    }
}

$tallowCmd = Get-Command -Name $TallowCommand -ErrorAction SilentlyContinue
if ($null -eq $tallowCmd) {
    throw "Tallow command not found in PATH: $TallowCommand"
}

$uniqueWorkers = @(
    $WorkerCounts |
        Where-Object { $_ -ge 1 } |
        Sort-Object -Unique
)
if ($uniqueWorkers.Count -eq 0) {
    $uniqueWorkers = @(1, 2, 4)
}

if ($Waves -lt 1) {
    $Waves = 1
}

if ([string]::IsNullOrWhiteSpace($OutputRoot)) {
    $stamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
    $OutputRoot = Join-Path $RepoRoot ("artifacts\bench\runs\{0}\pilot_scaling_s0s1" -f $stamp)
}
Ensure-Directory -Path $OutputRoot

$effectiveS0Urls = @($S0PilotUrls)
$effectiveS1Urls = @($S1PilotUrls)
$mockServer = $null

if ($UseLocalMockServer) {
    $mockServer = Start-Line246MockServer -ScriptRoot $scriptRoot -OutputDir $OutputRoot -Port $MockServerPort -DelayMs $MockServerDelayMs -StartupTimeoutSec $MockServerStartupTimeoutSec
    $baseUrl = [string]$mockServer.base_url
    $effectiveS0Urls = @(
        "$baseUrl/s0/a",
        "$baseUrl/s0/b"
    )
    $effectiveS1Urls = @(
        "$baseUrl/s1/a",
        "$baseUrl/s1/b"
    )
}

$cohorts = @(
    [PSCustomObject]@{ name = "S0"; urls = @($effectiveS0Urls) },
    [PSCustomObject]@{ name = "S1"; urls = @($effectiveS1Urls) }
)

$rows = New-Object System.Collections.Generic.List[object]
try {
    foreach ($cohort in $cohorts) {
        $cohortUrls = @($cohort.urls | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
        if ($cohortUrls.Count -eq 0) {
            continue
        }

        foreach ($workerCount in $uniqueWorkers) {
            $runLabel = "pilot-{0}-w{1}" -f ($cohort.name.ToLowerInvariant()), $workerCount
            $runDir = Join-Path $OutputRoot $runLabel
            Ensure-Directory -Path $runDir

            $outputPrefix = "benchmark_batch_http_{0}_w{1}" -f ($cohort.name.ToLowerInvariant()), $workerCount
            $config = [ordered]@{
                run_label                  = $runLabel
                output_prefix              = $outputPrefix
                urls                       = $cohortUrls
                concurrency                = [int]$workerCount
                waves                      = [int]$Waves
                cost_per_1000_requests_usd = 0.05
                expected_status            = 200
                pilot_cohort               = $cohort.name
                worker_count               = [int]$workerCount
            }
            $configJson = ($config | ConvertTo-Json -Depth 16 -Compress)

            $stdoutLogPath = Join-Path $runDir ($outputPrefix + "_command_stdout.log")
            $stderrLogPath = Join-Path $runDir ($outputPrefix + "_command_stderr.log")
            $reportJsonPath = Join-Path $runDir ($outputPrefix + "_report.json")
            $reportCsvPath = Join-Path $runDir ($outputPrefix + "_responses.csv")
            $reportSummaryPath = Join-Path $runDir ($outputPrefix + "_summary.txt")

            $status = "FAIL"
            $runError = ""
            $exitCode = -1
            $recordsPerMin = $null
            $successRate = $null
            $completeness = $null
            $requestCount = $null
            $elapsedMs = $null
            $commandElapsedMs = $null

            $previousConfig = $env:BENCHMARK_CONFIG_JSON
            try {
                $env:BENCHMARK_CONFIG_JSON = $configJson
                Push-Location $runDir
                try {
                    $nativePrefVar = Get-Variable -Name PSNativeCommandUseErrorActionPreference -Scope Global -ErrorAction SilentlyContinue
                    $nativePrefWasDefined = $null -ne $nativePrefVar
                    $previousNativeErrorPreference = if ($nativePrefWasDefined) { [bool]$nativePrefVar.Value } else { $false }
                    $global:PSNativeCommandUseErrorActionPreference = $false
                    $previousErrorActionPreference = $ErrorActionPreference
                    $ErrorActionPreference = "Continue"
                    $stopwatch = [System.Diagnostics.Stopwatch]::StartNew()
                    try {
                        & $tallowCmd.Source "run" $benchmarkScriptPath 1> $stdoutLogPath 2> $stderrLogPath
                    }
                    finally {
                        $stopwatch.Stop()
                        $commandElapsedMs = [double]$stopwatch.Elapsed.TotalMilliseconds
                        $ErrorActionPreference = $previousErrorActionPreference
                        if ($nativePrefWasDefined) {
                            $global:PSNativeCommandUseErrorActionPreference = $previousNativeErrorPreference
                        }
                        else {
                            Remove-Variable -Name PSNativeCommandUseErrorActionPreference -Scope Global -ErrorAction SilentlyContinue
                        }
                    }
                    $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE }
                }
                finally {
                    Pop-Location
                }
            }
            catch {
                $runError = $_.Exception.Message
            }
            finally {
                if ([string]::IsNullOrWhiteSpace($previousConfig)) {
                    Remove-Item Env:\BENCHMARK_CONFIG_JSON -ErrorAction SilentlyContinue
                }
                else {
                    $env:BENCHMARK_CONFIG_JSON = $previousConfig
                }
            }

            if (Test-Path -LiteralPath $reportJsonPath -PathType Leaf) {
                try {
                    $report = Get-Content -LiteralPath $reportJsonPath -Raw | ConvertFrom-Json
                    $requestCount = To-DoubleOrNull $report.config.request_count
                    $expectedStatusCount = To-DoubleOrNull $report.metrics.expected_status_count
                    $jsonOkCount = To-DoubleOrNull $report.metrics.json_ok_count
                    $elapsedFromReportMs = To-DoubleOrNull $report.metrics.elapsed_ms
                    $elapsedMs = $elapsedFromReportMs
                    if ($null -eq $elapsedMs -or $elapsedMs -lt 1.0) {
                        $elapsedMs = $commandElapsedMs
                    }

                    if ($null -ne $elapsedMs -and $elapsedMs -gt 0 -and $null -ne $expectedStatusCount) {
                        $recordsPerMin = ($expectedStatusCount * 60000.0) / $elapsedMs
                    }
                    $successRate = Ratio-OrNull -Numerator $expectedStatusCount -Denominator $requestCount
                    $completeness = Ratio-OrNull -Numerator $jsonOkCount -Denominator $requestCount

                    if ($exitCode -eq 0 -and $report.status -eq "PASS") {
                        $status = "PASS"
                    }
                    else {
                        if ([string]::IsNullOrWhiteSpace($runError)) {
                            $runError = "exit_code=$exitCode report_status=$($report.status)"
                        }
                    }
                }
                catch {
                    if ([string]::IsNullOrWhiteSpace($runError)) {
                        $runError = "report_parse_error=$($_.Exception.Message)"
                    }
                }
            }
            else {
                if ([string]::IsNullOrWhiteSpace($runError)) {
                    $runError = "missing_report_json; exit_code=$exitCode"
                }
            }

            $rows.Add([PSCustomObject]@{
                cohort = $cohort.name
                worker_count = [int]$workerCount
                run_label = $runLabel
                status = $status
                report_json = $reportJsonPath
                report_csv = $reportCsvPath
                report_summary = $reportSummaryPath
                command_stdout_log = $stdoutLogPath
                command_stderr_log = $stderrLogPath
                request_count = $requestCount
                elapsed_ms = Round-Nullable -Value $elapsedMs
                command_elapsed_ms = Round-Nullable -Value $commandElapsedMs
                records_per_min = Round-Nullable -Value $recordsPerMin
                success_rate = Round-Nullable -Value $successRate
                completeness = Round-Nullable -Value $completeness
                speedup = $null
                linearity_ratio = $null
                near_linear_pass = $false
                error = $runError
            }) | Out-Null
        }
    }
}
finally {
    if ($UseLocalMockServer) {
        Stop-Line246MockServer -ServerHandle $mockServer
    }
}

foreach ($cohortName in @("S0", "S1")) {
    $cohortRows = @($rows | Where-Object { $_.cohort -eq $cohortName } | Sort-Object worker_count)
    if ($cohortRows.Count -eq 0) {
        continue
    }

    $baseline = @($cohortRows | Where-Object { $_.worker_count -eq 1 -and $_.status -eq "PASS" } | Select-Object -First 1)
    if ($baseline.Count -eq 0) {
        $baseline = @($cohortRows | Select-Object -First 1)
    }

    $baselineRpm = To-DoubleOrNull $baseline[0].records_per_min
    $baselineWorkers = To-DoubleOrNull $baseline[0].worker_count
    if ($null -eq $baselineWorkers -or $baselineWorkers -le 0) {
        $baselineWorkers = 1.0
    }

    foreach ($row in $cohortRows) {
        $rowRpm = To-DoubleOrNull $row.records_per_min
        $expectedLinear = Ratio-OrNull -Numerator $row.worker_count -Denominator $baselineWorkers
        $speedup = Ratio-OrNull -Numerator $rowRpm -Denominator $baselineRpm
        $linearity = Ratio-OrNull -Numerator $speedup -Denominator $expectedLinear

        $nearLinear = $false
        if ($row.status -eq "PASS" -and $row.worker_count -gt 1 -and $null -ne $linearity) {
            $nearLinear = ($linearity -ge $NearLinearThreshold)
        }

        $row.speedup = Round-Nullable -Value $speedup
        $row.linearity_ratio = Round-Nullable -Value $linearity
        $row.near_linear_pass = $nearLinear
    }
}

$evaluatedRows = @($rows | Where-Object {
    $_.status -eq "PASS" -and $_.worker_count -gt 1 -and $null -ne (To-DoubleOrNull $_.linearity_ratio)
})
$nearLinearPassRows = @($evaluatedRows | Where-Object { $_.near_linear_pass }).Count
$overallNearLinearPass = ($evaluatedRows.Count -gt 0 -and $nearLinearPassRows -eq $evaluatedRows.Count)
$workerCountsArray = [int[]]@($uniqueWorkers)
$rowsArray = @($rows.ToArray())

$result = [ordered]@{
    schema_version = "bench.pilot_scaling.v1"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    repo_root = $RepoRoot
    benchmark_script = $benchmarkScriptPath
    tallow_command = $tallowCmd.Source
    worker_counts = $workerCountsArray
    waves = $Waves
    linearity_threshold = $NearLinearThreshold
    use_local_mock_server = [bool]$UseLocalMockServer
    mock_server = if ($UseLocalMockServer) { [ordered]@{
        host = "127.0.0.1"
        port = $MockServerPort
        delay_ms = $MockServerDelayMs
    } } else { $null }
    cohorts = [ordered]@{
        S0 = @($effectiveS0Urls)
        S1 = @($effectiveS1Urls)
    }
    summary = [ordered]@{
        total_rows = $rows.Count
        evaluated_rows = $evaluatedRows.Count
        near_linear_pass_rows = $nearLinearPassRows
        near_linear_scaling_pass = $overallNearLinearPass
    }
    rows = $rowsArray
}

$jsonPath = Join-Path $OutputRoot "pilot_scaling_s0s1_report.json"
$csvPath = Join-Path $OutputRoot "pilot_scaling_s0s1_rows.csv"
$result | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $jsonPath -Encoding UTF8
$rows | Export-Csv -LiteralPath $csvPath -NoTypeInformation -Encoding UTF8

Write-Host "Output root: $OutputRoot"
Write-Host "Pilot scaling JSON: $jsonPath"
Write-Host "Pilot scaling CSV:  $csvPath"
Write-Host ("Near-linear scaling pass: {0}" -f $overallNearLinearPass)
Write-Host ("Evaluated rows: {0}" -f $evaluatedRows.Count)
Write-Host ("Pass rows: {0}" -f $nearLinearPassRows)
