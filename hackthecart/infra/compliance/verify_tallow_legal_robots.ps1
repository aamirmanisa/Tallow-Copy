param(
    [string]$RootDir = ""
)

$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\\..\\..")).Path
}

$HackTheCartRoot = Join-Path $RootDir "hackthecart"
if (-not (Test-Path $HackTheCartRoot)) {
    throw "hackthecart root not found at $HackTheCartRoot"
}

$networkPattern = '(?m)\b(http\.|tallow\.http\.|browser\.goto\(|browser\.open\(|browser\.fetch\()'
$legalPattern = '@legal\s*\('
$robotsRespectPattern = 'robots_txt\s*:\s*\.respect'
$robotsIgnorePattern = 'robots_txt\s*:\s*\.ignore'
$auditSkipSuffixes = @(
    "infra\deploy\smoke_test.tl"
)
$tallow = Join-Path $RootDir "target\\debug\\tallow.exe"

if (-not (Test-Path $tallow)) {
    Write-Host "[robots-legal] building tallow binary"
    cargo build --manifest-path (Join-Path $RootDir "Cargo.toml") --bin tallow | Out-Null
}

$files = Get-ChildItem -Path $HackTheCartRoot -Recurse -Filter "*.tl" -File | Sort-Object FullName
$checked = 0
$failures = @()

foreach ($file in $files) {
    $normalized = $file.FullName.Replace("/", "\\")
    $skipAudit = $false
    foreach ($suffix in $auditSkipSuffixes) {
        if ($normalized.EndsWith($suffix, [System.StringComparison]::OrdinalIgnoreCase)) {
            $skipAudit = $true
            break
        }
    }

    $content = Get-Content -Path $file.FullName -Raw
    if ($content -notmatch $networkPattern) {
        continue
    }

    if (-not $skipAudit) {
        $auditRaw = cmd /c """$tallow"" audit --format json ""$($file.FullName)"" 2>nul"
        if ($LASTEXITCODE -ne 0) {
            $failures += [pscustomobject]@{
                file = $file.FullName
                reason = "tallow audit failed"
            }
            continue
        }
        $networkMatch = [regex]::Match($auditRaw, '"network_functions"\s*:\s*(\d+)')
        if (-not $networkMatch.Success) {
            $failures += [pscustomobject]@{
                file = $file.FullName
                reason = "unable to parse network_functions from tallow audit output"
            }
            continue
        }

        $networkFunctions = [int]$networkMatch.Groups[1].Value
        if ($networkFunctions -le 0) {
            continue
        }

        $unannotatedMatch = [regex]::Match(
            $auditRaw,
            '"unannotated_network_functions"\s*:\s*\[(.*?)\]',
            [System.Text.RegularExpressions.RegexOptions]::Singleline
        )
        if ($unannotatedMatch.Success -and -not [string]::IsNullOrWhiteSpace($unannotatedMatch.Groups[1].Value)) {
            $items = $unannotatedMatch.Groups[1].Value.Trim()
            $failures += [pscustomobject]@{
                file = $file.FullName
                reason = "unannotated network functions: $items"
            }
            continue
        }
    }

    $checked += 1

    if ($content -notmatch $legalPattern) {
        $failures += [pscustomobject]@{
            file = $file.FullName
            reason = "missing @legal annotation for network usage"
        }
        continue
    }

    if ($content -match $robotsIgnorePattern) {
        $failures += [pscustomobject]@{
            file = $file.FullName
            reason = "robots_txt is explicitly .ignore"
        }
        continue
    }

    if ($content -notmatch $robotsRespectPattern) {
        $failures += [pscustomobject]@{
            file = $file.FullName
            reason = "missing robots_txt: .respect in @legal annotation"
        }
    }
}

if ($checked -eq 0) {
    throw "no network-enabled .tl files found to validate"
}

if ($failures.Count -gt 0) {
    Write-Host "[robots-legal] failed: $($failures.Count) file(s) non-compliant"
    foreach ($f in $failures) {
        Write-Host " - $($f.file): $($f.reason)"
    }
    exit 1
}

Write-Host "[robots-legal] OK: $checked network-enabled .tl files enforce robots_txt: .respect"
