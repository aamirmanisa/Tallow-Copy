[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ConfigPath,

    [string]$OutputPlanPath = "",

    [ValidateRange(0.0, 1.0)]
    [double]$JitterRatio = 0.2,

    [ValidateRange(1.0, 10.0)]
    [double]$BackoffFactor = 2.0,

    [ValidateRange(1, 600000)]
    [int]$BackoffBaseMs = 500,

    [ValidateRange(1, 3600000)]
    [int]$BackoffCapMs = 30000,

    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    throw "[retry_budget_engine] $Message"
}

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PathValue,
        [switch]$MustExist
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        Fail "Path was empty."
    }

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        [System.IO.Path]::GetFullPath($PathValue)
    }
    else {
        [System.IO.Path]::GetFullPath((Join-Path (Get-Location).Path $PathValue))
    }

    if ($MustExist -and -not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        Fail "Path not found: $candidate"
    }

    return $candidate
}

function Resolve-PathWithBase {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PathValue,
        [Parameter(Mandatory = $true)]
        [string]$BaseDir,
        [switch]$MustExist
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        Fail "Relative path value was empty."
    }

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        [System.IO.Path]::GetFullPath($PathValue)
    }
    else {
        [System.IO.Path]::GetFullPath((Join-Path $BaseDir $PathValue))
    }

    if ($MustExist -and -not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        Fail "Path not found: $candidate"
    }

    return $candidate
}

function Read-JsonFile {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        Fail "JSON file not found: $Path"
    }

    $raw = Get-Content -LiteralPath $Path -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        Fail "JSON file is empty: $Path"
    }

    try {
        return ($raw | ConvertFrom-Json)
    }
    catch {
        Fail "Invalid JSON at $Path. $($_.Exception.Message)"
    }
}

function Try-GetObjectProperty {
    param(
        [Parameter(Mandatory = $true)]
        [object]$InputObject,
        [Parameter(Mandatory = $true)]
        [string]$Name,
        [Parameter(Mandatory = $true)]
        [ref]$Value
    )

    if ($null -eq $InputObject) {
        $Value.Value = $null
        return $false
    }

    if ($InputObject -is [System.Collections.IDictionary]) {
        if ($InputObject.Contains($Name)) {
            $Value.Value = $InputObject[$Name]
            return $true
        }
        $Value.Value = $null
        return $false
    }

    $property = $InputObject.PSObject.Properties[$Name]
    if ($null -ne $property) {
        $Value.Value = $property.Value
        return $true
    }

    $Value.Value = $null
    return $false
}

function Test-IsObjectLike {
    param([object]$Value)

    if ($null -eq $Value) {
        return $false
    }

    return ($Value -is [System.Collections.IDictionary]) -or ($Value -is [pscustomobject])
}

function Get-ObjectEntries {
    param([object]$InputObject)

    $entries = @()
    if ($null -eq $InputObject) {
        return $entries
    }

    if ($InputObject -is [System.Collections.IDictionary]) {
        foreach ($key in $InputObject.Keys) {
            $entries += [pscustomobject]@{
                key = "$key"
                value = $InputObject[$key]
            }
        }
        return $entries
    }

    foreach ($prop in $InputObject.PSObject.Properties) {
        $entries += [pscustomobject]@{
            key = $prop.Name
            value = $prop.Value
        }
    }

    return $entries
}

function Try-ParseInt {
    param([object]$Value)

    if ($null -eq $Value) {
        return $null
    }

    $result = 0
    if ([int]::TryParse("$Value", [ref]$result)) {
        return $result
    }

    return $null
}

function Try-ParseDouble {
    param([object]$Value)

    if ($null -eq $Value) {
        return $null
    }

    $result = 0.0
    if ([double]::TryParse("$Value", [ref]$result)) {
        return $result
    }

    return $null
}

function Convert-ToIntArray {
    param(
        [object]$Value,
        [string]$FieldName,
        [int]$Min = -2147483648,
        [int]$Max = 2147483647
    )

    if ($null -eq $Value) {
        return @()
    }

    $items = @()
    if ($Value -is [string]) {
        Fail "$FieldName must be an array of integers."
    }

    if (($Value -is [System.Collections.IEnumerable]) -and ($Value -isnot [pscustomobject])) {
        foreach ($item in $Value) {
            $items += $item
        }
    }
    else {
        $items += $Value
    }

    $result = @()
    foreach ($item in $items) {
        $number = Try-ParseInt -Value $item
        if ($null -eq $number) {
            Fail "$FieldName contains a non-integer value."
        }
        if ($number -lt $Min -or $number -gt $Max) {
            Fail "$FieldName value $number is outside allowed range [$Min, $Max]."
        }
        $result += $number
    }

    return $result
}

function Convert-ToStringUrlList {
    param(
        [object]$TargetsValue,
        [string]$FieldName = "targets"
    )

    if ($null -eq $TargetsValue) {
        return @()
    }

    $items = @()
    if (($TargetsValue -is [System.Collections.IEnumerable]) -and ($TargetsValue -isnot [string])) {
        foreach ($item in $TargetsValue) {
            $items += $item
        }
    }
    else {
        Fail "$FieldName must be an array."
    }

    $urls = @()
    foreach ($item in $items) {
        if ($item -is [string]) {
            $url = $item.Trim()
            if ([string]::IsNullOrWhiteSpace($url)) {
                continue
            }
            $urls += $url
            continue
        }

        if (-not (Test-IsObjectLike -Value $item)) {
            Fail "$FieldName entries must be URL strings or objects with a url field."
        }

        $urlValue = $null
        if (-not (Try-GetObjectProperty -InputObject $item -Name "url" -Value ([ref]$urlValue))) {
            Fail "$FieldName object entry is missing field 'url'."
        }

        $url = "$urlValue".Trim()
        if ([string]::IsNullOrWhiteSpace($url)) {
            continue
        }
        $urls += $url
    }

    return $urls
}

function Normalize-RetryPolicy {
    param(
        [object]$FallbackPolicy,
        [object]$GlobalRetry,
        [object]$DomainRetry
    )

    $resolved = [ordered]@{
        max_attempts = 3
        wave_concurrency = @()
        retry_on_status = @()
        retry_on_transport_errors = $true
        backoff_ms = @()
        retry_budget_by_error_class = [ordered]@{}
    }

    if ($null -ne $FallbackPolicy) {
        $resolved.max_attempts = [int]$FallbackPolicy.max_attempts
        $resolved.wave_concurrency = @($FallbackPolicy.wave_concurrency)
        $resolved.retry_on_status = @($FallbackPolicy.retry_on_status)
        $resolved.retry_on_transport_errors = [bool]$FallbackPolicy.retry_on_transport_errors
        $resolved.backoff_ms = @($FallbackPolicy.backoff_ms)
        $resolved.retry_budget_by_error_class = [ordered]@{}
        foreach ($entry in (Get-ObjectEntries -InputObject $FallbackPolicy.retry_budget_by_error_class)) {
            $resolved.retry_budget_by_error_class[$entry.key] = $entry.value
        }
    }

    foreach ($layer in @($GlobalRetry, $DomainRetry)) {
        if (-not (Test-IsObjectLike -Value $layer)) {
            continue
        }

        $value = $null

        if (Try-GetObjectProperty -InputObject $layer -Name "max_attempts" -Value ([ref]$value)) {
            $candidate = Try-ParseInt -Value $value
            if ($null -eq $candidate -or $candidate -lt 1) {
                Fail "retry.max_attempts must be an integer >= 1."
            }
            $resolved.max_attempts = $candidate
        }

        if (Try-GetObjectProperty -InputObject $layer -Name "wave_concurrency" -Value ([ref]$value)) {
            $resolved.wave_concurrency = Convert-ToIntArray -Value $value -FieldName "retry.wave_concurrency" -Min 1 -Max 100000
        }

        if (Try-GetObjectProperty -InputObject $layer -Name "retry_on_status" -Value ([ref]$value)) {
            $statuses = Convert-ToIntArray -Value $value -FieldName "retry.retry_on_status" -Min 100 -Max 599
            $resolved.retry_on_status = @($statuses | Sort-Object -Unique)
        }

        if (Try-GetObjectProperty -InputObject $layer -Name "retry_on_transport_errors" -Value ([ref]$value)) {
            $resolved.retry_on_transport_errors = [bool]$value
        }

        if (Try-GetObjectProperty -InputObject $layer -Name "backoff_ms" -Value ([ref]$value)) {
            $resolved.backoff_ms = Convert-ToIntArray -Value $value -FieldName "retry.backoff_ms" -Min 0 -Max 3600000
        }

        $budgetKeys = @("retry_budget_by_error_class", "budget_by_error_class", "retry_budget")
        foreach ($budgetKey in $budgetKeys) {
            $budgetValue = $null
            if (Try-GetObjectProperty -InputObject $layer -Name $budgetKey -Value ([ref]$budgetValue)) {
                if (-not (Test-IsObjectLike -Value $budgetValue)) {
                    Fail "retry.$budgetKey must be an object when present."
                }

                $normalizedBudget = [ordered]@{}
                foreach ($entry in (Get-ObjectEntries -InputObject $budgetValue)) {
                    $candidateBudget = Try-ParseInt -Value $entry.value
                    if ($null -eq $candidateBudget -or $candidateBudget -lt 0) {
                        Fail "retry.$budgetKey.$($entry.key) must be an integer >= 0."
                    }
                    $normalizedBudget[$entry.key] = $candidateBudget
                }

                $resolved.retry_budget_by_error_class = $normalizedBudget
                break
            }
        }
    }

    return [pscustomobject]$resolved
}

function Get-RetryableClassMap {
    param([object]$Policy)

    $classMap = [ordered]@{
        transport = $false
        timeout = $false
        rate_limited = $false
        server = $false
        auth = $false
        other = $false
    }

    if ([bool]$Policy.retry_on_transport_errors) {
        $classMap.transport = $true
    }

    foreach ($status in @($Policy.retry_on_status)) {
        if ($status -eq 408) {
            $classMap.timeout = $true
            continue
        }
        if ($status -eq 429) {
            $classMap.rate_limited = $true
            continue
        }
        if ($status -ge 500 -and $status -le 599) {
            $classMap.server = $true
            continue
        }
        if ($status -eq 401 -or $status -eq 403) {
            $classMap.auth = $true
            continue
        }
        $classMap.other = $true
    }

    return $classMap
}

function Build-ErrorClassBudget {
    param(
        [object]$Policy,
        [int]$RetryBudgetPerRequest
    )

    $retryableMap = Get-RetryableClassMap -Policy $Policy
    $budget = [ordered]@{}

    foreach ($className in @("transport", "timeout", "rate_limited", "server", "auth", "other")) {
        $rawBudget = $null
        if (Try-GetObjectProperty -InputObject $Policy.retry_budget_by_error_class -Name $className -Value ([ref]$rawBudget)) {
            $candidate = Try-ParseInt -Value $rawBudget
            if ($null -eq $candidate -or $candidate -lt 0) {
                Fail "retry_budget_by_error_class.$className must be an integer >= 0."
            }
            $budget[$className] = [math]::Min($candidate, $RetryBudgetPerRequest)
            continue
        }

        $budget[$className] = if ($retryableMap[$className]) { $RetryBudgetPerRequest } else { 0 }
    }

    return [pscustomobject]@{
        retryable = $retryableMap
        budget_per_request = $budget
    }
}

function Get-DeterministicJitterUnit {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Seed
    )

    $bytes = [System.Text.Encoding]::UTF8.GetBytes($Seed)
    $hashAlgo = [System.Security.Cryptography.SHA256]::Create()
    try {
        $hashBytes = $hashAlgo.ComputeHash($bytes)
    }
    finally {
        $hashAlgo.Dispose()
    }

    $intVal = [System.BitConverter]::ToUInt32($hashBytes, 0)
    $unit = [double]$intVal / [double][UInt32]::MaxValue
    return $unit
}

function Build-BackoffSchedule {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Policy,
        [Parameter(Mandatory = $true)]
        [string]$Domain,
        [Parameter(Mandatory = $true)]
        [string]$ConfigHash,
        [Parameter(Mandatory = $true)]
        [double]$JitterRatio,
        [Parameter(Mandatory = $true)]
        [double]$BackoffFactor,
        [Parameter(Mandatory = $true)]
        [int]$BackoffBaseMs,
        [Parameter(Mandatory = $true)]
        [int]$BackoffCapMs
    )

    $retryCount = [math]::Max(0, [int]$Policy.max_attempts - 1)
    $schedule = @()
    if ($retryCount -le 0) {
        return $schedule
    }

    $seededBase = @($Policy.backoff_ms)
    $lastConfigured = if ($seededBase.Count -gt 0) { [int]$seededBase[$seededBase.Count - 1] } else { $BackoffBaseMs }

    for ($i = 0; $i -lt $retryCount; $i++) {
        $configuredDelay = if ($i -lt $seededBase.Count) {
            [int]$seededBase[$i]
        }
        else {
            $power = if ($seededBase.Count -gt 0) { $i - ($seededBase.Count - 1) } else { $i }
            [int][math]::Round($lastConfigured * [math]::Pow($BackoffFactor, $power))
        }

        $baseDelay = [math]::Min($BackoffCapMs, [math]::Max(0, $configuredDelay))
        $jitterWindow = [int][math]::Round($baseDelay * $JitterRatio)

        $seed = "$Domain|$($i + 2)|$ConfigHash|$baseDelay"
        $jitterUnit = Get-DeterministicJitterUnit -Seed $seed
        $jitterSigned = ($jitterUnit * 2.0) - 1.0
        $jitterMs = [int][math]::Round($jitterSigned * $jitterWindow)
        $resolvedDelay = [int][math]::Max(0, $baseDelay + $jitterMs)

        $schedule += [ordered]@{
            retry_number = $i + 1
            applies_to_attempt = $i + 2
            base_delay_ms = $baseDelay
            jitter_window_ms = $jitterWindow
            jitter_ms = $jitterMs
            delay_ms = $resolvedDelay
            min_delay_ms = [math]::Max(0, $baseDelay - $jitterWindow)
            max_delay_ms = $baseDelay + $jitterWindow
        }
    }

    return $schedule
}

function Get-DomainFromUrl {
    param([string]$Url)

    try {
        $uri = [System.Uri]$Url
        return $uri.Host.ToLowerInvariant()
    }
    catch {
        return $null
    }
}

function Build-FallbackPolicy {
    param([object]$ConfigObject)

    $connections = $null
    $limitsValue = $null
    if (Try-GetObjectProperty -InputObject $ConfigObject -Name "limits" -Value ([ref]$limitsValue)) {
        $connectionsValue = $null
        if (Try-GetObjectProperty -InputObject $limitsValue -Name "connections" -Value ([ref]$connectionsValue)) {
            $candidateConnections = Try-ParseInt -Value $connectionsValue
            if ($null -ne $candidateConnections -and $candidateConnections -gt 0) {
                $connections = $candidateConnections
            }
        }
    }

    $maxAttempts = 3
    $defaultsValue = $null
    if (Try-GetObjectProperty -InputObject $ConfigObject -Name "defaults" -Value ([ref]$defaultsValue)) {
        $maxRetriesValue = $null
        if (Try-GetObjectProperty -InputObject $defaultsValue -Name "max_retries" -Value ([ref]$maxRetriesValue)) {
            $candidateRetries = Try-ParseInt -Value $maxRetriesValue
            if ($null -ne $candidateRetries -and $candidateRetries -ge 0) {
                $maxAttempts = $candidateRetries + 1
            }
        }
    }

    $waveConcurrency = @()
    if ($null -ne $connections) {
        $w1 = [int]$connections
        $w2 = [int][math]::Max(1, [math]::Ceiling($w1 * 0.4))
        $w3 = [int][math]::Max(1, [math]::Ceiling($w1 * 0.15))
        $waveConcurrency = @($w1, $w2, $w3)
    }
    else {
        $waveConcurrency = @(200, 80, 30)
    }

    return [pscustomobject]@{
        max_attempts = $maxAttempts
        wave_concurrency = $waveConcurrency
        retry_on_status = @(408, 429, 500, 502, 503, 504)
        retry_on_transport_errors = $true
        backoff_ms = @()
        retry_budget_by_error_class = [ordered]@{}
    }
}

function Resolve-ManifestContext {
    param(
        [Parameter(Mandatory = $true)]
        [object]$ConfigObject,
        [Parameter(Mandatory = $true)]
        [string]$ResolvedConfigPath
    )

    $configDir = Split-Path -Path $ResolvedConfigPath -Parent

    $manifestTargets = $null
    if (Try-GetObjectProperty -InputObject $ConfigObject -Name "targets" -Value ([ref]$manifestTargets)) {
        return [pscustomobject]@{
            source_kind = "manifest"
            manifest_path = $ResolvedConfigPath
            manifest = $ConfigObject
        }
    }

    $manifestValue = $null
    if (Try-GetObjectProperty -InputObject $ConfigObject -Name "manifest" -Value ([ref]$manifestValue)) {
        $sourcePathValue = $null
        if (Try-GetObjectProperty -InputObject $manifestValue -Name "source_path" -Value ([ref]$sourcePathValue)) {
            $resolvedManifestPath = Resolve-PathWithBase -PathValue "$sourcePathValue" -BaseDir $configDir -MustExist
            $manifest = Read-JsonFile -Path $resolvedManifestPath
            return [pscustomobject]@{
                source_kind = "launch_config_with_manifest"
                manifest_path = $resolvedManifestPath
                manifest = $manifest
            }
        }
    }

    $inputValue = $null
    $targetsValue = $null
    if (Try-GetObjectProperty -InputObject $ConfigObject -Name "input" -Value ([ref]$inputValue)) {
        [void](Try-GetObjectProperty -InputObject $inputValue -Name "targets" -Value ([ref]$targetsValue))
    }

    $syntheticManifest = [ordered]@{
        targets = if ($null -eq $targetsValue) { @() } else { $targetsValue }
    }

    $retryValue = $null
    if (Try-GetObjectProperty -InputObject $ConfigObject -Name "retry" -Value ([ref]$retryValue)) {
        $syntheticManifest.retry = $retryValue
    }

    return [pscustomobject]@{
        source_kind = "synthetic_from_launch_config"
        manifest_path = $null
        manifest = [pscustomobject]$syntheticManifest
    }
}

$resolvedConfigPath = Resolve-AbsolutePath -PathValue $ConfigPath -MustExist
$configObject = Read-JsonFile -Path $resolvedConfigPath

$manifestContext = Resolve-ManifestContext -ConfigObject $configObject -ResolvedConfigPath $resolvedConfigPath
$manifestObject = $manifestContext.manifest

$targetsValue = $null
if (-not (Try-GetObjectProperty -InputObject $manifestObject -Name "targets" -Value ([ref]$targetsValue))) {
    Fail "Manifest/config does not include a 'targets' array."
}

$targetUrls = Convert-ToStringUrlList -TargetsValue $targetsValue -FieldName "targets"
if ($targetUrls.Count -lt 1) {
    Fail "No target URLs found after normalization."
}

$fallbackPolicy = Build-FallbackPolicy -ConfigObject $configObject

$globalRetry = $null
[void](Try-GetObjectProperty -InputObject $manifestObject -Name "retry" -Value ([ref]$globalRetry))
$globalPolicy = Normalize-RetryPolicy -FallbackPolicy $fallbackPolicy -GlobalRetry $globalRetry -DomainRetry $null

$perDomainValue = $null
[void](Try-GetObjectProperty -InputObject $manifestObject -Name "per_domain" -Value ([ref]$perDomainValue))
if ($null -ne $perDomainValue -and -not (Test-IsObjectLike -Value $perDomainValue)) {
    Fail "per_domain must be an object when present."
}

$domainTargetCounts = @{}
foreach ($url in $targetUrls) {
    $domain = Get-DomainFromUrl -Url $url
    if ([string]::IsNullOrWhiteSpace($domain)) {
        continue
    }

    if (-not $domainTargetCounts.ContainsKey($domain)) {
        $domainTargetCounts[$domain] = 0
    }
    $domainTargetCounts[$domain] = [int]$domainTargetCounts[$domain] + 1
}

$domainNames = New-Object System.Collections.Generic.HashSet[string]
foreach ($domain in $domainTargetCounts.Keys) {
    [void]$domainNames.Add("$domain")
}
foreach ($entry in (Get-ObjectEntries -InputObject $perDomainValue)) {
    if (-not [string]::IsNullOrWhiteSpace($entry.key)) {
        [void]$domainNames.Add($entry.key.ToLowerInvariant())
    }
}

$domainList = @()
foreach ($item in $domainNames) {
    $domainList += "$item"
}
$domainList = @($domainList | Sort-Object)
$configHash = (Get-FileHash -LiteralPath $resolvedConfigPath -Algorithm SHA256).Hash.ToLowerInvariant()

$domainPlans = @()
$targetPlans = @()

foreach ($domain in $domainList) {
    $domainOverride = $null
    foreach ($entry in (Get-ObjectEntries -InputObject $perDomainValue)) {
        if ($entry.key.ToLowerInvariant() -eq $domain) {
            $domainOverride = $entry.value
            break
        }
    }

    $domainRetry = $null
    if (Test-IsObjectLike -Value $domainOverride) {
        [void](Try-GetObjectProperty -InputObject $domainOverride -Name "retry" -Value ([ref]$domainRetry))
    }

    $resolvedPolicy = Normalize-RetryPolicy -FallbackPolicy $globalPolicy -GlobalRetry $null -DomainRetry $domainRetry
    $retryBudgetPerRequest = [math]::Max(0, [int]$resolvedPolicy.max_attempts - 1)
    $errorBudget = Build-ErrorClassBudget -Policy $resolvedPolicy -RetryBudgetPerRequest $retryBudgetPerRequest
    $schedule = Build-BackoffSchedule `
        -Policy $resolvedPolicy `
        -Domain $domain `
        -ConfigHash $configHash `
        -JitterRatio $JitterRatio `
        -BackoffFactor $BackoffFactor `
        -BackoffBaseMs $BackoffBaseMs `
        -BackoffCapMs $BackoffCapMs

    $domainPlans += [ordered]@{
        domain = $domain
        target_count = if ($domainTargetCounts.ContainsKey($domain)) { [int]$domainTargetCounts[$domain] } else { 0 }
        policy = [ordered]@{
            max_attempts = [int]$resolvedPolicy.max_attempts
            retry_budget_per_request = $retryBudgetPerRequest
            wave_concurrency = @($resolvedPolicy.wave_concurrency)
            retry_on_status = @($resolvedPolicy.retry_on_status)
            retry_on_transport_errors = [bool]$resolvedPolicy.retry_on_transport_errors
            backoff_source_ms = @($resolvedPolicy.backoff_ms)
        }
        error_class = [ordered]@{
            retryable = $errorBudget.retryable
            budget_per_request = $errorBudget.budget_per_request
        }
        backoff_schedule = $schedule
    }
}

foreach ($url in $targetUrls) {
    $domain = Get-DomainFromUrl -Url $url
    if ([string]::IsNullOrWhiteSpace($domain)) {
        $domain = "_unknown_"
    }

    $targetPlans += [ordered]@{
        url = $url
        domain = $domain
        domain_plan_ref = $domain
    }
}

$maxAttemptsMin = $null
$maxAttemptsMax = $null
if ($domainPlans.Count -gt 0) {
    $attempts = @($domainPlans | ForEach-Object { [int]$_.policy.max_attempts })
    if ($attempts.Count -gt 0) {
        $maxAttemptsMin = ($attempts | Measure-Object -Minimum).Minimum
        $maxAttemptsMax = ($attempts | Measure-Object -Maximum).Maximum
    }
}

$plan = [ordered]@{
    schema_version = "tallow.retry.plan.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    source = [ordered]@{
        config_path = $resolvedConfigPath
        config_sha256 = $configHash
        source_kind = $manifestContext.source_kind
        manifest_path = $manifestContext.manifest_path
    }
    engine = [ordered]@{
        task_ids = @("TSK-0404", "TSK-0405")
        generator = "scripts/retry_budget_engine.ps1"
    }
    defaults = [ordered]@{
        jitter_ratio = $JitterRatio
        backoff_factor = $BackoffFactor
        backoff_base_ms = $BackoffBaseMs
        backoff_cap_ms = $BackoffCapMs
    }
    summary = [ordered]@{
        target_count = $targetPlans.Count
        domain_count = $domainPlans.Count
        max_attempts_min = $maxAttemptsMin
        max_attempts_max = $maxAttemptsMax
    }
    global_policy = [ordered]@{
        max_attempts = [int]$globalPolicy.max_attempts
        retry_budget_per_request = [math]::Max(0, [int]$globalPolicy.max_attempts - 1)
        wave_concurrency = @($globalPolicy.wave_concurrency)
        retry_on_status = @($globalPolicy.retry_on_status)
        retry_on_transport_errors = [bool]$globalPolicy.retry_on_transport_errors
        backoff_source_ms = @($globalPolicy.backoff_ms)
    }
    domains = $domainPlans
    targets = $targetPlans
    launcher_hints = [ordered]@{
        expected_env = [ordered]@{
            TALLOW_RETRY_PLAN_PATH = "<path to this plan json>"
        }
        note = "Launcher tools can load this plan and enforce domain/error-class budgets before issuing retries."
    }
}

$planJson = $plan | ConvertTo-Json -Depth 100

$resolvedOutputPath = if ([string]::IsNullOrWhiteSpace($OutputPlanPath)) {
    $configDir = Split-Path -Path $resolvedConfigPath -Parent
    $configName = [System.IO.Path]::GetFileNameWithoutExtension($resolvedConfigPath)
    Join-Path $configDir "$configName.retry_plan.json"
}
else {
    Resolve-AbsolutePath -PathValue $OutputPlanPath
}

if ($DryRun) {
    Write-Host "[retry_budget_engine] Dry run mode. Plan was not written."
    Write-Host "[retry_budget_engine] Suggested output path: $resolvedOutputPath"
}
else {
    $outputDir = Split-Path -Path $resolvedOutputPath -Parent
    if (-not [string]::IsNullOrWhiteSpace($outputDir) -and -not (Test-Path -LiteralPath $outputDir)) {
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    }

    Set-Content -LiteralPath $resolvedOutputPath -Value $planJson -Encoding UTF8
    Write-Host "[retry_budget_engine] Wrote plan: $resolvedOutputPath"
}

Write-Host "[retry_budget_engine] Domains: $($plan.summary.domain_count) | Targets: $($plan.summary.target_count) | Attempts range: $($plan.summary.max_attempts_min)-$($plan.summary.max_attempts_max)"
Write-Host ""
Write-Host "Launcher integration hint:"
Write-Host ".\scripts\launch_tallow_parallel.ps1 -ConfigPath `"$resolvedConfigPath`""
Write-Host "# and pass plan path to orchestration tools via env var:"
Write-Host "`$env:TALLOW_RETRY_PLAN_PATH = `"$resolvedOutputPath`""
