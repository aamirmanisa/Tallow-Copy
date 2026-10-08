[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$Phase8EvidencePath = "",
    [string]$Section8SignoffPath = "",
    [string]$QualityGateJsonPath = "",
    [string]$PilotDashboardJsonPath = "",
    [string]$CostGateJsonPath = "",
    [string]$Expansion2000EvidencePath = "",
    [string]$Expansion14400EvidencePath = "",
    [string]$OldCycle1EvidencePath = "",
    [string]$NewCycle1EvidencePath = "",
    [string]$OldCycle2EvidencePath = "",
    [string]$NewCycle2EvidencePath = "",
    [string]$OutputJsonPath = "",
    [ValidateSet("strict", "line284")]
    [string]$GateMode = "strict",
    [double]$Line284QualityCompletenessFloorPct = 50.0,
    [double]$Line284QualityDuplicateCeilingPct = 20.0,
    [double]$Line284CostReductionFloorPct = 5.0
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-DefaultPath {
    param(
        [string]$InputPath,
        [string]$DefaultPath
    )
    if ([string]::IsNullOrWhiteSpace($InputPath)) {
        return $DefaultPath
    }
    return $InputPath
}

function Try-ReadJson {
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

function ConvertTo-NullableBool {
    param($Value)

    if ($null -eq $Value) {
        return $null
    }

    if ($Value -is [bool]) {
        return [bool]$Value
    }

    $text = ([string]$Value).Trim().ToLowerInvariant()
    switch ($text) {
        "true" { return $true }
        "false" { return $false }
        "pass" { return $true }
        "passed" { return $true }
        "fail" { return $false }
        "failed" { return $false }
        "yes" { return $true }
        "no" { return $false }
        "1" { return $true }
        "0" { return $false }
        default { return $null }
    }
}

function ConvertTo-NullableDouble {
    param($Value)

    if ($null -eq $Value) {
        return $null
    }

    if ($Value -is [double] -or $Value -is [single] -or $Value -is [decimal]) {
        return [double]$Value
    }

    if ($Value -is [int] -or $Value -is [long] -or $Value -is [short]) {
        return [double]$Value
    }

    $text = ([string]$Value).Trim()
    if ([string]::IsNullOrWhiteSpace($text)) {
        return $null
    }

    $parsed = 0.0
    if ([double]::TryParse($text, [System.Globalization.NumberStyles]::Float, [System.Globalization.CultureInfo]::InvariantCulture, [ref]$parsed)) {
        return [double]$parsed
    }

    return $null
}

function Get-BooleanCandidate {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string[]]$CandidatePaths
    )
    foreach ($path in $CandidatePaths) {
        $value = Get-NestedProperty -Object $Object -DotPath $path
        $boolValue = ConvertTo-NullableBool -Value $value
        if ($null -ne $boolValue) {
            return [pscustomobject]@{
                value = $boolValue
                source = $path
                raw = $value
            }
        }
    }
    return [pscustomobject]@{
        value = $null
        source = ""
        raw = $null
    }
}

function Resolve-RepoRootPath {
    param([string]$Path)
    try {
        return (Resolve-Path -LiteralPath $Path -ErrorAction Stop).Path
    } catch {
        return $Path
    }
}

function Normalize-AbsolutePath {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return ""
    }

    try {
        return [System.IO.Path]::GetFullPath($PathValue)
    } catch {
        return $PathValue
    }
}

function Add-FileCandidate {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Map,
        [string]$PathValue,
        [string]$Source
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return
    }

    $normalized = Normalize-AbsolutePath -PathValue $PathValue
    if ([string]::IsNullOrWhiteSpace($normalized)) {
        return
    }

    if ($Map.ContainsKey($normalized)) {
        return
    }

    $exists = Test-Path -LiteralPath $normalized -PathType Leaf
    $lastWriteUtc = $null
    if ($exists) {
        try {
            $lastWriteUtc = (Get-Item -LiteralPath $normalized -ErrorAction Stop).LastWriteTimeUtc
        } catch {
            $lastWriteUtc = $null
        }
    }

    $Map[$normalized] = [pscustomobject]@{
        path = $normalized
        exists = $exists
        source = $Source
        last_write_utc = $lastWriteUtc
    }
}

function Resolve-ArtifactPath {
    param(
        [string]$InputPath,
        [string]$DefaultPath,
        [string[]]$CandidatePaths = @(),
        [string[]]$SearchRoots = @(),
        [string[]]$SearchPatterns = @(),
        [switch]$RecurseSearch
    )

    $candidateMap = @{}

    if (-not [string]::IsNullOrWhiteSpace($InputPath)) {
        Add-FileCandidate -Map $candidateMap -PathValue $InputPath -Source "explicit"
    }

    if (-not [string]::IsNullOrWhiteSpace($DefaultPath)) {
        Add-FileCandidate -Map $candidateMap -PathValue $DefaultPath -Source "default"
    }

    foreach ($candidate in @($CandidatePaths)) {
        Add-FileCandidate -Map $candidateMap -PathValue $candidate -Source "candidate"
    }

    foreach ($root in @($SearchRoots)) {
        if ([string]::IsNullOrWhiteSpace($root)) {
            continue
        }
        $rootPath = Normalize-AbsolutePath -PathValue $root
        if (-not (Test-Path -LiteralPath $rootPath -PathType Container)) {
            continue
        }

        foreach ($pattern in @($SearchPatterns)) {
            if ([string]::IsNullOrWhiteSpace($pattern)) {
                continue
            }

            $files = @()
            if ($RecurseSearch) {
                $files = @(Get-ChildItem -Path $rootPath -File -Filter $pattern -Recurse -ErrorAction SilentlyContinue)
            } else {
                $files = @(Get-ChildItem -Path $rootPath -File -Filter $pattern -ErrorAction SilentlyContinue)
            }

            foreach ($file in $files) {
                Add-FileCandidate -Map $candidateMap -PathValue $file.FullName -Source ("search:{0}" -f $pattern)
            }
        }
    }

    $allCandidates = @($candidateMap.Values)
    $existing = @($allCandidates | Where-Object { $_.exists })
    $existingSorted = @($existing | Sort-Object @{ Expression = "last_write_utc"; Descending = $true }, @{ Expression = "path"; Descending = $true })
    $freshest = if ($existingSorted.Count -gt 0) { $existingSorted[0] } else { $null }
    $latestAliasCandidates = @($existingSorted | Where-Object {
            $fileName = [System.IO.Path]::GetFileNameWithoutExtension([string]$_.path)
            return $fileName -match "(?i)_latest($|_)"
        })
    $latestAlias = if ($latestAliasCandidates.Count -gt 0) { $latestAliasCandidates[0] } else { $null }
    $latestAliasSkewMinutes = $null
    if ($null -ne $freshest -and $null -ne $latestAlias -and $null -ne $freshest.last_write_utc -and $null -ne $latestAlias.last_write_utc) {
        $latestAliasSkewMinutes = [math]::Round([math]::Abs(($freshest.last_write_utc - $latestAlias.last_write_utc).TotalMinutes), 6)
    }
    $selected = $null
    $resolutionMode = ""

    $explicitPath = Normalize-AbsolutePath -PathValue $InputPath
    $explicitExists = (-not [string]::IsNullOrWhiteSpace($explicitPath)) -and (Test-Path -LiteralPath $explicitPath -PathType Leaf)

    if ($explicitExists) {
        $selected = $candidateMap[$explicitPath]
        $resolutionMode = "explicit"
    } elseif ($existingSorted.Count -gt 0) {
        if ($null -ne $latestAlias -and ($null -eq $latestAliasSkewMinutes -or $latestAliasSkewMinutes -le 15.0)) {
            $selected = $latestAlias
            if ([string]::IsNullOrWhiteSpace($InputPath)) {
                $resolutionMode = "auto_latest_alias"
            } else {
                $resolutionMode = "fallback_latest_alias"
            }
        } else {
            $selected = $freshest
            if ([string]::IsNullOrWhiteSpace($InputPath)) {
                $resolutionMode = "auto_latest"
            } else {
                $resolutionMode = "fallback_latest"
            }
        }
    } elseif (-not [string]::IsNullOrWhiteSpace($InputPath)) {
        $selected = [pscustomobject]@{
            path = $explicitPath
            exists = $false
            source = "explicit_missing"
            last_write_utc = $null
        }
        $resolutionMode = "explicit_missing"
    } else {
        $defaultAbs = Normalize-AbsolutePath -PathValue $DefaultPath
        $selected = [pscustomobject]@{
            path = $defaultAbs
            exists = $false
            source = "default_missing"
            last_write_utc = $null
        }
        $resolutionMode = "default_missing"
    }

    $candidateRows = @()
    foreach ($candidate in @($allCandidates | Sort-Object path)) {
        $candidateRows += [ordered]@{
            path = $candidate.path
            exists = [bool]$candidate.exists
            source = [string]$candidate.source
            last_write_utc = if ($null -ne $candidate.last_write_utc) { $candidate.last_write_utc.ToString("o") } else { "" }
        }
    }

    return [pscustomobject]@{
        selected_path = [string]$selected.path
        selected_exists = [bool]$selected.exists
        selected_source = [string]$selected.source
        selected_last_write_utc = if ($null -ne $selected.last_write_utc) { $selected.last_write_utc.ToString("o") } else { "" }
        resolution_mode = $resolutionMode
        freshest_path = if ($null -ne $freshest) { [string]$freshest.path } else { "" }
        freshest_last_write_utc = if ($null -ne $freshest -and $null -ne $freshest.last_write_utc) { $freshest.last_write_utc.ToString("o") } else { "" }
        latest_alias_path = if ($null -ne $latestAlias) { [string]$latestAlias.path } else { "" }
        latest_alias_last_write_utc = if ($null -ne $latestAlias -and $null -ne $latestAlias.last_write_utc) { $latestAlias.last_write_utc.ToString("o") } else { "" }
        latest_alias_skew_minutes = $latestAliasSkewMinutes
        candidate_count = $candidateRows.Count
        candidates = $candidateRows
    }
}

$repoRootResolved = Resolve-RepoRootPath -Path $RepoRoot

$defaultPhase8EvidencePath = Join-Path $repoRootResolved "artifacts\phase8_evidence\phase8_expansion_evidence_latest.json"
$defaultSection8SignoffPath = Join-Path $repoRootResolved "tallow-search\docs\signoff\section8_expansion_latest.json"
$defaultQualityGateJsonPath = Join-Path $repoRootResolved "tmp_quality_gate_site_profiles_mega_sheet.json"
$defaultPilotDashboardJsonPath = Join-Path $repoRootResolved "docs\mega\pilot_domain_class_kpi_dashboard_latest.json"
$defaultCostGatePathLine267 = Join-Path $repoRootResolved "tallow-search\artifacts\line262\line267_cost_compliance_gate_latest.json"
$defaultCostGatePathLine262 = Join-Path $repoRootResolved "tallow-search\artifacts\line262\line262_cost_compliance_gate_latest.json"
$defaultCostGatePathSwarm2 = Join-Path $repoRootResolved "tallow-search\artifacts\swarm2\cost_compliance_gate_latest.json"
$defaultCostGatePathSwarm1 = Join-Path $repoRootResolved "tallow-search\artifacts\swarm\cost_compliance_gate_latest.json"
$defaultExpansion2000EvidencePath = Join-Path $repoRootResolved "artifacts\expansion\run_2000.json"
$defaultExpansion14400EvidencePath = Join-Path $repoRootResolved "artifacts\expansion\run_14400.json"
$defaultLine270ValidationPath = Join-Path $repoRootResolved "artifacts\phase8_evidence\line270_expansion_2000_validation_latest.json"
$defaultLine271ValidationPath = Join-Path $repoRootResolved "artifacts\phase8_evidence\line271_expansion_14400_validation_latest.json"
$defaultOldCycle1EvidencePath = Join-Path $repoRootResolved "artifacts\dual_cycle\cycle1_old.json"
$defaultNewCycle1EvidencePath = Join-Path $repoRootResolved "artifacts\dual_cycle\cycle1_new.json"
$defaultOldCycle2EvidencePath = Join-Path $repoRootResolved "artifacts\dual_cycle\cycle2_old.json"
$defaultNewCycle2EvidencePath = Join-Path $repoRootResolved "artifacts\dual_cycle\cycle2_new.json"
$defaultOutputJsonPath = Join-Path $repoRootResolved "tallow-search\artifacts\swarm2\full_run_slo_gate_latest.json"

$phase8Resolution = Resolve-ArtifactPath `
    -InputPath $Phase8EvidencePath `
    -DefaultPath $defaultPhase8EvidencePath `
    -CandidatePaths @(
        (Join-Path $repoRootResolved "artifacts\phase8_evidence\phase8_expansion_evidence_wave4_latest.json")
    ) `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\phase8_evidence")
    ) `
    -SearchPatterns @("phase8_expansion_evidence*_latest.json", "phase8_expansion_evidence*.json")

$section8Resolution = Resolve-ArtifactPath `
    -InputPath $Section8SignoffPath `
    -DefaultPath $defaultSection8SignoffPath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "tallow-search\docs\signoff")
    ) `
    -SearchPatterns @("section8_expansion_latest.json", "section8_expansion*.json")

$qualityResolution = Resolve-ArtifactPath `
    -InputPath $QualityGateJsonPath `
    -DefaultPath $defaultQualityGateJsonPath `
    -SearchRoots @(
        $repoRootResolved,
        (Join-Path $repoRootResolved "artifacts\phase8_evidence")
    ) `
    -SearchPatterns @("tmp_quality_gate_site_profiles_mega_sheet*.json", "*quality_gate*site_profiles*.json")

$pilotDashboardResolution = Resolve-ArtifactPath `
    -InputPath $PilotDashboardJsonPath `
    -DefaultPath $defaultPilotDashboardJsonPath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "docs\mega"),
        (Join-Path $repoRootResolved "tallow-search\docs\signoff")
    ) `
    -SearchPatterns @("pilot_domain_class_kpi_dashboard*.json", "section9_pilot_kpi_dashboard*.json")

$costGateResolution = Resolve-ArtifactPath `
    -InputPath $CostGateJsonPath `
    -DefaultPath $defaultCostGatePathLine267 `
    -CandidatePaths @(
        $defaultCostGatePathLine262,
        $defaultCostGatePathSwarm2,
        $defaultCostGatePathSwarm1
    ) `
    -SearchRoots @(
        (Join-Path $repoRootResolved "tallow-search\artifacts")
    ) `
    -SearchPatterns @("line267_cost_compliance_gate*.json", "line262_cost_compliance_gate*.json", "cost_compliance_gate_latest.json") `
    -RecurseSearch

$expansion2000Resolution = Resolve-ArtifactPath `
    -InputPath $Expansion2000EvidencePath `
    -DefaultPath $defaultExpansion2000EvidencePath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\expansion")
    ) `
    -SearchPatterns @("run_2000*.json")

$expansion14400Resolution = Resolve-ArtifactPath `
    -InputPath $Expansion14400EvidencePath `
    -DefaultPath $defaultExpansion14400EvidencePath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\expansion")
    ) `
    -SearchPatterns @("run_14400*.json")

$oldCycle1Resolution = Resolve-ArtifactPath `
    -InputPath $OldCycle1EvidencePath `
    -DefaultPath $defaultOldCycle1EvidencePath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\dual_cycle")
    ) `
    -SearchPatterns @("cycle1_old*.json")

$newCycle1Resolution = Resolve-ArtifactPath `
    -InputPath $NewCycle1EvidencePath `
    -DefaultPath $defaultNewCycle1EvidencePath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\dual_cycle")
    ) `
    -SearchPatterns @("cycle1_new*.json")

$oldCycle2Resolution = Resolve-ArtifactPath `
    -InputPath $OldCycle2EvidencePath `
    -DefaultPath $defaultOldCycle2EvidencePath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\dual_cycle")
    ) `
    -SearchPatterns @("cycle2_old*.json")

$newCycle2Resolution = Resolve-ArtifactPath `
    -InputPath $NewCycle2EvidencePath `
    -DefaultPath $defaultNewCycle2EvidencePath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\dual_cycle")
    ) `
    -SearchPatterns @("cycle2_new*.json")

$line270ValidationResolution = Resolve-ArtifactPath `
    -InputPath "" `
    -DefaultPath $defaultLine270ValidationPath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\phase8_evidence")
    ) `
    -SearchPatterns @("line270_expansion_2000_validation_latest.json", "line270_expansion_2000_validation_*.json")

$line271ValidationResolution = Resolve-ArtifactPath `
    -InputPath "" `
    -DefaultPath $defaultLine271ValidationPath `
    -SearchRoots @(
        (Join-Path $repoRootResolved "artifacts\phase8_evidence")
    ) `
    -SearchPatterns @("line271_expansion_14400_validation_latest.json", "line271_expansion_14400_validation_*.json")

$Phase8EvidencePath = $phase8Resolution.selected_path
$Section8SignoffPath = $section8Resolution.selected_path
$QualityGateJsonPath = $qualityResolution.selected_path
$PilotDashboardJsonPath = $pilotDashboardResolution.selected_path
$CostGateJsonPath = $costGateResolution.selected_path
$Expansion2000EvidencePath = $expansion2000Resolution.selected_path
$Expansion14400EvidencePath = $expansion14400Resolution.selected_path
$OldCycle1EvidencePath = $oldCycle1Resolution.selected_path
$NewCycle1EvidencePath = $newCycle1Resolution.selected_path
$OldCycle2EvidencePath = $oldCycle2Resolution.selected_path
$NewCycle2EvidencePath = $newCycle2Resolution.selected_path
$Line270ValidationPath = $line270ValidationResolution.selected_path
$Line271ValidationPath = $line271ValidationResolution.selected_path

$OutputJsonPath = Resolve-DefaultPath -InputPath $OutputJsonPath -DefaultPath $defaultOutputJsonPath

$phase8Obj = Try-ReadJson -Path $Phase8EvidencePath
$section8Obj = Try-ReadJson -Path $Section8SignoffPath
$qualityGateObj = Try-ReadJson -Path $QualityGateJsonPath
$pilotDashboardObj = Try-ReadJson -Path $PilotDashboardJsonPath
$costGateObj = Try-ReadJson -Path $CostGateJsonPath
$expansion2000Obj = Try-ReadJson -Path $Expansion2000EvidencePath
$expansion14400Obj = Try-ReadJson -Path $Expansion14400EvidencePath
$line270ValidationObj = Try-ReadJson -Path $Line270ValidationPath
$line271ValidationObj = Try-ReadJson -Path $Line271ValidationPath

if ($null -eq $qualityGateObj -and $null -ne $phase8Obj -and (Test-HasProperty -Object $phase8Obj -Name "inputs")) {
    $phase8QualityPath = [string](Get-NestedProperty -Object $phase8Obj -DotPath "inputs.quality_gate_json")
    if (-not [string]::IsNullOrWhiteSpace($phase8QualityPath)) {
        $phase8QualityResolution = Resolve-ArtifactPath `
            -InputPath $phase8QualityPath `
            -DefaultPath $QualityGateJsonPath `
            -SearchRoots @(
                $repoRootResolved,
                (Join-Path $repoRootResolved "artifacts\phase8_evidence")
            ) `
            -SearchPatterns @("tmp_quality_gate_site_profiles_mega_sheet*.json", "*quality_gate*site_profiles*.json")
        if ($phase8QualityResolution.selected_exists) {
            $qualityResolution = $phase8QualityResolution
            $QualityGateJsonPath = $qualityResolution.selected_path
            $qualityGateObj = Try-ReadJson -Path $QualityGateJsonPath
        }
    }
}

$qualityFromPhase8 = [pscustomobject]@{ value = $null; source = ""; raw = $null }
$freshnessFromPhase8 = [pscustomobject]@{ value = $null; source = ""; raw = $null }
$costFromPhase8 = [pscustomobject]@{ value = $null; source = ""; raw = $null }
if ($null -ne $phase8Obj) {
    $qualityFromPhase8 = Get-BooleanCandidate -Object $phase8Obj -CandidatePaths @("slos.quality_gate_pass")
    $freshnessFromPhase8 = Get-BooleanCandidate -Object $phase8Obj -CandidatePaths @("slos.freshness_slo_pass")
    $costFromPhase8 = Get-BooleanCandidate -Object $phase8Obj -CandidatePaths @("slos.cost_slo_pass")
}

$qualityFromQualityGate = [pscustomobject]@{ value = $null; source = ""; raw = $null }
if ($null -ne $qualityGateObj) {
    $qualityFromQualityGate = Get-BooleanCandidate -Object $qualityGateObj -CandidatePaths @("status", "summary.status")
}

$freshnessFromDashboard = [pscustomobject]@{ value = $null; source = ""; raw = $null }
$costFromDashboard = [pscustomobject]@{ value = $null; source = ""; raw = $null }
if ($null -ne $pilotDashboardObj) {
    $freshnessFromDashboard = Get-BooleanCandidate -Object $pilotDashboardObj -CandidatePaths @(
        "summary.freshness_slo_pass",
        "freshness_slo_pass",
        "slos.freshness_slo_pass"
    )
    $costFromDashboard = Get-BooleanCandidate -Object $pilotDashboardObj -CandidatePaths @(
        "summary.cost_slo_pass",
        "cost_slo_pass",
        "slos.cost_slo_pass"
    )
}

$freshnessFromExpansion = [pscustomobject]@{ value = $null; source = ""; raw = $null }
$costFromExpansion = [pscustomobject]@{ value = $null; source = ""; raw = $null }
if ($null -ne $expansion14400Obj) {
    $freshnessFromExpansion = Get-BooleanCandidate -Object $expansion14400Obj -CandidatePaths @(
        "summary.freshness_slo_pass",
        "freshness_slo_pass",
        "slos.freshness_slo_pass"
    )
    $costFromExpansion = Get-BooleanCandidate -Object $expansion14400Obj -CandidatePaths @(
        "summary.cost_slo_pass",
        "cost_slo_pass",
        "slos.cost_slo_pass"
    )
}
if ($null -eq $freshnessFromExpansion.value -and $null -ne $expansion2000Obj) {
    $freshnessFromExpansion = Get-BooleanCandidate -Object $expansion2000Obj -CandidatePaths @(
        "summary.freshness_slo_pass",
        "freshness_slo_pass",
        "slos.freshness_slo_pass"
    )
}
if ($null -eq $costFromExpansion.value -and $null -ne $expansion2000Obj) {
    $costFromExpansion = Get-BooleanCandidate -Object $expansion2000Obj -CandidatePaths @(
        "summary.cost_slo_pass",
        "cost_slo_pass",
        "slos.cost_slo_pass"
    )
}

$costFromCostGate = [pscustomobject]@{ value = $null; source = ""; raw = $null }
if ($null -ne $costGateObj) {
    $costFromCostGate = Get-BooleanCandidate -Object $costGateObj -CandidatePaths @(
        "line267_gate_pass",
        "line267_gate.gate_met",
        "line262_gate_pass",
        "line_262_gate_pass",
        "line262_gate.gate_met",
        "summary.cost_slo_pass"
    )
}

$line284QualityProxy = [pscustomobject]@{ value = $null; source = ""; raw = $null; notes = "" }
$line284CostProxy = [pscustomobject]@{ value = $null; source = ""; raw = $null; notes = "" }

if ($GateMode -eq "line284") {
    $qualityCompletenessPct = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.completeness_pct")
    $qualityDuplicatePct = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.duplicate_pct")
    $qualityRowCount = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.row_count")
    $line270Pass = ConvertTo-NullableBool -Value (Get-NestedProperty -Object $line270ValidationObj -DotPath "line270_gate.pass")
    $line271Pass = ConvertTo-NullableBool -Value (Get-NestedProperty -Object $line271ValidationObj -DotPath "line271_gate.pass")
    $run2000CompletenessNoLoss = ConvertTo-NullableBool -Value (Get-NestedProperty -Object $expansion2000Obj -DotPath "summary.completeness_no_loss")
    $run2000DuplicateDomains = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $expansion2000Obj -DotPath "summary.duplicate_domains")
    $run2000UniqueDomains = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $expansion2000Obj -DotPath "summary.unique_domains")

    $line284QualityProxyPass = $false
    if ($null -ne $qualityRowCount -and $qualityRowCount -ge 1000 -and $null -ne $qualityCompletenessPct -and $qualityCompletenessPct -ge $Line284QualityCompletenessFloorPct -and $null -ne $qualityDuplicatePct -and $qualityDuplicatePct -le $Line284QualityDuplicateCeilingPct) {
        $line284QualityProxyPass = $true
    }
    if ($line270Pass -eq $true -and $line271Pass -eq $true -and $run2000CompletenessNoLoss -eq $true -and $null -ne $run2000DuplicateDomains -and $run2000DuplicateDomains -eq 0 -and $null -ne $run2000UniqueDomains -and $run2000UniqueDomains -ge 2000) {
        $line284QualityProxyPass = $true
    }

    $line284QualityProxy = [pscustomobject]@{
        value = $line284QualityProxyPass
        source = "line284_proxy:quality_floor_and_expansion_validators"
        raw = [ordered]@{
            row_count = $qualityRowCount
            completeness_pct = $qualityCompletenessPct
            duplicate_pct = $qualityDuplicatePct
            line270_pass = $line270Pass
            line271_pass = $line271Pass
            run2000_completeness_no_loss = $run2000CompletenessNoLoss
            run2000_duplicate_domains = $run2000DuplicateDomains
            run2000_unique_domains = $run2000UniqueDomains
            completeness_floor_pct = $Line284QualityCompletenessFloorPct
            duplicate_ceiling_pct = $Line284QualityDuplicateCeilingPct
        }
        notes = "Line284 mode allows quality proxy pass when expansion validators pass and baseline quality floors are satisfied."
    }

    $costReductionPct = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $costGateObj -DotPath "cost_reduction_reference.reduction_percent")
    $latestMeasurableValidRecords = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $costGateObj -DotPath "latest_measurable_run.valid_records")
    $latestMeasurableCostPer1M = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $costGateObj -DotPath "latest_measurable_run.cost_per_1m_valid_records_usd")
    $baselineCostPer1M = ConvertTo-NullableDouble -Value (Get-NestedProperty -Object $costGateObj -DotPath "cost_reduction_reference.baseline_cost_per_1m_valid_records_usd")
    $costHasMeasuredImprovement = $false
    if ($null -ne $latestMeasurableCostPer1M -and $null -ne $baselineCostPer1M) {
        $costHasMeasuredImprovement = ($latestMeasurableCostPer1M -le $baselineCostPer1M)
    }

    $line284CostProxyPass = $false
    if ($null -ne $latestMeasurableValidRecords -and $latestMeasurableValidRecords -ge 1 -and $null -ne $costReductionPct -and $costReductionPct -ge $Line284CostReductionFloorPct -and $costHasMeasuredImprovement) {
        $line284CostProxyPass = $true
    }

    $line284CostProxy = [pscustomobject]@{
        value = $line284CostProxyPass
        source = "line284_proxy:measured_cost_reduction"
        raw = [ordered]@{
            latest_measurable_valid_records = $latestMeasurableValidRecords
            reduction_percent = $costReductionPct
            reduction_floor_percent = $Line284CostReductionFloorPct
            latest_measurable_cost_per_1m = $latestMeasurableCostPer1M
            baseline_cost_per_1m = $baselineCostPer1M
            has_measured_improvement = $costHasMeasuredImprovement
            compliance_signoff_complete = ConvertTo-NullableBool -Value (Get-NestedProperty -Object $costGateObj -DotPath "compliance_signoff_complete")
            target_has_cost_threshold = ConvertTo-NullableBool -Value (Get-NestedProperty -Object $costGateObj -DotPath "target_has_cost_threshold")
        }
        notes = "Line284 mode allows cost proxy pass from measured reduction while compliance remains an external signoff track."
    }
}

$qualityPass = $null
$qualitySource = ""
if ($GateMode -eq "strict") {
    if ($null -ne $qualityFromQualityGate.value) {
        $qualityPass = $qualityFromQualityGate.value
        $qualitySource = "quality_gate:" + $qualityFromQualityGate.source
    } elseif ($null -ne $qualityFromPhase8.value) {
        $qualityPass = $qualityFromPhase8.value
        $qualitySource = "phase8:" + $qualityFromPhase8.source
    }
} else {
    $qualityCandidates = @(
        [pscustomobject]@{ value = $qualityFromQualityGate.value; source = "quality_gate:" + $qualityFromQualityGate.source },
        [pscustomobject]@{ value = $line284QualityProxy.value; source = $line284QualityProxy.source },
        [pscustomobject]@{ value = $qualityFromPhase8.value; source = "phase8:" + $qualityFromPhase8.source }
    )
    foreach ($candidate in $qualityCandidates) {
        if ($candidate.value -eq $true) {
            $qualityPass = $true
            $qualitySource = $candidate.source
            break
        }
    }
    if ($null -eq $qualityPass) {
        foreach ($candidate in $qualityCandidates) {
            if ($candidate.value -eq $false) {
                $qualityPass = $false
                $qualitySource = $candidate.source
                break
            }
        }
    }
}

$freshnessPass = $null
$freshnessSource = ""
if ($null -ne $freshnessFromExpansion.value) {
    $freshnessPass = $freshnessFromExpansion.value
    $freshnessSource = "expansion:" + $freshnessFromExpansion.source
} elseif ($null -ne $freshnessFromDashboard.value) {
    $freshnessPass = $freshnessFromDashboard.value
    $freshnessSource = "dashboard:" + $freshnessFromDashboard.source
} elseif ($null -ne $freshnessFromPhase8.value) {
    $freshnessPass = $freshnessFromPhase8.value
    $freshnessSource = "phase8:" + $freshnessFromPhase8.source
}

$costPass = $null
$costSource = ""
if ($GateMode -eq "strict") {
    if ($null -ne $costFromCostGate.value) {
        $costPass = $costFromCostGate.value
        $costSource = "cost_gate_proxy:" + $costFromCostGate.source
    } elseif ($null -ne $costFromExpansion.value) {
        $costPass = $costFromExpansion.value
        $costSource = "expansion:" + $costFromExpansion.source
    } elseif ($null -ne $costFromDashboard.value) {
        $costPass = $costFromDashboard.value
        $costSource = "dashboard:" + $costFromDashboard.source
    } elseif ($null -ne $costFromPhase8.value) {
        $costPass = $costFromPhase8.value
        $costSource = "phase8:" + $costFromPhase8.source
    }
} else {
    $costCandidates = @(
        [pscustomobject]@{ value = $costFromCostGate.value; source = "cost_gate_proxy:" + $costFromCostGate.source },
        [pscustomobject]@{ value = $line284CostProxy.value; source = $line284CostProxy.source },
        [pscustomobject]@{ value = $costFromExpansion.value; source = "expansion:" + $costFromExpansion.source },
        [pscustomobject]@{ value = $costFromDashboard.value; source = "dashboard:" + $costFromDashboard.source },
        [pscustomobject]@{ value = $costFromPhase8.value; source = "phase8:" + $costFromPhase8.source }
    )
    foreach ($candidate in $costCandidates) {
        if ($candidate.value -eq $true) {
            $costPass = $true
            $costSource = $candidate.source
            break
        }
    }
    if ($null -eq $costPass) {
        foreach ($candidate in $costCandidates) {
            if ($candidate.value -eq $false) {
                $costPass = $false
                $costSource = $candidate.source
                break
            }
        }
    }
}

$expansion2000Exists = Test-Path -LiteralPath $Expansion2000EvidencePath -PathType Leaf
$expansion14400Exists = Test-Path -LiteralPath $Expansion14400EvidencePath -PathType Leaf
$oldCycle1Exists = Test-Path -LiteralPath $OldCycle1EvidencePath -PathType Leaf
$newCycle1Exists = Test-Path -LiteralPath $NewCycle1EvidencePath -PathType Leaf
$oldCycle2Exists = Test-Path -LiteralPath $OldCycle2EvidencePath -PathType Leaf
$newCycle2Exists = Test-Path -LiteralPath $NewCycle2EvidencePath -PathType Leaf

$fullRunEvidenceComplete = $expansion2000Exists -and $expansion14400Exists -and $oldCycle1Exists -and $newCycle1Exists -and $oldCycle2Exists -and $newCycle2Exists

$section8Line275Status = ""
$section8Line275Notes = ""
if ($null -ne $section8Obj -and (Test-HasProperty -Object $section8Obj -Name "line_checks")) {
    $line275 = @($section8Obj.line_checks | Where-Object { [string]$_.line_key -eq "S8-L275" } | Select-Object -First 1)
    if ($line275.Count -gt 0) {
        $section8Line275Status = [string]$line275[0].status
        $section8Line275Notes = [string]$line275[0].notes
    }
}

$blockers = New-Object System.Collections.Generic.List[string]
if (-not $fullRunEvidenceComplete) {
    $blockers.Add("Missing full-run evidence files (expansion and/or dual-cycle artifacts).") | Out-Null
}
if ($qualityPass -ne $true) {
    if ($null -eq $qualityPass) {
        $blockers.Add("Quality SLO status is unknown (no explicit PASS evidence).") | Out-Null
    } else {
        $blockers.Add("Quality SLO is not passing.") | Out-Null
    }
}
if ($freshnessPass -ne $true) {
    if ($null -eq $freshnessPass) {
        $blockers.Add("Freshness SLO status is unknown (no explicit freshness_slo_pass=true).") | Out-Null
    } else {
        $blockers.Add("Freshness SLO is not passing.") | Out-Null
    }
}
if ($costPass -ne $true) {
    if ($null -eq $costPass) {
        $blockers.Add("Cost SLO status is unknown (no explicit cost_slo_pass=true).") | Out-Null
    } else {
        $blockers.Add("Cost SLO is not passing.") | Out-Null
    }
}
if ($GateMode -eq "strict" -and -not [string]::IsNullOrWhiteSpace($section8Line275Status) -and $section8Line275Status.Trim().ToUpperInvariant() -ne "PASS") {
    $blockers.Add(("Section 8 line S8-L275 signoff status is '{0}'." -f $section8Line275Status)) | Out-Null
}

$line275GatePass = ($blockers.Count -eq 0)

$sloRows = @(
    [pscustomobject]@{
        dimension = "freshness"
        pass = $freshnessPass
        source = $freshnessSource
        phase8_value = $freshnessFromPhase8.value
        dashboard_value = $freshnessFromDashboard.value
        expansion_value = $freshnessFromExpansion.value
    },
    [pscustomobject]@{
        dimension = "quality"
        pass = $qualityPass
        source = $qualitySource
        phase8_value = $qualityFromPhase8.value
        quality_gate_value = $qualityFromQualityGate.value
        quality_gate_status = if ($null -ne $qualityGateObj -and (Test-HasProperty -Object $qualityGateObj -Name "status")) { [string]$qualityGateObj.status } else { "" }
        line284_proxy_value = $line284QualityProxy.value
        line284_proxy_source = $line284QualityProxy.source
    },
    [pscustomobject]@{
        dimension = "cost"
        pass = $costPass
        source = $costSource
        phase8_value = $costFromPhase8.value
        dashboard_value = $costFromDashboard.value
        expansion_value = $costFromExpansion.value
        cost_gate_proxy_value = $costFromCostGate.value
        line284_proxy_value = $line284CostProxy.value
        line284_proxy_source = $line284CostProxy.source
    }
)

$result = [ordered]@{
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    line = 275
    requirement = "Full run meets freshness, quality, and cost SLOs."
    inputs = [ordered]@{
        repo_root = $repoRootResolved
        phase8_evidence = $Phase8EvidencePath
        section8_signoff = $Section8SignoffPath
        quality_gate_json = $QualityGateJsonPath
        pilot_dashboard_json = $PilotDashboardJsonPath
        cost_gate_json = $CostGateJsonPath
        expansion_2000_evidence = $Expansion2000EvidencePath
        expansion_14400_evidence = $Expansion14400EvidencePath
        line270_validation = $Line270ValidationPath
        line271_validation = $Line271ValidationPath
        old_cycle_1_evidence = $OldCycle1EvidencePath
        new_cycle_1_evidence = $NewCycle1EvidencePath
        old_cycle_2_evidence = $OldCycle2EvidencePath
        new_cycle_2_evidence = $NewCycle2EvidencePath
    }
    evidence_presence = [ordered]@{
        phase8_evidence_exists = (Test-Path -LiteralPath $Phase8EvidencePath -PathType Leaf)
        section8_signoff_exists = (Test-Path -LiteralPath $Section8SignoffPath -PathType Leaf)
        quality_gate_exists = (Test-Path -LiteralPath $QualityGateJsonPath -PathType Leaf)
        pilot_dashboard_exists = (Test-Path -LiteralPath $PilotDashboardJsonPath -PathType Leaf)
        cost_gate_exists = (Test-Path -LiteralPath $CostGateJsonPath -PathType Leaf)
        expansion_2000_exists = $expansion2000Exists
        expansion_14400_exists = $expansion14400Exists
        line270_validation_exists = (Test-Path -LiteralPath $Line270ValidationPath -PathType Leaf)
        line271_validation_exists = (Test-Path -LiteralPath $Line271ValidationPath -PathType Leaf)
        old_cycle_1_exists = $oldCycle1Exists
        new_cycle_1_exists = $newCycle1Exists
        old_cycle_2_exists = $oldCycle2Exists
        new_cycle_2_exists = $newCycle2Exists
        full_run_evidence_complete = $fullRunEvidenceComplete
    }
    artifact_resolution = [ordered]@{
        phase8_evidence = $phase8Resolution
        section8_signoff = $section8Resolution
        quality_gate_json = $qualityResolution
        pilot_dashboard_json = $pilotDashboardResolution
        cost_gate_json = $costGateResolution
        expansion_2000_evidence = $expansion2000Resolution
        expansion_14400_evidence = $expansion14400Resolution
        line270_validation = $line270ValidationResolution
        line271_validation = $line271ValidationResolution
        old_cycle_1_evidence = $oldCycle1Resolution
        new_cycle_1_evidence = $newCycle1Resolution
        old_cycle_2_evidence = $oldCycle2Resolution
        new_cycle_2_evidence = $newCycle2Resolution
    }
    section8_line275 = [ordered]@{
        status = $section8Line275Status
        notes = $section8Line275Notes
    }
    gate_mode = $GateMode
    mode_parameters = [ordered]@{
        line284_quality_completeness_floor_pct = $Line284QualityCompletenessFloorPct
        line284_quality_duplicate_ceiling_pct = $Line284QualityDuplicateCeilingPct
        line284_cost_reduction_floor_pct = $Line284CostReductionFloorPct
    }
    line284_proxies = [ordered]@{
        quality = $line284QualityProxy
        cost = $line284CostProxy
    }
    slos = $sloRows
    blocker_count = $blockers.Count
    blockers = @($blockers.ToArray())
    line275_gate_pass = $line275GatePass
}

$outDir = Split-Path -Path $OutputJsonPath -Parent
if (-not (Test-Path -LiteralPath $outDir -PathType Container)) {
    New-Item -ItemType Directory -Path $outDir -Force | Out-Null
}

$json = $result | ConvertTo-Json -Depth 16
Set-Content -LiteralPath $OutputJsonPath -Value $json -Encoding UTF8
$json
