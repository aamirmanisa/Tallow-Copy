[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$CompilerCommand = "",
    [string[]]$ParseFiles = @(),
    [string[]]$CompileFiles = @(),
    [int]$Iterations = 10,
    [int]$WarmupIterations = 1,
    [string]$ReportRoot = "",
    [switch]$ReleaseBuild,
    [switch]$SkipParse,
    [switch]$SkipCompile,
    [bool]$UseIsolatedCopies = $true
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ($Iterations -lt 1) {
    throw "Iterations must be at least 1."
}

if ($WarmupIterations -lt 0) {
    throw "WarmupIterations must be 0 or greater."
}

if ($SkipParse.IsPresent -and $SkipCompile.IsPresent) {
    throw "At least one workload must be enabled. Remove -SkipParse or -SkipCompile."
}

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
}
else {
    $RepoRoot = (Resolve-Path $RepoRoot).Path
}

if ([string]::IsNullOrWhiteSpace($ReportRoot)) {
    $ReportRoot = Join-Path $RepoRoot "benchmark_reports\compiler_parser"
}

function New-Timestamp {
    return [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
}

function Get-ShortHash {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Value
    )

    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($Value)
        $hashBytes = $sha256.ComputeHash($bytes)
    }
    finally {
        $sha256.Dispose()
    }

    return ([BitConverter]::ToString($hashBytes)).Replace("-", "").Substring(0, 8).ToLowerInvariant()
}

function Resolve-CompilerExecutable {
    param(
        [Parameter(Mandatory = $true)]
        [string]$RepoRootPath,
        [string]$RequestedCommand = ""
    )

    if (-not [string]::IsNullOrWhiteSpace($RequestedCommand)) {
        if (Test-Path -LiteralPath $RequestedCommand -PathType Leaf) {
            return (Resolve-Path -LiteralPath $RequestedCommand).Path
        }

        $requestedCmd = Get-Command -Name $RequestedCommand -ErrorAction SilentlyContinue
        if ($null -ne $requestedCmd) {
            return $requestedCmd.Source
        }

        throw "Compiler command not found: $RequestedCommand"
    }

    $candidates = @(
        (Join-Path $RepoRootPath "target\release\tallow.exe"),
        (Join-Path $RepoRootPath "target\debug\tallow.exe")
    )

    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }

    $pathTallow = Get-Command -Name "tallow" -ErrorAction SilentlyContinue
    if ($null -ne $pathTallow) {
        $helpLines = & $pathTallow.Source "--help" 2>&1 | ForEach-Object { $_.ToString() }
        $helpText = $helpLines -join [Environment]::NewLine
        if ($helpText -match "The Tallow programming language compiler") {
            return $pathTallow.Source
        }
    }

    throw "Could not find a Tallow compiler executable. Pass -CompilerCommand with an explicit path."
}

function Invoke-Compiler {
    param(
        [Parameter(Mandatory = $true)]
        [string]$CompilerExe,
        [Parameter(Mandatory = $true)]
        [string[]]$Arguments,
        [Parameter(Mandatory = $true)]
        [string]$WorkingDirectory
    )

    Push-Location $WorkingDirectory
    try {
        $lines = & $CompilerExe @Arguments 2>&1
        $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
    }
    finally {
        Pop-Location
    }

    $text = ""
    if ($null -ne $lines) {
        $text = ($lines | ForEach-Object { $_.ToString() }) -join [Environment]::NewLine
    }

    return [PSCustomObject]@{
        exit_code = $exitCode
        output    = $text
    }
}

function Resolve-ExistingFiles {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$Requested,
        [Parameter(Mandatory = $true)]
        [string]$RepoRootPath,
        [Parameter(Mandatory = $true)]
        [string]$Label
    )

    $resolved = New-Object System.Collections.Generic.List[string]
    foreach ($item in $Requested) {
        if ([string]::IsNullOrWhiteSpace($item)) {
            continue
        }

        $candidate = if ([System.IO.Path]::IsPathRooted($item)) {
            $item
        }
        else {
            Join-Path $RepoRootPath $item
        }

        if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            throw "$Label file not found: $candidate"
        }

        $resolved.Add((Resolve-Path -LiteralPath $candidate).Path) | Out-Null
    }

    return $resolved.ToArray()
}

function Resolve-WorkloadFiles {
    param(
        [string[]]$Requested,
        [string[]]$FallbackCandidates,
        [string]$RepoRootPath,
        [string]$Label
    )

    if ($Requested.Count -gt 0) {
        return Resolve-ExistingFiles -Requested $Requested -RepoRootPath $RepoRootPath -Label $Label
    }

    $resolved = New-Object System.Collections.Generic.List[string]
    foreach ($candidate in $FallbackCandidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            $resolved.Add((Resolve-Path -LiteralPath $candidate).Path) | Out-Null
        }
    }

    if ($resolved.Count -gt 0) {
        return $resolved.ToArray()
    }

    $fixtureRoot = Join-Path $RepoRootPath "tests\fixtures"
    if (Test-Path -LiteralPath $fixtureRoot -PathType Container) {
        $discovered = Get-ChildItem -LiteralPath $fixtureRoot -Filter *.tl -File | Select-Object -First 2
        foreach ($file in $discovered) {
            $resolved.Add($file.FullName) | Out-Null
        }
    }

    if ($resolved.Count -eq 0) {
        $examplesRoot = Join-Path $RepoRootPath "examples"
        if (Test-Path -LiteralPath $examplesRoot -PathType Container) {
            $discovered = Get-ChildItem -LiteralPath $examplesRoot -Filter *.tl -File | Select-Object -First 2
            foreach ($file in $discovered) {
                $resolved.Add($file.FullName) | Out-Null
            }
        }
    }

    if ($resolved.Count -eq 0) {
        throw "No $Label workload files found. Pass explicit files with -${Label}Files."
    }

    return $resolved.ToArray()
}

function Copy-DirectoryContents {
    param(
        [Parameter(Mandatory = $true)]
        [string]$SourceDir,
        [Parameter(Mandatory = $true)]
        [string]$DestinationDir
    )

    if (-not (Test-Path -LiteralPath $DestinationDir -PathType Container)) {
        New-Item -ItemType Directory -Path $DestinationDir -Force | Out-Null
    }

    Get-ChildItem -LiteralPath $SourceDir -Force | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination $DestinationDir -Recurse -Force
    }
}

function Build-CaseContext {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Workload,
        [Parameter(Mandatory = $true)]
        [string]$Subcommand,
        [Parameter(Mandatory = $true)]
        [string]$SourcePath,
        [Parameter(Mandatory = $true)]
        [int]$Index,
        [Parameter(Mandatory = $true)]
        [string]$WorkloadsRootPath,
        [bool]$IsolatedCopy = $true
    )

    $sourceLeaf = Split-Path -Leaf $SourcePath
    $sourceStem = [System.IO.Path]::GetFileNameWithoutExtension($sourceLeaf)
    $caseId = "{0}-{1:00}-{2}-{3}" -f $Workload, $Index, ($sourceStem -replace "[^A-Za-z0-9._-]", "_"), (Get-ShortHash -Value $SourcePath)
    $caseRoot = Join-Path $WorkloadsRootPath $caseId

    $benchmarkSourcePath = $SourcePath
    $workingDirectory = Split-Path -Parent $SourcePath
    $copyMode = "in_place"

    if ($IsolatedCopy) {
        $copyMode = "isolated_copy"
        $sourceParent = Split-Path -Parent $SourcePath
        $inputRoot = Join-Path $caseRoot "input"
        New-Item -ItemType Directory -Path $inputRoot -Force | Out-Null
        Copy-DirectoryContents -SourceDir $sourceParent -DestinationDir $inputRoot

        $benchmarkSourcePath = Join-Path $inputRoot $sourceLeaf
        if (-not (Test-Path -LiteralPath $benchmarkSourcePath -PathType Leaf)) {
            throw "Failed to prepare isolated source for case '$caseId': $benchmarkSourcePath"
        }

        $workingDirectory = $inputRoot
    }

    return [PSCustomObject]@{
        case_id                = $caseId
        workload               = $Workload
        subcommand             = $Subcommand
        original_source_path   = $SourcePath
        benchmark_source_path  = $benchmarkSourcePath
        working_directory      = $workingDirectory
        case_root              = $caseRoot
        source_copy_mode       = $copyMode
    }
}

function Get-OutputExcerpt {
    param(
        [string]$Text = "",
        [int]$MaxLines = 16,
        [int]$MaxChars = 1800
    )

    if ([string]::IsNullOrWhiteSpace($Text)) {
        return ""
    }

    $lines = $Text -split "`r?`n"
    if ($lines.Count -gt $MaxLines) {
        $lines = $lines[0..($MaxLines - 1)] + @("... (truncated)")
    }

    $excerpt = $lines -join [Environment]::NewLine
    if ($excerpt.Length -gt $MaxChars) {
        return $excerpt.Substring(0, $MaxChars) + "... (truncated)"
    }

    return $excerpt
}

function Get-Percentile {
    param(
        [Parameter(Mandatory = $true)]
        [double[]]$Values,
        [Parameter(Mandatory = $true)]
        [double]$Percentile
    )

    if ($Values.Count -eq 0) {
        return $null
    }

    $sorted = @($Values | Sort-Object)
    if ($sorted.Count -eq 1) {
        return $sorted[0]
    }

    $rank = ($Percentile / 100.0) * ($sorted.Count - 1)
    $lowerIndex = [int][Math]::Floor($rank)
    $upperIndex = [int][Math]::Ceiling($rank)
    if ($lowerIndex -eq $upperIndex) {
        return $sorted[$lowerIndex]
    }

    $weight = $rank - $lowerIndex
    return $sorted[$lowerIndex] + (($sorted[$upperIndex] - $sorted[$lowerIndex]) * $weight)
}

function Round-Stat {
    param($Value)
    if ($null -eq $Value) {
        return $null
    }

    return [Math]::Round([double]$Value, 3)
}

function Get-RunStats {
    param(
        [Parameter(Mandatory = $true)]
        [object[]]$Rows
    )

    $runCount = $Rows.Count
    if ($runCount -eq 0) {
        return [PSCustomObject]@{
            run_count     = 0
            pass_count    = 0
            fail_count    = 0
            success_rate  = 0.0
            total_ms      = $null
            min_ms        = $null
            max_ms        = $null
            mean_ms       = $null
            median_ms     = $null
            p90_ms        = $null
            p95_ms        = $null
            stddev_ms     = $null
        }
    }

    $durations = @($Rows | ForEach-Object { [double]$_.duration_ms })
    $passCount = @($Rows | Where-Object { $_.status -eq "PASS" }).Count
    $failCount = $runCount - $passCount

    $sum = 0.0
    foreach ($duration in $durations) {
        $sum += $duration
    }

    $mean = $sum / $runCount
    $varianceAccumulator = 0.0
    foreach ($duration in $durations) {
        $varianceAccumulator += [Math]::Pow($duration - $mean, 2)
    }
    $variance = $varianceAccumulator / $runCount
    $stddev = [Math]::Sqrt($variance)

    return [PSCustomObject]@{
        run_count     = $runCount
        pass_count    = $passCount
        fail_count    = $failCount
        success_rate  = Round-Stat -Value ($passCount / $runCount)
        total_ms      = Round-Stat -Value $sum
        min_ms        = Round-Stat -Value (($durations | Measure-Object -Minimum).Minimum)
        max_ms        = Round-Stat -Value (($durations | Measure-Object -Maximum).Maximum)
        mean_ms       = Round-Stat -Value $mean
        median_ms     = Round-Stat -Value (Get-Percentile -Values $durations -Percentile 50)
        p90_ms        = Round-Stat -Value (Get-Percentile -Values $durations -Percentile 90)
        p95_ms        = Round-Stat -Value (Get-Percentile -Values $durations -Percentile 95)
        stddev_ms     = Round-Stat -Value $stddev
    }
}

$compilerExe = Resolve-CompilerExecutable -RepoRootPath $RepoRoot -RequestedCommand $CompilerCommand
$helpResult = Invoke-Compiler -CompilerExe $compilerExe -Arguments @("--help") -WorkingDirectory $RepoRoot
$mainHelpText = $helpResult.output

$parseSubcommand = if ($mainHelpText -match "(?im)^\s+parse\s+") {
    "parse"
}
elseif ($mainHelpText -match "(?im)^\s+check\s+") {
    "check"
}
else {
    throw "Could not find a parse-style subcommand (parse/check) in compiler help."
}

$compileSubcommand = if ($mainHelpText -match "(?im)^\s+compile\s+") {
    "compile"
}
elseif ($mainHelpText -match "(?im)^\s+build\s+") {
    "build"
}
else {
    throw "Could not find a compile-style subcommand (compile/build) in compiler help."
}

$defaultParseFiles = @(
    (Join-Path $RepoRoot "tests\fixtures\hello.tl"),
    (Join-Path $RepoRoot "tests\fixtures\comprehensive.tl")
)

$defaultCompileFiles = @(
    (Join-Path $RepoRoot "tests\fixtures\compile_test.tl"),
    (Join-Path $RepoRoot "tests\fixtures\parity_test.tl")
)

$resolvedParseFiles = @()
if (-not $SkipParse.IsPresent) {
    $resolvedParseFiles = Resolve-WorkloadFiles -Requested $ParseFiles -FallbackCandidates $defaultParseFiles -RepoRootPath $RepoRoot -Label "Parse"
}

$resolvedCompileFiles = @()
if (-not $SkipCompile.IsPresent) {
    $resolvedCompileFiles = Resolve-WorkloadFiles -Requested $CompileFiles -FallbackCandidates $defaultCompileFiles -RepoRootPath $RepoRoot -Label "Compile"
}

$timestamp = New-Timestamp
$reportRunRoot = Join-Path $ReportRoot $timestamp
$workloadsRoot = Join-Path $reportRunRoot "workloads"
New-Item -ItemType Directory -Path $workloadsRoot -Force | Out-Null

$jsonReportPath = Join-Path $reportRunRoot "benchmark_compiler_parser_report.json"
$summaryPath = Join-Path $reportRunRoot "benchmark_compiler_parser_summary.txt"

$cases = New-Object System.Collections.Generic.List[object]
$caseIndex = 0

foreach ($source in $resolvedParseFiles) {
    $caseIndex++
    $cases.Add((Build-CaseContext -Workload "parse" -Subcommand $parseSubcommand -SourcePath $source -Index $caseIndex -WorkloadsRootPath $workloadsRoot -IsolatedCopy $UseIsolatedCopies)) | Out-Null
}

foreach ($source in $resolvedCompileFiles) {
    $caseIndex++
    $cases.Add((Build-CaseContext -Workload "compile" -Subcommand $compileSubcommand -SourcePath $source -Index $caseIndex -WorkloadsRootPath $workloadsRoot -IsolatedCopy $UseIsolatedCopies)) | Out-Null
}

if ($cases.Count -eq 0) {
    throw "No workload cases were created."
}

$iterationsPerCase = $WarmupIterations + $Iterations
$runs = New-Object System.Collections.Generic.List[object]
$runCounter = 0

foreach ($case in $cases) {
    for ($iteration = 1; $iteration -le $iterationsPerCase; $iteration++) {
        $isWarmup = $iteration -le $WarmupIterations

        $arguments = New-Object System.Collections.Generic.List[string]
        $arguments.Add($case.subcommand) | Out-Null
        if ($case.workload -eq "compile" -and $ReleaseBuild.IsPresent) {
            $arguments.Add("--release") | Out-Null
        }
        $arguments.Add($case.benchmark_source_path) | Out-Null

        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $exitCode = -1
        $outputText = ""
        try {
            $invocation = Invoke-Compiler -CompilerExe $compilerExe -Arguments $arguments.ToArray() -WorkingDirectory $case.working_directory
            $exitCode = $invocation.exit_code
            $outputText = $invocation.output
        }
        catch {
            $exitCode = -1
            $outputText = $_.Exception.Message
        }
        finally {
            $sw.Stop()
        }

        $status = if ($exitCode -eq 0) { "PASS" } else { "FAIL" }
        $runCounter++

        $runs.Add([PSCustomObject]@{
            run_id                 = "run-{0:0000}" -f $runCounter
            case_id                = $case.case_id
            workload               = $case.workload
            subcommand             = $case.subcommand
            source_file_original   = $case.original_source_path
            source_file_benchmark  = $case.benchmark_source_path
            working_directory      = $case.working_directory
            iteration              = $iteration
            is_warmup              = $isWarmup
            exit_code              = $exitCode
            status                 = $status
            duration_ms            = Round-Stat -Value $sw.Elapsed.TotalMilliseconds
            output_excerpt         = Get-OutputExcerpt -Text $outputText
        }) | Out-Null
    }
}

$measuredRuns = @($runs | Where-Object { -not $_.is_warmup })
$overallStats = Get-RunStats -Rows $measuredRuns

$byWorkload = New-Object System.Collections.Generic.List[object]
$workloadGroups = @($measuredRuns | Group-Object -Property workload)
foreach ($group in $workloadGroups) {
    $stats = Get-RunStats -Rows $group.Group
    $byWorkload.Add([PSCustomObject]@{
        workload = $group.Name
        stats    = $stats
    }) | Out-Null
}

$byCase = New-Object System.Collections.Generic.List[object]
$caseGroups = @($measuredRuns | Group-Object -Property case_id)
foreach ($group in $caseGroups) {
    $first = $group.Group | Select-Object -First 1
    $stats = Get-RunStats -Rows $group.Group
    $byCase.Add([PSCustomObject]@{
        case_id               = $first.case_id
        workload              = $first.workload
        subcommand            = $first.subcommand
        source_file_original  = $first.source_file_original
        source_file_benchmark = $first.source_file_benchmark
        stats                 = $stats
    }) | Out-Null
}

$report = [PSCustomObject]@{
    generated_utc = [DateTime]::UtcNow.ToString("o")
    report_root   = $reportRunRoot
    compiler      = [PSCustomObject]@{
        executable        = $compilerExe
        parse_subcommand  = $parseSubcommand
        compile_subcommand = $compileSubcommand
    }
    settings      = [PSCustomObject]@{
        iterations              = $Iterations
        warmup_iterations       = $WarmupIterations
        iterations_per_case     = $iterationsPerCase
        release_build           = [bool]$ReleaseBuild.IsPresent
        use_isolated_copies     = $UseIsolatedCopies
        skip_parse              = [bool]$SkipParse.IsPresent
        skip_compile            = [bool]$SkipCompile.IsPresent
    }
    workload_files = [PSCustomObject]@{
        parse_files   = $resolvedParseFiles
        compile_files = $resolvedCompileFiles
    }
    cases          = $cases
    runs           = $runs
    aggregates     = [PSCustomObject]@{
        overall     = $overallStats
        by_workload = $byWorkload
        by_case     = $byCase
    }
    artifacts      = [PSCustomObject]@{
        json_report   = $jsonReportPath
        summary_report = $summaryPath
    }
}

$report | ConvertTo-Json -Depth 18 | Set-Content -LiteralPath $jsonReportPath -Encoding UTF8

function Format-StatsLine {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Stats
    )

    $successPercent = [Math]::Round(([double]$Stats.success_rate * 100.0), 2)
    return ("runs={0} pass={1} fail={2} success={3}% mean_ms={4} median_ms={5} p95_ms={6} min_ms={7} max_ms={8} stddev_ms={9}" -f `
        $Stats.run_count, $Stats.pass_count, $Stats.fail_count, $successPercent, $Stats.mean_ms, $Stats.median_ms, $Stats.p95_ms, $Stats.min_ms, $Stats.max_ms, $Stats.stddev_ms)
}

$summaryLines = New-Object System.Collections.Generic.List[string]
$summaryLines.Add("Compiler/Parser Benchmark Summary") | Out-Null
$summaryLines.Add("generated_utc=$($report.generated_utc)") | Out-Null
$summaryLines.Add("report_root=$reportRunRoot") | Out-Null
$summaryLines.Add("compiler_executable=$compilerExe") | Out-Null
$summaryLines.Add("parse_subcommand=$parseSubcommand") | Out-Null
$summaryLines.Add("compile_subcommand=$compileSubcommand") | Out-Null
$summaryLines.Add("iterations=$Iterations") | Out-Null
$summaryLines.Add("warmup_iterations=$WarmupIterations") | Out-Null
$summaryLines.Add("release_build=$([bool]$ReleaseBuild.IsPresent)") | Out-Null
$summaryLines.Add("use_isolated_copies=$UseIsolatedCopies") | Out-Null
$summaryLines.Add("json_report=$jsonReportPath") | Out-Null
$summaryLines.Add("") | Out-Null

$summaryLines.Add("Overall (measured runs only):") | Out-Null
$summaryLines.Add("  $(Format-StatsLine -Stats $overallStats)") | Out-Null
$summaryLines.Add("") | Out-Null

$summaryLines.Add("By workload (measured runs only):") | Out-Null
foreach ($entry in ($byWorkload | Sort-Object workload)) {
    $summaryLines.Add("  $($entry.workload): $(Format-StatsLine -Stats $entry.stats)") | Out-Null
}
$summaryLines.Add("") | Out-Null

$summaryLines.Add("By case (measured runs only):") | Out-Null
foreach ($entry in ($byCase | Sort-Object workload, source_file_original)) {
    $summaryLines.Add("  $($entry.workload) | $($entry.source_file_original): $(Format-StatsLine -Stats $entry.stats)") | Out-Null
}
$summaryLines.Add("") | Out-Null

$summaryLines.Add("Interpretation hints:") | Out-Null
$summaryLines.Add("  - median_ms: typical steady-state performance.") | Out-Null
$summaryLines.Add("  - p95_ms: tail latency; spikes often indicate regressions or noisy environments.") | Out-Null
$summaryLines.Add("  - success rate below 100% means parse/compile failures occurred during the run.") | Out-Null

$summaryLines | Set-Content -LiteralPath $summaryPath -Encoding UTF8

Write-Host "Benchmark report root: $reportRunRoot"
Write-Host "JSON report: $jsonReportPath"
Write-Host "Summary report: $summaryPath"
Write-Host "Overall: $(Format-StatsLine -Stats $overallStats)"

$measuredFailures = @($measuredRuns | Where-Object { $_.status -ne "PASS" }).Count
if ($measuredFailures -gt 0) {
    Write-Host "Measured failures detected: $measuredFailures"
    exit 1
}

exit 0
