[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$ApiBaseUrl = "",
    [string]$Username = "codex_remote_runner",
    [string]$Password = "",
    [string]$PasswordEnvName = "HETZNER_AUTH_PASSWORD",
    [ValidateSet("auto", "login", "register")]
    [string]$Mode = "auto",
    [ValidateRange(1, 120)]
    [int]$TimeoutSeconds = 20,
    [string]$OutputJsonPath = "",
    [string]$OutputEnvPath = "",
    [switch]$PersistResolvedEnvToUserScope,
    [switch]$Strict
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false

function Resolve-FullPathSafe {
    param([Parameter(Mandatory = $true)][string]$PathValue)
    try {
        return [System.IO.Path]::GetFullPath($PathValue)
    }
    catch {
        return $PathValue
    }
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$PathValue)
    if (-not (Test-Path -LiteralPath $PathValue -PathType Container)) {
        New-Item -ItemType Directory -Path $PathValue -Force | Out-Null
    }
}

function Ensure-ParentDirectory {
    param([Parameter(Mandatory = $true)][string]$PathValue)
    $parent = Split-Path -Parent $PathValue
    if (-not [string]::IsNullOrWhiteSpace($parent)) {
        Ensure-Directory -PathValue $parent
    }
}

function Resolve-ApiBaseUrl {
    param([string]$ApiBaseUrlParam)

    if (-not [string]::IsNullOrWhiteSpace($ApiBaseUrlParam)) {
        return $ApiBaseUrlParam.Trim().TrimEnd("/")
    }

    if (-not [string]::IsNullOrWhiteSpace($env:SNAPSHOT_API_BASE_URL)) {
        return $env:SNAPSHOT_API_BASE_URL.Trim().TrimEnd("/")
    }

    return "http://127.0.0.1:3001"
}

function Resolve-Password {
    param(
        [string]$PasswordValue,
        [string]$PasswordEnvNameValue
    )

    if (-not [string]::IsNullOrWhiteSpace($PasswordValue)) {
        return $PasswordValue
    }

    if (-not [string]::IsNullOrWhiteSpace($PasswordEnvNameValue)) {
        $fromEnv = [Environment]::GetEnvironmentVariable($PasswordEnvNameValue, "Process")
        if ([string]::IsNullOrWhiteSpace($fromEnv)) {
            $fromEnv = [Environment]::GetEnvironmentVariable($PasswordEnvNameValue, "User")
        }
        if ([string]::IsNullOrWhiteSpace($fromEnv)) {
            $fromEnv = [Environment]::GetEnvironmentVariable($PasswordEnvNameValue, "Machine")
        }
        if (-not [string]::IsNullOrWhiteSpace($fromEnv)) {
            return $fromEnv
        }
    }

    throw "Password is required. Pass -Password or set env var '$PasswordEnvNameValue'."
}

function Validate-Credentials {
    param(
        [string]$UsernameValue,
        [string]$PasswordValue
    )

    if ($UsernameValue -notmatch "^[A-Za-z0-9._-]{3,32}$") {
        throw "Username must match ^[A-Za-z0-9._-]{3,32}$."
    }

    if ($PasswordValue.Length -lt 12 -or $PasswordValue.Length -gt 128) {
        throw "Password must be between 12 and 128 characters."
    }

    if ($PasswordValue -match "[\x00-\x1F\x7F]") {
        throw "Password must not contain control characters."
    }
}

function Read-ExceptionResponseBody {
    param([object]$Response)

    if ($null -eq $Response) {
        return ""
    }

    try {
        $stream = $Response.GetResponseStream()
        if ($null -eq $stream) {
            return ""
        }
        $reader = New-Object System.IO.StreamReader($stream)
        $text = $reader.ReadToEnd()
        $reader.Dispose()
        $stream.Dispose()
        return $text
    }
    catch {
        return ""
    }
}

function Invoke-AuthRequest {
    param(
        [Parameter(Mandatory = $true)][string]$ApiBase,
        [Parameter(Mandatory = $true)][string]$Endpoint,
        [Parameter(Mandatory = $true)][string]$UsernameValue,
        [Parameter(Mandatory = $true)][string]$PasswordValue,
        [Parameter(Mandatory = $true)][int]$TimeoutSec
    )

    $uri = "{0}{1}" -f $ApiBase, $Endpoint
    $body = @{
        username = $UsernameValue
        password = $PasswordValue
    } | ConvertTo-Json -Depth 4

    try {
        $resp = Invoke-WebRequest `
            -Method Post `
            -Uri $uri `
            -ContentType "application/json" `
            -Body $body `
            -UseBasicParsing `
            -TimeoutSec $TimeoutSec

        $payload = $null
        if (-not [string]::IsNullOrWhiteSpace($resp.Content)) {
            try {
                $payload = $resp.Content | ConvertFrom-Json
            }
            catch {
                $payload = $null
            }
        }

        return [PSCustomObject]@{
            endpoint = $Endpoint
            uri = $uri
            pass = $true
            status_code = [int]$resp.StatusCode
            error = ""
            payload = $payload
        }
    }
    catch {
        $statusCode = $null
        $bodyText = ""
        if ($_.Exception.Response) {
            try {
                $statusCode = [int]$_.Exception.Response.StatusCode
            }
            catch {
                $statusCode = $null
            }
            $bodyText = Read-ExceptionResponseBody -Response $_.Exception.Response
        }

        $payload = $null
        if (-not [string]::IsNullOrWhiteSpace($bodyText)) {
            try {
                $payload = $bodyText | ConvertFrom-Json
            }
            catch {
                $payload = $null
            }
        }

        return [PSCustomObject]@{
            endpoint = $Endpoint
            uri = $uri
            pass = $false
            status_code = $statusCode
            error = $_.Exception.Message
            payload = $payload
        }
    }
}

function Get-ModeSequence {
    param([string]$ModeValue)

    switch ($ModeValue) {
        "login" { return @("/api/v1/auth/login") }
        "register" { return @("/api/v1/auth/register") }
        default { return @("/api/v1/auth/login", "/api/v1/auth/register", "/api/v1/auth/login") }
    }
}

$RepoRoot = Resolve-FullPathSafe -PathValue $RepoRoot
if (-not (Test-Path -LiteralPath $RepoRoot -PathType Container)) {
    throw "RepoRoot not found: $RepoRoot"
}

$runStamp = Get-Date -Format "yyyyMMdd_HHmmss"
$defaultOutDir = Join-Path $RepoRoot ("tallow-search\artifacts\hetzner_remote_runner\auth\{0}" -f $runStamp)
Ensure-Directory -PathValue $defaultOutDir

if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $defaultOutDir "hetzner_register_api_token_summary.json"
}
if ([string]::IsNullOrWhiteSpace($OutputEnvPath)) {
    $OutputEnvPath = Join-Path $defaultOutDir "hetzner_register_api_token.env"
}

$OutputJsonPath = Resolve-FullPathSafe -PathValue $OutputJsonPath
$OutputEnvPath = Resolve-FullPathSafe -PathValue $OutputEnvPath
Ensure-ParentDirectory -PathValue $OutputJsonPath
Ensure-ParentDirectory -PathValue $OutputEnvPath

$resolvedApiBase = Resolve-ApiBaseUrl -ApiBaseUrlParam $ApiBaseUrl
$resolvedPassword = Resolve-Password -PasswordValue $Password -PasswordEnvNameValue $PasswordEnvName
Validate-Credentials -UsernameValue $Username -PasswordValue $resolvedPassword

$attempts = New-Object System.Collections.Generic.List[object]
$token = ""
$userId = ""
$finalMethod = ""
$success = $false
$failureReason = ""

$endpointSequence = Get-ModeSequence -ModeValue $Mode
foreach ($endpoint in $endpointSequence) {
    $result = Invoke-AuthRequest `
        -ApiBase $resolvedApiBase `
        -Endpoint $endpoint `
        -UsernameValue $Username `
        -PasswordValue $resolvedPassword `
        -TimeoutSec $TimeoutSeconds

    $attempts.Add([PSCustomObject]@{
            endpoint = $result.endpoint
            status_code = $result.status_code
            pass = $result.pass
            error = $result.error
        }) | Out-Null

    if (-not $result.pass) {
        $failureReason = $result.error
        continue
    }

    $candidateToken = ""
    $candidateUserId = ""
    if ($null -ne $result.payload) {
        if ($result.payload.PSObject.Properties.Name -contains "token") {
            $candidateToken = [string]$result.payload.token
        }
        if ($result.payload.PSObject.Properties.Name -contains "user_id") {
            $candidateUserId = [string]$result.payload.user_id
        }
    }

    if ([string]::IsNullOrWhiteSpace($candidateToken)) {
        $failureReason = "Auth endpoint returned success without token."
        continue
    }

    $token = $candidateToken
    $userId = $candidateUserId
    $finalMethod = if ($endpoint -like "*register") { "register" } else { "login" }
    $success = $true
    break
}

if ($success) {
    $env:SNAPSHOT_API_BASE_URL = $resolvedApiBase
    $env:SNAPSHOT_API_TOKEN = $token
    $env:SERVICE_TOKEN = $token

    if ($PersistResolvedEnvToUserScope.IsPresent) {
        [Environment]::SetEnvironmentVariable("SNAPSHOT_API_BASE_URL", $resolvedApiBase, "User")
        [Environment]::SetEnvironmentVariable("SNAPSHOT_API_TOKEN", $token, "User")
        [Environment]::SetEnvironmentVariable("SERVICE_TOKEN", $token, "User")
    }
}

$summary = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    repo_root = $RepoRoot
    api_base_url = $resolvedApiBase
    username = $Username
    mode = $Mode
    chosen_method = $finalMethod
    success = $success
    token_present = $success
    token_length = if ($success) { $token.Length } else { 0 }
    user_id = $userId
    failure_reason = $failureReason
    attempts = @($attempts.ToArray())
    artifacts = [ordered]@{
        summary_json = $OutputJsonPath
        env_file = $OutputEnvPath
    }
}

$summary | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $OutputJsonPath -Encoding UTF8

$envFileLines = New-Object System.Collections.Generic.List[string]
$envFileLines.Add(("SNAPSHOT_API_BASE_URL={0}" -f $resolvedApiBase)) | Out-Null
if ($success) {
    $envFileLines.Add(("SNAPSHOT_API_TOKEN={0}" -f $token)) | Out-Null
    $envFileLines.Add(("SERVICE_TOKEN={0}" -f $token)) | Out-Null
}
$envFileLines -join "`r`n" | Set-Content -LiteralPath $OutputEnvPath -Encoding UTF8

Write-Output ("summary_json={0}" -f $OutputJsonPath)
Write-Output ("env_file={0}" -f $OutputEnvPath)
Write-Output ("success={0}" -f $success)
Write-Output ("chosen_method={0}" -f $finalMethod)
Write-Output ("token_length={0}" -f $(if ($success) { $token.Length } else { 0 }))

if (-not $success -and $Strict.IsPresent) {
    exit 1
}

exit 0
