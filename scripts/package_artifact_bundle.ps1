[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LaunchDir,

    [string]$OutputRoot = "artifacts\\artifact_bundles",

    [string]$BundleName,

    [switch]$Compress,

    [string]$ZipPath,

    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    throw "[package_artifact_bundle] $Message"
}

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PathValue,

        [switch]$MustExist
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        Fail "A required path argument was empty."
    }

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        [System.IO.Path]::GetFullPath($PathValue)
    }
    else {
        [System.IO.Path]::GetFullPath((Join-Path -Path (Get-Location).Path -ChildPath $PathValue))
    }

    if ($MustExist -and -not (Test-Path -LiteralPath $candidate)) {
        Fail "Path not found: $candidate"
    }

    return $candidate
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    if (-not (Test-Path -LiteralPath $PathValue)) {
        New-Item -ItemType Directory -Path $PathValue -Force | Out-Null
    }
}

function Get-RelativePathSafe {
    param(
        [Parameter(Mandatory = $true)][string]$BasePath,
        [Parameter(Mandatory = $true)][string]$TargetPath
    )

    $resolvedBase = [System.IO.Path]::GetFullPath($BasePath)
    $resolvedTarget = [System.IO.Path]::GetFullPath($TargetPath)

    if (-not $resolvedBase.EndsWith([System.IO.Path]::DirectorySeparatorChar) -and
        -not $resolvedBase.EndsWith([System.IO.Path]::AltDirectorySeparatorChar)) {
        $resolvedBase = $resolvedBase + [System.IO.Path]::DirectorySeparatorChar
    }

    $baseUri = New-Object System.Uri($resolvedBase)
    $targetUri = New-Object System.Uri($resolvedTarget)
    $relativeUri = $baseUri.MakeRelativeUri($targetUri)
    $relativePath = [System.Uri]::UnescapeDataString($relativeUri.ToString())
    return $relativePath.Replace('/', [System.IO.Path]::DirectorySeparatorChar)
}

function Get-Sha256Hex {
    param([Parameter(Mandatory = $true)][string]$FilePath)
    return (Get-FileHash -LiteralPath $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Remove-DirectorySafe {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [Parameter(Mandatory = $true)][string]$SafeRoot
    )

    $resolvedTarget = Resolve-AbsolutePath -PathValue $PathValue -MustExist
    $resolvedRoot = Resolve-AbsolutePath -PathValue $SafeRoot -MustExist

    if (-not $resolvedTarget.StartsWith($resolvedRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
        Fail "Refusing recursive delete outside safe root. target='$resolvedTarget' safe_root='$resolvedRoot'"
    }

    Remove-Item -LiteralPath $resolvedTarget -Recurse -Force
}

function Get-ArtifactClass {
    param(
        [Parameter(Mandatory = $true)][string]$RelativePath,
        [Parameter(Mandatory = $true)][string]$FileName
    )

    if ($FileName -ieq "launch_report.json") { return "manifest" }
    if ($FileName -ieq "bundle_manifest.json") { return "manifest" }
    if ($FileName -ieq "artifact_manifest.json") { return "manifest" }

    if ($FileName -match "_full\.json$" -or
        $FileName -match "_full\.ndjson$" -or
        $FileName -match "_full\.combined\.ndjson$") {
        return "raw_responses"
    }

    if ($FileName -match "\.csv$" -or
        $FileName -ieq "all_runs.ndjson" -or
        ($FileName -match "\.ndjson$" -and $FileName -notmatch "_full\.ndjson$" -and $FileName -notmatch "_full\.combined\.ndjson$")) {
        return "normalized_rows"
    }

    if ($FileName -ieq "stdout.log" -or $FileName -ieq "stderr.log" -or $FileName -match "\.log$") {
        return "logs"
    }

    if ($FileName -match "_summary\.txt$" -or
        $FileName -ieq "run_metrics.json" -or
        $FileName -ieq "run_metrics.md" -or
        $FileName -ieq "output_schema_validation_report.json" -or
        $FileName -match "_benchmark_summary\.json$" -or
        $FileName -ieq "baseline_benchmark_summary.json") {
        return "metrics"
    }

    if ($RelativePath -match "^[\\/]?run_[0-9]+[\\/]") {
        return "other_run_artifact"
    }

    return "other_launch_artifact"
}

function Get-RunIdFromRelativePath {
    param([Parameter(Mandatory = $true)][string]$RelativePath)

    $match = [System.Text.RegularExpressions.Regex]::Match($RelativePath, "^run_[0-9]+")
    if ($match.Success) {
        return $match.Value
    }

    return $null
}

$resolvedLaunchDir = Resolve-AbsolutePath -PathValue $LaunchDir -MustExist
$launchItem = Get-Item -LiteralPath $resolvedLaunchDir
if (-not $launchItem.PSIsContainer) {
    Fail "LaunchDir must be a directory: $resolvedLaunchDir"
}

$resolvedOutputRoot = Resolve-AbsolutePath -PathValue $OutputRoot
Ensure-Directory -PathValue $resolvedOutputRoot

$launchId = Split-Path -Path $resolvedLaunchDir -Leaf
$stamp = (Get-Date).ToString("yyyyMMdd-HHmmss")
$effectiveBundleName = if ([string]::IsNullOrWhiteSpace($BundleName)) { "$launchId`_bundle_$stamp" } else { $BundleName.Trim() }

if ([string]::IsNullOrWhiteSpace($effectiveBundleName)) {
    Fail "BundleName resolved to empty value."
}

$bundleDir = Join-Path -Path $resolvedOutputRoot -ChildPath $effectiveBundleName

if (Test-Path -LiteralPath $bundleDir) {
    if (-not $Force) {
        Fail "Bundle directory already exists: $bundleDir. Pass -Force to overwrite."
    }
    Remove-DirectorySafe -PathValue $bundleDir -SafeRoot $resolvedOutputRoot
}

Ensure-Directory -PathValue $bundleDir

$sourceFiles = @(Get-ChildItem -LiteralPath $resolvedLaunchDir -Recurse -File | Sort-Object FullName)
if ($sourceFiles.Count -eq 0) {
    Fail "No files found under LaunchDir: $resolvedLaunchDir"
}

$generatedAtUtc = (Get-Date).ToUniversalTime().ToString("o")
$manifestPath = Join-Path -Path $bundleDir -ChildPath "bundle_manifest.json"

$files = New-Object System.Collections.Generic.List[object]
$classCounts = [ordered]@{}
$classBytes = [ordered]@{}
$runsSeen = New-Object System.Collections.Generic.HashSet[string]
$totalSourceBytes = [int64]0
$totalCopiedBytes = [int64]0

foreach ($src in $sourceFiles) {
    $relativePath = Get-RelativePathSafe -BasePath $resolvedLaunchDir -TargetPath $src.FullName
    $destinationPath = Join-Path -Path $bundleDir -ChildPath $relativePath
    $destinationDir = Split-Path -Path $destinationPath -Parent
    Ensure-Directory -PathValue $destinationDir

    Copy-Item -LiteralPath $src.FullName -Destination $destinationPath -Force

    $srcHash = Get-Sha256Hex -FilePath $src.FullName
    $dstHash = Get-Sha256Hex -FilePath $destinationPath
    if ($srcHash -ne $dstHash) {
        Fail "Hash mismatch after copy for '$relativePath'."
    }

    $artifactClass = Get-ArtifactClass -RelativePath $relativePath -FileName $src.Name
    $runId = Get-RunIdFromRelativePath -RelativePath $relativePath
    if ($null -ne $runId) {
        $null = $runsSeen.Add($runId)
    }

    if (-not $classCounts.Contains($artifactClass)) {
        $classCounts[$artifactClass] = 0
    }
    if (-not $classBytes.Contains($artifactClass)) {
        $classBytes[$artifactClass] = [int64]0
    }
    $classCounts[$artifactClass] = [int]$classCounts[$artifactClass] + 1
    $classBytes[$artifactClass] = [int64]$classBytes[$artifactClass] + [int64]$src.Length

    $totalSourceBytes += [int64]$src.Length
    $totalCopiedBytes += [int64](Get-Item -LiteralPath $destinationPath).Length

    $files.Add([ordered]@{
        relative_path = $relativePath
        run_id = $runId
        artifact_class = $artifactClass
        source = [ordered]@{
            path = $src.FullName
            size_bytes = [int64]$src.Length
            last_write_time_utc = $src.LastWriteTimeUtc.ToString("o")
            sha256 = $srcHash
        }
        bundled = [ordered]@{
            path = $destinationPath
            size_bytes = [int64](Get-Item -LiteralPath $destinationPath).Length
            sha256 = $dstHash
        }
    })
}

$launchReportPath = Join-Path -Path $resolvedLaunchDir -ChildPath "launch_report.json"
$hasLaunchReport = Test-Path -LiteralPath $launchReportPath -PathType Leaf

$manifest = [ordered]@{
    schema_version = "tallow.artifact.bundle.v1"
    generated_at_utc = $generatedAtUtc
    bundle = [ordered]@{
        bundle_name = $effectiveBundleName
        bundle_dir = $bundleDir
        manifest_path = $manifestPath
    }
    source = [ordered]@{
        launch_id = $launchId
        launch_dir = $resolvedLaunchDir
        has_launch_report = [bool]$hasLaunchReport
        launch_report_path = if ($hasLaunchReport) { $launchReportPath } else { $null }
    }
    summary = [ordered]@{
        files_total = $files.Count
        runs_detected = @($runsSeen | Sort-Object)
        classes = [ordered]@{
            counts = $classCounts
            bytes = $classBytes
        }
        bytes_source_total = $totalSourceBytes
        bytes_bundled_total = $totalCopiedBytes
    }
    compression = [ordered]@{
        enabled = $false
        zip_path = $null
        size_bytes = $null
        sha256 = $null
    }
    files = $files
}

$manifestJson = $manifest | ConvertTo-Json -Depth 100
Set-Content -LiteralPath $manifestPath -Value $manifestJson -Encoding UTF8

$zipOutPath = $null
if ($Compress) {
    $zipOutPath = if ([string]::IsNullOrWhiteSpace($ZipPath)) {
        Join-Path -Path $resolvedOutputRoot -ChildPath ("{0}.zip" -f $effectiveBundleName)
    }
    else {
        Resolve-AbsolutePath -PathValue $ZipPath
    }

    if (Test-Path -LiteralPath $zipOutPath) {
        if (-not $Force) {
            Fail "Zip output already exists: $zipOutPath. Pass -Force to overwrite."
        }
        Remove-Item -LiteralPath $zipOutPath -Force
    }

    Compress-Archive -Path $bundleDir -DestinationPath $zipOutPath -CompressionLevel Optimal -Force

    $manifest.compression.enabled = $true
    $manifest.compression.zip_path = $zipOutPath
    $manifest.compression.size_bytes = [int64](Get-Item -LiteralPath $zipOutPath).Length
    $manifest.compression.sha256 = Get-Sha256Hex -FilePath $zipOutPath

    $manifestJson = $manifest | ConvertTo-Json -Depth 100
    Set-Content -LiteralPath $manifestPath -Value $manifestJson -Encoding UTF8
}

Write-Host "[package_artifact_bundle] Source launch dir: $resolvedLaunchDir"
Write-Host "[package_artifact_bundle] Bundle dir: $bundleDir"
Write-Host "[package_artifact_bundle] Manifest: $manifestPath"
if ($Compress) {
    Write-Host "[package_artifact_bundle] Zip: $zipOutPath"
}
Write-Host "[package_artifact_bundle] Files packaged: $($files.Count)"
