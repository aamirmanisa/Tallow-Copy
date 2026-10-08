[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputCsvPath,
    [double]$MaxMissingRankPct = 35,
    [double]$MaxDuplicatePct = 5,
    [int]$RequireMinRows = 1000,
    [ValidateSet("common_equity_core", "all_rows")]
    [string]$RankEligibilityMode = "common_equity_core",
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

function Normalize-Text {
    param([object]$Value)
    if ($null -eq $Value) {
        return ""
    }

    return ([string]$Value).Trim()
}

function Get-NormalizedTicker {
    param([object]$Value)

    $ticker = Normalize-Text -Value $Value
    if ([string]::IsNullOrWhiteSpace($ticker)) {
        return ""
    }

    return $ticker.Trim().ToUpperInvariant()
}

function Test-RankEligibleForMissingRatio {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Row,
        [string]$TickerColumn,
        [string]$TypeColumn,
        [Parameter(Mandatory = $true)]
        [string]$Mode
    )

    if ($Mode -eq "all_rows") {
        return [PSCustomObject]@{
            eligible = $true
            reason   = "all_rows_mode"
        }
    }

    $ticker = if (-not [string]::IsNullOrWhiteSpace($TickerColumn)) { Get-NormalizedTicker -Value $Row.$TickerColumn } else { "" }
    if ([string]::IsNullOrWhiteSpace($ticker)) {
        return [PSCustomObject]@{
            eligible = $false
            reason   = "empty_ticker"
        }
    }

    $securityType = if (-not [string]::IsNullOrWhiteSpace($TypeColumn)) { (Normalize-Text -Value $Row.$TypeColumn).ToLowerInvariant() } else { "" }
    if ($securityType -in @("etf", "mutual_fund", "fund", "index", "crypto", "bond")) {
        return [PSCustomObject]@{
            eligible = $false
            reason   = "type_excluded_$securityType"
        }
    }

    if ($ticker.Length -gt 4) {
        return [PSCustomObject]@{
            eligible = $false
            reason   = "ticker_len_gt_4"
        }
    }

    if ($ticker -notmatch "^[A-Z]{1,4}$") {
        return [PSCustomObject]@{
            eligible = $false
            reason   = "ticker_non_alpha_or_special"
        }
    }

    $terminal = $ticker.Substring($ticker.Length - 1, 1)
    if ($terminal -in @("W", "U", "R", "P", "Q", "Y", "Z")) {
        return [PSCustomObject]@{
            eligible = $false
            reason   = "ticker_terminal_suffix_excluded"
        }
    }

    return [PSCustomObject]@{
        eligible = $true
        reason   = "common_equity_core"
    }
}

$checks = New-Object System.Collections.Generic.List[object]
$invalidRankSamples = New-Object System.Collections.Generic.List[object]

$resolvedInputCsvPath = $InputCsvPath
try {
    $resolved = Resolve-Path -LiteralPath $InputCsvPath -ErrorAction Stop
    $resolvedInputCsvPath = $resolved.Path
} catch {
    # Keep original path in output when resolution fails.
}

$fileExists = Test-Path -LiteralPath $InputCsvPath -PathType Leaf
$checks.Add((New-CheckResult -Name "file_exists" -Passed $fileExists -Message $(if ($fileExists) { "Input file exists." } else { "Input file does not exist." })))

$rows = @()
$parseError = $null
if ($fileExists) {
    try {
        $rows = @(Import-Csv -LiteralPath $InputCsvPath -ErrorAction Stop)
    } catch {
        $parseError = $_.Exception.Message
    }
}

$parseable = $fileExists -and ($null -eq $parseError)
$checks.Add((New-CheckResult -Name "csv_parseable" -Passed $parseable -Message $(if ($parseable) { "CSV parsed successfully." } else { "CSV parsing failed." })))

$rowCount = if ($parseable) { $rows.Count } else { 0 }
$hasMinRows = $parseable -and ($rowCount -ge $RequireMinRows)
$checks.Add((New-CheckResult -Name "min_rows" -Passed $hasMinRows -Message ("Rows: {0}. Required minimum: {1}." -f $rowCount, $RequireMinRows) -Metric $rowCount -Threshold $RequireMinRows))

$tickerColumn = $null
$rankColumn = $null
$rankReasonColumn = $null
$typeColumn = $null
$duplicateTickerCount = 0
$duplicateTickerPct = 0.0
$missingRankCountAllRows = 0
$missingRankPctAllRows = 0.0
$missingRankCountEligibleRows = 0
$missingRankPctEligibleRows = 0.0
$rankEligibleRowCount = 0
$rankIneligibleRowCount = 0
$rankEligibilityReasonCounts = @{}
$missingRankWithoutReasonCount = 0
$invalidRankCount = 0

if ($parseable -and $rowCount -gt 0) {
    $availableColumns = @($rows[0].PSObject.Properties.Name)

    $tickerColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("ticker", "symbol", "Ticker", "Symbol")
    if (-not $tickerColumn) {
        $tickerColumn = $availableColumns | Where-Object { $_ -match "(?i)ticker|symbol" } | Select-Object -First 1
    }

    $rankColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("zacks_rank", "zacksrank", "rank", "Rank", "ZacksRank", "Zacks_Rank")
    if (-not $rankColumn) {
        $rankColumn = $availableColumns | Where-Object { $_ -match "(?i)zacks.*rank|^rank$" } | Select-Object -First 1
    }

    $typeColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("type", "asset_type", "security_type", "ticker_type", "Type")
    if (-not $typeColumn) {
        $typeColumn = $availableColumns | Where-Object { $_ -match "(?i)^type$|asset.*type|security.*type|ticker.*type" } | Select-Object -First 1
    }

    $rankReasonColumn = Get-ColumnName -AvailableColumns $availableColumns -Candidates @("rank_reason", "RankReason", "missing_rank_reason", "reason", "Reason")
    if (-not $rankReasonColumn) {
        $rankReasonColumn = $availableColumns | Where-Object { $_ -match "(?i)rank.*reason|missing.*reason|^reason$" } | Select-Object -First 1
    }

    $hasTickerColumn = -not [string]::IsNullOrWhiteSpace($tickerColumn)
    $hasRankColumn = -not [string]::IsNullOrWhiteSpace($rankColumn)
    $hasTypeColumn = -not [string]::IsNullOrWhiteSpace($typeColumn)
    $checks.Add((New-CheckResult -Name "ticker_column_present" -Passed $hasTickerColumn -Message $(if ($hasTickerColumn) { "Ticker column detected: $tickerColumn" } else { "Ticker column not found." })))
    $checks.Add((New-CheckResult -Name "rank_column_present" -Passed $hasRankColumn -Message $(if ($hasRankColumn) { "Rank column detected: $rankColumn" } else { "Rank column not found." })))
    $checks.Add((New-CheckResult -Name "type_column_present" -Passed $hasTypeColumn -Message $(if ($hasTypeColumn) { "Type column detected: $typeColumn" } else { "Type column not found; eligibility falls back to symbol heuristics." })))

    if ($hasTickerColumn) {
        $normalizedTickers = foreach ($row in $rows) {
            $ticker = Normalize-Text -Value $row.$tickerColumn
            if (-not [string]::IsNullOrWhiteSpace($ticker)) {
                $ticker.ToUpperInvariant()
            }
        }

        $duplicateTickerCount = ($normalizedTickers | Group-Object | Where-Object { $_.Count -gt 1 } | ForEach-Object { $_.Count - 1 } | Measure-Object -Sum).Sum
        if ($null -eq $duplicateTickerCount) {
            $duplicateTickerCount = 0
        }

        if ($rowCount -gt 0) {
            $duplicateTickerPct = [math]::Round(($duplicateTickerCount / $rowCount) * 100, 4)
        }

        $duplicatePass = $duplicateTickerPct -le $MaxDuplicatePct
        $checks.Add((New-CheckResult -Name "duplicate_ticker_ratio" -Passed $duplicatePass -Message ("Duplicate tickers: {0} ({1}%). Max allowed: {2}%." -f $duplicateTickerCount, $duplicateTickerPct, $MaxDuplicatePct) -Metric $duplicateTickerPct -Threshold $MaxDuplicatePct))
    } else {
        $checks.Add((New-CheckResult -Name "duplicate_ticker_ratio" -Passed $false -Message "Cannot compute duplicate ratio without a ticker column."))
    }

    if ($hasRankColumn) {
        for ($i = 0; $i -lt $rows.Count; $i++) {
            $row = $rows[$i]
            $rankRaw = Normalize-Text -Value $row.$rankColumn
            $eligibility = Test-RankEligibleForMissingRatio -Row $row -TickerColumn $tickerColumn -TypeColumn $typeColumn -Mode $RankEligibilityMode

            if ($eligibility.eligible) {
                $rankEligibleRowCount++
            } else {
                $rankIneligibleRowCount++
                $reasonKey = [string]$eligibility.reason
                if ([string]::IsNullOrWhiteSpace($reasonKey)) {
                    $reasonKey = "unknown"
                }
                if ($rankEligibilityReasonCounts.ContainsKey($reasonKey)) {
                    $rankEligibilityReasonCounts[$reasonKey] = [int]$rankEligibilityReasonCounts[$reasonKey] + 1
                } else {
                    $rankEligibilityReasonCounts[$reasonKey] = 1
                }
            }

            if ([string]::IsNullOrWhiteSpace($rankRaw)) {
                $missingRankCountAllRows++
                if ($eligibility.eligible) {
                    $missingRankCountEligibleRows++
                }
                $hasReason = $false
                if (-not [string]::IsNullOrWhiteSpace($rankReasonColumn)) {
                    $reasonRaw = Normalize-Text -Value $row.$rankReasonColumn
                    $hasReason = -not [string]::IsNullOrWhiteSpace($reasonRaw)
                }

                if (-not $hasReason) {
                    $missingRankWithoutReasonCount++
                }

                continue
            }

            if ($rankRaw -notmatch "^[1-5]$") {
                $invalidRankCount++
                if ($invalidRankSamples.Count -lt 20) {
                    $tickerSample = if ($tickerColumn) { Normalize-Text -Value $row.$tickerColumn } else { "" }
                    $invalidRankSamples.Add([PSCustomObject]@{
                            row_index = $i + 1
                            ticker    = $tickerSample
                            rank      = $rankRaw
                        })
                }
            }
        }

        if ($rowCount -gt 0) {
            $missingRankPctAllRows = [math]::Round(($missingRankCountAllRows / $rowCount) * 100, 4)
        }
        if ($rankEligibleRowCount -gt 0) {
            $missingRankPctEligibleRows = [math]::Round(($missingRankCountEligibleRows / $rankEligibleRowCount) * 100, 4)
        }

        $missingRankPass = ($rankEligibleRowCount -gt 0) -and ($missingRankPctEligibleRows -le $MaxMissingRankPct)
        $checks.Add((New-CheckResult -Name "missing_rank_ratio" -Passed $missingRankPass -Message ("Missing rank in eligibility scope '{0}': {1}/{2} ({3}%). Max allowed: {4}%." -f $RankEligibilityMode, $missingRankCountEligibleRows, $rankEligibleRowCount, $missingRankPctEligibleRows, $MaxMissingRankPct) -Metric $missingRankPctEligibleRows -Threshold $MaxMissingRankPct))
        $checks.Add((New-CheckResult -Name "missing_rank_ratio_all_rows_observed" -Passed $true -Message ("Observed across all rows (informational): {0}/{1} ({2}%)." -f $missingRankCountAllRows, $rowCount, $missingRankPctAllRows) -Metric $missingRankPctAllRows))

        $rankValuesPass = ($invalidRankCount -eq 0) -and ($missingRankWithoutReasonCount -eq 0)
        $checks.Add((New-CheckResult -Name "rank_values_allowed" -Passed $rankValuesPass -Message ("Invalid rank values: {0}. Missing rank without reason: {1}." -f $invalidRankCount, $missingRankWithoutReasonCount) -Metric @{ invalid_rank_count = $invalidRankCount; missing_rank_without_reason_count = $missingRankWithoutReasonCount }))
    } else {
        $checks.Add((New-CheckResult -Name "missing_rank_ratio" -Passed $false -Message "Cannot compute missing rank ratio without a rank column."))
        $checks.Add((New-CheckResult -Name "rank_values_allowed" -Passed $false -Message "Cannot validate rank values without a rank column."))
    }
} else {
    if (-not $parseable) {
        $checks.Add((New-CheckResult -Name "duplicate_ticker_ratio" -Passed $false -Message "Skipped because CSV was not parseable."))
        $checks.Add((New-CheckResult -Name "missing_rank_ratio" -Passed $false -Message "Skipped because CSV was not parseable."))
        $checks.Add((New-CheckResult -Name "rank_values_allowed" -Passed $false -Message "Skipped because CSV was not parseable."))
    } elseif ($rowCount -eq 0) {
        $checks.Add((New-CheckResult -Name "duplicate_ticker_ratio" -Passed $true -Message "No rows to evaluate; duplicate ratio is 0%."))
        $checks.Add((New-CheckResult -Name "missing_rank_ratio" -Passed $true -Message "No rows to evaluate; missing rank ratio is 0%."))
        $checks.Add((New-CheckResult -Name "rank_values_allowed" -Passed $true -Message "No rows to evaluate; rank domain check passed vacuously."))
    }
}

$failedChecks = @($checks | Where-Object { -not $_.passed })
$status = if ($failedChecks.Count -eq 0) { "PASS" } else { "FAIL" }

$result = [PSCustomObject]@{
    timestamp_utc = [DateTime]::UtcNow.ToString("o")
    status        = $status
    input_csv     = $resolvedInputCsvPath
    settings      = [PSCustomObject]@{
        max_missing_rank_pct = $MaxMissingRankPct
        max_duplicate_pct    = $MaxDuplicatePct
        require_min_rows     = $RequireMinRows
        rank_eligibility_mode = $RankEligibilityMode
    }
    columns       = [PSCustomObject]@{
        ticker_column      = $tickerColumn
        rank_column        = $rankColumn
        rank_reason_column = $rankReasonColumn
        type_column        = $typeColumn
    }
    eligibility   = [PSCustomObject]@{
        mode                     = $RankEligibilityMode
        eligible_row_count       = $rankEligibleRowCount
        ineligible_row_count     = $rankIneligibleRowCount
        ineligible_reason_counts = $rankEligibilityReasonCounts
    }
    metrics       = [PSCustomObject]@{
        row_count                          = $rowCount
        duplicate_ticker_count             = $duplicateTickerCount
        duplicate_ticker_pct               = $duplicateTickerPct
        missing_rank_count                 = $missingRankCountEligibleRows
        missing_rank_pct                   = $missingRankPctEligibleRows
        missing_rank_count_all_rows        = $missingRankCountAllRows
        missing_rank_pct_all_rows          = $missingRankPctAllRows
        missing_rank_count_eligible_rows   = $missingRankCountEligibleRows
        missing_rank_pct_eligible_rows     = $missingRankPctEligibleRows
        rank_eligible_row_count            = $rankEligibleRowCount
        rank_ineligible_row_count          = $rankIneligibleRowCount
        invalid_rank_count                 = $invalidRankCount
        missing_rank_without_reason_count  = $missingRankWithoutReasonCount
    }
    checks        = $checks
    parse_error   = $parseError
    invalid_rank_samples = $invalidRankSamples
}

Write-Host ("Zacks CSV Quality Gate: {0}" -f $status)
Write-Host ("Input: {0}" -f $resolvedInputCsvPath)
Write-Host ("Rows: {0}" -f $rowCount)
Write-Host ("Thresholds -> MinRows: {0}, MaxDuplicatePct: {1}, MaxMissingRankPct: {2}, RankEligibilityMode: {3}" -f $RequireMinRows, $MaxDuplicatePct, $MaxMissingRankPct, $RankEligibilityMode)
foreach ($check in $checks) {
    $prefix = if ($check.passed) { "[PASS]" } else { "[FAIL]" }
    Write-Host ("{0} {1}: {2}" -f $prefix, $check.name, $check.message)
}

$json = $result | ConvertTo-Json -Depth 12
Write-Output $json

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $outputDir = Split-Path -Parent $OutputJsonPath
    if (-not [string]::IsNullOrWhiteSpace($outputDir) -and -not (Test-Path -LiteralPath $outputDir)) {
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    }

    Set-Content -LiteralPath $OutputJsonPath -Value $json -Encoding UTF8
    Write-Host ("Wrote JSON report to: {0}" -f $OutputJsonPath)
}

if ($status -eq "FAIL") {
    exit 1
}

exit 0
