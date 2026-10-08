[CmdletBinding()]
param(
    [string]$ManifestPath = "",
    [string]$ManifestJson = "",
    [string]$ReportPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [switch]$MustExist
    )

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        $PathValue
    }
    else {
        Join-Path -Path (Get-Location).Path -ChildPath $PathValue
    }

    if ($MustExist) {
        if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            throw "Path not found: $candidate"
        }
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    return [System.IO.Path]::GetFullPath($candidate)
}

function Test-ObjectLike {
    param([object]$Value)

    if ($null -eq $Value) {
        return $false
    }

    return ($Value -is [System.Collections.IDictionary]) -or ($Value -is [pscustomobject])
}

function Test-HasProperty {
    param(
        [Parameter(Mandatory = $true)][object]$InputObject,
        [Parameter(Mandatory = $true)][string]$Name
    )

    if ($InputObject -is [System.Collections.IDictionary]) {
        return $InputObject.Contains($Name)
    }

    return $null -ne $InputObject.PSObject.Properties[$Name]
}

function Get-PropertyValue {
    param(
        [Parameter(Mandatory = $true)][object]$InputObject,
        [Parameter(Mandatory = $true)][string]$Name,
        [object]$DefaultValue = $null
    )

    if ($InputObject -is [System.Collections.IDictionary]) {
        if ($InputObject.Contains($Name)) {
            return $InputObject[$Name]
        }
        return $DefaultValue
    }

    $property = $InputObject.PSObject.Properties[$Name]
    if ($null -ne $property) {
        return $property.Value
    }

    return $DefaultValue
}

function Get-PropertyNames {
    param([Parameter(Mandatory = $true)][object]$InputObject)

    if ($InputObject -is [System.Collections.IDictionary]) {
        return @($InputObject.Keys)
    }

    return @($InputObject.PSObject.Properties | ForEach-Object { $_.Name })
}

function Add-Issue {
    param(
        [System.Collections.ArrayList]$Collection,
        [Parameter(Mandatory = $true)][string]$Severity,
        [Parameter(Mandatory = $true)][string]$Code,
        [Parameter(Mandatory = $true)][string]$Message,
        [string]$Path = "",
        [string]$Target = ""
    )

    [void]$Collection.Add([pscustomobject]@{
        severity = $Severity
        code     = $Code
        message  = $Message
        path     = $Path
        target   = $Target
    })
}

function Read-Manifest {
    param(
        [string]$Path,
        [string]$Json
    )

    if (-not [string]::IsNullOrWhiteSpace($Path) -and -not [string]::IsNullOrWhiteSpace($Json)) {
        throw "Specify either -ManifestPath or -ManifestJson, not both."
    }

    if ([string]::IsNullOrWhiteSpace($Path) -and [string]::IsNullOrWhiteSpace($Json)) {
        throw "Specify -ManifestPath or -ManifestJson."
    }

    $sourcePath = ""
    $raw = $Json
    if (-not [string]::IsNullOrWhiteSpace($Path)) {
        $sourcePath = Resolve-AbsolutePath -PathValue $Path -MustExist
        $raw = Get-Content -LiteralPath $sourcePath -Raw
    }

    if ([string]::IsNullOrWhiteSpace($raw)) {
        throw "Manifest JSON is empty."
    }

    try {
        $parsed = $raw | ConvertFrom-Json
    }
    catch {
        throw "Manifest is not valid JSON. $($_.Exception.Message)"
    }

    return [pscustomobject]@{
        source_path = $sourcePath
        manifest    = $parsed
    }
}

function Convert-ToArray {
    param([object]$Value)

    if ($null -eq $Value) {
        return @()
    }

    if ($Value -is [System.Array]) {
        return @($Value)
    }

    return @($Value)
}

function Test-ValidDomainPattern {
    param([string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }

    $trimmed = $Value.Trim()
    if ($trimmed -match '^[a-z][a-z0-9+.-]*://') {
        return $false
    }
    if ($trimmed.Contains('/')) {
        return $false
    }

    return $trimmed -match '^(\*\.)?([a-zA-Z0-9-]+\.)+[a-zA-Z0-9-]+$'
}

function Test-DomainPatternMatch {
    param(
        [string]$Pattern,
        [string]$HostName
    )

    if ([string]::IsNullOrWhiteSpace($Pattern) -or [string]::IsNullOrWhiteSpace($HostName)) {
        return $false
    }

    $normalizedPattern = $Pattern.Trim().ToLowerInvariant()
    $normalizedHost = $HostName.Trim().ToLowerInvariant()

    if ($normalizedPattern -eq $normalizedHost) {
        return $true
    }

    if ($normalizedPattern.StartsWith("*.")) {
        $suffix = $normalizedPattern.Substring(1)
        return $normalizedHost.EndsWith($suffix)
    }

    if ($normalizedPattern.Contains("*")) {
        $wildcard = New-Object System.Management.Automation.WildcardPattern(
            $normalizedPattern,
            [System.Management.Automation.WildcardOptions]::IgnoreCase
        )
        return $wildcard.IsMatch($normalizedHost)
    }

    return $false
}

function Test-UrlPatternMatch {
    param(
        [string]$Pattern,
        [string]$Url
    )

    if ([string]::IsNullOrWhiteSpace($Pattern) -or [string]::IsNullOrWhiteSpace($Url)) {
        return $false
    }

    $wildcard = New-Object System.Management.Automation.WildcardPattern(
        $Pattern.Trim(),
        [System.Management.Automation.WildcardOptions]::IgnoreCase
    )
    return $wildcard.IsMatch($Url)
}

function Get-StringList {
    param(
        [object]$Object,
        [string]$Name,
        [string]$Path,
        [System.Collections.ArrayList]$Violations
    )

    if ($null -eq $Object -or -not (Test-HasProperty -InputObject $Object -Name $Name)) {
        return @()
    }

    $value = Get-PropertyValue -InputObject $Object -Name $Name
    if ($value -isnot [System.Array] -and $value -isnot [string]) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.selector_list_type" -Message "$Path.$Name must be an array of strings." -Path "$Path.$Name"
        return @()
    }

    $items = @()
    $index = 0
    foreach ($item in (Convert-ToArray -Value $value)) {
        if ($item -isnot [string] -or [string]::IsNullOrWhiteSpace($item)) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.selector_list_value" -Message "$Path.$Name[$index] must be a non-empty string." -Path "$Path.$Name[$index]"
        }
        else {
            $items += $item.Trim()
        }
        $index++
    }

    return $items
}

function Get-NormalizedTargets {
    param(
        [object]$Manifest,
        [System.Collections.ArrayList]$Violations
    )

    $targetsValue = Get-PropertyValue -InputObject $Manifest -Name "targets"
    if ($null -eq $targetsValue) {
        Add-Issue -Collection $Violations -Severity "error" -Code "manifest.targets_required" -Message "Manifest must include targets as a non-empty array." -Path "targets"
        return @()
    }

    $targets = @()
    $index = 0
    foreach ($target in (Convert-ToArray -Value $targetsValue)) {
        $url = ""
        if ($target -is [string]) {
            $url = $target.Trim()
        }
        elseif (Test-ObjectLike -Value $target) {
            $urlValue = Get-PropertyValue -InputObject $target -Name "url"
            if ($null -ne $urlValue) {
                $url = "$urlValue".Trim()
            }
        }

        if ([string]::IsNullOrWhiteSpace($url)) {
            Add-Issue -Collection $Violations -Severity "error" -Code "manifest.target_url_required" -Message "targets[$index] must be a URL string or object with a url field." -Path "targets[$index]"
            $index++
            continue
        }

        $uri = $null
        $parsed = [System.Uri]::TryCreate($url, [System.UriKind]::Absolute, [ref]$uri)
        if (-not $parsed -or ($uri.Scheme -ne "http" -and $uri.Scheme -ne "https")) {
            Add-Issue -Collection $Violations -Severity "error" -Code "manifest.target_url_invalid" -Message "targets[$index] must be an absolute http/https URL." -Path "targets[$index]" -Target $url
            $index++
            continue
        }

        $targets += [pscustomobject]@{
            index = $index
            url   = $url
            host  = $uri.Host.ToLowerInvariant()
        }
        $index++
    }

    if ($targets.Count -eq 0) {
        Add-Issue -Collection $Violations -Severity "error" -Code "manifest.targets_empty" -Message "Manifest must contain at least one valid target URL." -Path "targets"
    }

    return $targets
}

function Validate-SelectorObject {
    param(
        [object]$Selector,
        [string]$Path,
        [bool]$RequireAnySelector,
        [System.Collections.ArrayList]$Violations
    )

    if (-not (Test-ObjectLike -Value $Selector)) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.selector_object_required" -Message "$Path must be an object." -Path $Path
        return [pscustomobject]@{ domains = @(); url_patterns = @() }
    }

    $allowedProperties = @("domains", "url_patterns")
    foreach ($propertyName in (Get-PropertyNames -InputObject $Selector)) {
        if ($allowedProperties -notcontains $propertyName) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.selector_unknown_property" -Message "$Path.$propertyName is not supported. Use domains or url_patterns." -Path "$Path.$propertyName"
        }
    }

    $domains = @(Get-StringList -Object $Selector -Name "domains" -Path $Path -Violations $Violations)
    $urlPatterns = @(Get-StringList -Object $Selector -Name "url_patterns" -Path $Path -Violations $Violations)

    for ($i = 0; $i -lt $domains.Count; $i++) {
        if (-not (Test-ValidDomainPattern -Value $domains[$i])) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.domain_pattern_invalid" -Message "$Path.domains[$i] must be a hostname or wildcard hostname like *.example.com." -Path "$Path.domains[$i]" -Target $domains[$i]
        }
    }

    for ($i = 0; $i -lt $urlPatterns.Count; $i++) {
        $pattern = $urlPatterns[$i]
        if ($pattern -notmatch '^https?\://') {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.url_pattern_invalid" -Message "$Path.url_patterns[$i] must start with http:// or https:// and may include wildcard characters." -Path "$Path.url_patterns[$i]" -Target $pattern
        }
    }

    if ($RequireAnySelector -and ($domains.Count + $urlPatterns.Count) -eq 0) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.allowlist_empty" -Message "$Path must include at least one domain or url_patterns entry." -Path $Path
    }

    return [pscustomobject]@{
        domains      = $domains
        url_patterns = $urlPatterns
    }
}

function Test-TargetMatchesSelector {
    param(
        [object]$Target,
        [object]$Selector
    )

    foreach ($domain in $Selector.domains) {
        if (Test-DomainPatternMatch -Pattern $domain -HostName $Target.host) {
            return $true
        }
    }

    foreach ($pattern in $Selector.url_patterns) {
        if (Test-UrlPatternMatch -Pattern $pattern -Url $Target.url) {
            return $true
        }
    }

    return $false
}

function Test-PositiveNumber {
    param([object]$Value)

    if ($null -eq $Value -or $Value -is [bool]) {
        return $false
    }

    try {
        $number = [double]$Value
    }
    catch {
        return $false
    }

    return (-not [double]::IsNaN($number)) -and (-not [double]::IsInfinity($number)) -and $number -gt 0
}

function Test-IntegerAtLeast {
    param(
        [object]$Value,
        [int]$Minimum
    )

    if ($null -eq $Value -or $Value -is [bool]) {
        return $false
    }

    try {
        $integer = [int]$Value
    }
    catch {
        return $false
    }

    return "$Value" -match '^\d+$' -and $integer -ge $Minimum
}

function Validate-LimitObject {
    param(
        [object]$Limit,
        [string]$Path,
        [System.Collections.ArrayList]$Violations,
        [System.Collections.ArrayList]$Warnings
    )

    if (-not (Test-ObjectLike -Value $Limit)) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_object_required" -Message "$Path must be an object." -Path $Path
        return
    }

    $allowedProperties = @("requests_per_second", "requests_per_minute", "burst", "concurrent", "cooldown_ms")
    foreach ($propertyName in (Get-PropertyNames -InputObject $Limit)) {
        if ($allowedProperties -notcontains $propertyName) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_unknown_property" -Message "$Path.$propertyName is not supported." -Path "$Path.$propertyName"
        }
    }

    $hasThroughput = $false

    foreach ($name in @("requests_per_second", "requests_per_minute")) {
        if (Test-HasProperty -InputObject $Limit -Name $name) {
            $value = Get-PropertyValue -InputObject $Limit -Name $name
            if (-not (Test-PositiveNumber -Value $value)) {
                Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_positive_number" -Message "$Path.$name must be a positive number." -Path "$Path.$name"
            }
            else {
                $hasThroughput = $true
            }
        }
    }

    foreach ($name in @("burst", "concurrent")) {
        if (Test-HasProperty -InputObject $Limit -Name $name) {
            $value = Get-PropertyValue -InputObject $Limit -Name $name
            if (-not (Test-IntegerAtLeast -Value $value -Minimum 1)) {
                Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_positive_integer" -Message "$Path.$name must be an integer >= 1." -Path "$Path.$name"
            }
        }
    }

    if (Test-HasProperty -InputObject $Limit -Name "cooldown_ms") {
        $value = Get-PropertyValue -InputObject $Limit -Name "cooldown_ms"
        if (-not (Test-IntegerAtLeast -Value $value -Minimum 0)) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_nonnegative_integer" -Message "$Path.cooldown_ms must be an integer >= 0." -Path "$Path.cooldown_ms"
        }
    }

    if (-not $hasThroughput -and -not (Test-HasProperty -InputObject $Limit -Name "concurrent")) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_missing_capacity" -Message "$Path must define requests_per_second, requests_per_minute, or concurrent." -Path $Path
    }

    if ((Test-HasProperty -InputObject $Limit -Name "requests_per_minute") -and (Test-HasProperty -InputObject $Limit -Name "burst")) {
        $rpm = [double](Get-PropertyValue -InputObject $Limit -Name "requests_per_minute")
        $burst = [double](Get-PropertyValue -InputObject $Limit -Name "burst")
        if ($burst -gt $rpm) {
            Add-Issue -Collection $Warnings -Severity "warning" -Code "policy.rate_limit_burst_gt_minute" -Message "$Path.burst is greater than requests_per_minute; confirm this is intentional." -Path "$Path.burst"
        }
    }
}

function Validate-RateLimits {
    param(
        [object]$RateLimits,
        [object[]]$Targets,
        [System.Collections.ArrayList]$Violations,
        [System.Collections.ArrayList]$Warnings
    )

    if (-not (Test-ObjectLike -Value $RateLimits)) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limits_required" -Message "policy.rate_limits must be an object." -Path "policy.rate_limits"
        return [pscustomobject]@{ per_domain = @(); per_ip_pool = @() }
    }

    $allowedProperties = @("per_domain", "per_ip_pool")
    foreach ($propertyName in (Get-PropertyNames -InputObject $RateLimits)) {
        if ($allowedProperties -notcontains $propertyName) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limits_unknown_property" -Message "policy.rate_limits.$propertyName is not supported." -Path "policy.rate_limits.$propertyName"
        }
    }

    $perDomain = Get-PropertyValue -InputObject $RateLimits -Name "per_domain"
    $perIpPool = Get-PropertyValue -InputObject $RateLimits -Name "per_ip_pool"

    if (-not (Test-ObjectLike -Value $perDomain)) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.per_domain_rate_limits_required" -Message "policy.rate_limits.per_domain must be an object." -Path "policy.rate_limits.per_domain"
        $perDomain = [pscustomobject]@{}
    }

    if (-not (Test-ObjectLike -Value $perIpPool)) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.per_ip_pool_rate_limits_required" -Message "policy.rate_limits.per_ip_pool must be an object." -Path "policy.rate_limits.per_ip_pool"
        $perIpPool = [pscustomobject]@{}
    }

    $domainKeys = @(Get-PropertyNames -InputObject $perDomain)
    if ($domainKeys.Count -eq 0) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.per_domain_rate_limits_empty" -Message "policy.rate_limits.per_domain must include at least one domain key or default." -Path "policy.rate_limits.per_domain"
    }

    foreach ($domainKey in $domainKeys) {
        if ($domainKey -ne "default" -and -not (Test-ValidDomainPattern -Value $domainKey)) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_domain_invalid" -Message "policy.rate_limits.per_domain.$domainKey must be default, a hostname, or a wildcard hostname." -Path "policy.rate_limits.per_domain.$domainKey"
        }
        Validate-LimitObject -Limit (Get-PropertyValue -InputObject $perDomain -Name $domainKey) -Path "policy.rate_limits.per_domain.$domainKey" -Violations $Violations -Warnings $Warnings
    }

    foreach ($target in $Targets) {
        $configured = $false
        foreach ($domainKey in $domainKeys) {
            if ($domainKey -eq "default" -or (Test-DomainPatternMatch -Pattern $domainKey -HostName $target.host)) {
                $configured = $true
                break
            }
        }
        if (-not $configured) {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.target_domain_rate_limit_missing" -Message "No per-domain rate limit matches target host '$($target.host)'." -Path "policy.rate_limits.per_domain" -Target $target.url
        }
    }

    $poolKeys = @(Get-PropertyNames -InputObject $perIpPool)
    if ($poolKeys.Count -eq 0) {
        Add-Issue -Collection $Violations -Severity "error" -Code "policy.per_ip_pool_rate_limits_empty" -Message "policy.rate_limits.per_ip_pool must include at least one IP pool key or default." -Path "policy.rate_limits.per_ip_pool"
    }

    foreach ($poolKey in $poolKeys) {
        if ($poolKey -notmatch '^[A-Za-z0-9_.-]+$') {
            Add-Issue -Collection $Violations -Severity "error" -Code "policy.rate_limit_ip_pool_invalid" -Message "IP pool key '$poolKey' must use letters, numbers, underscore, dot, or hyphen only." -Path "policy.rate_limits.per_ip_pool.$poolKey"
        }
        Validate-LimitObject -Limit (Get-PropertyValue -InputObject $perIpPool -Name $poolKey) -Path "policy.rate_limits.per_ip_pool.$poolKey" -Violations $Violations -Warnings $Warnings
    }

    return [pscustomobject]@{
        per_domain = $domainKeys
        per_ip_pool = $poolKeys
    }
}

$violations = New-Object System.Collections.ArrayList
$warnings = New-Object System.Collections.ArrayList
$manifestSource = ""
$manifest = $null

try {
    $loaded = Read-Manifest -Path $ManifestPath -Json $ManifestJson
    $manifestSource = $loaded.source_path
    $manifest = $loaded.manifest
}
catch {
    Add-Issue -Collection $violations -Severity "error" -Code "manifest.read_failed" -Message $_.Exception.Message -Path "manifest"
}

$targets = @()
$robotsMode = $null
$allowlist = [pscustomobject]@{ domains = @(); url_patterns = @() }
$denylist = [pscustomobject]@{ domains = @(); url_patterns = @() }
$rateLimitKeys = [pscustomobject]@{ per_domain = @(); per_ip_pool = @() }

if ($null -ne $manifest) {
    $targets = @(Get-NormalizedTargets -Manifest $manifest -Violations $violations)

    $policy = Get-PropertyValue -InputObject $manifest -Name "policy"
    if (-not (Test-ObjectLike -Value $policy)) {
        Add-Issue -Collection $violations -Severity "error" -Code "policy.required" -Message "Manifest must include a policy object for governed scraper runs." -Path "policy"
    }
    else {
        $allowedPolicyProperties = @("allowlist", "denylist", "robots", "rate_limits")
        foreach ($propertyName in (Get-PropertyNames -InputObject $policy)) {
            if ($allowedPolicyProperties -notcontains $propertyName) {
                Add-Issue -Collection $violations -Severity "error" -Code "policy.unknown_property" -Message "policy.$propertyName is not supported." -Path "policy.$propertyName"
            }
        }

        $allowlist = Validate-SelectorObject -Selector (Get-PropertyValue -InputObject $policy -Name "allowlist") -Path "policy.allowlist" -RequireAnySelector $true -Violations $violations
        $denylist = Validate-SelectorObject -Selector (Get-PropertyValue -InputObject $policy -Name "denylist") -Path "policy.denylist" -RequireAnySelector $false -Violations $violations

        $robots = Get-PropertyValue -InputObject $policy -Name "robots"
        if (-not (Test-ObjectLike -Value $robots)) {
            Add-Issue -Collection $violations -Severity "error" -Code "policy.robots_required" -Message "policy.robots must be an object with mode strict, advisory, or off." -Path "policy.robots"
        }
        else {
            $robotsModeValue = Get-PropertyValue -InputObject $robots -Name "mode"
            if ($null -eq $robotsModeValue) {
                Add-Issue -Collection $violations -Severity "error" -Code "policy.robots_mode_required" -Message "policy.robots.mode is required." -Path "policy.robots.mode"
            }
            else {
                $robotsMode = "$robotsModeValue".Trim().ToLowerInvariant()
                if (@("strict", "advisory", "off") -notcontains $robotsMode) {
                    Add-Issue -Collection $violations -Severity "error" -Code "policy.robots_mode_invalid" -Message "policy.robots.mode must be strict, advisory, or off." -Path "policy.robots.mode"
                }
                elseif ($robotsMode -ne "strict") {
                    Add-Issue -Collection $warnings -Severity "warning" -Code "policy.robots_not_strict" -Message "Robots mode is '$robotsMode'. This does not block targets by itself." -Path "policy.robots.mode"
                }
            }
        }

        $rateLimitKeys = Validate-RateLimits -RateLimits (Get-PropertyValue -InputObject $policy -Name "rate_limits") -Targets $targets -Violations $violations -Warnings $warnings
    }
}

foreach ($target in $targets) {
    if (-not (Test-TargetMatchesSelector -Target $target -Selector $allowlist)) {
        Add-Issue -Collection $violations -Severity "error" -Code "policy.target_not_allowlisted" -Message "Target is not covered by policy.allowlist." -Path "policy.allowlist" -Target $target.url
    }

    if (Test-TargetMatchesSelector -Target $target -Selector $denylist) {
        Add-Issue -Collection $violations -Severity "error" -Code "policy.target_denylisted" -Message "Target is blocked by policy.denylist." -Path "policy.denylist" -Target $target.url
    }
}

$report = [ordered]@{
    schema_version = "tallow.policy.validation.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ss.fffZ")
    manifest_path = $manifestSource
    passed = ($violations.Count -eq 0)
    targets_total = $targets.Count
    domains_total = @($targets | Select-Object -ExpandProperty host -Unique).Count
    effective_policy = [ordered]@{
        robots_mode = $robotsMode
        allowlist = [ordered]@{
            domains = @($allowlist.domains)
            url_patterns = @($allowlist.url_patterns)
        }
        denylist = [ordered]@{
            domains = @($denylist.domains)
            url_patterns = @($denylist.url_patterns)
        }
        rate_limits = [ordered]@{
            per_domain_keys = @($rateLimitKeys.per_domain)
            per_ip_pool_keys = @($rateLimitKeys.per_ip_pool)
        }
    }
    violation_count = $violations.Count
    warning_count = $warnings.Count
    violations = @($violations.ToArray())
    warnings = @($warnings.ToArray())
}

$json = $report | ConvertTo-Json -Depth 20
if (-not [string]::IsNullOrWhiteSpace($ReportPath)) {
    $resolvedReportPath = Resolve-AbsolutePath -PathValue $ReportPath
    $reportDir = Split-Path -Parent $resolvedReportPath
    if (-not [string]::IsNullOrWhiteSpace($reportDir) -and -not (Test-Path -LiteralPath $reportDir)) {
        New-Item -ItemType Directory -Path $reportDir | Out-Null
    }
    Set-Content -LiteralPath $resolvedReportPath -Value $json -Encoding UTF8
}

Write-Output $json

if ($violations.Count -gt 0) {
    exit 1
}

exit 0
