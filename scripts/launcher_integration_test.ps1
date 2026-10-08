[CmdletBinding()]
param(
    [string]$RepoRoot = '..',
    [string]$LauncherPath = 'scripts\\launch_tallow_parallel.ps1',
    [string]$BinaryPath = '.tallow-bin\\tallow.exe',
    [string]$ScriptPath = 'scripts\\tallow_max_scraper_graphql_json_parallel_v2.tl',
    [string]$OutputRoot = 'artifacts\\integration\\launcher',
    [ValidateRange(1, 60)]
    [int]$LiveTimeoutMinutes = 10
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

function Assert-True {
    param(
        [Parameter(Mandatory = $true)]$Condition,
        [Parameter(Mandatory = $true)][string]$Message
    )

    $normalized = $false
    if ($Condition -is [System.Array]) {
        if ($Condition.Count -eq 1) {
            $normalized = [bool]$Condition[0]
        }
        else {
            throw "Assertion received array condition with $($Condition.Count) elements. $Message"
        }
    }
    else {
        $normalized = [bool]$Condition
    }

    if (-not $normalized) {
        throw $Message
    }
}

function Assert-HasProperty {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string]$PropertyName,
        [Parameter(Mandatory = $true)][string]$Context
    )

    if ($null -eq $Object.PSObject.Properties[$PropertyName]) {
        throw "$Context missing required field '$PropertyName'."
    }
}

function Get-LatestLaunchReportPath {
    param([Parameter(Mandatory = $true)][string]$Root)

    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        return $null
    }

    $reports = @(Get-ChildItem -LiteralPath $Root -Filter 'launch_report.json' -File -Recurse -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTimeUtc -Descending)

    if ($reports.Count -eq 0) {
        return $null
    }

    return $reports[0].FullName
}

function Read-JsonFile {
    param([Parameter(Mandatory = $true)][string]$Path)

    $raw = Get-Content -LiteralPath $Path -Raw
    return ($raw | ConvertFrom-Json)
}

function Assert-ReportSchema {
    param(
        [Parameter(Mandatory = $true)]$Report,
        [Parameter(Mandatory = $true)][int]$ExpectedWorkers,
        [Parameter(Mandatory = $true)][bool]$ExpectedDryRun,
        [Parameter(Mandatory = $true)][bool]$ExpectArtifacts,
        [Parameter(Mandatory = $true)][string]$ScenarioName
    )

    $requiredRoot = @(
        'launched_at_utc',
        'config_path',
        'config_sha256',
        'binary_path',
        'binary_sha256',
        'binary_version',
        'script_path',
        'script_sha256',
        'git_commit',
        'config_hash',
        'launcher_working_directory',
        'workers',
        'connections',
        'preset',
        'timeout_minutes',
        'dry_run',
        'timed_out',
        'launch_root',
        'runs'
    )

    foreach ($field in $requiredRoot) {
        Assert-HasProperty -Object $Report -PropertyName $field -Context "$ScenarioName report"
    }

    Assert-True -Condition ($Report.workers -eq $ExpectedWorkers) -Message "${ScenarioName}: expected workers=$ExpectedWorkers, got $($Report.workers)."
    Assert-True -Condition ([bool]$Report.dry_run -eq $ExpectedDryRun) -Message "${ScenarioName}: dry_run mismatch."
    Assert-True -Condition ([bool]$Report.timed_out -eq $false) -Message "${ScenarioName}: run timed out unexpectedly."
    Assert-True -Condition (-not [string]::IsNullOrWhiteSpace([string]$Report.launch_root)) -Message "${ScenarioName}: launch_root empty."
    Assert-True -Condition (Test-Path -LiteralPath ([string]$Report.launch_root) -PathType Container) -Message "${ScenarioName}: launch_root does not exist on disk."

    $runs = @($Report.runs)
    Assert-True -Condition ($runs.Count -eq $ExpectedWorkers) -Message "${ScenarioName}: expected $ExpectedWorkers run record(s), got $($runs.Count)."

    $requiredRun = @(
        'run',
        'pid',
        'has_exited',
        'exit_code',
        'run_dir',
        'summary_exists',
        'csv_exists',
        'full_exists'
    )

    foreach ($run in $runs) {
        foreach ($field in $requiredRun) {
            Assert-HasProperty -Object $run -PropertyName $field -Context "$ScenarioName run record"
        }

        Assert-True -Condition (-not [string]::IsNullOrWhiteSpace([string]$run.run)) -Message "${ScenarioName}: run name missing."
        Assert-True -Condition (-not [string]::IsNullOrWhiteSpace([string]$run.run_dir)) -Message "${ScenarioName}: run_dir missing."
        Assert-True -Condition (Test-Path -LiteralPath ([string]$run.run_dir) -PathType Container) -Message "${ScenarioName}: run_dir missing on disk."

        if ($ExpectedDryRun) {
            Assert-True -Condition ([bool]$run.has_exited) -Message "${ScenarioName}: dry-run record should be exited."
        }
        else {
            Assert-True -Condition ([bool]$run.has_exited) -Message "${ScenarioName}: live run did not exit."
        }

        if ($ExpectArtifacts) {
            Assert-True -Condition ([bool]$run.summary_exists) -Message "${ScenarioName}: summary artifact missing."
            Assert-True -Condition ([bool]$run.csv_exists) -Message "${ScenarioName}: csv artifact missing."
            Assert-True -Condition ([bool]$run.full_exists) -Message "${ScenarioName}: full artifact missing."
        }
        else {
            Assert-True -Condition (-not [bool]$run.summary_exists) -Message "${ScenarioName}: summary_exists should be false in dry-run."
            Assert-True -Condition (-not [bool]$run.csv_exists) -Message "${ScenarioName}: csv_exists should be false in dry-run."
            Assert-True -Condition (-not [bool]$run.full_exists) -Message "${ScenarioName}: full_exists should be false in dry-run."
        }
    }
}

function Invoke-Launcher {
    param(
        [Parameter(Mandatory = $true)][string]$Launcher,
        [Parameter(Mandatory = $true)][string]$Script,
        [Parameter(Mandatory = $true)][string]$Binary,
        [Parameter(Mandatory = $true)][string]$Output,
        [Parameter(Mandatory = $true)][int]$Workers,
        [Parameter(Mandatory = $true)][int]$Connections,
        [Parameter(Mandatory = $true)][int]$TimeoutMinutes,
        [switch]$DryRun
    )

    $args = @(
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-File',
        $Launcher,
        '-ScriptPath',
        $Script,
        '-BinaryPath',
        $Binary,
        '-OutputRoot',
        $Output,
        '-Workers',
        $Workers.ToString(),
        '-Connections',
        $Connections.ToString(),
        '-TimeoutMinutes',
        $TimeoutMinutes.ToString()
    )

    if ($DryRun) {
        $args += '-DryRun'
    }

    & powershell @args 2>&1 | ForEach-Object { Write-Host $_ }
    return [int]$LASTEXITCODE
}

try {
    $basePath = if ([string]::IsNullOrWhiteSpace($PSScriptRoot)) { (Get-Location).Path } else { $PSScriptRoot }
    $resolvedRepoRoot = Resolve-RepoPath -Path $RepoRoot -BasePath $basePath -MustExist
    $resolvedLauncher = Resolve-RepoPath -Path $LauncherPath -BasePath $resolvedRepoRoot -MustExist
    $resolvedBinary = Resolve-RepoPath -Path $BinaryPath -BasePath $resolvedRepoRoot -MustExist
    $resolvedScript = Resolve-RepoPath -Path $ScriptPath -BasePath $resolvedRepoRoot -MustExist
    $resolvedOutputRoot = Resolve-RepoPath -Path $OutputRoot -BasePath $resolvedRepoRoot

    if (Test-Path -LiteralPath $resolvedOutputRoot) {
        Remove-Item -LiteralPath $resolvedOutputRoot -Recurse -Force
    }
    New-Item -ItemType Directory -Path $resolvedOutputRoot -Force | Out-Null

    $dryOutput = Join-Path -Path $resolvedOutputRoot -ChildPath 'dry_run'
    New-Item -ItemType Directory -Path $dryOutput -Force | Out-Null

    Write-Host '[INFO] Running launcher dry-run integration check...'
    $dryExit = Invoke-Launcher -Launcher $resolvedLauncher -Script $resolvedScript -Binary $resolvedBinary -Output $dryOutput -Workers 1 -Connections 500 -TimeoutMinutes 5 -DryRun
    Assert-True -Condition ($dryExit -eq 0) -Message "Dry-run launcher exited with code $dryExit."

    $dryReportPath = Get-LatestLaunchReportPath -Root $dryOutput
    Assert-True -Condition (-not [string]::IsNullOrWhiteSpace($dryReportPath)) -Message 'Dry-run launch_report.json was not generated.'

    $dryReport = Read-JsonFile -Path $dryReportPath
    Assert-ReportSchema -Report $dryReport -ExpectedWorkers 1 -ExpectedDryRun $true -ExpectArtifacts $false -ScenarioName 'Dry-run'

    $liveOutput = Join-Path -Path $resolvedOutputRoot -ChildPath 'live_tiny'
    New-Item -ItemType Directory -Path $liveOutput -Force | Out-Null

    Write-Host '[INFO] Running launcher live tiny integration check...'
    $liveExit = Invoke-Launcher -Launcher $resolvedLauncher -Script $resolvedScript -Binary $resolvedBinary -Output $liveOutput -Workers 1 -Connections 500 -TimeoutMinutes $LiveTimeoutMinutes
    Assert-True -Condition ($liveExit -eq 0) -Message "Live launcher exited with code $liveExit."

    $liveReportPath = Get-LatestLaunchReportPath -Root $liveOutput
    Assert-True -Condition (-not [string]::IsNullOrWhiteSpace($liveReportPath)) -Message 'Live run launch_report.json was not generated.'

    $liveReport = Read-JsonFile -Path $liveReportPath
    Assert-ReportSchema -Report $liveReport -ExpectedWorkers 1 -ExpectedDryRun $false -ExpectArtifacts $true -ScenarioName 'Live tiny run'

    Write-Host "[PASS] launcher integration tests passed. Dry report: $dryReportPath"
    Write-Host "[PASS] launcher integration tests passed. Live report: $liveReportPath"
    exit 0
}
catch {
    Write-Error "[FAIL] launcher integration test failed: $($_.Exception.Message)"
    exit 1
}
