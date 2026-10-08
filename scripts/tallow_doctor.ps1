[CmdletBinding()]
param(
    [string]$BinaryPath = ".tallow-bin\tallow.exe",
    [string]$ScriptPath = "scripts\tallow_max_scraper_graphql_json_parallel_v2.tl",
    [string]$OutputJsonPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-FromRoot {
    param(
        [string]$Path,
        [string]$Root
    )

    if ([System.IO.Path]::IsPathRooted($Path)) {
        return [System.IO.Path]::GetFullPath($Path)
    }
    return [System.IO.Path]::GetFullPath((Join-Path $Root $Path))
}

function Get-UniqueExistingDirectories {
    param(
        [string[]]$Paths
    )

    $seen = @{}
    $result = New-Object System.Collections.Generic.List[string]
    foreach ($path in $Paths) {
        if ([string]::IsNullOrWhiteSpace($path)) {
            continue
        }

        $expanded = [Environment]::ExpandEnvironmentVariables($path.Trim('"'))
        try {
            if (-not (Test-Path -LiteralPath $expanded -PathType Container)) {
                continue
            }
            $fullPath = [System.IO.Path]::GetFullPath($expanded)
        }
        catch {
            continue
        }

        $key = $fullPath.ToLowerInvariant()
        if (-not $seen.ContainsKey($key)) {
            $seen[$key] = $true
            $result.Add($fullPath) | Out-Null
        }
    }

    return @($result.ToArray())
}

function Get-PathDirectories {
    if ([string]::IsNullOrWhiteSpace($env:Path)) {
        return @()
    }

    return Get-UniqueExistingDirectories -Paths ($env:Path -split ';')
}

function Find-FirstExistingPath {
    param(
        [string[]]$Paths
    )

    foreach ($path in $Paths) {
        if ([string]::IsNullOrWhiteSpace($path)) {
            continue
        }
        $expanded = [Environment]::ExpandEnvironmentVariables($path)
        if (Test-Path -LiteralPath $expanded -PathType Leaf) {
            return [System.IO.Path]::GetFullPath($expanded)
        }
    }

    return $null
}

function Find-RuntimeDll {
    param(
        [string]$DllName,
        [string]$BinaryDirectory
    )

    $searchDirs = New-Object System.Collections.Generic.List[string]
    if (-not [string]::IsNullOrWhiteSpace($BinaryDirectory)) {
        $searchDirs.Add($BinaryDirectory) | Out-Null
    }
    if (-not [string]::IsNullOrWhiteSpace([Environment]::SystemDirectory)) {
        $searchDirs.Add([Environment]::SystemDirectory) | Out-Null
    }
    if (-not [string]::IsNullOrWhiteSpace($env:windir)) {
        $searchDirs.Add((Join-Path $env:windir "SysWOW64")) | Out-Null
        $searchDirs.Add($env:windir) | Out-Null
    }
    foreach ($dir in (Get-PathDirectories)) {
        $searchDirs.Add($dir) | Out-Null
    }

    foreach ($dir in (Get-UniqueExistingDirectories -Paths $searchDirs.ToArray())) {
        $candidate = Join-Path $dir $DllName
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return [System.IO.Path]::GetFullPath($candidate)
        }
    }

    return $null
}

function ConvertFrom-PeRvaToFileOffset {
    param(
        [uint32]$Rva,
        [object[]]$Sections,
        [Int64]$FileLength
    )

    foreach ($section in $Sections) {
        $start = [uint64]$section.VirtualAddress
        $span = [uint64]$section.VirtualSize
        if ([uint64]$section.SizeOfRawData -gt $span) {
            $span = [uint64]$section.SizeOfRawData
        }

        if ($span -eq 0) {
            continue
        }

        $rva64 = [uint64]$Rva
        if ($rva64 -ge $start -and $rva64 -lt ($start + $span)) {
            $offset = [uint64]$section.PointerToRawData + ($rva64 - $start)
            if ($offset -lt [uint64]$FileLength) {
                return [int64]$offset
            }
        }
    }

    if ([uint64]$Rva -lt [uint64]$FileLength) {
        return [int64]$Rva
    }

    throw "RVA 0x$($Rva.ToString('X8')) does not map to a file offset."
}

function Read-AsciiNullTerminatedString {
    param(
        [System.IO.BinaryReader]$Reader,
        [Int64]$Offset,
        [int]$MaxLength = 512
    )

    $stream = $Reader.BaseStream
    if ($Offset -lt 0 -or $Offset -ge $stream.Length) {
        throw "String offset $Offset is outside the file."
    }

    $stream.Seek($Offset, [System.IO.SeekOrigin]::Begin) | Out-Null
    $bytes = New-Object System.Collections.Generic.List[byte]
    for ($i = 0; $i -lt $MaxLength -and $stream.Position -lt $stream.Length; $i++) {
        $byte = $Reader.ReadByte()
        if ($byte -eq 0) {
            break
        }
        $bytes.Add($byte) | Out-Null
    }

    return [System.Text.Encoding]::ASCII.GetString($bytes.ToArray())
}

function Get-PeImportedDllNames {
    param(
        [string]$Path
    )

    $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
    try {
        $reader = New-Object System.IO.BinaryReader($stream)

        if ($reader.ReadUInt16() -ne 0x5A4D) {
            throw "Missing MZ header."
        }

        $stream.Seek(0x3C, [System.IO.SeekOrigin]::Begin) | Out-Null
        $peOffset = [int64]$reader.ReadUInt32()
        if ($peOffset -lt 0 -or $peOffset + 24 -gt $stream.Length) {
            throw "PE header offset is outside the file."
        }

        $stream.Seek($peOffset, [System.IO.SeekOrigin]::Begin) | Out-Null
        if ($reader.ReadUInt32() -ne 0x00004550) {
            throw "Missing PE signature."
        }

        $reader.ReadUInt16() | Out-Null
        $sectionCount = [int]$reader.ReadUInt16()
        $stream.Seek(12, [System.IO.SeekOrigin]::Current) | Out-Null
        $optionalHeaderSize = [int]$reader.ReadUInt16()
        $reader.ReadUInt16() | Out-Null

        $optionalHeaderStart = $stream.Position
        if ($optionalHeaderStart + $optionalHeaderSize -gt $stream.Length) {
            throw "Optional header extends beyond the file."
        }

        $magic = $reader.ReadUInt16()
        if ($magic -eq 0x10B) {
            $dataDirectoryOffset = $optionalHeaderStart + 96
        }
        elseif ($magic -eq 0x20B) {
            $dataDirectoryOffset = $optionalHeaderStart + 112
        }
        else {
            throw ("Unsupported PE optional header magic 0x{0:X4}." -f $magic)
        }

        $sections = New-Object System.Collections.Generic.List[object]
        $stream.Seek($optionalHeaderStart + $optionalHeaderSize, [System.IO.SeekOrigin]::Begin) | Out-Null
        for ($i = 0; $i -lt $sectionCount; $i++) {
            if ($stream.Position + 40 -gt $stream.Length) {
                throw "Section table extends beyond the file."
            }

            $reader.ReadBytes(8) | Out-Null
            $virtualSize = $reader.ReadUInt32()
            $virtualAddress = $reader.ReadUInt32()
            $sizeOfRawData = $reader.ReadUInt32()
            $pointerToRawData = $reader.ReadUInt32()
            $stream.Seek(16, [System.IO.SeekOrigin]::Current) | Out-Null

            $sections.Add([pscustomobject]@{
                VirtualSize = $virtualSize
                VirtualAddress = $virtualAddress
                SizeOfRawData = $sizeOfRawData
                PointerToRawData = $pointerToRawData
            }) | Out-Null
        }

        $importDirectoryOffset = $dataDirectoryOffset + 8
        if ($importDirectoryOffset + 8 -gt ($optionalHeaderStart + $optionalHeaderSize)) {
            return @()
        }

        $stream.Seek($importDirectoryOffset, [System.IO.SeekOrigin]::Begin) | Out-Null
        $importRva = $reader.ReadUInt32()
        $reader.ReadUInt32() | Out-Null
        if ($importRva -eq 0) {
            return @()
        }

        $descriptorOffset = ConvertFrom-PeRvaToFileOffset -Rva $importRva -Sections $sections.ToArray() -FileLength $stream.Length
        $imports = New-Object System.Collections.Generic.List[string]
        for ($i = 0; $i -lt 512; $i++) {
            $currentDescriptorOffset = $descriptorOffset + ($i * 20)
            if ($currentDescriptorOffset + 20 -gt $stream.Length) {
                throw "Import descriptor table extends beyond the file."
            }

            $stream.Seek($currentDescriptorOffset, [System.IO.SeekOrigin]::Begin) | Out-Null
            $originalFirstThunk = $reader.ReadUInt32()
            $timeDateStamp = $reader.ReadUInt32()
            $forwarderChain = $reader.ReadUInt32()
            $nameRva = $reader.ReadUInt32()
            $firstThunk = $reader.ReadUInt32()

            if ($originalFirstThunk -eq 0 -and $timeDateStamp -eq 0 -and $forwarderChain -eq 0 -and $nameRva -eq 0 -and $firstThunk -eq 0) {
                break
            }

            if ($nameRva -eq 0) {
                continue
            }

            $nameOffset = ConvertFrom-PeRvaToFileOffset -Rva $nameRva -Sections $sections.ToArray() -FileLength $stream.Length
            $name = Read-AsciiNullTerminatedString -Reader $reader -Offset $nameOffset
            if (-not [string]::IsNullOrWhiteSpace($name)) {
                $imports.Add($name) | Out-Null
            }
        }

        return @($imports.ToArray() | Sort-Object -Unique)
    }
    finally {
        $stream.Dispose()
    }
}

function Format-ExitCode {
    param(
        $ExitCode
    )

    if ($null -eq $ExitCode) {
        return "unknown"
    }

    try {
        $signed = [int32]$ExitCode
        $unsigned = [BitConverter]::ToUInt32([BitConverter]::GetBytes($signed), 0)
        return ("{0} (0x{1:X8})" -f $signed, $unsigned)
    }
    catch {
        return [string]$ExitCode
    }
}

function Get-CommandSource {
    param(
        [string]$Name
    )

    $cmd = Get-Command $Name -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $cmd) {
        return $null
    }
    if (-not [string]::IsNullOrWhiteSpace($cmd.Source)) {
        return $cmd.Source
    }
    if (-not [string]::IsNullOrWhiteSpace($cmd.Definition)) {
        return $cmd.Definition
    }

    return $cmd.Name
}

function Test-ToolCommand {
    param(
        [string]$Name
    )

    $cmd = Get-Command $Name -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $cmd) {
        return [ordered]@{
            found = $false
            usable = $false
            source = ""
            message = "Missing tool on PATH."
        }
    }

    $source = if (-not [string]::IsNullOrWhiteSpace($cmd.Source)) {
        $cmd.Source
    }
    elseif (-not [string]::IsNullOrWhiteSpace($cmd.Definition)) {
        $cmd.Definition
    }
    else {
        $cmd.Name
    }

    try {
        if ($Name -eq "powershell") {
            $output = & $source -NoProfile -Command '$PSVersionTable.PSVersion.ToString()' 2>&1
        }
        elseif ($Name -in @("cl", "link")) {
            $output = & $source 2>&1
        }
        else {
            $output = & $source --version 2>&1
        }
        $exitCode = $LASTEXITCODE
        $text = ($output | Out-String).Trim()
        if ($exitCode -eq 0 -or $Name -in @("cl", "link")) {
            return [ordered]@{
                found = $true
                usable = $true
                source = $source
                message = if ([string]::IsNullOrWhiteSpace($text)) { "Found and executed: $source" } else { "Found and executed: $source; $text" }
            }
        }

        return [ordered]@{
            found = $true
            usable = $false
            source = $source
            message = "Found but version probe failed with exit $(Format-ExitCode $exitCode): $text"
        }
    }
    catch {
        return [ordered]@{
            found = $true
            usable = $false
            source = $source
            message = "Found but could not execute: $($_.Exception.Message)"
        }
    }
}

function Get-DefaultBrowserSummary {
    $userChoicePath = "Registry::HKEY_CURRENT_USER\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice"
    try {
        $userChoice = Get-ItemProperty -LiteralPath $userChoicePath -ErrorAction Stop
        $progId = $userChoice.ProgId
        if ([string]::IsNullOrWhiteSpace($progId)) {
            return $null
        }

        $commandPath = "Registry::HKEY_CLASSES_ROOT\$progId\shell\open\command"
        $command = ""
        try {
            $commandItem = Get-ItemProperty -LiteralPath $commandPath -ErrorAction Stop
            $command = $commandItem.'(default)'
        }
        catch {
            $command = "open command not found"
        }

        if ([string]::IsNullOrWhiteSpace($command)) {
            $command = "open command not found"
        }

        return "ProgId=$progId; command=$command"
    }
    catch {
        return $null
    }
}

function Get-TallowBrowserCachePaths {
    $paths = New-Object System.Collections.Generic.List[string]
    $localAppData = [Environment]::GetFolderPath("LocalApplicationData")
    if (-not [string]::IsNullOrWhiteSpace($localAppData)) {
        $paths.Add((Join-Path $localAppData "tallow\browsers")) | Out-Null
    }
    if (-not [string]::IsNullOrWhiteSpace($env:USERPROFILE)) {
        $paths.Add((Join-Path $env:USERPROFILE ".tallow\browsers")) | Out-Null
    }

    return @($paths.ToArray())
}

$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$resolvedBinary = Resolve-FromRoot -Path $BinaryPath -Root $repoRoot
$resolvedScript = Resolve-FromRoot -Path $ScriptPath -Root $repoRoot
$artifactRoot = Join-Path $repoRoot "artifacts\doctor"
New-Item -ItemType Directory -Path $artifactRoot -Force | Out-Null

$checks = New-Object System.Collections.Generic.List[object]
function Add-Check {
    param(
        [string]$Name,
        [bool]$Passed,
        [string]$Message,
        [string]$Path = "",
        [ValidateSet("error", "warning", "info")]
        [string]$Severity = "warning"
    )

    $checks.Add([ordered]@{
        name = $Name
        passed = $Passed
        severity = $Severity
        message = $Message
        path = $Path
    }) | Out-Null
}

$binaryExists = Test-Path -LiteralPath $resolvedBinary -PathType Leaf
Add-Check "binary_exists" $binaryExists $(if ($binaryExists) { "Binary found." } else { "Binary missing." }) $resolvedBinary "error"

$scriptExists = Test-Path -LiteralPath $resolvedScript -PathType Leaf
Add-Check "script_exists" $scriptExists $(if ($scriptExists) { "Script found." } else { "Script missing." }) $resolvedScript "error"

$binaryVersion = $null
$binaryHash = $null
if ($binaryExists) {
    try {
        $binaryVersionOutput = & $resolvedBinary --version 2>&1
        $binaryLaunchExitCode = $LASTEXITCODE
        $binaryVersion = ($binaryVersionOutput | Out-String).Trim()
        Add-Check "binary_version" (-not [string]::IsNullOrWhiteSpace($binaryVersion)) $binaryVersion $resolvedBinary
        Add-Check "binary_launch_exit_code" ($binaryLaunchExitCode -eq 0) ("Binary --version exit code {0}." -f (Format-ExitCode $binaryLaunchExitCode)) $resolvedBinary "error"
    }
    catch {
        Add-Check "binary_version" $false "Failed to read binary version: $($_.Exception.Message)" $resolvedBinary
        Add-Check "binary_launch_exit_code" $false "Failed to launch binary: $($_.Exception.Message)" $resolvedBinary "error"
    }

    try {
        $binaryHash = (Get-FileHash -LiteralPath $resolvedBinary -Algorithm SHA256).Hash.ToLowerInvariant()
        Add-Check "binary_hash" $true $binaryHash $resolvedBinary
    }
    catch {
        Add-Check "binary_hash" $false "Failed to hash binary: $($_.Exception.Message)" $resolvedBinary
    }
}

$psOk = $PSVersionTable.PSVersion.Major -ge 5
Add-Check "powershell_version" $psOk "$($PSVersionTable.PSVersion)" "" "error"

try {
    $effectiveExecutionPolicy = Get-ExecutionPolicy
    $executionPolicyList = Get-ExecutionPolicy -List | ForEach-Object { "$($_.Scope)=$($_.ExecutionPolicy)" }
    $executionPolicyMessage = "Effective=$effectiveExecutionPolicy; $($executionPolicyList -join '; ')"
    Add-Check "powershell_execution_policy" ($effectiveExecutionPolicy -ne "Restricted") $executionPolicyMessage
}
catch {
    Add-Check "powershell_execution_policy" $false "Failed to read execution policy: $($_.Exception.Message)"
}

$writeProbe = Join-Path $artifactRoot ("doctor_write_probe_{0}.txt" -f (Get-Date -Format "yyyyMMdd-HHmmss"))
try {
    "ok" | Set-Content -LiteralPath $writeProbe -Encoding UTF8
    Add-Check "artifact_write" $true "Artifact directory is writable." $writeProbe "error"
}
catch {
    Add-Check "artifact_write" $false "Artifact directory is not writable: $($_.Exception.Message)" $artifactRoot "error"
}

$binaryDirectory = Split-Path -Parent $resolvedBinary
if ($binaryExists) {
    try {
        $directImports = @(Get-PeImportedDllNames -Path $resolvedBinary)
        if ($directImports.Count -gt 0) {
            Add-Check "binary_imports" $true ("Direct PE imports ({0}): {1}" -f $directImports.Count, ($directImports -join ', ')) $resolvedBinary "info"

            $apiSetImports = @($directImports | Where-Object { $_.ToLowerInvariant().StartsWith("api-ms-win-") })
            if ($apiSetImports.Count -gt 0) {
                Add-Check "binary_import_api_sets" $true ("API-set imports are Windows loader contracts, not physical DLL requirements ({0}): {1}" -f $apiSetImports.Count, ($apiSetImports -join ', ')) $resolvedBinary "info"
            }

            $physicalImports = @($directImports | Where-Object { -not $_.ToLowerInvariant().StartsWith("api-ms-win-") })
            $missingDirectImports = New-Object System.Collections.Generic.List[string]
            foreach ($dll in $physicalImports) {
                if ($null -eq (Find-RuntimeDll -DllName $dll -BinaryDirectory $binaryDirectory)) {
                    $missingDirectImports.Add($dll) | Out-Null
                }
            }

            Add-Check "binary_import_missing_direct" ($missingDirectImports.Count -eq 0) $(if ($missingDirectImports.Count -eq 0) { "All non-api-set direct imports were found in the binary directory, Windows system directories, or PATH." } else { "Missing non-api-set direct imports: $($missingDirectImports.ToArray() -join ', ')" }) $resolvedBinary "error"
        }
        else {
            Add-Check "binary_imports" $true "No direct PE imports found." $resolvedBinary "info"
        }
    }
    catch {
        Add-Check "binary_imports" $false "Failed to inspect PE imports: $($_.Exception.Message)" $resolvedBinary
    }
}
foreach ($dll in @("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "ucrtbase.dll")) {
    $dllPath = Find-RuntimeDll -DllName $dll -BinaryDirectory $binaryDirectory
    Add-Check "runtime_dll_$dll" ($null -ne $dllPath) $(if ($dllPath) { "Found $dll." } else { "Missing $dll from binary directory, Windows system directories, and PATH." }) $(if ($dllPath) { $dllPath } else { "" }) "error"
}

$requiredTools = @("powershell", "cargo", "rustc", "rustup", "git", "node", "npm", "pnpm", "cmake", "cl", "link", "lld")
foreach ($tool in $requiredTools) {
    $toolStatus = Test-ToolCommand -Name $tool
    Add-Check "tool_$tool" ([bool]$toolStatus.usable) $toolStatus.message $toolStatus.source
}

$chromePath = Find-FirstExistingPath -Paths @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe"
)
if ($null -eq $chromePath) {
    $chromePath = Get-CommandSource -Name "chrome.exe"
}
if ($null -eq $chromePath) {
    $chromePath = Get-CommandSource -Name "chrome"
}
Add-Check "browser_chrome" ($null -ne $chromePath) $(if ($chromePath) { "Chrome found." } else { "Chrome not found at standard Windows paths or PATH." }) $(if ($chromePath) { $chromePath } else { "" })

$defaultBrowserSummary = Get-DefaultBrowserSummary
$knownSystemBrowser = $chromePath
if ($null -eq $knownSystemBrowser) {
    foreach ($browserTool in @("msedge.exe", "firefox.exe", "brave.exe")) {
        $knownSystemBrowser = Get-CommandSource -Name $browserTool
        if ($knownSystemBrowser) {
            break
        }
    }
}
Add-Check "browser_system_default" (($null -ne $defaultBrowserSummary) -or ($null -ne $knownSystemBrowser)) $(if ($defaultBrowserSummary) { $defaultBrowserSummary } elseif ($knownSystemBrowser) { "Found browser command: $knownSystemBrowser" } else { "No default browser association or known browser command found." }) $(if ($knownSystemBrowser) { $knownSystemBrowser } else { "" })

$browserCachePaths = Get-TallowBrowserCachePaths
$existingBrowserCachePaths = @($browserCachePaths | Where-Object { Test-Path -LiteralPath $_ -PathType Container })
$browserCacheEntries = New-Object System.Collections.Generic.List[string]
foreach ($cachePath in $existingBrowserCachePaths) {
    try {
        $entries = @(Get-ChildItem -LiteralPath $cachePath -Directory -ErrorAction Stop | Select-Object -First 8 -ExpandProperty Name)
        if ($entries.Count -gt 0) {
            $browserCacheEntries.Add(("{0}: {1}" -f $cachePath, ($entries -join ', '))) | Out-Null
        }
        else {
            $browserCacheEntries.Add(("{0}: empty" -f $cachePath)) | Out-Null
        }
    }
    catch {
        $browserCacheEntries.Add(("{0}: unreadable ({1})" -f $cachePath, $_.Exception.Message)) | Out-Null
    }
}
$browserCacheMessage = if ($existingBrowserCachePaths.Count -gt 0) {
    "Cache path(s) present. $($browserCacheEntries.ToArray() -join '; ')"
}
else {
    "No managed Tallow browser cache directory found. Checked: $($browserCachePaths -join '; ')"
}
Add-Check "tallow_browser_cache" ($existingBrowserCachePaths.Count -gt 0) $browserCacheMessage $(if ($existingBrowserCachePaths.Count -gt 0) { $existingBrowserCachePaths[0] } else { "" })

$candidateBinaryPaths = @(
    $resolvedBinary,
    (Join-Path $repoRoot ".tallow-bin\tallow.exe"),
    (Join-Path $repoRoot "target\debug\tallow.exe"),
    (Join-Path $repoRoot "target\release\tallow.exe"),
    (Join-Path $repoRoot "target\release\simd_scrape.exe")
) | Select-Object -Unique
$candidateSummaries = New-Object System.Collections.Generic.List[string]
foreach ($candidatePath in $candidateBinaryPaths) {
    if (Test-Path -LiteralPath $candidatePath -PathType Leaf) {
        try {
            $item = Get-Item -LiteralPath $candidatePath
            $candidateSummaries.Add(("{0} [bytes={1}; modified_utc={2}]" -f $candidatePath, $item.Length, $item.LastWriteTimeUtc.ToString("o"))) | Out-Null
        }
        catch {
            $candidateSummaries.Add(("{0} [present; metadata_error={1}]" -f $candidatePath, $_.Exception.Message)) | Out-Null
        }
    }
    else {
        $candidateSummaries.Add(("{0} [missing]" -f $candidatePath)) | Out-Null
    }
}
$existingCandidateCount = @($candidateBinaryPaths | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }).Count
Add-Check "candidate_binary_inventory" ($existingCandidateCount -gt 0) ("Found {0} candidate binary path(s). {1}" -f $existingCandidateCount, ($candidateSummaries.ToArray() -join '; '))

$failedRequired = @($checks | Where-Object { -not $_.passed -and $_.severity -eq "error" })
$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    schema_version = "tallow.doctor.v1"
    repo_root = $repoRoot
    binary_path = $resolvedBinary
    binary_version = $binaryVersion
    binary_sha256 = $binaryHash
    script_path = $resolvedScript
    artifact_root = $artifactRoot
    passed = ($failedRequired.Count -eq 0)
    checks = @($checks.ToArray())
}

if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $artifactRoot "tallow_doctor_report.json"
}

$result | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $OutputJsonPath -Encoding UTF8
Write-Host "[tallow_doctor] passed=$($result.passed) report=$OutputJsonPath"

if (-not $result.passed) {
    exit 1
}
