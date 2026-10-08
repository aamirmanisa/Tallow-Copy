[CmdletBinding()]
param(
    [string]$TemplatePath = "scripts\\tallow_max_scraper_graphql_json_parallel_v2.tl",
    [string]$ManifestPath,
    [string]$ConfigPath,
    [string]$OutputPath,
    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    throw "[inject_manifest_into_tl] $Message"
}

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PathValue,

        [Parameter(Mandatory = $true)]
        [string]$BaseDir,

        [switch]$MustExist
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        Fail "Path argument was empty."
    }

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        $PathValue
    }
    else {
        Join-Path -Path $BaseDir -ChildPath $PathValue
    }

    if ($MustExist) {
        if (-not (Test-Path -LiteralPath $candidate)) {
            Fail "Path does not exist: $candidate"
        }
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    return [System.IO.Path]::GetFullPath($candidate)
}

function Read-JsonFile {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path,

        [Parameter(Mandatory = $true)]
        [string]$Label
    )

    if (-not (Test-Path -LiteralPath $Path)) {
        Fail "$Label file not found: $Path"
    }

    $raw = Get-Content -LiteralPath $Path -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        Fail "$Label file is empty: $Path"
    }

    try {
        return ($raw | ConvertFrom-Json)
    }
    catch {
        Fail "$Label is not valid JSON: $Path. $($_.Exception.Message)"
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

function Convert-ToStringMap {
    param([object]$InputObject)

    $map = [ordered]@{}
    if ($null -eq $InputObject) {
        return $map
    }

    if ($InputObject -is [System.Collections.IDictionary]) {
        foreach ($key in $InputObject.Keys) {
            $map["$key"] = "$($InputObject[$key])"
        }
        return $map
    }

    foreach ($prop in $InputObject.PSObject.Properties) {
        $map[$prop.Name] = "$($prop.Value)"
    }
    return $map
}

function Convert-ToLiteralString {
    param([string]$Value)
    return (ConvertTo-Json -InputObject $Value -Compress)
}

function Add-UniqueUrl {
    param(
        [System.Collections.Generic.List[string]]$List,

        [hashtable]$Seen,

        [Parameter(Mandatory = $true)]
        [string]$Url,

        [Parameter(Mandatory = $true)]
        [string]$Context
    )

    if ($null -eq $List) {
        Fail "Internal error: URL list was null."
    }
    if ($null -eq $Seen) {
        Fail "Internal error: URL seen set was null."
    }

    $trimmed = $Url.Trim()
    if ([string]::IsNullOrWhiteSpace($trimmed)) {
        Fail "Encountered empty URL in $Context."
    }

    if ($trimmed -notmatch '^https?://') {
        Fail "URL must start with http:// or https:// in ${Context}: $trimmed"
    }

    if (-not $Seen.ContainsKey($trimmed)) {
        $Seen[$trimmed] = $true
        [void]$List.Add($trimmed)
    }
}

function Add-TargetsFromArray {
    param(
        [Parameter(Mandatory = $true)]
        [object]$TargetsValue,

        [System.Collections.Generic.List[string]]$Targets,

        [Parameter(Mandatory = $true)]
        [hashtable]$Seen,

        [Parameter(Mandatory = $true)]
        [string]$Context,

        [Parameter(Mandatory = $true)]
        [ref]$NonGetCount,

        [Parameter(Mandatory = $true)]
        [ref]$PayloadCount
    )

    if ($null -eq $Targets) {
        Fail "Internal error: Targets list was null."
    }

    if ($TargetsValue -isnot [System.Array]) {
        Fail "$Context must be an array."
    }

    foreach ($target in $TargetsValue) {
        if ($target -is [string]) {
            Add-UniqueUrl -List $Targets -Seen $Seen -Url $target -Context $Context
            continue
        }

        if (-not (Test-IsObjectLike -Value $target)) {
            Fail "$Context entries must be URL strings or objects with at least a url field."
        }

        $urlValue = $null
        if (-not (Try-GetObjectProperty -InputObject $target -Name "url" -Value ([ref]$urlValue))) {
            Fail "$Context object entry is missing required field: url"
        }
        Add-UniqueUrl -List $Targets -Seen $Seen -Url "$urlValue" -Context $Context

        $methodValue = $null
        if (Try-GetObjectProperty -InputObject $target -Name "method" -Value ([ref]$methodValue)) {
            $method = "$methodValue".Trim().ToUpperInvariant()
            if (-not [string]::IsNullOrWhiteSpace($method) -and $method -ne "GET") {
                $NonGetCount.Value = [int]$NonGetCount.Value + 1
            }
        }

        $payloadValue = $null
        if (Try-GetObjectProperty -InputObject $target -Name "payload" -Value ([ref]$payloadValue)) {
            $PayloadCount.Value = [int]$PayloadCount.Value + 1
        }
    }
}

function Merge-AuthHeaders {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Manifest,

        [Parameter(Mandatory = $true)]
        [System.Collections.IDictionary]$Headers
    )

    $authValue = $null
    if (-not (Try-GetObjectProperty -InputObject $Manifest -Name "auth" -Value ([ref]$authValue))) {
        return
    }
    if ($null -eq $authValue) {
        return
    }
    if (-not (Test-IsObjectLike -Value $authValue)) {
        Fail "manifest.auth must be an object when provided."
    }

    $modeValue = $null
    if (-not (Try-GetObjectProperty -InputObject $authValue -Name "mode" -Value ([ref]$modeValue))) {
        Fail "manifest.auth.mode is required when auth is provided."
    }
    $mode = "$modeValue".Trim().ToLowerInvariant()

    switch ($mode) {
        "none" {
            return
        }
        "bearer" {
            $tokenValue = $null
            if (-not (Try-GetObjectProperty -InputObject $authValue -Name "bearer_token" -Value ([ref]$tokenValue))) {
                Fail "manifest.auth.mode=bearer requires auth.bearer_token."
            }
            $token = "$tokenValue".Trim()
            if ([string]::IsNullOrWhiteSpace($token)) {
                Fail "manifest.auth.bearer_token cannot be empty."
            }
            $Headers["Authorization"] = "Bearer $token"
        }
        "basic" {
            $usernameValue = $null
            $passwordValue = $null
            if (-not (Try-GetObjectProperty -InputObject $authValue -Name "username" -Value ([ref]$usernameValue))) {
                Fail "manifest.auth.mode=basic requires auth.username."
            }
            if (-not (Try-GetObjectProperty -InputObject $authValue -Name "password" -Value ([ref]$passwordValue))) {
                Fail "manifest.auth.mode=basic requires auth.password."
            }
            $pair = "$usernameValue`:$passwordValue"
            $encoded = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($pair))
            $Headers["Authorization"] = "Basic $encoded"
        }
        "api_key" {
            $nameValue = $null
            $keyValue = $null
            if (-not (Try-GetObjectProperty -InputObject $authValue -Name "api_key_name" -Value ([ref]$nameValue))) {
                Fail "manifest.auth.mode=api_key requires auth.api_key_name."
            }
            if (-not (Try-GetObjectProperty -InputObject $authValue -Name "api_key_value" -Value ([ref]$keyValue))) {
                Fail "manifest.auth.mode=api_key requires auth.api_key_value."
            }
            $name = "$nameValue".Trim()
            if ([string]::IsNullOrWhiteSpace($name)) {
                Fail "manifest.auth.api_key_name cannot be empty."
            }
            $Headers[$name] = "$keyValue"
        }
        "custom_headers" {
            $customHeadersValue = $null
            if (-not (Try-GetObjectProperty -InputObject $authValue -Name "headers" -Value ([ref]$customHeadersValue))) {
                Fail "manifest.auth.mode=custom_headers requires auth.headers."
            }
            if (-not (Test-IsObjectLike -Value $customHeadersValue)) {
                Fail "manifest.auth.headers must be an object."
            }
            $custom = Convert-ToStringMap -InputObject $customHeadersValue
            foreach ($key in $custom.Keys) {
                $Headers[$key] = $custom[$key]
            }
        }
        default {
            Fail "Unsupported manifest.auth.mode: $mode"
        }
    }
}

function Build-TargetUrlsBlock {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$TargetUrls,

        [Parameter(Mandatory = $true)]
        [string]$NewLine
    )

    $lines = [System.Collections.Generic.List[string]]::new()
    [void]$lines.Add("    let target_urls = [")
    for ($i = 0; $i -lt $TargetUrls.Count; $i++) {
        $literal = Convert-ToLiteralString -Value $TargetUrls[$i]
        $suffix = if ($i -lt ($TargetUrls.Count - 1)) { "," } else { "" }
        [void]$lines.Add("        $literal$suffix")
    }
    [void]$lines.Add("    ]")
    return ($lines -join $NewLine)
}

function Build-HeadersBlock {
    param(
        [Parameter(Mandatory = $true)]
        [System.Collections.IDictionary]$Headers,

        [Parameter(Mandatory = $true)]
        [string]$NewLine
    )

    $lines = [System.Collections.Generic.List[string]]::new()
    [void]$lines.Add("    let headers = {")

    $keys = @($Headers.Keys)
    for ($i = 0; $i -lt $keys.Count; $i++) {
        $key = "$($keys[$i])"
        $value = "$($Headers[$key])"
        $keyLiteral = Convert-ToLiteralString -Value $key
        $valueLiteral = Convert-ToLiteralString -Value $value
        $suffix = if ($i -lt ($keys.Count - 1)) { "," } else { "" }
        [void]$lines.Add("        ${keyLiteral}: $valueLiteral$suffix")
    }

    [void]$lines.Add("    }")
    return ($lines -join $NewLine)
}

function Replace-SinglePattern {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Content,

        [Parameter(Mandatory = $true)]
        [string]$Pattern,

        [Parameter(Mandatory = $true)]
        [string]$Replacement,

        [Parameter(Mandatory = $true)]
        [string]$Label,

        [Parameter(Mandatory = $true)]
        [System.Text.RegularExpressions.RegexOptions]$Options
    )

    $regex = [regex]::new($Pattern, $Options)
    $matches = $regex.Matches($Content)
    if ($matches.Count -ne 1) {
        Fail "Template match for $Label must be exactly 1; found $($matches.Count)."
    }

    $m = $matches[0]
    $prefix = $Content.Substring(0, $m.Index)
    $suffix = $Content.Substring($m.Index + $m.Length)
    return $prefix + $Replacement + $suffix
}

function Get-TemplateConcurrency {
    param([string]$TemplateContent)

    $regexOptions = [System.Text.RegularExpressions.RegexOptions]::Multiline

    $l1Match = [regex]::Match($TemplateContent, '^\s*let\s+l1_concurrency\s*=\s*(\d+)\s*$', $regexOptions)
    $l2Match = [regex]::Match($TemplateContent, '^\s*let\s+l2_concurrency\s*=\s*(\d+)\s*$', $regexOptions)
    $l3Match = [regex]::Match($TemplateContent, '^\s*let\s+l3_concurrency\s*=\s*(\d+)\s*$', $regexOptions)

    if (-not $l1Match.Success -or -not $l2Match.Success -or -not $l3Match.Success) {
        Fail "Template does not contain expected l1/l2/l3 concurrency declarations."
    }

    return [ordered]@{
        l1 = [int]$l1Match.Groups[1].Value
        l2 = [int]$l2Match.Groups[1].Value
        l3 = [int]$l3Match.Groups[1].Value
    }
}

$repoRoot = Resolve-AbsolutePath -PathValue ".." -BaseDir $PSScriptRoot -MustExist

if ([string]::IsNullOrWhiteSpace($ManifestPath) -and [string]::IsNullOrWhiteSpace($ConfigPath)) {
    Fail "Provide at least one input: -ManifestPath or -ConfigPath."
}

$resolvedConfigPath = $null
$config = $null
if (-not [string]::IsNullOrWhiteSpace($ConfigPath)) {
    $resolvedConfigPath = Resolve-AbsolutePath -PathValue $ConfigPath -BaseDir $repoRoot -MustExist
    $config = Read-JsonFile -Path $resolvedConfigPath -Label "Config"
}

$resolvedManifestPath = $null
$manifest = $null
if (-not [string]::IsNullOrWhiteSpace($ManifestPath)) {
    $resolvedManifestPath = Resolve-AbsolutePath -PathValue $ManifestPath -BaseDir $repoRoot -MustExist
    $manifest = Read-JsonFile -Path $resolvedManifestPath -Label "Manifest"
}
elseif ($null -ne $config) {
    $manifestNode = $null
    if ((Try-GetObjectProperty -InputObject $config -Name "manifest" -Value ([ref]$manifestNode)) -and (Test-IsObjectLike -Value $manifestNode)) {
        $manifestSource = $null
        if (Try-GetObjectProperty -InputObject $manifestNode -Name "source_path" -Value ([ref]$manifestSource)) {
            $candidateManifest = "$manifestSource".Trim()
            if (-not [string]::IsNullOrWhiteSpace($candidateManifest)) {
                try {
                    $resolvedManifestPath = Resolve-AbsolutePath -PathValue $candidateManifest -BaseDir $repoRoot -MustExist
                    $manifest = Read-JsonFile -Path $resolvedManifestPath -Label "Manifest (from config.manifest.source_path)"
                }
                catch {
                    Write-Warning "[inject_manifest_into_tl] Config references manifest.source_path but it could not be loaded: $candidateManifest"
                }
            }
        }
    }
}

$effectiveTemplatePath = $TemplatePath
if (-not $PSBoundParameters.ContainsKey("TemplatePath") -and $null -ne $config) {
    $runNode = $null
    if ((Try-GetObjectProperty -InputObject $config -Name "run" -Value ([ref]$runNode)) -and (Test-IsObjectLike -Value $runNode)) {
        $scriptNode = $null
        if (Try-GetObjectProperty -InputObject $runNode -Name "script_path" -Value ([ref]$scriptNode)) {
            $candidateTemplate = "$scriptNode".Trim()
            if (-not [string]::IsNullOrWhiteSpace($candidateTemplate)) {
                $effectiveTemplatePath = $candidateTemplate
            }
        }
    }
}

$resolvedTemplatePath = Resolve-AbsolutePath -PathValue $effectiveTemplatePath -BaseDir $repoRoot -MustExist
$templateContent = Get-Content -LiteralPath $resolvedTemplatePath -Raw
if ([string]::IsNullOrWhiteSpace($templateContent)) {
    Fail "Template file is empty: $resolvedTemplatePath"
}

$newLine = if ($templateContent.Contains("`r`n")) { "`r`n" } else { "`n" }

$targetUrls = [System.Collections.Generic.List[string]]::new()
$seenUrls = @{}
$nonGetTargets = 0
$payloadTargets = 0
$perDomainExtraTargets = 0
$perDomainHeaderOverrides = 0

$configInput = $null
if ($null -ne $config) {
    $inputNode = $null
    if (Try-GetObjectProperty -InputObject $config -Name "input" -Value ([ref]$inputNode)) {
        $configInput = $inputNode
    }
}

$configTargets = $null
if ($null -ne $configInput) {
    $tmpTargets = $null
    if (Try-GetObjectProperty -InputObject $configInput -Name "targets" -Value ([ref]$tmpTargets)) {
        $configTargets = $tmpTargets
    }
}

if ($null -ne $configTargets) {
    Add-TargetsFromArray -TargetsValue $configTargets -Targets $targetUrls -Seen $seenUrls -Context "config.input.targets" -NonGetCount ([ref]$nonGetTargets) -PayloadCount ([ref]$payloadTargets)
}
elseif ($null -ne $manifest) {
    $manifestTargets = $null
    if (-not (Try-GetObjectProperty -InputObject $manifest -Name "targets" -Value ([ref]$manifestTargets))) {
        Fail "Manifest must include targets when config.input.targets is absent."
    }
    Add-TargetsFromArray -TargetsValue $manifestTargets -Targets $targetUrls -Seen $seenUrls -Context "manifest.targets" -NonGetCount ([ref]$nonGetTargets) -PayloadCount ([ref]$payloadTargets)
}

if ($null -ne $manifest) {
    $perDomainValue = $null
    if ((Try-GetObjectProperty -InputObject $manifest -Name "per_domain" -Value ([ref]$perDomainValue)) -and (Test-IsObjectLike -Value $perDomainValue)) {
        foreach ($domainProp in $perDomainValue.PSObject.Properties) {
            $domainOverride = $domainProp.Value
            if (-not (Test-IsObjectLike -Value $domainOverride)) {
                continue
            }

            $extraTargetsValue = $null
            if (Try-GetObjectProperty -InputObject $domainOverride -Name "extra_targets" -Value ([ref]$extraTargetsValue)) {
                if ($extraTargetsValue -isnot [System.Array]) {
                    Fail "manifest.per_domain.$($domainProp.Name).extra_targets must be an array when present."
                }
                $before = $targetUrls.Count
                Add-TargetsFromArray -TargetsValue $extraTargetsValue -Targets $targetUrls -Seen $seenUrls -Context "manifest.per_domain.$($domainProp.Name).extra_targets" -NonGetCount ([ref]$nonGetTargets) -PayloadCount ([ref]$payloadTargets)
                $after = $targetUrls.Count
                $perDomainExtraTargets = $perDomainExtraTargets + ($after - $before)
            }

            $domainHeadersValue = $null
            if ((Try-GetObjectProperty -InputObject $domainOverride -Name "headers" -Value ([ref]$domainHeadersValue)) -and $null -ne $domainHeadersValue) {
                $perDomainHeaderOverrides = $perDomainHeaderOverrides + 1
            }
        }
    }
}

if ($targetUrls.Count -lt 1) {
    Fail "No target URLs were resolved from config/manifest."
}

$headers = [ordered]@{}

if ($null -ne $manifest) {
    $manifestHeadersValue = $null
    if ((Try-GetObjectProperty -InputObject $manifest -Name "headers" -Value ([ref]$manifestHeadersValue)) -and $null -ne $manifestHeadersValue) {
        if (-not (Test-IsObjectLike -Value $manifestHeadersValue)) {
            Fail "manifest.headers must be an object when present."
        }
        $manifestHeaders = Convert-ToStringMap -InputObject $manifestHeadersValue
        foreach ($key in $manifestHeaders.Keys) {
            $headers[$key] = $manifestHeaders[$key]
        }
    }
}

if ($null -ne $configInput) {
    $configHeadersValue = $null
    if ((Try-GetObjectProperty -InputObject $configInput -Name "headers" -Value ([ref]$configHeadersValue)) -and $null -ne $configHeadersValue) {
        if (-not (Test-IsObjectLike -Value $configHeadersValue)) {
            Fail "config.input.headers must be an object when present."
        }
        $configHeaders = Convert-ToStringMap -InputObject $configHeadersValue
        foreach ($key in $configHeaders.Keys) {
            $headers[$key] = $configHeaders[$key]
        }
    }
}

if ($null -ne $manifest) {
    Merge-AuthHeaders -Manifest $manifest -Headers $headers
}

$templateConcurrency = Get-TemplateConcurrency -TemplateContent $templateContent
$l1 = [int]$templateConcurrency.l1
$l2 = [int]$templateConcurrency.l2
$l3 = [int]$templateConcurrency.l3
$concurrencySource = "template_defaults"

$retryNode = $null
$waveConcurrency = $null

if ($null -ne $config) {
    if ((Try-GetObjectProperty -InputObject $config -Name "retry" -Value ([ref]$retryNode)) -and (Test-IsObjectLike -Value $retryNode)) {
        $tmpWave = $null
        if (Try-GetObjectProperty -InputObject $retryNode -Name "wave_concurrency" -Value ([ref]$tmpWave)) {
            $waveConcurrency = $tmpWave
            $concurrencySource = "config.retry.wave_concurrency"
        }
    }
}

if ($null -eq $waveConcurrency -and $null -ne $manifest) {
    $manifestRetry = $null
    if ((Try-GetObjectProperty -InputObject $manifest -Name "retry" -Value ([ref]$manifestRetry)) -and (Test-IsObjectLike -Value $manifestRetry)) {
        $tmpWave = $null
        if (Try-GetObjectProperty -InputObject $manifestRetry -Name "wave_concurrency" -Value ([ref]$tmpWave)) {
            $waveConcurrency = $tmpWave
            $concurrencySource = "manifest.retry.wave_concurrency"
        }
    }
}

if ($null -ne $waveConcurrency) {
    if ($waveConcurrency -isnot [System.Array]) {
        Fail "wave_concurrency must be an array when provided."
    }
    if ($waveConcurrency.Count -lt 1) {
        Fail "wave_concurrency must contain at least one integer."
    }

    $l1 = [int]$waveConcurrency[0]
    if ($waveConcurrency.Count -ge 2) {
        $l2 = [int]$waveConcurrency[1]
    }
    if ($waveConcurrency.Count -ge 3) {
        $l3 = [int]$waveConcurrency[2]
    }

    if ($l1 -lt 1 -or $l2 -lt 1 -or $l3 -lt 1) {
        Fail "Resolved l1/l2/l3 concurrency values must be >= 1."
    }
}

$targetUrlsBlock = Build-TargetUrlsBlock -TargetUrls $targetUrls.ToArray() -NewLine $newLine
$headersBlock = Build-HeadersBlock -Headers $headers -NewLine $newLine

$regexOptionsMulti = [System.Text.RegularExpressions.RegexOptions]::Multiline -bor [System.Text.RegularExpressions.RegexOptions]::Singleline
$regexOptionsLine = [System.Text.RegularExpressions.RegexOptions]::Multiline

$generated = $templateContent
$generated = Replace-SinglePattern -Content $generated -Pattern '^\s*let\s+target_urls\s*=\s*\[.*?^\s*\]\s*' -Replacement ($targetUrlsBlock + $newLine + $newLine) -Label "target_urls block" -Options $regexOptionsMulti
$generated = Replace-SinglePattern -Content $generated -Pattern '^\s*let\s+headers\s*=\s*\{.*?^\s*\}\s*' -Replacement ($headersBlock + $newLine + $newLine) -Label "headers block" -Options $regexOptionsMulti
$generated = Replace-SinglePattern -Content $generated -Pattern '^\s*let\s+l1_concurrency\s*=\s*\d+\s*$' -Replacement ("    let l1_concurrency = $l1") -Label "l1_concurrency line" -Options $regexOptionsLine
$generated = Replace-SinglePattern -Content $generated -Pattern '^\s*let\s+l2_concurrency\s*=\s*\d+\s*$' -Replacement ("    let l2_concurrency = $l2") -Label "l2_concurrency line" -Options $regexOptionsLine
$generated = Replace-SinglePattern -Content $generated -Pattern '^\s*let\s+l3_concurrency\s*=\s*\d+\s*$' -Replacement ("    let l3_concurrency = $l3") -Label "l3_concurrency line" -Options $regexOptionsLine

if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $stamp = (Get-Date).ToString("yyyyMMdd-HHmmss")
    $templateBase = [System.IO.Path]::GetFileNameWithoutExtension($resolvedTemplatePath)
    $OutputPath = "artifacts\\generated_tl\\${templateBase}_manifest_${stamp}.tl"
}

$resolvedOutputPath = Resolve-AbsolutePath -PathValue $OutputPath -BaseDir $repoRoot
$resolvedOutputDir = Split-Path -Path $resolvedOutputPath -Parent
if (-not [string]::IsNullOrWhiteSpace($resolvedOutputDir) -and -not (Test-Path -LiteralPath $resolvedOutputDir)) {
    New-Item -ItemType Directory -Path $resolvedOutputDir -Force | Out-Null
}

if (-not $DryRun) {
    Set-Content -LiteralPath $resolvedOutputPath -Value $generated -Encoding UTF8
}

$summary = [ordered]@{
    dry_run = [bool]$DryRun
    template_path = $resolvedTemplatePath
    manifest_path = $resolvedManifestPath
    config_path = $resolvedConfigPath
    output_path = $resolvedOutputPath
    target_count = $targetUrls.Count
    header_count = $headers.Count
    l1_concurrency = $l1
    l2_concurrency = $l2
    l3_concurrency = $l3
    concurrency_source = $concurrencySource
    non_get_targets_detected = $nonGetTargets
    payload_targets_detected = $payloadTargets
    per_domain_extra_targets_included = $perDomainExtraTargets
    per_domain_header_overrides_detected = $perDomainHeaderOverrides
    template_modified_in_place = $false
}

if ($perDomainHeaderOverrides -gt 0) {
    Write-Warning "[inject_manifest_into_tl] Per-domain header overrides were detected but cannot be represented in a single global headers map; global headers were injected."
}
if ($nonGetTargets -gt 0 -or $payloadTargets -gt 0) {
    Write-Warning "[inject_manifest_into_tl] Non-GET/payload targets were detected. Current template uses http.batch(urls, concurrency, headers) and does not execute per-target method/payload."
}

if ($DryRun) {
    Write-Host "[inject_manifest_into_tl] Dry run enabled; no TL file was written."
}
else {
    Write-Host "[inject_manifest_into_tl] Generated TL script: $resolvedOutputPath"
}

$summary | ConvertTo-Json -Depth 8
