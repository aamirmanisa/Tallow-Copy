[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ConfigPath,
    [string]$OutputRoot = 'artifacts\benchmarks',
    [string]$LauncherPath = 'scripts\launch_tallow_parallel.ps1',
    [ValidateSet('10x', '50x', '100x')]
    [string]$Preset = '10x',
    [ValidateRange(1, 1000)]
    [int]$Workers = 10,
    [ValidateRange(1, 20000)]
    [int]$Connections = 500,
    [ValidateRange(1, 1440)]
    [int]$TimeoutMinutes = 30,
    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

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

function Get-Sha256Hex {
    param([Parameter(Mandatory = $true)][string]$Text)

    $bytes = [System.Text.Encoding]::UTF8.GetBytes($Text)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $hashBytes = $sha.ComputeHash($bytes)
        return ([BitConverter]::ToString($hashBytes)).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Convert-SummaryToMetrics {
    param([Parameter(Mandatory = $true)][string]$Path)

    $wanted = @{
        targets_total = 0L
        targets_success_json = 0L
        targets_unresolved = 0L
        l1_total = 0L
        l1_ok = 0L
    }

    $lines = Get-Content -LiteralPath $Path
    foreach ($line in $lines) {
        if ($line -notmatch '^\s*([a-zA-Z0-9_]+)\s*=\s*(.*)\s*$') {
            continue
        }

        $key = $matches[1]
        $rawValue = $matches[2].Trim()
        if (-not $wanted.ContainsKey($key)) {
            continue
        }

        $parsed = 0L
        if ([long]::TryParse($rawValue, [ref]$parsed)) {
            $wanted[$key] = $parsed
        }
    }

    return $wanted
}

function Get-LatestLaunchReportPath {
    param([Parameter(Mandatory = $true)][string]$BenchmarkRoot)

    $candidate = Get-ChildItem -LiteralPath $BenchmarkRoot -Recurse -File -Filter 'launch_report.json' -ErrorAction SilentlyContinue |
        Sort-Object -Property LastWriteTimeUtc -Descending |
        Select-Object -First 1

    if ($null -eq $candidate) {
        throw "No launch_report.json found under benchmark root: $BenchmarkRoot"
    }

    return $candidate.FullName
}

$repoRoot = Resolve-AbsolutePath -Path '..' -BaseDir $PSScriptRoot -MustExist
$resolvedConfigPath = Resolve-AbsolutePath -Path $ConfigPath -BaseDir $repoRoot -MustExist
$resolvedOutputRoot = Resolve-AbsolutePath -Path $OutputRoot -BaseDir $repoRoot
$resolvedLauncherPath = Resolve-AbsolutePath -Path $LauncherPath -BaseDir $repoRoot -MustExist

if (-not (Test-Path -LiteralPath $resolvedOutputRoot)) {
    New-Item -ItemType Directory -Path $resolvedOutputRoot -Force | Out-Null
}

$configRaw = Get-Content -LiteralPath $resolvedConfigPath -Raw
$configHash = Get-Sha256Hex -Text $configRaw
$benchmarkKey = "baseline_500_{0}" -f $configHash.Substring(0, 12)
$benchmarkRoot = Join-Path -Path $resolvedOutputRoot -ChildPath $benchmarkKey
$stableSummaryPath = Join-Path -Path $benchmarkRoot -ChildPath 'baseline_benchmark_summary.json'

if ((Test-Path -LiteralPath $stableSummaryPath) -and -not $Force) {
    Write-Info "Reusing existing summary (idempotent mode): $stableSummaryPath"
    Write-Info 'Use -Force to run a new baseline launch.'
    Get-Content -LiteralPath $stableSummaryPath -Raw | Write-Output
    exit 0
}

if (-not (Test-Path -LiteralPath $benchmarkRoot)) {
    New-Item -ItemType Directory -Path $benchmarkRoot -Force | Out-Null
}

$powerShellExe = $null
$pwsh = Get-Command -Name 'pwsh' -ErrorAction SilentlyContinue
if ($null -ne $pwsh) {
    $powerShellExe = $pwsh.Source
}
else {
    $powershell = Get-Command -Name 'powershell' -ErrorAction Stop
    $powerShellExe = $powershell.Source
}

$launcherArgs = @(
    '-NoProfile',
    '-ExecutionPolicy', 'Bypass',
    '-File', $resolvedLauncherPath,
    '-ConfigPath', $resolvedConfigPath,
    '-OutputRoot', $benchmarkRoot,
    '-Connections', $Connections.ToString(),
    '-Preset', $Preset,
    '-Workers', $Workers.ToString(),
    '-TimeoutMinutes', $TimeoutMinutes.ToString()
)

Write-Info "Running launcher with Connections=$Connections Workers=$Workers OutputRoot=$benchmarkRoot"
$process = Start-Process -FilePath $powerShellExe -ArgumentList $launcherArgs -Wait -PassThru
if ($process.ExitCode -ne 0) {
    throw "Launcher failed with exit code $($process.ExitCode)"
}

$launchReportPath = Get-LatestLaunchReportPath -BenchmarkRoot $benchmarkRoot
$launchReport = Get-Content -LiteralPath $launchReportPath -Raw | ConvertFrom-Json

$runEntries = @($launchReport.runs)
$totals = [ordered]@{
    runs = 0L
    targets_total = 0L
    targets_success_json = 0L
    targets_unresolved = 0L
    l1_total = 0L
    l1_ok = 0L
}

$missingSummaries = New-Object System.Collections.Generic.List[string]

foreach ($run in $runEntries) {
    $runDir = "$($run.run_dir)"
    if ([string]::IsNullOrWhiteSpace($runDir) -or -not (Test-Path -LiteralPath $runDir)) {
        $missingSummaries.Add($runDir)
        continue
    }

    $summaryFile = Get-ChildItem -LiteralPath $runDir -File -Filter '*summary*.txt' -ErrorAction SilentlyContinue |
        Sort-Object -Property LastWriteTimeUtc -Descending |
        Select-Object -First 1

    if ($null -eq $summaryFile) {
        $missingSummaries.Add($runDir)
        continue
    }

    $metrics = Convert-SummaryToMetrics -Path $summaryFile.FullName
    $totals.runs += 1
    $totals.targets_total += [long]$metrics.targets_total
    $totals.targets_success_json += [long]$metrics.targets_success_json
    $totals.targets_unresolved += [long]$metrics.targets_unresolved
    $totals.l1_total += [long]$metrics.l1_total
    $totals.l1_ok += [long]$metrics.l1_ok
}

$launchRoot = "$($launchReport.launch_root)"
$launchRootParent = Split-Path -Path $launchRoot -Parent
$launchRootName = Split-Path -Path $launchRoot -Leaf
$siblingSummaryPath = Join-Path -Path $launchRootParent -ChildPath ("{0}_benchmark_summary.json" -f $launchRootName)

$summary = [ordered]@{
    benchmark = [ordered]@{
        name = 'baseline_benchmark_500'
        generated_at_utc = (Get-Date).ToUniversalTime().ToString('o')
        benchmark_root = $benchmarkRoot
        config_path = $resolvedConfigPath
        config_hash = $configHash
        connections = $Connections
        workers = $Workers
        preset = $Preset
        timeout_minutes = $TimeoutMinutes
    }
    launch = [ordered]@{
        launch_report_path = $launchReportPath
        launch_root = $launchRoot
        dry_run = [bool]$launchReport.dry_run
        timed_out = [bool]$launchReport.timed_out
    }
    aggregates = $totals
    missing_summary_run_dirs = @($missingSummaries)
}

$summaryJson = $summary | ConvertTo-Json -Depth 8
$summaryJson | Set-Content -LiteralPath $stableSummaryPath -Encoding UTF8
$summaryJson | Set-Content -LiteralPath $siblingSummaryPath -Encoding UTF8

Write-Info "Baseline summary written: $stableSummaryPath"
Write-Info "Sibling summary written: $siblingSummaryPath"
Write-Output $summaryJson
exit 0
