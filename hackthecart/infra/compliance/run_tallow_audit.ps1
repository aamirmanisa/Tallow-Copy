param(
    [string]$RootDir = "",
    [string]$TargetsFile = "",
    [string]$ReportRoot = "",
    [string]$ComplianceBucketUrl = $env:COMPLIANCE_BUCKET_URL,
    [string]$ComplianceUploadRequired = $env:COMPLIANCE_UPLOAD_REQUIRED,
    [string]$ComplianceUploadRetries = $env:COMPLIANCE_UPLOAD_RETRIES
)

$ErrorActionPreference = "Stop"

function Test-Truthy {
    param(
        [string]$Value
    )
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }
    switch ($Value.Trim().ToLowerInvariant()) {
        "1" { return $true }
        "true" { return $true }
        "yes" { return $true }
        "on" { return $true }
        default { return $false }
    }
}

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\\..\\..")).Path
}
if ([string]::IsNullOrWhiteSpace($TargetsFile)) {
    $TargetsFile = Join-Path $RootDir "hackthecart\\infra\\compliance\\audit_targets.txt"
}
if ([string]::IsNullOrWhiteSpace($ReportRoot)) {
    $ReportRoot = Join-Path $RootDir "hackthecart\\legal\\audit-reports"
}

$stamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
$outDir = Join-Path $ReportRoot $stamp
$uploadRequired = Test-Truthy $ComplianceUploadRequired
$uploadRetries = 3

if (-not [string]::IsNullOrWhiteSpace($ComplianceUploadRetries)) {
    [int]$parsedRetries = 0
    if ([int]::TryParse($ComplianceUploadRetries, [ref]$parsedRetries) -and $parsedRetries -ge 1) {
        $uploadRetries = $parsedRetries
    }
}

$tallow = Join-Path $RootDir "target\\debug\\tallow.exe"
if (-not (Test-Path $tallow)) {
    Write-Host "[audit] building tallow binary"
    cargo build --manifest-path (Join-Path $RootDir "Cargo.toml") --bin tallow | Out-Null
}

New-Item -ItemType Directory -Force -Path $outDir | Out-Null
Write-Host "[audit] output dir: $outDir"

$targets = Get-Content -Path $TargetsFile | Where-Object {
    -not [string]::IsNullOrWhiteSpace($_) -and -not $_.Trim().StartsWith("#")
}

foreach ($target in $targets) {
    $src = Join-Path $RootDir $target
    if (-not (Test-Path $src)) {
        throw "[audit] missing target: $src"
    }

    $name = [System.IO.Path]::GetFileNameWithoutExtension($target)
    $out = Join-Path $outDir "$name.json"

    Write-Host "[audit] $target"
    & $tallow audit --format json $src | Set-Content -Path $out -Encoding ascii
    if ($LASTEXITCODE -ne 0) {
        throw "[audit] tallow audit failed for $target"
    }

    $raw = Get-Content -Path $out -Raw
    $errorsMatch = [regex]::Match($raw, '"errors"\s*:\s*(\d+)')
    $warningsMatch = [regex]::Match($raw, '"warnings"\s*:\s*(\d+)')
    if (-not $errorsMatch.Success -or -not $warningsMatch.Success) {
        throw "[audit] unable to parse errors/warnings from $out"
    }
    $errors = [int]$errorsMatch.Groups[1].Value
    $warnings = [int]$warningsMatch.Groups[1].Value
    if ($errors -ne 0 -or $warnings -ne 0) {
        throw "[audit] non-clean report for $target (errors=$errors warnings=$warnings)"
    }
}

$archiveStatus = "skipped_no_bucket"
$uploadAttempted = $false
$uploadSuccess = $false
$archiveDestination = ""

if (-not [string]::IsNullOrWhiteSpace($ComplianceBucketUrl)) {
    $scope = $env:COMPLIANCE_ARCHIVE_PREFIX
    if ([string]::IsNullOrWhiteSpace($scope)) {
        $repo = if ([string]::IsNullOrWhiteSpace($env:GITHUB_REPOSITORY)) { "local" } else { $env:GITHUB_REPOSITORY }
        $runId = if ([string]::IsNullOrWhiteSpace($env:GITHUB_RUN_ID)) { "manual" } else { $env:GITHUB_RUN_ID }
        $scope = "$repo/$runId"
    }
    $scope = $scope -replace "/", "-"
    $archiveDestination = "{0}/{1}/{2}" -f $ComplianceBucketUrl.TrimEnd('/'), $scope, $stamp
    $uploadAttempted = $true

    for ($attempt = 1; $attempt -le $uploadRetries; $attempt++) {
        Write-Host "[audit] archiving reports to $archiveDestination (attempt $attempt/$uploadRetries)"
        & $tallow copy $outDir $archiveDestination
        if ($LASTEXITCODE -eq 0) {
            $uploadSuccess = $true
            $archiveStatus = "uploaded"
            break
        }

        Write-Warning "[audit] archive attempt $attempt failed"
        if ($attempt -lt $uploadRetries) {
            Start-Sleep -Seconds $attempt
        }
    }

    if (-not $uploadSuccess) {
        $archiveStatus = "upload_failed"
    }
}

$evidence = [ordered]@{
    generated_at_utc = $stamp
    report_dir = $outDir
    targets_file = $TargetsFile
    compliance_bucket_url = if ([string]::IsNullOrWhiteSpace($ComplianceBucketUrl)) { "" } else { $ComplianceBucketUrl }
    compliance_destination = $archiveDestination
    archive_status = $archiveStatus
    upload_attempted = $uploadAttempted
    upload_success = $uploadSuccess
    upload_required = $uploadRequired
    upload_retries = $uploadRetries
}
$archiveEvidencePath = Join-Path $outDir "archive_evidence.json"
$evidenceJson = $evidence | ConvertTo-Json -Depth 5
$evidenceJson | Set-Content -Path $archiveEvidencePath -Encoding ascii
$evidenceJson | Set-Content -Path (Join-Path $ReportRoot "latest_archive_evidence.json") -Encoding ascii
$outDir | Set-Content -Path (Join-Path $ReportRoot "latest_audit_report_path.txt") -Encoding ascii

Write-Host "[audit] archive status: $archiveStatus"
Write-Host "[audit] archive evidence: $archiveEvidencePath"

if ($uploadRequired -and -not $uploadSuccess) {
    throw "[audit] compliance upload required but reports were not archived"
}

Write-Host "[audit] clean reports generated"
