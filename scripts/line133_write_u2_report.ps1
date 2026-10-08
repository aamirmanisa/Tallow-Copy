[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$ArtifactsRoot = "",
    [string]$SummaryJsonPath = "",
    [string]$ReportPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-FullPath {
    param([Parameter(Mandatory = $true)][string]$PathValue)
    return [System.IO.Path]::GetFullPath($PathValue)
}

function Get-LatestFileByPattern {
    param(
        [Parameter(Mandatory = $true)][string]$DirectoryPath,
        [Parameter(Mandatory = $true)][string]$Pattern
    )

    if (-not (Test-Path -LiteralPath $DirectoryPath -PathType Container)) {
        return $null
    }

    return Get-ChildItem -LiteralPath $DirectoryPath -File -Filter $Pattern -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
}

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = Resolve-FullPath -PathValue (Join-Path $scriptRoot "..")
} else {
    $RepoRoot = Resolve-FullPath -PathValue $RepoRoot
}

if ([string]::IsNullOrWhiteSpace($ArtifactsRoot)) {
    $ArtifactsRoot = Join-Path $RepoRoot "tallow-search\artifacts\line133"
}
$ArtifactsRoot = Resolve-FullPath -PathValue $ArtifactsRoot

if ([string]::IsNullOrWhiteSpace($ReportPath)) {
    $ReportPath = Join-Path $RepoRoot "tallow-search\artifacts\swarm3\U2_line133.md"
}
$ReportPath = Resolve-FullPath -PathValue $ReportPath
$reportDir = Split-Path -Parent $ReportPath
if (-not (Test-Path -LiteralPath $reportDir -PathType Container)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}

if ([string]::IsNullOrWhiteSpace($SummaryJsonPath)) {
    $latestSummary = Get-LatestFileByPattern -DirectoryPath $ArtifactsRoot -Pattern "line133_run_summary_*.json"
    if ($null -eq $latestSummary) {
        throw "No run summary found in $ArtifactsRoot"
    }
    $SummaryJsonPath = $latestSummary.FullName
} else {
    $SummaryJsonPath = Resolve-FullPath -PathValue $SummaryJsonPath
}

if (-not (Test-Path -LiteralPath $SummaryJsonPath -PathType Leaf)) {
    throw "Summary JSON not found: $SummaryJsonPath"
}

$summary = Get-Content -LiteralPath $SummaryJsonPath -Raw | ConvertFrom-Json

$lines = New-Object System.Collections.Generic.List[string]
$lines.Add("# U2 Line 133 Execution Report")
$lines.Add("")
$lines.Add('- checklist_line: `133` (`Execute one known-good request per level in same environment.`)')
$lines.Add(('- generated_at_utc: `{0}`' -f $summary.generated_at_utc))
$lines.Add(('- run_stamp: `{0}`' -f $summary.run_stamp))
$lines.Add(('- repo_root: `{0}`' -f $summary.repo_root))
$lines.Add(('- artifacts_root: `{0}`' -f $summary.artifacts_root))
$lines.Add(('- known_good_request_url: `{0}`' -f $summary.known_good_request_url))
$lines.Add("")
$lines.Add("## Preflight")
$lines.Add("")
$lines.Add(('- hard_passed: `{0}`' -f $summary.preflight.hard_passed))
$lines.Add(('- exit_code: `{0}`' -f $summary.preflight.exit_code))
$lines.Add(('- all_passed: `{0}`' -f $summary.preflight.all_passed))
$lines.Add(('- required_readiness_passed: `{0}`' -f $summary.preflight.required_readiness_passed))
$lines.Add(('- failure_class: `{0}`' -f $summary.preflight.failure_class))
$lines.Add(('- failure_classes: `{0}`' -f (($summary.preflight.failure_classes | ForEach-Object { [string]$_ }) -join ", ")))
$lines.Add(('- failed_check_names: `{0}`' -f (($summary.preflight.failed_check_names | ForEach-Object { [string]$_ }) -join ", ")))
$lines.Add(('- summary_json: `{0}`' -f $summary.preflight.summary_json_path))
$lines.Add(('- summary_txt: `{0}`' -f $summary.preflight.summary_text_path))
$lines.Add(('- output_log: `{0}`' -f $summary.preflight.output_log_path))
$lines.Add("")
$lines.Add("## Run Matrix (L1-L5)")
$lines.Add("")
$lines.Add("| level | preflight_passed | executed | success | exit_code | status_hint | job_id | notes | evidence |")
$lines.Add("|---|---:|---:|---:|---:|---|---|---|---|")
foreach ($row in $summary.level_results) {
    $evidence = ""
    if (-not [string]::IsNullOrWhiteSpace([string]$row.metrics_csv)) {
        $evidence = [string]$row.metrics_csv
    } elseif (-not [string]::IsNullOrWhiteSpace([string]$summary.level_matrix_csv)) {
        $evidence = [string]$summary.level_matrix_csv
    }

    $lines.Add((
            "| {0} | {1} | {2} | {3} | {4} | {5} | {6} | {7} | `{8}` |" -f `
                $row.level,
                $row.preflight_passed,
                $row.executed,
                $row.success,
                $row.exit_code,
                $row.status_hint,
                $row.job_id,
                $row.notes,
                $evidence
        ))
}
$lines.Add("")
$lines.Add("## Evidence Paths")
$lines.Add("")
$lines.Add(('- run_summary_json: `{0}`' -f $SummaryJsonPath))
$lines.Add(('- level_matrix_csv: `{0}`' -f $summary.level_matrix_csv))
$lines.Add(('- run_summary_txt: `{0}`' -f (Join-Path $ArtifactsRoot ("line133_run_summary_{0}.txt" -f $summary.run_stamp))))
$lines.Add(('- smoke_output_log: `{0}`' -f $summary.smoke.output_log_path))
$lines.Add(('- smoke_metrics_csv: `{0}`' -f $summary.smoke.copied_metrics_csv))
$lines.Add(('- smoke_summary_txt: `{0}`' -f $summary.smoke.copied_summary_txt))
$lines.Add("")
$lines.Add("## Outcome")
$lines.Add("")
$lines.Add(('- successful_level_count: `{0}` / `5`' -f $summary.successful_level_count))
$lines.Add(('- all_levels_successful: `{0}`' -f $summary.all_levels_successful))
$lines.Add(('- smoke_attempted: `{0}`' -f $summary.smoke.attempted))
$lines.Add(('- smoke_exit_code: `{0}`' -f $summary.smoke.exit_code))
$lines.Add(('- smoke_error: `{0}`' -f $summary.smoke.error))

Set-Content -LiteralPath $ReportPath -Value $lines -Encoding UTF8
Write-Host ("Wrote report: {0}" -f $ReportPath)
