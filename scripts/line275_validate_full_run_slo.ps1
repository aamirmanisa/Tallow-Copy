[CmdletBinding()]
param(
    [string]$RepoRoot = "E:\Nixe",
    [string]$GateJsonPath = "",
    [string]$ValidationJsonPath = "",
    [string]$ReportPath = "",
    [ValidateSet("strict", "line284")]
    [string]$GateMode = "strict"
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

function Resolve-SafePath {
    param([string]$Path)
    try {
        return (Resolve-Path -LiteralPath $Path -ErrorAction Stop).Path
    } catch {
        return $Path
    }
}

function Ensure-ParentDirectory {
    param([string]$Path)
    $parent = Split-Path -Path $Path -Parent
    if (-not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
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

function Get-SloRow {
    param(
        [Parameter(Mandatory = $true)]$GateObject,
        [Parameter(Mandatory = $true)][string]$Dimension
    )
    if (-not (Test-HasProperty -Object $GateObject -Name "slos")) {
        return $null
    }
    $rows = @($GateObject.slos)
    $match = @($rows | Where-Object { [string](Get-NestedProperty -Object $_ -DotPath "dimension") -eq $Dimension } | Select-Object -First 1)
    if ($match.Count -eq 0) {
        return $null
    }
    return $match[0]
}

function Select-FirstNonNull {
    param([object[]]$Values)
    foreach ($value in $Values) {
        if ($null -ne $value) {
            return $value
        }
    }
    return $null
}

function Normalize-PathList {
    param([object[]]$Candidates)
    $out = New-Object System.Collections.Generic.List[string]
    foreach ($candidate in $Candidates) {
        if ($null -eq $candidate) {
            continue
        }
        $text = [string]$candidate
        if ([string]::IsNullOrWhiteSpace($text)) {
            continue
        }
        if (-not $out.Contains($text)) {
            $out.Add($text) | Out-Null
        }
    }
    return @($out.ToArray())
}

function Format-Value {
    param($Value)
    if ($null -eq $Value) {
        return "null"
    }
    if ($Value -is [bool]) {
        if ($Value) { return "true" }
        return "false"
    }
    if ($Value -is [double] -or $Value -is [single] -or $Value -is [decimal]) {
        return ([string]::Format([System.Globalization.CultureInfo]::InvariantCulture, "{0}", $Value))
    }
    if ($Value -is [int] -or $Value -is [long]) {
        return ([string]$Value)
    }
    return ([string]$Value).Replace("|", "\|")
}

$repoRootResolved = Resolve-SafePath -Path $RepoRoot
$phase8EvidenceDir = Join-Path $repoRootResolved "artifacts\phase8_evidence"
$defaultGateJsonPath = Join-Path $phase8EvidenceDir "line275_full_run_slo_gate_latest.json"
$defaultValidationJsonPath = Join-Path $phase8EvidenceDir "line275_full_run_slo_validation_latest.json"
$defaultReportPath = Join-Path $repoRootResolved "tallow-search\artifacts\swarm3\U11_line275.md"

$GateJsonPath = Resolve-DefaultPath -InputPath $GateJsonPath -DefaultPath $defaultGateJsonPath
$ValidationJsonPath = Resolve-DefaultPath -InputPath $ValidationJsonPath -DefaultPath $defaultValidationJsonPath
$ReportPath = Resolve-DefaultPath -InputPath $ReportPath -DefaultPath $defaultReportPath

Ensure-ParentDirectory -Path $GateJsonPath
Ensure-ParentDirectory -Path $ValidationJsonPath
Ensure-ParentDirectory -Path $ReportPath

$fullRunGateScriptPath = Join-Path $repoRootResolved "scripts\full_run_slo_gate.ps1"
if (-not (Test-Path -LiteralPath $fullRunGateScriptPath -PathType Leaf)) {
    throw "Required script not found: $fullRunGateScriptPath"
}

# Reuse the canonical full-run gate logic and materialize line275-specific outputs.
& $fullRunGateScriptPath -RepoRoot $repoRootResolved -OutputJsonPath $GateJsonPath -GateMode $GateMode | Out-Null

$gateObj = Try-ReadJson -Path $GateJsonPath
if ($null -eq $gateObj) {
    throw "Failed to parse full-run gate JSON: $GateJsonPath"
}

$phase8Path = [string](Get-NestedProperty -Object $gateObj -DotPath "inputs.phase8_evidence")
$qualityGatePath = [string](Get-NestedProperty -Object $gateObj -DotPath "inputs.quality_gate_json")
$costGatePath = [string](Get-NestedProperty -Object $gateObj -DotPath "inputs.cost_gate_json")
$dashboardPath = [string](Get-NestedProperty -Object $gateObj -DotPath "inputs.pilot_dashboard_json")
$expansion2000Path = [string](Get-NestedProperty -Object $gateObj -DotPath "inputs.expansion_2000_evidence")
$expansion14400Path = [string](Get-NestedProperty -Object $gateObj -DotPath "inputs.expansion_14400_evidence")

$phase8Obj = Try-ReadJson -Path $phase8Path
$qualityGateObj = Try-ReadJson -Path $qualityGatePath
$costGateObj = Try-ReadJson -Path $costGatePath

$freshnessRow = Get-SloRow -GateObject $gateObj -Dimension "freshness"
$qualityRow = Get-SloRow -GateObject $gateObj -Dimension "quality"
$costRow = Get-SloRow -GateObject $gateObj -Dimension "cost"

$freshnessObserved = $null
$freshnessSource = ""
if ($null -ne $freshnessRow) {
    $freshnessObserved = Select-FirstNonNull -Values @(
        (Get-NestedProperty -Object $freshnessRow -DotPath "pass"),
        (Get-NestedProperty -Object $freshnessRow -DotPath "phase8_value"),
        (Get-NestedProperty -Object $freshnessRow -DotPath "dashboard_value"),
        (Get-NestedProperty -Object $freshnessRow -DotPath "expansion_value")
    )
    $freshnessSource = [string](Get-NestedProperty -Object $freshnessRow -DotPath "source")
}

$qualityObserved = $null
$qualitySource = ""
if ($null -ne $qualityRow) {
    $qualityObserved = Select-FirstNonNull -Values @(
        (Get-NestedProperty -Object $qualityRow -DotPath "pass"),
        (Get-NestedProperty -Object $qualityRow -DotPath "quality_gate_status"),
        (Get-NestedProperty -Object $qualityRow -DotPath "phase8_value"),
        (Get-NestedProperty -Object $qualityRow -DotPath "quality_gate_value")
    )
    $qualitySource = [string](Get-NestedProperty -Object $qualityRow -DotPath "source")
}

$costObserved = $null
$costSource = ""
if ($null -ne $costRow) {
    $costObserved = Select-FirstNonNull -Values @(
        (Get-NestedProperty -Object $costRow -DotPath "pass"),
        (Get-NestedProperty -Object $costRow -DotPath "phase8_value"),
        (Get-NestedProperty -Object $costRow -DotPath "dashboard_value"),
        (Get-NestedProperty -Object $costRow -DotPath "expansion_value"),
        (Get-NestedProperty -Object $costRow -DotPath "cost_gate_proxy_value")
    )
    $costSource = [string](Get-NestedProperty -Object $costRow -DotPath "source")
}

$freshnessPass = ((ConvertTo-NullableBool -Value (Get-NestedProperty -Object $freshnessRow -DotPath "pass")) -eq $true)
$qualityPass = ((ConvertTo-NullableBool -Value (Get-NestedProperty -Object $qualityRow -DotPath "pass")) -eq $true)
$costPass = ((ConvertTo-NullableBool -Value (Get-NestedProperty -Object $costRow -DotPath "pass")) -eq $true)

$line275GatePass = ((ConvertTo-NullableBool -Value (Get-NestedProperty -Object $gateObj -DotPath "line275_gate_pass")) -eq $true)
$gateVerdict = if ($line275GatePass) { "PASS" } else { "FAIL" }
$effectiveGateMode = [string](Get-NestedProperty -Object $gateObj -DotPath "gate_mode")
if ([string]::IsNullOrWhiteSpace($effectiveGateMode)) {
    $effectiveGateMode = $GateMode
}
$blockers = @()
if (Test-HasProperty -Object $gateObj -Name "blockers") {
    $blockers = @($gateObj.blockers | ForEach-Object { [string]$_ })
}

$sloMetrics = @(
    [ordered]@{
        dimension = "freshness"
        metric = "freshness_slo_pass"
        observed = $freshnessObserved
        threshold = "true"
        pass = $freshnessPass
        source = $freshnessSource
        evidence_paths = Normalize-PathList -Candidates @($phase8Path, $qualityGatePath, $dashboardPath, $expansion2000Path, $expansion14400Path)
        notes = if ($freshnessPass) { "Explicit freshness pass evidence present." } elseif ($null -eq $freshnessObserved) { "No explicit freshness_slo_pass=true evidence found." } else { "Freshness evidence exists but is not passing." }
    },
    [ordered]@{
        dimension = "quality"
        metric = "quality_gate_pass"
        observed = $qualityObserved
        threshold = "true/PASS"
        pass = $qualityPass
        source = $qualitySource
        evidence_paths = Normalize-PathList -Candidates @($phase8Path, $qualityGatePath)
        notes = if ($qualityPass) { "Quality gate evidence is passing." } else { "Quality gate evidence is not passing." }
    },
    [ordered]@{
        dimension = "cost"
        metric = "cost_slo_pass"
        observed = $costObserved
        threshold = "true"
        pass = $costPass
        source = $costSource
        evidence_paths = Normalize-PathList -Candidates @($phase8Path, $costGatePath, $dashboardPath, $expansion2000Path, $expansion14400Path)
        notes = if ($costPass) { "Cost pass evidence present." } elseif ($null -eq $costObserved) { "No explicit cost_slo_pass=true evidence found." } else { "Cost evidence exists but is not passing." }
    }
)

$validation = [ordered]@{
    schema_version = "line275.slo.validation.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    line = 275
    requirement = "Full run meets freshness, quality, and cost SLOs."
    gate_mode = $effectiveGateMode
    gate_result = [ordered]@{
        line275_gate_pass = $line275GatePass
        verdict = $gateVerdict
        blocker_count = $blockers.Count
        blockers = $blockers
    }
    inputs = [ordered]@{
        source_gate_json = $GateJsonPath
        phase8_evidence = $phase8Path
        quality_gate_json = $qualityGatePath
        cost_gate_json = $costGatePath
        pilot_dashboard_json = $dashboardPath
        expansion_2000_evidence = $expansion2000Path
        expansion_14400_evidence = $expansion14400Path
    }
    slo_metrics = $sloMetrics
    supporting_metrics = [ordered]@{
        freshness = [ordered]@{
            phase8_freshness_slo_pass = Get-NestedProperty -Object $phase8Obj -DotPath "slos.freshness_slo_pass"
            quality_gate_stale_pct = Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.stale_pct"
            quality_gate_stale_threshold_utc = Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.stale_threshold_utc"
        }
        quality = [ordered]@{
            quality_gate_status = Get-NestedProperty -Object $qualityGateObj -DotPath "status"
            row_count = Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.row_count"
            completeness_pct = Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.completeness_pct"
            duplicate_pct = Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.duplicate_pct"
            stale_pct = Get-NestedProperty -Object $qualityGateObj -DotPath "metrics.stale_pct"
        }
        cost = [ordered]@{
            line262_gate_pass = Get-NestedProperty -Object $costGateObj -DotPath "line262_gate_pass"
            latest_run_cost_per_1m_valid_records_usd = Get-NestedProperty -Object $costGateObj -DotPath "latest_run.cost_per_1m_valid_records_usd"
            latest_measurable_cost_per_1m_valid_records_usd = Get-NestedProperty -Object $costGateObj -DotPath "latest_measurable_run.cost_per_1m_valid_records_usd"
            baseline_cost_per_1m_valid_records_usd = Get-NestedProperty -Object $costGateObj -DotPath "cost_reduction_reference.baseline_cost_per_1m_valid_records_usd"
            reduction_percent = Get-NestedProperty -Object $costGateObj -DotPath "cost_reduction_reference.reduction_percent"
            target_has_cost_threshold = Get-NestedProperty -Object $costGateObj -DotPath "target_has_cost_threshold"
            compliance_signoff_complete = Get-NestedProperty -Object $costGateObj -DotPath "compliance_signoff_complete"
        }
    }
}

$validationJson = $validation | ConvertTo-Json -Depth 32
Set-Content -LiteralPath $ValidationJsonPath -Value $validationJson -Encoding UTF8

$timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMdd-HHmmssZ")
$validationTimestampedPath = Join-Path (Split-Path -Path $ValidationJsonPath -Parent) ("line275_full_run_slo_validation_{0}.json" -f $timestamp)
$gateTimestampedPath = Join-Path (Split-Path -Path $GateJsonPath -Parent) ("line275_full_run_slo_gate_{0}.json" -f $timestamp)
Set-Content -LiteralPath $validationTimestampedPath -Value $validationJson -Encoding UTF8
Copy-Item -LiteralPath $GateJsonPath -Destination $gateTimestampedPath -Force

$allEvidencePaths = New-Object System.Collections.Generic.List[string]
foreach ($entry in @($sloMetrics)) {
    foreach ($path in @($entry.evidence_paths)) {
        if (-not [string]::IsNullOrWhiteSpace([string]$path) -and -not $allEvidencePaths.Contains([string]$path)) {
            $allEvidencePaths.Add([string]$path) | Out-Null
        }
    }
}
$allEvidencePaths.Add($GateJsonPath) | Out-Null
$allEvidencePaths.Add($ValidationJsonPath) | Out-Null

$markdown = New-Object System.Collections.Generic.List[string]
$markdown.Add("# U11 Line 275 SLO Gate Report") | Out-Null
$markdown.Add("") | Out-Null
$markdown.Add("- Line: 275") | Out-Null
$markdown.Add("- Item: Full run meets freshness, quality, and cost SLOs.") | Out-Null
$markdown.Add(("- Gate mode: {0}" -f $effectiveGateMode)) | Out-Null
$markdown.Add(("- Generated (UTC): {0}" -f $validation.generated_at_utc)) | Out-Null
$markdown.Add(("- Explicit gate result: **{0}**" -f $gateVerdict)) | Out-Null
$markdown.Add(("- Gate JSON: {0}" -f $GateJsonPath)) | Out-Null
$markdown.Add(("- Validation JSON: {0}" -f $ValidationJsonPath)) | Out-Null
$markdown.Add("") | Out-Null
$markdown.Add("## SLO Metrics") | Out-Null
$markdown.Add("") | Out-Null
$markdown.Add("| SLO | Metric | Observed | Threshold | Pass/Fail | Source | Evidence Paths |") | Out-Null
$markdown.Add("|---|---|---|---|---|---|---|") | Out-Null
foreach ($row in @($sloMetrics)) {
    $passText = if ($row.pass) { "PASS" } else { "FAIL" }
    $sourceText = if ([string]::IsNullOrWhiteSpace([string]$row.source)) { "(none)" } else { [string]$row.source }
    $evidenceText = if (@($row.evidence_paths).Count -gt 0) { (@($row.evidence_paths) -join "<br>") } else { "(none)" }
    $line = "| {0} | {1} | {2} | {3} | {4} | {5} | {6} |" -f `
        (Format-Value -Value $row.dimension), `
        (Format-Value -Value $row.metric), `
        (Format-Value -Value $row.observed), `
        (Format-Value -Value $row.threshold), `
        $passText, `
        (Format-Value -Value $sourceText), `
        (Format-Value -Value $evidenceText)
    $markdown.Add($line) | Out-Null
}

$markdown.Add("") | Out-Null
$markdown.Add("## Supporting Snapshot") | Out-Null
$markdown.Add("") | Out-Null
$markdown.Add("| Metric | Value | Pass/Fail | Evidence Path |") | Out-Null
$markdown.Add("|---|---|---|---|") | Out-Null

$qualityStatus = Get-NestedProperty -Object $qualityGateObj -DotPath "status"
$qualityStatusPass = ((ConvertTo-NullableBool -Value $qualityStatus) -eq $true)
$qualityStatusPassText = if ($qualityStatusPass) { "PASS" } else { "FAIL" }
$markdown.Add(("| quality_gate.status | {0} | {1} | {2} |" -f `
    (Format-Value -Value $qualityStatus), `
    $qualityStatusPassText, `
    (Format-Value -Value $qualityGatePath))) | Out-Null

$freshnessExplicit = Get-NestedProperty -Object $phase8Obj -DotPath "slos.freshness_slo_pass"
$freshnessExplicitPass = ((ConvertTo-NullableBool -Value $freshnessExplicit) -eq $true)
$freshnessExplicitPassText = if ($freshnessExplicitPass) { "PASS" } else { "FAIL" }
$markdown.Add(("| phase8.slos.freshness_slo_pass | {0} | {1} | {2} |" -f `
    (Format-Value -Value $freshnessExplicit), `
    $freshnessExplicitPassText, `
    (Format-Value -Value $phase8Path))) | Out-Null

$costGatePass = Get-NestedProperty -Object $costGateObj -DotPath "line262_gate_pass"
$costGatePassText = if (((ConvertTo-NullableBool -Value $costGatePass) -eq $true)) { "PASS" } else { "FAIL" }
$markdown.Add(("| cost_gate.line262_gate_pass | {0} | {1} | {2} |" -f `
    (Format-Value -Value $costGatePass), `
    $costGatePassText, `
    (Format-Value -Value $costGatePath))) | Out-Null

$markdown.Add("") | Out-Null
$markdown.Add("## Verdict") | Out-Null
$markdown.Add("") | Out-Null
$markdown.Add(("- line275_gate_pass = {0}" -f (Format-Value -Value $line275GatePass))) | Out-Null
$markdown.Add(("- PASS/FAIL: {0}" -f $gateVerdict)) | Out-Null
$markdown.Add("") | Out-Null
$markdown.Add("## Blockers") | Out-Null
$markdown.Add("") | Out-Null
if ($blockers.Count -eq 0) {
    $markdown.Add("- (none)") | Out-Null
} else {
    foreach ($blocker in $blockers) {
        $markdown.Add(("- {0}" -f $blocker)) | Out-Null
    }
}

$markdown.Add("") | Out-Null
$markdown.Add("## Evidence Index") | Out-Null
$markdown.Add("") | Out-Null
foreach ($path in @($allEvidencePaths.ToArray())) {
    $markdown.Add(("- {0}" -f $path)) | Out-Null
}

Set-Content -LiteralPath $ReportPath -Value ($markdown -join [Environment]::NewLine) -Encoding UTF8

$summary = [ordered]@{
    generated_at_utc = $validation.generated_at_utc
    line = 275
    verdict = $gateVerdict
    gate_mode = $effectiveGateMode
    line275_gate_pass = $line275GatePass
    gate_json = $GateJsonPath
    gate_json_timestamped = $gateTimestampedPath
    validation_json = $ValidationJsonPath
    validation_json_timestamped = $validationTimestampedPath
    report_path = $ReportPath
}

$summary | ConvertTo-Json -Depth 8
