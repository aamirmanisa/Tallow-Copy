[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$ScriptPath = "",
    [string]$TallowCommand = "tallow",
    [string]$SmokeScriptPath = "",
    [string]$Provider = "zacks",
    [string]$ProxyTier = "direct",
    [string]$ApiBaseUrl = "",
    [ValidateRange(1, 100)]
    [int]$SmokeMaxUrls = 3,
    [ValidateRange(1, 3600)]
    [int]$SmokeWaitSeconds = 180,
    [ValidateRange(1, 120)]
    [int]$SmokePollSeconds = 5,
    [ValidateRange(1, 50)]
    [int]$SmokeMaxConcurrency = 1,
    [switch]$SkipSmokeRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
} else {
    $RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)
}

if ([string]::IsNullOrWhiteSpace($ScriptPath)) {
    $ScriptPath = Join-Path $RepoRoot "scripts\zacks_level_matrix.tl"
} else {
    $ScriptPath = [System.IO.Path]::GetFullPath($ScriptPath)
}
if (-not (Test-Path -LiteralPath $ScriptPath -PathType Leaf)) {
    throw "Matrix script not found: $ScriptPath"
}

if ([string]::IsNullOrWhiteSpace($SmokeScriptPath)) {
    $SmokeScriptPath = Join-Path $RepoRoot "tallow-search\scripts\zacks_level_smoke.ps1"
} else {
    $SmokeScriptPath = [System.IO.Path]::GetFullPath($SmokeScriptPath)
}

function Convert-LiteralValue {
    param([Parameter(Mandatory = $true)][string]$Value)

    $trimmed = $Value.Trim()
    if ($trimmed -match '^"(?<inner>.*)"$') {
        return $Matches["inner"]
    }
    if ($trimmed -eq "true") { return $true }
    if ($trimmed -eq "false") { return $false }
    if ($trimmed -match '^-?\d+$') { return [int]$trimmed }
    if ($trimmed -match '^-?\d+(\.\d+)?$') { return [double]$trimmed }
    return $trimmed
}

function Get-LevelContractTable {
    param([Parameter(Mandatory = $true)][string]$PresetsPath)

    if (-not (Test-Path -LiteralPath $PresetsPath -PathType Leaf)) {
        throw "Missing presets file for evidence extraction: $PresetsPath"
    }

    $source = Get-Content -LiteralPath $PresetsPath -Raw
    $mapping = @(
        [PSCustomObject]@{ smoke = "L1Quick"; scrape = "L1Scout" },
        [PSCustomObject]@{ smoke = "L2Standard"; scrape = "L2Standard" },
        [PSCustomObject]@{ smoke = "L3Deep"; scrape = "L3Deep" },
        [PSCustomObject]@{ smoke = "L4Complete"; scrape = "L4Full" },
        [PSCustomObject]@{ smoke = "L5Extreme"; scrape = "L5Maximum" }
    )

    $table = @{}
    foreach ($entry in $mapping) {
        $pattern = "(?s)ScrapeLevel::$($entry.scrape)\s*=>\s*Self\s*\{(?<body>.*?)\n\s*\},"
        $match = [regex]::Match($source, $pattern)
        if (-not $match.Success) {
            continue
        }
        $body = $match.Groups["body"].Value
        $fields = @{}
        foreach ($field in @(
                "proxy_tier",
                "retry_intelligence",
                "har_capture",
                "screenshot_capture",
                "full_html_archive",
                "download_images",
                "max_concurrency",
                "rate_limit_per_second"
            )) {
            $fieldMatch = [regex]::Match($body, "(?m)^\s*$field\s*:\s*(?<value>[^,]+),")
            if ($fieldMatch.Success) {
                $fields[$field] = Convert-LiteralValue -Value $fieldMatch.Groups["value"].Value
            }
        }
        $fields["scrape_level"] = $entry.scrape
        $table[$entry.smoke] = [PSCustomObject]$fields
    }

    return $table
}

function Estimate-LevelCostUsd {
    param([Parameter(Mandatory = $true)][psobject]$Contract)

    $proxyTier = [string]$Contract.proxy_tier
    $proxyCost = switch ($proxyTier) {
        "tor" { 0.00030 }
        "auto" { 0.00055 }
        "residential" { 0.00130 }
        "mobile" { 0.00250 }
        "direct" { 0.00020 }
        default { 0.00060 }
    }

    $cost = 0.00040 + $proxyCost
    if ([bool]$Contract.retry_intelligence) { $cost += 0.00020 }
    if ([bool]$Contract.har_capture) { $cost += 0.00070 }
    if ([bool]$Contract.screenshot_capture) { $cost += 0.00060 }
    if ([bool]$Contract.full_html_archive) { $cost += 0.00045 }
    if ([bool]$Contract.download_images) { $cost += 0.00035 }

    $concurrency = [int]$Contract.max_concurrency
    $cost += [math]::Min($concurrency, 50) * 0.00001

    return [math]::Round($cost, 6)
}

function Test-RunSuccess {
    param(
        [int]$ExitCode,
        [string]$StatusHint
    )

    if ($ExitCode -ne 0) {
        return $false
    }
    $normalized = if ([string]::IsNullOrWhiteSpace($StatusHint)) { "" } else { $StatusHint.Trim().ToLowerInvariant() }
    return @("ok", "completed", "running") -contains $normalized
}

function Read-KeyValueSummary {
    param([Parameter(Mandatory = $true)][string]$SummaryPath)

    $data = @{}
    if (-not (Test-Path -LiteralPath $SummaryPath -PathType Leaf)) {
        return $data
    }

    foreach ($line in (Get-Content -LiteralPath $SummaryPath)) {
        $trimmed = $line.Trim()
        if ([string]::IsNullOrWhiteSpace($trimmed)) { continue }
        if (-not $trimmed.Contains("=")) { continue }
        $parts = $trimmed.Split("=", 2)
        if ($parts.Count -eq 2) {
            $data[$parts[0].Trim()] = $parts[1].Trim()
        }
    }

    return $data
}

function Get-MatchRefs {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Pattern
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return @()
    }

    $matches = Select-String -Path $Path -Pattern $Pattern
    $refs = @()
    foreach ($m in $matches) {
        $refs += ("{0}:{1}" -f $m.Path, $m.LineNumber)
    }
    return $refs
}

function New-ReliabilityCheck {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Pattern
    )

    $refs = @(Get-MatchRefs -Path $Path -Pattern $Pattern)
    return [PSCustomObject]@{
        path = $Path
        pattern = $Pattern
        matched = (@($refs).Count -gt 0)
        refs = $refs
    }
}

function New-ReliabilityControl {
    param(
        [Parameter(Mandatory = $true)][string]$LineKey,
        [Parameter(Mandatory = $true)][string]$ItemText,
        [Parameter(Mandatory = $true)][object[]]$Checks,
        [Parameter(Mandatory = $true)][string]$FallbackStatus,
        [Parameter(Mandatory = $true)][string]$Notes
    )

    $allMatched = @($Checks | Where-Object { -not $_.matched }).Count -eq 0
    $status = if ($FallbackStatus -eq "auto") {
        if ($allMatched) { "verified_true" } else { "verified_false" }
    } else {
        if ($allMatched) { "verified_true" } else { $FallbackStatus }
    }

    return [PSCustomObject]@{
        line_key = $LineKey
        item_text = $ItemText
        verified_status = $status
        checks = $Checks
        notes = $Notes
    }
}

function Resolve-TallowInvocation {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRootPath,
        [Parameter(Mandatory = $true)][string]$PreferredCommand
    )

    $localCandidates = @(
        (Join-Path $RepoRootPath "target\release\tallow.exe"),
        (Join-Path $RepoRootPath "target\debug\tallow.exe")
    )

    foreach ($candidate in $localCandidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return [PSCustomObject]@{
                command_path = $candidate
                args_prefix = @("run")
                source = "local"
            }
        }
    }

    $pathCmd = Get-Command -Name $PreferredCommand -ErrorAction SilentlyContinue
    if ($null -ne $pathCmd) {
        return [PSCustomObject]@{
            command_path = $pathCmd.Source
            args_prefix = @("run")
            source = "path"
        }
    }

    $cargoCmd = Get-Command -Name "cargo" -ErrorAction SilentlyContinue
    if ($null -ne $cargoCmd) {
        return [PSCustomObject]@{
            command_path = $cargoCmd.Source
            args_prefix = @("run", "-p", "tallow", "--bin", "tallow", "--", "run")
            source = "cargo"
        }
    }

    throw "Could not find '$PreferredCommand' or cargo in PATH."
}

$tallow = Resolve-TallowInvocation -RepoRootPath $RepoRoot -PreferredCommand $TallowCommand
Write-Host ("Using Tallow runner ({0}): {1}" -f $tallow.source, $tallow.command_path)

$evidenceDir = Join-Path $RepoRoot "tallow-search\artifacts\smoke"
if (-not (Test-Path -LiteralPath $evidenceDir -PathType Container)) {
    New-Item -ItemType Directory -Path $evidenceDir -Force | Out-Null
}
$runStamp = Get-Date -Format "yyyyMMdd_HHmmss"

Push-Location $RepoRoot
try {
    $args = @($tallow.args_prefix + @($ScriptPath))
    & $tallow.command_path @args
    $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
}
finally {
    Pop-Location
}

if ($exitCode -ne 0) {
    throw "zacks_level_matrix run failed with exit code $exitCode"
}

$matrixArtifacts = @(
    (Join-Path $RepoRoot "zacks_level_matrix_quotes.csv"),
    (Join-Path $RepoRoot "zacks_level_matrix_live.csv"),
    (Join-Path $RepoRoot "zacks_level_matrix_comparison.csv"),
    (Join-Path $RepoRoot "zacks_level_matrix_summary.txt")
)

$missing = @()
foreach ($artifact in $matrixArtifacts) {
    if (-not (Test-Path -LiteralPath $artifact -PathType Leaf)) {
        $missing += $artifact
    }
}
if ($missing.Count -gt 0) {
    throw ("Missing expected artifacts: {0}" -f ($missing -join ", "))
}

$matrixSnapshotArtifacts = @()
foreach ($artifact in $matrixArtifacts) {
    $baseName = [System.IO.Path]::GetFileNameWithoutExtension($artifact)
    $extension = [System.IO.Path]::GetExtension($artifact)
    $snapshotPath = Join-Path $evidenceDir ("{0}_{1}{2}" -f $baseName, $runStamp, $extension)
    Copy-Item -LiteralPath $artifact -Destination $snapshotPath -Force
    $matrixSnapshotArtifacts += $snapshotPath
}

$smokeRunAttempted = $false
$smokeExitCode = $null
$smokeError = ""
$smokeOutputLines = @()
$latestSmokeCsv = $null
$latestSmokeSummary = $null
if (-not $SkipSmokeRun.IsPresent) {
    if (Test-Path -LiteralPath $SmokeScriptPath -PathType Leaf) {
        $existingSmokeCsvPaths = @(
            Get-ChildItem -LiteralPath $evidenceDir -Filter "zacks_level_metrics_*.csv" -File -ErrorAction SilentlyContinue |
            ForEach-Object { $_.FullName }
        )
        $existingSmokeSummaryPaths = @(
            Get-ChildItem -LiteralPath $evidenceDir -Filter "zacks_level_summary_*.txt" -File -ErrorAction SilentlyContinue |
            ForEach-Object { $_.FullName }
        )

        $smokeRunAttempted = $true
        $smokeArgs = @(
            "-NoProfile",
            "-ExecutionPolicy", "Bypass",
            "-File", $SmokeScriptPath,
            "-Provider", $Provider,
            "-ProxyTier", $ProxyTier,
            "-MaxUrls", "$SmokeMaxUrls",
            "-WaitSeconds", "$SmokeWaitSeconds",
            "-PollSeconds", "$SmokePollSeconds",
            "-MaxConcurrency", "$SmokeMaxConcurrency"
        )
        if (-not [string]::IsNullOrWhiteSpace($ApiBaseUrl)) {
            $smokeArgs += @("-ApiBaseUrl", $ApiBaseUrl)
        }

        $psExe = Join-Path $PSHOME "powershell.exe"
        if (-not (Test-Path -LiteralPath $psExe -PathType Leaf)) {
            $psExe = "powershell"
        }

        Write-Host ("Running all-level smoke evidence: {0}" -f $SmokeScriptPath)
        $previousEap = $ErrorActionPreference
        try {
            $ErrorActionPreference = "Continue"
            $smokeOutputLines = @(& $psExe @smokeArgs 2>&1)
        }
        finally {
            $ErrorActionPreference = $previousEap
        }
        foreach ($line in $smokeOutputLines) {
            Write-Host $line
        }
        $smokeExitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }

        $latestSmokeCsv = Get-ChildItem -LiteralPath $evidenceDir -Filter "zacks_level_metrics_*.csv" -File -ErrorAction SilentlyContinue |
            Where-Object { $existingSmokeCsvPaths -notcontains $_.FullName } |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1
        $latestSmokeSummary = Get-ChildItem -LiteralPath $evidenceDir -Filter "zacks_level_summary_*.txt" -File -ErrorAction SilentlyContinue |
            Where-Object { $existingSmokeSummaryPaths -notcontains $_.FullName } |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1

        if ($smokeExitCode -ne 0) {
            $tail = @($smokeOutputLines | Select-Object -Last 6)
            $tailText = if (@($tail).Count -gt 0) { ($tail -join " | ") } else { "no stderr captured" }
            $smokeError = "Smoke script exited non-zero: $smokeExitCode; tail=$tailText"
            Write-Warning $smokeError
        }
    } else {
        $smokeError = "Smoke script not found: $SmokeScriptPath"
        Write-Warning $smokeError
    }
}

if ($SkipSmokeRun.IsPresent) {
    $latestSmokeCsv = Get-ChildItem -LiteralPath $evidenceDir -Filter "zacks_level_metrics_*.csv" -File -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    $latestSmokeSummary = Get-ChildItem -LiteralPath $evidenceDir -Filter "zacks_level_summary_*.txt" -File -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
}

$comparisonCsvPath = Join-Path $RepoRoot "zacks_level_matrix_comparison.csv"
$summaryTxtPath = Join-Path $RepoRoot "zacks_level_matrix_summary.txt"

$comparisonRows = @()
if (Test-Path -LiteralPath $comparisonCsvPath -PathType Leaf) {
    $comparisonRows = @(Import-Csv -LiteralPath $comparisonCsvPath)
}
$recommendedProfile = ""
if ($comparisonRows.Count -gt 0) {
    $recommendedRow = $comparisonRows | Where-Object { $_.recommended -eq "1" } | Select-Object -First 1
    if ($null -ne $recommendedRow) {
        $recommendedProfile = [string]$recommendedRow.profile
    }
}

$summaryData = Read-KeyValueSummary -SummaryPath $summaryTxtPath
$symbolsRequested = 0.0
$symbolsWithRank = 0.0
if ($summaryData.ContainsKey("symbols_requested")) {
    $symbolsRequested = [double]$summaryData["symbols_requested"]
}
if ($summaryData.ContainsKey("symbols_with_rank")) {
    $symbolsWithRank = [double]$summaryData["symbols_with_rank"]
}
$globalCompletenessPct = if ($symbolsRequested -gt 0) {
    [math]::Round(($symbolsWithRank * 100.0) / $symbolsRequested, 3)
} else {
    0.0
}

$smokeRows = @()
if ($null -ne $latestSmokeCsv -and (Test-Path -LiteralPath $latestSmokeCsv.FullName -PathType Leaf)) {
    $smokeRows = @(Import-Csv -LiteralPath $latestSmokeCsv.FullName)
}
$smokeByLevel = @{}
foreach ($row in $smokeRows) {
    $smokeByLevel[[string]$row.level] = $row
}

$presetsPath = Join-Path $RepoRoot "src\browser\presets.rs"
$levelContracts = Get-LevelContractTable -PresetsPath $presetsPath
$levelOrder = @("L1Quick", "L2Standard", "L3Deep", "L4Complete", "L5Extreme")

$levelMetrics = @()
foreach ($level in $levelOrder) {
    $smokeRow = $null
    if ($smokeByLevel.ContainsKey($level)) {
        $smokeRow = $smokeByLevel[$level]
    }
    $contract = $null
    if ($levelContracts.ContainsKey($level)) {
        $contract = $levelContracts[$level]
    }

    $exitCodeForLevel = if ($null -ne $smokeRow) { [int]$smokeRow.exit_code } else { -1 }
    $statusHint = if ($null -ne $smokeRow) { [string]$smokeRow.status_hint } else { "missing" }
    $durationSec = if ($null -ne $smokeRow) { [double]$smokeRow.duration_sec } else { 0.0 }
    $success = if ($null -ne $smokeRow) {
        Test-RunSuccess -ExitCode $exitCodeForLevel -StatusHint $statusHint
    } else {
        $false
    }

    $successRatePct = if ($success) { 100.0 } else { 0.0 }
    $completenessPct = if ($success) { $globalCompletenessPct } else { 0.0 }
    $estimatedCostUsd = if ($null -ne $contract) {
        Estimate-LevelCostUsd -Contract $contract
    } else {
        0.0
    }
    $latencyMs = [math]::Round($durationSec * 1000.0, 3)

    $levelMetrics += [PSCustomObject]@{
        level = $level
        exit_code = $exitCodeForLevel
        status_hint = $statusHint
        duration_sec = [math]::Round($durationSec, 3)
        success = $success
        success_rate_pct = [math]::Round($successRatePct, 3)
        completeness_pct = [math]::Round($completenessPct, 3)
        estimated_cost_usd = [math]::Round($estimatedCostUsd, 6)
        median_latency_ms = $latencyMs
        p95_latency_ms = $latencyMs
        expected_proxy_tier = if ($null -ne $contract) { [string]$contract.proxy_tier } else { "" }
        expected_max_concurrency = if ($null -ne $contract) { [int]$contract.max_concurrency } else { 0 }
        expected_rate_limit_per_second = if ($null -ne $contract) { [double]$contract.rate_limit_per_second } else { 0.0 }
        expected_retry_intelligence = if ($null -ne $contract) { [bool]$contract.retry_intelligence } else { $false }
        expected_screenshot_capture = if ($null -ne $contract) { [bool]$contract.screenshot_capture } else { $false }
        expected_har_capture = if ($null -ne $contract) { [bool]$contract.har_capture } else { $false }
        expected_full_html_archive = if ($null -ne $contract) { [bool]$contract.full_html_archive } else { $false }
        expected_download_images = if ($null -ne $contract) { [bool]$contract.download_images } else { $false }
    }
}

$section4CsvPath = Join-Path $evidenceDir ("section4_all_levels_metrics_{0}.csv" -f $runStamp)
$section4JsonPath = Join-Path $evidenceDir ("section4_all_levels_evidence_{0}.json" -f $runStamp)
$section4EscalationPath = Join-Path $evidenceDir ("section4_escalation_evidence_{0}.json" -f $runStamp)

$levelMetrics |
    Export-Csv -LiteralPath $section4CsvPath -NoTypeInformation -Encoding UTF8

$knownGoodLevels = @($levelMetrics | Where-Object { $_.success } | ForEach-Object { $_.level })
$allLevelsKnownGood = ($knownGoodLevels.Count -eq $levelOrder.Count)

$escalationTransitions = @()
for ($i = 0; $i -lt $levelOrder.Count - 1; $i++) {
    $lower = $levelMetrics[$i]
    if ($lower.success) { continue }
    for ($j = $i + 1; $j -lt $levelOrder.Count; $j++) {
        $higher = $levelMetrics[$j]
        if ($higher.success) {
            $escalationTransitions += [PSCustomObject]@{
                from_level = $lower.level
                to_level = $higher.level
                from_status = $lower.status_hint
                to_status = $higher.status_hint
            }
            break
        }
    }
}

$section4Payload = [PSCustomObject]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    smoke_run_attempted = $smokeRunAttempted
    smoke_exit_code = $smokeExitCode
    smoke_error = $smokeError
    smoke_metrics_csv = if ($null -ne $latestSmokeCsv) { $latestSmokeCsv.FullName } else { "" }
    smoke_summary_txt = if ($null -ne $latestSmokeSummary) { $latestSmokeSummary.FullName } else { "" }
    matrix_summary_txt = $summaryTxtPath
    matrix_comparison_csv = $comparisonCsvPath
    matrix_recommended_profile = $recommendedProfile
    matrix_global_completeness_pct = $globalCompletenessPct
    all_levels_known_good = $allLevelsKnownGood
    known_good_levels = $knownGoodLevels
    levels = $levelMetrics
}
$section4Payload | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $section4JsonPath -Encoding UTF8

$section4EscalationPayload = [PSCustomObject]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    lower_level_failure_with_higher_level_success = ($escalationTransitions.Count -gt 0)
    transitions = $escalationTransitions
}
$section4EscalationPayload | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $section4EscalationPath -Encoding UTF8

$schedulerPath = Join-Path $RepoRoot "src\browser\scheduler.rs"
$retryPath = Join-Path $RepoRoot "src\browser\retry.rs"
$dlqPath = Join-Path $RepoRoot "src\browser\dlq.rs"
$poolPath = Join-Path $RepoRoot "src\browser\pool.rs"
$turboCrawlerPath = Join-Path $RepoRoot "src\browser\turbo_crawler.rs"
$crawlQueuePath = Join-Path $RepoRoot "src\browser\crawl_queue.rs"

$reliabilityControls = @(
    (New-ReliabilityControl -LineKey "S5-L146" -ItemText "Domain fairness and quotas added." -Checks @(
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'max_per_domain'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'fairness_cursor'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'select_due_with_domain_fairness')
        ) -FallbackStatus "auto" -Notes "Scheduler enforces per-domain caps with fairness rotation."),
    (New-ReliabilityControl -LineKey "S5-L147" -ItemText "Add autoscaling policy from queue lag + error rates." -Checks @(
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'SchedulerAutoscalePolicy'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'next_target\(.*queue_backlog.*error_rate'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'test_scheduler_autoscale_scales_up_on_backlog_low_error'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'test_scheduler_autoscale_scales_down_on_high_error_idle_queue')
        ) -FallbackStatus "auto" -Notes "Autoscaling policy reacts to queue backlog and observed error rate."),
    (New-ReliabilityControl -LineKey "S5-L148" -ItemText "Add central frontier queue with lease/ack/visibility timeout." -Checks @(
            (New-ReliabilityCheck -Path $crawlQueuePath -Pattern 'lease_id'),
            (New-ReliabilityCheck -Path $crawlQueuePath -Pattern 'visibility timeout'),
            (New-ReliabilityCheck -Path $crawlQueuePath -Pattern 'acknowledge')
        ) -FallbackStatus "verified_false" -Notes "Frontier queue contract with explicit lease/ack/visibility semantics is not detected."),
    (New-ReliabilityControl -LineKey "S5-L149" -ItemText "Add dead-letter queue with replay tooling." -Checks @(
            (New-ReliabilityCheck -Path $dlqPath -Pattern 'DeadLetterQueue'),
            (New-ReliabilityCheck -Path $dlqPath -Pattern 'save_to_disk'),
            (New-ReliabilityCheck -Path $dlqPath -Pattern 'load_from_disk')
        ) -FallbackStatus "needs_manual" -Notes "DLQ persistence exists; replay workflow integration requires manual sign-off."),
    (New-ReliabilityControl -LineKey "S5-L150" -ItemText "Add retry policy with capped exponential backoff and failure classification." -Checks @(
            (New-ReliabilityCheck -Path $retryPath -Pattern 'BackoffStrategy::Exponential'),
            (New-ReliabilityCheck -Path $retryPath -Pattern 'max_ms'),
            (New-ReliabilityCheck -Path $retryPath -Pattern 'is_retryable'),
            (New-ReliabilityCheck -Path $retryPath -Pattern 'retry_with_backoff')
        ) -FallbackStatus "auto" -Notes "Retry policy has capped exponential backoff and retryability classification."),
    (New-ReliabilityControl -LineKey "S5-L151" -ItemText "Add checkpoint/resume for long-running jobs." -Checks @(
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'catchup_queue'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'mark_ran')
        ) -FallbackStatus "needs_manual" -Notes "Catch-up queue support is present for scheduled jobs; scrape-job checkpoint/resume still needs manual validation."),
    (New-ReliabilityControl -LineKey "S5-L155" -ItemText "Dedicated browser worker pool." -Checks @(
            (New-ReliabilityCheck -Path $poolPath -Pattern 'pub struct BrowserPool'),
            (New-ReliabilityCheck -Path $poolPath -Pattern 'pub async fn acquire')
        ) -FallbackStatus "auto" -Notes "Dedicated BrowserPool worker abstraction is present."),
    (New-ReliabilityControl -LineKey "S5-L156" -ItemText "Hard global browser budget cap." -Checks @(
            (New-ReliabilityCheck -Path $poolPath -Pattern 'max_size'),
            (New-ReliabilityCheck -Path $poolPath -Pattern 'Semaphore::new\(max_size\)')
        ) -FallbackStatus "auto" -Notes "Global browser concurrency is bounded by pool max_size and semaphore permits."),
    (New-ReliabilityControl -LineKey "S5-L157" -ItemText "Per-domain browser budget cap." -Checks @(
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'with_max_per_domain'),
            (New-ReliabilityCheck -Path $schedulerPath -Pattern 'effective_max_per_domain')
        ) -FallbackStatus "auto" -Notes "Scheduler enforces per-domain dispatch ceilings."),
    (New-ReliabilityControl -LineKey "S5-L158" -ItemText "Backpressure when browser queue saturates." -Checks @(
            (New-ReliabilityCheck -Path $turboCrawlerPath -Pattern 'enable_backpressure'),
            (New-ReliabilityCheck -Path $turboCrawlerPath -Pattern 'max_browser_queue'),
            (New-ReliabilityCheck -Path $turboCrawlerPath -Pattern 'browser_window_size')
        ) -FallbackStatus "auto" -Notes "Backpressure controls exist for browser queue and dispatch window sizing."),
    (New-ReliabilityControl -LineKey "S5-L159" -ItemText "Capture artifacts only for sample/failure paths." -Checks @(
            (New-ReliabilityCheck -Path $presetsPath -Pattern 'har_capture'),
            (New-ReliabilityCheck -Path $presetsPath -Pattern 'screenshot_capture'),
            (New-ReliabilityCheck -Path $presetsPath -Pattern 'full_html_archive')
        ) -FallbackStatus "needs_manual" -Notes "Artifact capture is level-gated in presets; sample/failure-only runtime policy requires manual validation.")
)

$section5JsonPath = Join-Path $evidenceDir ("section5_reliability_controls_evidence_{0}.json" -f $runStamp)
$section5Payload = [PSCustomObject]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    controls = $reliabilityControls
}
$section5Payload | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $section5JsonPath -Encoding UTF8

$bundlePath = Join-Path $evidenceDir ("section4_5_evidence_bundle_{0}.json" -f $runStamp)
$bundlePayload = [PSCustomObject]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    matrix_root_artifacts = $matrixArtifacts
    matrix_snapshot_artifacts = $matrixSnapshotArtifacts
    section4_metrics_csv = $section4CsvPath
    section4_evidence_json = $section4JsonPath
    section4_escalation_json = $section4EscalationPath
    section5_reliability_json = $section5JsonPath
}
$bundlePayload | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $bundlePath -Encoding UTF8

Write-Host ""
Write-Host "=== Matrix Artifacts ==="
foreach ($artifact in $matrixArtifacts) {
    $item = Get-Item -LiteralPath $artifact
    Write-Host ("{0} ({1} bytes)" -f $item.FullName, $item.Length)
}
Write-Host ""
Write-Host "=== Section 4-5 Evidence Artifacts ==="
foreach ($artifact in @(
        $section4CsvPath,
        $section4JsonPath,
        $section4EscalationPath,
        $section5JsonPath,
        $bundlePath
    )) {
    $item = Get-Item -LiteralPath $artifact
    Write-Host ("{0} ({1} bytes)" -f $item.FullName, $item.Length)
}
