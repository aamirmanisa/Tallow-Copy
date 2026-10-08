[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$CurrentMetricsPath,
    [string]$BaselineMetricsPath = "",
    [double]$MaxSuccessRateDropPctPoints = 2.0,
    [double]$MinCurrentSuccessRatePct = 0.0,
    [double]$MaxBlockChallengeRatePct = 10.0,
    [double]$MaxBlockChallengeSpikePctPoints = 3.0,
    [string[]]$BlockChallengePattern = @(
        "401",
        "403",
        "429",
        "block",
        "blocked",
        "challenge",
        "captcha",
        "forbidden",
        "unauthorized",
        "rate_limit",
        "ratelimit",
        "waf",
        "cf_",
        "cloudflare"
    ),
    [string]$OutputJsonPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$BaseDir,
        [switch]$MustExist
    )

    $candidate = if ([System.IO.Path]::IsPathRooted($Path)) {
        $Path
    }
    else {
        Join-Path -Path $BaseDir -ChildPath $Path
    }

    if ($MustExist) {
        if (-not (Test-Path -LiteralPath $candidate)) {
            throw "Path not found: $candidate"
        }
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    return [System.IO.Path]::GetFullPath($candidate)
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -Path $Path -ItemType Directory -Force | Out-Null
    }
}

function Read-JsonObject {
    param([Parameter(Mandatory = $true)][string]$Path)

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Missing JSON file: $Path"
    }

    $raw = Get-Content -LiteralPath $Path -Raw -ErrorAction Stop
    if ([string]::IsNullOrWhiteSpace($raw)) {
        throw "JSON file is empty: $Path"
    }

    try {
        return ($raw | ConvertFrom-Json)
    }
    catch {
        throw "Invalid JSON at $Path : $($_.Exception.Message)"
    }
}

function Try-ParseNumber {
    param($Value)
    if ($null -eq $Value -or $Value -is [bool]) { return $null }
    try {
        $n = [double]$Value
        if ([double]::IsNaN($n) -or [double]::IsInfinity($n)) { return $null }
        return $n
    }
    catch {
        return $null
    }
}

function Get-ValueByPath {
    param(
        [Parameter(Mandatory = $true)][object]$Object,
        [Parameter(Mandatory = $true)][string]$Path
    )

    $current = $Object
    foreach ($segment in ($Path -split '\.')) {
        if ($null -eq $current) { return $null }
        $prop = $current.PSObject.Properties | Where-Object { $_.Name -eq $segment } | Select-Object -First 1
        if ($null -eq $prop) { return $null }
        $current = $prop.Value
    }
    return $current
}

function Get-FirstNumericMetric {
    param(
        [Parameter(Mandatory = $true)][object]$Object,
        [Parameter(Mandatory = $true)][string[]]$CandidatePaths
    )

    foreach ($path in $CandidatePaths) {
        $value = Get-ValueByPath -Object $Object -Path $path
        $parsed = Try-ParseNumber -Value $value
        if ($null -ne $parsed) {
            return [pscustomobject]@{
                found = $true
                path = $path
                value = $parsed
            }
        }
    }

    return [pscustomobject]@{
        found = $false
        path = ""
        value = $null
    }
}

function Convert-RateToPct {
    param(
        [Parameter(Mandatory = $true)][double]$Value,
        [Parameter(Mandatory = $true)][string]$SourcePath
    )

    if ($SourcePath -match '(?i)(pct|percent|percentage)') {
        return $Value
    }

    if ($Value -ge 0.0 -and $Value -le 1.0) {
        return $Value * 100.0
    }

    return $Value
}

function Get-RunArray {
    param([object]$MetricsObject)
    if ($null -eq $MetricsObject) { return @() }

    $prop = $MetricsObject.PSObject.Properties | Where-Object { $_.Name -eq "runs" } | Select-Object -First 1
    if ($null -eq $prop -or $null -eq $prop.Value) {
        return @()
    }
    return @($prop.Value)
}

function Add-CountToMap {
    param(
        [Parameter(Mandatory = $true)][System.Collections.IDictionary]$Map,
        [Parameter(Mandatory = $true)][string]$Key,
        [double]$Count
    )

    if (-not $Map.Contains($Key)) {
        $Map[$Key] = 0.0
    }
    $Map[$Key] = [double]$Map[$Key] + $Count
}

function Build-ErrorKindMap {
    param([object[]]$Runs)

    $result = [ordered]@{}
    foreach ($run in @($Runs)) {
        if ($null -eq $run) { continue }
        $errProp = $run.PSObject.Properties | Where-Object { $_.Name -eq "error_kinds" } | Select-Object -First 1
        if ($null -eq $errProp -or $null -eq $errProp.Value) { continue }

        foreach ($p in $errProp.Value.PSObject.Properties) {
            $name = "$($p.Name)".Trim()
            if ([string]::IsNullOrWhiteSpace($name)) { continue }
            $count = Try-ParseNumber -Value $p.Value
            if ($null -eq $count) { continue }
            Add-CountToMap -Map $result -Key $name -Count $count
        }
    }

    return $result
}

function Matches-AnyPattern {
    param(
        [Parameter(Mandatory = $true)][string]$Text,
        [Parameter(Mandatory = $true)][string[]]$Patterns
    )

    $needle = $Text.ToLowerInvariant()
    foreach ($rawPattern in @($Patterns)) {
        if ([string]::IsNullOrWhiteSpace($rawPattern)) { continue }
        $pattern = "$rawPattern".ToLowerInvariant()
        if ($needle.Contains($pattern)) {
            return $true
        }
    }
    return $false
}

function Get-BlockChallengeCounts {
    param(
        [Parameter(Mandatory = $true)][System.Collections.IDictionary]$ErrorKinds,
        [Parameter(Mandatory = $true)][string[]]$Patterns
    )

    $block = [ordered]@{}
    $nonBlock = [ordered]@{}
    $blockCount = 0.0
    $totalCount = 0.0

    foreach ($key in @($ErrorKinds.Keys | Sort-Object)) {
        $count = Try-ParseNumber -Value $ErrorKinds[$key]
        if ($null -eq $count) { continue }
        $totalCount += $count
        if (Matches-AnyPattern -Text "$key" -Patterns $Patterns) {
            $block[$key] = [math]::Round($count, 6)
            $blockCount += $count
        }
        else {
            $nonBlock[$key] = [math]::Round($count, 6)
        }
    }

    return [pscustomobject]@{
        block_count = [math]::Round($blockCount, 6)
        total_classified_count = [math]::Round($totalCount, 6)
        block_error_kinds = $block
        non_block_error_kinds = $nonBlock
    }
}

function Build-MetricsSnapshot {
    param(
        [Parameter(Mandatory = $true)][object]$MetricsObject,
        [Parameter(Mandatory = $true)][string]$Label,
        [Parameter(Mandatory = $true)][string[]]$BlockPatterns
    )

    $successRateHit = Get-FirstNumericMetric -Object $MetricsObject -CandidatePaths @(
        "aggregate.rates.success_rate",
        "aggregate.success_rate",
        "rates.success_rate",
        "success_rate"
    )
    if (-not $successRateHit.found) {
        throw "$Label metrics JSON missing success-rate field. Expected one of: aggregate.rates.success_rate, aggregate.success_rate, rates.success_rate, success_rate."
    }

    $totalAttemptsHit = Get-FirstNumericMetric -Object $MetricsObject -CandidatePaths @(
        "aggregate.counts.attempts_total",
        "aggregate.attempts_total",
        "counts.attempts_total",
        "attempts_total"
    )
    $totalTargetsHit = Get-FirstNumericMetric -Object $MetricsObject -CandidatePaths @(
        "aggregate.counts.targets_total",
        "aggregate.targets_total",
        "counts.targets_total",
        "targets_total"
    )

    $successRatePct = Convert-RateToPct -Value $successRateHit.value -SourcePath $successRateHit.path

    $runs = Get-RunArray -MetricsObject $MetricsObject
    $errorKinds = Build-ErrorKindMap -Runs $runs
    $blockInfo = Get-BlockChallengeCounts -ErrorKinds $errorKinds -Patterns $BlockPatterns

    $attemptsTotal = $null
    if ($totalAttemptsHit.found) {
        $attemptsTotal = [math]::Round($totalAttemptsHit.value, 6)
    }
    elseif ($blockInfo.total_classified_count -gt 0.0) {
        $attemptsTotal = $blockInfo.total_classified_count
    }

    $denominator = $null
    if ($null -ne $attemptsTotal -and $attemptsTotal -gt 0.0) {
        $denominator = $attemptsTotal
    }
    elseif ($blockInfo.total_classified_count -gt 0.0) {
        $denominator = $blockInfo.total_classified_count
    }

    $blockRatePct = $null
    if ($null -ne $denominator -and $denominator -gt 0.0) {
        $blockRatePct = ($blockInfo.block_count / $denominator) * 100.0
    }

    return [ordered]@{
        label = $Label
        success_rate_pct = [math]::Round($successRatePct, 6)
        attempts_total = $attemptsTotal
        targets_total = if ($totalTargetsHit.found) { [math]::Round($totalTargetsHit.value, 6) } else { $null }
        block_challenge_count = $blockInfo.block_count
        block_challenge_rate_pct = if ($null -ne $blockRatePct) { [math]::Round($blockRatePct, 6) } else { $null }
        block_challenge_error_kinds = $blockInfo.block_error_kinds
        non_block_error_kinds = $blockInfo.non_block_error_kinds
        metric_sources = [ordered]@{
            success_rate = $successRateHit.path
            attempts_total = if ($totalAttemptsHit.found) { $totalAttemptsHit.path } elseif ($blockInfo.total_classified_count -gt 0.0) { "derived:sum(runs.error_kinds)" } else { "" }
            targets_total = if ($totalTargetsHit.found) { $totalTargetsHit.path } else { "" }
            block_challenge_count = "derived:runs.error_kinds(pattern_match)"
        }
    }
}

$scriptDir = if ([string]::IsNullOrWhiteSpace($PSScriptRoot)) { (Get-Location).Path } else { $PSScriptRoot }
$repoRoot = Resolve-AbsolutePath -Path ".." -BaseDir $scriptDir -MustExist

$currentMetricsPathAbs = Resolve-AbsolutePath -Path $CurrentMetricsPath -BaseDir $repoRoot -MustExist
$baselineMetricsPathAbs = $null
if (-not [string]::IsNullOrWhiteSpace($BaselineMetricsPath)) {
    $baselineMetricsPathAbs = Resolve-AbsolutePath -Path $BaselineMetricsPath -BaseDir $repoRoot -MustExist
}

$outputJsonPathAbs = if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $baseDir = Split-Path -Parent $currentMetricsPathAbs
    Join-Path -Path $baseDir -ChildPath "alert_success_drop.json"
}
else {
    Resolve-AbsolutePath -Path $OutputJsonPath -BaseDir $repoRoot
}

Ensure-Directory -Path (Split-Path -Parent $outputJsonPathAbs)

$currentObj = Read-JsonObject -Path $currentMetricsPathAbs
$currentSnapshot = Build-MetricsSnapshot -MetricsObject $currentObj -Label "current" -BlockPatterns $BlockChallengePattern

$baselineSnapshot = $null
if ($null -ne $baselineMetricsPathAbs) {
    $baselineObj = Read-JsonObject -Path $baselineMetricsPathAbs
    $baselineSnapshot = Build-MetricsSnapshot -MetricsObject $baselineObj -Label "baseline" -BlockPatterns $BlockChallengePattern
}

$alerts = New-Object System.Collections.Generic.List[object]

if ($currentSnapshot.success_rate_pct -lt $MinCurrentSuccessRatePct) {
    $alerts.Add([ordered]@{
            code = "SUCCESS_RATE_BELOW_MIN"
            severity = "critical"
            message = ("Current success-rate {0} is below minimum {1} pct." -f $currentSnapshot.success_rate_pct, $MinCurrentSuccessRatePct)
            metric = "success_rate_pct"
            current_value = $currentSnapshot.success_rate_pct
            threshold = $MinCurrentSuccessRatePct
            delta = [math]::Round(($currentSnapshot.success_rate_pct - $MinCurrentSuccessRatePct), 6)
        }) | Out-Null
}

if ($null -ne $currentSnapshot.block_challenge_rate_pct -and $currentSnapshot.block_challenge_rate_pct -gt $MaxBlockChallengeRatePct) {
    $alerts.Add([ordered]@{
            code = "BLOCK_CHALLENGE_RATE_HIGH"
            severity = "critical"
            message = ("Current block/challenge rate {0} exceeds max {1} pct." -f $currentSnapshot.block_challenge_rate_pct, $MaxBlockChallengeRatePct)
            metric = "block_challenge_rate_pct"
            current_value = $currentSnapshot.block_challenge_rate_pct
            threshold = $MaxBlockChallengeRatePct
            delta = [math]::Round(($currentSnapshot.block_challenge_rate_pct - $MaxBlockChallengeRatePct), 6)
        }) | Out-Null
}

$successRateDropPctPoints = $null
$blockChallengeSpikePctPoints = $null

if ($null -ne $baselineSnapshot) {
    $successRateDropPctPoints = [math]::Round(($baselineSnapshot.success_rate_pct - $currentSnapshot.success_rate_pct), 6)
    if ($successRateDropPctPoints -gt $MaxSuccessRateDropPctPoints) {
        $alerts.Add([ordered]@{
                code = "SUCCESS_RATE_DROP"
                severity = "critical"
                message = ("Success-rate dropped by {0} pct-points (baseline={1}, current={2}); threshold={3}." -f $successRateDropPctPoints, $baselineSnapshot.success_rate_pct, $currentSnapshot.success_rate_pct, $MaxSuccessRateDropPctPoints)
                metric = "success_rate_drop_pct_points"
                baseline_value = $baselineSnapshot.success_rate_pct
                current_value = $currentSnapshot.success_rate_pct
                threshold = $MaxSuccessRateDropPctPoints
                delta = $successRateDropPctPoints
            }) | Out-Null
    }

    if ($null -ne $baselineSnapshot.block_challenge_rate_pct -and $null -ne $currentSnapshot.block_challenge_rate_pct) {
        $blockChallengeSpikePctPoints = [math]::Round(($currentSnapshot.block_challenge_rate_pct - $baselineSnapshot.block_challenge_rate_pct), 6)
        if ($blockChallengeSpikePctPoints -gt $MaxBlockChallengeSpikePctPoints) {
            $alerts.Add([ordered]@{
                    code = "BLOCK_CHALLENGE_SPIKE"
                    severity = "critical"
                    message = ("Block/challenge rate spiked by {0} pct-points (baseline={1}, current={2}); threshold={3}." -f $blockChallengeSpikePctPoints, $baselineSnapshot.block_challenge_rate_pct, $currentSnapshot.block_challenge_rate_pct, $MaxBlockChallengeSpikePctPoints)
                    metric = "block_challenge_spike_pct_points"
                    baseline_value = $baselineSnapshot.block_challenge_rate_pct
                    current_value = $currentSnapshot.block_challenge_rate_pct
                    threshold = $MaxBlockChallengeSpikePctPoints
                    delta = $blockChallengeSpikePctPoints
                }) | Out-Null
        }
    }
}

$hasAlert = ($alerts.Count -gt 0)
$statusValue = "OK"
if ($hasAlert) {
    $statusValue = "ALERT"
}

$thresholdsObj = [ordered]@{
    max_success_rate_drop_pct_points = $MaxSuccessRateDropPctPoints
    min_current_success_rate_pct = $MinCurrentSuccessRatePct
    max_block_challenge_rate_pct = $MaxBlockChallengeRatePct
    max_block_challenge_spike_pct_points = $MaxBlockChallengeSpikePctPoints
}

$inputsObj = [ordered]@{
    current_metrics_path = $currentMetricsPathAbs
    baseline_metrics_path = $baselineMetricsPathAbs
    output_json_path = $outputJsonPathAbs
}

$patternObj = [ordered]@{
    block_challenge_pattern = @($BlockChallengePattern)
}

$deltasObj = [ordered]@{
    success_rate_drop_pct_points = $successRateDropPctPoints
    block_challenge_spike_pct_points = $blockChallengeSpikePctPoints
}

$alertArray = @()
foreach ($entry in $alerts) {
    $alertArray += $entry
}

$result = [ordered]@{}
$result["generated_at_utc"] = [DateTime]::UtcNow.ToString("o")
$result["schema_version"] = "alert-success-drop.v1"
$result["status"] = $statusValue
$result["alert"] = $hasAlert
$result["thresholds"] = $thresholdsObj
$result["inputs"] = $inputsObj
$result["pattern_match"] = $patternObj
$result["current"] = $currentSnapshot
$result["baseline"] = $baselineSnapshot
$result["deltas"] = $deltasObj
$result["alerts"] = $alertArray

$json = $result | ConvertTo-Json -Depth 12
$json | Set-Content -LiteralPath $outputJsonPathAbs -Encoding UTF8

if ($hasAlert) {
    Write-Host "[ALERT] Alert criteria met. Output: $outputJsonPathAbs"
    exit 1
}

Write-Host "[OK] No alert criteria met. Output: $outputJsonPathAbs"
exit 0
