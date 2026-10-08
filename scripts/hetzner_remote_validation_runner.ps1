[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$RemoteApiBaseUrl = "",
    [string]$SshHost = "",
    [string]$SshUser = "root",
    [int]$SshPort = 22,
    [string]$SshIdentityFile = "",
    [string]$SshExe = "ssh",
    [string]$RemoteTokenCommand = "",
    [string]$RemoteDatabaseUrlCommand = "",
    [string[]]$RemoteTokenEnvNames = @("SNAPSHOT_API_TOKEN", "SERVICE_TOKEN"),
    [string[]]$RemoteDatabaseEnvNames = @("DATABASE_URL"),
    [string]$TokenEnvName = "SNAPSHOT_API_TOKEN",
    [string]$FallbackTokenEnvName = "SERVICE_TOKEN",
    [string]$DatabaseUrlOverride = "",
    [switch]$PersistResolvedEnvToUserScope,
    [switch]$SkipTokenFetch,
    [switch]$SkipRemoteApiProbes,
    [switch]$SkipKnownGoodLevels,
    [switch]$RunRemotePipeline,
    [switch]$SkipLine233BenchmarkRun,
    [string]$ProxyTier = "direct",
    [ValidateRange(1, 3600)]
    [int]$KnownGoodWaitSeconds = 180,
    [ValidateRange(1, 120)]
    [int]$KnownGoodPollSeconds = 5,
    [ValidateRange(1, 50)]
    [int]$KnownGoodMaxConcurrency = 1,
    [ValidateRange(1, 300)]
    [int]$KnownGoodPreflightTimeoutSeconds = 20,
    [switch]$AllowSampleUrlProbeFailure,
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

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return ""
    }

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

function Get-EnvValue {
    param([Parameter(Mandatory = $true)][string]$Name)

    $processValue = [Environment]::GetEnvironmentVariable($Name, "Process")
    if (-not [string]::IsNullOrWhiteSpace($processValue)) {
        return [PSCustomObject]@{
            present = $true
            value = $processValue
            scope = "Process"
        }
    }

    $userValue = [Environment]::GetEnvironmentVariable($Name, "User")
    if (-not [string]::IsNullOrWhiteSpace($userValue)) {
        return [PSCustomObject]@{
            present = $true
            value = $userValue
            scope = "User"
        }
    }

    $machineValue = [Environment]::GetEnvironmentVariable($Name, "Machine")
    if (-not [string]::IsNullOrWhiteSpace($machineValue)) {
        return [PSCustomObject]@{
            present = $true
            value = $machineValue
            scope = "Machine"
        }
    }

    return [PSCustomObject]@{
        present = $false
        value = ""
        scope = "Missing"
    }
}

function Resolve-ApiBaseUrl {
    param(
        [string]$ApiBaseUrl,
        [string]$HostFallback
    )

    if (-not [string]::IsNullOrWhiteSpace($ApiBaseUrl)) {
        return $ApiBaseUrl.Trim().TrimEnd("/")
    }

    $envApiBase = Get-EnvValue -Name "SNAPSHOT_API_BASE_URL"
    if ($envApiBase.present) {
        return ([string]$envApiBase.value).Trim().TrimEnd("/")
    }

    if (-not [string]::IsNullOrWhiteSpace($HostFallback)) {
        return ("http://{0}:3001" -f $HostFallback.Trim())
    }

    return "http://127.0.0.1:3001"
}

function ConvertTo-BoolValue {
    param(
        [object]$Value,
        [bool]$Default = $false
    )

    if ($null -eq $Value) {
        return $Default
    }

    if ($Value -is [bool]) {
        return [bool]$Value
    }

    $text = $Value.ToString().Trim().ToLowerInvariant()
    switch ($text) {
        "true" { return $true }
        "1" { return $true }
        "yes" { return $true }
        "y" { return $true }
        "pass" { return $true }
        "passed" { return $true }
        "false" { return $false }
        "0" { return $false }
        "no" { return $false }
        "n" { return $false }
        "fail" { return $false }
        "failed" { return $false }
        default { return $Default }
    }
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

function Invoke-CommandText {
    param([Parameter(Mandatory = $true)][string]$CommandText)

    $lines = @()
    $exitCode = 1
    $errorText = ""

    try {
        $scriptBlock = [ScriptBlock]::Create($CommandText)
        $lines = @(& $scriptBlock 2>&1 | ForEach-Object { "$_" })
        $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
    }
    catch {
        $errorText = $_.Exception.Message
        $exitCode = 1
    }

    return [PSCustomObject]@{
        exit_code = $exitCode
        output = @($lines)
        error = $errorText
        output_text = (@($lines) -join "`n").Trim()
    }
}

function Invoke-SshCommand {
    param(
        [Parameter(Mandatory = $true)][string]$SshPath,
        [Parameter(Mandatory = $true)][string]$TargetHost,
        [Parameter(Mandatory = $true)][string]$User,
        [int]$Port = 22,
        [string]$IdentityFile = "",
        [Parameter(Mandatory = $true)][string]$RemoteCommand
    )

    $target = if ([string]::IsNullOrWhiteSpace($User)) { $TargetHost } else { "{0}@{1}" -f $User, $TargetHost }
    $args = @("-p", "$Port", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10")
    if (-not [string]::IsNullOrWhiteSpace($IdentityFile)) {
        $args += @("-i", $IdentityFile)
    }
    $args += @($target, $RemoteCommand)

    $lines = @(& $SshPath @args 2>&1 | ForEach-Object { "$_" })
    $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
    $outputText = (@($lines) -join "`n").Trim()

    return [PSCustomObject]@{
        exit_code = $exitCode
        output = @($lines)
        output_text = $outputText
        command = ("{0} {1} <redacted-command>" -f $SshPath, ($args[0..([Math]::Max(0, $args.Count - 3))] -join " "))
    }
}

function Get-RemoteEnvValue {
    param(
        [Parameter(Mandatory = $true)][string[]]$Names,
        [string]$CustomCommand = "",
        [string]$SshPath = "",
        [string]$TargetHost = "",
        [string]$User = "",
        [int]$Port = 22,
        [string]$IdentityFile = ""
    )

    if (-not [string]::IsNullOrWhiteSpace($CustomCommand)) {
        $customResult = Invoke-CommandText -CommandText $CustomCommand
        if ($customResult.exit_code -eq 0 -and -not [string]::IsNullOrWhiteSpace($customResult.output_text)) {
            $firstLine = ($customResult.output_text -split "(\r?\n)")[0].Trim()
            if (-not [string]::IsNullOrWhiteSpace($firstLine)) {
                return [PSCustomObject]@{
                    found = $true
                    value = $firstLine
                    source = "custom_command"
                    resolved_name = "custom_command"
                }
            }
        }

        return [PSCustomObject]@{
            found = $false
            value = ""
            source = "custom_command_failed"
            resolved_name = ""
        }
    }

    if ([string]::IsNullOrWhiteSpace($TargetHost) -or [string]::IsNullOrWhiteSpace($SshPath)) {
        return [PSCustomObject]@{
            found = $false
            value = ""
            source = "ssh_not_configured"
            resolved_name = ""
        }
    }

    foreach ($name in $Names) {
        $trimmed = if ($null -eq $name) { "" } else { $name.Trim() }
        if ($trimmed -notmatch "^[A-Za-z_][A-Za-z0-9_]*$") {
            continue
        }

        $remoteCommand = "printenv $trimmed"
        $sshResult = Invoke-SshCommand -SshPath $SshPath -TargetHost $TargetHost -User $User -Port $Port -IdentityFile $IdentityFile -RemoteCommand $remoteCommand
        if ($sshResult.exit_code -eq 0 -and -not [string]::IsNullOrWhiteSpace($sshResult.output_text)) {
            $firstLine = ($sshResult.output_text -split "(\r?\n)")[0].Trim()
            if (-not [string]::IsNullOrWhiteSpace($firstLine)) {
                return [PSCustomObject]@{
                    found = $true
                    value = $firstLine
                    source = "ssh:$trimmed"
                    resolved_name = $trimmed
                }
            }
        }
    }

    return [PSCustomObject]@{
        found = $false
        value = ""
        source = "ssh_not_found"
        resolved_name = ""
    }
}

function Invoke-ApiProbe {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$Url,
        [hashtable]$Headers = $null,
        [int]$TimeoutSec = 15
    )

    try {
        $resp = Invoke-WebRequest -Uri $Url -UseBasicParsing -Headers $Headers -TimeoutSec $TimeoutSec
        return [PSCustomObject]@{
            name = $Name
            url = $Url
            pass = $true
            status_code = [int]$resp.StatusCode
            detail = "ok"
        }
    }
    catch {
        $statusCode = $null
        if ($_.Exception.Response -and $_.Exception.Response.StatusCode) {
            try {
                $statusCode = [int]$_.Exception.Response.StatusCode
            }
            catch {
                $statusCode = $null
            }
        }

        return [PSCustomObject]@{
            name = $Name
            url = $Url
            pass = $false
            status_code = $statusCode
            detail = $_.Exception.Message
        }
    }
}

function Invoke-PowershellScript {
    param(
        [Parameter(Mandatory = $true)][string]$StepId,
        [Parameter(Mandatory = $true)][string]$ScriptPath,
        [hashtable]$Arguments = $null,
        [Parameter(Mandatory = $true)][string]$LogsDir,
        [Parameter(Mandatory = $true)][string]$PowershellExe
    )

    $startedUtc = (Get-Date).ToUniversalTime()
    $logPath = Join-Path $LogsDir ("{0}.log" -f ($StepId -replace "[^A-Za-z0-9_-]", "_"))
    $outputLines = @()
    $exitCode = 1
    $status = "FAIL"
    $errorText = ""

    if (-not (Test-Path -LiteralPath $ScriptPath -PathType Leaf)) {
        $message = "Script not found: $ScriptPath"
        Set-Content -LiteralPath $logPath -Value $message -Encoding UTF8
        return [PSCustomObject]@{
            step_id = $StepId
            script_path = $ScriptPath
            started_at_utc = $startedUtc.ToString("o")
            finished_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            duration_sec = 0
            exit_code = 1
            status = "FAIL"
            log_path = $logPath
            error = $message
        }
    }

    $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $ScriptPath)
    if ($null -ne $Arguments) {
        foreach ($entry in $Arguments.GetEnumerator()) {
            $name = [string]$entry.Key
            $value = $entry.Value
            $switchName = "-$name"

            if ($value -is [switch]) {
                if ($value.IsPresent) {
                    $argList += $switchName
                }
                continue
            }
            if ($value -is [bool]) {
                if ($value) {
                    $argList += $switchName
                }
                continue
            }
            if ($null -eq $value) {
                continue
            }

            $argList += $switchName
            $argList += [string]$value
        }
    }

    try {
        $outputLines = @(& $PowershellExe @argList 2>&1 | ForEach-Object { "$_" })
        $exitCode = if ($null -eq $LASTEXITCODE) { 0 } else { [int]$LASTEXITCODE }
        $status = if ($exitCode -eq 0) { "PASS" } else { "FAIL" }
    }
    catch {
        $errorText = $_.Exception.Message
        $outputLines += $errorText
        $exitCode = 1
        $status = "FAIL"
    }

    Set-Content -LiteralPath $logPath -Value $outputLines -Encoding UTF8
    $finishedUtc = (Get-Date).ToUniversalTime()
    $durationSec = [Math]::Round(($finishedUtc - $startedUtc).TotalSeconds, 3)

    return [PSCustomObject]@{
        step_id = $StepId
        script_path = $ScriptPath
        started_at_utc = $startedUtc.ToString("o")
        finished_at_utc = $finishedUtc.ToString("o")
        duration_sec = $durationSec
        exit_code = $exitCode
        status = $status
        log_path = $logPath
        error = $errorText
    }
}

function Get-GateSnapshot {
    param([Parameter(Mandatory = $true)][string]$RootPath)

    $line235Path = Join-Path $RootPath "artifacts\phase7_evidence\line233_t1t2_uplift_evidence_latest.json"
    $line246Path = Join-Path $RootPath "artifacts\phase7_evidence\line246_scaling_gate_evidence_latest.json"
    $line257Path = Join-Path $RootPath "tallow-search\artifacts\line253\line253_gate_summary.json"
    $line267Path = Join-Path $RootPath "tallow-search\artifacts\line262\line267_strict_fail_evidence_latest.json"
    $line284Path = Join-Path $RootPath "artifacts\phase8_evidence\line275_full_run_slo_gate_latest.json"
    $line326Path = Join-Path $RootPath "tallow-search\artifacts\line316\line316_go_decision.json"

    $rows = New-Object System.Collections.Generic.List[object]

    $line235Doc = Read-JsonOrNull -PathValue $line235Path
    $rows.Add([PSCustomObject]@{
            line = 235
            label = "T1/T2 uplift >=10x"
            pass = if ($null -ne $line235Doc) { ConvertTo-BoolValue -Value $line235Doc.summary.pass } else { $false }
            detail = if ($null -ne $line235Doc) {
                ("suite_uplift_avg={0}; threshold={1}" -f $line235Doc.summary.suite_uplift_avg, $line235Doc.gate.threshold_ratio)
            } else {
                "missing_artifact"
            }
            artifact = $line235Path
        }) | Out-Null

    $line246Doc = Read-JsonOrNull -PathValue $line246Path
    $rows.Add([PSCustomObject]@{
            line = 246
            label = "Near-linear scaling S0/S1"
            pass = if ($null -ne $line246Doc) { ConvertTo-BoolValue -Value $line246Doc.summary.near_linear_scaling_pass } else { $false }
            detail = if ($null -ne $line246Doc) {
                ("evaluated_rows={0}; near_linear_pass_rows={1}" -f $line246Doc.summary.evaluated_rows, $line246Doc.summary.near_linear_pass_rows)
            } else {
                "missing_artifact"
            }
            artifact = $line246Path
        }) | Out-Null

    $line257Doc = Read-JsonOrNull -PathValue $line257Path
    $rows.Add([PSCustomObject]@{
            line = 257
            label = "Parse success >=99% + drift SLA"
            pass = if ($null -ne $line257Doc) { ConvertTo-BoolValue -Value $line257Doc.line_253_gate_met } else { $false }
            detail = if ($null -ne $line257Doc) {
                ("parse_success_pct={0}; stable_domain_count={1}; drift_report_found={2}" -f $line257Doc.parse.parse_success_pct, $line257Doc.parse.stable_domain_count, $line257Doc.drift.drift_report_found)
            } else {
                "missing_artifact"
            }
            artifact = $line257Path
        }) | Out-Null

    $line267Doc = Read-JsonOrNull -PathValue $line267Path
    $rows.Add([PSCustomObject]@{
            line = 267
            label = "Cost/compliance gate"
            pass = if ($null -ne $line267Doc) { ConvertTo-BoolValue -Value $line267Doc.gate_pass } else { $false }
            detail = if ($null -ne $line267Doc) {
                ("reduction_percent={0}; threshold_percent={1}; signoff={2}" -f $line267Doc.metrics.reduction_percent, $line267Doc.metrics.threshold_percent, $line267Doc.metrics.compliance_signoff_complete)
            } else {
                "missing_artifact"
            }
            artifact = $line267Path
        }) | Out-Null

    $line284Doc = Read-JsonOrNull -PathValue $line284Path
    $rows.Add([PSCustomObject]@{
            line = 284
            label = "Full-run freshness/quality/cost SLO"
            pass = if ($null -ne $line284Doc) { ConvertTo-BoolValue -Value $line284Doc.line275_gate_pass } else { $false }
            detail = if ($null -ne $line284Doc) {
                "blocker_count={0}" -f $line284Doc.blocker_count
            } else {
                "missing_artifact"
            }
            artifact = $line284Path
        }) | Out-Null

    $line326Doc = Read-JsonOrNull -PathValue $line326Path
    $rows.Add([PSCustomObject]@{
            line = 326
            label = "GO eligibility"
            pass = if ($null -ne $line326Doc) { ConvertTo-BoolValue -Value $line326Doc.status.go_eligible } else { $false }
            detail = if ($null -ne $line326Doc) {
                ("expected={0}; current={1}; unresolved={2}" -f $line326Doc.status.expected_decision, $line326Doc.status.current_decision, $line326Doc.counts.upstream_unchecked_total)
            } else {
                "missing_artifact"
            }
            artifact = $line326Path
        }) | Out-Null

    return @($rows.ToArray())
}

$RepoRoot = Resolve-FullPathSafe -PathValue $RepoRoot
if (-not (Test-Path -LiteralPath $RepoRoot -PathType Container)) {
    throw "RepoRoot not found: $RepoRoot"
}

$runStamp = Get-Date -Format "yyyyMMdd_HHmmss"
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot ("tallow-search\artifacts\hetzner_remote_runner\{0}" -f $runStamp)
}
$OutputDir = Resolve-FullPathSafe -PathValue $OutputDir
Ensure-Directory -PathValue $OutputDir

$logsDir = Join-Path $OutputDir "logs"
Ensure-Directory -PathValue $logsDir

if ([string]::IsNullOrWhiteSpace($SummaryJsonPath)) {
    $SummaryJsonPath = Join-Path $OutputDir "hetzner_remote_validation_summary.json"
}
if ([string]::IsNullOrWhiteSpace($SummaryTxtPath)) {
    $SummaryTxtPath = Join-Path $OutputDir "hetzner_remote_validation_summary.txt"
}
$SummaryJsonPath = Resolve-FullPathSafe -PathValue $SummaryJsonPath
$SummaryTxtPath = Resolve-FullPathSafe -PathValue $SummaryTxtPath
Ensure-ParentDirectory -PathValue $SummaryJsonPath
Ensure-ParentDirectory -PathValue $SummaryTxtPath

$psExe = Join-Path $PSHOME "powershell.exe"
if (-not (Test-Path -LiteralPath $psExe -PathType Leaf)) {
    $psExe = "powershell"
}

$sshPath = ""
$sshProbe = Get-Command -Name $SshExe -ErrorAction SilentlyContinue
if ($null -ne $sshProbe) {
    $sshPath = $sshProbe.Source
}

$resolvedApiBaseUrl = Resolve-ApiBaseUrl -ApiBaseUrl $RemoteApiBaseUrl -HostFallback $SshHost

$tokenResolution = [PSCustomObject]@{
    found = $false
    value = ""
    source = "missing"
    resolved_name = ""
}

$existingPrimaryToken = Get-EnvValue -Name $TokenEnvName
$existingFallbackToken = Get-EnvValue -Name $FallbackTokenEnvName
if ($existingPrimaryToken.present) {
    $tokenResolution = [PSCustomObject]@{
        found = $true
        value = [string]$existingPrimaryToken.value
        source = "env:$TokenEnvName"
        resolved_name = $TokenEnvName
    }
}
elseif ($existingFallbackToken.present) {
    $tokenResolution = [PSCustomObject]@{
        found = $true
        value = [string]$existingFallbackToken.value
        source = "env:$FallbackTokenEnvName"
        resolved_name = $FallbackTokenEnvName
    }
}
elseif (-not $SkipTokenFetch.IsPresent) {
    $tokenResolution = Get-RemoteEnvValue `
        -Names $RemoteTokenEnvNames `
        -CustomCommand $RemoteTokenCommand `
        -SshPath $sshPath `
        -TargetHost $SshHost `
        -User $SshUser `
        -Port $SshPort `
        -IdentityFile $SshIdentityFile
}

$databaseResolution = [PSCustomObject]@{
    found = $false
    value = ""
    source = "missing"
    resolved_name = ""
}

if (-not [string]::IsNullOrWhiteSpace($DatabaseUrlOverride)) {
    $databaseResolution = [PSCustomObject]@{
        found = $true
        value = $DatabaseUrlOverride
        source = "override"
        resolved_name = "DATABASE_URL"
    }
}
else {
    $existingDatabase = Get-EnvValue -Name "DATABASE_URL"
    if ($existingDatabase.present) {
        $databaseResolution = [PSCustomObject]@{
            found = $true
            value = [string]$existingDatabase.value
            source = "env:DATABASE_URL"
            resolved_name = "DATABASE_URL"
        }
    }
    else {
        $databaseResolution = Get-RemoteEnvValue `
            -Names $RemoteDatabaseEnvNames `
            -CustomCommand $RemoteDatabaseUrlCommand `
            -SshPath $sshPath `
            -TargetHost $SshHost `
            -User $SshUser `
            -Port $SshPort `
            -IdentityFile $SshIdentityFile
    }
}

if ($tokenResolution.found) {
    $env:SNAPSHOT_API_TOKEN = [string]$tokenResolution.value
    $env:SERVICE_TOKEN = [string]$tokenResolution.value
}
$env:SNAPSHOT_API_BASE_URL = $resolvedApiBaseUrl
if ($databaseResolution.found) {
    $env:DATABASE_URL = [string]$databaseResolution.value
}

if ($PersistResolvedEnvToUserScope.IsPresent) {
    if ($tokenResolution.found) {
        [Environment]::SetEnvironmentVariable("SNAPSHOT_API_TOKEN", [string]$tokenResolution.value, "User")
        [Environment]::SetEnvironmentVariable("SERVICE_TOKEN", [string]$tokenResolution.value, "User")
    }
    [Environment]::SetEnvironmentVariable("SNAPSHOT_API_BASE_URL", $resolvedApiBaseUrl, "User")
    if ($databaseResolution.found) {
        [Environment]::SetEnvironmentVariable("DATABASE_URL", [string]$databaseResolution.value, "User")
    }
}

$apiProbes = New-Object System.Collections.Generic.List[object]
if (-not $SkipRemoteApiProbes.IsPresent) {
    $apiProbes.Add((Invoke-ApiProbe -Name "health" -Url "$resolvedApiBaseUrl/api/v1/health")) | Out-Null
    $apiProbes.Add((Invoke-ApiProbe -Name "presets" -Url "$resolvedApiBaseUrl/api/v1/presets")) | Out-Null

    $authHeaders = $null
    if ($tokenResolution.found) {
        $authHeaders = @{ Authorization = ("Bearer {0}" -f $tokenResolution.value) }
    }
    $apiProbes.Add((Invoke-ApiProbe -Name "auth_jobs" -Url "$resolvedApiBaseUrl/api/v1/jobs" -Headers $authHeaders)) | Out-Null
}

$steps = New-Object System.Collections.Generic.List[object]

if (-not $SkipKnownGoodLevels.IsPresent) {
    $line133Args = [ordered]@{
        RepoRoot = $RepoRoot
        ApiBaseUrl = $resolvedApiBaseUrl
        ProxyTier = $ProxyTier
        WaitSeconds = $KnownGoodWaitSeconds
        PollSeconds = $KnownGoodPollSeconds
        MaxConcurrency = $KnownGoodMaxConcurrency
        PreflightTimeoutSeconds = $KnownGoodPreflightTimeoutSeconds
    }
    if ($AllowSampleUrlProbeFailure.IsPresent) {
        $line133Args["AllowSampleUrlProbeFailure"] = $true
    }

    $line133Path = Join-Path $RepoRoot "scripts\line133_run_known_good_levels.ps1"
    $steps.Add((Invoke-PowershellScript -StepId "line133_known_good_levels" -ScriptPath $line133Path -Arguments $line133Args -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
}

if ($RunRemotePipeline.IsPresent) {
    $pipelineArgs = [ordered]@{
        RepoRoot = $RepoRoot
        ApiBaseUrl = $resolvedApiBaseUrl
        ProxyTier = $ProxyTier
    }
    if ($Strict.IsPresent) {
        $pipelineArgs["Strict"] = $true
    }

    $pipelinePath = Join-Path $RepoRoot "scripts\run_zacks_full_pipeline.ps1"
    $steps.Add((Invoke-PowershellScript -StepId "run_zacks_full_pipeline_remote" -ScriptPath $pipelinePath -Arguments $pipelineArgs -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
}

$line233Args = [ordered]@{ RepoRoot = $RepoRoot }
if ($SkipLine233BenchmarkRun.IsPresent) {
    $line233Args["SkipBenchmarkRun"] = $true
}
$steps.Add((Invoke-PowershellScript -StepId "line235_gate_line233_uplift" -ScriptPath (Join-Path $RepoRoot "scripts\line233_t1t2_uplift_check.ps1") -Arguments $line233Args -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
$steps.Add((Invoke-PowershellScript -StepId "line246_scaling_gate" -ScriptPath (Join-Path $RepoRoot "scripts\line246_validate_scaling_gate.ps1") -Arguments ([ordered]@{ RepoRoot = $RepoRoot }) -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
$steps.Add((Invoke-PowershellScript -StepId "line257_parse_drift_gate" -ScriptPath (Join-Path $RepoRoot "scripts\line253_validate_gate.ps1") -Arguments ([ordered]@{ RepoRoot = $RepoRoot }) -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
$steps.Add((Invoke-PowershellScript -StepId "line267_cost_compliance_gate" -ScriptPath (Join-Path $RepoRoot "scripts\line267_validate_cost_compliance.ps1") -Arguments ([ordered]@{ RepoRoot = $RepoRoot }) -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
$steps.Add((Invoke-PowershellScript -StepId "line284_full_run_slo_gate" -ScriptPath (Join-Path $RepoRoot "scripts\line275_validate_full_run_slo.ps1") -Arguments ([ordered]@{ RepoRoot = $RepoRoot }) -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null
$steps.Add((Invoke-PowershellScript -StepId "line326_go_decision" -ScriptPath (Join-Path $RepoRoot "scripts\line316_evaluate_go.ps1") -Arguments ([ordered]@{ ChecklistPath = (Join-Path $RepoRoot "tallow-search\FULL_TASK_CHECKLIST_IN_DEPTH.md"); GoLine = 326; NoGoLine = 327; AutoDetectDecisionLines = $true; OutputDir = (Join-Path $RepoRoot "tallow-search\artifacts\line316") }) -LogsDir $logsDir -PowershellExe $psExe)) | Out-Null

$gateSnapshot = @(Get-GateSnapshot -RootPath $RepoRoot)
$failedSteps = @($steps | Where-Object { $_.status -ne "PASS" })
$failingGates = @($gateSnapshot | Where-Object { -not (ConvertTo-BoolValue -Value $_.pass) -and $_.line -ne 326 })
$goGate = @($gateSnapshot | Where-Object { $_.line -eq 326 } | Select-Object -First 1)

$summary = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    run_stamp = $runStamp
    repo_root = $RepoRoot
    output_dir = $OutputDir
    remote_context = [ordered]@{
        api_base_url = $resolvedApiBaseUrl
        ssh_host = $SshHost
        ssh_user = $SshUser
        ssh_port = $SshPort
        ssh_identity_file = if ([string]::IsNullOrWhiteSpace($SshIdentityFile)) { "" } else { (Resolve-FullPathSafe -PathValue $SshIdentityFile) }
        ssh_available = -not [string]::IsNullOrWhiteSpace($sshPath)
        ssh_exe = $sshPath
    }
    env_resolution = [ordered]@{
        token_present = [bool]$tokenResolution.found
        token_source = [string]$tokenResolution.source
        token_resolved_name = [string]$tokenResolution.resolved_name
        token_length = if ($tokenResolution.found) { ([string]$tokenResolution.value).Length } else { 0 }
        database_url_present = [bool]$databaseResolution.found
        database_url_source = [string]$databaseResolution.source
        database_url_resolved_name = [string]$databaseResolution.resolved_name
        database_url_length = if ($databaseResolution.found) { ([string]$databaseResolution.value).Length } else { 0 }
    }
    api_probes = @($apiProbes.ToArray())
    script_steps = @($steps.ToArray())
    gate_snapshot = $gateSnapshot
    counts = [ordered]@{
        script_steps_total = $steps.Count
        script_steps_failed = $failedSteps.Count
        unresolved_acceptance_gates_remaining = $failingGates.Count
        go_eligible = if ($null -ne $goGate) { ConvertTo-BoolValue -Value $goGate.pass } else { $false }
    }
    artifacts = [ordered]@{
        summary_json = $SummaryJsonPath
        summary_txt = $SummaryTxtPath
        logs_dir = $logsDir
    }
}

$summary | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $SummaryJsonPath -Encoding UTF8

$txtLines = New-Object System.Collections.Generic.List[string]
$txtLines.Add(("GENERATED_AT_UTC={0}" -f $summary.generated_at_utc)) | Out-Null
$txtLines.Add(("RUN_STAMP={0}" -f $runStamp)) | Out-Null
$txtLines.Add(("API_BASE_URL={0}" -f $resolvedApiBaseUrl)) | Out-Null
$txtLines.Add(("TOKEN_PRESENT={0}" -f $summary.env_resolution.token_present)) | Out-Null
$txtLines.Add(("TOKEN_SOURCE={0}" -f $summary.env_resolution.token_source)) | Out-Null
$txtLines.Add(("DATABASE_URL_PRESENT={0}" -f $summary.env_resolution.database_url_present)) | Out-Null
$txtLines.Add(("DATABASE_URL_SOURCE={0}" -f $summary.env_resolution.database_url_source)) | Out-Null
$txtLines.Add(("SCRIPT_STEPS_TOTAL={0}" -f $summary.counts.script_steps_total)) | Out-Null
$txtLines.Add(("SCRIPT_STEPS_FAILED={0}" -f $summary.counts.script_steps_failed)) | Out-Null
$txtLines.Add(("UNRESOLVED_ACCEPTANCE_GATES_REMAINING={0}" -f $summary.counts.unresolved_acceptance_gates_remaining)) | Out-Null
$txtLines.Add(("GO_ELIGIBLE={0}" -f $summary.counts.go_eligible)) | Out-Null
$txtLines.Add("GATE_SNAPSHOT_BEGIN") | Out-Null
foreach ($gate in $gateSnapshot) {
    $txtLines.Add(("LINE={0};PASS={1};DETAIL={2}" -f $gate.line, $gate.pass, $gate.detail)) | Out-Null
}
$txtLines.Add("GATE_SNAPSHOT_END") | Out-Null
$txtLines.Add(("SUMMARY_JSON={0}" -f $SummaryJsonPath)) | Out-Null
$txtLines.Add(("SUMMARY_TXT={0}" -f $SummaryTxtPath)) | Out-Null
$txtLines -join "`r`n" | Set-Content -LiteralPath $SummaryTxtPath -Encoding UTF8

Write-Output ("summary_json={0}" -f $SummaryJsonPath)
Write-Output ("summary_txt={0}" -f $SummaryTxtPath)
Write-Output ("logs_dir={0}" -f $logsDir)
Write-Output ("steps_failed={0}" -f $failedSteps.Count)
Write-Output ("unresolved_gates_remaining={0}" -f $failingGates.Count)
Write-Output ("go_eligible={0}" -f $summary.counts.go_eligible)

if ($Strict.IsPresent) {
    $hasProbeFailures = @($apiProbes.ToArray() | Where-Object { -not $_.pass }).Count -gt 0
    if (-not $tokenResolution.found -or $failedSteps.Count -gt 0 -or $hasProbeFailures) {
        exit 1
    }
}

exit 0
