[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputPath,

    [string]$FullJsonPattern = '*_full.json',

    [switch]$PerRun,

    [switch]$Combined,

    [string]$PerRunOutputDir,

    [string]$CombinedOutputPath,

    [switch]$Force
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

function Resolve-NullableAbsolutePath {
    param(
        [string]$Path,
        [Parameter(Mandatory = $true)][string]$BaseDir
    )

    if ([string]::IsNullOrWhiteSpace($Path)) {
        return $null
    }

    return (Resolve-AbsolutePath -Path $Path -BaseDir $BaseDir)
}

function New-Utf8Writer {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [switch]$Overwrite
    )

    $parent = Split-Path -Path $Path -Parent
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }

    if ((Test-Path -LiteralPath $Path) -and -not $Overwrite) {
        throw "Output file already exists. Re-run with -Force to overwrite: $Path"
    }

    $encoding = [System.Text.UTF8Encoding]::new($false)
    $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write, [System.IO.FileShare]::Read)
    return [System.IO.StreamWriter]::new($stream, $encoding)
}

function Get-RunIdFromRunEntry {
    param(
        [Parameter(Mandatory = $true)]$RunEntry,
        [Parameter(Mandatory = $true)][int]$FallbackIndex
    )

    $runIdProperty = $RunEntry.PSObject.Properties['run_id']
    if ($null -ne $runIdProperty -and -not [string]::IsNullOrWhiteSpace("$($runIdProperty.Value)")) {
        return "$($runIdProperty.Value)"
    }

    $runProperty = $RunEntry.PSObject.Properties['run']
    if ($null -ne $runProperty -and -not [string]::IsNullOrWhiteSpace("$($runProperty.Value)")) {
        $runValue = "$($runProperty.Value)"
        if ($runValue -match '^run_[0-9]+$') {
            return $runValue
        }
        if ($runValue -match '^[0-9]+$') {
            return ('run_{0}' -f ([int]$runValue).ToString('D2'))
        }
        return $runValue
    }

    return ('run_{0}' -f $FallbackIndex.ToString('D2'))
}

function Get-RunSortKey {
    param([string]$RunId, [int]$FallbackIndex)

    if (-not [string]::IsNullOrWhiteSpace($RunId) -and $RunId -match '^run_([0-9]+)$') {
        return [int]$Matches[1]
    }

    return $FallbackIndex
}

function Get-FullJsonFiles {
    param(
        [Parameter(Mandatory = $true)][string]$InputAbsolutePath,
        [Parameter(Mandatory = $true)][string]$Pattern
    )

    $item = Get-Item -LiteralPath $InputAbsolutePath -ErrorAction Stop
    if ($item -is [System.IO.FileInfo]) {
        return @($item.FullName)
    }

    $launchReportPath = Join-Path -Path $InputAbsolutePath -ChildPath 'launch_report.json'
    $ordered = @()
    $seen = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)

    if (Test-Path -LiteralPath $launchReportPath) {
        try {
            $report = Get-Content -LiteralPath $launchReportPath -Raw | ConvertFrom-Json
            $runs = @($report.runs)
            if ($runs.Count -gt 0) {
                $indexedRuns = @()
                for ($i = 0; $i -lt $runs.Count; $i++) {
                    $run = $runs[$i]
                    $runId = Get-RunIdFromRunEntry -RunEntry $run -FallbackIndex ($i + 1)
                    $runDirValue = $run.PSObject.Properties['run_dir']
                    if ($null -eq $runDirValue -or [string]::IsNullOrWhiteSpace("$($runDirValue.Value)")) {
                        continue
                    }

                    $runDirPath = "$($runDirValue.Value)"
                    if (-not [System.IO.Path]::IsPathRooted($runDirPath)) {
                        $runDirPath = Join-Path -Path $InputAbsolutePath -ChildPath $runDirPath
                    }
                    $runDirPath = [System.IO.Path]::GetFullPath($runDirPath)

                    $indexedRuns += [pscustomobject]@{
                        run_id   = $runId
                        run_dir  = $runDirPath
                        sort_key = Get-RunSortKey -RunId $runId -FallbackIndex ($i + 1)
                    }
                }

                foreach ($run in ($indexedRuns | Sort-Object -Property sort_key, run_id)) {
                    if (-not (Test-Path -LiteralPath $run.run_dir)) {
                        continue
                    }

                    $files = Get-ChildItem -LiteralPath $run.run_dir -File -Filter $Pattern -ErrorAction SilentlyContinue |
                        Sort-Object -Property Name, FullName
                    foreach ($file in $files) {
                        if ($seen.Add($file.FullName)) {
                            $ordered += $file.FullName
                        }
                    }
                }
            }
        }
        catch {
            Write-WarnMsg "Failed to parse launch_report.json; falling back to directory scan. $($_.Exception.Message)"
        }
    }

    $fallbackFiles = Get-ChildItem -LiteralPath $InputAbsolutePath -Recurse -File -Filter $Pattern -ErrorAction SilentlyContinue |
        Sort-Object -Property FullName
    foreach ($file in $fallbackFiles) {
        if ($seen.Add($file.FullName)) {
            $ordered += $file.FullName
        }
    }

    return $ordered
}

function Get-StringValue {
    param($Value)

    if ($null -eq $Value) {
        return $null
    }
    return "$Value"
}

function Get-NdjsonRowsForRun {
    param(
        [Parameter(Mandatory = $true)][string]$FullJsonPath,
        [Parameter(Mandatory = $true)][string]$LaunchId,
        [Parameter(Mandatory = $true)][string]$RunId,
        [Parameter(Mandatory = $true)][int]$RunIndex,
        [Parameter(Mandatory = $true)][string]$ExportedAtUtc
    )

    $raw = Get-Content -LiteralPath $FullJsonPath -Raw
    $full = $raw | ConvertFrom-Json

    $rows = @($full.rows)
    $targetUrls = @($full.target_urls)
    $fullHash = (Get-FileHash -LiteralPath $FullJsonPath -Algorithm SHA256).Hash.ToLowerInvariant()

    $result = @()
    for ($rowIndex = 0; $rowIndex -lt $rows.Count; $rowIndex++) {
        $row = $rows[$rowIndex]
        $record = [ordered]@{
            schema_version   = 'tallow.ndjson.row.v1'
            exported_at_utc  = $ExportedAtUtc
            launch_id        = $LaunchId
            run_id           = $RunId
            run_index        = $RunIndex
            full_json_path   = $FullJsonPath
            full_json_sha256 = $fullHash
            captured_at      = Get-StringValue -Value $full.captured_at
            target_count     = $targetUrls.Count
            source_row_index = $rowIndex
            wave             = Get-StringValue -Value $row.wave
            url              = Get-StringValue -Value $row.url
            status           = if ($null -eq $row.status) { $null } else { [int]$row.status }
            body             = Get-StringValue -Value $row.body
            body_len         = if ($null -eq $row.body_len) { $null } else { [int]$row.body_len }
            is_json          = if ($null -eq $row.is_json) { $null } else { [bool]$row.is_json }
            is_graphql       = if ($null -eq $row.is_graphql) { $null } else { [bool]$row.is_graphql }
            auth_blocked     = if ($null -eq $row.auth_blocked) { $null } else { [bool]$row.auth_blocked }
            rate_limited     = if ($null -eq $row.rate_limited) { $null } else { [bool]$row.rate_limited }
            retryable        = if ($null -eq $row.retryable) { $null } else { [bool]$row.retryable }
            error_kind       = Get-StringValue -Value $row.error_kind
            l1_concurrency   = if ($null -eq $full.l1_concurrency) { $null } else { [int]$full.l1_concurrency }
            l2_concurrency   = if ($null -eq $full.l2_concurrency) { $null } else { [int]$full.l2_concurrency }
            l3_concurrency   = if ($null -eq $full.l3_concurrency) { $null } else { [int]$full.l3_concurrency }
        }

        $result += [pscustomobject]$record
    }

    return $result
}

$repoRoot = Resolve-AbsolutePath -Path '..' -BaseDir $PSScriptRoot -MustExist
$inputAbsolutePath = Resolve-AbsolutePath -Path $InputPath -BaseDir $repoRoot -MustExist
$perRunOutputDirAbsolute = Resolve-NullableAbsolutePath -Path $PerRunOutputDir -BaseDir $repoRoot
$combinedOutputAbsolute = Resolve-NullableAbsolutePath -Path $CombinedOutputPath -BaseDir $repoRoot

$exportPerRun = $PerRun.IsPresent
$exportCombined = $Combined.IsPresent
if (-not $exportPerRun -and -not $exportCombined) {
    $exportPerRun = $true
    $exportCombined = $true
}

$files = @(Get-FullJsonFiles -InputAbsolutePath $inputAbsolutePath -Pattern $FullJsonPattern)
if ($files.Count -eq 0) {
    throw "No input files found with pattern '$FullJsonPattern' under: $inputAbsolutePath"
}

$launchId = Split-Path -Path $inputAbsolutePath -Leaf
if ((Get-Item -LiteralPath $inputAbsolutePath) -is [System.IO.FileInfo]) {
    $parentDir = Split-Path -Path $inputAbsolutePath -Parent
    $parentLeaf = Split-Path -Path $parentDir -Leaf
    if ($parentLeaf -match '^run_[0-9]+$') {
        $launchId = Split-Path -Path (Split-Path -Path $parentDir -Parent) -Leaf
    }
    else {
        $launchId = $parentLeaf
    }
}
if ([string]::IsNullOrWhiteSpace($launchId)) {
    $launchId = 'unknown_launch'
}

$exportedAtUtc = (Get-Date).ToUniversalTime().ToString('o')

if ($exportCombined -and [string]::IsNullOrWhiteSpace($combinedOutputAbsolute)) {
    if ((Get-Item -LiteralPath $inputAbsolutePath) -is [System.IO.FileInfo]) {
        $fileName = [System.IO.Path]::GetFileNameWithoutExtension($inputAbsolutePath)
        $parentDir = Split-Path -Path $inputAbsolutePath -Parent
        $combinedOutputAbsolute = Join-Path -Path $parentDir -ChildPath ($fileName + '.combined.ndjson')
    }
    else {
        $combinedOutputAbsolute = Join-Path -Path $inputAbsolutePath -ChildPath 'combined_runs.ndjson'
    }
}

$combinedWriter = $null
$combinedLineCount = 0
$perRunOutputs = @()
$totalLines = 0

try {
    if ($exportCombined) {
        $combinedWriter = New-Utf8Writer -Path $combinedOutputAbsolute -Overwrite:$Force
        Write-Info "Combined output: $combinedOutputAbsolute"
    }

    for ($fileIndex = 0; $fileIndex -lt $files.Count; $fileIndex++) {
        $fullPath = $files[$fileIndex]
        $runDir = Split-Path -Path $fullPath -Parent
        $runId = Split-Path -Path $runDir -Leaf
        $runIndex = $fileIndex + 1

        $rows = Get-NdjsonRowsForRun -FullJsonPath $fullPath -LaunchId $launchId -RunId $runId -RunIndex $runIndex -ExportedAtUtc $exportedAtUtc

        $perRunPath = $null
        $perRunWriter = $null
        $perRunCount = 0
        try {
            if ($exportPerRun) {
                $baseName = [System.IO.Path]::GetFileNameWithoutExtension($fullPath)
                if ($perRunOutputDirAbsolute) {
                    $perRunPath = Join-Path -Path (Join-Path -Path $perRunOutputDirAbsolute -ChildPath $runId) -ChildPath ($baseName + '.ndjson')
                }
                else {
                    $perRunPath = Join-Path -Path $runDir -ChildPath ($baseName + '.ndjson')
                }
                $perRunWriter = New-Utf8Writer -Path $perRunPath -Overwrite:$Force
            }

            foreach ($row in $rows) {
                $line = $row | ConvertTo-Json -Compress -Depth 16

                if ($exportPerRun) {
                    $perRunWriter.WriteLine($line)
                    $perRunCount++
                }

                if ($exportCombined) {
                    $combinedWriter.WriteLine($line)
                    $combinedLineCount++
                }

                $totalLines++
            }
        }
        finally {
            if ($null -ne $perRunWriter) {
                $perRunWriter.Dispose()
            }
        }

        if ($exportPerRun) {
            $perRunOutputs += [pscustomobject]@{
                source_full_json = $fullPath
                ndjson_path      = $perRunPath
                rows_written     = $perRunCount
            }
            Write-Info "Per-run output: $perRunPath ($perRunCount rows)"
        }
    }
}
finally {
    if ($null -ne $combinedWriter) {
        $combinedWriter.Dispose()
    }
}

$summary = [ordered]@{
    input_path = $inputAbsolutePath
    files_processed = $files.Count
    rows_written_total = $totalLines
    export_per_run = $exportPerRun
    export_combined = $exportCombined
    per_run_outputs = $perRunOutputs
    combined_output_path = $combinedOutputAbsolute
    combined_rows_written = $combinedLineCount
}

Write-Info "Processed files: $($files.Count)"
Write-Info "Total NDJSON rows: $totalLines"
if ($exportCombined) {
    Write-Info "Combined rows written: $combinedLineCount"
}

$summary | ConvertTo-Json -Depth 12
