[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputCsvPath,
    [string]$RepoRoot = "",
    [double]$MinCompletenessPct = 95,
    [double]$MaxDuplicatePct = 1,
    [int]$MaxStalenessDays = 14,
    [string]$OutputJsonPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function New-CheckResult {
    param(
        [string]$Name,
        [bool]$Passed,
        [string]$Message,
        [object]$Metric = $null,
        [object]$Threshold = $null
    )

    [PSCustomObject]@{
        name      = $Name
        status    = $(if ($Passed) { "PASS" } else { "FAIL" })
        passed    = $Passed
        message   = $Message
        metric    = $Metric
        threshold = $Threshold
    }
}

function Get-ColumnName {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$AvailableColumns,
        [Parameter(Mandatory = $true)]
        [string[]]$Candidates
    )

    foreach ($candidate in $Candidates) {
        $found = $AvailableColumns | Where-Object { $_ -ieq $candidate } | Select-Object -First 1
        if ($found) {
            return $found
        }
    }

    return $null
}

function Get-MatchingColumn {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$AvailableColumns,
        [Parameter(Mandatory = $true)]
        [string]$Pattern
    )

    return $AvailableColumns | Where-Object { $_ -match $Pattern } | Select-Object -First 1
}

function Normalize-Text {
    param([object]$Value)

    if ($null -eq $Value) {
        return ""
    }

    return ([string]$Value).Trim()
}

function Try-ParseDateTime {
    param([object]$Value)

    $text = Normalize-Text -Value $Value
    if ([string]::IsNullOrWhiteSpace($text)) {
        return $null
    }

    try {
        return [DateTime]::Parse(
            $text,
            [System.Globalization.CultureInfo]::InvariantCulture,
            [System.Globalization.DateTimeStyles]::AssumeUniversal -bor [System.Globalization.DateTimeStyles]::AdjustToUniversal
        ).ToUniversalTime()
    } catch {
        return $null
    }
}

function Get-RowValue {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string[]]$Candidates
    )

    foreach ($candidate in $Candidates) {
        $prop = $Row.PSObject.Properties | Where-Object { $_.Name -ieq $candidate } | Select-Object -First 1
        if ($null -ne $prop) {
            return Normalize-Text -Value $prop.Value
        }
    }

    return ""
}

function Normalize-AbsolutePath {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return ""
    }

    try {
        return [System.IO.Path]::GetFullPath($PathValue)
    } catch {
        return $PathValue
    }
}

function Resolve-InputCsvPath {
    param(
        [Parameter(Mandatory = $true)][string]$RequestedPath,
        [string]$RepoRootPath = ""
    )

    $candidateMap = @{}

    function Add-Candidate {
        param(
            [hashtable]$Map,
            [string]$PathValue,
            [string]$Source
        )

        if ([string]::IsNullOrWhiteSpace($PathValue)) {
            return
        }

        $normalized = Normalize-AbsolutePath -PathValue $PathValue
        if ([string]::IsNullOrWhiteSpace($normalized)) {
            return
        }

        if ($Map.ContainsKey($normalized)) {
            return
        }

        $exists = Test-Path -LiteralPath $normalized -PathType Leaf
        $lastWriteUtc = $null
        if ($exists) {
            try {
                $lastWriteUtc = (Get-Item -LiteralPath $normalized -ErrorAction Stop).LastWriteTimeUtc
            } catch {
                $lastWriteUtc = $null
            }
        }

        $Map[$normalized] = [pscustomobject]@{
            path = $normalized
            exists = $exists
            source = $Source
            last_write_utc = $lastWriteUtc
        }
    }

    $requestedAbs = Normalize-AbsolutePath -PathValue $RequestedPath
    Add-Candidate -Map $candidateMap -PathValue $requestedAbs -Source "requested"

    $searchRoots = New-Object System.Collections.Generic.List[string]
    $requestedParent = Split-Path -Parent $requestedAbs
    if (-not [string]::IsNullOrWhiteSpace($requestedParent)) {
        $searchRoots.Add($requestedParent) | Out-Null
    }
    if (-not [string]::IsNullOrWhiteSpace($RepoRootPath)) {
        $repoRootAbs = Normalize-AbsolutePath -PathValue $RepoRootPath
        $searchRoots.Add($repoRootAbs) | Out-Null
        $searchRoots.Add((Join-Path $repoRootAbs "artifacts\phase8_evidence")) | Out-Null
        $searchRoots.Add((Join-Path $repoRootAbs "artifacts\expansion")) | Out-Null
        $searchRoots.Add((Join-Path $repoRootAbs "docs\mega")) | Out-Null
        $searchRoots.Add((Join-Path $repoRootAbs "tallow-search\artifacts")) | Out-Null
        $searchRoots.Add((Join-Path $repoRootAbs "tallow-search\docs")) | Out-Null
    }

    $requestedFileName = [System.IO.Path]::GetFileName($requestedAbs)
    $requestedBaseName = [System.IO.Path]::GetFileNameWithoutExtension($requestedAbs)
    $searchPatterns = @(
        $requestedFileName,
        ("{0}*.csv" -f $requestedBaseName),
        "site_profiles_mega_sheet*.csv",
        "expansion_domains_14400*.csv"
    ) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Select-Object -Unique

    foreach ($root in @($searchRoots | Select-Object -Unique)) {
        if ([string]::IsNullOrWhiteSpace($root) -or -not (Test-Path -LiteralPath $root -PathType Container)) {
            continue
        }
        foreach ($pattern in $searchPatterns) {
            $files = @(Get-ChildItem -Path $root -File -Filter $pattern -ErrorAction SilentlyContinue)
            foreach ($file in $files) {
                Add-Candidate -Map $candidateMap -PathValue $file.FullName -Source ("search:{0}" -f $pattern)
            }
        }
    }

    $recursiveRoots = New-Object System.Collections.Generic.List[string]
    if (-not [string]::IsNullOrWhiteSpace($RepoRootPath)) {
        $repoRootAbs = Normalize-AbsolutePath -PathValue $RepoRootPath
        $recursiveRoots.Add((Join-Path $repoRootAbs "artifacts")) | Out-Null
        $recursiveRoots.Add((Join-Path $repoRootAbs "docs")) | Out-Null
        $recursiveRoots.Add((Join-Path $repoRootAbs "tallow-search\artifacts")) | Out-Null
        $recursiveRoots.Add((Join-Path $repoRootAbs "tallow-search\docs")) | Out-Null
    }

    foreach ($root in @($recursiveRoots | Select-Object -Unique)) {
        if ([string]::IsNullOrWhiteSpace($root) -or -not (Test-Path -LiteralPath $root -PathType Container)) {
            continue
        }
        foreach ($pattern in $searchPatterns) {
            $files = @(Get-ChildItem -Path $root -File -Filter $pattern -Recurse -ErrorAction SilentlyContinue)
            foreach ($file in $files) {
                Add-Candidate -Map $candidateMap -PathValue $file.FullName -Source ("search_recursive:{0}" -f $pattern)
            }
        }
    }

    $allCandidates = @($candidateMap.Values)
    $existing = @($allCandidates | Where-Object { $_.exists } | Sort-Object @{ Expression = "last_write_utc"; Descending = $true }, @{ Expression = "path"; Descending = $true })
    $freshest = if ($existing.Count -gt 0) { $existing[0] } else { $null }
    $latestAliasCandidates = @($existing | Where-Object {
            $fileName = [System.IO.Path]::GetFileNameWithoutExtension([string]$_.path)
            return $fileName -match "(?i)_latest($|_)"
        })
    $latestAlias = if ($latestAliasCandidates.Count -gt 0) { $latestAliasCandidates[0] } else { $null }
    $latestAliasSkewMinutes = $null
    if ($null -ne $freshest -and $null -ne $latestAlias -and $null -ne $freshest.last_write_utc -and $null -ne $latestAlias.last_write_utc) {
        $latestAliasSkewMinutes = [math]::Round([math]::Abs(($freshest.last_write_utc - $latestAlias.last_write_utc).TotalMinutes), 6)
    }

    $selected = $null
    $resolutionMode = ""
    if (-not [string]::IsNullOrWhiteSpace($requestedAbs) -and (Test-Path -LiteralPath $requestedAbs -PathType Leaf)) {
        $selected = $candidateMap[$requestedAbs]
        $resolutionMode = "requested"
    } elseif ($existing.Count -gt 0) {
        if ($null -ne $latestAlias -and ($null -eq $latestAliasSkewMinutes -or $latestAliasSkewMinutes -le 15.0)) {
            $selected = $latestAlias
            $resolutionMode = "fallback_latest_alias"
        } else {
            $selected = $freshest
            $resolutionMode = "fallback_latest"
        }
    } else {
        $selected = [pscustomobject]@{
            path = $requestedAbs
            exists = $false
            source = "requested_missing"
            last_write_utc = $null
        }
        $resolutionMode = "requested_missing"
    }

    $candidateRows = @()
    foreach ($candidate in @($allCandidates | Sort-Object path)) {
        $candidateRows += [ordered]@{
            path = $candidate.path
            exists = [bool]$candidate.exists
            source = [string]$candidate.source
            last_write_utc = if ($null -ne $candidate.last_write_utc) { $candidate.last_write_utc.ToString("o") } else { "" }
        }
    }

    return [pscustomobject]@{
        requested_path = $requestedAbs
        selected_path = [string]$selected.path
        selected_exists = [bool]$selected.exists
        selected_source = [string]$selected.source
        selected_last_write_utc = if ($null -ne $selected.last_write_utc) { $selected.last_write_utc.ToString("o") } else { "" }
        resolution_mode = $resolutionMode
        freshest_path = if ($null -ne $freshest) { [string]$freshest.path } else { "" }
        freshest_last_write_utc = if ($null -ne $freshest -and $null -ne $freshest.last_write_utc) { $freshest.last_write_utc.ToString("o") } else { "" }
        latest_alias_path = if ($null -ne $latestAlias) { [string]$latestAlias.path } else { "" }
        latest_alias_last_write_utc = if ($null -ne $latestAlias -and $null -ne $latestAlias.last_write_utc) { $latestAlias.last_write_utc.ToString("o") } else { "" }
        latest_alias_skew_minutes = $latestAliasSkewMinutes
        candidate_count = $candidateRows.Count
        candidates = $candidateRows
    }
}

$checks = New-Object System.Collections.Generic.List[object]
$incompleteSamples = New-Object System.Collections.Generic.List[object]
$duplicateSamples = New-Object System.Collections.Generic.List[object]
$staleSamples = New-Object System.Collections.Generic.List[object]

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = Normalize-AbsolutePath -PathValue (Join-Path $scriptRoot "..")
} else {
    $RepoRoot = Normalize-AbsolutePath -PathValue $RepoRoot
}

$inputCsvResolution = Resolve-InputCsvPath -RequestedPath $InputCsvPath -RepoRootPath $RepoRoot
$effectiveInputCsvPath = $inputCsvResolution.selected_path

$resolvedInputCsvPath = $effectiveInputCsvPath
try {
    $resolved = Resolve-Path -LiteralPath $effectiveInputCsvPath -ErrorAction Stop
    $resolvedInputCsvPath = $resolved.Path
} catch {
    # Keep original path in output when resolution fails.
}

$fileExists = Test-Path -LiteralPath $effectiveInputCsvPath -PathType Leaf
$fileMessage = if ($fileExists) {
    if ($inputCsvResolution.resolution_mode -eq "requested") {
        "Input file exists."
    } else {
        ("Input file resolved via {0}: {1}" -f $inputCsvResolution.resolution_mode, $effectiveInputCsvPath)
    }
} else {
    ("Input file does not exist. requested={0}" -f $inputCsvResolution.requested_path)
}
$checks.Add((New-CheckResult -Name "file_exists" -Passed $fileExists -Message $fileMessage))

$rows = @()
$parseError = $null
if ($fileExists) {
    try {
        $rows = @(Import-Csv -LiteralPath $effectiveInputCsvPath -ErrorAction Stop)
    } catch {
        $parseError = $_.Exception.Message
    }
}

$parseable = $fileExists -and ($null -eq $parseError)
$checks.Add((New-CheckResult -Name "csv_parseable" -Passed $parseable -Message $(if ($parseable) { "CSV parsed successfully." } else { "CSV parsing failed." })))

$rowCount = if ($parseable) { $rows.Count } else { 0 }
$checks.Add((New-CheckResult -Name "row_count_positive" -Passed ($rowCount -gt 0) -Message ("Rows: {0}." -f $rowCount) -Metric $rowCount -Threshold 1))

$domainColumn = $null
$nameColumn = $null
$siteColumn = $null
$urlColumn = $null
$slugColumn = $null
$stalenessColumn = $null
$completenessColumns = @()

$duplicateKeyColumn = $null
$duplicateKeyMode = ""
$duplicateCount = 0
$duplicatePct = 0.0
$duplicateGroupCount = 0
$completenessCount = 0
$completenessPct = 0.0
$staleCount = 0
$stalePct = 0.0
$staleThresholdUtc = [DateTime]::UtcNow.AddDays(-1 * $MaxStalenessDays)

if ($parseable -and $rowCount -gt 0) {
    $availableColumns = @($rows[0].PSObject.Properties.Name)

    $domainColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("domain", "Domain", "site_domain", "hostname", "host")
    if (-not $domainColumn) {
        $domainColumn = Get-MatchingColumn -AvailableColumns $availableColumns -Pattern "(?i)domain|hostname|host"
    }

    $nameColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("name", "Name", "site_name", "site", "title")
    if (-not $nameColumn) {
        $nameColumn = Get-MatchingColumn -AvailableColumns $availableColumns -Pattern "(?i)site.?name|^name$|^site$|title"
    }

    $siteColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("site", "Site", "site_name", "name")
    if (-not $siteColumn) {
        $siteColumn = Get-MatchingColumn -AvailableColumns $availableColumns -Pattern "(?i)^site$|site.?name|^name$"
    }

    $urlColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("url", "URL", "site_url", "page_url", "result_url")
    if (-not $urlColumn) {
        $urlColumn = Get-MatchingColumn -AvailableColumns $availableColumns -Pattern "(?i)\burl\b"
    }

    $slugColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("slug", "Slug", "path", "route")
    if (-not $slugColumn) {
        $slugColumn = Get-MatchingColumn -AvailableColumns $availableColumns -Pattern "(?i)\bslug\b|\bpath\b|\broute\b"
    }

    $stalenessColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("scan_last_checked_utc", "last_checked_utc", "updated_at", "last_updated_utc", "checked_at", "scraped_at", "last_seen_utc")
    if (-not $stalenessColumn) {
        $stalenessColumn = Get-MatchingColumn -AvailableColumns $availableColumns -Pattern "(?i)last.*check|updated.*at|checked.*at|scraped.*at|last.*seen"
    }

    $hasDomainColumn = -not [string]::IsNullOrWhiteSpace($domainColumn)
    $hasNameColumn = -not [string]::IsNullOrWhiteSpace($nameColumn)
    $hasSiteColumn = -not [string]::IsNullOrWhiteSpace($siteColumn)
    $hasUrlColumn = -not [string]::IsNullOrWhiteSpace($urlColumn)
    $hasSlugColumn = -not [string]::IsNullOrWhiteSpace($slugColumn)
    $hasStalenessColumn = -not [string]::IsNullOrWhiteSpace($stalenessColumn)

    $checks.Add((New-CheckResult -Name "domain_column_present" -Passed $hasDomainColumn -Message $(if ($hasDomainColumn) { "Domain column detected: $domainColumn" } else { "Domain column not found." })))
    $checks.Add((New-CheckResult -Name "name_column_present" -Passed $hasNameColumn -Message $(if ($hasNameColumn) { "Name column detected: $nameColumn" } else { "Name column not found." })))
    $checks.Add((New-CheckResult -Name "staleness_column_present" -Passed $hasStalenessColumn -Message $(if ($hasStalenessColumn) { "Staleness column detected: $stalenessColumn" } else { "Staleness column not found." })))

    if ($hasDomainColumn) {
        $duplicateKeyColumn = $domainColumn
        $duplicateKeyMode = "domain"
    } elseif ($hasUrlColumn) {
        $duplicateKeyColumn = $urlColumn
        $duplicateKeyMode = "url"
    } elseif ($hasNameColumn) {
        $duplicateKeyColumn = $nameColumn
        $duplicateKeyMode = "name"
    } elseif ($hasSiteColumn) {
        $duplicateKeyColumn = $siteColumn
        $duplicateKeyMode = "site"
    } elseif ($hasSlugColumn) {
        $duplicateKeyColumn = $slugColumn
        $duplicateKeyMode = "slug"
    }

    $completenessCandidates = @(
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("domain")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("name", "site_name", "site")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("region", "country")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("category", "type")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("platform")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("antibot", "anti_bot")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("paywall")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("has_rss", "has_rss_feed", "rss", "rss_available")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("has_api", "api", "api_available")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("difficulty")),
        (Get-ColumnName -AvailableColumns $availableColumns -Candidates @("tallow_level", "tallow", "level"))
    )
    $completenessColumns = @($completenessCandidates | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Select-Object -Unique)

    if ($rowCount -gt 0 -and -not [string]::IsNullOrWhiteSpace($duplicateKeyColumn)) {
        $normalizedKeyRows = New-Object System.Collections.Generic.List[object]
        foreach ($rowIndex in 0..($rows.Count - 1)) {
            $row = $rows[$rowIndex]
            $value = Normalize-Text -Value $row.$duplicateKeyColumn
            if (-not [string]::IsNullOrWhiteSpace($value)) {
                $normalizedKeyRows.Add([PSCustomObject]@{
                        row_index = $rowIndex + 1
                        key       = $value.ToLowerInvariant()
                    }) | Out-Null
            }
        }

        $duplicateGroups = @($normalizedKeyRows | Group-Object -Property key | Where-Object { $_.Count -gt 1 })
        $duplicateGroupCount = $duplicateGroups.Count
        $duplicateCount = ($duplicateGroups | ForEach-Object { $_.Count - 1 } | Measure-Object -Sum).Sum
        if ($null -eq $duplicateCount) {
            $duplicateCount = 0
        }

        $duplicatePct = [math]::Round(($duplicateCount / $rowCount) * 100, 4)
        $checks.Add((New-CheckResult -Name "duplicate_ratio" -Passed ($duplicatePct -le $MaxDuplicatePct) -Message ("Duplicate {0} rows: {1} ({2}%). Max allowed: {3}%." -f $duplicateKeyMode, $duplicateCount, $duplicatePct, $MaxDuplicatePct) -Metric $duplicatePct -Threshold $MaxDuplicatePct))

        foreach ($group in $duplicateGroups | Select-Object -First 20) {
            if ($duplicateSamples.Count -ge 20) {
                break
            }

            $duplicateSamples.Add([PSCustomObject]@{
                    key          = $group.Name
                    row_count    = $group.Count
                    duplicate_rows = @($group.Group | Select-Object -ExpandProperty row_index)
                }) | Out-Null
        }
    } else {
        $checks.Add((New-CheckResult -Name "duplicate_ratio" -Passed $false -Message "Cannot compute duplicates without an identity column."))
    }

    if ($rowCount -gt 0 -and $completenessColumns.Count -gt 0) {
        for ($rowIndex = 0; $rowIndex -lt $rows.Count; $rowIndex++) {
            $row = $rows[$rowIndex]
            $missingFields = @()
            foreach ($column in $completenessColumns) {
                $value = Normalize-Text -Value $row.$column
                if ([string]::IsNullOrWhiteSpace($value)) {
                    $missingFields += $column
                }
            }

            if ($missingFields.Count -eq 0) {
                $completenessCount++
            } elseif ($incompleteSamples.Count -lt 20) {
                $incompleteSamples.Add([PSCustomObject]@{
                        row_index     = $rowIndex + 1
                        missing_fields = $missingFields
                        key           = if ($duplicateKeyColumn) { Normalize-Text -Value $row.$duplicateKeyColumn } else { "" }
                    }) | Out-Null
            }
        }

        $completenessPct = [math]::Round(($completenessCount / $rowCount) * 100, 4)
        $checks.Add((New-CheckResult -Name "completeness_ratio" -Passed ($completenessPct -ge $MinCompletenessPct) -Message ("Complete rows: {0} of {1} ({2}%). Minimum required: {3}%." -f $completenessCount, $rowCount, $completenessPct, $MinCompletenessPct) -Metric $completenessPct -Threshold $MinCompletenessPct))
    } else {
        $checks.Add((New-CheckResult -Name "completeness_ratio" -Passed $false -Message "Cannot compute completeness without detectable columns."))
    }

    if ($rowCount -gt 0 -and $hasStalenessColumn) {
        for ($rowIndex = 0; $rowIndex -lt $rows.Count; $rowIndex++) {
            $row = $rows[$rowIndex]
            $parsedDate = Try-ParseDateTime -Value $row.$stalenessColumn
            $isStale = $false
            if ($null -eq $parsedDate) {
                $isStale = $true
            } elseif ($parsedDate -lt $staleThresholdUtc) {
                $isStale = $true
            }

            if ($isStale) {
                $staleCount++
                if ($staleSamples.Count -lt 20) {
                    $staleSamples.Add([PSCustomObject]@{
                            row_index          = $rowIndex + 1
                            key                = if ($duplicateKeyColumn) { Normalize-Text -Value $row.$duplicateKeyColumn } else { "" }
                            staleness_value    = Normalize-Text -Value $row.$stalenessColumn
                            stale_threshold_utc = $staleThresholdUtc.ToString("o")
                        }) | Out-Null
                }
            }
        }

        $stalePct = [math]::Round(($staleCount / $rowCount) * 100, 4)
        $checks.Add((New-CheckResult -Name "staleness_ratio" -Passed ($staleCount -eq 0) -Message ("Stale rows: {0} of {1} ({2}%). Threshold: {3} days." -f $staleCount, $rowCount, $stalePct, $MaxStalenessDays) -Metric $stalePct -Threshold $MaxStalenessDays))
    } else {
        $checks.Add((New-CheckResult -Name "staleness_ratio" -Passed $false -Message "Cannot compute staleness without a detected timestamp column."))
    }

    $checks.Add((New-CheckResult -Name "anomaly_placeholder" -Passed $true -Message "Placeholder check reserved for future anomaly scoring." -Metric $null -Threshold $null))
} else {
    $checks.Add((New-CheckResult -Name "duplicate_ratio" -Passed $false -Message $(if ($parseable) { "Skipped because CSV has no rows." } else { "Skipped because CSV was not parseable." })))
    $checks.Add((New-CheckResult -Name "completeness_ratio" -Passed $false -Message $(if ($parseable) { "Skipped because CSV has no rows." } else { "Skipped because CSV was not parseable." })))
    $checks.Add((New-CheckResult -Name "staleness_ratio" -Passed $false -Message $(if ($parseable) { "Skipped because CSV has no rows." } else { "Skipped because CSV was not parseable." })))
    $checks.Add((New-CheckResult -Name "anomaly_placeholder" -Passed $true -Message "Placeholder check reserved for future anomaly scoring."))
}

$failedChecks = @($checks | Where-Object { -not $_.passed })
$status = if ($failedChecks.Count -eq 0) { "PASS" } else { "FAIL" }

$outputJsonResolved = ""
$outputJsonTimestamped = ""
if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $outputJsonResolved = Normalize-AbsolutePath -PathValue $OutputJsonPath
    $outputDir = Split-Path -Parent $outputJsonResolved
    if ([string]::IsNullOrWhiteSpace($outputDir)) {
        $outputDir = (Get-Location).Path
    }

    $baseName = [System.IO.Path]::GetFileNameWithoutExtension($outputJsonResolved)
    $extension = [System.IO.Path]::GetExtension($outputJsonResolved)
    if ($baseName.EndsWith("_latest", [System.StringComparison]::OrdinalIgnoreCase)) {
        $baseName = $baseName.Substring(0, $baseName.Length - 7)
    }
    if ([string]::IsNullOrWhiteSpace($baseName)) {
        $baseName = "quality_gate_all_sites"
    }

    $timestamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")
    $outputJsonTimestamped = Join-Path $outputDir ("{0}_{1}{2}" -f $baseName, $timestamp, $extension)
}

$result = [PSCustomObject]@{
    timestamp_utc = [DateTime]::UtcNow.ToString("o")
    status        = $status
    input_csv     = $resolvedInputCsvPath
    input_csv_resolution = $inputCsvResolution
    settings      = [PSCustomObject]@{
        min_completeness_pct = $MinCompletenessPct
        max_duplicate_pct    = $MaxDuplicatePct
        max_staleness_days   = $MaxStalenessDays
    }
    columns       = [PSCustomObject]@{
        identity_column     = $(if ([string]::IsNullOrWhiteSpace($duplicateKeyColumn)) { "" } else { $duplicateKeyColumn })
        identity_mode       = $(if ([string]::IsNullOrWhiteSpace($duplicateKeyMode)) { "" } else { $duplicateKeyMode })
        domain_column       = $(if ([string]::IsNullOrWhiteSpace($domainColumn)) { "" } else { $domainColumn })
        name_column         = $(if ([string]::IsNullOrWhiteSpace($nameColumn)) { "" } else { $nameColumn })
        site_column         = $(if ([string]::IsNullOrWhiteSpace($siteColumn)) { "" } else { $siteColumn })
        url_column          = $(if ([string]::IsNullOrWhiteSpace($urlColumn)) { "" } else { $urlColumn })
        slug_column         = $(if ([string]::IsNullOrWhiteSpace($slugColumn)) { "" } else { $slugColumn })
        staleness_column    = $(if ([string]::IsNullOrWhiteSpace($stalenessColumn)) { "" } else { $stalenessColumn })
        completeness_columns = $completenessColumns
    }
    metrics       = [PSCustomObject]@{
        row_count                    = $rowCount
        completeness_count           = $completenessCount
        completeness_pct             = $completenessPct
        duplicate_count              = $duplicateCount
        duplicate_pct                = $duplicatePct
        stale_count                  = $staleCount
        stale_pct                    = $stalePct
        stale_threshold_utc          = $staleThresholdUtc.ToString("o")
        completeness_required_fields = $completenessColumns.Count
        duplicate_group_count        = $duplicateGroupCount
    }
    checks        = $checks
    parse_error   = $parseError
    incomplete_samples = $incompleteSamples
    duplicate_samples  = $duplicateSamples
    stale_samples      = $staleSamples
    output_artifacts = [PSCustomObject]@{
        requested_output_json = $OutputJsonPath
        output_json = $outputJsonResolved
        output_json_timestamped = $outputJsonTimestamped
    }
}

Write-Host ("All-Sites CSV Quality Gate: {0}" -f $status)
Write-Host ("Input: {0}" -f $resolvedInputCsvPath)
Write-Host ("Input resolution: {0}" -f $inputCsvResolution.resolution_mode)
Write-Host ("Rows: {0}" -f $rowCount)
Write-Host ("Thresholds -> MinCompletenessPct: {0}, MaxDuplicatePct: {1}, MaxStalenessDays: {2}" -f $MinCompletenessPct, $MaxDuplicatePct, $MaxStalenessDays)
foreach ($check in $checks) {
    $prefix = if ($check.passed) { "[PASS]" } else { "[FAIL]" }
    Write-Host ("{0} {1}: {2}" -f $prefix, $check.name, $check.message)
}

$json = $result | ConvertTo-Json -Depth 12
Write-Output $json

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $outputDir = Split-Path -Parent $outputJsonResolved
    if ([string]::IsNullOrWhiteSpace($outputDir)) {
        $outputDir = (Get-Location).Path
    }
    if (-not (Test-Path -LiteralPath $outputDir)) {
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    }

    Set-Content -LiteralPath $outputJsonResolved -Value $json -Encoding UTF8
    Write-Host ("Wrote JSON report to: {0}" -f $outputJsonResolved)

    if (-not [string]::IsNullOrWhiteSpace($outputJsonTimestamped)) {
        Set-Content -LiteralPath $outputJsonTimestamped -Value $json -Encoding UTF8
        Write-Host ("Wrote timestamped JSON report to: {0}" -f $outputJsonTimestamped)
    }
}

if ($status -eq "FAIL") {
    exit 1
}

exit 0
