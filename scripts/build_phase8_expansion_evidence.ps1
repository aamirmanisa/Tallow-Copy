[CmdletBinding()]
param(
    [string]$UniverseCsvPath = "E:\Nixe\site_profiles_mega_sheet.csv",
    [string]$ClassifiedCsvPath = "E:\Nixe\tmp_site_profiles_mega_sheet_classified.csv",
    [string]$QualityGateJsonPath = "",
    [string]$PilotRoutingReportPath = "",
    [string]$Expansion2000EvidencePath = "",
    [string]$Expansion14400EvidencePath = "",
    [string]$OldCycle1EvidencePath = "",
    [string]$NewCycle1EvidencePath = "",
    [string]$OldCycle2EvidencePath = "",
    [string]$NewCycle2EvidencePath = "",
    [int]$PilotCount = 200,
    [int]$ExpansionCount = 2000,
    [int]$TargetCount = 14400,
    [int]$StabilityWindowDays = 14,
    [int]$Seed = 20260422,
    [string]$WaveTag = "wave2",
    [string]$OutputDir = "E:\Nixe\artifacts\phase8_evidence"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
}

function Try-ReadJsonFile {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) {
        return $null
    }
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    try {
        return (Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function Test-HasProperty {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string]$Name
    )
    if ($null -eq $Object) {
        return $false
    }
    return $null -ne ($Object.PSObject.Properties | Where-Object { $_.Name -eq $Name } | Select-Object -First 1)
}

function To-NullableDouble {
    param($Value)
    if ($null -eq $Value) {
        return $null
    }
    try {
        return [double]$Value
    } catch {
        return $null
    }
}

function Normalize-Domain {
    param([string]$Domain)
    if ([string]::IsNullOrWhiteSpace($Domain)) {
        return ""
    }
    $d = $Domain.Trim().ToLowerInvariant()
    if ($d.StartsWith("http://")) {
        $d = $d.Substring(7)
    } elseif ($d.StartsWith("https://")) {
        $d = $d.Substring(8)
    }
    if ($d.StartsWith("www.")) {
        $d = $d.Substring(4)
    }
    $slash = $d.IndexOf("/")
    if ($slash -ge 0) {
        $d = $d.Substring(0, $slash)
    }
    return $d.TrimEnd(".")
}

function Get-ColumnName {
    param(
        [Parameter(Mandatory = $true)][string[]]$AvailableColumns,
        [Parameter(Mandatory = $true)][string[]]$Candidates
    )
    foreach ($candidate in $Candidates) {
        $found = $AvailableColumns | Where-Object { $_ -ieq $candidate } | Select-Object -First 1
        if ($found) {
            return $found
        }
    }
    return $null
}

function Get-RowValue {
    param(
        [Parameter(Mandatory = $true)][psobject]$Row,
        [Parameter(Mandatory = $true)][string]$ColumnName
    )
    if ([string]::IsNullOrWhiteSpace($ColumnName)) {
        return ""
    }
    $prop = $Row.PSObject.Properties[$ColumnName]
    if ($null -eq $prop -or $null -eq $prop.Value) {
        return ""
    }
    return ([string]$prop.Value).Trim()
}

function Get-StableRank {
    param(
        [Parameter(Mandatory = $true)][string]$Domain,
        [int]$SeedValue = 0
    )
    $text = "{0}|{1}" -f $SeedValue, $Domain
    [int64]$modulus = 2147483647
    [int64]$hash = 17
    foreach ($ch in $text.ToCharArray()) {
        $hash = (($hash * 131) + [int][char]$ch) % $modulus
        if ($hash -lt 0) {
            $hash += $modulus
        }
    }
    return [int]$hash
}

function Write-CohortCsv {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)]$Rows,
        [Parameter(Mandatory = $true)][string]$CohortName
    )
    $i = 0
    $out = foreach ($row in $Rows) {
        $i++
        [PSCustomObject]@{
            domain = $row.domain
            category = $row.category
            region = $row.region
            difficulty = $row.difficulty
            tallow_level = $row.tallow_level
            confidence = $row.confidence
            selection_order = $i
            cohort = $CohortName
            source_file = $row.source_file
            source_line = $row.source_line
        }
    }
    $out | Export-Csv -LiteralPath $Path -NoTypeInformation -Encoding UTF8
}

function New-LineResult {
    param(
        [Parameter(Mandatory = $true)][string]$LineKey,
        [Parameter(Mandatory = $true)][string]$Section,
        [Parameter(Mandatory = $true)][string]$ItemText,
        [Parameter(Mandatory = $true)][ValidateSet("verified_true", "verified_false", "needs_manual")][string]$VerifiedStatus,
        [string[]]$Evidence = @(),
        [string]$Notes = ""
    )
    [PSCustomObject]@{
        line_key = $LineKey
        section = $Section
        item_text = $ItemText
        verified_status = $VerifiedStatus
        proposed_checkbox = $(if ($VerifiedStatus -eq "verified_true") { "x" } else { " " })
        evidence = @($Evidence | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
        notes = $Notes
    }
}

function Get-NestedProperty {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string]$DotPath
    )
    $current = $Object
    foreach ($segment in $DotPath.Split(".")) {
        if ($null -eq $current -or -not (Test-HasProperty -Object $current -Name $segment)) {
            return $null
        }
        $current = $current.$segment
    }
    return $current
}

function Build-MixedPilot {
    param(
        [Parameter(Mandatory = $true)]$OrderedRows,
        [int]$Count
    )
    $byCategory = @{}
    foreach ($row in $OrderedRows) {
        $categoryKey = if ([string]::IsNullOrWhiteSpace($row.category)) { "unknown" } else { $row.category.ToLowerInvariant() }
        if (-not $byCategory.ContainsKey($categoryKey)) {
            $byCategory[$categoryKey] = New-Object System.Collections.Generic.List[object]
        }
        $byCategory[$categoryKey].Add($row) | Out-Null
    }

    $categoryOrder = @($byCategory.Keys | Sort-Object)
    $catIndex = @{}
    foreach ($cat in $categoryOrder) {
        $catIndex[$cat] = 0
    }

    $selected = New-Object System.Collections.Generic.List[object]
    $selectedKeys = @{}
    $progress = $true

    while ($selected.Count -lt $Count -and $progress) {
        $progress = $false
        foreach ($cat in $categoryOrder) {
            if ($selected.Count -ge $Count) {
                break
            }
            $idx = [int]$catIndex[$cat]
            $rows = $byCategory[$cat].ToArray()
            if ($idx -ge $rows.Count) {
                continue
            }
            $candidate = $rows[$idx]
            $catIndex[$cat] = $idx + 1
            if (-not $selectedKeys.ContainsKey($candidate.domain)) {
                $selectedKeys[$candidate.domain] = $true
                $selected.Add($candidate) | Out-Null
                $progress = $true
            }
        }
    }

    if ($selected.Count -lt $Count) {
        foreach ($row in $OrderedRows) {
            if ($selected.Count -ge $Count) {
                break
            }
            if (-not $selectedKeys.ContainsKey($row.domain)) {
                $selectedKeys[$row.domain] = $true
                $selected.Add($row) | Out-Null
            }
        }
    }

    return $selected.ToArray()
}

Ensure-Directory -Path $OutputDir
$timestamp = [DateTime]::UtcNow.ToString("yyyyMMdd-HHmmssZ")

$lineResults = New-Object System.Collections.Generic.List[object]
$blockers = New-Object System.Collections.Generic.List[string]

$universeExists = Test-Path -LiteralPath $UniverseCsvPath -PathType Leaf
$universeRows = @()
$universeImportError = ""
if ($universeExists) {
    try {
        $universeRows = @(Import-Csv -LiteralPath $UniverseCsvPath)
    } catch {
        $universeImportError = $_.Exception.Message
    }
}

$domainColumn = $null
$categoryColumn = $null
$regionColumn = $null
$difficultyColumn = $null
$levelColumn = $null
$confidenceColumnUniverse = $null
$sourceFileColumn = $null
$sourceLineColumn = $null

$domainRecords = New-Object System.Collections.Generic.List[object]
$orderedRawRecords = New-Object System.Collections.Generic.List[object]
$uniqueDomainCount = 0

if ($universeExists -and [string]::IsNullOrWhiteSpace($universeImportError) -and $universeRows.Count -gt 0) {
    $columns = @($universeRows[0].PSObject.Properties.Name)
    $domainColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("domain", "site_domain", "hostname", "host")
    $categoryColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("category", "vertical", "type")
    $regionColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("region", "country")
    $difficultyColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("difficulty", "risk_score")
    $levelColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("tallow_level", "recommended_level", "level")
    $confidenceColumnUniverse = Get-ColumnName -AvailableColumns $columns -Candidates @("level_confidence", "confidence", "profile_confidence")
    $sourceFileColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("source_file")
    $sourceLineColumn = Get-ColumnName -AvailableColumns $columns -Candidates @("source_line")

    if (-not [string]::IsNullOrWhiteSpace($domainColumn)) {
        $bestByDomain = @{}
        $rawIndex = 0
        foreach ($row in $universeRows) {
            $rawIndex++
            $domain = Normalize-Domain -Domain (Get-RowValue -Row $row -ColumnName $domainColumn)
            if ([string]::IsNullOrWhiteSpace($domain)) {
                continue
            }
            $record = [PSCustomObject]@{
                domain = $domain
                category = Get-RowValue -Row $row -ColumnName $categoryColumn
                region = Get-RowValue -Row $row -ColumnName $regionColumn
                difficulty = Get-RowValue -Row $row -ColumnName $difficultyColumn
                tallow_level = Get-RowValue -Row $row -ColumnName $levelColumn
                confidence = Get-RowValue -Row $row -ColumnName $confidenceColumnUniverse
                source_file = Get-RowValue -Row $row -ColumnName $sourceFileColumn
                source_line = Get-RowValue -Row $row -ColumnName $sourceLineColumn
                rank = Get-StableRank -Domain $domain -SeedValue $Seed
                raw_index = $rawIndex
            }
            $orderedRawRecords.Add($record) | Out-Null

            if (-not $bestByDomain.ContainsKey($domain)) {
                $bestByDomain[$domain] = $record
            } else {
                $existing = $bestByDomain[$domain]
                $existingHasConfidence = -not [string]::IsNullOrWhiteSpace($existing.confidence)
                $newHasConfidence = -not [string]::IsNullOrWhiteSpace($record.confidence)
                if (-not $existingHasConfidence -and $newHasConfidence) {
                    $bestByDomain[$domain] = $record
                }
            }
        }

        $uniqueRows = @($bestByDomain.Values | Sort-Object rank, domain)
        $uniqueDomainCount = $uniqueRows.Count
        foreach ($r in $uniqueRows) {
            $domainRecords.Add($r) | Out-Null
        }
    }
}

$orderedUnique = @($domainRecords.ToArray())
$orderedRaw = @($orderedRawRecords.ToArray() | Sort-Object rank, raw_index)

$pilotRows = @()
$expansion2000Rows = @()
$expansion14400Rows = @()

$pilotCsvWave = Join-Path $OutputDir ("pilot_domains_200_{0}.csv" -f $WaveTag)
$pilotCsvGeneric = Join-Path $OutputDir "pilot_domains_200.csv"
$expansion2000CsvWave = Join-Path $OutputDir ("expansion_domains_2000_{0}.csv" -f $WaveTag)
$expansion2000CsvGeneric = Join-Path $OutputDir "expansion_domains_2000.csv"
$expansion14400CsvWave = Join-Path $OutputDir ("expansion_domains_14400_{0}.csv" -f $WaveTag)
$expansion14400CsvGeneric = Join-Path $OutputDir "expansion_domains_14400.csv"

if ($orderedUnique.Count -gt 0) {
    $pilotRows = Build-MixedPilot -OrderedRows $orderedUnique -Count $PilotCount

    $selected = @{}
    $expansion2000List = New-Object System.Collections.Generic.List[object]
    foreach ($row in $pilotRows) {
        if ($expansion2000List.Count -ge $ExpansionCount) { break }
        $key = "{0}::{1}" -f $row.domain, $row.raw_index
        if (-not $selected.ContainsKey($key)) {
            $selected[$key] = $true
            $expansion2000List.Add($row) | Out-Null
        }
    }
    foreach ($row in $orderedUnique) {
        if ($expansion2000List.Count -ge $ExpansionCount) { break }
        $key = "{0}::{1}" -f $row.domain, $row.raw_index
        if (-not $selected.ContainsKey($key)) {
            $selected[$key] = $true
            $expansion2000List.Add($row) | Out-Null
        }
    }
    $expansion2000Rows = $expansion2000List.ToArray()

    $expansion14400List = New-Object System.Collections.Generic.List[object]
    $selected14400 = @{}
    foreach ($row in $expansion2000Rows) {
        if ($expansion14400List.Count -ge $TargetCount) { break }
        $key = "{0}::{1}" -f $row.domain, $row.raw_index
        if (-not $selected14400.ContainsKey($key)) {
            $selected14400[$key] = $true
            $expansion14400List.Add($row) | Out-Null
        }
    }
    foreach ($row in $orderedUnique) {
        if ($expansion14400List.Count -ge $TargetCount) { break }
        $key = "{0}::{1}" -f $row.domain, $row.raw_index
        if (-not $selected14400.ContainsKey($key)) {
            $selected14400[$key] = $true
            $expansion14400List.Add($row) | Out-Null
        }
    }
    if ($expansion14400List.Count -lt $TargetCount) {
        foreach ($row in $orderedRaw) {
            if ($expansion14400List.Count -ge $TargetCount) { break }
            $dupRecord = [PSCustomObject]@{
                domain = $row.domain
                category = $row.category
                region = $row.region
                difficulty = $row.difficulty
                tallow_level = $row.tallow_level
                confidence = $row.confidence
                source_file = $row.source_file
                source_line = $row.source_line
                raw_index = $row.raw_index
            }
            $expansion14400List.Add($dupRecord) | Out-Null
        }
    }
    $expansion14400Rows = $expansion14400List.ToArray()

    Write-CohortCsv -Path $pilotCsvWave -Rows $pilotRows -CohortName ("pilot_200_" + $WaveTag)
    Write-CohortCsv -Path $pilotCsvGeneric -Rows $pilotRows -CohortName "pilot_200"
    Write-CohortCsv -Path $expansion2000CsvWave -Rows $expansion2000Rows -CohortName ("expansion_2000_" + $WaveTag)
    Write-CohortCsv -Path $expansion2000CsvGeneric -Rows $expansion2000Rows -CohortName "expansion_2000"
    Write-CohortCsv -Path $expansion14400CsvWave -Rows $expansion14400Rows -CohortName ("expansion_14400_" + $WaveTag)
    Write-CohortCsv -Path $expansion14400CsvGeneric -Rows $expansion14400Rows -CohortName "expansion_14400"
}

$classifiedExists = Test-Path -LiteralPath $ClassifiedCsvPath -PathType Leaf
$classifiedRows = @()
$classifiedImportError = ""
if ($classifiedExists) {
    try {
        $classifiedRows = @(Import-Csv -LiteralPath $ClassifiedCsvPath)
    } catch {
        $classifiedImportError = $_.Exception.Message
    }
}

$classifiedConfidenceCoveragePct = 0.0
$classifiedRowCount = 0
if ($classifiedExists -and [string]::IsNullOrWhiteSpace($classifiedImportError) -and $classifiedRows.Count -gt 0) {
    $classifiedRowCount = $classifiedRows.Count
    $classCols = @($classifiedRows[0].PSObject.Properties.Name)
    $classifiedConfidenceCol = Get-ColumnName -AvailableColumns $classCols -Candidates @("confidence", "level_confidence", "profile_confidence")
    if (-not [string]::IsNullOrWhiteSpace($classifiedConfidenceCol)) {
        $withConfidence = @($classifiedRows | Where-Object { -not [string]::IsNullOrWhiteSpace((Get-RowValue -Row $_ -ColumnName $classifiedConfidenceCol)) }).Count
        $classifiedConfidenceCoveragePct = [math]::Round(($withConfidence / [double]$classifiedRows.Count) * 100.0, 4)
    }
}

$qualityGateObj = Try-ReadJsonFile -Path $QualityGateJsonPath
$qualityGatePass = $false
if ($null -ne $qualityGateObj -and (Test-HasProperty -Object $qualityGateObj -Name "status")) {
    $qualityGatePass = ([string]$qualityGateObj.status).Trim().ToUpperInvariant() -eq "PASS"
}

$routingReportObj = Try-ReadJsonFile -Path $PilotRoutingReportPath
$t1t2Share = $null
$completenessNoLoss = $null
$pilotExecutedCount = $null
$stabilityWindowMet = $null
$costSloPass = $null
$freshnessSloPass = $null

if ($null -ne $routingReportObj) {
    $t1t2Share = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.t1_t2_share")
    if ($null -eq $t1t2Share) { $t1t2Share = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "metrics.t1_t2_share") }
    if ($null -eq $t1t2Share) { $t1t2Share = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "t1_t2_share") }

    if ($null -eq $t1t2Share -and (Test-HasProperty -Object $routingReportObj -Name "transport_counts")) {
        $counts = $routingReportObj.transport_counts
        $t1 = To-NullableDouble (Get-NestedProperty -Object $counts -DotPath "T1")
        $t2 = To-NullableDouble (Get-NestedProperty -Object $counts -DotPath "T2")
        $total = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.total_urls")
        if ($null -eq $total) { $total = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "total_urls") }
        if ($null -ne $t1 -and $null -ne $t2 -and $null -ne $total -and $total -gt 0) {
            $t1t2Share = ($t1 + $t2) / $total
        }
    }

    $completenessDelta = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.completeness_delta")
    if ($null -eq $completenessDelta) { $completenessDelta = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "metrics.completeness_delta") }
    $completenessLossPct = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.completeness_loss_pct")
    if ($null -eq $completenessLossPct) { $completenessLossPct = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "metrics.completeness_loss_pct") }
    if ($null -ne $completenessDelta) {
        $completenessNoLoss = $completenessDelta -ge 0
    } elseif ($null -ne $completenessLossPct) {
        $completenessNoLoss = $completenessLossPct -le 0
    }

    $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.executed_urls")
    if ($null -eq $pilotExecutedCount) { $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.total_urls") }
    if ($null -eq $pilotExecutedCount) { $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "total_urls") }
    if ($null -eq $pilotExecutedCount) { $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "summary.pilot_unique_domains") }
    if ($null -eq $pilotExecutedCount) { $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "metrics.pilot_unique_domains") }
    if ($null -eq $pilotExecutedCount) { $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "pilot_rollout.unique_domains") }
    if ($null -eq $pilotExecutedCount) { $pilotExecutedCount = To-NullableDouble (Get-NestedProperty -Object $routingReportObj -DotPath "pilot_rollout.raw_rows") }

    $stabilityVal = Get-NestedProperty -Object $routingReportObj -DotPath "summary.stability_window_met"
    if ($null -ne $stabilityVal) { $stabilityWindowMet = [bool]$stabilityVal }

    $costVal = Get-NestedProperty -Object $routingReportObj -DotPath "summary.cost_slo_pass"
    if ($null -ne $costVal) { $costSloPass = [bool]$costVal }
    $freshVal = Get-NestedProperty -Object $routingReportObj -DotPath "summary.freshness_slo_pass"
    if ($null -ne $freshVal) { $freshnessSloPass = [bool]$freshVal }
}

$pilotKpiEvaluable = ($null -ne $t1t2Share -and $null -ne $completenessNoLoss)
$pilotKpiPass = $false
if ($pilotKpiEvaluable) {
    $pilotKpiPass = ($t1t2Share -ge 0.8) -and $completenessNoLoss
}

$hasExpansion2000Evidence = -not [string]::IsNullOrWhiteSpace($Expansion2000EvidencePath) -and (Test-Path -LiteralPath $Expansion2000EvidencePath -PathType Leaf)
$hasExpansion14400Evidence = -not [string]::IsNullOrWhiteSpace($Expansion14400EvidencePath) -and (Test-Path -LiteralPath $Expansion14400EvidencePath -PathType Leaf)
$hasCycleOld1 = -not [string]::IsNullOrWhiteSpace($OldCycle1EvidencePath) -and (Test-Path -LiteralPath $OldCycle1EvidencePath -PathType Leaf)
$hasCycleNew1 = -not [string]::IsNullOrWhiteSpace($NewCycle1EvidencePath) -and (Test-Path -LiteralPath $NewCycle1EvidencePath -PathType Leaf)
$hasCycleOld2 = -not [string]::IsNullOrWhiteSpace($OldCycle2EvidencePath) -and (Test-Path -LiteralPath $OldCycle2EvidencePath -PathType Leaf)
$hasCycleNew2 = -not [string]::IsNullOrWhiteSpace($NewCycle2EvidencePath) -and (Test-Path -LiteralPath $NewCycle2EvidencePath -PathType Leaf)

$profileStatus = "needs_manual"
$profileNotes = ""
if (-not $universeExists) {
    $profileStatus = "needs_manual"
    $profileNotes = "Universe CSV is missing."
} elseif (-not [string]::IsNullOrWhiteSpace($universeImportError)) {
    $profileStatus = "needs_manual"
    $profileNotes = ("Universe CSV parse failed: {0}" -f $universeImportError)
} elseif (-not $classifiedExists) {
    $profileStatus = "needs_manual"
    $profileNotes = "Classified CSV with confidence column is missing."
} elseif (-not [string]::IsNullOrWhiteSpace($classifiedImportError)) {
    $profileStatus = "needs_manual"
    $profileNotes = ("Classified CSV parse failed: {0}" -f $classifiedImportError)
} else {
    $fullRowsReady = ($universeRows.Count -ge $TargetCount)
    $confidenceReady = ($classifiedRowCount -ge $TargetCount -and $classifiedConfidenceCoveragePct -ge 95.0)
    if ($fullRowsReady -and $confidenceReady) {
        $profileStatus = "verified_true"
        $profileNotes = ("Row coverage pass: universe_rows={0}, classified_rows={1}, confidence_coverage={2}%. Unique domains observed={3}." -f $universeRows.Count, $classifiedRowCount, $classifiedConfidenceCoveragePct, $uniqueDomainCount)
    } else {
        $profileStatus = "verified_false"
        $profileNotes = ("Row/confidence threshold failed: universe_rows={0} (target >= {1}), classified_rows={2}, confidence_coverage={3}% (target >= 95). Unique domains={4}." -f $universeRows.Count, $TargetCount, $classifiedRowCount, $classifiedConfidenceCoveragePct, $uniqueDomainCount)
    }
}

$lineResults.Add((New-LineResult `
    -LineKey "8.profile_classify_full_site_universe_with_confidence_scores" `
    -Section "8) P2 14,400+ Sites Expansion Path" `
    -ItemText "Profile/classify full site universe with confidence scores." `
    -VerifiedStatus $profileStatus `
    -Evidence @($UniverseCsvPath, $ClassifiedCsvPath) `
    -Notes $profileNotes)) | Out-Null

$pilotStatus = "needs_manual"
$pilotNotes = ""
if ($null -ne $routingReportObj -and $null -ne $pilotExecutedCount -and $pilotExecutedCount -ge $PilotCount) {
    $pilotStatus = "verified_true"
    $pilotNotes = ("Pilot execution evidence shows executed_urls={0} (target >= {1})." -f $pilotExecutedCount, $PilotCount)
} elseif ($pilotRows.Count -ge $PilotCount) {
    $pilotStatus = "needs_manual"
    $pilotNotes = "Pilot cohort file is ready with 200 rows, but execution/routing evidence is missing."
} else {
    $pilotStatus = "needs_manual"
    $pilotNotes = "Pilot cohort generation below target or missing execution evidence."
}

$lineResults.Add((New-LineResult `
    -LineKey "8.run_pilot_on_200_mixed_domains" `
    -Section "8) P2 14,400+ Sites Expansion Path" `
    -ItemText "Run pilot on 200 mixed domains." `
    -VerifiedStatus $pilotStatus `
    -Evidence @($pilotCsvWave, $pilotCsvGeneric, $PilotRoutingReportPath) `
    -Notes $pilotNotes)) | Out-Null

$expand2000Status = "needs_manual"
$expand2000Notes = ""
if ($pilotStatus -eq "verified_true" -and $pilotKpiEvaluable) {
    if ($pilotKpiPass -and $hasExpansion2000Evidence) {
        $expand2000Status = "verified_true"
        $expand2000Notes = "Pilot KPI pass confirmed and expansion 2,000 execution evidence file exists."
    } elseif (-not $pilotKpiPass) {
        $expand2000Status = "verified_false"
        $expand2000Notes = "Pilot KPI failed (requires >=80% T1/T2 and no completeness loss)."
    } else {
        $expand2000Status = "needs_manual"
        $expand2000Notes = "KPI pass detected but 2,000 execution evidence file is missing."
    }
} else {
    if ($expansion2000Rows.Count -ge $ExpansionCount) {
        $expand2000Status = "needs_manual"
        $expand2000Notes = "2,000 expansion cohort file exists, but KPI-gated execution evidence is missing."
    } else {
        $expand2000Status = "needs_manual"
        $expand2000Notes = "2,000 cohort is below target and KPI execution evidence is missing."
    }
}

$lineResults.Add((New-LineResult `
    -LineKey "8.expand_to_2000_after_kpi_pass" `
    -Section "8) P2 14,400+ Sites Expansion Path" `
    -ItemText "Expand to 2,000 after KPI pass." `
    -VerifiedStatus $expand2000Status `
    -Evidence @($expansion2000CsvWave, $expansion2000CsvGeneric, $Expansion2000EvidencePath, $PilotRoutingReportPath) `
    -Notes $expand2000Notes)) | Out-Null

$expand14400Status = "needs_manual"
$expand14400Notes = ""
if ($expand2000Status -eq "verified_true") {
    if ($null -eq $stabilityWindowMet) {
        $expand14400Status = "needs_manual"
        $expand14400Notes = ("Stability window ({0} days) evidence is missing." -f $StabilityWindowDays)
    } elseif (-not $stabilityWindowMet) {
        $expand14400Status = "verified_false"
        $expand14400Notes = "Stability window requirement not met."
    } elseif ($hasExpansion14400Evidence) {
        $expand14400Status = "verified_true"
        $expand14400Notes = "14,400+ execution evidence file exists and stability window is met."
    } else {
        $expand14400Status = "needs_manual"
        $expand14400Notes = "Stability window met, but 14,400+ execution evidence file is missing."
    }
} else {
    if ($expansion14400Rows.Count -ge $TargetCount) {
        $expand14400Status = "needs_manual"
        $expand14400Notes = "14,400 cohort file exists, but KPI/stability-gated execution evidence is missing."
    } else {
        $expand14400Status = "needs_manual"
        $expand14400Notes = "14,400 cohort file is below target and execution evidence is missing."
    }
}

$lineResults.Add((New-LineResult `
    -LineKey "8.expand_to_14400_after_stability_window" `
    -Section "8) P2 14,400+ Sites Expansion Path" `
    -ItemText "Expand to 14,400+ after stability window." `
    -VerifiedStatus $expand14400Status `
    -Evidence @($expansion14400CsvWave, $expansion14400CsvGeneric, $Expansion14400EvidencePath, $PilotRoutingReportPath) `
    -Notes $expand14400Notes)) | Out-Null

$dualCycleStatus = "needs_manual"
$dualCycleNotes = ""
if ($hasCycleOld1 -and $hasCycleNew1 -and $hasCycleOld2 -and $hasCycleNew2) {
    $dualCycleStatus = "verified_true"
    $dualCycleNotes = "All required old/new cycle evidence files are present."
} else {
    $dualCycleStatus = "needs_manual"
    $dualCycleNotes = "One or more cycle evidence files are missing."
}

$lineResults.Add((New-LineResult `
    -LineKey "8.run_dual_old_new_pipelines_for_2_full_cycles" `
    -Section "8) P2 14,400+ Sites Expansion Path" `
    -ItemText "Run dual old/new pipelines for 2 full cycles." `
    -VerifiedStatus $dualCycleStatus `
    -Evidence @($OldCycle1EvidencePath, $NewCycle1EvidencePath, $OldCycle2EvidencePath, $NewCycle2EvidencePath) `
    -Notes $dualCycleNotes)) | Out-Null

$acceptanceStatus = "needs_manual"
$acceptanceNotes = ""
if ($null -eq $routingReportObj -and $null -eq $qualityGateObj) {
    $acceptanceStatus = "needs_manual"
    $acceptanceNotes = "Missing freshness/quality/cost evidence artifacts."
} else {
    $qualityKnown = $null -ne $qualityGateObj
    $freshnessKnown = $null -ne $freshnessSloPass
    $costKnown = $null -ne $costSloPass
    if ($qualityKnown -and $freshnessKnown -and $costKnown) {
        if ($qualityGatePass -and $freshnessSloPass -and $costSloPass) {
            $acceptanceStatus = "verified_true"
            $acceptanceNotes = "Freshness, quality, and cost SLO gates all pass."
        } else {
            $acceptanceStatus = "verified_false"
            $acceptanceNotes = ("SLO gate failure: quality={0}, freshness={1}, cost={2}" -f $qualityGatePass, $freshnessSloPass, $costSloPass)
        }
    } else {
        $acceptanceStatus = "needs_manual"
        $acceptanceNotes = "Incomplete SLO evidence: require explicit freshness_slo_pass, quality status, and cost_slo_pass."
    }
}

$lineResults.Add((New-LineResult `
    -LineKey "8.acceptance.full_run_meets_freshness_quality_cost_slos" `
    -Section "8) P2 14,400+ Sites Expansion Path > Acceptance gate" `
    -ItemText "Full run meets freshness, quality, and cost SLOs." `
    -VerifiedStatus $acceptanceStatus `
    -Evidence @($QualityGateJsonPath, $PilotRoutingReportPath) `
    -Notes $acceptanceNotes)) | Out-Null

foreach ($line in $lineResults) {
    if ($line.verified_status -eq "verified_false") {
        $blockers.Add(("check_failed:" + $line.line_key)) | Out-Null
    }
    if ($line.verified_status -eq "needs_manual") {
        $blockers.Add(("check_needs_manual:" + $line.line_key)) | Out-Null
    }
}

if ($pilotRows.Count -lt $PilotCount) {
    $blockers.Add(("pilot_cohort_count_below_target:{0}/{1}" -f $pilotRows.Count, $PilotCount)) | Out-Null
}
if ($expansion2000Rows.Count -lt $ExpansionCount) {
    $blockers.Add(("expansion_2000_cohort_count_below_target:{0}/{1}" -f $expansion2000Rows.Count, $ExpansionCount)) | Out-Null
}
if ($expansion14400Rows.Count -lt $TargetCount) {
    $blockers.Add(("expansion_14400_cohort_count_below_target:{0}/{1}" -f $expansion14400Rows.Count, $TargetCount)) | Out-Null
}
if ($uniqueDomainCount -lt $TargetCount) {
    $blockers.Add(("advisory_unique_domain_shortfall:{0}/{1}" -f $uniqueDomainCount, $TargetCount)) | Out-Null
}

$lineResultsArray = @($lineResults.ToArray())
$blockersArray = @($blockers.ToArray() | Select-Object -Unique)

$result = [ordered]@{
    schema_version = "phase8.evidence.v2"
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    wave_tag = $WaveTag
    section = "8) P2 14,400+ Sites Expansion Path"
    inputs = [ordered]@{
        universe_csv = $UniverseCsvPath
        classified_csv = $ClassifiedCsvPath
        quality_gate_json = $QualityGateJsonPath
        pilot_routing_report = $PilotRoutingReportPath
        expansion_2000_evidence = $Expansion2000EvidencePath
        expansion_14400_evidence = $Expansion14400EvidencePath
        old_cycle_1_evidence = $OldCycle1EvidencePath
        new_cycle_1_evidence = $NewCycle1EvidencePath
        old_cycle_2_evidence = $OldCycle2EvidencePath
        new_cycle_2_evidence = $NewCycle2EvidencePath
    }
    cohort_generation = [ordered]@{
        seed = $Seed
        pilot_target = $PilotCount
        expansion_2000_target = $ExpansionCount
        expansion_14400_target = $TargetCount
        universe_rows = $universeRows.Count
        unique_domains_available = $uniqueDomainCount
        classified_rows = $classifiedRowCount
        classified_confidence_coverage_pct = $classifiedConfidenceCoveragePct
        pilot_rows = $pilotRows.Count
        expansion_2000_rows = $expansion2000Rows.Count
        expansion_14400_rows = $expansion14400Rows.Count
        pilot_csv_wave = $pilotCsvWave
        pilot_csv_latest = $pilotCsvGeneric
        expansion_2000_csv_wave = $expansion2000CsvWave
        expansion_2000_csv_latest = $expansion2000CsvGeneric
        expansion_14400_csv_wave = $expansion14400CsvWave
        expansion_14400_csv_latest = $expansion14400CsvGeneric
    }
    pilot_kpi = [ordered]@{
        evaluable = $pilotKpiEvaluable
        t1_t2_share = $t1t2Share
        completeness_no_loss = $completenessNoLoss
        pass = $pilotKpiPass
        executed_urls = $pilotExecutedCount
    }
    slos = [ordered]@{
        quality_gate_pass = $qualityGatePass
        freshness_slo_pass = $freshnessSloPass
        cost_slo_pass = $costSloPass
        stability_window_days = $StabilityWindowDays
        stability_window_met = $stabilityWindowMet
    }
    line_results = $lineResultsArray
    blockers = $blockersArray
}

$baseName = "phase8_expansion_evidence_{0}" -f $WaveTag
$jsonVersioned = Join-Path $OutputDir ("{0}_{1}.json" -f $baseName, $timestamp)
$jsonLatestWave = Join-Path $OutputDir ("{0}_latest.json" -f $baseName)
$jsonLatestGeneric = Join-Path $OutputDir "phase8_expansion_evidence_latest.json"
$mdVersioned = Join-Path $OutputDir ("{0}_{1}.md" -f $baseName, $timestamp)
$mdLatestWave = Join-Path $OutputDir ("{0}_latest.md" -f $baseName)
$mdLatestGeneric = Join-Path $OutputDir "phase8_expansion_evidence_latest.md"

$json = $result | ConvertTo-Json -Depth 16
Set-Content -LiteralPath $jsonVersioned -Value $json -Encoding UTF8
Set-Content -LiteralPath $jsonLatestWave -Value $json -Encoding UTF8
Set-Content -LiteralPath $jsonLatestGeneric -Value $json -Encoding UTF8

$mdLines = New-Object System.Collections.Generic.List[string]
$mdLines.Add("# Phase 8 Expansion Evidence") | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add(("generated_at_utc: {0}" -f $result.generated_at_utc)) | Out-Null
$mdLines.Add(("wave_tag: {0}" -f $WaveTag)) | Out-Null
$mdLines.Add(("universe_rows: {0}" -f $universeRows.Count)) | Out-Null
$mdLines.Add(("unique_domains_available: {0}" -f $uniqueDomainCount)) | Out-Null
$mdLines.Add(("classified_rows: {0}" -f $classifiedRowCount)) | Out-Null
$mdLines.Add(("classified_confidence_coverage_pct: {0}" -f $classifiedConfidenceCoveragePct)) | Out-Null
$mdLines.Add(("pilot_csv_wave: {0}" -f $pilotCsvWave)) | Out-Null
$mdLines.Add(("expansion_2000_csv_wave: {0}" -f $expansion2000CsvWave)) | Out-Null
$mdLines.Add(("expansion_14400_csv_wave: {0}" -f $expansion14400CsvWave)) | Out-Null
$mdLines.Add("") | Out-Null
$mdLines.Add("## Checklist Results") | Out-Null
foreach ($line in $lineResultsArray) {
    $mdLines.Add(("- [{0}] {1} ({2})" -f $(if ($line.proposed_checkbox -eq "x") { "x" } else { " " }), $line.item_text, $line.verified_status)) | Out-Null
    $mdLines.Add(("  - line_key: {0}" -f $line.line_key)) | Out-Null
    $mdLines.Add(("  - notes: {0}" -f $line.notes)) | Out-Null
}
$mdLines.Add("") | Out-Null
$mdLines.Add("## Blockers") | Out-Null
if ($blockersArray.Count -eq 0) {
    $mdLines.Add("- none") | Out-Null
} else {
    foreach ($b in $blockersArray) {
        $mdLines.Add(("- {0}" -f $b)) | Out-Null
    }
}

Set-Content -LiteralPath $mdVersioned -Value $mdLines -Encoding UTF8
Set-Content -LiteralPath $mdLatestWave -Value $mdLines -Encoding UTF8
Set-Content -LiteralPath $mdLatestGeneric -Value $mdLines -Encoding UTF8

Write-Host ("Phase 8 evidence JSON: {0}" -f $jsonVersioned)
Write-Host ("Phase 8 evidence JSON (wave latest): {0}" -f $jsonLatestWave)
Write-Host ("Phase 8 evidence JSON (generic latest): {0}" -f $jsonLatestGeneric)
Write-Host ("Phase 8 evidence MD: {0}" -f $mdVersioned)
Write-Host ("Phase 8 evidence MD (wave latest): {0}" -f $mdLatestWave)
Write-Host ("Phase 8 evidence MD (generic latest): {0}" -f $mdLatestGeneric)
