[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$WaveTag = "wave4",
    [string]$OutputDir = "E:\Nixe\artifacts\phase8_evidence",
    [string]$UniverseCsvPath = "E:\Nixe\site_profiles_mega_sheet.csv",
    [string]$ClassifiedCsvPath = "E:\Nixe\tmp_site_profiles_mega_sheet_classified.csv",
    [string]$QualityGateJsonPath = "E:\Nixe\tmp_quality_gate_site_profiles_mega_sheet.json",
    [string]$PilotRoutingReportPath = "E:\Nixe\docs\mega\pilot_domain_class_kpi_dashboard_latest.json",
    [string]$Expansion2000EvidencePath = "E:\Nixe\artifacts\expansion\run_2000.json",
    [string]$Expansion14400EvidencePath = "E:\Nixe\artifacts\expansion\run_14400.json",
    [string]$OldCycle1EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle1_old.json",
    [string]$NewCycle1EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle1_new.json",
    [string]$OldCycle2EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle2_old.json",
    [string]$NewCycle2EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle2_new.json",
    [switch]$Execute,
    [switch]$SkipMegaSheet,
    [switch]$SkipQualityGate,
    [switch]$SkipPilotDashboard
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Test-ExistingPath {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Test-Path -LiteralPath $Path -PathType Leaf)
}

function Get-Phase8LineStatus {
    param(
        [Parameter(Mandatory = $true)][string]$Phase8JsonPath,
        [Parameter(Mandatory = $true)][string]$LineKey
    )

    if (-not (Test-ExistingPath -Path $Phase8JsonPath)) {
        return [pscustomobject]@{
            line_key = $LineKey
            status = "missing_phase8_evidence"
            notes = "phase8 evidence file not found"
        }
    }

    $doc = Get-Content -LiteralPath $Phase8JsonPath -Raw | ConvertFrom-Json
    $line = @($doc.line_results | Where-Object { [string]$_.line_key -eq $LineKey } | Select-Object -First 1)
    if ($line.Count -eq 0) {
        return [pscustomobject]@{
            line_key = $LineKey
            status = "line_key_not_found"
            notes = "line not present in phase8 evidence"
        }
    }

    return [pscustomobject]@{
        line_key = [string]$line[0].line_key
        status = [string]$line[0].verified_status
        notes = [string]$line[0].notes
    }
}

function Invoke-Step {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][scriptblock]$Action
    )
    Write-Host ("[STEP] {0}" -f $Name)
    & $Action
}

$scriptsDir = Join-Path $RepoRoot "scripts"
$buildMegaSheetScript = Join-Path $scriptsDir "build_site_profiles_mega_sheet.ps1"
$qualityGateScript = Join-Path $scriptsDir "quality_gate_all_sites.ps1"
$buildPhase8Script = Join-Path $scriptsDir "build_phase8_expansion_evidence.ps1"
$buildPilotDashboardScript = Join-Path $scriptsDir "build_scan_mega_rollup.ps1"

$phase8LatestJson = Join-Path $OutputDir "phase8_expansion_evidence_latest.json"
$pilotWaveCsv = Join-Path $OutputDir ("pilot_domains_200_{0}.csv" -f $WaveTag)
$baselineSnapshotPath = "E:\Nixe\artifacts\bench\baseline\baseline_snapshot_latest.json"
$pilotDashboardDir = "E:\Nixe\docs\mega"
$section9Dir = "E:\Nixe\tallow-search\docs\signoff"

$commandSet = @(
    "powershell -NoProfile -ExecutionPolicy Bypass -File `"$buildMegaSheetScript`"",
    "powershell -NoProfile -ExecutionPolicy Bypass -File `"$qualityGateScript`" -InputCsvPath `"$UniverseCsvPath`" -MinCompletenessPct 95 -MaxDuplicatePct 1 -MaxStalenessDays 14 -OutputJsonPath `"$QualityGateJsonPath`"",
    "powershell -NoProfile -ExecutionPolicy Bypass -File `"$buildPhase8Script`" -UniverseCsvPath `"$UniverseCsvPath`" -ClassifiedCsvPath `"$ClassifiedCsvPath`" -QualityGateJsonPath `"$QualityGateJsonPath`" -PilotRoutingReportPath `"$PilotRoutingReportPath`" -Expansion2000EvidencePath `"$Expansion2000EvidencePath`" -Expansion14400EvidencePath `"$Expansion14400EvidencePath`" -OldCycle1EvidencePath `"$OldCycle1EvidencePath`" -NewCycle1EvidencePath `"$NewCycle1EvidencePath`" -OldCycle2EvidencePath `"$OldCycle2EvidencePath`" -NewCycle2EvidencePath `"$NewCycle2EvidencePath`" -WaveTag `"$WaveTag`" -OutputDir `"$OutputDir`"",
    "powershell -NoProfile -ExecutionPolicy Bypass -File `"$buildPilotDashboardScript`" -ProfileSheet `"$UniverseCsvPath`" -PilotCohortCsv `"$pilotWaveCsv`" -BenchBaselineJson `"$baselineSnapshotPath`" -DashboardDir `"$pilotDashboardDir`" -DashboardBaseName pilot_domain_class_kpi_dashboard_latest -Section9Dir `"$section9Dir`""
)

if (-not $Execute.IsPresent) {
    Write-Host "[MODE] Dry-run (no writes)"
    Write-Host ""
    Write-Host "[Command Set]"
    foreach ($cmd in $commandSet) {
        Write-Host $cmd
    }

    $line270 = Get-Phase8LineStatus -Phase8JsonPath $phase8LatestJson -LineKey "8.expand_to_2000_after_kpi_pass"
    $line271 = Get-Phase8LineStatus -Phase8JsonPath $phase8LatestJson -LineKey "8.expand_to_14400_after_stability_window"

    $summary = [ordered]@{
        generated_at_utc = [DateTime]::UtcNow.ToString("o")
        mode = "dry_run"
        wave_tag = $WaveTag
        key_inputs = [ordered]@{
            universe_csv_exists = (Test-ExistingPath -Path $UniverseCsvPath)
            classified_csv_exists = (Test-ExistingPath -Path $ClassifiedCsvPath)
            pilot_dashboard_exists = (Test-ExistingPath -Path $PilotRoutingReportPath)
            expansion_2000_evidence_exists = (Test-ExistingPath -Path $Expansion2000EvidencePath)
            expansion_14400_evidence_exists = (Test-ExistingPath -Path $Expansion14400EvidencePath)
            old_cycle_1_exists = (Test-ExistingPath -Path $OldCycle1EvidencePath)
            new_cycle_1_exists = (Test-ExistingPath -Path $NewCycle1EvidencePath)
            old_cycle_2_exists = (Test-ExistingPath -Path $OldCycle2EvidencePath)
            new_cycle_2_exists = (Test-ExistingPath -Path $NewCycle2EvidencePath)
        }
        line_270 = $line270
        line_271 = $line271
    }
    $summary | ConvertTo-Json -Depth 8
    exit 0
}

if (-not $SkipMegaSheet.IsPresent) {
    Invoke-Step -Name "build mega site profile sheet" -Action {
        & $buildMegaSheetScript
    }
}

if (-not $SkipQualityGate.IsPresent) {
    Invoke-Step -Name "run site profile quality gate" -Action {
        & $qualityGateScript `
            -InputCsvPath $UniverseCsvPath `
            -MinCompletenessPct 95 `
            -MaxDuplicatePct 1 `
            -MaxStalenessDays 14 `
            -OutputJsonPath $QualityGateJsonPath
    }
}

if (-not (Test-ExistingPath -Path $pilotWaveCsv)) {
    Invoke-Step -Name "bootstrap phase8 cohorts for pilot CSV" -Action {
        & $buildPhase8Script `
            -UniverseCsvPath $UniverseCsvPath `
            -ClassifiedCsvPath $ClassifiedCsvPath `
            -QualityGateJsonPath $QualityGateJsonPath `
            -PilotRoutingReportPath $PilotRoutingReportPath `
            -WaveTag $WaveTag `
            -OutputDir $OutputDir
    }
}

if (-not $SkipPilotDashboard.IsPresent) {
    Invoke-Step -Name "refresh pilot KPI dashboard" -Action {
        & $buildPilotDashboardScript `
            -ProfileSheet $UniverseCsvPath `
            -PilotCohortCsv $pilotWaveCsv `
            -BenchBaselineJson $baselineSnapshotPath `
            -DashboardDir $pilotDashboardDir `
            -DashboardBaseName "pilot_domain_class_kpi_dashboard_latest" `
            -Section9Dir $section9Dir
    }
}

Invoke-Step -Name "rebuild phase8 evidence with gate paths" -Action {
    & $buildPhase8Script `
        -UniverseCsvPath $UniverseCsvPath `
        -ClassifiedCsvPath $ClassifiedCsvPath `
        -QualityGateJsonPath $QualityGateJsonPath `
        -PilotRoutingReportPath $PilotRoutingReportPath `
        -Expansion2000EvidencePath $Expansion2000EvidencePath `
        -Expansion14400EvidencePath $Expansion14400EvidencePath `
        -OldCycle1EvidencePath $OldCycle1EvidencePath `
        -NewCycle1EvidencePath $NewCycle1EvidencePath `
        -OldCycle2EvidencePath $OldCycle2EvidencePath `
        -NewCycle2EvidencePath $NewCycle2EvidencePath `
        -WaveTag $WaveTag `
        -OutputDir $OutputDir
}

$line270 = Get-Phase8LineStatus -Phase8JsonPath $phase8LatestJson -LineKey "8.expand_to_2000_after_kpi_pass"
$line271 = Get-Phase8LineStatus -Phase8JsonPath $phase8LatestJson -LineKey "8.expand_to_14400_after_stability_window"

$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    mode = "execute"
    wave_tag = $WaveTag
    phase8_latest_json = $phase8LatestJson
    line_270 = $line270
    line_271 = $line271
}

$result | ConvertTo-Json -Depth 8
