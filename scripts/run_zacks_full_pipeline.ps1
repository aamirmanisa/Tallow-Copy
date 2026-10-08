[CmdletBinding()]
param(
    [string]$RepoRoot = "",

    [string]$PreflightScriptPath = "",
    [string]$SmokeScriptPath = "",
    [string]$MegaDumpScriptPath = "",
    [string]$BackfillScriptPath = "",
    [string]$QualityGateScriptPath = "",

    [string]$TallowCommand = "tallow",

    [string]$FullCsvPath = "",
    [string]$BackfillSeedSheetPath = "",
    [string]$BackfillCsvPath = "",
    [string]$MergedCsvPath = "",
    [string]$CanonicalMergedCsvPath = "",
    [string]$CanonicalMergeSummaryPath = "",
    [string]$CanonicalCompletenessJsonPath = "",
    [string]$CanonicalRankPolicyJsonPath = "",
    [string]$QualityJsonPath = "",
    [string]$PreflightSummaryJsonPath = "",
    [string]$PreflightSummaryTextPath = "",
    [string]$PipelineSummaryJsonPath = "",
    [string]$PipelineSummaryTextPath = "",

    [string]$ApiBaseUrl = "",
    [string]$ProxyTier = "direct",
    [string]$SampleUrl = "",

    [ValidateRange(1, 300)]
    [int]$PreflightTimeoutSeconds = 20,

    [double]$MaxMissingRankPct = 35,
    [double]$MaxDuplicatePct = 5,
    [int]$RequireMinRows = 1000,
    [ValidateSet("common_equity_core", "all_rows")]
    [string]$RankEligibilityMode = "common_equity_core",
    [string]$CanonicalMergeScriptPath = "",

    [switch]$SkipPreflight,
    [switch]$AcknowledgePreflightBypass,
    [switch]$SkipSmoke,
    [switch]$SkipBackfill,
    [switch]$FailOnCanonicalPolicyViolation,
    [switch]$Strict
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
# Keep native stderr as non-terminating so Rust warnings do not abort orchestration.
$PSNativeCommandUseErrorActionPreference = $false

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

$defaultRepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = $defaultRepoRoot
}

if ([string]::IsNullOrWhiteSpace($PreflightScriptPath)) {
    $PreflightScriptPath = Join-Path $RepoRoot "tallow-search\scripts\zacks_preflight.ps1"
}
if ([string]::IsNullOrWhiteSpace($SmokeScriptPath)) {
    $SmokeScriptPath = Join-Path $RepoRoot "tallow-search\scripts\zacks_level_smoke.ps1"
}
if ([string]::IsNullOrWhiteSpace($MegaDumpScriptPath)) {
    $MegaDumpScriptPath = Join-Path $RepoRoot "scripts\zacks_mega_dump.tl"
}
if ([string]::IsNullOrWhiteSpace($BackfillScriptPath)) {
    $BackfillScriptPath = Join-Path $RepoRoot "scripts\zacks_fill_missing_turbo.tl"
}
if ([string]::IsNullOrWhiteSpace($QualityGateScriptPath)) {
    $QualityGateScriptPath = Join-Path $RepoRoot "scripts\zacks_quality_gate.ps1"
}
if ([string]::IsNullOrWhiteSpace($FullCsvPath)) {
    $FullCsvPath = Join-Path $RepoRoot "zacks_mega_dump.csv"
}
if ([string]::IsNullOrWhiteSpace($BackfillSeedSheetPath)) {
    $BackfillSeedSheetPath = Join-Path $RepoRoot "zacks_mega_sheet.csv"
}
if ([string]::IsNullOrWhiteSpace($BackfillCsvPath)) {
    $BackfillCsvPath = Join-Path $RepoRoot "zacks_missing_backfill_turbo.csv"
}
if ([string]::IsNullOrWhiteSpace($MergedCsvPath)) {
    $MergedCsvPath = Join-Path $RepoRoot "zacks_mega_sheet.csv"
}
if ([string]::IsNullOrWhiteSpace($CanonicalMergedCsvPath)) {
    $CanonicalMergedCsvPath = Join-Path $RepoRoot "zacks_mega_all_in_one_30kplus.csv"
}
if ([string]::IsNullOrWhiteSpace($CanonicalMergeSummaryPath)) {
    $CanonicalMergeSummaryPath = Join-Path $RepoRoot "zacks_mega_all_in_one_30kplus_summary.txt"
}
if ([string]::IsNullOrWhiteSpace($CanonicalCompletenessJsonPath)) {
    $CanonicalCompletenessJsonPath = Join-Path $RepoRoot "zacks_mega_all_in_one_30kplus_completeness_dashboard.json"
}
if ([string]::IsNullOrWhiteSpace($CanonicalRankPolicyJsonPath)) {
    $CanonicalRankPolicyJsonPath = Join-Path $RepoRoot "zacks_mega_all_in_one_30kplus_rank_policy_report.json"
}
if ([string]::IsNullOrWhiteSpace($QualityJsonPath)) {
    $QualityJsonPath = Join-Path $RepoRoot "zacks_quality_gate_report.json"
}
if ([string]::IsNullOrWhiteSpace($PreflightSummaryJsonPath)) {
    $PreflightSummaryJsonPath = Join-Path $RepoRoot "zacks_preflight_summary.json"
}
if ([string]::IsNullOrWhiteSpace($PreflightSummaryTextPath)) {
    $PreflightSummaryTextPath = Join-Path $RepoRoot "zacks_preflight_summary.txt"
}
if ([string]::IsNullOrWhiteSpace($PipelineSummaryJsonPath)) {
    $PipelineSummaryJsonPath = Join-Path $RepoRoot "zacks_full_pipeline_summary.json"
}
if ([string]::IsNullOrWhiteSpace($PipelineSummaryTextPath)) {
    $PipelineSummaryTextPath = Join-Path $RepoRoot "zacks_full_pipeline_summary.txt"
}
if ([string]::IsNullOrWhiteSpace($CanonicalMergeScriptPath)) {
    $CanonicalMergeScriptPath = Join-Path $RepoRoot "scripts\merge_mega_sheet_all_sites.ps1"
}

$script:HardFailure = $false
$EXIT_SUCCESS = 0
$EXIT_GENERIC_HARD_FAILURE = 1
$EXIT_BOOTSTRAP_FAILED = 10
$EXIT_PREFLIGHT_BLOCKED = 20
$EXIT_PREFLIGHT_BYPASS_NOT_ACKED = 21
$EXIT_FULL_RUN_FAILED = 30
$EXIT_SEED_SHEET_FAILED = 31
$EXIT_MERGE_FAILED = 32
$EXIT_QUALITY_GATE_FAILED = 33
$script:ExitCode = $EXIT_SUCCESS
$stepResults = New-Object System.Collections.Generic.List[object]
$preflightSummaryData = $null

function Resolve-FullPath {
    param([Parameter(Mandatory = $true)][string]$PathValue)
    return [System.IO.Path]::GetFullPath($PathValue)
}

function Set-FirstFailureExitCode {
    param([Parameter(Mandatory = $true)][int]$Code)

    if ($Code -le 0) {
        return
    }

    if ($script:ExitCode -eq $EXIT_SUCCESS) {
        $script:ExitCode = $Code
    }
}

function Add-StepResult {
    param(
        [Parameter(Mandatory = $true)][string]$Step,
        [Parameter(Mandatory = $true)][string]$Status,
        [Parameter(Mandatory = $true)][string]$Message
    )

    $stepResults.Add([PSCustomObject]@{
            step    = $Step
            status  = $Status
            message = $Message
        }) | Out-Null
}

function Report-Issue {
    param(
        [Parameter(Mandatory = $true)][string]$Step,
        [Parameter(Mandatory = $true)][string]$Message,
        [int]$ExitCode = $EXIT_GENERIC_HARD_FAILURE,
        [switch]$Hard
    )

    if ($Hard.IsPresent) {
        Write-Host "[ERROR] $Message"
        $script:HardFailure = $true
        Set-FirstFailureExitCode -Code $ExitCode
        Add-StepResult -Step $Step -Status "FAIL" -Message $Message
    }
    else {
        Write-Warning $Message
        Add-StepResult -Step $Step -Status "WARN" -Message $Message
    }
}

function Confirm-FilePath {
    param(
        [Parameter(Mandatory = $true)][string]$Step,
        [Parameter(Mandatory = $true)][string]$PathValue,
        [int]$FailureExitCode = $EXIT_GENERIC_HARD_FAILURE,
        [switch]$Required
    )

    if (Test-Path -LiteralPath $PathValue -PathType Leaf) {
        return $true
    }

    $message = "${Step}: missing file '$PathValue'."
    $hard = $Required.IsPresent -or $Strict.IsPresent
    Report-Issue -Step $Step -Message $message -ExitCode $FailureExitCode -Hard:$hard
    return $false
}

function Confirm-Command {
    param(
        [Parameter(Mandatory = $true)][string]$Step,
        [Parameter(Mandatory = $true)][string]$CommandName,
        [int]$FailureExitCode = $EXIT_GENERIC_HARD_FAILURE,
        [switch]$Required
    )

    $cmd = Get-Command -Name $CommandName -ErrorAction SilentlyContinue
    if ($null -ne $cmd) {
        return $cmd.Source
    }

    $message = "${Step}: command '$CommandName' was not found in PATH."
    $hard = $Required.IsPresent -or $Strict.IsPresent
    Report-Issue -Step $Step -Message $message -ExitCode $FailureExitCode -Hard:$hard
    return $null
}

function Test-TallowSupportsRun {
    param(
        [Parameter(Mandatory = $true)][string]$CommandPath
    )

    try {
        $output = & $CommandPath "run" "--help" 2>&1 | Out-String
        $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE }
        if ($exitCode -ne 0) {
            return $false
        }

        return ($output -match "(?im)^\s*Usage:\s+.*\srun\b")
    }
    catch {
        return $false
    }
}

function Resolve-TallowInvocation {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRootPath,
        [Parameter(Mandatory = $true)][string]$PreferredCommand,
        [Parameter(Mandatory = $true)][int]$FailureExitCode
    )

    $localCandidates = @(
        (Join-Path $RepoRootPath "target\release\tallow.exe"),
        (Join-Path $RepoRootPath "target\debug\tallow.exe")
    )

    foreach ($candidate in $localCandidates) {
        if ((Test-Path -LiteralPath $candidate -PathType Leaf) -and (Test-TallowSupportsRun -CommandPath $candidate)) {
            return [PSCustomObject]@{
                command_path = $candidate
                args_prefix  = @("run")
                source       = "local"
            }
        }
    }

    $preferredPath = Confirm-Command -Step "Bootstrap" -CommandName $PreferredCommand -FailureExitCode $FailureExitCode -Required
    if ($null -ne $preferredPath -and (Test-TallowSupportsRun -CommandPath $preferredPath)) {
        return [PSCustomObject]@{
            command_path = $preferredPath
            args_prefix  = @("run")
            source       = "path"
        }
    }

    $cargoPath = Confirm-Command -Step "Bootstrap" -CommandName "cargo" -FailureExitCode $FailureExitCode -Required
    if ($null -ne $cargoPath) {
        return [PSCustomObject]@{
            command_path = $cargoPath
            args_prefix  = @("run", "-p", "tallow", "--bin", "tallow", "--", "run")
            source       = "cargo"
        }
    }

    return $null
}

function Invoke-ExternalStep {
    param(
        [Parameter(Mandatory = $true)][string]$Step,
        [Parameter(Mandatory = $true)][string]$CommandPath,
        [string[]]$Arguments = @(),
        [string]$WorkingDirectory = "",
        [int]$FailureExitCode = $EXIT_GENERIC_HARD_FAILURE,
        [switch]$Required,
        [switch]$WarnOnlyOnFailure
    )

    Write-Host ""
    Write-Host "=== $Step ==="

    $stopwatch = [System.Diagnostics.Stopwatch]::StartNew()
    $exceptionMessage = ""
    $exitCode = -1
    $commandOutput = @()

    try {
        if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
            Push-Location $WorkingDirectory
        }

        $previousErrorActionPreference = $ErrorActionPreference
        $previousNativeErrorPreference = $PSNativeCommandUseErrorActionPreference
        $ErrorActionPreference = "Continue"
        $PSNativeCommandUseErrorActionPreference = $false
        try {
            $commandOutput = & $CommandPath @Arguments 2>&1
        }
        finally {
            $ErrorActionPreference = $previousErrorActionPreference
            $PSNativeCommandUseErrorActionPreference = $previousNativeErrorPreference
        }
        $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE }
    }
    catch {
        $exceptionMessage = $_.Exception.Message
        $exitCode = -1
    }
    finally {
        if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
            Pop-Location
        }
        $stopwatch.Stop()
    }

    if ($null -ne $commandOutput -and @($commandOutput).Count -gt 0) {
        foreach ($line in $commandOutput) {
            Write-Host $line
        }
    }

    if ($exitCode -eq 0) {
        Add-StepResult -Step $Step -Status "PASS" -Message ("completed in {0} ms" -f $stopwatch.ElapsedMilliseconds)
        return $true
    }

    $details = if ([string]::IsNullOrWhiteSpace($exceptionMessage)) {
        "exit code $exitCode"
    }
    else {
        "exception: $exceptionMessage"
    }

    $message = "$Step failed with $details."
    $hardFailure = $Required.IsPresent -or $Strict.IsPresent -or (-not $WarnOnlyOnFailure.IsPresent)
    Report-Issue -Step $Step -Message $message -ExitCode $FailureExitCode -Hard:$hardFailure
    return $false
}

function Normalize-ColumnName {
    param([string]$Name)

    if ([string]::IsNullOrWhiteSpace($Name)) {
        return ""
    }

    $trimmed = $Name.Trim()
    $trimmed = $trimmed.Trim([char]0xFEFF, [char]0x200B, [char]0x00A0)
    $normalized = $trimmed.ToLowerInvariant()
    $normalized = ($normalized -replace "[^a-z0-9]", "")
    return $normalized
}

function Convert-RowValueToString {
    param([AllowNull()]$Value)

    if ($null -eq $Value) {
        return ""
    }

    if ($Value -is [string]) {
        return $Value.Trim()
    }

    if (($Value -is [System.Collections.IEnumerable]) -and -not ($Value -is [string])) {
        $parts = New-Object System.Collections.Generic.List[string]
        foreach ($item in $Value) {
            if ($null -eq $item) {
                continue
            }

            $text = ([string]$item).Trim()
            if (-not [string]::IsNullOrWhiteSpace($text)) {
                $parts.Add($text)
            }
        }

        if ($parts.Count -gt 0) {
            return ($parts -join ";")
        }

        return ""
    }

    return ([string]$Value).Trim()
}

function New-RowLookupMap {
    param([AllowNull()][object]$Row)

    $lookup = @{}
    if ($null -eq $Row) {
        return $lookup
    }

    foreach ($prop in @($Row.PSObject.Properties)) {
        if ($null -eq $prop) {
            continue
        }

        $normalizedName = Normalize-ColumnName -Name ([string]$prop.Name)
        if ([string]::IsNullOrWhiteSpace($normalizedName) -or $lookup.ContainsKey($normalizedName)) {
            continue
        }

        $lookup[$normalizedName] = Convert-RowValueToString -Value $prop.Value
    }

    if ($Row -is [System.Collections.IDictionary]) {
        foreach ($entry in @($Row.GetEnumerator())) {
            if ($null -eq $entry -or $null -eq $entry.Key) {
                continue
            }

            $normalizedName = Normalize-ColumnName -Name ([string]$entry.Key)
            if ([string]::IsNullOrWhiteSpace($normalizedName) -or $lookup.ContainsKey($normalizedName)) {
                continue
            }

            $lookup[$normalizedName] = Convert-RowValueToString -Value $entry.Value
        }
    }

    return $lookup
}

function Get-RowValueFromLookup {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Lookup,
        [Parameter(Mandatory = $true)][string[]]$Candidates
    )

    foreach ($candidate in $Candidates) {
        if ([string]::IsNullOrWhiteSpace($candidate)) {
            continue
        }

        $normalizedCandidate = Normalize-ColumnName -Name $candidate
        if ([string]::IsNullOrWhiteSpace($normalizedCandidate)) {
            continue
        }

        if ($Lookup.ContainsKey($normalizedCandidate)) {
            return [string]$Lookup[$normalizedCandidate]
        }
    }

    return ""
}

function Get-RowValue {
    param(
        [Parameter(Mandatory = $true)][AllowNull()][object]$Row,
        [Parameter(Mandatory = $true)][string[]]$Candidates
    )

    if ($null -eq $Row) {
        return ""
    }

    $normalizedCandidates = @{}
    foreach ($candidate in $Candidates) {
        if ([string]::IsNullOrWhiteSpace($candidate)) {
            continue
        }

        $normalizedCandidate = Normalize-ColumnName -Name $candidate
        if (-not [string]::IsNullOrWhiteSpace($normalizedCandidate) -and -not $normalizedCandidates.ContainsKey($normalizedCandidate)) {
            $normalizedCandidates[$normalizedCandidate] = $true
        }
    }

    $properties = @($Row.PSObject.Properties)
    foreach ($prop in $properties) {
        if ($null -eq $prop) {
            continue
        }

        $propName = [string]$prop.Name
        if ([string]::IsNullOrWhiteSpace($propName)) {
            continue
        }

        $isMatch = $false
        foreach ($candidate in $Candidates) {
            if (-not [string]::IsNullOrWhiteSpace($candidate) -and ($propName -ieq $candidate)) {
                $isMatch = $true
                break
            }
        }

        if (-not $isMatch) {
            $normalizedName = Normalize-ColumnName -Name $propName
            $isMatch = $normalizedCandidates.ContainsKey($normalizedName)
        }

        if ($isMatch) {
            return Convert-RowValueToString -Value $prop.Value
        }
    }

    if ($Row -is [System.Collections.IDictionary]) {
        foreach ($key in @($Row.Keys)) {
            if ($null -eq $key) {
                continue
            }

            $keyName = [string]$key
            $isMatch = $false
            foreach ($candidate in $Candidates) {
                if (-not [string]::IsNullOrWhiteSpace($candidate) -and ($keyName -ieq $candidate)) {
                    $isMatch = $true
                    break
                }
            }

            if (-not $isMatch) {
                $normalizedName = Normalize-ColumnName -Name $keyName
                $isMatch = $normalizedCandidates.ContainsKey($normalizedName)
            }

            if ($isMatch) {
                return Convert-RowValueToString -Value $Row[$key]
            }
        }
    }

    return ""
}

function Get-FirstNonEmptyValue {
    param([string[]]$Values)

    foreach ($value in $Values) {
        if (-not [string]::IsNullOrWhiteSpace($value)) {
            return $value.Trim()
        }
    }

    return ""
}

function Get-NumericScore {
    param([string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value)) {
        return 0.0
    }

    $parsed = 0.0
    if ([double]::TryParse($Value, [System.Globalization.NumberStyles]::Float, [System.Globalization.CultureInfo]::InvariantCulture, [ref]$parsed)) {
        return $parsed
    }
    if ([double]::TryParse($Value, [ref]$parsed)) {
        return $parsed
    }

    return 0.0
}

function Append-UniqueToken {
    param(
        [string]$Existing,
        [string]$Token
    )

    if ([string]::IsNullOrWhiteSpace($Token)) {
        return Get-FirstNonEmptyValue -Values @($Existing)
    }

    $tokens = New-Object System.Collections.Generic.List[string]
    if (-not [string]::IsNullOrWhiteSpace($Existing)) {
        foreach ($piece in ($Existing -split ";")) {
            $trimmed = $piece.Trim()
            if (-not [string]::IsNullOrWhiteSpace($trimmed) -and -not ($tokens -contains $trimmed)) {
                $tokens.Add($trimmed)
            }
        }
    }

    if (-not ($tokens -contains $Token)) {
        $tokens.Add($Token)
    }

    return ($tokens -join ";")
}

function Convert-ToMergeCandidate {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][int]$RowIndex,
        [Parameter(Mandatory = $true)][string]$SourceTag,
        [Parameter(Mandatory = $true)][string]$DefaultSourceFile
    )

    $rowLookup = New-RowLookupMap -Row $Row

    $symbolRaw = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @(
        "symbol",
        "ticker",
        "ticker_symbol",
        "symbol_ticker",
        "security_symbol",
        "stock_symbol",
        "instrument_symbol"
    )
    if ([string]::IsNullOrWhiteSpace($symbolRaw)) {
        return $null
    }

    $symbol = $symbolRaw.Trim().ToUpperInvariant()
    $type = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("type", "ticker_type", "asset_type", "security_type")
    $rank = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("zacks_rank", "rank")
    $rankText = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("zacks_rank_text", "rank_text")
    $price = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("price", "last")
    $change = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("change")
    $changePct = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("change_pct")
    $volume = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("volume")
    $marketCap = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("market_cap")
    $peRatio = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("pe_ratio")
    $lineageSource = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("source", "lineage_source", "data_source")
    $lineageTimestamp = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("timestamp", "timestamp_utc", "captured_at", "as_of", "as_of_utc")
    $lineageRoute = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("route", "lineage_route", "transport", "provider_route")
    $lineageConfidence = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("confidence", "lineage_confidence", "score")
    $rankReason = Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("rank_reason", "missing_rank_reason", "reason")
    $sourceFiles = Get-FirstNonEmptyValue -Values @(
        (Get-RowValueFromLookup -Lookup $rowLookup -Candidates @("source_files")),
        $DefaultSourceFile
    )

    $hasRankScore = if ([string]::IsNullOrWhiteSpace($rank)) { 0 } else { 1 }
    $completenessScore = 0
    foreach ($field in @($rank, $rankText, $price, $change, $changePct, $volume, $marketCap, $peRatio, $type, $lineageSource, $lineageTimestamp, $lineageRoute, $lineageConfidence)) {
        if (-not [string]::IsNullOrWhiteSpace($field)) {
            $completenessScore++
        }
    }

    $confidenceScore = Get-NumericScore -Value $lineageConfidence
    $sourcePriority = switch ($SourceTag) {
        "full" { 2 }
        "backfill" { 1 }
        default { 0 }
    }

    $fingerprint = (($rank, $rankText, $type, $price, $change, $changePct, $volume, $marketCap, $peRatio, $lineageSource, $lineageTimestamp, $lineageRoute, $lineageConfidence, $rankReason, $sourceFiles) -join "|")

    return [PSCustomObject]@{
        symbol             = $symbol
        symbol_key         = $symbol
        source_tag         = $SourceTag
        source_priority    = $sourcePriority
        row_index          = $RowIndex
        has_rank_score     = $hasRankScore
        completeness_score = $completenessScore
        confidence_score   = $confidenceScore
        fingerprint        = $fingerprint
        type               = $type
        rank               = $rank
        rank_text          = $rankText
        price              = $price
        change             = $change
        change_pct         = $changePct
        volume             = $volume
        market_cap         = $marketCap
        pe_ratio           = $peRatio
        source             = $lineageSource
        timestamp          = $lineageTimestamp
        route              = $lineageRoute
        confidence         = $lineageConfidence
        rank_reason        = $rankReason
        source_files       = $sourceFiles
    }
}

function Test-CandidatePreferred {
    param(
        [Parameter(Mandatory = $true)][psobject]$Candidate,
        [Parameter(Mandatory = $false)][psobject]$Current
    )

    if ($null -eq $Current) {
        return $true
    }

    if ($Candidate.has_rank_score -ne $Current.has_rank_score) {
        return ($Candidate.has_rank_score -gt $Current.has_rank_score)
    }
    if ($Candidate.completeness_score -ne $Current.completeness_score) {
        return ($Candidate.completeness_score -gt $Current.completeness_score)
    }
    if ($Candidate.confidence_score -ne $Current.confidence_score) {
        return ($Candidate.confidence_score -gt $Current.confidence_score)
    }
    if ($Candidate.timestamp -ne $Current.timestamp) {
        return ([string]::CompareOrdinal($Candidate.timestamp, $Current.timestamp) -gt 0)
    }
    if ($Candidate.source_priority -ne $Current.source_priority) {
        return ($Candidate.source_priority -gt $Current.source_priority)
    }
    if ($Candidate.fingerprint -ne $Current.fingerprint) {
        return ([string]::CompareOrdinal($Candidate.fingerprint, $Current.fingerprint) -lt 0)
    }
    if ($Candidate.row_index -ne $Current.row_index) {
        return ($Candidate.row_index -lt $Current.row_index)
    }

    return $false
}

function Sync-ArtifactPath {
    param(
        [Parameter(Mandatory = $true)][string]$SourcePath,
        [Parameter(Mandatory = $true)][string]$DestinationPath
    )

    if (-not (Test-Path -LiteralPath $SourcePath -PathType Leaf)) {
        return $false
    }

    if ([string]::Equals($SourcePath, $DestinationPath, [System.StringComparison]::OrdinalIgnoreCase)) {
        return $true
    }

    $destDir = Split-Path -Parent $DestinationPath
    if (-not [string]::IsNullOrWhiteSpace($destDir) -and -not (Test-Path -LiteralPath $destDir -PathType Container)) {
        New-Item -ItemType Directory -Path $destDir -Force | Out-Null
    }

    Copy-Item -LiteralPath $SourcePath -Destination $DestinationPath -Force
    return $true
}

function Build-ZacksMegaSheet {
    param(
        [Parameter(Mandatory = $true)][string]$FullCsvInputPath,
        [Parameter(Mandatory = $true)][string]$OutputCsvPath,
        [string]$BackfillCsvInputPath
    )

    if (-not (Test-Path -LiteralPath $FullCsvInputPath -PathType Leaf)) {
        throw "Build-ZacksMegaSheet input missing: $FullCsvInputPath"
    }

    $fullRows = @(Import-Csv -LiteralPath $FullCsvInputPath -ErrorAction Stop)
    # Use an explicit dictionary so ticker symbols like "KEYS" never collide with hashtable members.
    $fullBestBySymbol = [System.Collections.Generic.Dictionary[string, object]]::new([System.StringComparer]::OrdinalIgnoreCase)
    $fullDuplicateRows = 0
    $fullRowIndex = 0
    foreach ($fullRow in $fullRows) {
        $candidate = Convert-ToMergeCandidate -Row $fullRow -RowIndex $fullRowIndex -SourceTag "full" -DefaultSourceFile "zacks_mega_dump.csv"
        $fullRowIndex++
        if ($null -eq $candidate) {
            continue
        }

        if (-not $fullBestBySymbol.ContainsKey($candidate.symbol_key)) {
            $fullBestBySymbol[$candidate.symbol_key] = $candidate
            continue
        }

        $fullDuplicateRows++
        $current = $fullBestBySymbol[$candidate.symbol_key]
        if (Test-CandidatePreferred -Candidate $candidate -Current $current) {
            $fullBestBySymbol[$candidate.symbol_key] = $candidate
        }
    }

    $backfillBySymbol = [System.Collections.Generic.Dictionary[string, object]]::new([System.StringComparer]::OrdinalIgnoreCase)
    $backfillDuplicateRows = 0
    if (-not [string]::IsNullOrWhiteSpace($BackfillCsvInputPath) -and (Test-Path -LiteralPath $BackfillCsvInputPath -PathType Leaf)) {
        $backfillRows = @(Import-Csv -LiteralPath $BackfillCsvInputPath -ErrorAction Stop)
        $backfillRowIndex = 0
        foreach ($backfillRow in $backfillRows) {
            $candidate = Convert-ToMergeCandidate -Row $backfillRow -RowIndex $backfillRowIndex -SourceTag "backfill" -DefaultSourceFile "zacks_missing_backfill_turbo.csv"
            $backfillRowIndex++
            if ($null -eq $candidate) {
                continue
            }

            if (-not $backfillBySymbol.ContainsKey($candidate.symbol_key)) {
                $backfillBySymbol[$candidate.symbol_key] = $candidate
                continue
            }

            $backfillDuplicateRows++
            $current = $backfillBySymbol[$candidate.symbol_key]
            if (Test-CandidatePreferred -Candidate $candidate -Current $current) {
                $backfillBySymbol[$candidate.symbol_key] = $candidate
            }
        }
    }

    $mergedRows = New-Object System.Collections.Generic.List[object]
    $patchedRanks = 0
    $patchedFields = 0
    $rowsUsingBackfill = 0

    $symbolKeys = @(
        $fullBestBySymbol.GetEnumerator() |
        ForEach-Object { [string]$_.Key } |
        Sort-Object
    )
    foreach ($symbolKey in $symbolKeys) {
        $row = $fullBestBySymbol[$symbolKey]

        if ($null -eq $row) {
            continue
        }

        $symbol = [string]$row.symbol
        if ([string]::IsNullOrWhiteSpace($symbol)) {
            $symbol = [string]$symbolKey
        }
        if ([string]::IsNullOrWhiteSpace($symbol)) {
            continue
        }
        $symbol = $symbol.Trim().ToUpperInvariant()

        $type = [string]$row.type
        $rank = [string]$row.rank
        $rankText = [string]$row.rank_text
        $price = [string]$row.price
        $change = [string]$row.change
        $changePct = [string]$row.change_pct
        $volume = [string]$row.volume
        $marketCap = [string]$row.market_cap
        $peRatio = [string]$row.pe_ratio
        $lineageSource = [string]$row.source
        $lineageTimestamp = [string]$row.timestamp
        $lineageRoute = [string]$row.route
        $lineageConfidence = [string]$row.confidence
        $rankReason = [string]$row.rank_reason
        $sourceFiles = Get-FirstNonEmptyValue -Values @(
            [string]$row.source_files,
            "zacks_mega_dump.csv"
        )

        $usedBackfill = $false
        if ($backfillBySymbol.ContainsKey($symbolKey)) {
            $backfillRow = $backfillBySymbol[$symbolKey]
            $backfillRank = Get-RowValue -Row $backfillRow -Candidates @("rank", "zacks_rank")
            $backfillRankText = Get-RowValue -Row $backfillRow -Candidates @("rank_text", "zacks_rank_text")
            $backfillPrice = Get-RowValue -Row $backfillRow -Candidates @("price", "last")
            $backfillChange = Get-RowValue -Row $backfillRow -Candidates @("change")
            $backfillChangePct = Get-RowValue -Row $backfillRow -Candidates @("change_pct")
            $backfillVolume = Get-RowValue -Row $backfillRow -Candidates @("volume")
            $backfillMarketCap = Get-RowValue -Row $backfillRow -Candidates @("market_cap")
            $backfillPeRatio = Get-RowValue -Row $backfillRow -Candidates @("pe_ratio")
            $backfillType = Get-RowValue -Row $backfillRow -Candidates @("type", "ticker_type", "asset_type", "security_type")
            $backfillSource = Get-RowValue -Row $backfillRow -Candidates @("source", "lineage_source", "data_source")
            $backfillTimestamp = Get-RowValue -Row $backfillRow -Candidates @("timestamp", "timestamp_utc", "captured_at", "as_of", "as_of_utc")
            $backfillRoute = Get-RowValue -Row $backfillRow -Candidates @("route", "lineage_route", "transport", "provider_route")
            $backfillConfidence = Get-RowValue -Row $backfillRow -Candidates @("confidence", "lineage_confidence", "score")
            $backfillRankReason = Get-RowValue -Row $backfillRow -Candidates @("rank_reason", "missing_rank_reason", "reason")

            if ([string]::IsNullOrWhiteSpace($rank) -and -not [string]::IsNullOrWhiteSpace($backfillRank)) {
                $rank = $backfillRank
                $usedBackfill = $true
                $patchedRanks++
                $patchedFields++
                if ([string]::IsNullOrWhiteSpace($rankReason) -or $rankReason.ToLowerInvariant().Contains("missing_rank")) {
                    $rankReason = Get-FirstNonEmptyValue -Values @($backfillRankReason, "filled_from_backfill")
                }
            }
            if ([string]::IsNullOrWhiteSpace($rankText) -and -not [string]::IsNullOrWhiteSpace($backfillRankText)) {
                $rankText = $backfillRankText
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($price) -and -not [string]::IsNullOrWhiteSpace($backfillPrice)) {
                $price = $backfillPrice
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($change) -and -not [string]::IsNullOrWhiteSpace($backfillChange)) {
                $change = $backfillChange
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($changePct) -and -not [string]::IsNullOrWhiteSpace($backfillChangePct)) {
                $changePct = $backfillChangePct
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($volume) -and -not [string]::IsNullOrWhiteSpace($backfillVolume)) {
                $volume = $backfillVolume
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($marketCap) -and -not [string]::IsNullOrWhiteSpace($backfillMarketCap)) {
                $marketCap = $backfillMarketCap
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($peRatio) -and -not [string]::IsNullOrWhiteSpace($backfillPeRatio)) {
                $peRatio = $backfillPeRatio
                $usedBackfill = $true
                $patchedFields++
            }
            if ([string]::IsNullOrWhiteSpace($type) -and -not [string]::IsNullOrWhiteSpace($backfillType)) {
                $type = $backfillType
                $usedBackfill = $true
                $patchedFields++
            }

            if ([string]::IsNullOrWhiteSpace($lineageSource) -and -not [string]::IsNullOrWhiteSpace($backfillSource)) {
                $lineageSource = $backfillSource
            }
            elseif (-not [string]::IsNullOrWhiteSpace($backfillSource)) {
                $lineageSource = Append-UniqueToken -Existing $lineageSource -Token $backfillSource
            }

            if ([string]::IsNullOrWhiteSpace($lineageTimestamp) -and -not [string]::IsNullOrWhiteSpace($backfillTimestamp)) {
                $lineageTimestamp = $backfillTimestamp
            }
            if ([string]::IsNullOrWhiteSpace($lineageRoute) -and -not [string]::IsNullOrWhiteSpace($backfillRoute)) {
                $lineageRoute = $backfillRoute
            }

            $currentConfidenceScore = Get-NumericScore -Value $lineageConfidence
            $backfillConfidenceScore = Get-NumericScore -Value $backfillConfidence
            if ([string]::IsNullOrWhiteSpace($lineageConfidence) -and -not [string]::IsNullOrWhiteSpace($backfillConfidence)) {
                $lineageConfidence = $backfillConfidence
            }
            elseif ($backfillConfidenceScore -gt $currentConfidenceScore) {
                $lineageConfidence = $backfillConfidence
            }

            if ([string]::IsNullOrWhiteSpace($rankReason) -and -not [string]::IsNullOrWhiteSpace($backfillRankReason)) {
                $rankReason = $backfillRankReason
            }

            $sourceFiles = Append-UniqueToken -Existing $sourceFiles -Token "zacks_missing_backfill_turbo.csv"
        }

        $hasRank = if ([string]::IsNullOrWhiteSpace($rank)) { "0" } else { "1" }
        if ($hasRank -eq "1") {
            $rankReasonLower = if ([string]::IsNullOrWhiteSpace($rankReason)) { "" } else { $rankReason.ToLowerInvariant() }
            if ([string]::IsNullOrWhiteSpace($rankReason) -or $rankReasonLower.Contains("missing_rank")) {
                $rankReason = if ($usedBackfill) { "filled_from_backfill" } else { "rank_present" }
            }
            if ([string]::IsNullOrWhiteSpace($lineageConfidence)) {
                $lineageConfidence = "1.0"
            }
        }
        else {
            if ([string]::IsNullOrWhiteSpace($rankReason)) {
                $rankReason = "missing_rank_after_backfill"
            }
            if ([string]::IsNullOrWhiteSpace($lineageConfidence)) {
                $lineageConfidence = "0.0"
            }
        }

        if ([string]::IsNullOrWhiteSpace($lineageSource)) {
            $lineageSource = if ($usedBackfill) { "zacks_mega_dump;zacks_missing_backfill_turbo" } else { "zacks_mega_dump" }
        }
        if ([string]::IsNullOrWhiteSpace($lineageRoute)) {
            $lineageRoute = "zacks_quote_feed_json"
        }

        if ($usedBackfill) {
            $rowsUsingBackfill++
        }

        $mergedRows.Add([PSCustomObject]@{
                symbol          = $symbol
                type            = $type
                zacks_rank      = $rank
                zacks_rank_text = $rankText
                has_rank        = $hasRank
                rank_reason     = $rankReason
                source          = $lineageSource
                timestamp       = $lineageTimestamp
                route           = $lineageRoute
                confidence      = $lineageConfidence
                price           = $price
                change          = $change
                change_pct      = $changePct
                volume          = $volume
                market_cap      = $marketCap
                pe_ratio        = $peRatio
                source_files    = $sourceFiles
            }) | Out-Null
    }

    $outputDir = Split-Path -Parent $OutputCsvPath
    if (-not [string]::IsNullOrWhiteSpace($outputDir) -and -not (Test-Path -LiteralPath $outputDir -PathType Container)) {
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    }

    $mergedRows | Export-Csv -LiteralPath $OutputCsvPath -NoTypeInformation -Encoding UTF8

    $fullUniqueSymbols = @($fullBestBySymbol.GetEnumerator()).Count
    $backfillKeys = @($backfillBySymbol.GetEnumerator()).Count

    return [PSCustomObject]@{
        output_path                    = $OutputCsvPath
        row_count                      = $mergedRows.Count
        full_input_rows                = $fullRows.Count
        full_unique_symbols            = $fullUniqueSymbols
        full_duplicate_symbol_rows     = $fullDuplicateRows
        backfill_keys                  = $backfillKeys
        backfill_duplicate_symbol_rows = $backfillDuplicateRows
        patched_ranks                  = $patchedRanks
        patched_fields                 = $patchedFields
        rows_using_backfill            = $rowsUsingBackfill
        dedupe_policy                  = "has_rank>completeness>confidence>timestamp>source_priority>lexical"
    }
}

function Show-ArtifactSummary {
    param([Parameter(Mandatory = $true)][System.Collections.IDictionary]$Artifacts)

    Write-Host ""
    Write-Host "=== Final Artifact Paths ==="
    foreach ($name in $Artifacts.Keys) {
        $pathValue = $Artifacts[$name]
        $exists = Test-Path -LiteralPath $pathValue -PathType Leaf
        if ($exists) {
            $item = Get-Item -LiteralPath $pathValue
            Write-Host ("[OK]   {0}: {1} ({2} bytes)" -f $name, $pathValue, $item.Length)
        }
        else {
            Write-Host ("[MISS] {0}: {1}" -f $name, $pathValue)
        }
    }
}

function Get-StepEventSeverity {
    param([Parameter(Mandatory = $true)][string]$Status)

    $normalized = $Status.Trim().ToUpperInvariant()
    switch ($normalized) {
        "FAIL" { return 4 }
        "WARN" { return 3 }
        "PASS" { return 2 }
        "SKIP" { return 1 }
        default { return 0 }
    }
}

function Get-ArtifactState {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    $exists = Test-Path -LiteralPath $PathValue -PathType Leaf
    $sizeBytes = 0
    if ($exists) {
        try {
            $sizeBytes = (Get-Item -LiteralPath $PathValue).Length
        }
        catch {
            $sizeBytes = 0
        }
    }

    return [PSCustomObject]@{
        path       = $PathValue
        exists     = $exists
        size_bytes = $sizeBytes
    }
}

function Get-DeterministicStepRollup {
    param(
        [Parameter(Mandatory = $true)][string]$StepName,
        [Parameter(Mandatory = $true)][object[]]$Events,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][string[]]$Criteria,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][string[]]$OutputPaths
    )

    $eventStatuses = @($Events | ForEach-Object { ([string]$_.status).Trim().ToUpperInvariant() })
    $eventMessages = @($Events | ForEach-Object { [string]$_.message })

    $hasFailLike = @($eventStatuses | Where-Object { $_ -in @("FAIL", "WARN") }).Count -gt 0
    $hasPass = @($eventStatuses | Where-Object { $_ -eq "PASS" }).Count -gt 0
    $hasSkip = @($eventStatuses | Where-Object { $_ -eq "SKIP" }).Count -gt 0

    $status = if ($hasFailLike) { "FAIL" } elseif ($hasPass) { "PASS" } elseif ($hasSkip) { "SKIP" } else { "SKIP" }
    $failureClass = if ($status -eq "FAIL") { "step_failed" } else { "none" }

    $outputStates = @()
    foreach ($pathValue in $OutputPaths) {
        $outputStates += (Get-ArtifactState -PathValue $pathValue)
    }
    $requiredOutputsPresent = @($outputStates | Where-Object { -not $_.exists }).Count -eq 0

    if ($status -eq "PASS" -and @($OutputPaths).Count -gt 0 -and -not $requiredOutputsPresent) {
        $status = "FAIL"
        $failureClass = "missing_output_artifact"
        $eventMessages += "step reported PASS but one or more required output artifacts are missing"
    }

    return [PSCustomObject]@{
        step                     = $StepName
        status                   = $status
        failure_class            = $failureClass
        criteria                 = $Criteria
        output_paths             = $OutputPaths
        output_states            = $outputStates
        required_outputs_present = $requiredOutputsPresent
        event_statuses           = $eventStatuses
        event_messages           = $eventMessages
        message                  = if (@($eventMessages).Count -gt 0) { $eventMessages[-1] } else { "no recorded events" }
    }
}

$RepoRoot = Resolve-FullPath -PathValue $RepoRoot
$PreflightScriptPath = Resolve-FullPath -PathValue $PreflightScriptPath
$SmokeScriptPath = Resolve-FullPath -PathValue $SmokeScriptPath
$MegaDumpScriptPath = Resolve-FullPath -PathValue $MegaDumpScriptPath
$BackfillScriptPath = Resolve-FullPath -PathValue $BackfillScriptPath
$QualityGateScriptPath = Resolve-FullPath -PathValue $QualityGateScriptPath
$CanonicalMergeScriptPath = Resolve-FullPath -PathValue $CanonicalMergeScriptPath
$FullCsvPath = Resolve-FullPath -PathValue $FullCsvPath
$BackfillSeedSheetPath = Resolve-FullPath -PathValue $BackfillSeedSheetPath
$BackfillCsvPath = Resolve-FullPath -PathValue $BackfillCsvPath
$MergedCsvPath = Resolve-FullPath -PathValue $MergedCsvPath
$CanonicalMergedCsvPath = Resolve-FullPath -PathValue $CanonicalMergedCsvPath
$CanonicalMergeSummaryPath = Resolve-FullPath -PathValue $CanonicalMergeSummaryPath
$CanonicalCompletenessJsonPath = Resolve-FullPath -PathValue $CanonicalCompletenessJsonPath
$CanonicalRankPolicyJsonPath = Resolve-FullPath -PathValue $CanonicalRankPolicyJsonPath
$QualityJsonPath = Resolve-FullPath -PathValue $QualityJsonPath
$PreflightSummaryJsonPath = Resolve-FullPath -PathValue $PreflightSummaryJsonPath
$PreflightSummaryTextPath = Resolve-FullPath -PathValue $PreflightSummaryTextPath
$PipelineSummaryJsonPath = Resolve-FullPath -PathValue $PipelineSummaryJsonPath
$PipelineSummaryTextPath = Resolve-FullPath -PathValue $PipelineSummaryTextPath

if ([string]::IsNullOrWhiteSpace($ApiBaseUrl)) {
    if (-not [string]::IsNullOrWhiteSpace($env:SNAPSHOT_API_BASE_URL)) {
        $ApiBaseUrl = $env:SNAPSHOT_API_BASE_URL
    }
    else {
        $ApiBaseUrl = "http://127.0.0.1:3001"
    }
}

$pwshCmd = Confirm-Command -Step "Bootstrap" -CommandName "powershell" -FailureExitCode $EXIT_BOOTSTRAP_FAILED -Required
if ($null -eq $pwshCmd) {
    $pwshCmd = Confirm-Command -Step "Bootstrap" -CommandName "pwsh" -FailureExitCode $EXIT_BOOTSTRAP_FAILED -Required
}
$tallowInvocation = Resolve-TallowInvocation -RepoRootPath $RepoRoot -PreferredCommand $TallowCommand -FailureExitCode $EXIT_BOOTSTRAP_FAILED
if ($null -ne $tallowInvocation) {
    Write-Host ("Using Tallow runner ({0}): {1}" -f $tallowInvocation.source, $tallowInvocation.command_path)
}

$defaultFullCsvPath = Join-Path $RepoRoot "zacks_mega_dump.csv"
$defaultBackfillCsvPath = Join-Path $RepoRoot "zacks_missing_backfill_turbo.csv"
$defaultBackfillSummaryPath = Join-Path $RepoRoot "zacks_missing_backfill_turbo_summary.txt"

$canContinue = ($null -ne $pwshCmd) -and ($null -ne $tallowInvocation)
$canRunExpensiveSteps = $canContinue

if ($canContinue) {
    if ($SkipPreflight.IsPresent) {
        if (-not $AcknowledgePreflightBypass.IsPresent) {
            Report-Issue -Step "Preflight" -Message "Preflight bypass requires -AcknowledgePreflightBypass. Refusing to start expensive run without explicit acknowledgement." -ExitCode $EXIT_PREFLIGHT_BYPASS_NOT_ACKED -Hard
            $canRunExpensiveSteps = $false
        }
        else {
            Write-Warning "Preflight was intentionally bypassed using -SkipPreflight -AcknowledgePreflightBypass."
            Add-StepResult -Step "Preflight" -Status "SKIP" -Message "intentionally bypassed by explicit opt-out flags"
        }
    }
    elseif (Confirm-FilePath -Step "Preflight" -PathValue $PreflightScriptPath -FailureExitCode $EXIT_PREFLIGHT_BLOCKED -Required) {
        $preflightArgs = @(
            "-NoProfile",
            "-ExecutionPolicy", "Bypass",
            "-File", $PreflightScriptPath,
            "-ApiBaseUrl", $ApiBaseUrl,
            "-OutputCsvPath", $FullCsvPath,
            "-TimeoutSeconds", "$PreflightTimeoutSeconds",
            "-SummaryJsonPath", $PreflightSummaryJsonPath,
            "-SummaryTextPath", $PreflightSummaryTextPath,
            "-Strict"
        )

        if (-not [string]::IsNullOrWhiteSpace($ProxyTier)) {
            $preflightArgs += @("-RequireProxyTier", $ProxyTier)
        }
        if (-not [string]::IsNullOrWhiteSpace($SampleUrl)) {
            $preflightArgs += @("-SampleUrl", $SampleUrl)
        }

        $preflightOk = Invoke-ExternalStep -Step "Preflight" -CommandPath $pwshCmd -Arguments $preflightArgs -WorkingDirectory $RepoRoot -FailureExitCode $EXIT_PREFLIGHT_BLOCKED -Required
        if (Test-Path -LiteralPath $PreflightSummaryJsonPath -PathType Leaf) {
            try {
                $preflightSummaryData = Get-Content -LiteralPath $PreflightSummaryJsonPath -Raw | ConvertFrom-Json -ErrorAction Stop
            }
            catch {
                Add-StepResult -Step "Preflight" -Status "WARN" -Message ("preflight summary parse failed: {0}" -f $_.Exception.Message)
            }
        }

        if ($preflightOk -and $null -ne $preflightSummaryData -and $preflightSummaryData.PSObject.Properties.Name -contains "all_passed") {
            if (-not [bool]$preflightSummaryData.all_passed) {
                Report-Issue -Step "Preflight" -Message "Preflight process exited 0 but summary indicates failed checks." -ExitCode $EXIT_PREFLIGHT_BLOCKED -Hard
                $preflightOk = $false
            }
        }

        if (-not $preflightOk) {
            $canRunExpensiveSteps = $false
        }
    }
    else {
        $canRunExpensiveSteps = $false
    }

    if ($canRunExpensiveSteps) {
        if ($SkipSmoke.IsPresent) {
            Add-StepResult -Step "Smoke" -Status "SKIP" -Message "skipped by -SkipSmoke"
        }
        elseif (Confirm-FilePath -Step "Smoke" -PathValue $SmokeScriptPath) {
            $smokeArgs = @(
                "-NoProfile",
                "-ExecutionPolicy", "Bypass",
                "-File", $SmokeScriptPath,
                "-Provider", "zacks",
                "-ProxyTier", $ProxyTier
            )
            if (-not [string]::IsNullOrWhiteSpace($ApiBaseUrl)) {
                $smokeArgs += @("-ApiBaseUrl", $ApiBaseUrl)
            }

            [void](Invoke-ExternalStep -Step "Smoke" -CommandPath $pwshCmd -Arguments $smokeArgs -WorkingDirectory $RepoRoot -WarnOnlyOnFailure)
        }

        $fullRunOk = $false
        if (Confirm-FilePath -Step "FullRun" -PathValue $MegaDumpScriptPath -FailureExitCode $EXIT_FULL_RUN_FAILED -Required) {
            $fullRunArgs = @($tallowInvocation.args_prefix + @($MegaDumpScriptPath))
            $fullRunOk = Invoke-ExternalStep -Step "FullRun" -CommandPath $tallowInvocation.command_path -Arguments $fullRunArgs -WorkingDirectory $RepoRoot -FailureExitCode $EXIT_FULL_RUN_FAILED -Required
        }

        if ($fullRunOk) {
            [void](Sync-ArtifactPath -SourcePath $defaultFullCsvPath -DestinationPath $FullCsvPath)
        }

        $fullCsvReady = Test-Path -LiteralPath $FullCsvPath -PathType Leaf
        if (-not $fullCsvReady) {
            Report-Issue -Step "FullRun" -Message "Full run output CSV not found at '$FullCsvPath'." -ExitCode $EXIT_FULL_RUN_FAILED -Hard
        }

        $seedReady = $false
        if ($fullCsvReady) {
            try {
                $seedStats = Build-ZacksMegaSheet -FullCsvInputPath $FullCsvPath -OutputCsvPath $BackfillSeedSheetPath
                Add-StepResult -Step "SeedSheet" -Status "PASS" -Message ("rows={0}, unique_symbols={1}, duplicate_symbol_rows={2}, output={3}" -f $seedStats.row_count, $seedStats.full_unique_symbols, $seedStats.full_duplicate_symbol_rows, $seedStats.output_path)
                $seedReady = $true
            }
            catch {
                Report-Issue -Step "SeedSheet" -Message ("Seed sheet build failed: {0}" -f $_.Exception.Message) -ExitCode $EXIT_SEED_SHEET_FAILED -Hard
            }
        }
        else {
            Add-StepResult -Step "SeedSheet" -Status "SKIP" -Message "skipped because full CSV is missing"
        }

        $haveBackfillData = $false
        if ($SkipBackfill.IsPresent) {
            Add-StepResult -Step "Backfill" -Status "SKIP" -Message "skipped by -SkipBackfill"
        }
        elseif (-not $seedReady) {
            Add-StepResult -Step "Backfill" -Status "SKIP" -Message "skipped because seed sheet is missing"
        }
        elseif (Confirm-FilePath -Step "Backfill" -PathValue $BackfillScriptPath) {
            $backfillArgs = @($tallowInvocation.args_prefix + @($BackfillScriptPath))
            $backfillOk = Invoke-ExternalStep -Step "Backfill" -CommandPath $tallowInvocation.command_path -Arguments $backfillArgs -WorkingDirectory $RepoRoot -WarnOnlyOnFailure
            if ($backfillOk) {
                [void](Sync-ArtifactPath -SourcePath $defaultBackfillCsvPath -DestinationPath $BackfillCsvPath)
                $haveBackfillData = Test-Path -LiteralPath $BackfillCsvPath -PathType Leaf

                if (-not $haveBackfillData) {
                    $hard = $Strict.IsPresent
                    Report-Issue -Step "Backfill" -Message "Backfill step completed but expected CSV was not found." -Hard:$hard
                }
            }
        }

        $mergeInputBackfill = ""
        if ($haveBackfillData) {
            $mergeInputBackfill = $BackfillCsvPath
        }
        elseif (-not $SkipBackfill.IsPresent) {
            Write-Warning "Merge: proceeding without backfill CSV because it is missing."
        }

        if ($fullCsvReady) {
            try {
                $mergeStats = Build-ZacksMegaSheet -FullCsvInputPath $FullCsvPath -OutputCsvPath $MergedCsvPath -BackfillCsvInputPath $mergeInputBackfill
                Add-StepResult -Step "Merge" -Status "PASS" -Message ("intermediate_rows={0}, unique_symbols={1}, duplicate_symbol_rows={2}, patched_ranks={3}, rows_using_backfill={4}, output={5}" -f $mergeStats.row_count, $mergeStats.full_unique_symbols, $mergeStats.full_duplicate_symbol_rows, $mergeStats.patched_ranks, $mergeStats.rows_using_backfill, $mergeStats.output_path)
            }
            catch {
                Report-Issue -Step "Merge" -Message ("Merge failed: {0}" -f $_.Exception.Message) -ExitCode $EXIT_MERGE_FAILED -Hard
            }
        }
        else {
            Add-StepResult -Step "Merge" -Status "SKIP" -Message "skipped because full CSV is missing"
        }

        $intermediateMergedReady = Test-Path -LiteralPath $MergedCsvPath -PathType Leaf
        if (-not $intermediateMergedReady) {
            Report-Issue -Step "Merge" -Message "Intermediate merged CSV not found; canonical merge cannot run." -ExitCode $EXIT_MERGE_FAILED -Hard
        }

        $canonicalMergedReady = $false
        if ($intermediateMergedReady -and (Confirm-FilePath -Step "Merge" -PathValue $CanonicalMergeScriptPath -FailureExitCode $EXIT_MERGE_FAILED -Required)) {
            $canonicalArgs = @(
                "-NoProfile",
                "-ExecutionPolicy", "Bypass",
                "-File", $CanonicalMergeScriptPath,
                "-Dataset", "zacks",
                "-InputCsvPaths", $MergedCsvPath,
                "-OutCsvPath", $CanonicalMergedCsvPath,
                "-OutSummaryPath", $CanonicalMergeSummaryPath,
                "-OutCompletenessJsonPath", $CanonicalCompletenessJsonPath,
                "-OutRankPolicyJsonPath", $CanonicalRankPolicyJsonPath,
                "-Overwrite"
            )
            if ($Strict.IsPresent -or $FailOnCanonicalPolicyViolation.IsPresent) {
                $canonicalArgs += "-FailOnPolicyViolation"
            }

            $canonicalMergeOk = Invoke-ExternalStep -Step "Merge" -CommandPath $pwshCmd -Arguments $canonicalArgs -WorkingDirectory $RepoRoot -FailureExitCode $EXIT_MERGE_FAILED -Required
            if ($canonicalMergeOk) {
                $canonicalMergedReady = Test-Path -LiteralPath $CanonicalMergedCsvPath -PathType Leaf
                if (-not $canonicalMergedReady) {
                    Report-Issue -Step "Merge" -Message "Canonical merged CSV missing after canonical merge step." -ExitCode $EXIT_MERGE_FAILED -Hard
                }
                else {
                    $rankPolicyStatus = "unknown"
                    if (Test-Path -LiteralPath $CanonicalRankPolicyJsonPath -PathType Leaf) {
                        try {
                            $rankPolicyData = Get-Content -LiteralPath $CanonicalRankPolicyJsonPath -Raw | ConvertFrom-Json -ErrorAction Stop
                            if ($null -ne $rankPolicyData -and $rankPolicyData.PSObject.Properties.Name -contains "status") {
                                $rankPolicyStatus = [string]$rankPolicyData.status
                            }
                        }
                        catch {
                            $rankPolicyStatus = "parse_error"
                        }
                    }

                    Add-StepResult -Step "Merge" -Status "PASS" -Message ("canonical_output={0}, summary={1}, completeness_json={2}, rank_policy_json={3}, rank_policy_status={4}" -f $CanonicalMergedCsvPath, $CanonicalMergeSummaryPath, $CanonicalCompletenessJsonPath, $CanonicalRankPolicyJsonPath, $rankPolicyStatus)
                }
            }
        }

        $mergedReady = $canonicalMergedReady
        $qualityInputCsvPath = $CanonicalMergedCsvPath
        if (-not $mergedReady) {
            Report-Issue -Step "Merge" -Message "Canonical merged CSV not found; quality gate cannot run." -ExitCode $EXIT_MERGE_FAILED -Hard
        }

        if ($mergedReady -and (Confirm-FilePath -Step "QualityGate" -PathValue $QualityGateScriptPath -FailureExitCode $EXIT_QUALITY_GATE_FAILED -Required)) {
            $qualityArgs = @(
                "-NoProfile",
                "-ExecutionPolicy", "Bypass",
                "-File", $QualityGateScriptPath,
                "-InputCsvPath", $qualityInputCsvPath,
                "-MaxMissingRankPct", "$MaxMissingRankPct",
                "-MaxDuplicatePct", "$MaxDuplicatePct",
                "-RequireMinRows", "$RequireMinRows",
                "-RankEligibilityMode", $RankEligibilityMode,
                "-OutputJsonPath", $QualityJsonPath
            )

            [void](Invoke-ExternalStep -Step "QualityGate" -CommandPath $pwshCmd -Arguments $qualityArgs -WorkingDirectory $RepoRoot -FailureExitCode $EXIT_QUALITY_GATE_FAILED -Required)
        }
        elseif (-not $mergedReady) {
            Add-StepResult -Step "QualityGate" -Status "SKIP" -Message "skipped because merged CSV is missing"
        }
    }
    else {
        if ($SkipSmoke.IsPresent) {
            Add-StepResult -Step "Smoke" -Status "SKIP" -Message "skipped by -SkipSmoke"
        }
        else {
            Add-StepResult -Step "Smoke" -Status "SKIP" -Message "blocked because preflight did not pass"
        }
        Add-StepResult -Step "FullRun" -Status "SKIP" -Message "blocked because preflight did not pass"
        Add-StepResult -Step "SeedSheet" -Status "SKIP" -Message "blocked because preflight did not pass"
        Add-StepResult -Step "Backfill" -Status "SKIP" -Message "blocked because preflight did not pass"
        Add-StepResult -Step "Merge" -Status "SKIP" -Message "blocked because preflight did not pass"
        Add-StepResult -Step "QualityGate" -Status "SKIP" -Message "blocked because preflight did not pass"
    }
}
else {
    Add-StepResult -Step "Pipeline" -Status "SKIP" -Message "bootstrap checks failed"
}

$artifacts = @{
    PreflightSummaryJson = $PreflightSummaryJsonPath
    PreflightSummaryTxt  = $PreflightSummaryTextPath
    FullCsv              = $FullCsvPath
    SeedSheetCsv         = $BackfillSeedSheetPath
    BackfillCsv          = $BackfillCsvPath
    BackfillSummaryTxt   = $defaultBackfillSummaryPath
    MergedCsv            = $MergedCsvPath
    CanonicalMergedCsv   = $CanonicalMergedCsvPath
    CanonicalMergeSummaryTxt = $CanonicalMergeSummaryPath
    CanonicalCompletenessJson = $CanonicalCompletenessJsonPath
    CanonicalRankPolicyJson = $CanonicalRankPolicyJsonPath
    QualityGateJson      = $QualityJsonPath
}

try {
    $artifactSummary = @()
    foreach ($entry in $artifacts.GetEnumerator()) {
        $artifactState = Get-ArtifactState -PathValue ([string]$entry.Value)
        $artifactSummary += [PSCustomObject]@{
            name       = [string]$entry.Key
            path       = [string]$artifactState.path
            exists     = [bool]$artifactState.exists
            size_bytes = [int64]$artifactState.size_bytes
        }
    }

    $stepEventSummary = @()
    foreach ($stepRow in $stepResults) {
        $stepEventSummary += [PSCustomObject]@{
            step    = [string]$stepRow.step
            status  = [string]$stepRow.status
            message = [string]$stepRow.message
        }
    }

    $stepCriteriaTable = @{
        Preflight = [PSCustomObject]@{
            criteria = @(
                "Preflight script exits with code 0 in strict mode.",
                "Preflight summary reports all_passed=true and no failed required checks."
            )
            output_paths = @($PreflightSummaryJsonPath, $PreflightSummaryTextPath)
        }
        Smoke = [PSCustomObject]@{
            criteria = @(
                "Smoke script command exits with code 0."
            )
            output_paths = @()
        }
        FullRun = [PSCustomObject]@{
            criteria = @(
                "Full extraction command exits with code 0.",
                "Full CSV exists at configured FullCsvPath."
            )
            output_paths = @($FullCsvPath)
        }
        Backfill = [PSCustomObject]@{
            criteria = @(
                "Backfill command exits with code 0 when not skipped.",
                "Backfill CSV exists at configured BackfillCsvPath when backfill is expected."
            )
            output_paths = @($BackfillCsvPath, $defaultBackfillSummaryPath)
        }
        Merge = [PSCustomObject]@{
            criteria = @(
                "Intermediate merge routine completes without exceptions.",
                "Canonical merge script completes without exceptions.",
                "Canonical merged CSV exists at configured CanonicalMergedCsvPath.",
                "Canonical completeness and rank policy JSON artifacts exist."
            )
            output_paths = @($MergedCsvPath, $CanonicalMergedCsvPath, $CanonicalMergeSummaryPath, $CanonicalCompletenessJsonPath, $CanonicalRankPolicyJsonPath)
        }
        QualityGate = [PSCustomObject]@{
            criteria = @(
                "Quality gate script exits with code 0.",
                "Quality gate JSON exists at configured QualityJsonPath."
            )
            output_paths = @($QualityJsonPath)
        }
    }

    $stepSummary = @()
    foreach ($stepName in @("Preflight", "Smoke", "FullRun", "Backfill", "Merge", "QualityGate")) {
        $definition = $stepCriteriaTable[$stepName]
        $stepEvents = @($stepEventSummary | Where-Object { $_.step -eq $stepName })
        if (@($stepEvents).Count -eq 0) {
            $stepEvents = @([PSCustomObject]@{
                step    = $stepName
                status  = "SKIP"
                message = "no events recorded"
            })
        }

        $stepSummary += Get-DeterministicStepRollup `
            -StepName $stepName `
            -Events $stepEvents `
            -Criteria ([string[]]$definition.criteria) `
            -OutputPaths ([string[]]$definition.output_paths)
    }

    $preflightDiagnostics = $null
    if ($null -ne $preflightSummaryData) {
        $preflightDiagnostics = [PSCustomObject]@{
            all_passed                = if ($preflightSummaryData.PSObject.Properties.Name -contains "all_passed") { [bool]$preflightSummaryData.all_passed } else { $null }
            failure_class             = if ($preflightSummaryData.PSObject.Properties.Name -contains "failure_class") { [string]$preflightSummaryData.failure_class } else { $null }
            failure_classes           = if ($preflightSummaryData.PSObject.Properties.Name -contains "failure_classes") { @($preflightSummaryData.failure_classes) } else { @() }
            failed_check_names        = if ($preflightSummaryData.PSObject.Properties.Name -contains "failed_check_names") { @($preflightSummaryData.failed_check_names) } else { @() }
            required_readiness_passed = if ($preflightSummaryData.PSObject.Properties.Name -contains "required_readiness_passed") { [bool]$preflightSummaryData.required_readiness_passed } else { $null }
            readiness                 = if ($preflightSummaryData.PSObject.Properties.Name -contains "readiness") { $preflightSummaryData.readiness } else { $null }
            summary_json_path         = $PreflightSummaryJsonPath
            summary_text_path         = $PreflightSummaryTextPath
        }
    }

    $pipelineSummary = [PSCustomObject]@{
        timestamp_utc                = (Get-Date).ToUniversalTime().ToString("o")
        strict                       = $Strict.IsPresent
        skip_preflight               = $SkipPreflight.IsPresent
        acknowledge_preflight_bypass = $AcknowledgePreflightBypass.IsPresent
        skip_smoke                   = $SkipSmoke.IsPresent
        skip_backfill                = $SkipBackfill.IsPresent
        exit_code                    = $script:ExitCode
        hard_failure                 = $script:HardFailure
        repo_root                    = $RepoRoot
        api_base_url                 = $ApiBaseUrl
        proxy_tier                   = $ProxyTier
        preflight                    = $preflightDiagnostics
        steps                        = $stepSummary
        step_events                  = $stepEventSummary
        artifacts                    = $artifactSummary
    }

    foreach ($summaryPath in @($PipelineSummaryJsonPath, $PipelineSummaryTextPath)) {
        $summaryDir = Split-Path -Parent $summaryPath
        if (-not [string]::IsNullOrWhiteSpace($summaryDir) -and -not (Test-Path -LiteralPath $summaryDir -PathType Container)) {
            New-Item -ItemType Directory -Path $summaryDir -Force | Out-Null
        }
    }

    $pipelineSummaryJson = $pipelineSummary | ConvertTo-Json -Depth 12
    Set-Content -LiteralPath $PipelineSummaryJsonPath -Value $pipelineSummaryJson -Encoding UTF8

    $summaryTextLines = New-Object System.Collections.Generic.List[string]
    $summaryTextLines.Add("=== Zacks Full Pipeline Summary ===") | Out-Null
    $summaryTextLines.Add(("timestamp_utc={0}" -f $pipelineSummary.timestamp_utc)) | Out-Null
    $summaryTextLines.Add(("strict={0}" -f $pipelineSummary.strict)) | Out-Null
    $summaryTextLines.Add(("exit_code={0}" -f $pipelineSummary.exit_code)) | Out-Null
    $summaryTextLines.Add(("hard_failure={0}" -f $pipelineSummary.hard_failure)) | Out-Null
    $summaryTextLines.Add(("api_base_url={0}" -f $pipelineSummary.api_base_url)) | Out-Null
    $summaryTextLines.Add(("proxy_tier={0}" -f $pipelineSummary.proxy_tier)) | Out-Null
    $summaryTextLines.Add("") | Out-Null
    $summaryTextLines.Add("Step Rollup:") | Out-Null
    foreach ($step in $stepSummary) {
        $summaryTextLines.Add(("[{0}] {1} - {2}" -f $step.status, $step.step, $step.message)) | Out-Null
        $summaryTextLines.Add(("  criteria: {0}" -f ($step.criteria -join " | "))) | Out-Null
        $summaryTextLines.Add(("  required_outputs_present: {0}" -f $step.required_outputs_present)) | Out-Null
        if (@($step.output_states).Count -gt 0) {
            foreach ($state in @($step.output_states)) {
                $summaryTextLines.Add(("  output: {0} | exists={1} | size_bytes={2}" -f $state.path, $state.exists, $state.size_bytes)) | Out-Null
            }
        }
    }
    if ($null -ne $preflightDiagnostics) {
        $summaryTextLines.Add("") | Out-Null
        $summaryTextLines.Add("Preflight Diagnostics:") | Out-Null
        $summaryTextLines.Add(("  all_passed={0}" -f $preflightDiagnostics.all_passed)) | Out-Null
        $summaryTextLines.Add(("  failure_class={0}" -f $preflightDiagnostics.failure_class)) | Out-Null
        $summaryTextLines.Add(("  failed_check_names={0}" -f ($preflightDiagnostics.failed_check_names -join ", "))) | Out-Null
        $summaryTextLines.Add(("  summary_json_path={0}" -f $preflightDiagnostics.summary_json_path)) | Out-Null
        $summaryTextLines.Add(("  summary_text_path={0}" -f $preflightDiagnostics.summary_text_path)) | Out-Null
    }

    Set-Content -LiteralPath $PipelineSummaryTextPath -Value ($summaryTextLines -join [Environment]::NewLine) -Encoding UTF8
    Add-StepResult -Step "PipelineSummary" -Status "PASS" -Message ("wrote {0} and {1}" -f $PipelineSummaryJsonPath, $PipelineSummaryTextPath)
}
catch {
    Report-Issue -Step "PipelineSummary" -Message ("Failed writing pipeline summary artifact: {0}" -f $_.Exception.Message) -Hard:($Strict.IsPresent)
}

$artifacts["PipelineSummaryJson"] = $PipelineSummaryJsonPath
$artifacts["PipelineSummaryTxt"] = $PipelineSummaryTextPath

Write-Host ""
Write-Host "=== Step Summary ==="
$stepResults | Format-Table -AutoSize

Show-ArtifactSummary -Artifacts $artifacts

if ($script:HardFailure -and $script:ExitCode -eq $EXIT_SUCCESS) {
    $script:ExitCode = $EXIT_GENERIC_HARD_FAILURE
}

exit $script:ExitCode
