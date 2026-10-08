[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [Alias("InputPath")]
    [string]$LaunchPath,
    [string]$OutputDirectory = "",
    [string]$OutputJsonPath = "",
    [string]$OutputCsvPath = "",
    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Info {
    param([string]$Message)
    Write-Host "[INFO] $Message"
}

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [Parameter(Mandatory = $true)][string]$BaseDir,
        [switch]$MustExist
    )

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        $PathValue
    }
    else {
        Join-Path -Path $BaseDir -ChildPath $PathValue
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
    param([Parameter(Mandatory = $true)][string]$PathValue)
    if (-not (Test-Path -LiteralPath $PathValue -PathType Container)) {
        New-Item -ItemType Directory -Path $PathValue -Force | Out-Null
    }
}

function Parse-JsonFile {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    $raw = Get-Content -LiteralPath $PathValue -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        throw "JSON file is empty: $PathValue"
    }
    try {
        return $raw | ConvertFrom-Json
    }
    catch {
        throw "Invalid JSON in '$PathValue': $($_.Exception.Message)"
    }
}

function Normalize-Domain {
    param([string]$Domain)

    if ([string]::IsNullOrWhiteSpace($Domain)) {
        return ""
    }

    $d = $Domain.Trim().ToLowerInvariant().TrimEnd('.')
    if ($d.StartsWith("www.")) {
        $d = $d.Substring(4)
    }
    return $d
}

function Get-RootDomain {
    param([string]$HostName)

    $hostNorm = Normalize-Domain -Domain $HostName
    if ([string]::IsNullOrWhiteSpace($hostNorm)) {
        return ""
    }

    if ($hostNorm -match '^\d{1,3}(\.\d{1,3}){3}$') {
        return $hostNorm
    }
    if ($hostNorm.Contains(':')) {
        return $hostNorm
    }

    $parts = @($hostNorm.Split('.') | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    if ($parts.Count -le 2) {
        return $hostNorm
    }

    $last2 = ($parts[($parts.Count - 2)..($parts.Count - 1)] -join '.')
    $multiLevelTlds = @(
        'co.uk', 'org.uk', 'gov.uk', 'ac.uk',
        'com.au', 'net.au', 'org.au',
        'co.jp', 'co.nz', 'com.br', 'com.mx', 'com.tr'
    )
    if ($multiLevelTlds -contains $last2 -and $parts.Count -ge 3) {
        return ($parts[($parts.Count - 3)..($parts.Count - 1)] -join '.')
    }

    return $last2
}

function Domain-FromUrl {
    param([string]$Url)

    if ([string]::IsNullOrWhiteSpace($Url)) {
        return ""
    }

    try {
        $uri = [Uri]$Url
        return Get-RootDomain -HostName $uri.Host
    }
    catch {
        return ""
    }
}

function To-BoolLike {
    param($Value)

    if ($null -eq $Value) {
        return $false
    }

    $text = "$Value".Trim().ToLowerInvariant()
    return @("1", "true", "yes", "y") -contains $text
}

function To-IntOrNull {
    param($Value)

    if ($null -eq $Value) {
        return $null
    }
    try {
        return [int]$Value
    }
    catch {
        return $null
    }
}

function Get-FirstFilePath {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [Parameter(Mandatory = $true)][string]$Filter
    )

    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        return $null
    }

    $matches = @(Get-ChildItem -LiteralPath $Directory -Filter $Filter -File -ErrorAction SilentlyContinue | Sort-Object Name)
    if ($matches.Count -eq 0) {
        return $null
    }
    return $matches[0].FullName
}

function New-DomainStatsRecord {
    param([Parameter(Mandatory = $true)][string]$Domain)

    return [ordered]@{
        domain = $Domain
        attempts_total = 0
        success_count = 0
        fail_count = 0
        unresolved_count = 0
        status_counts = @{}
    }
}

function Ensure-DomainStats {
    param(
        [Parameter(Mandatory = $true)][hashtable]$StatsByDomain,
        [Parameter(Mandatory = $true)][string]$Domain
    )

    if (-not $StatsByDomain.ContainsKey($Domain)) {
        $StatsByDomain[$Domain] = New-DomainStatsRecord -Domain $Domain
    }
}

function Increment-StatusCount {
    param(
        [Parameter(Mandatory = $true)][hashtable]$StatusCounts,
        [Parameter(Mandatory = $true)][string]$StatusKey
    )

    if ($StatusCounts.ContainsKey($StatusKey)) {
        $StatusCounts[$StatusKey] = [int]$StatusCounts[$StatusKey] + 1
    }
    else {
        $StatusCounts[$StatusKey] = 1
    }
}

function Read-KeyValueSummary {
    param([Parameter(Mandatory = $true)][string]$SummaryPath)

    $out = @{}
    if (-not (Test-Path -LiteralPath $SummaryPath -PathType Leaf)) {
        return $out
    }

    $lines = Get-Content -LiteralPath $SummaryPath -ErrorAction Stop
    foreach ($line in $lines) {
        if ($line -match '^\s*([^=]+)=(.*)\s*$') {
            $key = $Matches[1].Trim()
            $value = $Matches[2].Trim()
            $out[$key] = $value
        }
    }
    return $out
}

function Get-RunDirectoriesFromLaunchReport {
    param([Parameter(Mandatory = $true)]$LaunchReportObject)

    $runDirs = New-Object System.Collections.Generic.List[string]
    $runs = @()

    if ($LaunchReportObject -is [System.Array]) {
        $runs = @($LaunchReportObject)
    }
    elseif ($null -ne $LaunchReportObject.runs) {
        $runs = @($LaunchReportObject.runs)
    }

    foreach ($run in $runs) {
        if ($null -eq $run) {
            continue
        }
        if ($run.PSObject.Properties.Name -contains 'run_dir') {
            $runDir = "$($run.run_dir)".Trim()
            if (-not [string]::IsNullOrWhiteSpace($runDir) -and (Test-Path -LiteralPath $runDir -PathType Container)) {
                $runDirs.Add((Resolve-Path -LiteralPath $runDir).Path)
            }
        }
    }

    return @($runDirs | Sort-Object -Unique)
}

function Get-RunDirectoriesFromLaunchRoot {
    param([Parameter(Mandatory = $true)][string]$LaunchRoot)

    $runDirs = @(Get-ChildItem -LiteralPath $LaunchRoot -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^run_[0-9]+$' } |
        Sort-Object Name |
        Select-Object -ExpandProperty FullName)
    return $runDirs
}

function Resolve-LaunchContext {
    param([Parameter(Mandatory = $true)][string]$ResolvedLaunchPath)

    $item = Get-Item -LiteralPath $ResolvedLaunchPath -ErrorAction Stop
    $launchReportPath = $null
    $launchRoot = $null

    if ($item.PSIsContainer) {
        $launchRoot = $item.FullName
        $candidate = Join-Path -Path $launchRoot -ChildPath 'launch_report.json'
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            $launchReportPath = $candidate
        }
    }
    else {
        if ($item.Name -ieq 'launch_report.json') {
            $launchReportPath = $item.FullName
            $launchRoot = $item.Directory.FullName
        }
        else {
            throw "LaunchPath must be a launch directory or launch_report.json: $ResolvedLaunchPath"
        }
    }

    $runDirs = @()
    $launchReport = $null
    if ($null -ne $launchReportPath) {
        $launchReport = Parse-JsonFile -PathValue $launchReportPath
        $runDirs = @(Get-RunDirectoriesFromLaunchReport -LaunchReportObject $launchReport)
    }

    if ($runDirs.Count -eq 0) {
        $runDirs = @(Get-RunDirectoriesFromLaunchRoot -LaunchRoot $launchRoot)
    }

    if ($runDirs.Count -eq 0) {
        $csvCandidate = Get-FirstFilePath -Directory $launchRoot -Filter '*.csv'
        if ($null -ne $csvCandidate) {
            $runDirs = @($launchRoot)
        }
    }

    if ($runDirs.Count -eq 0) {
        throw "No run directories found in launch path: $launchRoot"
    }

    return [pscustomobject]@{
        launch_root = $launchRoot
        launch_report_path = $launchReportPath
        run_dirs = $runDirs
    }
}

function Convert-StatusKeyForSort {
    param([string]$StatusKey)
    $parsed = To-IntOrNull $StatusKey
    if ($null -eq $parsed) {
        return [pscustomobject]@{
            sort_group = 1
            sort_num = [int]::MaxValue
            sort_text = $StatusKey
            key = $StatusKey
        }
    }
    return [pscustomobject]@{
        sort_group = 0
        sort_num = $parsed
        sort_text = ""
        key = "$parsed"
    }
}

$repoRoot = Resolve-AbsolutePath -PathValue '..' -BaseDir $PSScriptRoot -MustExist
$resolvedLaunchPath = Resolve-AbsolutePath -PathValue $LaunchPath -BaseDir $repoRoot -MustExist
$context = Resolve-LaunchContext -ResolvedLaunchPath $resolvedLaunchPath

$launchRoot = $context.launch_root
$runDirs = @($context.run_dirs | Sort-Object)
$resolvedOutputDir = if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $launchRoot
}
else {
    Resolve-AbsolutePath -PathValue $OutputDirectory -BaseDir $repoRoot
}

$resolvedOutputJsonPath = if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    Join-Path -Path $resolvedOutputDir -ChildPath 'domain_dashboard.json'
}
else {
    Resolve-AbsolutePath -PathValue $OutputJsonPath -BaseDir $repoRoot
}

$resolvedOutputCsvPath = if ([string]::IsNullOrWhiteSpace($OutputCsvPath)) {
    Join-Path -Path $resolvedOutputDir -ChildPath 'domain_dashboard.csv'
}
else {
    Resolve-AbsolutePath -PathValue $OutputCsvPath -BaseDir $repoRoot
}

$statsByDomain = @{}
$runSummaries = New-Object System.Collections.Generic.List[object]
$rowsTotal = 0
$runsProcessed = 0

foreach ($runDir in $runDirs) {
    $runName = Split-Path -Path $runDir -Leaf
    $csvPath = Get-FirstFilePath -Directory $runDir -Filter '*.csv'
    $summaryPath = Get-FirstFilePath -Directory $runDir -Filter '*summary*.txt'
    $rowsInRun = 0
    $unresolvedInRun = 0

    if ($null -ne $csvPath) {
        $rows = Import-Csv -LiteralPath $csvPath
        foreach ($row in $rows) {
            $domain = Domain-FromUrl -Url "$($row.url)"
            if ([string]::IsNullOrWhiteSpace($domain)) {
                $domain = "unknown"
            }

            Ensure-DomainStats -StatsByDomain $statsByDomain -Domain $domain
            $record = $statsByDomain[$domain]
            $record.attempts_total = [int]$record.attempts_total + 1
            $rowsInRun += 1

            if (To-BoolLike -Value $row.is_json) {
                $record.success_count = [int]$record.success_count + 1
            }
            else {
                $record.fail_count = [int]$record.fail_count + 1
            }

            $statusNumber = To-IntOrNull $row.status
            $statusKey = if ($null -eq $statusNumber) { "unknown" } else { "$statusNumber" }
            Increment-StatusCount -StatusCounts $record.status_counts -StatusKey $statusKey
        }
    }

    if ($null -ne $summaryPath) {
        $summaryMap = Read-KeyValueSummary -SummaryPath $summaryPath
        if ($summaryMap.ContainsKey('unresolved_urls')) {
            $parts = @("$($summaryMap['unresolved_urls'])".Split('|'))
            foreach ($part in $parts) {
                $trimmed = $part.Trim()
                if ([string]::IsNullOrWhiteSpace($trimmed)) {
                    continue
                }
                $domain = Domain-FromUrl -Url $trimmed
                if ([string]::IsNullOrWhiteSpace($domain)) {
                    $domain = "unknown"
                }
                Ensure-DomainStats -StatsByDomain $statsByDomain -Domain $domain
                $record = $statsByDomain[$domain]
                $record.unresolved_count = [int]$record.unresolved_count + 1
                $unresolvedInRun += 1
            }
        }
    }

    $runSummaries.Add([pscustomobject]@{
        run_id = $runName
        run_dir = $runDir
        csv_path = $csvPath
        summary_path = $summaryPath
        rows_processed = $rowsInRun
        unresolved_items = $unresolvedInRun
    }) | Out-Null

    $rowsTotal += $rowsInRun
    $runsProcessed += 1
}

$domains = @()
foreach ($domainKey in @($statsByDomain.Keys | Sort-Object)) {
    $record = $statsByDomain[$domainKey]
    $attemptsTotal = [int]$record.attempts_total
    $successCount = [int]$record.success_count
    $failCount = [int]$record.fail_count
    $unresolvedCount = [int]$record.unresolved_count

    $successRate = if ($attemptsTotal -gt 0) {
        [math]::Round(($successCount / [double]$attemptsTotal), 6)
    }
    else {
        $null
    }

    $statusKeys = @($record.status_counts.Keys | ForEach-Object { Convert-StatusKeyForSort -StatusKey $_ } |
        Sort-Object sort_group, sort_num, sort_text)
    $statusOrdered = [ordered]@{}
    foreach ($statusKeyEntry in $statusKeys) {
        $key = $statusKeyEntry.key
        $statusOrdered[$key] = [int]$record.status_counts[$key]
    }

    $domains += [pscustomobject]@{
        domain = $domainKey
        attempts_total = $attemptsTotal
        success_count = $successCount
        fail_count = $failCount
        unresolved_count = $unresolvedCount
        success_rate = $successRate
        status_distribution = $statusOrdered
        status_distribution_json = ($statusOrdered | ConvertTo-Json -Compress)
    }
}

$runsArray = @($runSummaries | ForEach-Object { $_ })
$domainsArray = @($domains | ForEach-Object { $_ })

$summary = [ordered]@{}
$summary.schema_version = 'tallow.domain.dashboard.v1'
$summary.generated_at_utc = (Get-Date).ToUniversalTime().ToString('o')
$summary.launch_root = $launchRoot
$summary.launch_report_path = $context.launch_report_path
$summary.runs_total = $runDirs.Count
$summary.runs_processed = $runsProcessed
$summary.rows_total = $rowsTotal
$summary.domains_total = $domainsArray.Count
$summary.outputs = [ordered]@{
    json_path = $resolvedOutputJsonPath
    csv_path = $resolvedOutputCsvPath
}
$summary.runs = $runsArray
$summary.domains = $domainsArray

$csvRows = @()
foreach ($entry in $domains) {
    $csvRows += [pscustomobject]@{
        domain = $entry.domain
        attempts_total = $entry.attempts_total
        success_count = $entry.success_count
        fail_count = $entry.fail_count
        unresolved_count = $entry.unresolved_count
        success_rate = $entry.success_rate
        status_distribution_json = $entry.status_distribution_json
    }
}

if ($DryRun) {
    $preview = [ordered]@{
        mode = 'dry_run'
        launch_root = $launchRoot
        runs_discovered = $runDirs.Count
        rows_total = $rowsTotal
        domains_total = $domains.Count
        output_json_path = $resolvedOutputJsonPath
        output_csv_path = $resolvedOutputCsvPath
    }
    $preview | ConvertTo-Json -Depth 8 | Write-Output
    exit 0
}

Ensure-Directory -PathValue (Split-Path -Path $resolvedOutputJsonPath -Parent)
Ensure-Directory -PathValue (Split-Path -Path $resolvedOutputCsvPath -Parent)

$summary | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $resolvedOutputJsonPath -Encoding UTF8
$csvRows | Export-Csv -LiteralPath $resolvedOutputCsvPath -NoTypeInformation -Encoding UTF8

Write-Info "Domain dashboard JSON: $resolvedOutputJsonPath"
Write-Info "Domain dashboard CSV:  $resolvedOutputCsvPath"
Write-Output ($summary | ConvertTo-Json -Depth 8)
exit 0
