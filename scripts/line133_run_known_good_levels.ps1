[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$ArtifactsRoot = "",
    [string]$ApiBaseUrl = "",
    [string]$Provider = "zacks",
    [string]$ProxyTier = "direct",
    [string]$KnownGoodTicker = "AAPL",
    [ValidateRange(1, 3600)]
    [int]$WaitSeconds = 180,
    [ValidateRange(1, 120)]
    [int]$PollSeconds = 5,
    [ValidateRange(1, 50)]
    [int]$MaxConcurrency = 1,
    [ValidateRange(1, 300)]
    [int]$PreflightTimeoutSeconds = 20,
    [switch]$AllowSampleUrlProbeFailure
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false

$EXIT_OK = 0
$EXIT_PREFLIGHT_FAILED = 20
$EXIT_SMOKE_FAILED = 30
$EXIT_LEVELS_INCOMPLETE = 31

function Resolve-FullPath {
    param([Parameter(Mandatory = $true)][string]$PathValue)
    return [System.IO.Path]::GetFullPath($PathValue)
}

function Resolve-ApiBase {
    param([string]$ApiBaseUrlParam)

    if (-not [string]::IsNullOrWhiteSpace($ApiBaseUrlParam)) {
        return $ApiBaseUrlParam.Trim().TrimEnd("/")
    }
    if (-not [string]::IsNullOrWhiteSpace($env:SNAPSHOT_API_BASE_URL)) {
        return $env:SNAPSHOT_API_BASE_URL.Trim().TrimEnd("/")
    }
    return "http://127.0.0.1:3001"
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

function To-StringArray {
    param([object]$Value)

    if ($null -eq $Value) {
        return @()
    }

    if ($Value -is [System.Array]) {
        return @($Value | ForEach-Object { [string]$_ })
    }

    return @([string]$Value)
}

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = Resolve-FullPath -PathValue (Join-Path $scriptRoot "..")
} else {
    $RepoRoot = Resolve-FullPath -PathValue $RepoRoot
}

if ([string]::IsNullOrWhiteSpace($ArtifactsRoot)) {
    $ArtifactsRoot = Join-Path $RepoRoot "tallow-search\artifacts\line133"
}
$ArtifactsRoot = Resolve-FullPath -PathValue $ArtifactsRoot

if (-not (Test-Path -LiteralPath $ArtifactsRoot -PathType Container)) {
    New-Item -ItemType Directory -Path $ArtifactsRoot -Force | Out-Null
}

$resolvedApiBase = Resolve-ApiBase -ApiBaseUrlParam $ApiBaseUrl
$knownGoodUrl = "https://www.zacks.com/stock/quote/$KnownGoodTicker"

$runStamp = Get-Date -Format "yyyyMMdd_HHmmss"
$preflightScriptPath = Join-Path $RepoRoot "tallow-search\scripts\zacks_preflight.ps1"
$smokeScriptPath = Join-Path $RepoRoot "tallow-search\scripts\zacks_level_smoke.ps1"
$smokeArtifactsRoot = Join-Path $RepoRoot "tallow-search\artifacts\smoke"

$preflightSummaryJsonPath = Join-Path $ArtifactsRoot ("line133_preflight_summary_{0}.json" -f $runStamp)
$preflightSummaryTxtPath = Join-Path $ArtifactsRoot ("line133_preflight_summary_{0}.txt" -f $runStamp)
$preflightOutputLogPath = Join-Path $ArtifactsRoot ("line133_preflight_output_{0}.log" -f $runStamp)
$preflightOutputProbeCsvPath = Join-Path $ArtifactsRoot ("line133_output_probe_{0}.csv" -f $runStamp)

$smokeOutputLogPath = Join-Path $ArtifactsRoot ("line133_smoke_output_{0}.log" -f $runStamp)
$smokeMetricsCopyPath = Join-Path $ArtifactsRoot ("line133_smoke_metrics_{0}.csv" -f $runStamp)
$smokeSummaryCopyPath = Join-Path $ArtifactsRoot ("line133_smoke_summary_{0}.txt" -f $runStamp)

$levelMatrixCsvPath = Join-Path $ArtifactsRoot ("line133_level_matrix_{0}.csv" -f $runStamp)
$runSummaryJsonPath = Join-Path $ArtifactsRoot ("line133_run_summary_{0}.json" -f $runStamp)
$runSummaryTxtPath = Join-Path $ArtifactsRoot ("line133_run_summary_{0}.txt" -f $runStamp)

$psExe = Join-Path $PSHOME "powershell.exe"
if (-not (Test-Path -LiteralPath $psExe -PathType Leaf)) {
    $psExe = "powershell"
}

$levels = @("L1Quick", "L2Standard", "L3Deep", "L4Complete", "L5Extreme")

if (-not (Test-Path -LiteralPath $preflightScriptPath -PathType Leaf)) {
    throw "Preflight script not found: $preflightScriptPath"
}
if (-not (Test-Path -LiteralPath $smokeScriptPath -PathType Leaf)) {
    throw "Smoke script not found: $smokeScriptPath"
}

$preflightArgs = @(
    "-NoProfile",
    "-ExecutionPolicy", "Bypass",
    "-File", $preflightScriptPath,
    "-ApiBaseUrl", $resolvedApiBase,
    "-OutputCsvPath", $preflightOutputProbeCsvPath,
    "-RequireProxyTier", $ProxyTier,
    "-SampleUrl", $knownGoodUrl,
    "-TimeoutSeconds", "$PreflightTimeoutSeconds",
    "-SummaryJsonPath", $preflightSummaryJsonPath,
    "-SummaryTextPath", $preflightSummaryTxtPath,
    "-Strict"
)

Write-Host ("Running hard preflight: {0}" -f $preflightScriptPath)
$preflightOutputLines = @(& $psExe @preflightArgs 2>&1)
$preflightExitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
Set-Content -LiteralPath $preflightOutputLogPath -Value $preflightOutputLines -Encoding UTF8

$preflightSummary = $null
if (Test-Path -LiteralPath $preflightSummaryJsonPath -PathType Leaf) {
    try {
        $preflightSummary = Get-Content -LiteralPath $preflightSummaryJsonPath -Raw | ConvertFrom-Json
    }
    catch {
        $preflightSummary = $null
    }
}

$preflightAllPassed = $false
$preflightRequiredReadinessPassed = $false
$preflightFailureClass = ""
$preflightFailureClasses = @()
$preflightFailedCheckNames = @()
if ($null -ne $preflightSummary) {
    $preflightAllPassed = [bool]$preflightSummary.all_passed
    $preflightRequiredReadinessPassed = [bool]$preflightSummary.required_readiness_passed
    $preflightFailureClass = [string]$preflightSummary.failure_class
    $preflightFailureClasses = @(To-StringArray -Value $preflightSummary.failure_classes)
    $preflightFailedCheckNames = @(To-StringArray -Value $preflightSummary.failed_check_names)
}
$sampleProbeOnlyFailure = (
    $preflightRequiredReadinessPassed -and
    -not $preflightAllPassed -and
    ($preflightFailedCheckNames.Count -eq 1) -and
    ($preflightFailedCheckNames[0] -eq "sample_url_probe")
)

$preflightHardPassed = ($preflightExitCode -eq 0) -and $preflightAllPassed -and $preflightRequiredReadinessPassed
if (-not $preflightHardPassed -and $AllowSampleUrlProbeFailure.IsPresent -and $sampleProbeOnlyFailure) {
    $preflightHardPassed = $true
    Write-Host "Proceeding despite sample_url_probe failure because required readiness checks passed."
}

$smokeAttempted = $false
$smokeExitCode = $null
$smokeError = ""
$smokeOutputLines = @()
$sourceSmokeMetricsCsv = ""
$sourceSmokeSummaryTxt = ""
$copiedSmokeMetricsCsv = ""
$copiedSmokeSummaryTxt = ""

$levelResults = New-Object System.Collections.Generic.List[object]

if ($preflightHardPassed) {
    if (-not (Test-Path -LiteralPath $smokeArtifactsRoot -PathType Container)) {
        New-Item -ItemType Directory -Path $smokeArtifactsRoot -Force | Out-Null
    }

    $existingSmokeMetrics = @(
        Get-ChildItem -LiteralPath $smokeArtifactsRoot -File -Filter "zacks_level_metrics_*.csv" -ErrorAction SilentlyContinue |
        ForEach-Object { $_.FullName }
    )
    $existingSmokeSummaries = @(
        Get-ChildItem -LiteralPath $smokeArtifactsRoot -File -Filter "zacks_level_summary_*.txt" -ErrorAction SilentlyContinue |
        ForEach-Object { $_.FullName }
    )

    $smokeAttempted = $true
    $smokeArgs = @(
        "-NoProfile",
        "-ExecutionPolicy", "Bypass",
        "-File", $smokeScriptPath,
        "-Provider", $Provider,
        "-ProxyTier", $ProxyTier,
        "-ApiBaseUrl", $resolvedApiBase,
        "-Ticker", $KnownGoodTicker,
        "-SampleSize", "1",
        "-WaitSeconds", "$WaitSeconds",
        "-PollSeconds", "$PollSeconds",
        "-MaxConcurrency", "$MaxConcurrency"
    )

    Write-Host ("Running level matrix smoke with known-good request: {0}" -f $knownGoodUrl)
    $smokeOutputLines = @(& $psExe @smokeArgs 2>&1)
    $smokeExitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
    Set-Content -LiteralPath $smokeOutputLogPath -Value $smokeOutputLines -Encoding UTF8

    $latestSmokeMetrics = Get-ChildItem -LiteralPath $smokeArtifactsRoot -File -Filter "zacks_level_metrics_*.csv" -ErrorAction SilentlyContinue |
        Where-Object { $existingSmokeMetrics -notcontains $_.FullName } |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    $latestSmokeSummary = Get-ChildItem -LiteralPath $smokeArtifactsRoot -File -Filter "zacks_level_summary_*.txt" -ErrorAction SilentlyContinue |
        Where-Object { $existingSmokeSummaries -notcontains $_.FullName } |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1

    if ($null -ne $latestSmokeMetrics) {
        $sourceSmokeMetricsCsv = $latestSmokeMetrics.FullName
        Copy-Item -LiteralPath $latestSmokeMetrics.FullName -Destination $smokeMetricsCopyPath -Force
        $copiedSmokeMetricsCsv = $smokeMetricsCopyPath
    } else {
        $smokeError = "Smoke metrics CSV was not produced."
    }
    if ($null -ne $latestSmokeSummary) {
        $sourceSmokeSummaryTxt = $latestSmokeSummary.FullName
        Copy-Item -LiteralPath $latestSmokeSummary.FullName -Destination $smokeSummaryCopyPath -Force
        $copiedSmokeSummaryTxt = $smokeSummaryCopyPath
    } else {
        if ([string]::IsNullOrWhiteSpace($smokeError)) {
            $smokeError = "Smoke summary TXT was not produced."
        } else {
            $smokeError = "$smokeError Smoke summary TXT was not produced."
        }
    }

    $smokeRows = @()
    if (-not [string]::IsNullOrWhiteSpace($copiedSmokeMetricsCsv) -and (Test-Path -LiteralPath $copiedSmokeMetricsCsv -PathType Leaf)) {
        $smokeRows = @(Import-Csv -LiteralPath $copiedSmokeMetricsCsv)
    }

    $smokeByLevel = @{}
    foreach ($row in $smokeRows) {
        $smokeByLevel[[string]$row.level] = $row
    }

    foreach ($level in $levels) {
        if ($smokeByLevel.ContainsKey($level)) {
            $row = $smokeByLevel[$level]
            $exitCodeForLevel = [int]$row.exit_code
            $statusHintForLevel = [string]$row.status_hint
            $successForLevel = Test-RunSuccess -ExitCode $exitCodeForLevel -StatusHint $statusHintForLevel
            $levelResults.Add([pscustomobject]@{
                    level = $level
                    request_url = $knownGoodUrl
                    preflight_passed = $true
                    executed = $true
                    exit_code = $exitCodeForLevel
                    status_hint = $statusHintForLevel
                    success = $successForLevel
                    job_id = [string]$row.job_id
                    notes = if ($successForLevel) { "known_good_request_executed" } else { "level_run_failed" }
                    metrics_csv = $copiedSmokeMetricsCsv
                    summary_txt = $copiedSmokeSummaryTxt
                }) | Out-Null
        } else {
            $levelResults.Add([pscustomobject]@{
                    level = $level
                    request_url = $knownGoodUrl
                    preflight_passed = $true
                    executed = $false
                    exit_code = -1
                    status_hint = "missing_level_row"
                    success = $false
                    job_id = ""
                    notes = "smoke_output_missing_level_row"
                    metrics_csv = $copiedSmokeMetricsCsv
                    summary_txt = $copiedSmokeSummaryTxt
                }) | Out-Null
        }
    }

    if ($smokeExitCode -ne 0 -and [string]::IsNullOrWhiteSpace($smokeError)) {
        $smokeError = "Smoke script exited with non-zero code: $smokeExitCode"
    }
} else {
    Set-Content -LiteralPath $smokeOutputLogPath -Value @("Smoke execution skipped due to hard preflight failure.") -Encoding UTF8
    foreach ($level in $levels) {
        $levelResults.Add([pscustomobject]@{
                level = $level
                request_url = $knownGoodUrl
                preflight_passed = $false
                executed = $false
                exit_code = -1
                status_hint = "blocked_preflight"
                success = $false
                job_id = ""
                notes = "hard_preflight_failed"
                metrics_csv = ""
                summary_txt = ""
            }) | Out-Null
    }
}

$levelResults |
    Select-Object level, request_url, preflight_passed, executed, exit_code, status_hint, success, job_id, notes, metrics_csv, summary_txt |
    Export-Csv -LiteralPath $levelMatrixCsvPath -NoTypeInformation -Encoding UTF8

$successfulLevelCount = @($levelResults | Where-Object { $_.success }).Count
$allLevelsSuccessful = ($successfulLevelCount -eq $levels.Count)

$runSummary = [pscustomobject]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    run_stamp = $runStamp
    repo_root = $RepoRoot
    artifacts_root = $ArtifactsRoot
    api_base_url = $resolvedApiBase
    provider = $Provider
    proxy_tier = $ProxyTier
    known_good_ticker = $KnownGoodTicker
    known_good_request_url = $knownGoodUrl
    preflight = [pscustomobject]@{
        script_path = $preflightScriptPath
        exit_code = $preflightExitCode
        hard_passed = $preflightHardPassed
        all_passed = $preflightAllPassed
        required_readiness_passed = $preflightRequiredReadinessPassed
        failure_class = $preflightFailureClass
        failure_classes = $preflightFailureClasses
        failed_check_names = $preflightFailedCheckNames
        output_log_path = $preflightOutputLogPath
        summary_json_path = $preflightSummaryJsonPath
        summary_text_path = $preflightSummaryTxtPath
    }
    smoke = [pscustomobject]@{
        script_path = $smokeScriptPath
        attempted = $smokeAttempted
        exit_code = $smokeExitCode
        error = $smokeError
        output_log_path = $smokeOutputLogPath
        source_metrics_csv = $sourceSmokeMetricsCsv
        source_summary_txt = $sourceSmokeSummaryTxt
        copied_metrics_csv = $copiedSmokeMetricsCsv
        copied_summary_txt = $copiedSmokeSummaryTxt
    }
    level_matrix_csv = $levelMatrixCsvPath
    levels_requested = $levels
    successful_level_count = $successfulLevelCount
    all_levels_successful = $allLevelsSuccessful
    level_results = $levelResults
}

$runSummary | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $runSummaryJsonPath -Encoding UTF8

$summaryLines = @(
    "line133 known-good level execution summary",
    ("run_stamp={0}" -f $runStamp),
    ("api_base_url={0}" -f $resolvedApiBase),
    ("known_good_request_url={0}" -f $knownGoodUrl),
    ("preflight_hard_passed={0}" -f $preflightHardPassed),
    ("preflight_exit_code={0}" -f $preflightExitCode),
    ("preflight_summary_json={0}" -f $preflightSummaryJsonPath),
    ("preflight_summary_txt={0}" -f $preflightSummaryTxtPath),
    ("smoke_attempted={0}" -f $smokeAttempted),
    ("smoke_exit_code={0}" -f $(if ($null -eq $smokeExitCode) { "null" } else { $smokeExitCode })),
    ("smoke_error={0}" -f $smokeError),
    ("smoke_metrics_csv={0}" -f $copiedSmokeMetricsCsv),
    ("smoke_summary_txt={0}" -f $copiedSmokeSummaryTxt),
    ("level_matrix_csv={0}" -f $levelMatrixCsvPath),
    ("successful_level_count={0}" -f $successfulLevelCount),
    ("all_levels_successful={0}" -f $allLevelsSuccessful),
    ""
)

foreach ($levelResult in $levelResults) {
    $summaryLines += ("{0}: executed={1}, success={2}, exit_code={3}, status_hint={4}, job_id={5}, notes={6}" -f `
            $levelResult.level,
            $levelResult.executed,
            $levelResult.success,
            $levelResult.exit_code,
            $levelResult.status_hint,
            $levelResult.job_id,
            $levelResult.notes)
}

Set-Content -LiteralPath $runSummaryTxtPath -Value $summaryLines -Encoding UTF8

Write-Host ("Run summary JSON: {0}" -f $runSummaryJsonPath)
Write-Host ("Run summary TXT:  {0}" -f $runSummaryTxtPath)
Write-Host ("Level matrix CSV: {0}" -f $levelMatrixCsvPath)

if (-not $preflightHardPassed) {
    Write-Host "Hard preflight failed. Known-good level execution was blocked."
    exit $EXIT_PREFLIGHT_FAILED
}

if ($smokeAttempted -and $smokeExitCode -ne 0) {
    Write-Host ("Level smoke run failed with exit code {0}." -f $smokeExitCode)
    exit $EXIT_SMOKE_FAILED
}

if (-not $allLevelsSuccessful) {
    Write-Host "Known-good request did not succeed for all levels."
    exit $EXIT_LEVELS_INCOMPLETE
}

exit $EXIT_OK
