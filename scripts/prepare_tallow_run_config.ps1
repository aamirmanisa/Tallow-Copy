[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ManifestPath,

    [string]$ScriptPath = "scripts\\tallow_max_scraper_graphql_json_parallel_v2.tl",

    [int]$Connections = 500,

    [int]$Workers = 10,

    [Parameter(Mandatory = $true)]
    [string]$OutputConfigPath,

    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    throw "[prepare_tallow_run_config] $Message"
}

function Resolve-AbsolutePath {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        Fail "A required path argument was empty."
    }

    if ([System.IO.Path]::IsPathRooted($PathValue)) {
        return [System.IO.Path]::GetFullPath($PathValue)
    }

    return [System.IO.Path]::GetFullPath((Join-Path (Get-Location).Path $PathValue))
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

function Get-Manifest {
    param([string]$ManifestAbsolutePath)

    if (-not (Test-Path -LiteralPath $ManifestAbsolutePath)) {
        Fail "ManifestPath does not exist: $ManifestAbsolutePath"
    }

    $raw = Get-Content -LiteralPath $ManifestAbsolutePath -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        Fail "Manifest file is empty: $ManifestAbsolutePath"
    }

    try {
        return ($raw | ConvertFrom-Json)
    }
    catch {
        Fail "Manifest is not valid JSON: $ManifestAbsolutePath. $($_.Exception.Message)"
    }
}

function Normalize-Targets {
    param([System.Array]$Targets)

    $normalized = @()
    foreach ($target in $Targets) {
        if ($target -is [string]) {
            $url = $target.Trim()
            if ([string]::IsNullOrWhiteSpace($url)) {
                Fail "Manifest targets contains an empty string entry."
            }

            $normalized += [ordered]@{
                url    = $url
                method = "GET"
            }
            continue
        }

        if (-not (Test-IsObjectLike -Value $target)) {
            Fail "Each targets entry must be a string URL or an object with at least a url field."
        }

        $urlValue = $null
        if (-not (Try-GetObjectProperty -InputObject $target -Name "url" -Value ([ref]$urlValue))) {
            Fail "Object target entry is missing required field: url"
        }

        $url = "$urlValue".Trim()
        if ([string]::IsNullOrWhiteSpace($url)) {
            Fail "Object target entry has an empty url value."
        }

        $methodValue = $null
        $method = "GET"
        if (Try-GetObjectProperty -InputObject $target -Name "method" -Value ([ref]$methodValue)) {
            $method = "$methodValue".Trim().ToUpperInvariant()
            if ([string]::IsNullOrWhiteSpace($method)) {
                $method = "GET"
            }
        }

        $entry = [ordered]@{
            url    = $url
            method = $method
        }

        $payloadValue = $null
        if (Try-GetObjectProperty -InputObject $target -Name "payload" -Value ([ref]$payloadValue)) {
            $entry.payload = $payloadValue
        }

        $normalized += $entry
    }

    return $normalized
}

if ($Connections -lt 1) {
    Fail "Connections must be >= 1."
}
if ($Workers -lt 1) {
    Fail "Workers must be >= 1."
}

$connectionsPerWorker = [math]::Ceiling($Connections / $Workers)
$maxSafeConnectionsPerWorker = 100
if ($connectionsPerWorker -gt $maxSafeConnectionsPerWorker) {
    $recommendedWorkers = [math]::Ceiling($Connections / $maxSafeConnectionsPerWorker)
    Fail "Unsafe fanout: $Connections connections across $Workers workers is $connectionsPerWorker per worker. Use at least $recommendedWorkers workers."
}

$manifestAbsolutePath = Resolve-AbsolutePath -PathValue $ManifestPath
$outputAbsolutePath = Resolve-AbsolutePath -PathValue $OutputConfigPath
$scriptAbsolutePath = Resolve-AbsolutePath -PathValue $ScriptPath
$manifest = Get-Manifest -ManifestAbsolutePath $manifestAbsolutePath

$targetsValue = $null
if (-not (Try-GetObjectProperty -InputObject $manifest -Name "targets" -Value ([ref]$targetsValue))) {
    Fail "Manifest must include a 'targets' array."
}
if ($targetsValue -isnot [System.Array]) {
    Fail "Manifest field 'targets' must be an array."
}
if ($targetsValue.Count -lt 1) {
    Fail "Manifest field 'targets' must contain at least one entry."
}

$headersValue = $null
$hasHeaders = Try-GetObjectProperty -InputObject $manifest -Name "headers" -Value ([ref]$headersValue)
if ($hasHeaders -and $null -ne $headersValue -and -not (Test-IsObjectLike -Value $headersValue)) {
    Fail "Manifest field 'headers' is optional but must be an object when present."
}

$normalizedTargets = Normalize-Targets -Targets $targetsValue
$normalizedHeaders = Convert-ToStringMap -InputObject $headersValue

$timestampUtc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ss.fffZ")
$manifestHash = (Get-FileHash -LiteralPath $manifestAbsolutePath -Algorithm SHA256).Hash

$config = [ordered]@{
    schema_version = "tallow.launch.config.v1"
    generated_at_utc = $timestampUtc
    mode = [ordered]@{
        profile = if ($Connections -ge 500) { "high-throughput-safe" } else { "standard" }
    }
    limits = [ordered]@{
        connections = $Connections
        workers = $Workers
        connections_per_worker = $connectionsPerWorker
        max_safe_connections_per_worker = $maxSafeConnectionsPerWorker
    }
    manifest = [ordered]@{
        source_path = $manifestAbsolutePath
        source_sha256 = $manifestHash
        target_count = $normalizedTargets.Count
        header_count = $normalizedHeaders.Count
    }
    defaults = [ordered]@{
        method = "GET"
        request_timeout_ms = 30000
        connect_timeout_ms = 10000
        max_retries = 2
        follow_redirects = $true
    }
    run = [ordered]@{
        script_path = $scriptAbsolutePath
        dry_run = [bool]$DryRun
    }
    input = [ordered]@{
        headers = $normalizedHeaders
        targets = $normalizedTargets
    }
    metadata = [ordered]@{
        generator = "scripts/prepare_tallow_run_config.ps1"
        prepared_at_utc = $timestampUtc
    }
}

$configJson = $config | ConvertTo-Json -Depth 100

if ($DryRun) {
    Write-Host "[prepare_tallow_run_config] Dry run enabled; config file was not written."
}
else {
    $outputDir = Split-Path -Path $outputAbsolutePath -Parent
    if (-not [string]::IsNullOrWhiteSpace($outputDir) -and -not (Test-Path -LiteralPath $outputDir)) {
        New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    }

    Set-Content -LiteralPath $outputAbsolutePath -Value $configJson -Encoding UTF8
    Write-Host "[prepare_tallow_run_config] Wrote config: $outputAbsolutePath"
}

Write-Host "[prepare_tallow_run_config] Targets: $($normalizedTargets.Count) | Connections: $Connections | Workers: $Workers | PerWorker: $connectionsPerWorker"
Write-Host ""
Write-Host "Launch command example:"
Write-Host ".\scripts\launch_tallow_parallel.ps1 -ConfigPath `"$outputAbsolutePath`""
