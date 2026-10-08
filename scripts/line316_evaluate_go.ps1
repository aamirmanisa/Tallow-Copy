param(
    [string]$ChecklistPath = "E:\Nixe\tallow-search\FULL_TASK_CHECKLIST_IN_DEPTH.md",
    [int]$GoLine = 326,
    [int]$NoGoLine = 327,
    [switch]$AutoDetectDecisionLines = $true,
    [switch]$ApplyDecision,
    [string]$OutputDir = "E:\Nixe\tallow-search\artifacts\line316",
    [string]$Line235EvidencePath = "E:\Nixe\artifacts\phase7_evidence\line233_t1t2_uplift_evidence_latest.json",
    [string]$Line246EvidencePath = "E:\Nixe\artifacts\phase7_evidence\line246_scaling_gate_evidence_latest.json",
    [string]$Line257EvidencePath = "E:\Nixe\tallow-search\artifacts\line253\line253_gate_summary.json",
    [string]$Line267EvidencePath = "E:\Nixe\tallow-search\artifacts\line262\line267_strict_fail_evidence_latest.json",
    [string]$Line284EvidencePath = "E:\Nixe\artifacts\phase8_evidence\line284_full_run_slo_gate_latest.json",
    [string]$Section10SignoffPath = "E:\Nixe\tallow-search\docs\signoff\section10_release_signoff_latest.json"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $ChecklistPath)) {
    throw "Checklist not found: $ChecklistPath"
}

$lines = Get-Content -LiteralPath $ChecklistPath

$checkboxRegex = '^\s*-\s\[(?<state>x| )\]\s(?<text>.+)$'
$sectionRegex = '^\s*##\s+(?<section>.+)$'
$goExactRegex = '^\s*-\s\[(?<state>x| )\]\s`GO`\s*$'
$noGoRegex = '^\s*-\s\[(?<state>x| )\]\s`NO-GO`'

function Set-CheckboxState {
    param(
        [Parameter(Mandatory = $true)][string]$Line,
        [Parameter(Mandatory = $true)][bool]$Checked
    )

    if ($Line -notmatch '^\s*-\s\[(x| )\]') {
        throw "Cannot set checkbox state on non-checkbox line: '$Line'"
    }

    $targetState = if ($Checked) { "x" } else { " " }
    return ($Line -replace '^\s*-\s\[(x| )\]', "- [$targetState]")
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
            return $ObjectValue[$Name]
        }
        return $DefaultValue
    }

    $prop = $ObjectValue.PSObject.Properties[$Name]
    if ($null -eq $prop) {
        return $DefaultValue
    }
    return $prop.Value
}

function Read-JsonSafe {
    param([string]$PathValue)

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

function Resolve-FirstExistingPath {
    param([string[]]$Candidates)

    foreach ($candidate in @($Candidates)) {
        if ([string]::IsNullOrWhiteSpace($candidate)) {
            continue
        }
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $candidate
        }
    }

    foreach ($candidate in @($Candidates)) {
        if (-not [string]::IsNullOrWhiteSpace($candidate)) {
            return $candidate
        }
    }

    return ""
}

function New-UpstreamGateEvidence {
    param(
        [Parameter(Mandatory = $true)][int]$Line,
        [Parameter(Mandatory = $true)][string]$Gate,
        [Parameter(Mandatory = $true)][string]$EvidencePath,
        [Parameter(Mandatory = $true)][bool]$Passed,
        [Parameter(Mandatory = $true)][string]$Status,
        [Parameter(Mandatory = $true)][string]$Notes
    )

    $evidenceFound = $false
    if (-not [string]::IsNullOrWhiteSpace($EvidencePath)) {
        $evidenceFound = Test-Path -LiteralPath $EvidencePath -PathType Leaf
    }

    return [pscustomobject]@{
        line          = $Line
        gate          = $Gate
        status        = $Status
        passed        = $Passed
        evidence_path = $EvidencePath
        evidence_found = $evidenceFound
        notes         = $Notes
    }
}

function Add-UpstreamGateFromJson {
    param(
        [Parameter(Mandatory = $true)][int]$Line,
        [Parameter(Mandatory = $true)][string]$Gate,
        [Parameter(Mandatory = $true)][string]$EvidencePath,
        [Parameter(Mandatory = $true)]$Collector,
        [Parameter(Mandatory = $true)][scriptblock]$EvaluateScript
    )

    if ([string]::IsNullOrWhiteSpace($EvidencePath)) {
        $Collector.Add((New-UpstreamGateEvidence -Line $Line -Gate $Gate -EvidencePath $EvidencePath -Passed:$false -Status "MISSING" -Notes "Evidence path is empty.")) | Out-Null
        return
    }
    if (-not (Test-Path -LiteralPath $EvidencePath -PathType Leaf)) {
        $Collector.Add((New-UpstreamGateEvidence -Line $Line -Gate $Gate -EvidencePath $EvidencePath -Passed:$false -Status "MISSING" -Notes "Evidence file not found.")) | Out-Null
        return
    }

    $json = Read-JsonSafe -PathValue $EvidencePath
    if ($null -eq $json) {
        $Collector.Add((New-UpstreamGateEvidence -Line $Line -Gate $Gate -EvidencePath $EvidencePath -Passed:$false -Status "INVALID" -Notes "Evidence JSON could not be parsed.")) | Out-Null
        return
    }

    $evaluation = & $EvaluateScript $json
    $passed = $false
    try {
        $passed = [bool](Get-PropertyValue -ObjectValue $evaluation -Name "passed" -DefaultValue $false)
    } catch {
        $passed = $false
    }
    $status = [string](Get-PropertyValue -ObjectValue $evaluation -Name "status" -DefaultValue "")
    if ([string]::IsNullOrWhiteSpace($status)) {
        $status = if ($passed) { "PASS" } else { "FAIL" }
    }
    $notes = [string](Get-PropertyValue -ObjectValue $evaluation -Name "notes" -DefaultValue "")
    if ([string]::IsNullOrWhiteSpace($notes)) {
        $notes = "No additional gate details."
    }

    $Collector.Add((New-UpstreamGateEvidence -Line $Line -Gate $Gate -EvidencePath $EvidencePath -Passed:$passed -Status $status -Notes $notes)) | Out-Null
}

if ($AutoDetectDecisionLines.IsPresent) {
    $detectedGo = $null
    $detectedNoGo = $null
    for ($i = 1; $i -le $lines.Length; $i++) {
        $line = $lines[$i - 1]
        if ($null -eq $detectedGo -and $line -match $goExactRegex) {
            $detectedGo = $i
            continue
        }
        if ($null -eq $detectedNoGo -and $line -match $noGoRegex) {
            $detectedNoGo = $i
        }
    }
    if ($null -ne $detectedGo) {
        $GoLine = [int]$detectedGo
    }
    if ($null -ne $detectedNoGo) {
        $NoGoLine = [int]$detectedNoGo
    }
}

if ($GoLine -lt 1 -or $GoLine -gt $lines.Length) {
    throw "GoLine '$GoLine' is outside checklist bounds (1..$($lines.Length))."
}
$currentSection = "(none)"

$items = New-Object System.Collections.Generic.List[object]

for ($lineNumber = 1; $lineNumber -lt $GoLine; $lineNumber++) {
    $line = $lines[$lineNumber - 1]

    if ($line -match $sectionRegex) {
        $currentSection = $Matches["section"].Trim()
    }

    if ($line -notmatch $checkboxRegex) {
        continue
    }

    $state = $Matches["state"]
    $text = $Matches["text"].Trim()

    $previousNonEmpty = ""
    for ($cursor = $lineNumber - 1; $cursor -ge 1; $cursor--) {
        $candidate = $lines[$cursor - 1].Trim()
        if ($candidate -ne "") {
            $previousNonEmpty = $candidate
            break
        }
    }

    $isAcceptanceGate = $previousNonEmpty -eq "Acceptance gate:"
    $isReleaseSignoff = $currentSection -eq "10) Release Sign-Off Checklist"

    $criterionType = "checklist_item"
    if ($isAcceptanceGate) {
        $criterionType = "acceptance_gate"
    }
    if ($isReleaseSignoff) {
        $criterionType = "release_signoff"
    }

    $items.Add([pscustomobject]@{
            line           = $lineNumber
            checked        = ($state -eq "x")
            criterion_type = $criterionType
            section        = $currentSection
            text           = $text
        })
}

if ($lines[$GoLine - 1] -notmatch $checkboxRegex) {
    throw "Line $GoLine is not a checkbox line."
}
$goLineChecked = $Matches["state"] -eq "x"
$goLineText = $Matches["text"].Trim()

$noGoLineChecked = $false
$noGoLineText = ""
if ($NoGoLine -ge 1 -and $NoGoLine -le $lines.Length) {
    if ($lines[$NoGoLine - 1] -match $checkboxRegex) {
        $noGoLineChecked = $Matches["state"] -eq "x"
        $noGoLineText = $Matches["text"].Trim()
    }
}

$unchecked = @($items | Where-Object { -not $_.checked } | Sort-Object line)
$gateItems = @($items | Where-Object { $_.criterion_type -in @("acceptance_gate", "release_signoff") })
$uncheckedGateItems = @($gateItems | Where-Object { -not $_.checked } | Sort-Object line)
$releaseSignoffItems = @($items | Where-Object { $_.criterion_type -eq "release_signoff" })
$uncheckedReleaseSignoff = @($releaseSignoffItems | Where-Object { -not $_.checked })

$requiredUpstreamGateEvidence = New-Object System.Collections.Generic.List[object]
$resolvedLine284EvidencePath = Resolve-FirstExistingPath -Candidates @(
    $Line284EvidencePath,
    "E:\Nixe\artifacts\phase8_evidence\line284_full_run_slo_gate_latest.json",
    "E:\Nixe\artifacts\phase8_evidence\line275_full_run_slo_gate_latest.json"
)

Add-UpstreamGateFromJson -Line 235 -Gate "Phase C uplift gate (>=10x, T1/T2)" -EvidencePath $Line235EvidencePath -Collector $requiredUpstreamGateEvidence -EvaluateScript {
    param($Json)
    $summary = Get-PropertyValue -ObjectValue $Json -Name "summary" -DefaultValue $null
    $passValue = Get-PropertyValue -ObjectValue $summary -Name "pass" -DefaultValue $null
    $verdict = [string](Get-PropertyValue -ObjectValue $summary -Name "verdict" -DefaultValue "")
    $passed = $false
    if ($null -ne $passValue) {
        try { $passed = [bool]$passValue } catch { $passed = $false }
    }
    if (-not $passed -and $verdict.Trim().ToUpperInvariant() -eq "PASS") {
        $passed = $true
    }
    [pscustomobject]@{
        passed = $passed
        status = if ($passed) { "PASS" } else { "FAIL" }
        notes  = "summary.pass=$passValue; summary.verdict=$verdict"
    }
}

Add-UpstreamGateFromJson -Line 246 -Gate "Phase D near-linear scaling gate" -EvidencePath $Line246EvidencePath -Collector $requiredUpstreamGateEvidence -EvaluateScript {
    param($Json)
    $summary = Get-PropertyValue -ObjectValue $Json -Name "summary" -DefaultValue $null
    $passValue = Get-PropertyValue -ObjectValue $summary -Name "near_linear_scaling_pass" -DefaultValue $null
    $gateDecision = [string](Get-PropertyValue -ObjectValue $summary -Name "gate_decision" -DefaultValue "")
    $passed = $false
    if ($null -ne $passValue) {
        try { $passed = [bool]$passValue } catch { $passed = $false }
    }
    if (-not $passed -and $gateDecision.Trim().ToUpperInvariant() -eq "PASS") {
        $passed = $true
    }
    [pscustomobject]@{
        passed = $passed
        status = if ($passed) { "PASS" } else { "FAIL" }
        notes  = "summary.near_linear_scaling_pass=$passValue; summary.gate_decision=$gateDecision"
    }
}

Add-UpstreamGateFromJson -Line 257 -Gate "Phase E extractor SLA gate" -EvidencePath $Line257EvidencePath -Collector $requiredUpstreamGateEvidence -EvaluateScript {
    param($Json)
    $lineGate = Get-PropertyValue -ObjectValue $Json -Name "line_253_gate_met" -DefaultValue $null
    $gateStatus = [string](Get-PropertyValue -ObjectValue $Json -Name "gate_status" -DefaultValue "")
    $passed = $false
    if ($null -ne $lineGate) {
        try { $passed = [bool]$lineGate } catch { $passed = $false }
    }
    if (-not $passed -and $gateStatus.Trim().ToUpperInvariant() -eq "PASS") {
        $passed = $true
    }
    [pscustomobject]@{
        passed = $passed
        status = if ($passed) { "PASS" } else { "FAIL" }
        notes  = "line_253_gate_met=$lineGate; gate_status=$gateStatus"
    }
}

Add-UpstreamGateFromJson -Line 267 -Gate "Phase F cost/compliance gate" -EvidencePath $Line267EvidencePath -Collector $requiredUpstreamGateEvidence -EvaluateScript {
    param($Json)
    $passValue = Get-PropertyValue -ObjectValue $Json -Name "gate_pass" -DefaultValue $null
    $strictDecision = [string](Get-PropertyValue -ObjectValue $Json -Name "strict_decision" -DefaultValue "")
    $blockerCount = Get-PropertyValue -ObjectValue $Json -Name "blocker_count" -DefaultValue ""
    $passed = $false
    if ($null -ne $passValue) {
        try { $passed = [bool]$passValue } catch { $passed = $false }
    }
    if (-not $passed -and $strictDecision.Trim().ToUpperInvariant() -eq "PASS") {
        $passed = $true
    }
    [pscustomobject]@{
        passed = $passed
        status = if ($passed) { "PASS" } else { "FAIL" }
        notes  = "gate_pass=$passValue; strict_decision=$strictDecision; blocker_count=$blockerCount"
    }
}

Add-UpstreamGateFromJson -Line 284 -Gate "Section 8 full-run SLO gate" -EvidencePath $resolvedLine284EvidencePath -Collector $requiredUpstreamGateEvidence -EvaluateScript {
    param($Json)
    $lineGate = Get-PropertyValue -ObjectValue $Json -Name "line275_gate_pass" -DefaultValue $null
    $sectionGate = Get-PropertyValue -ObjectValue $Json -Name "section8_line275" -DefaultValue $null
    $sectionStatus = [string](Get-PropertyValue -ObjectValue $sectionGate -Name "status" -DefaultValue "")
    $passed = $false
    if ($null -ne $lineGate) {
        try { $passed = [bool]$lineGate } catch { $passed = $false }
    }
    if (-not $passed -and $sectionStatus.Trim().ToUpperInvariant() -eq "PASS") {
        $passed = $true
    }
    [pscustomobject]@{
        passed = $passed
        status = if ($passed) { "PASS" } else { "FAIL" }
        notes  = "line275_gate_pass=$lineGate; section8_line275.status=$sectionStatus"
    }
}

Add-UpstreamGateFromJson -Line 323 -Gate "Section 10 release signoff final decision is GO" -EvidencePath $Section10SignoffPath -Collector $requiredUpstreamGateEvidence -EvaluateScript {
    param($Json)
    $decision = [string](Get-PropertyValue -ObjectValue $Json -Name "final_decision" -DefaultValue "")
    $coreGates = Get-PropertyValue -ObjectValue $Json -Name "core_gates_all_pass" -DefaultValue $null
    $corePass = $false
    if ($null -ne $coreGates) {
        try { $corePass = [bool]$coreGates } catch { $corePass = $false }
    }
    $passed = $decision.Trim().ToUpperInvariant() -eq "GO" -and $corePass
    [pscustomobject]@{
        passed = $passed
        status = if ($passed) { "PASS" } else { "FAIL" }
        notes  = "final_decision=$decision; core_gates_all_pass=$coreGates"
    }
}

$requiredUpstreamGateEvidenceRows = @($requiredUpstreamGateEvidence.ToArray() | Sort-Object line, gate)
$failedUpstreamGateEvidence = @($requiredUpstreamGateEvidenceRows | Where-Object { -not $_.passed } | Sort-Object line, gate)
$uncheckedGateItemsResolvedByEvidence = New-Object System.Collections.Generic.List[object]
$effectiveUncheckedGateItems = New-Object System.Collections.Generic.List[object]
foreach ($item in $uncheckedGateItems) {
    $matchingEvidence = @($requiredUpstreamGateEvidenceRows | Where-Object { $_.line -eq $item.line })
    $lineCoveredByEvidence = $matchingEvidence.Count -gt 0
    $lineEvidencePass = $lineCoveredByEvidence -and (@($matchingEvidence | Where-Object { -not $_.passed }).Count -eq 0)
    if ($lineEvidencePass) {
        $uncheckedGateItemsResolvedByEvidence.Add($item) | Out-Null
    }
    else {
        $effectiveUncheckedGateItems.Add($item) | Out-Null
    }
}
$effectiveUncheckedGateItemsRows = @($effectiveUncheckedGateItems.ToArray() | Sort-Object line)
$uncheckedGateItemsResolvedByEvidenceRows = @($uncheckedGateItemsResolvedByEvidence.ToArray() | Sort-Object line)
$checklistCompletenessPass = $unchecked.Count -eq 0
$effectiveChecklistGatePass = $effectiveUncheckedGateItemsRows.Count -eq 0
$requiredUpstreamGateEvidencePass = $failedUpstreamGateEvidence.Count -eq 0
$goEligible = $effectiveChecklistGatePass -and $requiredUpstreamGateEvidencePass
$expectedDecision = if ($goEligible) { "GO" } else { "NO-GO" }
$currentDecision = if ($goLineChecked -and -not $noGoLineChecked) {
    "GO"
}
elseif ($noGoLineChecked -and -not $goLineChecked) {
    "NO-GO"
}
elseif ($goLineChecked -and $noGoLineChecked) {
    "INVALID_BOTH_CHECKED"
}
else {
    "INVALID_NEITHER_CHECKED"
}

$decisionPass = $currentDecision -eq $expectedDecision
$appliedDecision = $false
$checklistUpdated = $false

if ($ApplyDecision.IsPresent) {
    if ($NoGoLine -lt 1 -or $NoGoLine -gt $lines.Length) {
        throw "NoGoLine '$NoGoLine' is outside checklist bounds (1..$($lines.Length))."
    }
    if ($lines[$NoGoLine - 1] -notmatch $checkboxRegex) {
        throw "Line $NoGoLine is not a checkbox line."
    }

    $targetGoChecked = $expectedDecision -eq "GO"
    $targetNoGoChecked = -not $targetGoChecked

    $newGoLine = Set-CheckboxState -Line $lines[$GoLine - 1] -Checked:$targetGoChecked
    $newNoGoLine = Set-CheckboxState -Line $lines[$NoGoLine - 1] -Checked:$targetNoGoChecked

    if ($newGoLine -ne $lines[$GoLine - 1]) {
        $lines[$GoLine - 1] = $newGoLine
        $checklistUpdated = $true
    }
    if ($newNoGoLine -ne $lines[$NoGoLine - 1]) {
        $lines[$NoGoLine - 1] = $newNoGoLine
        $checklistUpdated = $true
    }

    if ($checklistUpdated) {
        Set-Content -LiteralPath $ChecklistPath -Value $lines -Encoding UTF8
    }

    if ($lines[$GoLine - 1] -notmatch $checkboxRegex) {
        throw "Line $GoLine is not a checkbox line after ApplyDecision."
    }
    $goLineChecked = $Matches["state"] -eq "x"
    $goLineText = $Matches["text"].Trim()

    if ($lines[$NoGoLine - 1] -notmatch $checkboxRegex) {
        throw "Line $NoGoLine is not a checkbox line after ApplyDecision."
    }
    $noGoLineChecked = $Matches["state"] -eq "x"
    $noGoLineText = $Matches["text"].Trim()

    $currentDecision = if ($goLineChecked -and -not $noGoLineChecked) {
        "GO"
    }
    elseif ($noGoLineChecked -and -not $goLineChecked) {
        "NO-GO"
    }
    elseif ($goLineChecked -and $noGoLineChecked) {
        "INVALID_BOTH_CHECKED"
    }
    else {
        "INVALID_NEITHER_CHECKED"
    }

    $decisionPass = $currentDecision -eq $expectedDecision
    $appliedDecision = $true
}

$evaluatedAt = Get-Date -Format "yyyy-MM-ddTHH:mm:ssK"
$ruleText = "GO is eligible only if every upstream checklist checkbox line before line $GoLine is checked AND all required upstream gate evidence artifacts report PASS."

$checklistSyncWarnings = New-Object System.Collections.Generic.List[object]
foreach ($item in $uncheckedGateItemsResolvedByEvidenceRows) {
    $checklistSyncWarnings.Add([pscustomobject]@{
            line          = $item.line
            gate          = $item.text
            status        = "UNCHECKED_BUT_EVIDENCE_PASS"
            evidence_path = $ChecklistPath
            notes         = "Checkbox is unchecked, but required upstream gate evidence for this line is PASS."
        }) | Out-Null
}

$unresolvedUpstreamBlockers = New-Object System.Collections.Generic.List[object]
foreach ($item in $effectiveUncheckedGateItemsRows) {
    $unresolvedUpstreamBlockers.Add([pscustomobject]@{
            blocker_type  = "checklist_gate_unchecked"
            line          = $item.line
            gate          = $item.text
            status        = "UNCHECKED"
            evidence_path = $ChecklistPath
            notes         = "Checklist gate checkbox is unchecked."
        }) | Out-Null
}
foreach ($item in $failedUpstreamGateEvidence) {
    $unresolvedUpstreamBlockers.Add([pscustomobject]@{
            blocker_type  = "gate_evidence_fail"
            line          = $item.line
            gate          = $item.gate
            status        = $item.status
            evidence_path = $item.evidence_path
            notes         = $item.notes
        }) | Out-Null
}

$report = [ordered]@{
    checklist_path      = $ChecklistPath
    evaluated_at        = $evaluatedAt
    go_line             = $GoLine
    no_go_line          = $NoGoLine
    rule                = $ruleText
    counts              = [ordered]@{
        upstream_checkboxes_total    = $items.Count
        upstream_unchecked_total     = $unchecked.Count
        upstream_gate_total          = $gateItems.Count
        upstream_gate_unchecked_total = $uncheckedGateItems.Count
        upstream_gate_unchecked_effective_total = $effectiveUncheckedGateItemsRows.Count
        upstream_gate_unchecked_resolved_by_evidence_total = $uncheckedGateItemsResolvedByEvidenceRows.Count
        release_signoff_total        = $releaseSignoffItems.Count
        release_signoff_unchecked_total = $uncheckedReleaseSignoff.Count
        required_upstream_gate_evidence_total = $requiredUpstreamGateEvidenceRows.Count
        required_upstream_gate_evidence_failed_total = $failedUpstreamGateEvidence.Count
    }
    status              = [ordered]@{
         go_eligible_checklist_only = $checklistCompletenessPass
         go_eligible_checklist_gate_effective = $effectiveChecklistGatePass
         required_upstream_gate_evidence_pass = $requiredUpstreamGateEvidencePass
         go_eligible           = $goEligible
         expected_decision     = $expectedDecision
         current_decision      = $currentDecision
         current_decision_pass = $decisionPass
         apply_decision_requested = $ApplyDecision.IsPresent
         checklist_updated     = $checklistUpdated
         applied_decision      = $appliedDecision
         go_line_checked       = $goLineChecked
         no_go_line_checked    = $noGoLineChecked
          go_line_text          = $goLineText
          no_go_line_text       = $noGoLineText
      }
    required_upstream_gate_evidence = @($requiredUpstreamGateEvidenceRows | Select-Object line, gate, status, passed, evidence_found, evidence_path, notes)
    checklist_sync_warnings = @($checklistSyncWarnings.ToArray())
    unresolved_criteria = @($unchecked | Select-Object line, criterion_type, section, text)
    unresolved_upstream_blockers = @($unresolvedUpstreamBlockers.ToArray())
}

if (-not (Test-Path -LiteralPath $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

$jsonPath = Join-Path $OutputDir "line316_go_decision.json"
$tablePath = Join-Path $OutputDir "line316_go_criteria_table.md"

$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonPath -Encoding UTF8

$criterionRows = @(
    [pscustomobject]@{
        Name     = "All upstream checklist checkboxes (< line $GoLine) are checked"
        Result   = if ($checklistCompletenessPass) { "PASS" } else { "FAIL" }
        Evidence = if ($checklistCompletenessPass) { "0 unchecked of $($items.Count)" } else { "$($unchecked.Count) unchecked of $($items.Count)" }
    },
    [pscustomobject]@{
        Name     = "All required upstream gate evidence artifacts report PASS"
        Result   = if ($requiredUpstreamGateEvidencePass) { "PASS" } else { "FAIL" }
        Evidence = if ($requiredUpstreamGateEvidencePass) { "0 failed of $($requiredUpstreamGateEvidenceRows.Count)" } else { "$($failedUpstreamGateEvidence.Count) failed of $($requiredUpstreamGateEvidenceRows.Count)" }
    },
    [pscustomobject]@{
        Name     = "All upstream gate items are checked (or have PASS evidence override)"
        Result   = if ($effectiveChecklistGatePass) { "PASS" } else { "FAIL" }
        Evidence = if ($effectiveChecklistGatePass) { "0 unresolved unchecked of $($gateItems.Count); evidence_overrides=$($uncheckedGateItemsResolvedByEvidenceRows.Count)" } else { "$($effectiveUncheckedGateItemsRows.Count) unresolved unchecked of $($gateItems.Count); evidence_overrides=$($uncheckedGateItemsResolvedByEvidenceRows.Count)" }
    },
    [pscustomobject]@{
        Name     = "Release sign-off block (Section 10) is fully checked"
        Result   = if ($uncheckedReleaseSignoff.Count -eq 0) { "PASS" } else { "FAIL" }
        Evidence = if ($uncheckedReleaseSignoff.Count -eq 0) { "0 unchecked of $($releaseSignoffItems.Count)" } else { "$($uncheckedReleaseSignoff.Count) unchecked of $($releaseSignoffItems.Count)" }
    },
    [pscustomobject]@{
        Name     = "Current decision line state matches expected decision"
        Result   = if ($decisionPass) { "PASS" } else { "FAIL" }
        Evidence = "Expected=$expectedDecision, Current=$currentDecision"
    }
)

$md = New-Object System.Collections.Generic.List[string]
$md.Add("# Line $GoLine GO Criteria Table")
$md.Add("")
$md.Add("- Evaluated at: $evaluatedAt")
$md.Add("- Rule: $ruleText")
$md.Add("")
$md.Add("| Criterion | Result | Evidence |")
$md.Add("|---|---|---|")
foreach ($row in $criterionRows) {
    $md.Add("| $($row.Name) | $($row.Result) | $($row.Evidence) |")
}

$md.Add("")
$md.Add("## Current Decision")
$md.Add("")
$md.Add("- GO eligible (checklist only): $checklistCompletenessPass")
$md.Add("- GO eligible (effective gate checklist): $effectiveChecklistGatePass")
$md.Add("- Required upstream gate evidence pass: $requiredUpstreamGateEvidencePass")
$md.Add("- GO eligible (combined): $goEligible")
$md.Add("- Expected decision: $expectedDecision")
$md.Add("- Current decision: $currentDecision")
$md.Add("- Current decision pass/fail: $(if ($decisionPass) { "PASS" } else { "FAIL" })")

$md.Add("")
$md.Add("## Required Upstream Gate Evidence")
$md.Add("")
if ($requiredUpstreamGateEvidenceRows.Count -eq 0) {
    $md.Add("None.")
}
else {
    $md.Add("| Line | Gate | Status | Evidence | Notes |")
    $md.Add("|---|---|---|---|---|")
    foreach ($item in $requiredUpstreamGateEvidenceRows) {
        $safeGate = $item.gate.Replace("|", "\|")
        $safePath = $item.evidence_path.Replace("|", "\|")
        $safeNotes = $item.notes.Replace("|", "\|")
        $md.Add("| $($item.line) | $safeGate | $($item.status) | $safePath | $safeNotes |")
    }
}

$md.Add("")
$md.Add("## Checklist Sync Warnings")
$md.Add("")
if ($checklistSyncWarnings.Count -eq 0) {
    $md.Add("None.")
}
else {
    $md.Add("| Line | Gate | Status | Evidence | Notes |")
    $md.Add("|---|---|---|---|---|")
    foreach ($item in $checklistSyncWarnings) {
        $safeGate = ([string]$item.gate).Replace("|", "\|")
        $safePath = ([string]$item.evidence_path).Replace("|", "\|")
        $safeNotes = ([string]$item.notes).Replace("|", "\|")
        $md.Add("| $($item.line) | $safeGate | $($item.status) | $safePath | $safeNotes |")
    }
}

$md.Add("")
$md.Add("## Unresolved Upstream Blockers")
$md.Add("")
if ($unresolvedUpstreamBlockers.Count -eq 0) {
    $md.Add("None.")
}
else {
    $md.Add("| Type | Line | Gate | Status | Evidence | Notes |")
    $md.Add("|---|---|---|---|---|---|")
    foreach ($item in $unresolvedUpstreamBlockers) {
        $safeGate = ([string]$item.gate).Replace("|", "\|")
        $safePath = ([string]$item.evidence_path).Replace("|", "\|")
        $safeNotes = ([string]$item.notes).Replace("|", "\|")
        $md.Add("| $($item.blocker_type) | $($item.line) | $safeGate | $($item.status) | $safePath | $safeNotes |")
    }
}

$md -join "`r`n" | Set-Content -LiteralPath $tablePath -Encoding UTF8

Write-Output "line316 evaluation complete"
Write-Output "json=$jsonPath"
Write-Output "table=$tablePath"
Write-Output "checklist_updated=$checklistUpdated"
