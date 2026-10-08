[CmdletBinding()]
param(
    [string]$DatasetRoot = "C:\tmp\tallow-copy-bench",
    [string]$TallowPath,
    [string]$OutputRoot,
    [int]$Runs = 1,
    [int]$Threads = 8,
    [switch]$SkipRobocopy
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-FullPath {
    param([string]$Path)
    return [System.IO.Path]::GetFullPath($Path)
}

function Resolve-Tallow {
    param([string]$ExplicitPath)

    if ($ExplicitPath) {
        if (-not (Test-Path -LiteralPath $ExplicitPath)) {
            throw "TallowPath does not exist: $ExplicitPath"
        }
        return (Resolve-FullPath $ExplicitPath)
    }

    foreach ($candidate in @("target\release\tallow.exe", "target\debug\tallow.exe", "target\release\tallow", "target\debug\tallow")) {
        if (Test-Path -LiteralPath $candidate) {
            return (Resolve-FullPath $candidate)
        }
    }

    $command = Get-Command "tallow" -ErrorAction SilentlyContinue
    if ($null -ne $command) {
        return $command.Source
    }

    return $null
}

function Get-TreeStats {
    param([string]$Path)

    $files = @(Get-ChildItem -LiteralPath $Path -File -Recurse)
    $bytes = 0L
    foreach ($file in $files) {
        $bytes += $file.Length
    }

    return [ordered]@{
        files = $files.Count
        bytes = $bytes
    }
}

function Copy-TreeContents {
    param(
        [string]$Source,
        [string]$Destination
    )

    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    Get-ChildItem -LiteralPath $Source -Force | Copy-Item -Destination $Destination -Recurse -Force
}

function Invoke-BenchmarkCommand {
    param(
        [string]$Name,
        [string]$Executable,
        [string[]]$Arguments,
        [string]$LogPath,
        [int[]]$SuccessExitCodes = @(0)
    )

    $startedAt = (Get-Date).ToUniversalTime().ToString("o")
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $output = @()
    $exitCode = $null
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = "Continue"
        $output = & $Executable @Arguments 2>&1 | ForEach-Object { $_.ToString() }
        $exitCode = $LASTEXITCODE
        if ($null -eq $exitCode) {
            $exitCode = 0
        }
    }
    catch {
        $output += $_.Exception.Message
        $exitCode = -1
    }
    finally {
        $ErrorActionPreference = $previousErrorActionPreference
        $sw.Stop()
    }

    Set-Content -LiteralPath $LogPath -Value $output -Encoding UTF8
    $succeeded = $SuccessExitCodes -contains [int]$exitCode
    return [ordered]@{
        name = $Name
        available = $true
        command = (@($Executable) + $Arguments) -join " "
        started_at = $startedAt
        duration_seconds = [Math]::Round($sw.Elapsed.TotalSeconds, 6)
        exit_code = [int]$exitCode
        success = $succeeded
        log = $LogPath
    }
}

function New-SkippedResult {
    param(
        [string]$Name,
        [string]$Reason
    )

    return [ordered]@{
        name = $Name
        available = $false
        skipped = $true
        reason = $Reason
        success = $false
    }
}

$datasetRootFull = Resolve-FullPath $DatasetRoot
$manifestPath = Join-Path $datasetRootFull "dataset-manifest.json"
if (-not (Test-Path -LiteralPath $manifestPath)) {
    throw "Dataset manifest not found at $manifestPath. Run scripts/generate_copy_benchmark_dataset.ps1 first."
}

$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if (-not $OutputRoot) {
    $OutputRoot = Join-Path $datasetRootFull "reports"
}
$outputRootFull = Resolve-FullPath $OutputRoot
New-Item -ItemType Directory -Force -Path $outputRootFull | Out-Null

$runId = Get-Date -Format "yyyyMMdd-HHmmss"
$runRoot = Join-Path $datasetRootFull (Join-Path "bench-runs" $runId)
New-Item -ItemType Directory -Force -Path $runRoot | Out-Null

$tallow = Resolve-Tallow -ExplicitPath $TallowPath
$robocopyCommand = Get-Command "robocopy.exe" -ErrorAction SilentlyContinue
$sourceMixed = [string]$manifest.source.mixed
$sourceStats = Get-TreeStats -Path $sourceMixed
$results = New-Object System.Collections.Generic.List[object]

for ($run = 1; $run -le $Runs; $run++) {
    if ($tallow) {
        $dst = Join-Path $runRoot ("run-{0:D2}\tallow-copy-mixed" -f $run)
        $log = Join-Path $runRoot ("run-{0:D2}-tallow-copy-mixed.log" -f $run)
        $result = Invoke-BenchmarkCommand -Name "tallow-copy-mixed" -Executable $tallow -Arguments @("copy", $sourceMixed, $dst) -LogPath $log
        $result["dataset_class"] = "mixed-tree-full-copy"
        $result["run"] = $run
        $result["source"] = $sourceMixed
        $result["destination"] = $dst
        $result["source_files"] = $sourceStats.files
        $result["source_bytes"] = $sourceStats.bytes
        $duration = [double]$result["duration_seconds"]
        $result["bytes_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.bytes / $duration, 2) } else { 0 }
        $result["files_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.files / $duration, 2) } else { 0 }
        $results.Add([pscustomobject]$result)

        $dst = Join-Path $runRoot ("run-{0:D2}\tallow-delta-sync-full" -f $run)
        $log = Join-Path $runRoot ("run-{0:D2}-tallow-delta-sync-full.log" -f $run)
        $result = Invoke-BenchmarkCommand -Name "tallow-delta-sync-full" -Executable $tallow -Arguments @("delta-sync", $sourceMixed, $dst, "--threads", [string]$Threads, "--quiet") -LogPath $log
        $result["dataset_class"] = "mixed-tree-full-sync"
        $result["run"] = $run
        $result["source"] = $sourceMixed
        $result["destination"] = $dst
        $result["source_files"] = $sourceStats.files
        $result["source_bytes"] = $sourceStats.bytes
        $duration = [double]$result["duration_seconds"]
        $result["bytes_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.bytes / $duration, 2) } else { 0 }
        $result["files_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.files / $duration, 2) } else { 0 }
        $results.Add([pscustomobject]$result)

        $dst = Join-Path $runRoot ("run-{0:D2}\tallow-delta-sync-noop" -f $run)
        Copy-TreeContents -Source $sourceMixed -Destination $dst
        $log = Join-Path $runRoot ("run-{0:D2}-tallow-delta-sync-noop.log" -f $run)
        $result = Invoke-BenchmarkCommand -Name "tallow-delta-sync-noop" -Executable $tallow -Arguments @("delta-sync", $sourceMixed, $dst, "--threads", [string]$Threads, "--quiet") -LogPath $log
        $result["dataset_class"] = "mixed-tree-warm-noop"
        $result["run"] = $run
        $result["source"] = $sourceMixed
        $result["destination"] = $dst
        $result["source_files"] = $sourceStats.files
        $result["source_bytes"] = $sourceStats.bytes
        $duration = [double]$result["duration_seconds"]
        $result["bytes_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.bytes / $duration, 2) } else { 0 }
        $result["files_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.files / $duration, 2) } else { 0 }
        $results.Add([pscustomobject]$result)
    }
    else {
        $results.Add([pscustomobject](New-SkippedResult -Name "tallow-copy-mixed" -Reason "tallow binary not found"))
        $results.Add([pscustomobject](New-SkippedResult -Name "tallow-delta-sync-full" -Reason "tallow binary not found"))
        $results.Add([pscustomobject](New-SkippedResult -Name "tallow-delta-sync-noop" -Reason "tallow binary not found"))
    }

    if (-not $SkipRobocopy -and $null -ne $robocopyCommand) {
        $dst = Join-Path $runRoot ("run-{0:D2}\robocopy-mixed" -f $run)
        New-Item -ItemType Directory -Force -Path $dst | Out-Null
        $log = Join-Path $runRoot ("run-{0:D2}-robocopy-mixed.log" -f $run)
        $result = Invoke-BenchmarkCommand -Name "robocopy-mixed" -Executable $robocopyCommand.Source -Arguments @($sourceMixed, $dst, "/E", "/MT:$Threads", "/NFL", "/NDL", "/NJH", "/NJS", "/NP") -LogPath $log -SuccessExitCodes @(0, 1, 2, 3, 4, 5, 6, 7)
        $result["dataset_class"] = "mixed-tree-full-copy"
        $result["run"] = $run
        $result["source"] = $sourceMixed
        $result["destination"] = $dst
        $result["source_files"] = $sourceStats.files
        $result["source_bytes"] = $sourceStats.bytes
        $duration = [double]$result["duration_seconds"]
        $result["bytes_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.bytes / $duration, 2) } else { 0 }
        $result["files_per_second"] = if ($duration -gt 0) { [Math]::Round($sourceStats.files / $duration, 2) } else { 0 }
        $results.Add([pscustomobject]$result)
    }
    else {
        $reason = if ($SkipRobocopy) { "robocopy skipped by parameter" } else { "robocopy.exe not found" }
        $results.Add([pscustomobject](New-SkippedResult -Name "robocopy-mixed" -Reason $reason))
    }
}

$report = [ordered]@{
    schema = "tallow.copy_benchmark.report.v1"
    generated_at = (Get-Date).ToUniversalTime().ToString("o")
    run_id = $runId
    dataset_root = $datasetRootFull
    output_root = $outputRootFull
    run_root = $runRoot
    tools = [ordered]@{
        tallow = $tallow
        robocopy = if ($null -ne $robocopyCommand) { $robocopyCommand.Source } else { $null }
    }
    dataset = [ordered]@{
        mixed_source = $sourceMixed
        source_files = $sourceStats.files
        source_bytes = $sourceStats.bytes
    }
    results = $results
}

$jsonPath = Join-Path $outputRootFull ("copy-benchmark-{0}.json" -f $runId)
$mdPath = Join-Path $outputRootFull ("copy-benchmark-{0}.md" -f $runId)
$report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $jsonPath -Encoding UTF8

$markdown = New-Object System.Collections.Generic.List[string]
$markdown.Add("# Tallow Copy Benchmark Report")
$markdown.Add("")
$markdown.Add("- Run ID: ``" + $runId + "``")
$markdown.Add("- Dataset root: ``" + $datasetRootFull + "``")
$markdown.Add("- Run root: ``" + $runRoot + "``")
$tallowLabel = if ($tallow) { $tallow } else { "not found" }
$robocopyLabel = if ($null -ne $robocopyCommand) { $robocopyCommand.Source } else { "not found" }
$markdown.Add("- Tallow: ``" + $tallowLabel + "``")
$markdown.Add("- Robocopy: ``" + $robocopyLabel + "``")
$markdown.Add("")
$markdown.Add("| Run | Tool | Class | Success | Seconds | Files/s | Bytes/s | Exit | Log |")
$markdown.Add("| --- | --- | --- | --- | ---: | ---: | ---: | ---: | --- |")
foreach ($result in $results) {
    $runValue = if ($result.PSObject.Properties.Name -contains "run") { $result.run } else { "" }
    $classValue = if ($result.PSObject.Properties.Name -contains "dataset_class") { $result.dataset_class } else { "skipped" }
    $seconds = if ($result.PSObject.Properties.Name -contains "duration_seconds") { $result.duration_seconds } else { "" }
    $filesPerSecond = if ($result.PSObject.Properties.Name -contains "files_per_second") { $result.files_per_second } else { "" }
    $bytesPerSecond = if ($result.PSObject.Properties.Name -contains "bytes_per_second") { $result.bytes_per_second } else { "" }
    $exit = if ($result.PSObject.Properties.Name -contains "exit_code") { $result.exit_code } else { "" }
    $logValue = if ($result.PSObject.Properties.Name -contains "log") { $result.log } else { $result.reason }
    $markdown.Add("| $runValue | $($result.name) | $classValue | $($result.success) | $seconds | $filesPerSecond | $bytesPerSecond | $exit | ``$logValue`` |")
}
$markdown.Add("")
$markdown.Add("JSON report: ``" + $jsonPath + "``")
$markdown | Set-Content -LiteralPath $mdPath -Encoding UTF8

[pscustomobject]@{
    json_report = $jsonPath
    markdown_report = $mdPath
    run_root = $runRoot
    result_count = $results.Count
}
