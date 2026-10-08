[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$Root = "C:\tmp\tallow-copy-bench",
    [int]$SmallFileCount = 64,
    [int]$MixedFileCount = 24,
    [long]$LargeFileBytes = 16777216,
    [long]$DeltaFileBytes = 1048576,
    [int]$Seed = 1337,
    [switch]$Clean
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-FullPath {
    param([string]$Path)
    return [System.IO.Path]::GetFullPath($Path)
}

function Assert-GeneratedRoot {
    param(
        [string]$RootPath,
        [string]$MarkerPath
    )

    if (-not (Test-Path -LiteralPath $RootPath)) {
        return
    }

    $existing = @(Get-ChildItem -LiteralPath $RootPath -Force)
    if ($existing.Count -gt 0 -and -not (Test-Path -LiteralPath $MarkerPath)) {
        throw "Refusing to write into non-empty unmarked directory: $RootPath"
    }
}

function Remove-GeneratedChild {
    param(
        [string]$RootPath,
        [string]$Name
    )

    $rootFull = Resolve-FullPath $RootPath
    $child = Join-Path $RootPath $Name
    if (-not (Test-Path -LiteralPath $child)) {
        return
    }

    $childFull = Resolve-FullPath $child
    if (-not $childFull.StartsWith($rootFull, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to remove path outside dataset root: $childFull"
    }

    Remove-Item -LiteralPath $child -Recurse -Force
}

function New-DeterministicBytes {
    param(
        [int]$Length,
        [int]$Salt
    )

    $bytes = New-Object byte[] $Length
    for ($i = 0; $i -lt $Length; $i++) {
        $bytes[$i] = [byte](($i + $Salt) % 251)
    }
    return $bytes
}

function Write-PatternFile {
    param(
        [string]$Path,
        [long]$Bytes,
        [int]$Salt
    )

    $parent = Split-Path -Parent $Path
    if ($parent) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }

    $bufferLength = [Math]::Min(1048576, [Math]::Max(1, $Bytes))
    $buffer = New-DeterministicBytes -Length ([int]$bufferLength) -Salt $Salt
    $stream = [System.IO.File]::Create($Path)
    try {
        $remaining = $Bytes
        while ($remaining -gt 0) {
            $write = [Math]::Min($buffer.Length, $remaining)
            $stream.Write($buffer, 0, [int]$write)
            $remaining -= $write
        }
    }
    finally {
        $stream.Dispose()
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

$rootFull = Resolve-FullPath $Root
$marker = Join-Path $rootFull ".tallow-copy-benchmark-dataset.json"
Assert-GeneratedRoot -RootPath $rootFull -MarkerPath $marker

if ($PSCmdlet.ShouldProcess($rootFull, "generate copy benchmark dataset")) {
    New-Item -ItemType Directory -Force -Path $rootFull | Out-Null

    if ($Clean) {
        foreach ($name in @("source", "destinations", "bench-runs", "reports", "dataset-manifest.json")) {
            Remove-GeneratedChild -RootPath $rootFull -Name $name
        }
    }

    $sourceRoot = Join-Path $rootFull "source"
    $largeRoot = Join-Path $sourceRoot "large"
    $smallRoot = Join-Path $sourceRoot "small"
    $mixedRoot = Join-Path $sourceRoot "mixed"
    $deltaRoot = Join-Path $sourceRoot "delta-bytes"
    $destRoot = Join-Path $rootFull "destinations"

    New-Item -ItemType Directory -Force -Path $largeRoot, $smallRoot, $mixedRoot, $deltaRoot, $destRoot | Out-Null

    Write-PatternFile -Path (Join-Path $largeRoot "large.bin") -Bytes $LargeFileBytes -Salt $Seed
    Write-PatternFile -Path (Join-Path $deltaRoot "delta.bin") -Bytes $DeltaFileBytes -Salt ($Seed + 17)

    for ($i = 0; $i -lt $SmallFileCount; $i++) {
        $size = 1024 + (($i * 97 + $Seed) % 3072)
        Write-PatternFile -Path (Join-Path $smallRoot ("file-{0:D5}.bin" -f $i)) -Bytes $size -Salt ($Seed + $i)
    }

    for ($i = 0; $i -lt $MixedFileCount; $i++) {
        $dir = Join-Path $mixedRoot ("group-{0:D2}\level-{1:D2}" -f ($i % 4), ($i % 3))
        $size = 512 + (($i * 4099 + $Seed) % 65536)
        Write-PatternFile -Path (Join-Path $dir ("mixed-{0:D4}.dat" -f $i)) -Bytes $size -Salt ($Seed + 1000 + $i)
    }

    $noopDest = Join-Path $destRoot "noop-mixed"
    $changedFilesDest = Join-Path $destRoot "changed-files-mixed"
    $changedBytesDest = Join-Path $destRoot "changed-bytes"
    Copy-TreeContents -Source $mixedRoot -Destination $noopDest
    Copy-TreeContents -Source $mixedRoot -Destination $changedFilesDest
    Copy-TreeContents -Source $deltaRoot -Destination $changedBytesDest

    $changeCount = [Math]::Max(1, [Math]::Ceiling($MixedFileCount * 0.01))
    for ($i = 0; $i -lt $changeCount; $i++) {
        $changedPath = Get-ChildItem -LiteralPath $changedFilesDest -File -Recurse | Sort-Object FullName | Select-Object -Skip $i -First 1
        if ($null -ne $changedPath) {
            Add-Content -LiteralPath $changedPath.FullName -Value "changed-file-$i"
        }
    }

    $deltaDestFile = Join-Path $changedBytesDest "delta.bin"
    $stream = [System.IO.File]::Open($deltaDestFile, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Write)
    try {
        $stream.Seek([Math]::Min(4096, [Math]::Max(0, $DeltaFileBytes - 4)), [System.IO.SeekOrigin]::Begin) | Out-Null
        $stream.Write((New-DeterministicBytes -Length 4 -Salt ($Seed + 9000)), 0, 4)
    }
    finally {
        $stream.Dispose()
    }

    $generatedAt = (Get-Date).ToUniversalTime().ToString("o")
    $manifest = [ordered]@{
        schema = "tallow.copy_benchmark.dataset.v1"
        generated_at = $generatedAt
        root = $rootFull
        seed = $Seed
        source = [ordered]@{
            large = $largeRoot
            small = $smallRoot
            mixed = $mixedRoot
            delta_bytes = $deltaRoot
        }
        destinations = [ordered]@{
            noop_mixed = $noopDest
            changed_files_mixed = $changedFilesDest
            changed_bytes = $changedBytesDest
        }
        parameters = [ordered]@{
            large_file_bytes = $LargeFileBytes
            delta_file_bytes = $DeltaFileBytes
            small_file_count = $SmallFileCount
            mixed_file_count = $MixedFileCount
            changed_file_count = $changeCount
        }
    }

    $json = $manifest | ConvertTo-Json -Depth 8
    Set-Content -LiteralPath (Join-Path $rootFull "dataset-manifest.json") -Value $json -Encoding UTF8
    Set-Content -LiteralPath $marker -Value $json -Encoding UTF8
    $json
}
