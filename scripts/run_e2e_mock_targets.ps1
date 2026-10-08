[CmdletBinding()]
param(
    [string]$RepoRoot = '..',
    [string]$BinaryPath = '.tallow-bin\tallow.exe',
    [string]$BenchmarkScriptPath = 'scripts\benchmark_batch_http.tl',
    [string]$MockServerScriptPath = 'scripts\line246_mock_server.py',
    [string]$OutputRoot = 'artifacts\integration\e2e_mock_targets',
    [ValidateRange(1, 20000)]
    [int]$Connections = 100,
    [ValidateRange(1, 10000)]
    [int]$Waves = 5,
    [ValidateRange(0, 30000)]
    [int]$MockDelayMs = 10,
    [ValidateRange(1024, 65535)]
    [int]$Port = 18765,
    [ValidateRange(1, 1800)]
    [int]$ServerReadyTimeoutSeconds = 15,
    [ValidateRange(1, 7200)]
    [int]$RunTimeoutSeconds = 120
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Resolve-RepoPath {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$BasePath,
        [switch]$MustExist
    )

    $candidate = if ([System.IO.Path]::IsPathRooted($Path)) {
        $Path
    }
    else {
        Join-Path -Path $BasePath -ChildPath $Path
    }

    if ($MustExist) {
        if (-not (Test-Path -LiteralPath $candidate)) {
            throw "Path not found: $candidate"
        }
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    return [System.IO.Path]::GetFullPath($candidate)
}

function New-Check {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][bool]$Passed,
        [Parameter(Mandatory = $true)][string]$Message
    )

    return [ordered]@{
        name = $Name
        passed = $Passed
        message = $Message
    }
}

function Wait-Http200 {
    param(
        [Parameter(Mandatory = $true)][string]$Url,
        [Parameter(Mandatory = $true)][int]$TimeoutSeconds
    )

    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        try {
            $resp = Invoke-WebRequest -Uri $Url -UseBasicParsing -TimeoutSec 2
            if ($resp.StatusCode -eq 200) {
                return $true
            }
        }
        catch {
        }

        Start-Sleep -Milliseconds 250
    }

    return $false
}

function Start-MockServerFromPython {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRootPath,
        [Parameter(Mandatory = $true)][string]$MockScriptPath,
        [Parameter(Mandatory = $true)][string]$RunDir,
        [Parameter(Mandatory = $true)][int]$PortNumber,
        [Parameter(Mandatory = $true)][int]$DelayMs
    )

    if (-not (Test-Path -LiteralPath $MockScriptPath)) {
        return $null
    }

    $pythonCommand = $null
    foreach ($candidate in @('python', 'py')) {
        $cmd = Get-Command $candidate -ErrorAction SilentlyContinue
        if ($null -eq $cmd) {
            continue
        }

        try {
            & $candidate --version *> $null
            if ($LASTEXITCODE -eq 0) {
                $pythonCommand = $candidate
                break
            }
        }
        catch {
        }
    }

    if ($null -eq $pythonCommand) {
        return $null
    }

    $mockStdout = Join-Path -Path $RunDir -ChildPath 'mock_stdout.log'
    $mockStderr = Join-Path -Path $RunDir -ChildPath 'mock_stderr.log'

    $args = @()
    if ($pythonCommand -eq 'py') {
        $args += '-3'
    }

    $args += @(
        $MockScriptPath,
        '--host', '127.0.0.1',
        '--port', $PortNumber.ToString(),
        '--delay-ms', $DelayMs.ToString()
    )

    try {
        $proc = Start-Process -FilePath $pythonCommand -ArgumentList $args -WorkingDirectory $RepoRootPath -WindowStyle Hidden -PassThru -RedirectStandardOutput $mockStdout -RedirectStandardError $mockStderr -ErrorAction Stop
    }
    catch {
        return $null
    }

    return [ordered]@{
        provider = 'python_line246_mock_server'
        process = $proc
        stdout = $mockStdout
        stderr = $mockStderr
        script_path = $MockScriptPath
    }
}

function Start-MockServerFromNode {
    param(
        [Parameter(Mandatory = $true)][string]$RunDir,
        [Parameter(Mandatory = $true)][int]$PortNumber,
        [Parameter(Mandatory = $true)][int]$DelayMs
    )

    $null = Get-Command node -ErrorAction Stop

    $scriptPath = Join-Path -Path $RunDir -ChildPath 'mock_server_node.js'
    $scriptContent = @"
const http = require('http');
const host = '127.0.0.1';
const port = $PortNumber;
const delayMs = $DelayMs;

function sendJson(res, payload) {
  const body = JSON.stringify(payload);
  res.statusCode = 200;
  res.setHeader('Content-Type', 'application/json');
  res.setHeader('Content-Length', Buffer.byteLength(body));
  res.end(body);
}

const server = http.createServer((req, res) => {
  const startedAt = Date.now();
  setTimeout(() => {
    sendJson(res, {
      ok: true,
      path: req.url,
      delay_ms: delayMs,
      elapsed_ms: Date.now() - startedAt
    });
  }, Math.max(0, delayMs));
});

server.listen(port, host, () => {
  console.log('mock_server_ready host=' + host + ' port=' + port + ' delay_ms=' + delayMs);
});

process.on('SIGTERM', () => {
  server.close(() => process.exit(0));
});

process.on('SIGINT', () => {
  server.close(() => process.exit(0));
});
"@
    Set-Content -LiteralPath $scriptPath -Value $scriptContent -Encoding UTF8

    $mockStdout = Join-Path -Path $RunDir -ChildPath 'mock_stdout.log'
    $mockStderr = Join-Path -Path $RunDir -ChildPath 'mock_stderr.log'

    $proc = Start-Process -FilePath 'node' -ArgumentList @($scriptPath) -WorkingDirectory $RunDir -WindowStyle Hidden -PassThru -RedirectStandardOutput $mockStdout -RedirectStandardError $mockStderr

    return [ordered]@{
        provider = 'node_inline_mock_server'
        process = $proc
        stdout = $mockStdout
        stderr = $mockStderr
        script_path = $scriptPath
    }
}

function Stop-BackgroundProcess {
    param($Process)
    if ($null -eq $Process) {
        return
    }
    try {
        $Process.Refresh()
        if (-not $Process.HasExited) {
            Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue
        }
    }
    catch {
    }
}

$mockHandle = $null

try {
    $basePath = if ([string]::IsNullOrWhiteSpace($PSScriptRoot)) { (Get-Location).Path } else { $PSScriptRoot }
    $resolvedRepoRoot = Resolve-RepoPath -Path $RepoRoot -BasePath $basePath -MustExist
    $resolvedBinaryPath = Resolve-RepoPath -Path $BinaryPath -BasePath $resolvedRepoRoot -MustExist
    $resolvedBenchmarkScript = Resolve-RepoPath -Path $BenchmarkScriptPath -BasePath $resolvedRepoRoot -MustExist
    $resolvedMockServerScript = Resolve-RepoPath -Path $MockServerScriptPath -BasePath $resolvedRepoRoot
    $resolvedOutputRoot = Resolve-RepoPath -Path $OutputRoot -BasePath $resolvedRepoRoot

    if (-not (Test-Path -LiteralPath $resolvedOutputRoot)) {
        New-Item -ItemType Directory -Path $resolvedOutputRoot -Force | Out-Null
    }

    $stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
    $runId = "mock_e2e_$stamp"
    $runDir = Join-Path -Path $resolvedOutputRoot -ChildPath $runId
    New-Item -ItemType Directory -Path $runDir -Force | Out-Null

    $tallowStdout = Join-Path -Path $runDir -ChildPath 'tallow_stdout.log'
    $tallowStderr = Join-Path -Path $runDir -ChildPath 'tallow_stderr.log'
    $resultPath = Join-Path -Path $runDir -ChildPath 'e2e_mock_targets_result.json'
    $benchmarkConfigPath = Join-Path -Path $runDir -ChildPath 'benchmark_config.json'

    $mockHandle = Start-MockServerFromPython -RepoRootPath $resolvedRepoRoot -MockScriptPath $resolvedMockServerScript -RunDir $runDir -PortNumber $Port -DelayMs $MockDelayMs
    if ($null -eq $mockHandle) {
        $mockHandle = Start-MockServerFromNode -RunDir $runDir -PortNumber $Port -DelayMs $MockDelayMs
    }

    $mockReadyUrl = "http://127.0.0.1:$Port/ready"
    $mockReady = Wait-Http200 -Url $mockReadyUrl -TimeoutSeconds $ServerReadyTimeoutSeconds
    if (-not $mockReady) {
        throw "Mock server did not become ready: $mockReadyUrl"
    }

    $benchmarkOutputPrefix = 'e2e_mock_targets'
    $urls = @(
        "http://127.0.0.1:$Port/target/a",
        "http://127.0.0.1:$Port/target/b?x=1",
        "http://127.0.0.1:$Port/target/c?x=2",
        "http://127.0.0.1:$Port/target/d?x=3"
    )

    $benchmarkConfig = [ordered]@{
        run_label = 'e2e_mock_targets'
        output_prefix = $benchmarkOutputPrefix
        urls = $urls
        concurrency = $Connections
        waves = $Waves
        expected_status = 200
        cost_per_1000_requests_usd = 0.0
    }
    ($benchmarkConfig | ConvertTo-Json -Depth 8 -Compress) | Set-Content -LiteralPath $benchmarkConfigPath -Encoding UTF8

    $oldConfigEnv = [System.Environment]::GetEnvironmentVariable('BENCHMARK_CONFIG_JSON', 'Process')
    $benchmarkConfigJson = $benchmarkConfig | ConvertTo-Json -Depth 8 -Compress
    [System.Environment]::SetEnvironmentVariable('BENCHMARK_CONFIG_JSON', $benchmarkConfigJson, 'Process')

    $tallowProcess = $null
    $timedOut = $false
    $exitCode = $null

    try {
        $startParams = @{
            FilePath = $resolvedBinaryPath
            ArgumentList = @('run', $resolvedBenchmarkScript)
            WorkingDirectory = $runDir
            RedirectStandardOutput = $tallowStdout
            RedirectStandardError = $tallowStderr
            NoNewWindow = $true
            PassThru = $true
            ErrorAction = 'Stop'
        }

        try {
            $tallowProcess = Start-Process @startParams
        }
        catch {
            $startParams.Remove('NoNewWindow') | Out-Null
            $tallowProcess = Start-Process @startParams
        }

        if (-not $tallowProcess.WaitForExit($RunTimeoutSeconds * 1000)) {
            $timedOut = $true
            Stop-BackgroundProcess -Process $tallowProcess
        }

        if ($timedOut) {
            $exitCode = $null
        }
        else {
            $tallowProcess.Refresh()
            if ($tallowProcess.HasExited) {
                $exitCode = [int]$tallowProcess.ExitCode
            }
        }
    }
    finally {
        [System.Environment]::SetEnvironmentVariable('BENCHMARK_CONFIG_JSON', $oldConfigEnv, 'Process')
    }

    $reportJsonPath = Join-Path -Path $runDir -ChildPath ($benchmarkOutputPrefix + '_report.json')
    $summaryPath = Join-Path -Path $runDir -ChildPath ($benchmarkOutputPrefix + '_summary.txt')
    $csvPath = Join-Path -Path $runDir -ChildPath ($benchmarkOutputPrefix + '_responses.csv')

    $reportExists = Test-Path -LiteralPath $reportJsonPath -PathType Leaf
    $summaryExists = Test-Path -LiteralPath $summaryPath -PathType Leaf
    $csvExists = Test-Path -LiteralPath $csvPath -PathType Leaf

    $report = $null
    $reportParseError = $null
    if ($reportExists) {
        try {
            $report = Get-Content -LiteralPath $reportJsonPath -Raw | ConvertFrom-Json
        }
        catch {
            $reportParseError = $_.Exception.Message
        }
    }

    $requestCount = $null
    $expectedStatusCount = $null
    $emptyBodyCount = $null
    $throughputRps = $null
    $reportStatus = $null

    if ($null -ne $report) {
        $reportStatus = [string]$report.status
        if ($null -ne $report.config) {
            if ($null -ne $report.config.request_count) { $requestCount = [int]$report.config.request_count }
        }
        if ($null -ne $report.metrics) {
            if ($null -ne $report.metrics.expected_status_count) { $expectedStatusCount = [int]$report.metrics.expected_status_count }
            if ($null -ne $report.metrics.empty_body_count) { $emptyBodyCount = [int]$report.metrics.empty_body_count }
            if ($null -ne $report.metrics.throughput_rps) { $throughputRps = [double]$report.metrics.throughput_rps }
        }
    }

    $checks = @()
    $checks += (New-Check -Name 'mock_server_ready' -Passed $mockReady -Message ("mock_ready_url={0}" -f $mockReadyUrl))
    $checks += (New-Check -Name 'tallow_process_completed' -Passed (-not $timedOut) -Message ("timed_out={0}" -f $timedOut))
    $checks += (New-Check -Name 'tallow_exit_code_zero' -Passed ($exitCode -eq 0) -Message ("exit_code={0}" -f $exitCode))
    $checks += (New-Check -Name 'report_json_present' -Passed $reportExists -Message ("report_path={0}" -f $reportJsonPath))
    $checks += (New-Check -Name 'summary_present' -Passed $summaryExists -Message ("summary_path={0}" -f $summaryPath))
    $checks += (New-Check -Name 'csv_present' -Passed $csvExists -Message ("csv_path={0}" -f $csvPath))
    $checks += (New-Check -Name 'report_json_parseable' -Passed ([string]::IsNullOrWhiteSpace($reportParseError)) -Message ("parse_error={0}" -f $reportParseError))
    $checks += (New-Check -Name 'report_status_pass' -Passed ($reportStatus -eq 'PASS') -Message ("report_status={0}" -f $reportStatus))

    $countCheckPassed = $false
    if ($null -ne $requestCount -and $null -ne $expectedStatusCount) {
        $countCheckPassed = ($requestCount -eq $expectedStatusCount)
    }
    $checks += (New-Check -Name 'expected_status_matches_request_count' -Passed $countCheckPassed -Message ("request_count={0} expected_status_count={1}" -f $requestCount, $expectedStatusCount))

    $bodyCheckPassed = $false
    if ($null -ne $emptyBodyCount) {
        $bodyCheckPassed = ($emptyBodyCount -eq 0)
    }
    $checks += (New-Check -Name 'empty_body_count_zero' -Passed $bodyCheckPassed -Message ("empty_body_count={0}" -f $emptyBodyCount))

    $failedChecks = @($checks | Where-Object { -not $_.passed })
    $overallPass = $failedChecks.Count -eq 0

    $result = [ordered]@{
        generated_at_utc = (Get-Date).ToUniversalTime().ToString('o')
        status = if ($overallPass) { 'PASS' } else { 'FAIL' }
        run_id = $runId
        run_dir = $runDir
        binary_path = $resolvedBinaryPath
        benchmark_script_path = $resolvedBenchmarkScript
        benchmark_config_path = $benchmarkConfigPath
        mock_server = [ordered]@{
            provider = $mockHandle.provider
            pid = if ($null -ne $mockHandle.process) { [int]$mockHandle.process.Id } else { $null }
            script_path = $mockHandle.script_path
            stdout_log = $mockHandle.stdout
            stderr_log = $mockHandle.stderr
            port = $Port
            delay_ms = $MockDelayMs
        }
        tallow = [ordered]@{
            stdout_log = $tallowStdout
            stderr_log = $tallowStderr
            exit_code = $exitCode
            timed_out = $timedOut
            timeout_seconds = $RunTimeoutSeconds
        }
        artifacts = [ordered]@{
            report_json = $reportJsonPath
            summary_txt = $summaryPath
            responses_csv = $csvPath
            result_json = $resultPath
            report_exists = $reportExists
            summary_exists = $summaryExists
            csv_exists = $csvExists
        }
        metrics = [ordered]@{
            request_count = $requestCount
            expected_status_count = $expectedStatusCount
            empty_body_count = $emptyBodyCount
            throughput_rps = $throughputRps
        }
        checks = $checks
    }

    ($result | ConvertTo-Json -Depth 12) | Set-Content -LiteralPath $resultPath -Encoding UTF8

    if ($overallPass) {
        Write-Host "[PASS] e2e mock target test passed."
        Write-Host "result_json=$resultPath"
        exit 0
    }

    Write-Host "[FAIL] e2e mock target test failed."
    foreach ($check in $failedChecks) {
        Write-Host ("  - {0}: {1}" -f $check.name, $check.message)
    }
    Write-Host "result_json=$resultPath"
    exit 1
}
catch {
    Write-Error ("run_e2e_mock_targets failed: {0}" -f $_.Exception.Message)
    exit 1
}
finally {
    if ($null -ne $mockHandle -and $null -ne $mockHandle.process) {
        Stop-BackgroundProcess -Process $mockHandle.process
    }
}
