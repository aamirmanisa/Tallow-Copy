Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$routesDir = Join-Path $repoRoot "tallow-search\api\src\routes"
$outCsv = Join-Path $repoRoot "site_profiles_mega_sheet.csv"
$outSummary = Join-Path $repoRoot "site_profiles_mega_sheet_summary.txt"

if (-not (Test-Path -LiteralPath $routesDir)) {
    throw "Routes directory not found: $routesDir"
}

$files = Get-ChildItem -Path $routesDir -File -Filter "site_profiles*.rs" | Sort-Object Name

function Split-SpArgs {
    param([string]$Payload)

    $tokens = New-Object System.Collections.Generic.List[string]
    $sb = New-Object System.Text.StringBuilder
    $inString = $false
    $escape = $false

    for ($i = 0; $i -lt $Payload.Length; $i++) {
        $ch = $Payload[$i]

        if ($inString) {
            [void]$sb.Append($ch)
            if ($escape) {
                $escape = $false
            } elseif ($ch -eq '\') {
                $escape = $true
            } elseif ($ch -eq '"') {
                $inString = $false
            }
            continue
        }

        if ($ch -eq '"') {
            $inString = $true
            [void]$sb.Append($ch)
            continue
        }

        if ($ch -eq ',') {
            $token = $sb.ToString().Trim()
            if ($token.Length -gt 0) {
                $tokens.Add($token) | Out-Null
            }
            $sb.Clear() | Out-Null
            continue
        }

        [void]$sb.Append($ch)
    }

    $last = $sb.ToString().Trim()
    if ($last.Length -gt 0) {
        $tokens.Add($last) | Out-Null
    }

    return ,$tokens
}

function Decode-ArgToken {
    param([string]$Token)

    $trimmed = $Token.Trim()
    if ($trimmed.StartsWith('"') -and $trimmed.EndsWith('"') -and $trimmed.Length -ge 2) {
        $inner = $trimmed.Substring(1, $trimmed.Length - 2)
        return [regex]::Unescape($inner)
    }

    return $trimmed
}

function Parse-TokenLine {
    param([string]$Line)

    $trimmed = $Line.Trim()
    if ($trimmed.Length -eq 0) {
        return $null
    }
    if ($trimmed.StartsWith("//")) {
        return $null
    }

    $mString = [regex]::Match($trimmed, '^"((?:[^"\\]|\\.)*)"\s*,?$')
    if ($mString.Success) {
        return [regex]::Unescape($mString.Groups[1].Value)
    }

    $mBool = [regex]::Match($trimmed, '^(true|false)\s*,?$')
    if ($mBool.Success) {
        return $mBool.Groups[1].Value
    }

    $mInt = [regex]::Match($trimmed, '^(-?\d+)\s*,?$')
    if ($mInt.Success) {
        return $mInt.Groups[1].Value
    }

    return $null
}

function Get-DomainClassFromLevel {
    param([string]$Level)

    $l = ""
    if ($null -ne $Level) {
        $l = $Level.Trim().ToUpperInvariant()
    }

    if ($l -eq "L1" -or $l -eq "L2") {
        return [pscustomobject]@{
            domain_class = "cheap"
            reason = "level_to_class:L1-L2"
        }
    }

    if ($l -eq "L3") {
        return [pscustomobject]@{
            domain_class = "standard"
            reason = "level_to_class:L3"
        }
    }

    if ($l -eq "L4" -or $l -eq "L5") {
        return [pscustomobject]@{
            domain_class = "expensive"
            reason = "level_to_class:L4-L5"
        }
    }

    return [pscustomobject]@{
        domain_class = "unclassified"
        reason = "level_to_class:unknown"
    }
}

function Parse-SpCall {
    param(
        [object[]]$Tokens,
        [string]$FileName,
        [int]$StartLine
    )

    if ($Tokens.Count -eq 0) {
        return $null
    }

    if ($Tokens.Count -ne 14) {
        throw ("Unexpected sp(...) arg count ({0}) in {1}:{2}" -f $Tokens.Count, $FileName, $StartLine)
    }

    $decoded = @()
    foreach ($token in $Tokens) {
        $decoded += (Decode-ArgToken -Token ([string]$token))
    }

    $rawBoolRss = $decoded[7].Trim().ToLowerInvariant()
    $rawBoolApi = $decoded[8].Trim().ToLowerInvariant()
    $rawDiff = $decoded[9].Trim()

    if ($rawBoolRss -ne "true" -and $rawBoolRss -ne "false") {
        throw ("Invalid has_rss bool '{0}' in {1}:{2}" -f $rawBoolRss, $FileName, $StartLine)
    }
    if ($rawBoolApi -ne "true" -and $rawBoolApi -ne "false") {
        throw ("Invalid has_api bool '{0}' in {1}:{2}" -f $rawBoolApi, $FileName, $StartLine)
    }
    if ($rawDiff -notmatch "^-?\d+$") {
        throw ("Invalid difficulty '{0}' in {1}:{2}" -f $rawDiff, $FileName, $StartLine)
    }

    $domainClassInfo = Get-DomainClassFromLevel -Level $decoded[10]

    [pscustomobject]@{
        domain = $decoded[0]
        name = $decoded[1]
        region = $decoded[2]
        category = $decoded[3]
        platform = $decoded[4]
        antibot = $decoded[5]
        paywall = $decoded[6]
        has_rss = if ($rawBoolRss -eq "true") { 1 } else { 0 }
        has_api = if ($rawBoolApi -eq "true") { 1 } else { 0 }
        difficulty = [int]$rawDiff
        tallow_level = $decoded[10]
        domain_class = $domainClassInfo.domain_class
        domain_class_reason = $domainClassInfo.reason
        rss_url = $decoded[11]
        api_url = $decoded[12]
        notes = $decoded[13]
        source_file = $FileName
        source_line = $StartLine
        scan_last_checked_utc = ""
        scan_http_status = ""
        scan_error = ""
        scan_latency_ms = ""
        recommended_level = ""
        level_confidence = ""
    }
}

$rows = New-Object System.Collections.Generic.List[object]
$fileCounts = @{}

foreach ($file in $files) {
    $lines = Get-Content -LiteralPath $file.FullName
    $count = 0
    $inMultiline = $false
    $multiPayload = $null
    $startLine = 0

    for ($i = 0; $i -lt $lines.Count; $i++) {
        $line = $lines[$i]
        $trimmed = $line.Trim()

        if (-not $inMultiline) {
            if ($trimmed -eq "sp(") {
                $inMultiline = $true
                $multiPayload = New-Object System.Text.StringBuilder
                $startLine = $i + 1
                continue
            }

            $mInline = [regex]::Match($trimmed, '^sp\((.*)\),\s*$')
            if ($mInline.Success) {
                $inlinePayload = $mInline.Groups[1].Value
                $inlineArgs = Split-SpArgs -Payload $inlinePayload
                $row = Parse-SpCall -Tokens $inlineArgs -FileName $file.Name -StartLine ($i + 1)
                if ($null -ne $row) {
                    $rows.Add($row) | Out-Null
                    $count++
                }
            }
            continue
        }

        if ($trimmed -eq "),") {
            $args = Split-SpArgs -Payload $multiPayload.ToString()
            $row = Parse-SpCall -Tokens $args -FileName $file.Name -StartLine $startLine
            if ($null -ne $row) {
                $rows.Add($row) | Out-Null
                $count++
            }
            $inMultiline = $false
            $multiPayload = $null
            continue
        }

        [void]$multiPayload.Append($line)
        [void]$multiPayload.Append("`n")
    }

    if ($inMultiline) {
        throw "Unclosed multiline sp(...) call in $($file.Name)"
    }

    $fileCounts[$file.Name] = $count
}

$rows |
    Sort-Object source_file, source_line |
    Export-Csv -Path $outCsv -NoTypeInformation -Encoding UTF8

$total = $rows.Count
$withApi = @($rows | Where-Object { $_.has_api -eq 1 }).Count
$withRss = @($rows | Where-Object { $_.has_rss -eq 1 }).Count
$uniqueDomains = @($rows | Select-Object -ExpandProperty domain | Sort-Object -Unique).Count
$duplicateDomainRows = @($rows | Group-Object domain | Where-Object { $_.Count -gt 1 } | ForEach-Object { $_.Count - 1 } | Measure-Object -Sum).Sum
if ($null -eq $duplicateDomainRows) {
    $duplicateDomainRows = 0
}

$classCounts = @{
    cheap = @($rows | Where-Object { $_.domain_class -eq "cheap" }).Count
    standard = @($rows | Where-Object { $_.domain_class -eq "standard" }).Count
    expensive = @($rows | Where-Object { $_.domain_class -eq "expensive" }).Count
    unclassified = @($rows | Where-Object { $_.domain_class -eq "unclassified" }).Count
}

$topFiles = $fileCounts.GetEnumerator() |
    Sort-Object Value -Descending |
    Select-Object -First 12

$summaryLines = New-Object System.Collections.Generic.List[string]
$summaryLines.Add("files=$($files.Count)") | Out-Null
$summaryLines.Add("rows_total=$total") | Out-Null
$summaryLines.Add("unique_domains=$uniqueDomains") | Out-Null
$summaryLines.Add("duplicate_domain_rows=$duplicateDomainRows") | Out-Null
$summaryLines.Add("rows_has_api=$withApi") | Out-Null
$summaryLines.Add("rows_has_rss=$withRss") | Out-Null
$summaryLines.Add("domain_class_cheap=$($classCounts.cheap)") | Out-Null
$summaryLines.Add("domain_class_standard=$($classCounts.standard)") | Out-Null
$summaryLines.Add("domain_class_expensive=$($classCounts.expensive)") | Out-Null
$summaryLines.Add("domain_class_unclassified=$($classCounts.unclassified)") | Out-Null
$summaryLines.Add("out_csv=$outCsv") | Out-Null
$summaryLines.Add("top_files_by_rows:") | Out-Null
foreach ($kv in $topFiles) {
    $summaryLines.Add("  $($kv.Key)=$($kv.Value)") | Out-Null
}
$summaryLines | Set-Content -Path $outSummary -Encoding UTF8

Write-Host "Wrote: $outCsv"
Write-Host "Rows:  $total"
Write-Host "Summary: $outSummary"
