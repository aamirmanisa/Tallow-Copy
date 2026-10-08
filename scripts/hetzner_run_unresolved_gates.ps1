[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$ApiBaseUrl = "",
    [string]$ProxyTier = "direct",
    [string]$AuthUsername = "codex_remote_runner",
    [string]$AuthPassword = "",
    [string]$AuthPasswordEnvName = "HETZNER_AUTH_PASSWORD",
    [ValidateSet("auto", "login", "register")]
    [string]$AuthMode = "auto",
    [switch]$SkipTokenBootstrap,
    [switch]$PersistResolvedEnvToUserScope,
    [switch]$SkipRemoteApiProbes,
    [switch]$SkipKnownGoodLevels,
    [switch]$RunRemotePipeline,
    [switch]$SkipLine233BenchmarkRun,
    [switch]$AllowSampleUrlProbeFailure,
    [string]$TokenBootstrapScriptPath = "",
    [string]$RemoteRunnerScriptPath = "",
    [string]$OutputDir = "",
    [string]$SummaryJsonPath = "",
    [string]$SummaryTxtPath = "",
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

function Read-JsonOrNull {
    param([string]$PathValue)
    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return $null
    }
    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return $null
    }
    try {
        return (Get-Content -LiteralPath $PathValue -Raw | ConvertFrom-Json)
    }
    catch {
        return $null
    }
}

function Get-EnvValue {
    param([Parameter(Mandatory = $true)][string]$Name)

    $processValue = [Environment]::GetEnvironmentVariable($Name, "Process")
    if (-not [string]::IsNullOrWhiteSpace($processValue)) {
        return $processValue
    }

    $userValue = [Environment]::GetEnvironmentVariable($Name, "User")
    if (-not [string]::IsNullOrWhiteSpace($userValue)) {
        return $userValue
    }

    $machineValue = [Environment]::GetEnvironmentVariable($Name, "Machine")
    if (-not [string]::IsNullOrWhiteSpace($machineValue)) {
        return $machineValue
    }

    return ""
}

function Import-EnvFile {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return
    }

    $lines = Get-Content -LiteralPath $PathValue
    foreach ($line in $lines) {
        $trimmed = if ($null -eq $line) { "" } else { $line.Trim() }
        if ([string]::IsNullOrWhiteSpace($trimmed) -or $trimmed.StartsWith("#")) {
            continue
        }
        $parts = $trimmed -split "=", 2
        if ($parts.Count -ne 2) {
            continue
        }
        $key = $parts[0].Trim()
        $value = $parts[1]
        if ([string]::IsNullOrWhiteSpace($key)) {
            continue
        }
        [Environment]::SetEnvironmentVariable($key, $value, "Process")
    }
}

function Invoke-PowershellFile {
    param(
        [Parameter(Mandatory = $true)][string]$ScriptPath,
        [string[]]$Arguments = @(),
        [Parameter(Mandatory = $true)][string]$LogPath
    )

    $psExe = Join-Path $PSHOME "powershell.exe"
    if (-not (Test-Path -LiteralPath $psExe -PathType Leaf)) {
        $psExe = "powershell"
    }

    $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $ScriptPath) + @($Arguments)
    $output = @(& $psExe @argList 2>&1 | ForEach-Object { "$_" })
    $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
    Set-Content -LiteralPath $LogPath -Value $output -Encoding UTF8

    return [PSCustomObject]@{
        exit_code = $exitCode
        log_path = $LogPath
    }
}

$RepoRoot = Resolve-FullPathSafe -PathValue $RepoRoot
if (-not (Test-Path -LiteralPath $RepoRoot -PathType Container)) {
    throw "RepoRoot not found: $RepoRoot"
}

$runStamp = Get-Date -Format "yyyyMMdd_HHmmss"
if ([string]::IsNullOrWhiteSpace($TokenBootstrapScriptPath)) {
    $TokenBootstrapScriptPath = Join-Path $RepoRoot "scripts\hetzner_register_api_token.ps1"
}
if ([string]::IsNullOrWhiteSpace($RemoteRunnerScriptPath)) {
    $RemoteRunnerScriptPath = Join-Path $RepoRoot "scripts\hetzner_remote_validation_runner.ps1"
}

$TokenBootstrapScriptPath = Resolve-FullPathSafe -PathValue $TokenBootstrapScriptPath
$RemoteRunnerScriptPath = Resolve-FullPathSafe -PathValue $RemoteRunnerScriptPath

if (-not (Test-Path -LiteralPath $TokenBootstrapScriptPath -PathType Leaf)) {
    throw "Token bootstrap script not found: $TokenBootstrapScriptPath"
}
if (-not (Test-Path -LiteralPath $RemoteRunnerScriptPath -PathType Leaf)) {
    throw "Remote runner script not found: $RemoteRunnerScriptPath"
}

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot ("tallow-search\artifacts\hetzner_remote_runner\rerun_{0}" -f $runStamp)
}
$OutputDir = Resolve-FullPathSafe -PathValue $OutputDir
Ensure-Directory -PathValue $OutputDir

$logsDir = Join-Path $OutputDir "logs"
Ensure-Directory -PathValue $logsDir

if ([string]::IsNullOrWhiteSpace($SummaryJsonPath)) {
    $SummaryJsonPath = Join-Path $OutputDir "hetzner_unresolved_gate_rerun_summary.json"
}
if ([string]::IsNullOrWhiteSpace($SummaryTxtPath)) {
    $SummaryTxtPath = Join-Path $OutputDir "hetzner_unresolved_gate_rerun_summary.txt"
}
$SummaryJsonPath = Resolve-FullPathSafe -PathValue $SummaryJsonPath
$SummaryTxtPath = Resolve-FullPathSafe -PathValue $SummaryTxtPath
Ensure-ParentDirectory -PathValue $SummaryJsonPath
Ensure-ParentDirectory -PathValue $SummaryTxtPath

$resolvedApiBase = Resolve-ApiBaseUrl -ApiBaseUrlParam $ApiBaseUrl
[Environment]::SetEnvironmentVariable("SNAPSHOT_API_BASE_URL", $resolvedApiBase, "Process")

$tokenBootstrapSummaryPath = Join-Path $OutputDir "token_bootstrap_summary.json"
$tokenBootstrapEnvPath = Join-Path $OutputDir "token_bootstrap.env"
$tokenBootstrapLogPath = Join-Path $logsDir "token_bootstrap.log"
$tokenBootstrapResult = [ordered]@{
    attempted = $false
    skipped = $false
    exit_code = 0
    log_path = $tokenBootstrapLogPath
    summary_json = $tokenBootstrapSummaryPath
    env_file = $tokenBootstrapEnvPath
}

$existingToken = Get-EnvValue -Name "SNAPSHOT_API_TOKEN"
if ([string]::IsNullOrWhiteSpace($existingToken)) {
    $existingToken = Get-EnvValue -Name "SERVICE_TOKEN"
}

if ($SkipTokenBootstrap.IsPresent) {
    $tokenBootstrapResult.skipped = $true
}
elseif (-not [string]::IsNullOrWhiteSpace($existingToken)) {
    $tokenBootstrapResult.skipped = $true
    [Environment]::SetEnvironmentVariable("SNAPSHOT_API_TOKEN", $existingToken, "Process")
    [Environment]::SetEnvironmentVariable("SERVICE_TOKEN", $existingToken, "Process")
}
else {
    $tokenBootstrapResult.attempted = $true
    $tokenArgs = @(
        "-RepoRoot", $RepoRoot,
        "-ApiBaseUrl", $resolvedApiBase,
        "-Username", $AuthUsername,
        "-PasswordEnvName", $AuthPasswordEnvName,
        "-Mode", $AuthMode,
        "-OutputJsonPath", $tokenBootstrapSummaryPath,
        "-OutputEnvPath", $tokenBootstrapEnvPath
    )
    if (-not [string]::IsNullOrWhiteSpace($AuthPassword)) {
        $tokenArgs += @("-Password", $AuthPassword)
    }
    if ($PersistResolvedEnvToUserScope.IsPresent) {
        $tokenArgs += "-PersistResolvedEnvToUserScope"
    }
    if ($Strict.IsPresent) {
        $tokenArgs += "-Strict"
    }

    $tokenInvoke = Invoke-PowershellFile -ScriptPath $TokenBootstrapScriptPath -Arguments $tokenArgs -LogPath $tokenBootstrapLogPath
    $tokenBootstrapResult.exit_code = $tokenInvoke.exit_code
    Import-EnvFile -PathValue $tokenBootstrapEnvPath
}

$resolvedToken = Get-EnvValue -Name "SNAPSHOT_API_TOKEN"
if ([string]::IsNullOrWhiteSpace($resolvedToken)) {
    $resolvedToken = Get-EnvValue -Name "SERVICE_TOKEN"
}

if ([string]::IsNullOrWhiteSpace($resolvedToken)) {
    $message = "No SNAPSHOT_API_TOKEN/SERVICE_TOKEN is available after token bootstrap."
    if ($Strict.IsPresent) {
        throw $message
    }
}

$runnerOutDir = Join-Path $OutputDir "remote_validation"
Ensure-Directory -PathValue $runnerOutDir
$runnerSummaryJsonPath = Join-Path $runnerOutDir "hetzner_remote_validation_summary.json"
$runnerSummaryTxtPath = Join-Path $runnerOutDir "hetzner_remote_validation_summary.txt"
$runnerLogPath = Join-Path $logsDir "remote_validation_runner.log"

$runnerArgs = @(
    "-RepoRoot", $RepoRoot,
    "-RemoteApiBaseUrl", $resolvedApiBase,
    "-ProxyTier", $ProxyTier,
    "-SkipTokenFetch",
    "-OutputDir", $runnerOutDir,
    "-SummaryJsonPath", $runnerSummaryJsonPath,
    "-SummaryTxtPath", $runnerSummaryTxtPath
)
if ($SkipRemoteApiProbes.IsPresent) {
    $runnerArgs += "-SkipRemoteApiProbes"
}
if ($SkipKnownGoodLevels.IsPresent) {
    $runnerArgs += "-SkipKnownGoodLevels"
}
if ($RunRemotePipeline.IsPresent) {
    $runnerArgs += "-RunRemotePipeline"
}
if ($SkipLine233BenchmarkRun.IsPresent) {
    $runnerArgs += "-SkipLine233BenchmarkRun"
}
if ($AllowSampleUrlProbeFailure.IsPresent) {
    $runnerArgs += "-AllowSampleUrlProbeFailure"
}
if ($Strict.IsPresent) {
    $runnerArgs += "-Strict"
}

$runnerInvoke = Invoke-PowershellFile -ScriptPath $RemoteRunnerScriptPath -Arguments $runnerArgs -LogPath $runnerLogPath
$runnerSummary = Read-JsonOrNull -PathValue $runnerSummaryJsonPath

$gateSnapshot = @()
$unresolvedLines = @()
$goEligible = $false
$scriptStepsFailed = $null
if ($null -ne $runnerSummary) {
    $gateSnapshot = @($runnerSummary.gate_snapshot)
    $unresolvedLines = @(
        $gateSnapshot |
        Where-Object { $_.line -ne 326 -and -not [bool]$_.pass } |
        ForEach-Object { [int]$_.line }
    )
    $goEligible = [bool]$runnerSummary.counts.go_eligible
    $scriptStepsFailed = $runnerSummary.counts.script_steps_failed
}

$summary = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    run_stamp = $runStamp
    repo_root = $RepoRoot
    api_base_url = $resolvedApiBase
    output_dir = $OutputDir
    token_bootstrap = $tokenBootstrapResult
    token_resolution = [ordered]@{
        token_present = -not [string]::IsNullOrWhiteSpace($resolvedToken)
        token_length = if ([string]::IsNullOrWhiteSpace($resolvedToken)) { 0 } else { $resolvedToken.Length }
    }
    runner = [ordered]@{
        exit_code = $runnerInvoke.exit_code
        log_path = $runnerInvoke.log_path
        summary_json = $runnerSummaryJsonPath
        summary_txt = $runnerSummaryTxtPath
        script_steps_failed = $scriptStepsFailed
    }
    unresolved_acceptance_gates = [ordered]@{
        line_numbers = $unresolvedLines
        count = $unresolvedLines.Count
        go_eligible = $goEligible
    }
}

$summary | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $SummaryJsonPath -Encoding UTF8

$txtLines = New-Object System.Collections.Generic.List[string]
$txtLines.Add(("GENERATED_AT_UTC={0}" -f $summary.generated_at_utc)) | Out-Null
$txtLines.Add(("API_BASE_URL={0}" -f $resolvedApiBase)) | Out-Null
$txtLines.Add(("TOKEN_PRESENT={0}" -f $summary.token_resolution.token_present)) | Out-Null
$txtLines.Add(("TOKEN_LENGTH={0}" -f $summary.token_resolution.token_length)) | Out-Null
$txtLines.Add(("TOKEN_BOOTSTRAP_ATTEMPTED={0}" -f $summary.token_bootstrap.attempted)) | Out-Null
$txtLines.Add(("TOKEN_BOOTSTRAP_EXIT_CODE={0}" -f $summary.token_bootstrap.exit_code)) | Out-Null
$txtLines.Add(("RUNNER_EXIT_CODE={0}" -f $summary.runner.exit_code)) | Out-Null
$txtLines.Add(("SCRIPT_STEPS_FAILED={0}" -f $summary.runner.script_steps_failed)) | Out-Null
$txtLines.Add(("UNRESOLVED_ACCEPTANCE_GATES_COUNT={0}" -f $summary.unresolved_acceptance_gates.count)) | Out-Null
$txtLines.Add(("UNRESOLVED_ACCEPTANCE_GATES={0}" -f ($summary.unresolved_acceptance_gates.line_numbers -join ","))) | Out-Null
$txtLines.Add(("GO_ELIGIBLE={0}" -f $summary.unresolved_acceptance_gates.go_eligible)) | Out-Null
$txtLines.Add(("SUMMARY_JSON={0}" -f $SummaryJsonPath)) | Out-Null
$txtLines.Add(("SUMMARY_TXT={0}" -f $SummaryTxtPath)) | Out-Null
$txtLines -join "`r`n" | Set-Content -LiteralPath $SummaryTxtPath -Encoding UTF8

Write-Output ("summary_json={0}" -f $SummaryJsonPath)
Write-Output ("summary_txt={0}" -f $SummaryTxtPath)
Write-Output ("runner_summary_json={0}" -f $runnerSummaryJsonPath)
Write-Output ("runner_log={0}" -f $runnerLogPath)
Write-Output ("unresolved_gate_count={0}" -f $summary.unresolved_acceptance_gates.count)
Write-Output ("go_eligible={0}" -f $summary.unresolved_acceptance_gates.go_eligible)

if ($Strict.IsPresent -and ($runnerInvoke.exit_code -ne 0)) {
    exit $runnerInvoke.exit_code
}

exit 0
