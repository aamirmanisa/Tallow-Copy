[CmdletBinding()]
param(
    [string]$OldCycle1EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle1_old.json",
    [string]$NewCycle1EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle1_new.json",
    [string]$OldCycle2EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle2_old.json",
    [string]$NewCycle2EvidencePath = "E:\Nixe\artifacts\dual_cycle\cycle2_new.json",
    [string]$OutputJsonPath = "E:\Nixe\tallow-search\artifacts\swarm2\dual_cycle_slo_gate_latest.json"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Test-EvidenceFile {
    param([Parameter(Mandatory = $true)][string]$Path)

    $exists = Test-Path -LiteralPath $Path -PathType Leaf
    $jsonValid = $false
    $parseError = $null
    $sizeBytes = 0
    $lastWriteUtc = $null

    if ($exists) {
        $item = Get-Item -LiteralPath $Path
        $sizeBytes = [long]$item.Length
        $lastWriteUtc = $item.LastWriteTimeUtc.ToString("o")

        try {
            $raw = Get-Content -LiteralPath $Path -Raw
            if ([string]::IsNullOrWhiteSpace($raw)) {
                $parseError = "empty file"
            } else {
                $null = $raw | ConvertFrom-Json
                $jsonValid = $true
            }
        } catch {
            $parseError = $_.Exception.Message
        }
    }

    return [pscustomobject]@{
        path = $Path
        exists = $exists
        json_valid = $jsonValid
        size_bytes = $sizeBytes
        last_write_utc = $lastWriteUtc
        parse_error = $parseError
    }
}

$evidenceChecks = @(
    (Test-EvidenceFile -Path $OldCycle1EvidencePath),
    (Test-EvidenceFile -Path $NewCycle1EvidencePath),
    (Test-EvidenceFile -Path $OldCycle2EvidencePath),
    (Test-EvidenceFile -Path $NewCycle2EvidencePath)
)

$missingPaths = @($evidenceChecks | Where-Object { -not $_.exists } | ForEach-Object { [string]$_.path })
$invalidJsonPaths = @($evidenceChecks | Where-Object { $_.exists -and (-not $_.json_valid) } | ForEach-Object { [string]$_.path })

$allEvidencePresent = ($missingPaths.Count -eq 0)
$allEvidenceJsonValid = (($missingPaths.Count -eq 0) -and ($invalidJsonPaths.Count -eq 0))
$line272GatePass = ($allEvidencePresent -and $allEvidenceJsonValid)

$result = [ordered]@{
    generated_at_utc = [DateTime]::UtcNow.ToString("o")
    checklist_line = 272
    line_key = "8.run_dual_old_new_pipelines_for_2_full_cycles"
    gate_name = "dual_cycle_old_new_2_full_cycles"
    line_272_gate_pass = $line272GatePass
    status = $(if ($line272GatePass) { "PASS" } else { "FAIL" })
    all_evidence_present = $allEvidencePresent
    all_evidence_json_valid = $allEvidenceJsonValid
    missing_paths = $missingPaths
    invalid_json_paths = $invalidJsonPaths
    evidence_checks = $evidenceChecks
}

$outputDir = Split-Path -Parent $OutputJsonPath
if (-not [string]::IsNullOrWhiteSpace($outputDir)) {
    New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
}

$resultJson = $result | ConvertTo-Json -Depth 8
Set-Content -LiteralPath $OutputJsonPath -Value $resultJson -Encoding UTF8

$resultJson
