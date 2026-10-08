[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LaunchPath,

    [string]$OutputJsonPath = "",

    [switch]$FailOnViolation
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Add-Violation {
    param(
        [System.Collections.Generic.List[object]]$List,
        [string]$Code,
        [string]$Message,
        [string]$Path = ""
    )

    $List.Add([ordered]@{
        code = $Code
        message = $Message
        path = $Path
    }) | Out-Null
}

function Test-AnyFile {
    param(
        [string]$Directory,
        [string]$Pattern
    )

    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        return $false
    }

    return @(
        Get-ChildItem -LiteralPath $Directory -Filter $Pattern -File -ErrorAction SilentlyContinue
    ).Count -gt 0
}

$resolvedLaunchPath = (Resolve-Path -LiteralPath $LaunchPath).Path
$launchDir = $resolvedLaunchPath
if (Test-Path -LiteralPath $resolvedLaunchPath -PathType Leaf) {
    $launchDir = Split-Path -Parent $resolvedLaunchPath
}

$violations = New-Object System.Collections.Generic.List[object]
$launchName = Split-Path -Leaf $launchDir

if ($launchName -notmatch '^parallel\d+_\d{8}-\d{6}$') {
    Add-Violation $violations "launch_name" "Launch directory should use parallel<workers>_YYYYMMDD-HHMMSS." $launchDir
}

$reportPath = Join-Path $launchDir "launch_report.json"
if (-not (Test-Path -LiteralPath $reportPath -PathType Leaf)) {
    Add-Violation $violations "missing_launch_report" "Missing launch_report.json." $reportPath
    $report = $null
}
else {
    try {
        $report = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
    }
    catch {
        Add-Violation $violations "invalid_launch_report_json" "launch_report.json is not valid JSON: $($_.Exception.Message)" $reportPath
        $report = $null
    }
}

$requiredRootFields = @(
    "launched_at_utc",
    "binary_path",
    "binary_sha256",
    "binary_version",
    "script_path",
    "script_sha256",
    "git_commit",
    "config_hash",
    "config_sha256",
    "launcher_working_directory",
    "workers",
    "connections",
    "launch_root",
    "runs"
)

if ($null -ne $report) {
    foreach ($field in $requiredRootFields) {
        if (-not ($report.PSObject.Properties.Name -contains $field)) {
            Add-Violation $violations "missing_report_field" "launch_report.json missing required field '$field'." $reportPath
        }
    }
}

$runDirs = @(Get-ChildItem -LiteralPath $launchDir -Directory -Filter "run_*" -ErrorAction SilentlyContinue | Sort-Object Name)
if ($runDirs.Count -eq 0) {
    Add-Violation $violations "missing_run_dirs" "No run_* directories found." $launchDir
}

foreach ($runDir in $runDirs) {
    if ($runDir.Name -notmatch '^run_\d{2,}$') {
        Add-Violation $violations "run_dir_name" "Run directory should use run_01 style naming." $runDir.FullName
    }

    $stdout = Join-Path $runDir.FullName "stdout.log"
    $stderr = Join-Path $runDir.FullName "stderr.log"
    if (-not (Test-Path -LiteralPath $stdout -PathType Leaf)) {
        Add-Violation $violations "missing_stdout" "Missing stdout.log." $stdout
    }
    if (-not (Test-Path -LiteralPath $stderr -PathType Leaf)) {
        Add-Violation $violations "missing_stderr" "Missing stderr.log." $stderr
    }
    if (-not (Test-AnyFile -Directory $runDir.FullName -Pattern "*.csv")) {
        Add-Violation $violations "missing_csv" "Missing CSV artifact." $runDir.FullName
    }
    if (-not (Test-AnyFile -Directory $runDir.FullName -Pattern "*summary*.txt")) {
        Add-Violation $violations "missing_summary" "Missing summary text artifact." $runDir.FullName
    }
    if (-not (Test-AnyFile -Directory $runDir.FullName -Pattern "*full*.json")) {
        Add-Violation $violations "missing_full_json" "Missing full JSON artifact." $runDir.FullName
    }
}

$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    schema_version = "tallow.output-convention-report.v1"
    launch_dir = $launchDir
    launch_name = $launchName
    report_path = $reportPath
    run_dirs = $runDirs.Count
    passed = ($violations.Count -eq 0)
    violation_count = $violations.Count
    violations = @($violations.ToArray())
}

$json = $result | ConvertTo-Json -Depth 12
if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $launchDir "output_convention_report.json"
}

$outDir = Split-Path -Parent $OutputJsonPath
if (-not [string]::IsNullOrWhiteSpace($outDir)) {
    New-Item -ItemType Directory -Path $outDir -Force | Out-Null
}
$json | Set-Content -LiteralPath $OutputJsonPath -Encoding UTF8

Write-Host "[validate_output_convention] passed=$($result.passed) violations=$($result.violation_count) report=$OutputJsonPath"

if ($FailOnViolation -and -not $result.passed) {
    exit 1
}
