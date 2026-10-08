[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ManifestPath,

    [string]$QueueRoot = "artifacts\queue_dispatcher",

    [ValidateRange(1, 1000000)]
    [int]$ShardSize = 1000,

    [string]$ScriptPath = "scripts\tallow_max_scraper_graphql_json_parallel_v2.tl",

    [string]$LauncherPath = "scripts\launch_tallow_parallel.ps1",

    [string]$InjectScriptPath = "scripts\inject_manifest_into_tl.ps1",

    [string]$BinaryPath = ".tallow-bin\tallow.exe",

    [string]$RunOutputRoot = "artifacts\scraper_runs\queued",

    [ValidateRange(1, 1000000)]
    [int]$Connections = 500,

    [ValidateRange(1, 1000000)]
    [int]$Workers = 10,

    [ValidateRange(1, 1440)]
    [int]$TimeoutMinutes = 30,

    [string]$QueueId,

    [string]$StatePath,

    [string]$StopFile,

    [switch]$Execute,

    [switch]$Resume,

    [switch]$Force,

    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Fail {
    param([string]$Message)
    throw "[queue_dispatcher] $Message"
}

function Resolve-RepoPath {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PathValue,

        [switch]$MustExist
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        Fail "Path argument was empty."
    }

    $repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        $PathValue
    }
    else {
        Join-Path $repoRoot $PathValue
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

function Convert-ToOrderedValue {
    param([object]$Value)

    if ($null -eq $Value) {
        return $null
    }

    if ($Value -is [System.Array]) {
        $items = @()
        foreach ($item in $Value) {
            $items += (Convert-ToOrderedValue -Value $item)
        }
        return $items
    }

    if (Test-IsObjectLike -Value $Value) {
        $ordered = [ordered]@{}
        foreach ($prop in @($Value.PSObject.Properties | Sort-Object -Property Name)) {
            $ordered[$prop.Name] = Convert-ToOrderedValue -Value $prop.Value
        }
        return $ordered
    }

    return $Value
}

function Convert-ToStringMap {
    param([object]$InputObject)

    $map = [ordered]@{}
    if ($null -eq $InputObject) {
        return $map
    }

    if (-not (Test-IsObjectLike -Value $InputObject)) {
        Fail "headers must be an object when present."
    }

    foreach ($prop in @($InputObject.PSObject.Properties | Sort-Object -Property Name)) {
        $map[$prop.Name] = "$($prop.Value)"
    }

    return $map
}

function Normalize-Target {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Target,

        [Parameter(Mandatory = $true)]
        [int]$Index
    )

    if ($Target -is [string]) {
        $url = $Target.Trim()
        if ([string]::IsNullOrWhiteSpace($url)) {
            Fail "targets[$Index] is empty."
        }
        if ($url -notmatch "^https?://") {
            Fail "targets[$Index] must start with http:// or https://: $url"
        }

        return [ordered]@{
            url = $url
            method = "GET"
        }
    }

    if (-not (Test-IsObjectLike -Value $Target)) {
        Fail "targets[$Index] must be a URL string or object."
    }

    $urlValue = $null
    if (-not (Try-GetObjectProperty -InputObject $Target -Name "url" -Value ([ref]$urlValue))) {
        Fail "targets[$Index] object is missing required field: url"
    }

    $url = "$urlValue".Trim()
    if ([string]::IsNullOrWhiteSpace($url)) {
        Fail "targets[$Index].url is empty."
    }
    if ($url -notmatch "^https?://") {
        Fail "targets[$Index].url must start with http:// or https://: $url"
    }

    $methodValue = $null
    $method = "GET"
    if (Try-GetObjectProperty -InputObject $Target -Name "method" -Value ([ref]$methodValue)) {
        $method = "$methodValue".Trim().ToUpperInvariant()
        if ([string]::IsNullOrWhiteSpace($method)) {
            $method = "GET"
        }
    }

    $entry = [ordered]@{
        url = $url
        method = $method
    }

    $payloadValue = $null
    if (Try-GetObjectProperty -InputObject $Target -Name "payload" -Value ([ref]$payloadValue)) {
        $entry.payload = Convert-ToOrderedValue -Value $payloadValue
    }

    return $entry
}

function Get-ManifestTargets {
    param([Parameter(Mandatory = $true)][object]$Manifest)

    $targetsValue = $null
    if (-not (Try-GetObjectProperty -InputObject $Manifest -Name "targets" -Value ([ref]$targetsValue))) {
        Fail "Manifest must include a targets array."
    }

    if ($targetsValue -isnot [System.Array]) {
        Fail "Manifest targets must be an array."
    }

    if ($targetsValue.Count -lt 1) {
        Fail "Manifest targets must contain at least one item."
    }

    return @($targetsValue)
}

function Get-ManifestHeaders {
    param([Parameter(Mandatory = $true)][object]$Manifest)

    $headersValue = $null
    if (Try-GetObjectProperty -InputObject $Manifest -Name "headers" -Value ([ref]$headersValue)) {
        return Convert-ToStringMap -InputObject $headersValue
    }

    return [ordered]@{}
}

function New-ShardManifest {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Manifest,

        [Parameter(Mandatory = $true)]
        [object[]]$Targets
    )

    $ordered = [ordered]@{}
    foreach ($prop in @($Manifest.PSObject.Properties | Sort-Object -Property Name)) {
        if ($prop.Name -eq "targets") {
            $ordered.targets = @($Targets | ForEach-Object { Convert-ToOrderedValue -Value $_ })
        }
        else {
            $ordered[$prop.Name] = Convert-ToOrderedValue -Value $prop.Value
        }
    }

    return $ordered
}

function New-ShardConfig {
    param(
        [Parameter(Mandatory = $true)]
        [string]$ShardManifestPath,

        [Parameter(Mandatory = $true)]
        [string]$ShardManifestHash,

        [Parameter(Mandatory = $true)]
        [object[]]$Targets,

        [Parameter(Mandatory = $true)]
        [System.Collections.IDictionary]$Headers,

        [Parameter(Mandatory = $true)]
        [string]$ShardId,

        [Parameter(Mandatory = $true)]
        [int]$ShardIndex,

        [Parameter(Mandatory = $true)]
        [int]$ShardCount,

        [Parameter(Mandatory = $true)]
        [string]$ShardScriptPath
    )

    $normalizedTargets = @()
    for ($i = 0; $i -lt $Targets.Count; $i++) {
        $normalizedTargets += (Normalize-Target -Target $Targets[$i] -Index $i)
    }

    $connectionsPerWorker = [Math]::Ceiling($Connections / $Workers)

    return [ordered]@{
        schema_version = "tallow.launch.config.v1"
        mode = [ordered]@{
            profile = if ($Connections -ge 500) { "queued-high-throughput" } else { "queued-standard" }
        }
        limits = [ordered]@{
            connections = $Connections
            workers = $Workers
            connections_per_worker = $connectionsPerWorker
            max_safe_connections_per_worker = 100
        }
        manifest = [ordered]@{
            source_path = $ShardManifestPath
            source_sha256 = $ShardManifestHash
            target_count = $normalizedTargets.Count
            header_count = $Headers.Count
        }
        defaults = [ordered]@{
            method = "GET"
            request_timeout_ms = 30000
            connect_timeout_ms = 10000
            max_retries = 2
            follow_redirects = $true
        }
        run = [ordered]@{
            script_path = $ShardScriptPath
            dry_run = [bool]$DryRun
        }
        input = [ordered]@{
            headers = $Headers
            targets = $normalizedTargets
        }
        queue = [ordered]@{
            queue_id = $QueueId
            shard_id = $ShardId
            shard_index = $ShardIndex
            shard_count = $ShardCount
        }
        metadata = [ordered]@{
            generator = "scripts/queue_dispatcher.ps1"
        }
    }
}

function Get-FileSha256OrPlanned {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path,

        [Parameter(Mandatory = $true)]
        [string]$Json
    )

    if (Test-Path -LiteralPath $Path) {
        return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    }

    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($Json)
        return ([BitConverter]::ToString($sha.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Quote-CommandArgument {
    param([string]$Value)

    if ($null -eq $Value) {
        return '""'
    }

    return '"' + ($Value -replace '"', '`"') + '"'
}

function New-LaunchCommand {
    param(
        [Parameter(Mandatory = $true)]
        [string]$ConfigPath,

        [Parameter(Mandatory = $true)]
        [string]$ShardScriptPath,

        [Parameter(Mandatory = $true)]
        [string]$ShardRunOutputRoot
    )

    $injectParts = @(
        "powershell",
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        (Quote-CommandArgument -Value $injectAbsolutePath),
        "-ConfigPath",
        (Quote-CommandArgument -Value $ConfigPath),
        "-OutputPath",
        (Quote-CommandArgument -Value $ShardScriptPath)
    )

    $launchParts = @(
        "powershell",
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        (Quote-CommandArgument -Value $launcherAbsolutePath),
        "-ConfigPath",
        (Quote-CommandArgument -Value $ConfigPath),
        "-ScriptPath",
        (Quote-CommandArgument -Value $ShardScriptPath),
        "-BinaryPath",
        (Quote-CommandArgument -Value $binaryAbsolutePath),
        "-OutputRoot",
        (Quote-CommandArgument -Value $ShardRunOutputRoot),
        "-Workers",
        "$Workers",
        "-Connections",
        "$Connections",
        "-TimeoutMinutes",
        "$TimeoutMinutes"
    )

    return (($injectParts -join " ") + "; if (`$LASTEXITCODE -ne 0) { exit `$LASTEXITCODE }; " + ($launchParts -join " "))
}

function Test-LaunchReportComplete {
    param([string]$ReportPath)

    if ([string]::IsNullOrWhiteSpace($ReportPath) -or -not (Test-Path -LiteralPath $ReportPath)) {
        return $false
    }

    try {
        $report = Read-JsonFile -Path $ReportPath -Label "launch report"
        if ($null -ne $report.timed_out -and [bool]$report.timed_out) {
            return $false
        }

        if ($null -eq $report.runs -or $report.runs -isnot [System.Array] -or $report.runs.Count -lt 1) {
            return $false
        }

        foreach ($run in $report.runs) {
            if (-not [bool]$run.has_exited) {
                return $false
            }
            if ($null -eq $run.exit_code -or [int]$run.exit_code -ne 0) {
                return $false
            }
            if (-not [bool]$run.summary_exists -or -not [bool]$run.csv_exists -or -not [bool]$run.full_exists) {
                return $false
            }
        }

        return $true
    }
    catch {
        return $false
    }
}

function Find-LatestLaunchReport {
    param([Parameter(Mandatory = $true)][string]$Root)

    if (-not (Test-Path -LiteralPath $Root)) {
        return $null
    }

    $reports = @(Get-ChildItem -LiteralPath $Root -Filter "launch_report.json" -File -Recurse -ErrorAction SilentlyContinue |
        Sort-Object -Property LastWriteTimeUtc, FullName)

    if ($reports.Count -lt 1) {
        return $null
    }

    return $reports[$reports.Count - 1].FullName
}

function Write-JsonFile {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path,

        [Parameter(Mandatory = $true)]
        [object]$Value
    )

    $parent = Split-Path -Path $Path -Parent
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }

    Write-Utf8NoBomFile -Path $Path -Value ($Value | ConvertTo-Json -Depth 100)
}

function Write-Utf8NoBomFile {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path,

        [Parameter(Mandatory = $true)]
        [string]$Value
    )

    $parent = Split-Path -Path $Path -Parent
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }

    $encoding = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Value, $encoding)
}

function Write-State {
    param([Parameter(Mandatory = $true)][object]$State)

    if (-not $DryRun) {
        Write-JsonFile -Path $stateAbsolutePath -Value $State
    }
}

try {
    if ($Workers -lt 1) {
        Fail "Workers must be >= 1."
    }
    if ($Connections -lt 1) {
        Fail "Connections must be >= 1."
    }

    $connectionsPerWorker = [Math]::Ceiling($Connections / $Workers)
    if ($connectionsPerWorker -gt 100) {
        $recommendedWorkers = [Math]::Ceiling($Connections / 100)
        Fail "Unsafe fanout: $Connections connections across $Workers workers is $connectionsPerWorker per worker. Use at least $recommendedWorkers workers."
    }

    $manifestAbsolutePath = Resolve-RepoPath -PathValue $ManifestPath -MustExist
    $queueRootAbsolutePath = Resolve-RepoPath -PathValue $QueueRoot
    $scriptAbsolutePath = Resolve-RepoPath -PathValue $ScriptPath -MustExist
    $launcherAbsolutePath = Resolve-RepoPath -PathValue $LauncherPath -MustExist
    $injectAbsolutePath = Resolve-RepoPath -PathValue $InjectScriptPath -MustExist
    $binaryAbsolutePath = Resolve-RepoPath -PathValue $BinaryPath -MustExist
    $runOutputRootAbsolutePath = Resolve-RepoPath -PathValue $RunOutputRoot

    $manifestHash = (Get-FileHash -LiteralPath $manifestAbsolutePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ([string]::IsNullOrWhiteSpace($QueueId)) {
        $QueueId = "queue_{0}_s{1}_w{2}_c{3}" -f $manifestHash.Substring(0, 12), $ShardSize, $Workers, $Connections
    }

    $queueHome = Join-Path $queueRootAbsolutePath $QueueId
    $shardManifestRoot = Join-Path $queueHome "shards"
    $configRoot = Join-Path $queueHome "configs"
    $tlRoot = Join-Path $queueHome "tl"
    $commandsPath = Join-Path $queueHome "launch_commands.ps1"

    if ([string]::IsNullOrWhiteSpace($StatePath)) {
        $stateAbsolutePath = Join-Path $queueHome "queue_state.json"
    }
    else {
        $stateAbsolutePath = Resolve-RepoPath -PathValue $StatePath
    }

    if ([string]::IsNullOrWhiteSpace($StopFile)) {
        $stopFileAbsolutePath = Join-Path $queueHome "STOP"
    }
    else {
        $stopFileAbsolutePath = Resolve-RepoPath -PathValue $StopFile
    }

    if ((Test-Path -LiteralPath $stateAbsolutePath) -and -not $Resume -and -not $Force -and -not $DryRun) {
        Fail "State already exists: $stateAbsolutePath. Use -Resume to continue or -Force to rebuild."
    }

    $manifest = Read-JsonFile -Path $manifestAbsolutePath -Label "manifest"
    $targets = Get-ManifestTargets -Manifest $manifest
    $headers = Get-ManifestHeaders -Manifest $manifest
    $shardCount = [int][Math]::Ceiling($targets.Count / $ShardSize)
    $digits = [int][Math]::Max(4, $shardCount.ToString().Length)

    $existingState = $null
    if ($Resume -and (Test-Path -LiteralPath $stateAbsolutePath)) {
        $existingState = Read-JsonFile -Path $stateAbsolutePath -Label "queue state"
        if ($existingState.manifest_sha256 -ne $manifestHash) {
            Fail "Resume state manifest hash does not match current manifest."
        }
        if ([int]$existingState.shard_size -ne $ShardSize) {
            Fail "Resume state shard size does not match current ShardSize."
        }
    }

    $existingByShard = @{}
    if ($null -ne $existingState -and $null -ne $existingState.shards) {
        foreach ($shard in $existingState.shards) {
            $existingByShard["$($shard.shard_id)"] = $shard
        }
    }

    $plannedShards = @()
    for ($shardNumber = 1; $shardNumber -le $shardCount; $shardNumber++) {
        $start = ($shardNumber - 1) * $ShardSize
        $count = [int][Math]::Min($ShardSize, $targets.Count - $start)
        $shardTargets = @($targets[$start..($start + $count - 1)])
        $shardId = "shard_{0}_of_{1}" -f $shardNumber.ToString("D$digits"), $shardCount.ToString("D$digits")
        $shardManifestPath = Join-Path $shardManifestRoot "$shardId.manifest.json"
        $shardConfigPath = Join-Path $configRoot "$shardId.config.json"
        $shardScriptPath = Join-Path $tlRoot "$shardId.tl"
        $shardRunOutputRoot = Join-Path $runOutputRootAbsolutePath (Join-Path $QueueId $shardId)

        $shardManifest = New-ShardManifest -Manifest $manifest -Targets $shardTargets
        $shardManifestJson = $shardManifest | ConvertTo-Json -Depth 100
        $shardManifestHash = Get-FileSha256OrPlanned -Path $shardManifestPath -Json $shardManifestJson

        $shardConfig = New-ShardConfig `
            -ShardManifestPath $shardManifestPath `
            -ShardManifestHash $shardManifestHash `
            -Targets $shardTargets `
            -Headers $headers `
            -ShardId $shardId `
            -ShardIndex $shardNumber `
            -ShardCount $shardCount `
            -ShardScriptPath $shardScriptPath
        $shardConfigJson = $shardConfig | ConvertTo-Json -Depth 100
        $launchCommand = New-LaunchCommand -ConfigPath $shardConfigPath -ShardScriptPath $shardScriptPath -ShardRunOutputRoot $shardRunOutputRoot

        $status = "pending"
        $launchReportPath = $null
        $exitCode = $null
        if ($existingByShard.ContainsKey($shardId)) {
            $prior = $existingByShard[$shardId]
            $status = "$($prior.status)"
            if ($null -ne $prior.launch_report_path) {
                $launchReportPath = "$($prior.launch_report_path)"
            }
            if ($null -ne $prior.exit_code) {
                $exitCode = [int]$prior.exit_code
            }
            if ($status -ne "completed" -and (Test-LaunchReportComplete -ReportPath $launchReportPath)) {
                $status = "completed"
                $exitCode = 0
            }
        }

        $plannedShards += [ordered]@{
            shard_id = $shardId
            shard_index = $shardNumber
            target_start_index = $start
            target_count = $count
            status = $status
            manifest_path = $shardManifestPath
            config_path = $shardConfigPath
            tl_path = $shardScriptPath
            run_output_root = $shardRunOutputRoot
            launch_report_path = $launchReportPath
            exit_code = $exitCode
            command = $launchCommand
            _manifest_json = $shardManifestJson
            _config_json = $shardConfigJson
        }
    }

    $queueStatus = if ($DryRun) { "dry_run" } elseif ($Execute) { "ready_to_execute" } else { "planned" }
    $stateShards = @()
    foreach ($shard in $plannedShards) {
        $stateShards += [ordered]@{
            shard_id = $shard.shard_id
            shard_index = $shard.shard_index
            target_start_index = $shard.target_start_index
            target_count = $shard.target_count
            status = $shard.status
            manifest_path = $shard.manifest_path
            config_path = $shard.config_path
            tl_path = $shard.tl_path
            run_output_root = $shard.run_output_root
            launch_report_path = $shard.launch_report_path
            exit_code = $shard.exit_code
            command = $shard.command
        }
    }

    $state = [ordered]@{
        schema_version = "tallow.queue.state.v1"
        queue_id = $QueueId
        status = $queueStatus
        dry_run = [bool]$DryRun
        execute = [bool]$Execute
        resume = [bool]$Resume
        manifest_path = $manifestAbsolutePath
        manifest_sha256 = $manifestHash
        queue_root = $queueHome
        state_path = $stateAbsolutePath
        stop_file = $stopFileAbsolutePath
        shard_size = $ShardSize
        shard_count = $shardCount
        target_count = $targets.Count
        workers = $Workers
        connections = $Connections
        connections_per_worker = $connectionsPerWorker
        script_path = $scriptAbsolutePath
        launcher_path = $launcherAbsolutePath
        inject_script_path = $injectAbsolutePath
        binary_path = $binaryAbsolutePath
        run_output_root = $runOutputRootAbsolutePath
        commands_path = $commandsPath
        shards = $stateShards
    }

    if ($DryRun) {
        $summary = [ordered]@{
            schema_version = "tallow.queue.dispatcher.dry_run.v1"
            queue_id = $QueueId
            manifest_path = $manifestAbsolutePath
            manifest_sha256 = $manifestHash
            queue_root = $queueHome
            state_path = $stateAbsolutePath
            stop_file = $stopFileAbsolutePath
            shard_size = $ShardSize
            shard_count = $shardCount
            target_count = $targets.Count
            workers = $Workers
            connections = $Connections
            execute = [bool]$Execute
            resume = [bool]$Resume
            shards = $stateShards
        }

        $summary | ConvertTo-Json -Depth 100
        exit 0
    }

    foreach ($dir in @($queueHome, $shardManifestRoot, $configRoot, $tlRoot, (Split-Path -Path $commandsPath -Parent))) {
        if (-not (Test-Path -LiteralPath $dir)) {
            New-Item -ItemType Directory -Path $dir -Force | Out-Null
        }
    }

    foreach ($shard in $plannedShards) {
        Write-Utf8NoBomFile -Path $shard.manifest_path -Value $shard._manifest_json
        Write-Utf8NoBomFile -Path $shard.config_path -Value $shard._config_json
    }

    $commands = @(
        "# Generated by scripts/queue_dispatcher.ps1",
        "# QueueId: $QueueId"
    )
    foreach ($shard in $plannedShards) {
        $commands += $shard.command
    }
    Write-Utf8NoBomFile -Path $commandsPath -Value ($commands -join [Environment]::NewLine)

    Write-State -State $state

    if ($Execute) {
        for ($i = 0; $i -lt $state.shards.Count; $i++) {
            if (Test-Path -LiteralPath $stopFileAbsolutePath) {
                $state.status = "stopped"
                for ($j = $i; $j -lt $state.shards.Count; $j++) {
                    if ($state.shards[$j].status -eq "pending") {
                        $state.shards[$j].status = "deferred"
                    }
                }
                Write-State -State $state
                Write-Warning "Stop file found; dispatcher stopped before shard $($state.shards[$i].shard_id): $stopFileAbsolutePath"
                exit 3
            }

            $shard = $state.shards[$i]
            if ($Resume -and $shard.status -eq "completed") {
                continue
            }

            $shard.status = "running"
            $shard.exit_code = $null
            Write-State -State $state

            Write-Host "[queue_dispatcher] Launching $($shard.shard_id) targets=$($shard.target_count)"
            Invoke-Expression $shard.command
            $launcherExit = $LASTEXITCODE
            $latestReport = Find-LatestLaunchReport -Root $shard.run_output_root

            $shard.exit_code = $launcherExit
            $shard.launch_report_path = $latestReport
            if ($launcherExit -eq 0 -and (Test-LaunchReportComplete -ReportPath $latestReport)) {
                $shard.status = "completed"
            }
            else {
                $shard.status = "failed"
                $state.status = "failed"
                Write-State -State $state
                exit 1
            }

            Write-State -State $state
        }

        if ($state.status -ne "failed" -and $state.status -ne "stopped") {
            $state.status = "completed"
            Write-State -State $state
        }
    }

    $completed = @($state.shards | Where-Object { $_.status -eq "completed" }).Count
    $pending = @($state.shards | Where-Object { $_.status -eq "pending" }).Count
    $deferred = @($state.shards | Where-Object { $_.status -eq "deferred" }).Count
    $failed = @($state.shards | Where-Object { $_.status -eq "failed" }).Count

    [ordered]@{
        schema_version = "tallow.queue.dispatcher.result.v1"
        queue_id = $QueueId
        status = $state.status
        queue_root = $queueHome
        state_path = $stateAbsolutePath
        commands_path = $commandsPath
        stop_file = $stopFileAbsolutePath
        shard_count = $shardCount
        target_count = $targets.Count
        completed = $completed
        pending = $pending
        deferred = $deferred
        failed = $failed
    } | ConvertTo-Json -Depth 100

    exit 0
}
catch {
    Write-Error $_.Exception.Message
    exit 1
}
