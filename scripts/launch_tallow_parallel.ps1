[CmdletBinding()]
param(
    [string]$ConfigPath,
    [string]$ScriptPath,
    [string]$BinaryPath = '.tallow-bin\\tallow.exe',
    [string]$OutputRoot = 'artifacts\\scraper_runs',
    [ValidateSet('10x', '50x', '100x')]
    [string]$Preset = '10x',
    [int]$Workers = 0,
    [int]$Connections = 0,
    [ValidateRange(1, 1440)]
    [int]$TimeoutMinutes = 30,
    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Write-Info {
    param([string]$Message)
    Write-Host "[INFO] $Message"
}

function Write-WarnMsg {
    param([string]$Message)
    Write-Warning $Message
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

function Get-GitCommitShort {
    param([Parameter(Mandatory = $true)][string]$RepoRoot)

    try {
        $raw = & git -C $RepoRoot rev-parse --short HEAD 2>$null
        if ($LASTEXITCODE -ne 0) {
            return $null
        }

        $commit = ($raw | Out-String).Trim()
        if ([string]::IsNullOrWhiteSpace($commit)) {
            return $null
        }

        return $commit
    }
    catch {
        return $null
    }
}

function Get-ConfigHash {
    param([Parameter(Mandatory = $true)][hashtable]$Config)

    $json = $Config | ConvertTo-Json -Compress -Depth 8
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($json)

    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $hashBytes = $sha.ComputeHash($bytes)
        return ([BitConverter]::ToString($hashBytes)).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Get-FileSha256OrNull {
    param([string]$Path)

    if ([string]::IsNullOrWhiteSpace($Path) -or -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }

    try {
        return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    catch {
        return $null
    }
}

function Invoke-BinaryVersionProbe {
    param([Parameter(Mandatory = $true)][string]$BinaryPath)

    $result = [ordered]@{
        ok = $false
        exit_code = $null
        text = ""
        error = ""
    }

    if (-not (Test-Path -LiteralPath $BinaryPath -PathType Leaf)) {
        $result.error = "Binary not found."
        return $result
    }

    try {
        $output = & $BinaryPath --version 2>&1
        $result.exit_code = [int]$LASTEXITCODE
        $result.text = ($output | Out-String).Trim()
        $result.ok = ($LASTEXITCODE -eq 0)
    }
    catch {
        $result.error = $_.Exception.Message
    }

    return $result
}

function Test-AnyFile {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [Parameter(Mandatory = $true)][string]$Filter
    )

    if (-not (Test-Path -LiteralPath $Directory)) {
        return $false
    }

    $items = Get-ChildItem -LiteralPath $Directory -Filter $Filter -File -ErrorAction SilentlyContinue
    return @($items).Count -gt 0
}

$repoRoot = Resolve-AbsolutePath -Path '..' -BaseDir $PSScriptRoot -MustExist
$resolvedConfigPath = $null
$configWorkers = 0
$configConnections = 0

if (-not [string]::IsNullOrWhiteSpace($ConfigPath)) {
    $resolvedConfigPath = Resolve-AbsolutePath -Path $ConfigPath -BaseDir $repoRoot -MustExist

    try {
        $cfg = Get-Content -LiteralPath $resolvedConfigPath -Raw | ConvertFrom-Json
    }
    catch {
        throw "Invalid ConfigPath JSON: $resolvedConfigPath. $($_.Exception.Message)"
    }

    if ([string]::IsNullOrWhiteSpace($ScriptPath)) {
        if ($null -ne $cfg.run -and $null -ne $cfg.run.script_path -and -not [string]::IsNullOrWhiteSpace("$($cfg.run.script_path)")) {
            $ScriptPath = "$($cfg.run.script_path)"
        }
    }

    if ($null -ne $cfg.limits) {
        if ($null -ne $cfg.limits.workers) {
            $candidateWorkers = [int]$cfg.limits.workers
            if ($candidateWorkers -gt 0) {
                $configWorkers = $candidateWorkers
            }
        }

        if ($null -ne $cfg.limits.connections) {
            $candidateConnections = [int]$cfg.limits.connections
            if ($candidateConnections -gt 0) {
                $configConnections = $candidateConnections
            }
        }
    }
}

if ([string]::IsNullOrWhiteSpace($ScriptPath)) {
    throw 'ScriptPath is required. Pass -ScriptPath or provide -ConfigPath with run.script_path.'
}

$presetWorkers = @{
    '10x' = 10
    '50x' = 50
    '100x' = 100
}

$effectiveWorkers = if ($Workers -gt 0) {
    $Workers
}
elseif ($configWorkers -gt 0) {
    $configWorkers
}
else {
    [int]$presetWorkers[$Preset]
}
if ($effectiveWorkers -lt 1) {
    throw "Workers must be >= 1. Resolved value: $effectiveWorkers"
}

$effectiveConnections = if ($Connections -gt 0) {
    [int]$Connections
}
elseif ($configConnections -gt 0) {
    [int]$configConnections
}
else {
    $null
}

$resolvedScriptPath = Resolve-AbsolutePath -Path $ScriptPath -BaseDir $repoRoot -MustExist
$resolvedBinaryPath = Resolve-AbsolutePath -Path $BinaryPath -BaseDir $repoRoot -MustExist
$resolvedOutputRoot = Resolve-AbsolutePath -Path $OutputRoot -BaseDir $repoRoot

if (-not (Test-Path -LiteralPath $resolvedOutputRoot)) {
    New-Item -ItemType Directory -Path $resolvedOutputRoot -Force | Out-Null
}

$launchedAtUtc = (Get-Date).ToUniversalTime().ToString('o')
$stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
$launchId = 'parallel{0}_{1}' -f $effectiveWorkers, $stamp
$launchRoot = Join-Path -Path $resolvedOutputRoot -ChildPath $launchId
$reportPath = Join-Path -Path $launchRoot -ChildPath 'launch_report.json'

$configForHash = [ordered]@{
    config_path = $resolvedConfigPath
    script_path = $resolvedScriptPath
    binary_path = $resolvedBinaryPath
    output_root = $resolvedOutputRoot
    preset = $Preset
    workers = $effectiveWorkers
    connections = $effectiveConnections
    timeout_minutes = $TimeoutMinutes
    dry_run = [bool]$DryRun
}

$configHash = Get-ConfigHash -Config $configForHash
$configFileHash = Get-FileSha256OrNull -Path $resolvedConfigPath
$scriptHash = Get-FileSha256OrNull -Path $resolvedScriptPath
$binaryHash = Get-FileSha256OrNull -Path $resolvedBinaryPath
$binaryVersionProbe = Invoke-BinaryVersionProbe -BinaryPath $resolvedBinaryPath
$gitCommit = Get-GitCommitShort -RepoRoot $repoRoot
$launcherWorkingDirectory = (Get-Location).Path

$connectionEnvNames = @(
    'TALLOW_CONNECTIONS',
    'TALLOW_MAX_CONNECTIONS',
    'TALLOW_HTTP_CONNECTIONS',
    'TALLOW_BATCH_CONNECTIONS'
)
$originalEnvValues = @{}

$runStates = @()
$timedOut = $false

try {
    if ($effectiveConnections) {
        Write-Info "Applying connection hint env vars for child processes: $effectiveConnections"
        foreach ($name in $connectionEnvNames) {
            $originalEnvValues[$name] = [System.Environment]::GetEnvironmentVariable($name, 'Process')
            [System.Environment]::SetEnvironmentVariable($name, [string]$effectiveConnections, 'Process')
        }
    }

    New-Item -ItemType Directory -Path $launchRoot -Force | Out-Null

    Write-Info "Launch root: $launchRoot"
    Write-Info "Binary: $resolvedBinaryPath"
    Write-Info "Script: $resolvedScriptPath"
    if ($resolvedConfigPath) {
        Write-Info "Config: $resolvedConfigPath"
    }
    Write-Info "Preset: $Preset | Workers: $effectiveWorkers | TimeoutMinutes: $TimeoutMinutes | DryRun: $([bool]$DryRun)"

    $digits = [Math]::Max(2, $effectiveWorkers.ToString().Length)

    for ($i = 1; $i -le $effectiveWorkers; $i++) {
        $runName = 'run_{0}' -f $i.ToString("D$digits")
        $runDir = Join-Path -Path $launchRoot -ChildPath $runName
        $stdoutPath = Join-Path -Path $runDir -ChildPath 'stdout.log'
        $stderrPath = Join-Path -Path $runDir -ChildPath 'stderr.log'

        New-Item -ItemType Directory -Path $runDir -Force | Out-Null

        if ($DryRun) {
            Write-Info "[DRY-RUN] Would launch $runName"
            $runStates += [pscustomobject]@{
                run = $runName
                run_dir = $runDir
                stdout = $stdoutPath
                stderr = $stderrPath
                process = $null
            }
            continue
        }

        $startParams = @{
            FilePath = $resolvedBinaryPath
            ArgumentList = @('run', $resolvedScriptPath)
            WorkingDirectory = $runDir
            RedirectStandardOutput = $stdoutPath
            RedirectStandardError = $stderrPath
            NoNewWindow = $true
            PassThru = $true
            ErrorAction = 'Stop'
        }

        try {
            $process = Start-Process @startParams
        }
        catch {
            Write-WarnMsg ('{0}: launch with -NoNewWindow failed ({1}). Retrying without -NoNewWindow.' -f $runName, $_.Exception.Message)
            $startParams.Remove('NoNewWindow') | Out-Null
            $process = Start-Process @startParams
        }

        Write-Info ('Launched {0} pid={1}' -f $runName, $process.Id)

        $runStates += [pscustomobject]@{
            run = $runName
            run_dir = $runDir
            stdout = $stdoutPath
            stderr = $stderrPath
            process = $process
        }
    }

    if (-not $DryRun) {
        $deadline = (Get-Date).AddMinutes($TimeoutMinutes)

        while ((Get-Date) -lt $deadline) {
            $running = @($runStates | Where-Object { $null -ne $_.process -and -not $_.process.HasExited })
            if ($running.Count -eq 0) {
                break
            }

            Write-Info ('Waiting for workers... running={0}' -f $running.Count)
            Start-Sleep -Seconds 2

            foreach ($state in $runStates) {
                if ($null -ne $state.process) {
                    $state.process.Refresh()
                }
            }
        }

        $stillRunning = @($runStates | Where-Object { $null -ne $_.process -and -not $_.process.HasExited })
        if ($stillRunning.Count -gt 0) {
            $timedOut = $true
            Write-WarnMsg ('Timeout reached. {0} worker(s) still running.' -f $stillRunning.Count)
        }
    }

    $reportRuns = @()

    foreach ($state in $runStates) {
        $procId = $null
        $hasExited = $false
        $exitCode = $null

        if ($null -ne $state.process) {
            $procId = [int]$state.process.Id
            $state.process.Refresh()
            $hasExited = [bool]$state.process.HasExited
            if ($hasExited) {
                $exitCode = [int]$state.process.ExitCode
            }
        }
        elseif ($DryRun) {
            $hasExited = $true
            $exitCode = 0
        }

        $summaryExists = Test-AnyFile -Directory $state.run_dir -Filter '*summary*.txt'
        $csvExists = Test-AnyFile -Directory $state.run_dir -Filter '*.csv'
        $fullExists = Test-AnyFile -Directory $state.run_dir -Filter '*full*.json'

        $reportRuns += [ordered]@{
            run = $state.run
            pid = $procId
            has_exited = $hasExited
            exit_code = $exitCode
            run_dir = $state.run_dir
            summary_exists = $summaryExists
            csv_exists = $csvExists
            full_exists = $fullExists
        }
    }

    $report = [ordered]@{
        launched_at_utc = $launchedAtUtc
        config_path = $resolvedConfigPath
        config_sha256 = $configFileHash
        binary_path = $resolvedBinaryPath
        binary_sha256 = $binaryHash
        binary_version = $binaryVersionProbe
        script_path = $resolvedScriptPath
        script_sha256 = $scriptHash
        git_commit = $gitCommit
        config_hash = $configHash
        launcher_working_directory = $launcherWorkingDirectory
        workers = $effectiveWorkers
        connections = $effectiveConnections
        preset = $Preset
        timeout_minutes = $TimeoutMinutes
        dry_run = [bool]$DryRun
        timed_out = $timedOut
        launch_root = $launchRoot
        runs = $reportRuns
    }

    $reportJson = $report | ConvertTo-Json -Depth 8
    $reportJson | Set-Content -LiteralPath $reportPath -Encoding UTF8

    $completedCount = @($reportRuns | Where-Object { $_.has_exited }).Count
    $summaryCount = @($reportRuns | Where-Object { $_.summary_exists }).Count
    $csvCount = @($reportRuns | Where-Object { $_.csv_exists }).Count
    $fullCount = @($reportRuns | Where-Object { $_.full_exists }).Count

    Write-Info "Report written: $reportPath"
    Write-Info ('Runs exited: {0}/{1}' -f $completedCount, $reportRuns.Count)
    Write-Info ('Artifacts present: summary={0}, csv={1}, full={2}' -f $summaryCount, $csvCount, $fullCount)

    if ($timedOut -and -not $DryRun) {
        exit 2
    }

    exit 0
}
catch {
    Write-Error ('launch_tallow_parallel failed: {0}' -f $_.Exception.Message)
    exit 1
}
finally {
    if ($effectiveConnections) {
        foreach ($name in $connectionEnvNames) {
            $priorValue = $null
            if ($originalEnvValues.ContainsKey($name)) {
                $priorValue = $originalEnvValues[$name]
            }
            [System.Environment]::SetEnvironmentVariable($name, $priorValue, 'Process')
        }
    }
}
