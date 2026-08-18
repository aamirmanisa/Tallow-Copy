[CmdletBinding()]
param(
    [string]$ManifestPath = "",
    [string]$OutputPath = "",
    [string]$SuiteReportPath = "",
    [switch]$RefreshManifest
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$scriptRoot = if ([string]::IsNullOrWhiteSpace($PSScriptRoot)) {
    Split-Path -Parent $MyInvocation.MyCommand.Path
} else {
    $PSScriptRoot
}

if ([string]::IsNullOrWhiteSpace($ManifestPath)) {
    $ManifestPath = Join-Path $scriptRoot "..\\launch_evidence_manifest.json"
}
if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $OutputPath = Join-Path $scriptRoot "..\\generated\\LAUNCH_EVIDENCE_STATUS_BOARD.md"
}
if ([string]::IsNullOrWhiteSpace($SuiteReportPath)) {
    $SuiteReportPath = Join-Path $scriptRoot "..\\generated\\suites\\latest_launch_readiness_suite.json"
}

function Get-RepoRootFromManifestPath {
    param([Parameter(Mandatory = $true)][string]$Path)

    $full = [System.IO.Path]::GetFullPath($Path)
    $launchEvidenceDir = Split-Path -Parent $full
    $legalDir = Split-Path -Parent $launchEvidenceDir
    return Split-Path -Parent $legalDir
}

function Get-StatusForItem {
    param(
        [Parameter(Mandatory = $true)]$Item,
        [Parameter(Mandatory = $true)][string]$RepoRoot,
        [Parameter(Mandatory = $true)][hashtable]$StrictCheckStatusMap
    )

    $expected = @($Item.expected_evidence_paths)
    $existing = @()
    foreach ($relPath in $expected) {
        if (Test-Path (Join-Path $RepoRoot $relPath)) {
            $existing += $relPath
        }
    }

    $status = if ($existing.Count -eq 0) {
        "evidence_missing"
    } elseif ($existing.Count -lt $expected.Count) {
        "evidence_partial"
    } else {
        "evidence_present"
    }

    $strictGateCheck = ""
    if ($Item.PSObject.Properties.Name -contains "strict_gate_check") {
        $strictGateCheck = [string]$Item.strict_gate_check
    }
    $strictGateStatus = "not_required"
    if (-not [string]::IsNullOrWhiteSpace($strictGateCheck)) {
        if ($StrictCheckStatusMap.ContainsKey($strictGateCheck)) {
            $strictGateStatus = [string]$StrictCheckStatusMap[$strictGateCheck]
            if (($strictGateStatus -ne "PASS") -and ($status -eq "evidence_present")) {
                $status = "verification_failed"
            }
        } else {
            $strictGateStatus = "unknown"
            if ($status -eq "evidence_present") {
                $status = "evidence_partial"
            }
        }
    }

    [PSCustomObject]@{
        status = $status
        existing = $existing
        strict_gate_status = $strictGateStatus
    }
}

function Escape-Markdown {
    param([string]$Text)
    if ($null -eq $Text) { return "" }
    return ($Text -replace "\|", "\\|")
}

function Set-ObjectProperty {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter()]$Value
    )
    if ($Object.PSObject.Properties.Name -contains $Name) {
        $Object.$Name = $Value
    } else {
        $Object | Add-Member -NotePropertyName $Name -NotePropertyValue $Value -Force
    }
}

if (-not (Test-Path $ManifestPath)) {
    throw "Manifest not found: $ManifestPath"
}

$manifestFullPath = [System.IO.Path]::GetFullPath($ManifestPath)
$outputFullPath = [System.IO.Path]::GetFullPath($OutputPath)
$repoRoot = Get-RepoRootFromManifestPath -Path $manifestFullPath
$manifest = Get-Content -Raw -Path $manifestFullPath | ConvertFrom-Json
$suite = $null
if (Test-Path $SuiteReportPath) {
    try {
        $suite = Get-Content -Raw -Path $SuiteReportPath | ConvertFrom-Json
    } catch {
        $suite = $null
    }
}

$strictCheckStatusMap = @{}
if ($null -ne $suite) {
    foreach ($check in @($suite.checks)) {
        $checkName = [string]$check.check
        if (-not [string]::IsNullOrWhiteSpace($checkName)) {
            $strictCheckStatusMap[$checkName] = [string]$check.status
        }
    }
}

$items = @($manifest.items)
$computed = foreach ($item in $items) {
    $result = Get-StatusForItem -Item $item -RepoRoot $repoRoot -StrictCheckStatusMap $strictCheckStatusMap
    Set-ObjectProperty -Object $item -Name "current_status" -Value $result.status
    Set-ObjectProperty -Object $item -Name "existing_evidence_paths" -Value @($result.existing)
    Set-ObjectProperty -Object $item -Name "strict_gate_status" -Value $result.strict_gate_status
    $item
}

if ($RefreshManifest) {
    $manifest.generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    $manifest.items = $computed
    $manifest | ConvertTo-Json -Depth 10 | Set-Content -Encoding UTF8 $manifestFullPath
}

$total = $computed.Count
$blockers = @($computed | Where-Object { $_.blocker -eq $true })
$nonBlockers = @($computed | Where-Object { $_.blocker -ne $true })

$statusOrder = @("evidence_present", "evidence_partial", "evidence_missing", "verification_failed")
$statusCounts = @{}
foreach ($statusName in $statusOrder) {
    $statusCounts[$statusName] = @($computed | Where-Object { $_.current_status -eq $statusName }).Count
}
$blockerStatusCounts = @{}
foreach ($statusName in $statusOrder) {
    $blockerStatusCounts[$statusName] = @($blockers | Where-Object { $_.current_status -eq $statusName }).Count
}

$lines = New-Object System.Collections.Generic.List[string]
$generatedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-dd HH:mm:ss 'UTC'")
$lines.Add("# Launch Evidence Status Board")
$lines.Add("")
$lines.Add("- Generated: $generatedAt")
$lines.Add('- Manifest: `legal/launch-evidence/launch_evidence_manifest.json`')
$lines.Add("- Checklist scope: unchecked items only")
$lines.Add("")
$lines.Add("## Summary")
$lines.Add("")
$lines.Add("| Metric | Value |")
$lines.Add("|---|---:|")
$lines.Add("| Total remaining items | $total |")
$lines.Add("| Blocker items | $($blockers.Count) |")
$lines.Add("| Non-blocker items | $($nonBlockers.Count) |")
$lines.Add("| Evidence present | $($statusCounts.evidence_present) |")
$lines.Add("| Evidence partial | $($statusCounts.evidence_partial) |")
$lines.Add("| Evidence missing | $($statusCounts.evidence_missing) |")
$lines.Add("| Verification failed | $($statusCounts.verification_failed) |")
$lines.Add("")
$lines.Add("## Blocker Status")
$lines.Add("")
$lines.Add("| Status | Count |")
$lines.Add("|---|---:|")
$lines.Add("| evidence_present | $($blockerStatusCounts.evidence_present) |")
$lines.Add("| evidence_partial | $($blockerStatusCounts.evidence_partial) |")
$lines.Add("| evidence_missing | $($blockerStatusCounts.evidence_missing) |")
$lines.Add("| verification_failed | $($blockerStatusCounts.verification_failed) |")
$lines.Add("")
if ($null -ne $suite) {
    $suiteChecks = @($suite.checks)
    $suitePass = @($suiteChecks | Where-Object { $_.status -eq "PASS" }).Count
    $suiteFail = @($suiteChecks | Where-Object { $_.status -eq "FAIL" }).Count
    $lines.Add("## Strict Gate Summary")
    $lines.Add("")
    $lines.Add("| Metric | Value |")
    $lines.Add("|---|---:|")
    $lines.Add("| Strict checks | $($suiteChecks.Count) |")
    $lines.Add("| Strict checks PASS | $suitePass |")
    $lines.Add("| Strict checks FAIL | $suiteFail |")
    $lines.Add("")
    $lines.Add("| Check | Status | Exit Code |")
    $lines.Add("|---|---|---:|")
    foreach ($check in $suiteChecks) {
        $lines.Add("| $(Escape-Markdown $check.check) | $(Escape-Markdown $check.status) | $($check.exit_code) |")
    }
    $lines.Add("")
}

$lines.Add("## Remaining Items")
$lines.Add("")
$lines.Add("| ID | Section | Blocker | Status | Strict Gate | Strict Result | Expected Evidence Paths | Existing Evidence Paths | Checklist Item |")
$lines.Add("|---|---|---|---|---|---|---|---|---|")

foreach ($item in $computed) {
    $expected = @($item.expected_evidence_paths) -join "<br>"
    $existing = if (@($item.existing_evidence_paths).Count -gt 0) {
        @($item.existing_evidence_paths) -join "<br>"
    } else {
        "_none_"
    }
    $blocker = if ($item.blocker) { "yes" } else { "no" }
    $strictGate = ""
    if ($item.PSObject.Properties.Name -contains "strict_gate_check") {
        $strictGate = [string]$item.strict_gate_check
    }
    if ([string]::IsNullOrWhiteSpace($strictGate)) {
        $strictGate = "_none_"
    }
    $strictResult = [string]$item.strict_gate_status
    if ([string]::IsNullOrWhiteSpace($strictResult)) {
        $strictResult = "_none_"
    }

    $lines.Add("| $(Escape-Markdown $item.id) | $(Escape-Markdown $item.section) | $blocker | $(Escape-Markdown $item.current_status) | $(Escape-Markdown $strictGate) | $(Escape-Markdown $strictResult) | $(Escape-Markdown $expected) | $(Escape-Markdown $existing) | $(Escape-Markdown $item.checklist_text) |")
}

$outDir = Split-Path -Parent $outputFullPath
if (-not (Test-Path $outDir)) {
    New-Item -ItemType Directory -Path $outDir -Force | Out-Null
}

$lines -join [Environment]::NewLine | Set-Content -Encoding UTF8 $outputFullPath
Write-Output "Wrote status board: $outputFullPath"
