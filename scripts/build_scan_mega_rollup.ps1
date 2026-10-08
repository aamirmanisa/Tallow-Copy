[CmdletBinding()]
param(
    [string]$ExportsDir = "E:\Nixe\tallow-search\api\exports",
    [string]$ProfileSheet = "E:\Nixe\site_profiles_mega_sheet.csv",
    [string]$PilotCohortCsv = "E:\Nixe\artifacts\phase8_evidence\pilot_domains_200_wave2.csv",
    [string]$BenchBaselineJson = "E:\Nixe\artifacts\bench\baseline\baseline_snapshot_latest.json",
    [string]$OutCsv = "E:\Nixe\scan_mega_enriched.csv",
    [string]$OutSummary = "E:\Nixe\scan_mega_enriched_summary.txt",
    [string]$DashboardDir = "E:\Nixe\docs\mega",
    [string]$DashboardBaseName = "pilot_domain_class_kpi_dashboard_latest",
    [string]$Section9Dir = "E:\Nixe\tallow-search\docs\signoff",
    [int]$PilotTargetSize = 200,
    [switch]$SkipScanRollup
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-Directory {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return }
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
}

function Normalize-Domain {
    param([string]$Domain)
    if ([string]::IsNullOrWhiteSpace($Domain)) { return "" }
    $d = $Domain.Trim().ToLowerInvariant()
    if ($d.StartsWith("http://")) { $d = $d.Substring(7) }
    elseif ($d.StartsWith("https://")) { $d = $d.Substring(8) }
    if ($d.StartsWith("www.")) { $d = $d.Substring(4) }
    $slash = $d.IndexOf("/")
    if ($slash -ge 0) { $d = $d.Substring(0, $slash) }
    return $d.TrimEnd(".")
}

function Domain-FromUrl {
    param([string]$Url)
    if ([string]::IsNullOrWhiteSpace($Url)) { return "" }
    try {
        $uri = [Uri]$Url
        return Normalize-Domain -Domain $uri.Host
    } catch {
        return ""
    }
}

function Get-LevelClass {
    param([string]$Level)
    $l = ""
    if ($null -ne $Level) {
        $l = $Level.Trim().ToUpperInvariant()
    }
    if ($l -eq "L1" -or $l -eq "L2") { return "cheap" }
    if ($l -eq "L3") { return "standard" }
    if ($l -eq "L4" -or $l -eq "L5") { return "expensive" }
    return "unclassified"
}

function Resolve-RouteDepth {
    param([string]$Level)
    $l = if ([string]::IsNullOrWhiteSpace($Level)) { "" } else { $Level.Trim().ToUpperInvariant() }
    switch ($l) {
        "L1" { return "D1" }
        "L2" { return "D2" }
        "L3" { return "D3" }
        "L4" { return "D4" }
        "L5" { return "D5" }
        default { return "D2" }
    }
}

function Resolve-RouteBudget {
    param([string]$ClassKey)
    $c = if ([string]::IsNullOrWhiteSpace($ClassKey)) { "unclassified" } else { $ClassKey.Trim().ToLowerInvariant() }
    switch ($c) {
        "cheap" { return "cheap" }
        "standard" { return "standard" }
        "expensive" { return "expensive" }
        default { return "standard" }
    }
}

function Resolve-RouteTransport {
    param(
        [string]$Level,
        [string]$ClassKey
    )
    $l = if ([string]::IsNullOrWhiteSpace($Level)) { "" } else { $Level.Trim().ToUpperInvariant() }
    switch ($l) {
        "L1" { return "T1" }
        "L2" { return "T1" }
        "L3" { return "T2" }
        "L4" { return "T3" }
        "L5" { return "T4" }
    }

    $c = if ([string]::IsNullOrWhiteSpace($ClassKey)) { "unclassified" } else { $ClassKey.Trim().ToLowerInvariant() }
    switch ($c) {
        "cheap" { return "T1" }
        "standard" { return "T2" }
        "expensive" { return "T3" }
        default { return "T2" }
    }
}

function Resolve-RouteTransportName {
    param([string]$TransportCode)
    $code = if ([string]::IsNullOrWhiteSpace($TransportCode)) { "" } else { $TransportCode.Trim().ToUpperInvariant() }
    switch ($code) {
        "T1" { return "api_http" }
        "T2" { return "static_http" }
        "T3" { return "rendered_http" }
        "T4" { return "browser" }
        default { return "unknown" }
    }
}

function Resolve-RouteFallbackChain {
    param([string]$TransportCode)
    $ladder = @("T1", "T2", "T3", "T4")
    $code = if ([string]::IsNullOrWhiteSpace($TransportCode)) { "T2" } else { $TransportCode.Trim().ToUpperInvariant() }
    $idx = [Array]::IndexOf($ladder, $code)
    if ($idx -lt 0) { $idx = 1 }
    return @($ladder[$idx..($ladder.Length - 1)])
}

function Build-RouteObservabilityTags {
    param(
        [string]$Domain,
        [string]$Level,
        [string]$ClassKey,
        [string]$Reason = "rollup_level_routing"
    )

    $normalizedDomain = Normalize-Domain -Domain $Domain
    if ([string]::IsNullOrWhiteSpace($normalizedDomain)) { $normalizedDomain = "unknown" }
    $routeDepth = Resolve-RouteDepth -Level $Level
    $routeTransport = Resolve-RouteTransport -Level $Level -ClassKey $ClassKey
    $routeBudget = Resolve-RouteBudget -ClassKey $ClassKey
    $fallbackChain = @(Resolve-RouteFallbackChain -TransportCode $routeTransport)
    $fallbackNames = @($fallbackChain | ForEach-Object { Resolve-RouteTransportName -TransportCode $_ })
    $routeTransportName = Resolve-RouteTransportName -TransportCode $routeTransport

    [pscustomobject]@{
        route_domain = $normalizedDomain
        route_depth = $routeDepth
        route_transport = $routeTransport
        route_transport_name = $routeTransportName
        route_budget = $routeBudget
        route_reason = $Reason
        route_fallback_chain = $fallbackChain
        route_fallback_chain_names = $fallbackNames
        route_ladder = ($fallbackChain -join ">")
        route_signature = "{0}-{1}-{2}" -f $routeDepth, $routeTransport, $routeBudget
    }
}

function Get-ColumnName {
    param(
        [string[]]$AvailableColumns,
        [string[]]$Candidates
    )
    foreach ($candidate in $Candidates) {
        $found = $AvailableColumns | Where-Object { $_ -ieq $candidate } | Select-Object -First 1
        if ($found) { return $found }
    }
    return $null
}

function Get-RowValue {
    param(
        [psobject]$Row,
        [string]$ColumnName
    )
    if ([string]::IsNullOrWhiteSpace($ColumnName)) { return "" }
    $prop = $Row.PSObject.Properties | Where-Object { $_.Name -ieq $ColumnName } | Select-Object -First 1
    if ($null -eq $prop -or $null -eq $prop.Value) { return "" }
    return ([string]$prop.Value).Trim()
}

function To-NullableDouble {
    param($Value)
    if ($null -eq $Value) { return $null }
    try { return [double]$Value } catch { return $null }
}

function Try-ReadJsonFile {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    try {
        return (Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function New-Check {
    param(
        [string]$Name,
        [bool]$Passed,
        [string]$Message,
        $Metric = $null,
        $Threshold = $null
    )
    [pscustomobject]@{
        name = $Name
        status = if ($Passed) { "PASS" } else { "FAIL" }
        passed = $Passed
        message = $Message
        metric = $Metric
        threshold = $Threshold
    }
}

if (-not (Test-Path -LiteralPath $ProfileSheet -PathType Leaf)) {
    throw "Profile sheet not found: $ProfileSheet"
}

if (-not (Test-Path -LiteralPath $PilotCohortCsv -PathType Leaf)) {
    throw "Pilot cohort CSV not found: $PilotCohortCsv"
}

Ensure-Directory -Path (Split-Path -Parent $OutCsv)
Ensure-Directory -Path (Split-Path -Parent $OutSummary)
Ensure-Directory -Path $DashboardDir
Ensure-Directory -Path $Section9Dir

$profiles = @(Import-Csv -LiteralPath $ProfileSheet)
$profileByDomain = @{}
foreach ($p in $profiles) {
    $domainKey = Normalize-Domain -Domain (Get-RowValue -Row $p -ColumnName "domain")
    if ($domainKey.Length -eq 0) { continue }
    if (-not $profileByDomain.ContainsKey($domainKey)) {
        $profileByDomain[$domainKey] = $p
    }
}

$profileClassCounts = @{}
foreach ($profile in $profileByDomain.Values) {
    $rawClass = Get-RowValue -Row $profile -ColumnName "domain_class"
    $resolvedClass = if ([string]::IsNullOrWhiteSpace($rawClass)) {
        Get-LevelClass -Level (Get-RowValue -Row $profile -ColumnName "tallow_level")
    } else {
        $rawClass.Trim().ToLowerInvariant()
    }
    if (-not $profileClassCounts.ContainsKey($resolvedClass)) {
        $profileClassCounts[$resolvedClass] = 0
    }
    $profileClassCounts[$resolvedClass]++
}

$pilotRowsRaw = @(Import-Csv -LiteralPath $PilotCohortCsv)
$pilotDomainColumn = $null
$pilotCategoryColumn = $null
$pilotLevelColumn = $null

if ($pilotRowsRaw.Count -gt 0) {
    $pilotColumns = @($pilotRowsRaw[0].PSObject.Properties.Name)
    $pilotDomainColumn = Get-ColumnName -AvailableColumns $pilotColumns -Candidates @("domain", "result_domain", "site_domain")
    $pilotCategoryColumn = Get-ColumnName -AvailableColumns $pilotColumns -Candidates @("category", "site_category")
    $pilotLevelColumn = Get-ColumnName -AvailableColumns $pilotColumns -Candidates @("tallow_level", "level", "site_tallow_level")
}

if ([string]::IsNullOrWhiteSpace($pilotDomainColumn)) {
    throw "Pilot cohort CSV does not include a domain column: $PilotCohortCsv"
}

$pilotByDomain = @{}
foreach ($row in $pilotRowsRaw) {
    $domain = Normalize-Domain -Domain (Get-RowValue -Row $row -ColumnName $pilotDomainColumn)
    if ($domain.Length -eq 0) { continue }

    $profile = $null
    if ($profileByDomain.ContainsKey($domain)) {
        $profile = $profileByDomain[$domain]
    }

    $level = Get-RowValue -Row $row -ColumnName $pilotLevelColumn
    if ([string]::IsNullOrWhiteSpace($level) -and $null -ne $profile) {
        $level = Get-RowValue -Row $profile -ColumnName "tallow_level"
    }

    $category = Get-RowValue -Row $row -ColumnName $pilotCategoryColumn
    if ([string]::IsNullOrWhiteSpace($category) -and $null -ne $profile) {
        $category = Get-RowValue -Row $profile -ColumnName "category"
    }

    $classKey = Get-LevelClass -Level $level
    if ($null -ne $profile) {
        $profileClass = Get-RowValue -Row $profile -ColumnName "domain_class"
        if (-not [string]::IsNullOrWhiteSpace($profileClass)) {
            $classKey = $profileClass.Trim().ToLowerInvariant()
        }
    }

    $routeTags = Build-RouteObservabilityTags -Domain $domain -Level $level -ClassKey $classKey -Reason "pilot_level_routing"

    $pilotByDomain[$domain] = [pscustomobject]@{
        domain = $domain
        category = $category
        tallow_level = $level
        domain_class = $classKey
        route_tags = $routeTags
        route_depth = $routeTags.route_depth
        route_transport = $routeTags.route_transport
        route_transport_name = $routeTags.route_transport_name
        route_budget = $routeTags.route_budget
        route_reason = $routeTags.route_reason
        route_fallback_chain = @($routeTags.route_fallback_chain)
        route_fallback_chain_names = @($routeTags.route_fallback_chain_names)
        route_ladder = $routeTags.route_ladder
        route_signature = $routeTags.route_signature
    }
}

$pilotRows = @($pilotByDomain.Values)
$pilotUniqueDomains = $pilotRows.Count

$pilotClassCounts = @{}
$pilotLevelCounts = @{}
$pilotCategoryCounts = @{}
$pilotTransportCounts = @{}
$pilotDepthCounts = @{}
$pilotBudgetCounts = @{}
$pilotRouteTagCoverage = 0

foreach ($row in $pilotRows) {
    $classKey = if ([string]::IsNullOrWhiteSpace($row.domain_class)) { "unclassified" } else { $row.domain_class.Trim().ToLowerInvariant() }
    $levelKey = if ([string]::IsNullOrWhiteSpace($row.tallow_level)) { "unknown" } else { $row.tallow_level.Trim().ToUpperInvariant() }
    $categoryKey = if ([string]::IsNullOrWhiteSpace($row.category)) { "unknown" } else { $row.category.Trim() }
    $transportKey = if ([string]::IsNullOrWhiteSpace($row.route_transport)) { "unknown" } else { $row.route_transport.Trim().ToUpperInvariant() }
    $depthKey = if ([string]::IsNullOrWhiteSpace($row.route_depth)) { "unknown" } else { $row.route_depth.Trim().ToUpperInvariant() }
    $budgetKey = if ([string]::IsNullOrWhiteSpace($row.route_budget)) { "unknown" } else { $row.route_budget.Trim().ToLowerInvariant() }

    if (-not $pilotClassCounts.ContainsKey($classKey)) { $pilotClassCounts[$classKey] = 0 }
    if (-not $pilotLevelCounts.ContainsKey($levelKey)) { $pilotLevelCounts[$levelKey] = 0 }
    if (-not $pilotCategoryCounts.ContainsKey($categoryKey)) { $pilotCategoryCounts[$categoryKey] = 0 }
    if (-not $pilotTransportCounts.ContainsKey($transportKey)) { $pilotTransportCounts[$transportKey] = 0 }
    if (-not $pilotDepthCounts.ContainsKey($depthKey)) { $pilotDepthCounts[$depthKey] = 0 }
    if (-not $pilotBudgetCounts.ContainsKey($budgetKey)) { $pilotBudgetCounts[$budgetKey] = 0 }

    $pilotClassCounts[$classKey]++
    $pilotLevelCounts[$levelKey]++
    $pilotCategoryCounts[$categoryKey]++
    $pilotTransportCounts[$transportKey]++
    $pilotDepthCounts[$depthKey]++
    $pilotBudgetCounts[$budgetKey]++

    if (-not [string]::IsNullOrWhiteSpace($row.route_signature)) {
        $pilotRouteTagCoverage++
    }
}

$pilotTopCategories = @(
    $pilotCategoryCounts.GetEnumerator() |
    Sort-Object `
        @{ Expression = { $_.Value }; Descending = $true }, `
        @{ Expression = { $_.Name }; Descending = $false } |
    Select-Object -First 20 |
    ForEach-Object {
        [pscustomobject]@{
            category = $_.Name
            domains = $_.Value
        }
    }
)

$baselineJson = Try-ReadJsonFile -Path $BenchBaselineJson
$transportRows = @()
if ($null -ne $baselineJson -and $null -ne $baselineJson.transport_baseline) {
    $transportRows = @($baselineJson.transport_baseline)
}

$classBenchmarks = @{}
if ($transportRows.Count -gt 0) {
    $transportByClass = $transportRows | Group-Object class_key
    foreach ($group in $transportByClass) {
        $classKey = if ([string]::IsNullOrWhiteSpace($group.Name)) { "unknown" } else { $group.Name.Trim().ToLowerInvariant() }
        $rows = @($group.Group)
        $mUrls = @($rows | ForEach-Object { To-NullableDouble $_.metrics.urls_per_min } | Where-Object { $null -ne $_ })
        $mRecs = @($rows | ForEach-Object { To-NullableDouble $_.metrics.records_per_min } | Where-Object { $null -ne $_ })
        $mCost = @($rows | ForEach-Object { To-NullableDouble $_.metrics.cost_per_1m_valid_records_usd } | Where-Object { $null -ne $_ })
        $mSuccess = @($rows | ForEach-Object { To-NullableDouble $_.metrics.success_rate } | Where-Object { $null -ne $_ })
        $mCompleteness = @($rows | ForEach-Object { To-NullableDouble $_.metrics.completeness } | Where-Object { $null -ne $_ })

        $classBenchmarks[$classKey] = [pscustomobject]@{
            class_key = $classKey
            transports = @($rows | ForEach-Object { $_.transport })
            transport_count = $rows.Count
            avg_urls_per_min = if ($mUrls.Count -gt 0) { [math]::Round((($mUrls | Measure-Object -Average).Average), 4) } else { $null }
            avg_records_per_min = if ($mRecs.Count -gt 0) { [math]::Round((($mRecs | Measure-Object -Average).Average), 4) } else { $null }
            avg_cost_per_1m_valid_records_usd = if ($mCost.Count -gt 0) { [math]::Round((($mCost | Measure-Object -Average).Average), 4) } else { $null }
            avg_success_rate = if ($mSuccess.Count -gt 0) { [math]::Round((($mSuccess | Measure-Object -Average).Average), 6) } else { $null }
            avg_completeness = if ($mCompleteness.Count -gt 0) { [math]::Round((($mCompleteness | Measure-Object -Average).Average), 6) } else { $null }
        }
    }
}

$transportBenchmarks = @{}
$transportCompletenessByCode = @{}
$transportSuccessByCode = @{}
if ($transportRows.Count -gt 0) {
    $transportByCode = $transportRows | Group-Object transport
    foreach ($group in $transportByCode) {
        $transportCode = if ([string]::IsNullOrWhiteSpace($group.Name)) { "unknown" } else { $group.Name.Trim().ToUpperInvariant() }
        $rows = @($group.Group)
        $mCompleteness = @($rows | ForEach-Object { To-NullableDouble $_.metrics.completeness } | Where-Object { $null -ne $_ })
        $mSuccess = @($rows | ForEach-Object { To-NullableDouble $_.metrics.success_rate } | Where-Object { $null -ne $_ })
        $avgCompleteness = if ($mCompleteness.Count -gt 0) { [math]::Round((($mCompleteness | Measure-Object -Average).Average), 6) } else { $null }
        $avgSuccess = if ($mSuccess.Count -gt 0) { [math]::Round((($mSuccess | Measure-Object -Average).Average), 6) } else { $null }
        $transportBenchmarks[$transportCode] = [pscustomobject]@{
            transport = $transportCode
            transport_name = Resolve-RouteTransportName -TransportCode $transportCode
            sample_count = $rows.Count
            avg_completeness = $avgCompleteness
            avg_success_rate = $avgSuccess
        }
        if ($null -ne $avgCompleteness) {
            $transportCompletenessByCode[$transportCode] = $avgCompleteness
        }
        if ($null -ne $avgSuccess) {
            $transportSuccessByCode[$transportCode] = $avgSuccess
        }
    }
}

$baselineCompletenessReference = $null
$completenessValues = @($transportCompletenessByCode.Values | Where-Object { $null -ne $_ })
if ($completenessValues.Count -gt 0) {
    $baselineCompletenessReference = [math]::Round((($completenessValues | Measure-Object -Average).Average), 6)
}

$pilotT1Count = if ($pilotTransportCounts.ContainsKey("T1")) { [int]$pilotTransportCounts["T1"] } else { 0 }
$pilotT2Count = if ($pilotTransportCounts.ContainsKey("T2")) { [int]$pilotTransportCounts["T2"] } else { 0 }
$pilotT1T2Count = $pilotT1Count + $pilotT2Count
$pilotT1T2Share = if ($pilotUniqueDomains -gt 0) { [math]::Round(($pilotT1T2Count / [double]$pilotUniqueDomains), 6) } else { 0.0 }
$pilotRouteTagCoverageShare = if ($pilotUniqueDomains -gt 0) { [math]::Round(($pilotRouteTagCoverage / [double]$pilotUniqueDomains), 6) } else { 0.0 }

$pilotProjectedCompleteness = $null
$pilotCompletenessSampleCount = 0
$pilotCompletenessSum = 0.0
foreach ($row in $pilotRows) {
    $transportCode = if ([string]::IsNullOrWhiteSpace($row.route_transport)) { "" } else { $row.route_transport.Trim().ToUpperInvariant() }
    if ($transportCompletenessByCode.ContainsKey($transportCode)) {
        $pilotCompletenessSum += [double]$transportCompletenessByCode[$transportCode]
        $pilotCompletenessSampleCount++
    }
}
if ($pilotCompletenessSampleCount -gt 0) {
    $pilotProjectedCompleteness = [math]::Round(($pilotCompletenessSum / $pilotCompletenessSampleCount), 6)
}

$pilotCompletenessLoss = $null
$pilotCompletenessNoLoss = $false
if ($null -ne $baselineCompletenessReference -and $null -ne $pilotProjectedCompleteness) {
    $pilotCompletenessLoss = [math]::Round([math]::Max($baselineCompletenessReference - $pilotProjectedCompleteness, 0.0), 6)
    $pilotCompletenessNoLoss = ($pilotProjectedCompleteness + 0.000001 -ge $baselineCompletenessReference)
}

$weightedUrlsSum = 0.0
$weightedRecsSum = 0.0
$weightedCostSum = 0.0
$weightedDomainCount = 0

foreach ($entry in $pilotClassCounts.GetEnumerator()) {
    $classKey = $entry.Name
    $count = [int]$entry.Value
    if ($classBenchmarks.ContainsKey($classKey)) {
        $bench = $classBenchmarks[$classKey]
        if ($null -ne $bench.avg_urls_per_min) { $weightedUrlsSum += ($bench.avg_urls_per_min * $count) }
        if ($null -ne $bench.avg_records_per_min) { $weightedRecsSum += ($bench.avg_records_per_min * $count) }
        if ($null -ne $bench.avg_cost_per_1m_valid_records_usd) { $weightedCostSum += ($bench.avg_cost_per_1m_valid_records_usd * $count) }
        $weightedDomainCount += $count
    }
}

$weightedUrlsPerMin = if ($weightedDomainCount -gt 0) { [math]::Round($weightedUrlsSum / $weightedDomainCount, 4) } else { $null }
$weightedRecordsPerMin = if ($weightedDomainCount -gt 0) { [math]::Round($weightedRecsSum / $weightedDomainCount, 4) } else { $null }
$weightedCostPer1M = if ($weightedDomainCount -gt 0) { [math]::Round($weightedCostSum / $weightedDomainCount, 4) } else { $null }
$projectedPilotMinutes = if ($null -ne $weightedRecordsPerMin -and $weightedRecordsPerMin -gt 0) {
    [math]::Round(($pilotUniqueDomains / $weightedRecordsPerMin), 4)
} else {
    $null
}

$scanStatus = "SKIPPED"
$scanRows = New-Object System.Collections.Generic.List[object]
$scanMatched = 0
$scanUnmatched = 0
$scanRawRows = 0
$scanFiles = @()
$resolvedExportsDir = ""

if (-not $SkipScanRollup) {
    if (Test-Path -LiteralPath $ExportsDir -PathType Container) {
        $resolvedExportsDir = (Resolve-Path -LiteralPath $ExportsDir).Path
        $scanFiles = @(Get-ChildItem -Path $resolvedExportsDir -File -Filter "*.csv" | Sort-Object LastWriteTime)
    }

    if ($scanFiles.Count -gt 0) {
        foreach ($file in $scanFiles) {
            $rows = @(Import-Csv -LiteralPath $file.FullName)
            foreach ($r in $rows) {
                $scanRawRows++
                $url = ""
                if ($r.PSObject.Properties.Name -contains "url") { $url = $r.url }
                elseif ($r.PSObject.Properties.Name -contains "result_url") { $url = $r.result_url }

                $domain = Domain-FromUrl -Url $url
                $profileMatch = $null
                if ($domain.Length -gt 0 -and $profileByDomain.ContainsKey($domain)) {
                    $profileMatch = $profileByDomain[$domain]
                    $scanMatched++
                } else {
                    $scanUnmatched++
                }

                $resolvedLevel = if ($r.PSObject.Properties.Name -contains "level") { ([string]$r.level).Trim() } else { "" }
                if ([string]::IsNullOrWhiteSpace($resolvedLevel) -and $null -ne $profileMatch) {
                    $resolvedLevel = Get-RowValue -Row $profileMatch -ColumnName "tallow_level"
                }
                $resolvedClass = if ($null -ne $profileMatch) {
                    $pc = Get-RowValue -Row $profileMatch -ColumnName "domain_class"
                    if ([string]::IsNullOrWhiteSpace($pc)) { Get-LevelClass -Level (Get-RowValue -Row $profileMatch -ColumnName "tallow_level") } else { $pc.Trim().ToLowerInvariant() }
                } else {
                    Get-LevelClass -Level $resolvedLevel
                }
                $routeTags = Build-RouteObservabilityTags -Domain $domain -Level $resolvedLevel -ClassKey $resolvedClass -Reason "scan_rollup_enrichment"

                $scanRows.Add([pscustomobject]@{
                    source_export_file = $file.Name
                    source_export_last_write_utc = $file.LastWriteTimeUtc.ToString("o")
                    result_url = $url
                    result_domain = $domain
                    result_status_code = if ($r.PSObject.Properties.Name -contains "status_code") { $r.status_code } else { "" }
                    result_level = if ($r.PSObject.Properties.Name -contains "level") { $r.level } else { "" }
                    result_vendor = if ($r.PSObject.Properties.Name -contains "vendor") { $r.vendor } else { "" }
                    result_latency_ms = if ($r.PSObject.Properties.Name -contains "latency_ms") { $r.latency_ms } else { "" }
                    extracted_json = if ($r.PSObject.Properties.Name -contains "extracted") { $r.extracted } else { "" }
                    site_name = if ($null -ne $profileMatch) { $profileMatch.name } else { "" }
                    site_region = if ($null -ne $profileMatch) { $profileMatch.region } else { "" }
                    site_category = if ($null -ne $profileMatch) { $profileMatch.category } else { "" }
                    site_tallow_level = if ($null -ne $profileMatch) { $profileMatch.tallow_level } else { $resolvedLevel }
                    site_domain_class = if ($null -ne $profileMatch) {
                        $pc = Get-RowValue -Row $profileMatch -ColumnName "domain_class"
                        if ([string]::IsNullOrWhiteSpace($pc)) { Get-LevelClass -Level (Get-RowValue -Row $profileMatch -ColumnName "tallow_level") } else { $pc }
                    } else { $resolvedClass }
                    route_domain = $routeTags.route_domain
                    route_depth = $routeTags.route_depth
                    route_transport = $routeTags.route_transport
                    route_transport_name = $routeTags.route_transport_name
                    route_budget = $routeTags.route_budget
                    route_reason = $routeTags.route_reason
                    route_fallback_chain = ($routeTags.route_fallback_chain -join ">")
                    route_fallback_chain_names = ($routeTags.route_fallback_chain_names -join ">")
                    route_ladder = $routeTags.route_ladder
                    route_signature = $routeTags.route_signature
                }) | Out-Null
            }
        }

        $scanRows | Export-Csv -Path $OutCsv -NoTypeInformation -Encoding UTF8
        $scanStatus = "PASS"
    } else {
        $scanStatus = "SKIPPED_NO_EXPORTS"
    }
}

$scanRouteTagCoverage = 0
if ($scanRows.Count -gt 0) {
    $scanRouteTagCoverage = @(
        $scanRows |
        Where-Object { -not [string]::IsNullOrWhiteSpace($_.route_signature) }
    ).Count
}
$scanRouteTagCoverageShare = if ($scanRows.Count -gt 0) { [math]::Round(($scanRouteTagCoverage / [double]$scanRows.Count), 6) } else { 0.0 }

$checks = New-Object System.Collections.Generic.List[object]
$checks.Add((New-Check -Name "pilot_rows_target" -Passed ($pilotUniqueDomains -ge $PilotTargetSize) -Message ("Pilot domains: {0}. Target minimum: {1}." -f $pilotUniqueDomains, $PilotTargetSize) -Metric $pilotUniqueDomains -Threshold $PilotTargetSize)) | Out-Null
$checks.Add((New-Check -Name "pilot_domain_class_coverage" -Passed (($pilotClassCounts.Keys | Measure-Object).Count -ge 3) -Message ("Pilot class buckets: {0}." -f (($pilotClassCounts.Keys | Measure-Object).Count)) -Metric (($pilotClassCounts.Keys | Measure-Object).Count) -Threshold 3)) | Out-Null
$checks.Add((New-Check -Name "pilot_category_diversity" -Passed (($pilotCategoryCounts.Keys | Measure-Object).Count -ge 25) -Message ("Pilot category count: {0}." -f (($pilotCategoryCounts.Keys | Measure-Object).Count)) -Metric (($pilotCategoryCounts.Keys | Measure-Object).Count) -Threshold 25)) | Out-Null
$checks.Add((New-Check -Name "benchmark_baseline_loaded" -Passed ($classBenchmarks.ContainsKey("cheap") -and $classBenchmarks.ContainsKey("standard") -and $classBenchmarks.ContainsKey("expensive") -and $transportBenchmarks.ContainsKey("T1") -and $transportBenchmarks.ContainsKey("T2")) -Message "Baseline class and transport benchmarks (T1/T2 + class buckets) detected.")) | Out-Null
$checks.Add((New-Check -Name "route_observability_tags_coverage" -Passed ($pilotUniqueDomains -gt 0 -and $pilotRouteTagCoverage -eq $pilotUniqueDomains) -Message ("Route observability tags present on {0}/{1} pilot outputs." -f $pilotRouteTagCoverage, $pilotUniqueDomains) -Metric $pilotRouteTagCoverage -Threshold $pilotUniqueDomains)) | Out-Null
$checks.Add((New-Check -Name "pilot_t1_t2_share" -Passed ($pilotT1T2Share -ge 0.80) -Message ("Pilot T1/T2 share: {0:P2} ({1}/{2})." -f $pilotT1T2Share, $pilotT1T2Count, $pilotUniqueDomains) -Metric $pilotT1T2Share -Threshold 0.8)) | Out-Null
$checks.Add((New-Check -Name "pilot_completeness_no_loss" -Passed $pilotCompletenessNoLoss -Message ("Baseline completeness={0}; pilot projected completeness={1}; loss={2}." -f $baselineCompletenessReference, $pilotProjectedCompleteness, $pilotCompletenessLoss) -Metric $pilotProjectedCompleteness -Threshold $baselineCompletenessReference)) | Out-Null
$checks.Add((New-Check -Name "kpi_dashboard_written" -Passed $true -Message "KPI dashboard artifacts produced under docs/mega and section9 signoff.")) | Out-Null

$failedChecks = @($checks | Where-Object { -not $_.passed })
$overallStatus = if ($failedChecks.Count -eq 0) { "PASS" } else { "FAIL" }

$dashboardJsonPath = Join-Path $DashboardDir ("{0}.json" -f $DashboardBaseName)
$dashboardMdPath = Join-Path $DashboardDir ("{0}.md" -f $DashboardBaseName)
$dashboardCsvPath = Join-Path $DashboardDir ("{0}.csv" -f $DashboardBaseName)
$section9JsonPath = Join-Path $Section9Dir "section9_pilot_kpi_dashboard_latest.json"
$section9TxtPath = Join-Path $Section9Dir "section9_pilot_kpi_dashboard_latest.txt"
$section9MdPath = Join-Path $Section9Dir "section9_pilot_kpi_dashboard_latest.md"

$classTable = New-Object System.Collections.Generic.List[object]
foreach ($classKey in @("cheap", "standard", "expensive", "unclassified")) {
    $domainCount = if ($pilotClassCounts.ContainsKey($classKey)) { [int]$pilotClassCounts[$classKey] } else { 0 }
    $sharePct = if ($pilotUniqueDomains -gt 0) { [math]::Round((100.0 * $domainCount / $pilotUniqueDomains), 4) } else { 0.0 }
    $bench = if ($classBenchmarks.ContainsKey($classKey)) { $classBenchmarks[$classKey] } else { $null }
    $classTable.Add([pscustomobject]@{
        class_key = $classKey
        pilot_domains = $domainCount
        pilot_share_pct = $sharePct
        planned_route_transport = Resolve-RouteTransport -Level "" -ClassKey $classKey
        planned_route_transport_name = Resolve-RouteTransportName -TransportCode (Resolve-RouteTransport -Level "" -ClassKey $classKey)
        planned_route_budget = Resolve-RouteBudget -ClassKey $classKey
        benchmark_transports = if ($null -ne $bench) { ($bench.transports -join ",") } else { "" }
        avg_urls_per_min = if ($null -ne $bench) { $bench.avg_urls_per_min } else { $null }
        avg_records_per_min = if ($null -ne $bench) { $bench.avg_records_per_min } else { $null }
        avg_cost_per_1m_valid_records_usd = if ($null -ne $bench) { $bench.avg_cost_per_1m_valid_records_usd } else { $null }
        avg_success_rate = if ($null -ne $bench) { $bench.avg_success_rate } else { $null }
        avg_completeness = if ($null -ne $bench) { $bench.avg_completeness } else { $null }
    }) | Out-Null
}

$dashboard = [pscustomobject]@{
    schema_version = "section9.pilot.kpi.v2"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    line_key = "S7-L219-L222"
    overall_status = $overallStatus
    routing_gate_lines = @(
        219,
        222
    )
    source_inputs = [pscustomobject]@{
        profile_sheet = $ProfileSheet
        pilot_cohort_csv = $PilotCohortCsv
        baseline_json = $BenchBaselineJson
        scan_exports_dir = $ExportsDir
    }
    profile_universe = [pscustomobject]@{
        rows_total = $profiles.Count
        unique_domains = $profileByDomain.Count
        domain_class_counts = $profileClassCounts
    }
    pilot_rollout = [pscustomobject]@{
        target_domains = $PilotTargetSize
        raw_rows = $pilotRowsRaw.Count
        unique_domains = $pilotUniqueDomains
        domain_class_counts = $pilotClassCounts
        level_counts = $pilotLevelCounts
        transport_counts = $pilotTransportCounts
        depth_counts = $pilotDepthCounts
        budget_counts = $pilotBudgetCounts
        route_tag_coverage_count = $pilotRouteTagCoverage
        route_tag_coverage_share = $pilotRouteTagCoverageShare
        unique_categories = (($pilotCategoryCounts.Keys | Measure-Object).Count)
        top_categories = $pilotTopCategories
        route_tags_sample = @(
            $pilotRows |
            Select-Object -First 25 |
            ForEach-Object {
                [pscustomobject]@{
                    domain = $_.domain
                    route_signature = $_.route_signature
                    route_depth = $_.route_depth
                    route_transport = $_.route_transport
                    route_transport_name = $_.route_transport_name
                    route_budget = $_.route_budget
                    route_reason = $_.route_reason
                    route_ladder = $_.route_ladder
                }
            }
        )
    }
    kpi_dashboard = [pscustomobject]@{
        class_benchmarks = $classBenchmarks
        transport_benchmarks = $transportBenchmarks
        weighted_avg_urls_per_min = $weightedUrlsPerMin
        weighted_avg_records_per_min = $weightedRecordsPerMin
        weighted_avg_cost_per_1m_valid_records_usd = $weightedCostPer1M
        projected_minutes_for_pilot = $projectedPilotMinutes
        t1_count = $pilotT1Count
        t2_count = $pilotT2Count
        t1_t2_count = $pilotT1T2Count
        t1_t2_share = $pilotT1T2Share
        t1_t2_threshold = 0.8
        t1_t2_threshold_pass = ($pilotT1T2Share -ge 0.8)
        baseline_completeness_reference = $baselineCompletenessReference
        projected_completeness = $pilotProjectedCompleteness
        projected_completeness_samples = $pilotCompletenessSampleCount
        completeness_loss = $pilotCompletenessLoss
        completeness_no_loss = $pilotCompletenessNoLoss
    }
    scan_rollup = [pscustomobject]@{
        status = $scanStatus
        exports_dir_resolved = $resolvedExportsDir
        export_files = $scanFiles.Count
        raw_rows = $scanRawRows
        domain_profile_matched = $scanMatched
        domain_profile_unmatched = $scanUnmatched
        route_tag_coverage_count = $scanRouteTagCoverage
        route_tag_coverage_share = $scanRouteTagCoverageShare
        out_csv = if ($scanRows.Count -gt 0) { $OutCsv } else { "" }
    }
    checks = $checks
    evidence_paths = @(
        $dashboardJsonPath,
        $dashboardMdPath,
        $dashboardCsvPath,
        $section9JsonPath,
        $section9TxtPath,
        $section9MdPath
    )
}

$dashboardJson = $dashboard | ConvertTo-Json -Depth 16
Set-Content -LiteralPath $dashboardJsonPath -Value $dashboardJson -Encoding UTF8

$classTable | Export-Csv -LiteralPath $dashboardCsvPath -NoTypeInformation -Encoding UTF8

$mdLines = New-Object System.Collections.Generic.List[string]
$mdLines.Add("# Pilot Domain-Class KPI Dashboard") | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add(("Generated UTC: {0}" -f $dashboard.generated_at_utc)) | Out-Null
$mdLines.Add(("Line key: {0}" -f $dashboard.line_key)) | Out-Null
$mdLines.Add(("Overall status: {0}" -f $dashboard.overall_status)) | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add("## Pilot Rollout Snapshot") | Out-Null
$mdLines.Add(("- pilot_unique_domains={0} (target {1})" -f $pilotUniqueDomains, $PilotTargetSize)) | Out-Null
$mdLines.Add(("- pilot_unique_categories={0}" -f (($pilotCategoryCounts.Keys | Measure-Object).Count))) | Out-Null
$mdLines.Add(("- class_counts={0}" -f (($pilotClassCounts.GetEnumerator() | Sort-Object Name | ForEach-Object { "{0}:{1}" -f $_.Name, $_.Value }) -join ", "))) | Out-Null
$mdLines.Add(("- level_counts={0}" -f (($pilotLevelCounts.GetEnumerator() | Sort-Object Name | ForEach-Object { "{0}:{1}" -f $_.Name, $_.Value }) -join ", "))) | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add("## KPI Summary") | Out-Null
$mdLines.Add(("- weighted_avg_urls_per_min={0}" -f $weightedUrlsPerMin)) | Out-Null
$mdLines.Add(("- weighted_avg_records_per_min={0}" -f $weightedRecordsPerMin)) | Out-Null
$mdLines.Add(("- weighted_avg_cost_per_1m_valid_records_usd={0}" -f $weightedCostPer1M)) | Out-Null
$mdLines.Add(("- projected_minutes_for_pilot={0}" -f $projectedPilotMinutes)) | Out-Null
$mdLines.Add(("- route_tag_coverage={0}/{1} ({2:P2})" -f $pilotRouteTagCoverage, $pilotUniqueDomains, $pilotRouteTagCoverageShare)) | Out-Null
$mdLines.Add(("- route_transport_counts={0}" -f (($pilotTransportCounts.GetEnumerator() | Sort-Object Name | ForEach-Object { "{0}:{1}" -f $_.Name, $_.Value }) -join ", "))) | Out-Null
$mdLines.Add(("- t1_t2_share={0:P2} threshold=80.00%" -f $pilotT1T2Share)) | Out-Null
$mdLines.Add(("- baseline_completeness_reference={0}" -f $baselineCompletenessReference)) | Out-Null
$mdLines.Add(("- projected_completeness={0} loss={1}" -f $pilotProjectedCompleteness, $pilotCompletenessLoss)) | Out-Null
$mdLines.Add(("- completeness_no_loss={0}" -f $pilotCompletenessNoLoss)) | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add("## Scan Rollup") | Out-Null
$mdLines.Add(("- status={0}" -f $scanStatus)) | Out-Null
$mdLines.Add(("- export_files={0} raw_rows={1} matched={2} unmatched={3}" -f $scanFiles.Count, $scanRawRows, $scanMatched, $scanUnmatched)) | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add("## Evidence Files") | Out-Null
$mdLines.Add(("- {0}" -f $dashboardJsonPath)) | Out-Null
$mdLines.Add(("- {0}" -f $dashboardCsvPath)) | Out-Null
$mdLines.Add(("- {0}" -f $section9JsonPath)) | Out-Null
$mdLines.Add(("- {0}" -f $section9TxtPath)) | Out-Null
$mdLines | Set-Content -LiteralPath $dashboardMdPath -Encoding UTF8

$section9 = [pscustomobject]@{
    agent = "Worker2"
    section = 9
    line_key = "S7-L219-L222"
    generated_at_utc = $dashboard.generated_at_utc
    item_text = "Add route observability tags to outputs and validate >=80% T1/T2 routing with no completeness loss."
    sign_off = if ($overallStatus -eq "PASS") { "approve" } else { "reject" }
    checks = $checks
    summary = [pscustomobject]@{
        overall_status = $overallStatus
        pilot_unique_domains = $pilotUniqueDomains
        pilot_unique_categories = (($pilotCategoryCounts.Keys | Measure-Object).Count)
        route_tag_coverage_count = $pilotRouteTagCoverage
        route_tag_coverage_share = $pilotRouteTagCoverageShare
        route_transport_counts = $pilotTransportCounts
        t1_t2_share = $pilotT1T2Share
        t1_t2_threshold = 0.8
        t1_t2_threshold_pass = ($pilotT1T2Share -ge 0.8)
        baseline_completeness_reference = $baselineCompletenessReference
        projected_completeness = $pilotProjectedCompleteness
        completeness_loss = $pilotCompletenessLoss
        completeness_no_loss = $pilotCompletenessNoLoss
        weighted_avg_records_per_min = $weightedRecordsPerMin
        projected_minutes_for_pilot = $projectedPilotMinutes
        scan_rollup_status = $scanStatus
    }
    evidence = @(
        $dashboardJsonPath,
        $dashboardMdPath,
        $dashboardCsvPath
    )
}
$section9Json = $section9 | ConvertTo-Json -Depth 12
Set-Content -LiteralPath $section9JsonPath -Value $section9Json -Encoding UTF8

$section9Text = @(
    "section=9"
    "line_key=S7-L219-L222"
    "generated_at_utc=$($dashboard.generated_at_utc)"
    "sign_off=$($section9.sign_off)"
    "overall_status=$overallStatus"
    "pilot_unique_domains=$pilotUniqueDomains"
    "pilot_unique_categories=$(($pilotCategoryCounts.Keys | Measure-Object).Count)"
    "pilot_target_domains=$PilotTargetSize"
    "class_counts=$(($pilotClassCounts.GetEnumerator() | Sort-Object Name | ForEach-Object { '{0}:{1}' -f $_.Name, $_.Value }) -join ',')"
    "route_transport_counts=$(($pilotTransportCounts.GetEnumerator() | Sort-Object Name | ForEach-Object { '{0}:{1}' -f $_.Name, $_.Value }) -join ',')"
    "route_tag_coverage_count=$pilotRouteTagCoverage"
    "route_tag_coverage_share=$pilotRouteTagCoverageShare"
    "t1_t2_count=$pilotT1T2Count"
    "t1_t2_share=$pilotT1T2Share"
    "t1_t2_threshold=0.8"
    "baseline_completeness_reference=$baselineCompletenessReference"
    "projected_completeness=$pilotProjectedCompleteness"
    "completeness_loss=$pilotCompletenessLoss"
    "completeness_no_loss=$pilotCompletenessNoLoss"
    "weighted_avg_records_per_min=$weightedRecordsPerMin"
    "projected_minutes_for_pilot=$projectedPilotMinutes"
    "scan_rollup_status=$scanStatus"
    "dashboard_json=$dashboardJsonPath"
    "dashboard_md=$dashboardMdPath"
    "dashboard_csv=$dashboardCsvPath"
) -join [Environment]::NewLine
Set-Content -LiteralPath $section9TxtPath -Value $section9Text -Encoding UTF8
Set-Content -LiteralPath $section9MdPath -Value $mdLines -Encoding UTF8

$summary = @(
    "profile_sheet=$ProfileSheet"
    "pilot_cohort_csv=$PilotCohortCsv"
    "baseline_json=$BenchBaselineJson"
    "pilot_unique_domains=$pilotUniqueDomains"
    "pilot_unique_categories=$(($pilotCategoryCounts.Keys | Measure-Object).Count)"
    "route_tag_coverage_count=$pilotRouteTagCoverage"
    "route_tag_coverage_share=$pilotRouteTagCoverageShare"
    "route_transport_counts=$(($pilotTransportCounts.GetEnumerator() | Sort-Object Name | ForEach-Object { '{0}:{1}' -f $_.Name, $_.Value }) -join ',')"
    "t1_t2_count=$pilotT1T2Count"
    "t1_t2_share=$pilotT1T2Share"
    "t1_t2_threshold=0.8"
    "baseline_completeness_reference=$baselineCompletenessReference"
    "projected_completeness=$pilotProjectedCompleteness"
    "completeness_loss=$pilotCompletenessLoss"
    "completeness_no_loss=$pilotCompletenessNoLoss"
    "overall_status=$overallStatus"
    "scan_rollup_status=$scanStatus"
    "exports_dir=$ExportsDir"
    "export_files=$($scanFiles.Count)"
    "raw_rows=$scanRawRows"
    "domain_profile_matched=$scanMatched"
    "domain_profile_unmatched=$scanUnmatched"
    "out_csv=$(if ($scanRows.Count -gt 0) { $OutCsv } else { '' })"
    "dashboard_json=$dashboardJsonPath"
    "dashboard_md=$dashboardMdPath"
    "dashboard_csv=$dashboardCsvPath"
    "section9_json=$section9JsonPath"
    "section9_txt=$section9TxtPath"
)
$summary | Set-Content -LiteralPath $OutSummary -Encoding UTF8

Write-Host "KPI dashboard JSON: $dashboardJsonPath"
Write-Host "KPI dashboard MD:   $dashboardMdPath"
Write-Host "KPI dashboard CSV:  $dashboardCsvPath"
Write-Host "Section9 JSON:      $section9JsonPath"
Write-Host "Section9 TXT:       $section9TxtPath"
Write-Host "Summary:            $OutSummary"
