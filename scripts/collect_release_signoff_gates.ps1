[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$ChecklistPath = "",
    [string]$PipelineSummaryPath = "",
    [string]$PreflightSummaryPath = "",
    [string]$QualityGateJsonPath = "",
    [string]$DbGateJsonPath = "",
    [string]$HetznerParitySummaryPath = "",
    [string]$CiChecksSummaryPath = "",
    [string]$CanonicalCsvPath = "",
    [string]$CanonicalSummaryPath = "",
    [string]$CanonicalArchiveRoot = "",
    [bool]$ArchiveCanonicalArtifact = $true,
    [string]$BaselineSignoffPath = "",
    [int]$ParityFreshnessWarnHours = 24,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Ensure-ParentDirectory {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    $parent = Split-Path -Parent $PathValue
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
}

function Get-PropertyValue {
    param(
        [object]$ObjectValue,
        [Parameter(Mandatory = $true)][string]$Name,
        [object]$DefaultValue = $null
    )

    if ($null -eq $ObjectValue) {
        return $DefaultValue
    }

    if ($ObjectValue -is [System.Collections.IDictionary]) {
        if ($ObjectValue.Contains($Name)) {
            $dictValue = $ObjectValue[$Name]
            if ($null -ne $dictValue) {
                return $dictValue
            }
        }
        return $DefaultValue
    }

    $prop = $ObjectValue.PSObject.Properties[$Name]
    if ($null -eq $prop -or $null -eq $prop.Value) {
        return $DefaultValue
    }

    return $prop.Value
}

function Read-JsonOrNull {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [Parameter(Mandatory = $true)][string]$Label
    )

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        $script:ReadErrors.Add("$Label path is empty.") | Out-Null
        return $null
    }

    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        $script:ReadErrors.Add("$Label file not found: $PathValue") | Out-Null
        return $null
    }

    try {
        $raw = Get-Content -LiteralPath $PathValue -Raw -ErrorAction Stop
        return ($raw | ConvertFrom-Json -ErrorAction Stop)
    } catch {
        $script:ReadErrors.Add(("Failed parsing {0} JSON ({1}): {2}" -f $Label, $PathValue, $_.Exception.Message)) | Out-Null
        return $null
    }
}

function Read-JsonWithoutError {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return $null
    }
    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return $null
    }
    try {
        $raw = Get-Content -LiteralPath $PathValue -Raw -ErrorAction Stop
        return ($raw | ConvertFrom-Json -ErrorAction Stop)
    } catch {
        return $null
    }
}

function Parse-DateOrMin {
    param([object]$Value)

    if ($null -eq $Value) {
        return [DateTime]::MinValue
    }

    $text = ([string]$Value).Trim()
    if ([string]::IsNullOrWhiteSpace($text)) {
        return [DateTime]::MinValue
    }

    try {
        return [DateTime]::Parse($text, [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::AssumeUniversal)
    } catch {
        return [DateTime]::MinValue
    }
}

function Resolve-BaselineSignoffPath {
    param(
        [Parameter(Mandatory = $true)][string]$DocsSignoffRoot,
        [Parameter(Mandatory = $true)][string]$CurrentOutputJsonPath
    )

    if (-not (Test-Path -LiteralPath $DocsSignoffRoot -PathType Container)) {
        return ""
    }

    $currentNorm = [System.IO.Path]::GetFullPath($CurrentOutputJsonPath)
    $candidates = @(Get-ChildItem -Path $DocsSignoffRoot -File -Filter "section10_release_signoff*.json" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTimeUtc -Descending)

    foreach ($candidate in $candidates) {
        $candidateNorm = [System.IO.Path]::GetFullPath($candidate.FullName)
        if ($candidateNorm -ne $currentNorm) {
            return $candidateNorm
        }
    }

    return ""
}

function Build-DecisionDelta {
    param(
        [object]$CurrentResult,
        [object]$BaselineResult,
        [string]$BaselinePath
    )

    $currentDecision = [string](Get-PropertyValue -ObjectValue $CurrentResult -Name "final_decision" -DefaultValue "")
    $previousDecision = [string](Get-PropertyValue -ObjectValue $BaselineResult -Name "final_decision" -DefaultValue "")
    $hasPrevious = -not [string]::IsNullOrWhiteSpace($previousDecision)
    $changed = $hasPrevious -and ($currentDecision -ne $previousDecision)

    $baselineLineMap = @{}
    if ($null -ne $BaselineResult) {
        foreach ($row in @(Get-PropertyValue -ObjectValue $BaselineResult -Name "line_signoff" -DefaultValue @())) {
            $lineKey = [string](Get-PropertyValue -ObjectValue $row -Name "line_key" -DefaultValue "")
            if (-not [string]::IsNullOrWhiteSpace($lineKey)) {
                $baselineLineMap[$lineKey] = [string](Get-PropertyValue -ObjectValue $row -Name "gate_status" -DefaultValue "")
            }
        }
    }

    $gateDeltas = New-Object System.Collections.Generic.List[object]
    $reasons = New-Object System.Collections.Generic.List[string]
    $failingCurrentGates = New-Object System.Collections.Generic.List[string]
    foreach ($row in @(Get-PropertyValue -ObjectValue $CurrentResult -Name "line_signoff" -DefaultValue @())) {
        $lineKey = [string](Get-PropertyValue -ObjectValue $row -Name "line_key" -DefaultValue "")
        if ([string]::IsNullOrWhiteSpace($lineKey)) {
            continue
        }

        $currentStatus = [string](Get-PropertyValue -ObjectValue $row -Name "gate_status" -DefaultValue "")
        if ($lineKey -match "^S10-(0[1-9]|10|11)$" -and $currentStatus -ne "PASS") {
            $itemTextFail = [string](Get-PropertyValue -ObjectValue $row -Name "item_text" -DefaultValue "")
            $failingCurrentGates.Add(("{0} {1}" -f $lineKey, $itemTextFail)) | Out-Null
        }
        $previousStatus = ""
        if ($baselineLineMap.ContainsKey($lineKey)) {
            $previousStatus = [string]$baselineLineMap[$lineKey]
        }

        if (-not [string]::IsNullOrWhiteSpace($previousStatus) -and $previousStatus -ne $currentStatus) {
            $itemText = [string](Get-PropertyValue -ObjectValue $row -Name "item_text" -DefaultValue "")
            $note = if ($currentStatus -eq "PASS") { "Gate recovered to PASS." } else { "Gate regressed to FAIL." }
            $gateDeltas.Add([ordered]@{
                    line_key        = $lineKey
                    item_text       = $itemText
                    previous_status = $previousStatus
                    current_status  = $currentStatus
                    note            = $note
                }) | Out-Null
        }
    }

    if (-not $hasPrevious) {
        $reasons.Add("No previous section10_release_signoff baseline found for comparison.") | Out-Null
    } elseif (-not $changed) {
        $reasons.Add(("Final decision unchanged ({0})." -f $currentDecision)) | Out-Null
        if ($currentDecision -eq "NO-GO" -and $failingCurrentGates.Count -gt 0) {
            $reasons.Add(("NO-GO blockers: {0}" -f ($failingCurrentGates -join "; "))) | Out-Null
        }
    } else {
        $reasons.Add(("Final decision changed from {0} to {1}." -f $previousDecision, $currentDecision)) | Out-Null
        if ($gateDeltas.Count -gt 0) {
            foreach ($delta in $gateDeltas) {
                $reasons.Add(("{0} moved {1}->{2}" -f $delta.line_key, $delta.previous_status, $delta.current_status)) | Out-Null
            }
        } else {
            $reasons.Add("No per-line gate delta found; change likely caused by baseline artifact differences.") | Out-Null
        }
    }

    return [ordered]@{
        baseline_path       = $BaselinePath
        has_previous        = $hasPrevious
        previous_decision   = $previousDecision
        current_decision    = $currentDecision
        changed             = $changed
        reasons             = @($reasons.ToArray())
        gate_deltas         = @($gateDeltas.ToArray())
        failing_core_gates  = @($failingCurrentGates.ToArray())
    }
}

function Get-StepStatus {
    param(
        [object]$PipelineSummary,
        [Parameter(Mandatory = $true)][string]$StepName
    )

    if ($null -eq $PipelineSummary) {
        return ""
    }

    $steps = @(Get-PropertyValue -ObjectValue $PipelineSummary -Name "steps" -DefaultValue @())
    foreach ($step in $steps) {
        $name = [string](Get-PropertyValue -ObjectValue $step -Name "step" -DefaultValue "")
        if ($name.Trim().ToLowerInvariant() -eq $StepName.Trim().ToLowerInvariant()) {
            $status = [string](Get-PropertyValue -ObjectValue $step -Name "status" -DefaultValue "")
            return $status.Trim().ToUpperInvariant()
        }
    }

    return ""
}

function New-LineSignoff {
    param(
        [Parameter(Mandatory = $true)][string]$LineKey,
        [Parameter(Mandatory = $true)][string]$ItemText,
        [Parameter(Mandatory = $true)][bool]$Pass,
        [Parameter(Mandatory = $true)][string[]]$EvidencePaths,
        [Parameter(Mandatory = $true)][string]$Notes
    )

    $normalizedEvidence = @($EvidencePaths | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Select-Object -Unique)
    return [ordered]@{
        line_key    = $LineKey
        section     = 10
        item_text   = $ItemText
        gate_status = if ($Pass) { "PASS" } else { "FAIL" }
        sign_off    = if ($Pass) { "approve" } else { "reject" }
        evidence    = $normalizedEvidence
        notes       = $Notes
    }
}

function Get-LatestParitySummaryPath {
    param([Parameter(Mandatory = $true)][string]$DocsRoot)

    if (-not (Test-Path -LiteralPath $DocsRoot -PathType Container)) {
        return ""
    }

    $candidates = @(Get-ChildItem -Path $DocsRoot -File -Filter "*parity*.summary.json" -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc -Descending)
    if ($candidates.Count -eq 0) {
        return ""
    }

    return $candidates[0].FullName
}

function Invoke-CanonicalArchive {
    param(
        [Parameter(Mandatory = $true)][string]$CanonicalCsv,
        [Parameter(Mandatory = $true)][string]$CanonicalSummary,
        [Parameter(Mandatory = $true)][string]$ArchiveRoot
    )

    $result = [ordered]@{
        attempted          = $false
        success            = $false
        message            = ""
        archived_csv_path  = ""
        archived_summary_path = ""
        manifest_json_path = ""
        manifest_txt_path  = ""
        csv_sha256         = ""
        summary_sha256     = ""
    }

    if (-not (Test-Path -LiteralPath $CanonicalCsv -PathType Leaf)) {
        $result.message = "Canonical CSV missing: $CanonicalCsv"
        return $result
    }

    $result.attempted = $true
    try {
        if (-not (Test-Path -LiteralPath $ArchiveRoot -PathType Container)) {
            New-Item -ItemType Directory -Path $ArchiveRoot -Force | Out-Null
        }

        $stamp = [DateTime]::UtcNow.ToString("yyyyMMdd_HHmmss")
        $csvArchiveName = "zacks_mega_all_in_one_30kplus_$stamp.csv"
        $summaryArchiveName = "zacks_mega_all_in_one_30kplus_$stamp.summary.txt"

        $archivedCsvPath = Join-Path $ArchiveRoot $csvArchiveName
        Copy-Item -LiteralPath $CanonicalCsv -Destination $archivedCsvPath -Force
        $result.archived_csv_path = $archivedCsvPath
        $result.csv_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $archivedCsvPath).Hash

        if (Test-Path -LiteralPath $CanonicalSummary -PathType Leaf) {
            $archivedSummaryPath = Join-Path $ArchiveRoot $summaryArchiveName
            Copy-Item -LiteralPath $CanonicalSummary -Destination $archivedSummaryPath -Force
            $result.archived_summary_path = $archivedSummaryPath
            $result.summary_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $archivedSummaryPath).Hash
        }

        $manifestJsonPath = Join-Path $ArchiveRoot "canonical_archive_latest.json"
        $manifestTxtPath = Join-Path $ArchiveRoot "canonical_archive_latest.txt"
        $result.manifest_json_path = $manifestJsonPath
        $result.manifest_txt_path = $manifestTxtPath

        $manifest = [ordered]@{
            schema_version        = 1
            generated_at_utc      = [DateTime]::UtcNow.ToString("o")
            source_csv_path       = $CanonicalCsv
            source_summary_path   = $CanonicalSummary
            archived_csv_path     = $result.archived_csv_path
            archived_summary_path = $result.archived_summary_path
            csv_sha256            = $result.csv_sha256
            summary_sha256        = $result.summary_sha256
        }

        ($manifest | ConvertTo-Json -Depth 8) | Set-Content -LiteralPath $manifestJsonPath -Encoding UTF8

        $manifestLines = New-Object System.Collections.Generic.List[string]
        $manifestLines.Add("canonical_archive status=PASS")
        $manifestLines.Add("generated_at_utc=$($manifest.generated_at_utc)")
        $manifestLines.Add("source_csv_path=$($manifest.source_csv_path)")
        $manifestLines.Add("source_summary_path=$($manifest.source_summary_path)")
        $manifestLines.Add("archived_csv_path=$($manifest.archived_csv_path)")
        $manifestLines.Add("archived_summary_path=$($manifest.archived_summary_path)")
        $manifestLines.Add("csv_sha256=$($manifest.csv_sha256)")
        $manifestLines.Add("summary_sha256=$($manifest.summary_sha256)")
        Set-Content -LiteralPath $manifestTxtPath -Value $manifestLines -Encoding UTF8

        $result.success = $true
        $result.message = "Canonical artifact archived successfully."
    } catch {
        $result.success = $false
        $result.message = "Canonical archive failed: $($_.Exception.Message)"
    }

    return $result
}

function Read-ExistingCanonicalArchive {
    param([Parameter(Mandatory = $true)][string]$ArchiveRoot)

    $result = [ordered]@{
        attempted          = $false
        success            = $false
        message            = ""
        archived_csv_path  = ""
        archived_summary_path = ""
        manifest_json_path = ""
        manifest_txt_path  = ""
        csv_sha256         = ""
        summary_sha256     = ""
    }

    $manifestJsonPath = Join-Path $ArchiveRoot "canonical_archive_latest.json"
    $manifestTxtPath = Join-Path $ArchiveRoot "canonical_archive_latest.txt"
    $result.manifest_json_path = $manifestJsonPath
    $result.manifest_txt_path = $manifestTxtPath

    if (-not (Test-Path -LiteralPath $manifestJsonPath -PathType Leaf)) {
        $result.message = "Canonical archive manifest missing: $manifestJsonPath"
        return $result
    }

    try {
        $manifest = Get-Content -LiteralPath $manifestJsonPath -Raw | ConvertFrom-Json -ErrorAction Stop
        $result.archived_csv_path = [string](Get-PropertyValue -ObjectValue $manifest -Name "archived_csv_path" -DefaultValue "")
        $result.archived_summary_path = [string](Get-PropertyValue -ObjectValue $manifest -Name "archived_summary_path" -DefaultValue "")
        $result.csv_sha256 = [string](Get-PropertyValue -ObjectValue $manifest -Name "csv_sha256" -DefaultValue "")
        $result.summary_sha256 = [string](Get-PropertyValue -ObjectValue $manifest -Name "summary_sha256" -DefaultValue "")

        if ([string]::IsNullOrWhiteSpace($result.archived_csv_path) -or -not (Test-Path -LiteralPath $result.archived_csv_path -PathType Leaf)) {
            $result.message = "Manifest exists but archived CSV is missing."
            return $result
        }

        $result.success = $true
        $result.message = "Existing canonical archive manifest is valid."
        return $result
    } catch {
        $result.message = "Failed parsing canonical archive manifest: $($_.Exception.Message)"
        return $result
    }
}

function Write-ReleaseArtifacts {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Result,
        [Parameter(Mandatory = $true)][string]$JsonPath,
        [Parameter(Mandatory = $true)][string]$TextPath
    )

    Ensure-ParentDirectory -PathValue $JsonPath
    Ensure-ParentDirectory -PathValue $TextPath

    ($Result | ConvertTo-Json -Depth 14) | Set-Content -LiteralPath $JsonPath -Encoding UTF8

    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("section10_release_signoff final_decision=$($Result.final_decision)")
    $lines.Add("generated_at_utc=$($Result.generated_at_utc)")
    $lines.Add("core_gates_all_pass=$($Result.core_gates_all_pass)")
    $lines.Add("checklist_path=$($Result.checklist_path)")
    $lines.Add("archive_enabled=$($Result.archive_enabled)")
    $lines.Add("archive_manifest_json=$($Result.artifacts.canonical_archive_manifest_json)")
    $lines.Add("archive_manifest_txt=$($Result.artifacts.canonical_archive_manifest_txt)")
    $lines.Add("parity_path=$($Result.parity_integration.summary_path)")
    $lines.Add("parity_result=$($Result.parity_integration.parity_result)")
    $lines.Add("parity_exit_code=$($Result.parity_integration.parity_exit_code)")
    $lines.Add("parity_generated_at_utc=$($Result.parity_integration.generated_at_utc)")
    $lines.Add("parity_age_hours=$($Result.parity_integration.age_hours)")
    $lines.Add("parity_fresh_within_warn_window=$($Result.parity_integration.fresh_within_warn_window)")
    $lines.Add("decision_baseline_path=$($Result.decision_delta.baseline_path)")
    $lines.Add("decision_has_previous=$($Result.decision_delta.has_previous)")
    $lines.Add("decision_previous=$($Result.decision_delta.previous_decision)")
    $lines.Add("decision_current=$($Result.decision_delta.current_decision)")
    $lines.Add("decision_changed=$($Result.decision_delta.changed)")
    foreach ($reason in @($Result.decision_delta.reasons)) {
        $lines.Add("decision_reason=$reason")
    }
    foreach ($delta in @($Result.decision_delta.gate_deltas)) {
        $lines.Add(("decision_gate_delta={0}|{1}|{2}|{3}" -f $delta.line_key, $delta.previous_status, $delta.current_status, $delta.note))
    }
    if (@($Result.read_errors).Count -gt 0) {
        foreach ($errorLine in @($Result.read_errors)) {
            $lines.Add("read_error=$errorLine")
        }
    }
    foreach ($line in @($Result.line_signoff)) {
        $lines.Add(("{0}|{1}|{2}|{3}" -f $line.line_key, $line.item_text, $line.gate_status, $line.notes))
    }
    Set-Content -LiteralPath $TextPath -Value $lines -Encoding UTF8
}

$script:ReadErrors = New-Object System.Collections.Generic.List[string]

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
} else {
    $RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)
}

if ([string]::IsNullOrWhiteSpace($ChecklistPath)) {
    $ChecklistPath = Join-Path $RepoRoot "tallow-search\FULL_TASK_CHECKLIST_IN_DEPTH.md"
}
if ([string]::IsNullOrWhiteSpace($PipelineSummaryPath)) {
    $PipelineSummaryPath = Join-Path $RepoRoot "zacks_full_pipeline_summary.json"
}
if ([string]::IsNullOrWhiteSpace($PreflightSummaryPath)) {
    $PreflightSummaryPath = Join-Path $RepoRoot "zacks_preflight_summary.json"
}
if ([string]::IsNullOrWhiteSpace($QualityGateJsonPath)) {
    $QualityGateJsonPath = Join-Path $RepoRoot "zacks_quality_gate_report.json"
}
if ([string]::IsNullOrWhiteSpace($DbGateJsonPath)) {
    $DbGateJsonPath = Join-Path $RepoRoot "tallow-search\docs\signoff\snapshot_db_quality_gate_latest.json"
}
if ([string]::IsNullOrWhiteSpace($CiChecksSummaryPath)) {
    $CiChecksSummaryPath = Join-Path $RepoRoot "tallow-search\docs\signoff\ci_required_checks_latest.json"
}
if ([string]::IsNullOrWhiteSpace($CanonicalCsvPath)) {
    $CanonicalCsvPath = Join-Path $RepoRoot "zacks_mega_all_in_one_30kplus.csv"
}
if ([string]::IsNullOrWhiteSpace($CanonicalSummaryPath)) {
    $CanonicalSummaryPath = Join-Path $RepoRoot "zacks_mega_all_in_one_30kplus_summary.txt"
}
if ([string]::IsNullOrWhiteSpace($CanonicalArchiveRoot)) {
    $CanonicalArchiveRoot = Join-Path $RepoRoot "tallow-search\docs\signoff\canonical_archive"
}
if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $RepoRoot "tallow-search\docs\signoff\section10_release_signoff_latest.json"
}
if ([string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $OutputTextPath = Join-Path $RepoRoot "tallow-search\docs\signoff\section10_release_signoff_latest.txt"
}
if ([string]::IsNullOrWhiteSpace($HetznerParitySummaryPath)) {
    $docsRoot = Join-Path $RepoRoot "tallow-search\docs"
    $HetznerParitySummaryPath = Get-LatestParitySummaryPath -DocsRoot $docsRoot
}

$ChecklistPath = [System.IO.Path]::GetFullPath($ChecklistPath)
$PipelineSummaryPath = [System.IO.Path]::GetFullPath($PipelineSummaryPath)
$PreflightSummaryPath = [System.IO.Path]::GetFullPath($PreflightSummaryPath)
$QualityGateJsonPath = [System.IO.Path]::GetFullPath($QualityGateJsonPath)
$DbGateJsonPath = [System.IO.Path]::GetFullPath($DbGateJsonPath)
if (-not [string]::IsNullOrWhiteSpace($HetznerParitySummaryPath)) {
    $HetznerParitySummaryPath = [System.IO.Path]::GetFullPath($HetznerParitySummaryPath)
}
$CiChecksSummaryPath = [System.IO.Path]::GetFullPath($CiChecksSummaryPath)
$CanonicalCsvPath = [System.IO.Path]::GetFullPath($CanonicalCsvPath)
$CanonicalSummaryPath = [System.IO.Path]::GetFullPath($CanonicalSummaryPath)
$CanonicalArchiveRoot = [System.IO.Path]::GetFullPath($CanonicalArchiveRoot)
$OutputJsonPath = [System.IO.Path]::GetFullPath($OutputJsonPath)
$OutputTextPath = [System.IO.Path]::GetFullPath($OutputTextPath)
$docsSignoffRoot = Join-Path $RepoRoot "tallow-search\docs\signoff"
if ([string]::IsNullOrWhiteSpace($BaselineSignoffPath)) {
    $BaselineSignoffPath = Resolve-BaselineSignoffPath -DocsSignoffRoot $docsSignoffRoot -CurrentOutputJsonPath $OutputJsonPath
}
if (-not [string]::IsNullOrWhiteSpace($BaselineSignoffPath)) {
    $BaselineSignoffPath = [System.IO.Path]::GetFullPath($BaselineSignoffPath)
}

$pipelineSummary = Read-JsonOrNull -PathValue $PipelineSummaryPath -Label "Pipeline summary"
$preflightSummary = Read-JsonOrNull -PathValue $PreflightSummaryPath -Label "Preflight summary"
$qualityGate = Read-JsonOrNull -PathValue $QualityGateJsonPath -Label "Quality gate report"
$dbGate = Read-JsonOrNull -PathValue $DbGateJsonPath -Label "DB gate report"
$paritySummary = Read-JsonOrNull -PathValue $HetznerParitySummaryPath -Label "Hetzner parity summary"
$ciSummary = Read-JsonOrNull -PathValue $CiChecksSummaryPath -Label "CI required checks summary"

$checklistExists = Test-Path -LiteralPath $ChecklistPath -PathType Leaf
$checklistHasSection10 = $false
if ($checklistExists) {
    try {
        $checklistRaw = Get-Content -LiteralPath $ChecklistPath -Raw -ErrorAction Stop
        $checklistHasSection10 = $checklistRaw -match "(?m)^## 10\)\s+Release Sign-Off Checklist"
    } catch {
        $script:ReadErrors.Add("Failed reading checklist file: $($_.Exception.Message)") | Out-Null
    }
} else {
    $script:ReadErrors.Add("Checklist file missing: $ChecklistPath") | Out-Null
}

$lineSignoff = New-Object System.Collections.Generic.List[object]

$preflightStepStatus = Get-StepStatus -PipelineSummary $pipelineSummary -StepName "Preflight"
$preflightStepPass = $preflightStepStatus -eq "PASS"
$preflightAllPassed = $false
$preflightReadinessPassed = $false

if ($null -ne $preflightSummary) {
    $preflightAllPassed = [bool](Get-PropertyValue -ObjectValue $preflightSummary -Name "all_passed" -DefaultValue $false)
    $preflightReadinessPassed = [bool](Get-PropertyValue -ObjectValue $preflightSummary -Name "required_readiness_passed" -DefaultValue $false)
} elseif ($null -ne $pipelineSummary) {
    $preflightObj = Get-PropertyValue -ObjectValue $pipelineSummary -Name "preflight" -DefaultValue $null
    if ($null -ne $preflightObj) {
        $preflightAllPassed = [bool](Get-PropertyValue -ObjectValue $preflightObj -Name "all_passed" -DefaultValue $false)
        $preflightReadinessPassed = [bool](Get-PropertyValue -ObjectValue $preflightObj -Name "required_readiness_passed" -DefaultValue $false)
    }
}

$preflightPass = $preflightStepPass -and $preflightAllPassed -and $preflightReadinessPassed
$lineSignoff.Add((New-LineSignoff -LineKey "S10-01" -ItemText 'Preflight `PASS`' -Pass $preflightPass -EvidencePaths @($ChecklistPath, $PipelineSummaryPath, $PreflightSummaryPath) -Notes ("step={0}; all_passed={1}; required_readiness_passed={2}" -f $preflightStepStatus, $preflightAllPassed, $preflightReadinessPassed))) | Out-Null

$smokeStepStatus = Get-StepStatus -PipelineSummary $pipelineSummary -StepName "Smoke"
$smokePass = $smokeStepStatus -eq "PASS"
$lineSignoff.Add((New-LineSignoff -LineKey "S10-02" -ItemText 'Smoke matrix `PASS`' -Pass $smokePass -EvidencePaths @($ChecklistPath, $PipelineSummaryPath) -Notes ("step={0}" -f $smokeStepStatus))) | Out-Null

$fullRunStepStatus = Get-StepStatus -PipelineSummary $pipelineSummary -StepName "FullRun"
$fullRunPass = $fullRunStepStatus -eq "PASS"
$lineSignoff.Add((New-LineSignoff -LineKey "S10-03" -ItemText 'Full run `PASS`' -Pass $fullRunPass -EvidencePaths @($ChecklistPath, $PipelineSummaryPath) -Notes ("step={0}" -f $fullRunStepStatus))) | Out-Null

$backfillStepStatus = Get-StepStatus -PipelineSummary $pipelineSummary -StepName "Backfill"
$backfillPass = $backfillStepStatus -eq "PASS"
$lineSignoff.Add((New-LineSignoff -LineKey "S10-04" -ItemText 'Backfill `PASS`' -Pass $backfillPass -EvidencePaths @($ChecklistPath, $PipelineSummaryPath) -Notes ("step={0}" -f $backfillStepStatus))) | Out-Null

$mergeStepStatus = Get-StepStatus -PipelineSummary $pipelineSummary -StepName "Merge"
$mergePass = $mergeStepStatus -eq "PASS"
$lineSignoff.Add((New-LineSignoff -LineKey "S10-05" -ItemText 'Merge `PASS`' -Pass $mergePass -EvidencePaths @($ChecklistPath, $PipelineSummaryPath) -Notes ("step={0}" -f $mergeStepStatus))) | Out-Null

$qualityStepStatus = Get-StepStatus -PipelineSummary $pipelineSummary -StepName "QualityGate"
$qualityStepPass = $qualityStepStatus -eq "PASS"
$qualityStatus = [string](Get-PropertyValue -ObjectValue $qualityGate -Name "status" -DefaultValue "")
$qualityReportPass = $qualityStatus.Trim().ToUpperInvariant() -eq "PASS"
$csvGatePass = $qualityStepPass -and $qualityReportPass
$lineSignoff.Add((New-LineSignoff -LineKey "S10-06" -ItemText 'CSV quality gate `PASS`' -Pass $csvGatePass -EvidencePaths @($ChecklistPath, $PipelineSummaryPath, $QualityGateJsonPath) -Notes ("step={0}; report_status={1}" -f $qualityStepStatus, $qualityStatus))) | Out-Null

$dbStatus = [string](Get-PropertyValue -ObjectValue $dbGate -Name "status" -DefaultValue "")
$dbStatusPass = $dbStatus.Trim().ToUpperInvariant() -eq "PASS"
$dbFlags = Get-PropertyValue -ObjectValue $dbGate -Name "gate_flags" -DefaultValue $null
$dbOverallPass = [bool](Get-PropertyValue -ObjectValue $dbFlags -Name "overall_pass" -DefaultValue $false)
$dbGatePass = $dbStatusPass -and $dbOverallPass
$lineSignoff.Add((New-LineSignoff -LineKey "S10-07" -ItemText 'DB quality gate `PASS`' -Pass $dbGatePass -EvidencePaths @($ChecklistPath, $DbGateJsonPath) -Notes ("report_status={0}; overall_pass={1}" -f $dbStatus, $dbOverallPass))) | Out-Null

$parityResult = [string](Get-PropertyValue -ObjectValue $paritySummary -Name "parityResult" -DefaultValue "")
$parityExitCodeRaw = Get-PropertyValue -ObjectValue $paritySummary -Name "exitCode" -DefaultValue $null
$parityExitCode = -999
if ($null -ne $parityExitCodeRaw -and [int]::TryParse([string]$parityExitCodeRaw, [ref]$parityExitCode)) {
    $null = $parityExitCode
}
$parityGeneratedAt = [string](Get-PropertyValue -ObjectValue $paritySummary -Name "generatedAtUtc" -DefaultValue "")
if ([string]::IsNullOrWhiteSpace($parityGeneratedAt)) {
    $parityGeneratedAt = [string](Get-PropertyValue -ObjectValue $paritySummary -Name "generated_at_utc" -DefaultValue "")
}
$parityGeneratedAtParsed = Parse-DateOrMin -Value $parityGeneratedAt
if ($parityGeneratedAtParsed -eq [DateTime]::MinValue -and -not [string]::IsNullOrWhiteSpace($HetznerParitySummaryPath) -and (Test-Path -LiteralPath $HetznerParitySummaryPath -PathType Leaf)) {
    $parityGeneratedAtParsed = (Get-Item -LiteralPath $HetznerParitySummaryPath).LastWriteTimeUtc
}
$parityAgeHours = -1.0
if ($parityGeneratedAtParsed -gt [DateTime]::MinValue) {
    $parityAgeHours = [math]::Round(([DateTime]::UtcNow - $parityGeneratedAtParsed).TotalHours, 3)
}
$parityFreshWithinWarnWindow = ($parityAgeHours -ge 0) -and ($parityAgeHours -le $ParityFreshnessWarnHours)
$parityPass = ($parityResult.Trim().ToUpperInvariant() -eq "PASS") -and ($parityExitCode -eq 0)
$lineSignoff.Add((New-LineSignoff -LineKey "S10-08" -ItemText 'Hetzner parity `PASS`' -Pass $parityPass -EvidencePaths @($ChecklistPath, $HetznerParitySummaryPath) -Notes ("parityResult={0}; exitCode={1}; generated_at_utc={2}; age_hours={3}; fresh_within_warn_window={4}" -f $parityResult, $parityExitCode, $parityGeneratedAtParsed.ToString("o"), $parityAgeHours, $parityFreshWithinWarnWindow))) | Out-Null

$ciStatus = [string](Get-PropertyValue -ObjectValue $ciSummary -Name "status" -DefaultValue "")
$ciStatusPass = $ciStatus.Trim().ToUpperInvariant() -eq "PASS"
$ciCounts = Get-PropertyValue -ObjectValue $ciSummary -Name "counts" -DefaultValue $null
$ciFailedCount = 0
$ciRequiredTotal = 0

$ciFailedValue = Get-PropertyValue -ObjectValue $ciCounts -Name "failed" -DefaultValue $null
if ($null -ne $ciFailedValue) {
    [void][int]::TryParse([string]$ciFailedValue, [ref]$ciFailedCount)
}

$ciRequiredValue = Get-PropertyValue -ObjectValue $ciCounts -Name "required_total" -DefaultValue $null
if ($null -ne $ciRequiredValue) {
    [void][int]::TryParse([string]$ciRequiredValue, [ref]$ciRequiredTotal)
}

if ($ciRequiredTotal -eq 0) {
    $requiredChecks = @(Get-PropertyValue -ObjectValue $ciSummary -Name "required_checks" -DefaultValue @())
    $ciRequiredTotal = $requiredChecks.Count
}

$ciGatePass = $ciStatusPass -and ($ciFailedCount -eq 0)
$lineSignoff.Add((New-LineSignoff -LineKey "S10-09" -ItemText 'CI required checks `PASS`' -Pass $ciGatePass -EvidencePaths @($ChecklistPath, $CiChecksSummaryPath) -Notes ("status={0}; failed={1}; required_total={2}" -f $ciStatus, $ciFailedCount, $ciRequiredTotal))) | Out-Null

$canonicalCsvExists = Test-Path -LiteralPath $CanonicalCsvPath -PathType Leaf
$canonicalCsvSize = if ($canonicalCsvExists) { (Get-Item -LiteralPath $CanonicalCsvPath).Length } else { 0 }
$canonicalSummaryExists = Test-Path -LiteralPath $CanonicalSummaryPath -PathType Leaf
$canonicalSummarySize = if ($canonicalSummaryExists) { (Get-Item -LiteralPath $CanonicalSummaryPath).Length } else { 0 }

$archiveState = $null
if ($ArchiveCanonicalArtifact) {
    $archiveState = Invoke-CanonicalArchive -CanonicalCsv $CanonicalCsvPath -CanonicalSummary $CanonicalSummaryPath -ArchiveRoot $CanonicalArchiveRoot
} else {
    $archiveState = Read-ExistingCanonicalArchive -ArchiveRoot $CanonicalArchiveRoot
}

$canonicalPass = $canonicalCsvExists -and ($canonicalCsvSize -gt 0) -and $canonicalSummaryExists -and ($canonicalSummarySize -gt 0) -and [bool]$archiveState.success
$lineSignoff.Add((New-LineSignoff -LineKey "S10-10" -ItemText "Canonical artifact generated and archived" -Pass $canonicalPass -EvidencePaths @($ChecklistPath, $CanonicalCsvPath, $CanonicalSummaryPath, $archiveState.manifest_json_path, $archiveState.manifest_txt_path) -Notes ("csv_exists={0}; csv_size={1}; summary_exists={2}; summary_size={3}; archive_success={4}; archive_message={5}" -f $canonicalCsvExists, $canonicalCsvSize, $canonicalSummaryExists, $canonicalSummarySize, $archiveState.success, $archiveState.message))) | Out-Null

$coreGateRows = @($lineSignoff | Select-Object -First 10)
$coreGatesAllPass = @($coreGateRows | Where-Object { $_.gate_status -ne "PASS" }).Count -eq 0

$goPass = $coreGatesAllPass
$lineSignoff.Add((New-LineSignoff -LineKey "S10-11" -ItemText '`GO`' -Pass $goPass -EvidencePaths @($ChecklistPath, $OutputJsonPath) -Notes ("core_gates_all_pass={0}" -f $coreGatesAllPass))) | Out-Null

$noGoPass = -not $coreGatesAllPass
$lineSignoff.Add((New-LineSignoff -LineKey "S10-12" -ItemText '`NO-GO` (default until all items above are checked)' -Pass $noGoPass -EvidencePaths @($ChecklistPath, $OutputJsonPath) -Notes ("core_gates_all_pass={0}" -f $coreGatesAllPass))) | Out-Null

$finalDecision = if ($coreGatesAllPass) { "GO" } else { "NO-GO" }
$preDecisionResult = [ordered]@{
    schema_version      = 1
    generated_at_utc    = [DateTime]::UtcNow.ToString("o")
    checklist_path      = $ChecklistPath
    checklist_exists    = $checklistExists
    checklist_has_section10 = $checklistHasSection10
    section             = 10
    archive_enabled     = $ArchiveCanonicalArtifact
    core_gates_all_pass = $coreGatesAllPass
    final_decision      = $finalDecision
    line_signoff        = @($lineSignoff.ToArray())
    read_errors         = @($script:ReadErrors.ToArray())
    artifacts           = [ordered]@{
        pipeline_summary_json          = $PipelineSummaryPath
        preflight_summary_json         = $PreflightSummaryPath
        quality_gate_json              = $QualityGateJsonPath
        db_gate_json                   = $DbGateJsonPath
        hetzner_parity_summary_json    = $HetznerParitySummaryPath
        ci_required_checks_summary_json = $CiChecksSummaryPath
        canonical_csv_path             = $CanonicalCsvPath
        canonical_summary_path         = $CanonicalSummaryPath
        canonical_archive_manifest_json = $archiveState.manifest_json_path
        canonical_archive_manifest_txt = $archiveState.manifest_txt_path
        output_json                    = $OutputJsonPath
        output_txt                     = $OutputTextPath
    }
}

$baselineResult = $null
if (-not [string]::IsNullOrWhiteSpace($BaselineSignoffPath)) {
    $baselineResult = Read-JsonWithoutError -PathValue $BaselineSignoffPath
}
$decisionDelta = Build-DecisionDelta -CurrentResult $preDecisionResult -BaselineResult $baselineResult -BaselinePath $BaselineSignoffPath

$result = $preDecisionResult
$result["parity_integration"] = [ordered]@{
    summary_path              = $HetznerParitySummaryPath
    parity_result             = $parityResult
    parity_exit_code          = $parityExitCode
    generated_at_utc          = if ($parityGeneratedAtParsed -gt [DateTime]::MinValue) { $parityGeneratedAtParsed.ToString("o") } else { "" }
    age_hours                 = $parityAgeHours
    fresh_within_warn_window  = $parityFreshWithinWarnWindow
    freshness_warn_hours      = $ParityFreshnessWarnHours
}
$result["decision_delta"] = $decisionDelta

Write-ReleaseArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
if ($coreGatesAllPass) {
    exit 0
}

exit 1
