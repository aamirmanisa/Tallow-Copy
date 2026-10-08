[CmdletBinding()]
param(
    [string[]]$InputCsvPaths = @(),
    [string]$OutCsvPath = "",
    [string]$OutSummaryPath = "",
    [string]$OutCompletenessJsonPath = "",
    [string]$OutRankPolicyJsonPath = "",
    [ValidateSet("auto", "site_profiles", "zacks")]
    [string]$Dataset = "auto",
    [switch]$FailOnPolicyViolation,
    [switch]$Overwrite
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

$repoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
$repoRootFull = [System.IO.Path]::GetFullPath($repoRoot)

$script:SourcePriorityRulesSiteProfiles = @(
    [PSCustomObject]@{ family = "manual_override"; priority = 800; patterns = @("*manual*", "*override*") }
    [PSCustomObject]@{ family = "verified"; priority = 700; patterns = @("*verified*", "*validated*") }
    [PSCustomObject]@{ family = "fresh_scan"; priority = 600; patterns = @("*fresh*", "*latest*") }
    [PSCustomObject]@{ family = "live_scan"; priority = 500; patterns = @("*live*") }
    [PSCustomObject]@{ family = "scan"; priority = 400; patterns = @("*scan*") }
    [PSCustomObject]@{ family = "seed"; priority = 300; patterns = @("*seed*", "*bootstrap*") }
    [PSCustomObject]@{ family = "mega_sheet_rollup"; priority = 200; patterns = @("*mega_sheet*", "*rollup*", "*summary*") }
    [PSCustomObject]@{ family = "legacy_default"; priority = 100; patterns = @("*") }
)

$script:SourcePriorityRulesZacks = @(
    [PSCustomObject]@{ family = "manual_override"; priority = 900; patterns = @("*manual*", "*override*") }
    [PSCustomObject]@{ family = "verified_backfill"; priority = 820; patterns = @("*verified*", "*backfill*") }
    [PSCustomObject]@{ family = "filled_merge"; priority = 760; patterns = @("*filled*", "*all_unique_best*", "*latest*") }
    [PSCustomObject]@{ family = "full_dump"; priority = 700; patterns = @("*mega_dump*") }
    [PSCustomObject]@{ family = "missing_rank"; priority = 600; patterns = @("*missing*", "*nr*") }
    [PSCustomObject]@{ family = "legacy_default"; priority = 500; patterns = @("*") }
)

$script:FreshnessColumns = @(
    "timestamp",
    "scan_last_checked_utc",
    "freshness_utc",
    "fetched_at",
    "updated_at",
    "extracted_at"
)

$script:ZacksCanonicalColumns = @(
    "symbol",
    "type",
    "zacks_rank",
    "zacks_rank_text",
    "has_rank",
    "rank_reason",
    "price",
    "change",
    "change_pct",
    "volume",
    "market_cap",
    "pe_ratio",
    "source",
    "timestamp",
    "route",
    "confidence",
    "source_files",
    "origin_file",
    "rank_priority",
    "non_empty_fields"
)

function Test-PathUnderRoot {
    param(
        [Parameter(Mandatory = $true)][string]$ChildPath,
        [Parameter(Mandatory = $true)][string]$RootPath
    )

    $normalizedChild = [System.IO.Path]::GetFullPath($ChildPath).TrimEnd('\')
    $normalizedRoot = [System.IO.Path]::GetFullPath($RootPath).TrimEnd('\')
    if ($normalizedChild.Length -lt $normalizedRoot.Length) {
        return $false
    }

    if ($normalizedChild.Length -eq $normalizedRoot.Length) {
        return $normalizedChild.Equals($normalizedRoot, [System.StringComparison]::OrdinalIgnoreCase)
    }

    return $normalizedChild.StartsWith($normalizedRoot + "\", [System.StringComparison]::OrdinalIgnoreCase)
}

function Ensure-ParentDirectory {
    param([Parameter(Mandatory = $true)][string]$Path)

    $parent = Split-Path -Parent $Path
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
}

function Get-ValueAsText {
    param([object]$Value)

    if ($null -eq $Value) {
        return ""
    }

    return ([string]$Value).Trim()
}

function Test-NonEmpty {
    param([object]$Value)
    if ($null -eq $Value) { return $false }
    $text = ([string]$Value).Trim()
    return $text.Length -gt 0
}

function Normalize-Domain {
    param([string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value)) {
        return ""
    }

    $domain = $Value.Trim().ToLowerInvariant()
    if ($domain.StartsWith("www.")) {
        $domain = $domain.Substring(4)
    }

    return $domain.TrimEnd(".")
}

function Normalize-Symbol {
    param([string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value)) {
        return ""
    }

    return $Value.Trim().ToUpperInvariant()
}

function Get-RowValue {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string[]]$Names
    )

    foreach ($name in $Names) {
        $prop = $Row.PSObject.Properties[$name]
        if ($null -ne $prop) {
            return $prop.Value
        }
    }

    return $null
}

function Get-FirstNonEmptyRowValue {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string[]]$Names
    )

    foreach ($name in $Names) {
        $value = Get-RowValue -Row $Row -Names @($name)
        if (Test-NonEmpty $value) {
            return $value
        }
    }

    return $null
}

function Try-ParseUtc {
    param([object]$Value)

    if ($null -eq $Value) {
        return $null
    }

    $text = ([string]$Value).Trim()
    if ($text.Length -eq 0) {
        return $null
    }

    $parsed = [DateTimeOffset]::MinValue
    if ([DateTimeOffset]::TryParse(
            $text,
            [Globalization.CultureInfo]::InvariantCulture,
            [Globalization.DateTimeStyles]::AssumeUniversal -bor [Globalization.DateTimeStyles]::AdjustToUniversal,
            [ref]$parsed
        )) {
        return $parsed.ToUniversalTime()
    }

    return $null
}

function Try-ParseDouble {
    param([object]$Value)

    if ($null -eq $Value) {
        return $null
    }

    $text = ([string]$Value).Trim()
    if ($text.Length -eq 0) {
        return $null
    }

    $parsed = 0.0
    if ([double]::TryParse($text, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$parsed)) {
        return $parsed
    }

    return $null
}

function Get-Pct {
    param(
        [int]$Numerator,
        [int]$Denominator
    )

    if ($Denominator -le 0) {
        return 0.0
    }

    return [math]::Round(($Numerator * 100.0) / $Denominator, 3)
}

function Get-Sha256HexFromText {
    param([string]$Text)

    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $payload = if ($null -eq $Text) { "" } else { $Text }
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($payload)
        $hash = $sha.ComputeHash($bytes)
        return ([System.BitConverter]::ToString($hash)).Replace("-", "").ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Get-Sha256FileHex {
    param([Parameter(Mandatory = $true)][string]$Path)

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return ""
    }

    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-DeterministicOrderEvidence {
    param(
        [Parameter(Mandatory = $true)][object[]]$Rows,
        [Parameter(Mandatory = $true)][string]$DatasetKind,
        [Parameter(Mandatory = $true)][string]$CsvPath
    )

    $columnOrder = @()
    if ($Rows.Count -gt 0) {
        $columnOrder = @($Rows[0].PSObject.Properties | ForEach-Object { $_.Name })
    }

    $keyRows = New-Object System.Collections.Generic.List[string]
    $isSortedByKeys = $true
    $sortViolationCount = 0
    $previousPrimaryKey = ""
    $previousTieBreakKey = ""

    for ($i = 0; $i -lt $Rows.Count; $i++) {
        $row = $Rows[$i]
        $primaryKey = if ($DatasetKind -eq "zacks") {
            Get-ValueAsText -Value $row.symbol
        }
        else {
            Get-ValueAsText -Value $row.merge_key
        }
        $tieBreakKey = Get-ValueAsText -Value $row.merge_key
        $keyRows.Add(("{0}|{1}" -f $primaryKey, $tieBreakKey)) | Out-Null

        if ($i -gt 0) {
            $cmpPrimary = [string]::CompareOrdinal($primaryKey, $previousPrimaryKey)
            $cmpTie = [string]::CompareOrdinal($tieBreakKey, $previousTieBreakKey)
            if ($cmpPrimary -lt 0 -or ($cmpPrimary -eq 0 -and $cmpTie -lt 0)) {
                $isSortedByKeys = $false
                $sortViolationCount++
            }
        }

        $previousPrimaryKey = $primaryKey
        $previousTieBreakKey = $tieBreakKey
    }

    $columnOrderHash = Get-Sha256HexFromText -Text ([string]::Join("|", $columnOrder))
    $keySequenceHash = Get-Sha256HexFromText -Text ([string]::Join("`n", $keyRows))
    $sortContract = if ($DatasetKind -eq "zacks") { @("symbol ASC", "merge_key ASC") } else { @("merge_key ASC") }

    return [ordered]@{
        sort_contract             = $sortContract
        is_sorted_by_keys         = $isSortedByKeys
        sort_violation_count      = $sortViolationCount
        row_key_first             = if ($keyRows.Count -gt 0) { $keyRows[0] } else { "" }
        row_key_last              = if ($keyRows.Count -gt 0) { $keyRows[$keyRows.Count - 1] } else { "" }
        column_order              = $columnOrder
        column_order_sha256       = $columnOrderHash
        key_sequence_sha256       = $keySequenceHash
        output_csv_sha256         = Get-Sha256FileHex -Path $CsvPath
    }
}

function Get-SourcePriorityRules {
    param([Parameter(Mandatory = $true)][string]$DatasetKind)

    if ($DatasetKind -eq "zacks") {
        return ,$script:SourcePriorityRulesZacks
    }

    return ,$script:SourcePriorityRulesSiteProfiles
}

function Get-SourcePriorityInfo {
    param(
        [Parameter(Mandatory = $true)][string]$InputFileName,
        [Parameter(Mandatory = $true)][object[]]$Rules
    )

    $name = $InputFileName.ToLowerInvariant()
    foreach ($rule in $Rules) {
        foreach ($pattern in $rule.patterns) {
            if ($name -like $pattern) {
                return $rule
            }
        }
    }

    return $Rules[-1]
}

function Normalize-ZacksRank {
    param([object]$RankValue)

    $raw = Get-ValueAsText -Value $RankValue
    if ($raw -match '^[1-5]$') {
        return [PSCustomObject]@{
            rank        = $raw
            is_valid    = $true
            was_invalid = $false
            raw         = $raw
        }
    }

    if ([string]::IsNullOrWhiteSpace($raw)) {
        return [PSCustomObject]@{
            rank        = ""
            is_valid    = $false
            was_invalid = $false
            raw         = ""
        }
    }

    return [PSCustomObject]@{
        rank        = ""
        is_valid    = $false
        was_invalid = $true
        raw         = $raw
    }
}

function Resolve-ZacksReason {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)]$RankInfo
    )

    $existing = Get-FirstNonEmptyRowValue -Row $Row -Names @("rank_reason", "missing_reason", "null_reason")
    $existingText = Get-ValueAsText -Value $existing

    if ($RankInfo.is_valid) {
        return $existingText
    }

    if (-not [string]::IsNullOrWhiteSpace($existingText)) {
        return $existingText
    }

    if ($RankInfo.was_invalid) {
        return "invalid_rank_value:$($RankInfo.raw)"
    }

    return "missing_rank_after_merge"
}

function Resolve-ZacksConfidence {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][int]$SourcePriority,
        [Parameter(Mandatory = $true)][bool]$HasValidRank
    )

    $explicit = Try-ParseDouble -Value (Get-FirstNonEmptyRowValue -Row $Row -Names @("confidence", "level_confidence"))
    if ($null -ne $explicit) {
        $value = [double]$explicit
        if ($value -gt 1.0 -and $value -le 100.0) {
            $value = $value / 100.0
        }
        $value = [math]::Max(0.0, [math]::Min(1.0, $value))
        return [math]::Round($value, 3)
    }

    $base = if ($HasValidRank) { 0.92 } else { 0.55 }
    $boost = [math]::Min(0.07, $SourcePriority / 10000.0)
    $derived = [math]::Min(0.99, $base + $boost)
    return [math]::Round($derived, 3)
}

function Resolve-ZacksRoute {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string]$InputFileName
    )

    $explicit = Get-FirstNonEmptyRowValue -Row $Row -Names @("route")
    if (Test-NonEmpty $explicit) {
        return Get-ValueAsText -Value $explicit
    }

    $name = $InputFileName.ToLowerInvariant()
    if ($name -match "backfill|verified") { return "zacks_backfill_merge" }
    if ($name -match "dump") { return "zacks_full_dump_merge" }
    if ($name -match "filled|unique|latest") { return "zacks_filled_merge" }
    return "zacks_merge"
}

function Get-FreshnessCandidate {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][datetime]$FileWriteUtc
    )

    foreach ($column in $script:FreshnessColumns) {
        $value = Get-RowValue -Row $Row -Names @($column)
        $parsed = Try-ParseUtc -Value $value
        if ($null -ne $parsed) {
            return [PSCustomObject]@{
                utc    = $parsed
                source = $column
            }
        }
    }

    return [PSCustomObject]@{
        utc    = [DateTimeOffset]::new($FileWriteUtc)
        source = "file_last_write_utc"
    }
}

function Get-LineageToken {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string]$InputFileName,
        [Parameter(Mandatory = $true)][int]$InputRowNumber
    )

    $sourceFile = Get-FirstNonEmptyRowValue -Row $Row -Names @("source_file", "origin_file")
    $sourceLine = Get-FirstNonEmptyRowValue -Row $Row -Names @("source_line")

    if (Test-NonEmpty $sourceFile -and Test-NonEmpty $sourceLine) {
        return "{0}#L{1}" -f ([string]$sourceFile).Trim(), ([string]$sourceLine).Trim()
    }

    if (Test-NonEmpty $sourceFile) {
        return ([string]$sourceFile).Trim()
    }

    if (Test-NonEmpty $sourceLine) {
        return "{0}#L{1}" -f $InputFileName, ([string]$sourceLine).Trim()
    }

    return "{0}#R{1}" -f $InputFileName, $InputRowNumber
}

function Get-CanonicalKey {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string]$DatasetKind
    )

    if ($DatasetKind -eq "zacks") {
        $symbol = Get-FirstNonEmptyRowValue -Row $Row -Names @("symbol", "ticker")
        return Normalize-Symbol -Value ([string]$symbol)
    }

    $domain = Get-FirstNonEmptyRowValue -Row $Row -Names @("domain", "site_domain")
    $normalized = Normalize-Domain -Value ([string]$domain)
    if ($normalized.Length -gt 0) {
        return $normalized
    }

    $urlValue = Get-FirstNonEmptyRowValue -Row $Row -Names @("url")
    if (Test-NonEmpty $urlValue) {
        try {
            $uri = [Uri]([string]$urlValue)
            $normalized = Normalize-Domain -Value $uri.Host
            if ($normalized.Length -gt 0) {
                return $normalized
            }
        } catch {
        }
    }

    $nameValue = Get-FirstNonEmptyRowValue -Row $Row -Names @("name", "site_name")
    $normalized = ([string]$nameValue).Trim().ToLowerInvariant()
    if ($normalized.Length -gt 0) {
        return $normalized
    }

    return ""
}

function Get-PayloadColumns {
    param(
        [Parameter(Mandatory = $true)][System.Collections.Generic.List[string]]$Columns,
        [Parameter(Mandatory = $true)][string]$DatasetKind
    )

    if ($DatasetKind -eq "zacks") {
        $ordered = New-Object System.Collections.Generic.List[string]
        foreach ($column in $script:ZacksCanonicalColumns) {
            if (-not $ordered.Contains($column)) {
                $ordered.Add($column) | Out-Null
            }
        }

        $extra = @()
        foreach ($column in $Columns) {
            if ($column -match '^merge_') {
                continue
            }
            if ($script:ZacksCanonicalColumns -contains $column) {
                continue
            }
            $extra += $column
        }

        foreach ($column in ($extra | Sort-Object -Unique)) {
            if (-not $ordered.Contains($column)) {
                $ordered.Add($column) | Out-Null
            }
        }

        return ,$ordered
    }

    $ordered = New-Object System.Collections.Generic.List[string]
    foreach ($column in $Columns) {
        if ($column -match '^merge_') {
            continue
        }
        if (-not $ordered.Contains($column)) {
            $ordered.Add($column) | Out-Null
        }
    }

    return ,$ordered
}

function New-Candidate {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string]$InputFilePath,
        [Parameter(Mandatory = $true)][int]$InputRowNumber,
        [Parameter(Mandatory = $true)][psobject]$PriorityInfo,
        [Parameter(Mandatory = $true)][datetime]$FileWriteUtc,
        [Parameter(Mandatory = $true)][string]$DatasetKind
    )

    $freshness = Get-FreshnessCandidate -Row $Row -FileWriteUtc $FileWriteUtc
    $payloadCount = 0
    foreach ($property in $Row.PSObject.Properties) {
        if ($property.Name -match '^merge_') {
            continue
        }
        if (Test-NonEmpty $property.Value) {
            $payloadCount++
        }
    }

    $rawRank = Get-FirstNonEmptyRowValue -Row $Row -Names @("zacks_rank", "rank")
    $rankInfo = Normalize-ZacksRank -RankValue $rawRank
    $candidateConfidence = Resolve-ZacksConfidence -Row $Row -SourcePriority ([int]$PriorityInfo.priority) -HasValidRank $rankInfo.is_valid

    [PSCustomObject]@{
        key                  = Get-CanonicalKey -Row $Row -DatasetKind $DatasetKind
        row                  = $Row
        input_file           = $InputFilePath
        input_file_name      = [System.IO.Path]::GetFileName($InputFilePath)
        input_row            = $InputRowNumber
        source_family        = $PriorityInfo.family
        source_priority      = [int]$PriorityInfo.priority
        freshness_utc        = $freshness.utc
        freshness_source     = $freshness.source
        payload_count        = $payloadCount
        lineage_token        = Get-LineageToken -Row $Row -InputFileName ([System.IO.Path]::GetFileName($InputFilePath)) -InputRowNumber $InputRowNumber
        rank_is_valid        = if ($rankInfo.is_valid) { 1 } else { 0 }
        candidate_confidence = [double]$candidateConfidence
    }
}

function ConvertTo-OutputRow {
    param(
        [Parameter(Mandatory = $true)]$Winner,
        [Parameter(Mandatory = $true)][string[]]$PayloadColumns,
        [Parameter(Mandatory = $true)][string]$MergeKey,
        [Parameter(Mandatory = $true)][object[]]$Candidates,
        [Parameter(Mandatory = $true)][string]$DatasetKind
    )

    $ordered = [ordered]@{}
    $ordered["merge_key"] = $MergeKey
    $ordered["merge_source_priority"] = $Winner.source_priority
    $ordered["merge_source_family"] = $Winner.source_family
    $ordered["merge_freshness_utc"] = $Winner.freshness_utc.ToString("o")
    $ordered["merge_freshness_source"] = $Winner.freshness_source
    $ordered["merge_candidate_count"] = $Candidates.Count
    $ordered["merge_lineage"] = $Winner.lineage_token
    $ordered["merge_lineage_files"] = (($Candidates | Sort-Object input_file_name, input_row | ForEach-Object { $_.input_file_name }) | Select-Object -Unique) -join "|"
    $ordered["merge_winner_reason"] = "rank_valid=$($Winner.rank_is_valid);priority=$($Winner.source_priority);freshness=$($Winner.freshness_utc.ToString('o'));candidates=$($Candidates.Count)"

    if ($DatasetKind -eq "zacks") {
        $row = $Winner.row
        $rawSymbol = Get-FirstNonEmptyRowValue -Row $row -Names @("symbol", "ticker")
        $symbol = Normalize-Symbol -Value ([string]$rawSymbol)

        $rankInfo = Normalize-ZacksRank -RankValue (Get-FirstNonEmptyRowValue -Row $row -Names @("zacks_rank", "rank"))
        $rankReason = Resolve-ZacksReason -Row $row -RankInfo $rankInfo
        $hasRank = if ($rankInfo.is_valid) { "1" } else { "0" }

        $timestampValue = Get-FirstNonEmptyRowValue -Row $row -Names @("timestamp", "extracted_at")
        $timestampParsed = Try-ParseUtc -Value $timestampValue
        if ($null -ne $timestampParsed) {
            $timestampOut = $timestampParsed.ToString("o")
        }
        else {
            $timestampOut = $Winner.freshness_utc.ToString("o")
        }

        $sourceOut = Get-FirstNonEmptyRowValue -Row $row -Names @("source", "origin_file")
        if (-not (Test-NonEmpty $sourceOut)) {
            $sourceOut = $Winner.input_file_name
        }

        $sourceFilesOut = Get-FirstNonEmptyRowValue -Row $row -Names @("source_files")
        if (-not (Test-NonEmpty $sourceFilesOut)) {
            $sourceFilesOut = $Winner.input_file_name
        }

        $originFileOut = Get-FirstNonEmptyRowValue -Row $row -Names @("origin_file")
        if (-not (Test-NonEmpty $originFileOut)) {
            $originFileOut = $Winner.input_file_name
        }

        $rankPriorityOut = Get-FirstNonEmptyRowValue -Row $row -Names @("rank_priority")
        if (-not (Test-NonEmpty $rankPriorityOut)) {
            $rankPriorityOut = if ($rankInfo.is_valid) { "2" } else { "1" }
        }

        $nonEmptyFieldsOut = Get-FirstNonEmptyRowValue -Row $row -Names @("non_empty_fields")
        if (-not (Test-NonEmpty $nonEmptyFieldsOut)) {
            $nonEmptyFieldsOut = [string]$Winner.payload_count
        }

        $confidenceOut = Resolve-ZacksConfidence -Row $row -SourcePriority $Winner.source_priority -HasValidRank $rankInfo.is_valid
        $routeOut = Resolve-ZacksRoute -Row $row -InputFileName $Winner.input_file_name

        $computed = @{
            symbol          = $symbol
            type            = Get-ValueAsText -Value (Get-FirstNonEmptyRowValue -Row $row -Names @("type", "ticker_type"))
            zacks_rank      = $rankInfo.rank
            zacks_rank_text = Get-ValueAsText -Value (Get-FirstNonEmptyRowValue -Row $row -Names @("zacks_rank_text", "rank_text"))
            has_rank        = $hasRank
            rank_reason     = $rankReason
            price           = Get-ValueAsText -Value (Get-FirstNonEmptyRowValue -Row $row -Names @("price", "last"))
            change          = Get-ValueAsText -Value (Get-RowValue -Row $row -Names @("change"))
            change_pct      = Get-ValueAsText -Value (Get-RowValue -Row $row -Names @("change_pct"))
            volume          = Get-ValueAsText -Value (Get-RowValue -Row $row -Names @("volume"))
            market_cap      = Get-ValueAsText -Value (Get-RowValue -Row $row -Names @("market_cap"))
            pe_ratio        = Get-ValueAsText -Value (Get-RowValue -Row $row -Names @("pe_ratio"))
            source          = Get-ValueAsText -Value $sourceOut
            timestamp       = $timestampOut
            route           = $routeOut
            confidence      = ([string]$confidenceOut)
            source_files    = Get-ValueAsText -Value $sourceFilesOut
            origin_file     = Get-ValueAsText -Value $originFileOut
            rank_priority   = Get-ValueAsText -Value $rankPriorityOut
            non_empty_fields = Get-ValueAsText -Value $nonEmptyFieldsOut
        }

        foreach ($column in $PayloadColumns) {
            if ($computed.ContainsKey($column)) {
                $ordered[$column] = Get-ValueAsText -Value $computed[$column]
                continue
            }

            $value = Get-RowValue -Row $row -Names @($column)
            $ordered[$column] = Get-ValueAsText -Value $value
        }
    }
    else {
        foreach ($column in $PayloadColumns) {
            $value = Get-RowValue -Row $Winner.row -Names @($column)
            $ordered[$column] = Get-ValueAsText -Value $value
        }
    }

    return [PSCustomObject]$ordered
}

function Write-JsonArtifact {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)]$Data
    )

    Ensure-ParentDirectory -Path $Path
    $json = $Data | ConvertTo-Json -Depth 12
    Set-Content -LiteralPath $Path -Value $json -Encoding UTF8
}

function Resolve-InputPaths {
    param(
        [string[]]$ExplicitPaths,
        [string]$RequestedDataset
    )

    $resolved = New-Object System.Collections.Generic.List[string]

    if ($ExplicitPaths.Count -gt 0) {
        foreach ($path in $ExplicitPaths) {
            if ([string]::IsNullOrWhiteSpace($path)) {
                continue
            }
            $resolvedPath = [System.IO.Path]::GetFullPath($path)
            $resolved.Add($resolvedPath) | Out-Null
        }
        return @($resolved | Select-Object -Unique)
    }

    if ($RequestedDataset -eq "zacks") {
        $discover = Get-ChildItem -LiteralPath $repoRoot -File -Filter "zacks*.csv" |
            Where-Object {
                $_.Name -notmatch '(?i)(summary|report|dashboard|rank_policy)'
            } |
            Sort-Object Name

        foreach ($file in $discover) {
            $resolved.Add($file.FullName) | Out-Null
        }

        return @($resolved | Select-Object -Unique)
    }

    $siteDiscover = Get-ChildItem -LiteralPath $repoRoot -File -Filter "site_profiles*.csv" |
        Where-Object {
            $_.Name -notmatch '(?i)(summary|report|all_sites|merged)'
        } |
        Sort-Object Name

    foreach ($file in $siteDiscover) {
        $resolved.Add($file.FullName) | Out-Null
    }

    return @($resolved | Select-Object -Unique)
}

function Resolve-DatasetKind {
    param(
        [string]$RequestedDataset,
        [string[]]$ResolvedInputPaths
    )

    if ($RequestedDataset -ne "auto") {
        return $RequestedDataset
    }

    foreach ($path in $ResolvedInputPaths) {
        $name = [System.IO.Path]::GetFileName($path).ToLowerInvariant()
        if ($name -like "zacks*") {
            return "zacks"
        }
    }

    foreach ($path in $ResolvedInputPaths) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            continue
        }

        $header = Get-Content -LiteralPath $path -TotalCount 1
        if ([string]::IsNullOrWhiteSpace($header)) {
            continue
        }

        $headerText = $header.ToLowerInvariant()
        if ($headerText -match 'symbol' -and $headerText -match 'zacks_rank|rank_reason|has_rank') {
            return "zacks"
        }
    }

    return "site_profiles"
}

$inputPaths = @(Resolve-InputPaths -ExplicitPaths $InputCsvPaths -RequestedDataset $Dataset)
if ($inputPaths.Count -eq 0) {
    throw "No input CSV files found for mega-sheet merge."
}

foreach ($inputPath in $inputPaths) {
    if (-not (Test-Path -LiteralPath $inputPath -PathType Leaf)) {
        throw "Input file not found: $inputPath"
    }
}

$datasetKind = Resolve-DatasetKind -RequestedDataset $Dataset -ResolvedInputPaths $inputPaths
$sourcePriorityRules = Get-SourcePriorityRules -DatasetKind $datasetKind

if ([string]::IsNullOrWhiteSpace($OutCsvPath)) {
    if ($datasetKind -eq "zacks") {
        $OutCsvPath = Join-Path $repoRoot "zacks_mega_all_in_one_30kplus.csv"
    }
    else {
        $OutCsvPath = Join-Path $repoRoot "site_profiles_mega_sheet_all_sites.csv"
    }
}
if ([string]::IsNullOrWhiteSpace($OutSummaryPath)) {
    if ($datasetKind -eq "zacks") {
        $OutSummaryPath = Join-Path $repoRoot "zacks_mega_all_in_one_30kplus_summary.txt"
    }
    else {
        $OutSummaryPath = Join-Path $repoRoot "site_profiles_mega_sheet_all_sites_summary.txt"
    }
}

$outBaseDir = Split-Path -Parent $OutCsvPath
$outBaseName = [System.IO.Path]::GetFileNameWithoutExtension($OutCsvPath)

if ([string]::IsNullOrWhiteSpace($OutCompletenessJsonPath)) {
    $OutCompletenessJsonPath = Join-Path $outBaseDir ($outBaseName + "_completeness_dashboard.json")
}
if ([string]::IsNullOrWhiteSpace($OutRankPolicyJsonPath)) {
    $OutRankPolicyJsonPath = Join-Path $outBaseDir ($outBaseName + "_rank_policy_report.json")
}

$resolvedOutCsv = [System.IO.Path]::GetFullPath($OutCsvPath)
$resolvedOutSummary = [System.IO.Path]::GetFullPath($OutSummaryPath)
$resolvedOutCompletenessJson = [System.IO.Path]::GetFullPath($OutCompletenessJsonPath)
$resolvedOutRankPolicyJson = [System.IO.Path]::GetFullPath($OutRankPolicyJsonPath)

foreach ($outPath in @($resolvedOutCsv, $resolvedOutSummary, $resolvedOutCompletenessJson, $resolvedOutRankPolicyJson)) {
    if (-not (Test-PathUnderRoot -ChildPath $outPath -RootPath $repoRootFull)) {
        throw "Output path must stay under repo root: $outPath"
    }
}

if ((Test-Path -LiteralPath $resolvedOutCsv -PathType Leaf) -and -not $Overwrite.IsPresent) {
    throw "Output CSV already exists: $resolvedOutCsv. Use -Overwrite to replace it."
}
if ((Test-Path -LiteralPath $resolvedOutSummary -PathType Leaf) -and -not $Overwrite.IsPresent) {
    throw "Summary report already exists: $resolvedOutSummary. Use -Overwrite to replace it."
}
if ((Test-Path -LiteralPath $resolvedOutCompletenessJson -PathType Leaf) -and -not $Overwrite.IsPresent) {
    throw "Completeness dashboard JSON already exists: $resolvedOutCompletenessJson. Use -Overwrite to replace it."
}
if ((Test-Path -LiteralPath $resolvedOutRankPolicyJson -PathType Leaf) -and -not $Overwrite.IsPresent) {
    throw "Rank policy JSON already exists: $resolvedOutRankPolicyJson. Use -Overwrite to replace it."
}

$allColumns = New-Object System.Collections.Generic.List[string]
$candidatesByKey = @{}
$fileStats = @{}
$rowsRead = 0
$missingFreshnessCount = 0
$invalidKeyCount = 0

foreach ($inputPath in ($inputPaths | Sort-Object)) {
    $fileInfo = Get-Item -LiteralPath $inputPath
    $priorityInfo = Get-SourcePriorityInfo -InputFileName $fileInfo.Name -Rules $sourcePriorityRules
    $fileRows = @(Import-Csv -LiteralPath $inputPath)
    $fileStats[$fileInfo.Name] = 0

    for ($index = 0; $index -lt $fileRows.Count; $index++) {
        $row = $fileRows[$index]
        $rowsRead++

        foreach ($property in $row.PSObject.Properties) {
            if ($property.Name -match '^merge_') {
                continue
            }
            if (-not $allColumns.Contains($property.Name)) {
                $allColumns.Add($property.Name) | Out-Null
            }
        }

        $candidate = New-Candidate `
            -Row $row `
            -InputFilePath $inputPath `
            -InputRowNumber ($index + 1) `
            -PriorityInfo $priorityInfo `
            -FileWriteUtc $fileInfo.LastWriteTimeUtc `
            -DatasetKind $datasetKind

        if ([string]::IsNullOrWhiteSpace($candidate.key)) {
            $invalidKeyCount++
            continue
        }

        if ($candidate.freshness_source -eq "file_last_write_utc") {
            $missingFreshnessCount++
        }

        if (-not $candidatesByKey.ContainsKey($candidate.key)) {
            $candidatesByKey[$candidate.key] = New-Object System.Collections.Generic.List[object]
        }

        $candidatesByKey[$candidate.key].Add($candidate) | Out-Null
        $fileStats[$fileInfo.Name]++
    }
}

if ($invalidKeyCount -gt 0) {
    throw "Encountered $invalidKeyCount rows without a usable merge key."
}

$mergedRows = New-Object System.Collections.Generic.List[object]
$duplicateGroupCount = 0
$duplicateCandidateRows = 0
$payloadColumns = Get-PayloadColumns -Columns $allColumns -DatasetKind $datasetKind

foreach ($entry in ($candidatesByKey.GetEnumerator() | Sort-Object Key)) {
    $key = $entry.Key
    $candidates = New-Object System.Collections.Generic.List[object]
    if ($entry.Value -is [System.Collections.IEnumerable]) {
        foreach ($candidateItem in $entry.Value) {
            $candidates.Add($candidateItem) | Out-Null
        }
    }
    else {
        $candidates.Add($entry.Value) | Out-Null
    }
    $candidateArray = $candidates.ToArray()
    if ($candidateArray.Count -gt 1) {
        $duplicateGroupCount++
        $duplicateCandidateRows += ($candidateArray.Count - 1)
    }

    $sorted = $candidateArray | Sort-Object `
        @{ Expression = { $_.rank_is_valid }; Descending = $true }, `
        @{ Expression = { $_.source_priority }; Descending = $true }, `
        @{ Expression = { $_.freshness_utc.ToUnixTimeMilliseconds() }; Descending = $true }, `
        @{ Expression = { $_.candidate_confidence }; Descending = $true }, `
        @{ Expression = { $_.payload_count }; Descending = $true }, `
        @{ Expression = { $_.input_file }; Descending = $false }, `
        @{ Expression = { $_.input_row }; Descending = $false }

    $winner = $sorted[0]
    $mergedRows.Add(
        (ConvertTo-OutputRow -Winner $winner -PayloadColumns $payloadColumns -MergeKey $key -Candidates $candidateArray -DatasetKind $datasetKind)
    ) | Out-Null
}

$orderedRows = if ($datasetKind -eq "zacks") {
    @($mergedRows | Sort-Object @{ Expression = { Get-ValueAsText -Value $_.symbol }; Descending = $false }, @{ Expression = { Get-ValueAsText -Value $_.merge_key }; Descending = $false })
}
else {
    @($mergedRows | Sort-Object @{ Expression = { Get-ValueAsText -Value $_.merge_key }; Descending = $false })
}

Ensure-ParentDirectory -Path $resolvedOutCsv
Ensure-ParentDirectory -Path $resolvedOutSummary

$orderedRows | Export-Csv -LiteralPath $resolvedOutCsv -NoTypeInformation -Encoding UTF8
$deterministicEvidence = Get-DeterministicOrderEvidence -Rows $orderedRows -DatasetKind $datasetKind -CsvPath $resolvedOutCsv

$topFiles = $fileStats.GetEnumerator() |
    Sort-Object @{ Expression = { $_.Value }; Descending = $true }, @{ Expression = { $_.Key }; Descending = $false } |
    Select-Object -First 12

$summaryLines = New-Object System.Collections.Generic.List[string]
$summaryLines.Add("generated_utc=$([DateTime]::UtcNow.ToString('o'))") | Out-Null
$summaryLines.Add("dataset=$datasetKind") | Out-Null
$summaryLines.Add("repo_root=$repoRootFull") | Out-Null
$summaryLines.Add("input_count=$($inputPaths.Count)") | Out-Null
$summaryLines.Add("input_files=") | Out-Null
foreach ($path in ($inputPaths | Sort-Object)) {
    $summaryLines.Add("  $path") | Out-Null
}
$summaryLines.Add("rows_read=$rowsRead") | Out-Null
$summaryLines.Add("unique_keys=$($candidatesByKey.Count)") | Out-Null
$summaryLines.Add("rows_written=$($orderedRows.Count)") | Out-Null
$summaryLines.Add("duplicate_groups=$duplicateGroupCount") | Out-Null
$summaryLines.Add("duplicate_candidate_rows=$duplicateCandidateRows") | Out-Null
$summaryLines.Add("missing_freshness_rows=$missingFreshnessCount") | Out-Null
$summaryLines.Add("invalid_key_rows=$invalidKeyCount") | Out-Null
$summaryLines.Add("source_priority_order=") | Out-Null
foreach ($rule in $sourcePriorityRules) {
    $summaryLines.Add("  $($rule.priority):$($rule.family)") | Out-Null
}
$summaryLines.Add("top_input_files_by_rows=") | Out-Null
foreach ($kv in $topFiles) {
    $summaryLines.Add("  $($kv.Key)=$($kv.Value)") | Out-Null
}
$summaryLines.Add("out_csv=$resolvedOutCsv") | Out-Null
$summaryLines.Add("out_summary=$resolvedOutSummary") | Out-Null
$summaryLines.Add("out_completeness_json=$resolvedOutCompletenessJson") | Out-Null
$summaryLines.Add("out_rank_policy_json=$resolvedOutRankPolicyJson") | Out-Null
$summaryLines.Add("deterministic_sort_contract=$([string]::Join(' + ', $deterministicEvidence.sort_contract))") | Out-Null
$summaryLines.Add("deterministic_is_sorted_by_keys=$($deterministicEvidence.is_sorted_by_keys)") | Out-Null
$summaryLines.Add("deterministic_sort_violation_count=$($deterministicEvidence.sort_violation_count)") | Out-Null
$summaryLines.Add("deterministic_row_key_first=$($deterministicEvidence.row_key_first)") | Out-Null
$summaryLines.Add("deterministic_row_key_last=$($deterministicEvidence.row_key_last)") | Out-Null
$summaryLines.Add("deterministic_column_order_sha256=$($deterministicEvidence.column_order_sha256)") | Out-Null
$summaryLines.Add("deterministic_key_sequence_sha256=$($deterministicEvidence.key_sequence_sha256)") | Out-Null
$summaryLines.Add("deterministic_output_csv_sha256=$($deterministicEvidence.output_csv_sha256)") | Out-Null

$summaryLines | Set-Content -LiteralPath $resolvedOutSummary -Encoding UTF8

$rowCount = $orderedRows.Count
$sourcePresent = @($orderedRows | Where-Object { Test-NonEmpty $_.source }).Count
$timestampPresent = @($orderedRows | Where-Object { Test-NonEmpty $_.timestamp }).Count
$routePresent = @($orderedRows | Where-Object { Test-NonEmpty $_.route }).Count
$confidencePresent = @($orderedRows | Where-Object { Test-NonEmpty $_.confidence }).Count

$invalidRankRows = @()
$nullRankRows = @()
$nullRankWithoutReasonRows = @()
if ($datasetKind -eq "zacks") {
    $invalidRankRows = @($orderedRows | Where-Object {
            $rank = Get-ValueAsText -Value $_.zacks_rank
            (Test-NonEmpty $rank) -and ($rank -notmatch '^[1-5]$')
        })

    $nullRankRows = @($orderedRows | Where-Object {
            -not (Test-NonEmpty (Get-ValueAsText -Value $_.zacks_rank))
        })

    $nullRankWithoutReasonRows = @($orderedRows | Where-Object {
            $rankText = Get-ValueAsText -Value $_.zacks_rank
            $reasonText = Get-ValueAsText -Value $_.rank_reason
            (-not (Test-NonEmpty $rankText)) -and (-not (Test-NonEmpty $reasonText))
        })
}

$completenessStatus = if ($datasetKind -eq "zacks" -and (($invalidRankRows.Count -gt 0) -or ($nullRankWithoutReasonRows.Count -gt 0))) { "FAIL" } else { "PASS" }
$nullRankWithReasonCount = if ($datasetKind -eq "zacks") { $nullRankRows.Count - $nullRankWithoutReasonRows.Count } else { 0 }

$completenessDashboard = [ordered]@{
    generated_utc = [DateTime]::UtcNow.ToString("o")
    dataset       = $datasetKind
    status        = $completenessStatus
    output_csv    = $resolvedOutCsv
    output_summary = $resolvedOutSummary
    output_rank_policy_report = $resolvedOutRankPolicyJson
    input_count   = $inputPaths.Count
    input_files   = @($inputPaths | Sort-Object)
    metrics       = [ordered]@{
        rows_read                = $rowsRead
        unique_keys              = $candidatesByKey.Count
        rows_written             = $rowCount
        duplicate_groups         = $duplicateGroupCount
        duplicate_candidate_rows = $duplicateCandidateRows
        missing_freshness_rows   = $missingFreshnessCount
    }
    lineage_coverage = [ordered]@{
        source_present_count     = $sourcePresent
        source_present_pct       = Get-Pct -Numerator $sourcePresent -Denominator $rowCount
        timestamp_present_count  = $timestampPresent
        timestamp_present_pct    = Get-Pct -Numerator $timestampPresent -Denominator $rowCount
        route_present_count      = $routePresent
        route_present_pct        = Get-Pct -Numerator $routePresent -Denominator $rowCount
        confidence_present_count = $confidencePresent
        confidence_present_pct   = Get-Pct -Numerator $confidencePresent -Denominator $rowCount
    }
    deterministic = $deterministicEvidence
}

if ($datasetKind -eq "zacks") {
    $rankDistribution = @{}
    $distributionGroups = $orderedRows | Group-Object { Get-ValueAsText -Value $_.zacks_rank } | Sort-Object Name
    foreach ($group in $distributionGroups) {
        $label = if ([string]::IsNullOrWhiteSpace($group.Name)) { "(blank)" } else { $group.Name }
        $rankDistribution[$label] = $group.Count
    }

    $completenessDashboard["rank_policy"] = [ordered]@{
        invalid_rank_count               = $invalidRankRows.Count
        null_rank_count                  = $nullRankRows.Count
        null_rank_with_reason_count      = $nullRankWithReasonCount
        null_rank_without_reason_count   = $nullRankWithoutReasonRows.Count
        null_rank_with_reason_pct        = Get-Pct -Numerator $nullRankWithReasonCount -Denominator $nullRankRows.Count
        rank_distribution                = $rankDistribution
    }
}

Write-JsonArtifact -Path $resolvedOutCompletenessJson -Data $completenessDashboard

$rankPolicyStatus = if ($datasetKind -ne "zacks") {
    "NOT_APPLICABLE"
}
elseif (($invalidRankRows.Count -eq 0) -and ($nullRankWithoutReasonRows.Count -eq 0)) {
    "PASS"
}
else {
    "FAIL"
}

$rankPolicyReport = [ordered]@{
    generated_utc = [DateTime]::UtcNow.ToString("o")
    dataset       = $datasetKind
    output_csv    = $resolvedOutCsv
    status        = $rankPolicyStatus
    policy        = [ordered]@{
        allowed_rank_values       = @("1", "2", "3", "4", "5")
        null_rank_requires_reason = $true
    }
    metrics       = [ordered]@{
        row_count                       = $rowCount
        invalid_rank_count              = if ($datasetKind -eq "zacks") { $invalidRankRows.Count } else { 0 }
        null_rank_count                 = if ($datasetKind -eq "zacks") { $nullRankRows.Count } else { 0 }
        null_rank_without_reason_count  = if ($datasetKind -eq "zacks") { $nullRankWithoutReasonRows.Count } else { 0 }
        violations_total                = if ($datasetKind -eq "zacks") { $invalidRankRows.Count + $nullRankWithoutReasonRows.Count } else { 0 }
    }
    samples       = [ordered]@{
        invalid_rank = @()
        null_rank_without_reason = @()
    }
}

if ($datasetKind -eq "zacks") {
    $invalidSamples = $invalidRankRows | Select-Object -First 25
    $nullReasonSamples = $nullRankWithoutReasonRows | Select-Object -First 25

    $rankPolicyReport.samples.invalid_rank = @(
        $invalidSamples | ForEach-Object {
            [ordered]@{
                symbol      = Get-ValueAsText -Value $_.symbol
                zacks_rank  = Get-ValueAsText -Value $_.zacks_rank
                rank_reason = Get-ValueAsText -Value $_.rank_reason
                source      = Get-ValueAsText -Value $_.source
            }
        }
    )
    $rankPolicyReport.samples.null_rank_without_reason = @(
        $nullReasonSamples | ForEach-Object {
            [ordered]@{
                symbol      = Get-ValueAsText -Value $_.symbol
                zacks_rank  = Get-ValueAsText -Value $_.zacks_rank
                rank_reason = Get-ValueAsText -Value $_.rank_reason
                source      = Get-ValueAsText -Value $_.source
            }
        }
    )
}

Write-JsonArtifact -Path $resolvedOutRankPolicyJson -Data $rankPolicyReport

if ($datasetKind -eq "zacks" -and $FailOnPolicyViolation.IsPresent -and $rankPolicyStatus -eq "FAIL") {
    throw "Rank policy validation failed. See report: $resolvedOutRankPolicyJson"
}

Write-Host "Wrote: $resolvedOutCsv"
Write-Host "Rows:  $rowCount"
Write-Host "Summary: $resolvedOutSummary"
Write-Host "Completeness dashboard JSON: $resolvedOutCompletenessJson"
Write-Host "Rank policy report JSON: $resolvedOutRankPolicyJson"
