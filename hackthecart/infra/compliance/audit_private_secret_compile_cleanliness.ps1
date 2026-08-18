param(
    [string]$RootDir = "",
    [string]$ReportRoot = "",
    [switch]$FailOnChecklistBlockers
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}
if ([string]::IsNullOrWhiteSpace($ReportRoot)) {
    $ReportRoot = Join-Path $RootDir "hackthecart\legal\audit-reports\private-secret"
}

$hackTheCartRoot = Join-Path $RootDir "hackthecart"
if (-not (Test-Path $hackTheCartRoot)) {
    throw "hackthecart root not found at $hackTheCartRoot"
}

$tallow = Join-Path $RootDir "target\debug\tallow.exe"
if (-not (Test-Path $tallow)) {
    Write-Host "[private-secret-audit] building tallow binary"
    cargo build --manifest-path (Join-Path $RootDir "Cargo.toml") --bin tallow | Out-Null
}

$stamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
$outDir = Join-Path $ReportRoot $stamp
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$files = Get-ChildItem -Path $hackTheCartRoot -Recurse -Filter "*.tl" -File | Sort-Object FullName
if ($files.Count -eq 0) {
    throw "no .tl files found under $hackTheCartRoot"
}

$qualifierPattern = '\b(private|secret)\b'
$checklistItem = "All private/secret types compile cleanly (no warnings disabled)"

$fileSummaries = New-Object System.Collections.Generic.List[object]
$nonCleanFiles = New-Object System.Collections.Generic.List[object]
$checklistBlockers = New-Object System.Collections.Generic.List[object]

$totalErrors = 0
$totalWarnings = 0
$filesWithQualifiers = 0

foreach ($file in $files) {
    $source = Get-Content -Path $file.FullName -Raw
    $qualifierMatches = [regex]::Matches($source, $qualifierPattern)
    $hasQualifiers = $qualifierMatches.Count -gt 0
    if ($hasQualifiers) {
        $filesWithQualifiers += 1
    }

    $stdoutPath = Join-Path $outDir ("{0}.stdout.json" -f [guid]::NewGuid().ToString("N"))
    $stderrPath = Join-Path $outDir ("{0}.stderr.txt" -f [guid]::NewGuid().ToString("N"))

    $cmd = '"' + $tallow + '" check --format json "' + $file.FullName + '" > "' + $stdoutPath + '" 2> "' + $stderrPath + '"'
    cmd /c $cmd | Out-Null
    $exitCode = $LASTEXITCODE

    $stdoutText = ""
    if (Test-Path $stdoutPath) {
        $stdoutText = Get-Content -Path $stdoutPath -Raw
        Remove-Item -Path $stdoutPath -Force -ErrorAction SilentlyContinue
    }

    $stderrText = ""
    if (Test-Path $stderrPath) {
        $stderrText = Get-Content -Path $stderrPath -Raw
        Remove-Item -Path $stderrPath -Force -ErrorAction SilentlyContinue
    }

    $parsed = $null
    $parseError = ""
    if (-not [string]::IsNullOrWhiteSpace($stdoutText)) {
        try {
            $parsed = $stdoutText | ConvertFrom-Json
        } catch {
            $parseError = $_.Exception.Message
        }
    } else {
        $parseError = "empty compiler JSON output"
    }

    $errors = $null
    $warnings = $null
    $diagnostics = @()
    if ($null -ne $parsed) {
        $errors = [int]$parsed.errors
        $warnings = [int]$parsed.warnings
        $totalErrors += $errors
        $totalWarnings += $warnings

        if ($null -ne $parsed.diagnostics) {
            foreach ($diag in $parsed.diagnostics) {
                $diagnostics += [ordered]@{
                    code = if ($null -eq $diag.code) { "" } else { [string]$diag.code }
                    severity = if ($null -eq $diag.severity) { "" } else { [string]$diag.severity }
                    message = if ($null -eq $diag.message) { "" } else { [string]$diag.message }
                    line = if ($null -eq $diag.line) { $null } else { [int]$diag.line }
                    column = if ($null -eq $diag.column) { $null } else { [int]$diag.column }
                    file = if ($null -eq $diag.file) { "" } else { [string]$diag.file }
                }
            }
        }
    }

    $privateSecretDiagnosticCount = 0
    foreach ($diag in $diagnostics) {
        if ([regex]::IsMatch($diag.message, $qualifierPattern) -or [regex]::IsMatch($diag.code, $qualifierPattern)) {
            $privateSecretDiagnosticCount += 1
        }
    }

    $isClean = ($exitCode -eq 0) -and ($parseError -eq "") -and ($errors -eq 0) -and ($warnings -eq 0)
    $isChecklistRelevant = $hasQualifiers -or ($privateSecretDiagnosticCount -gt 0)

    $relativePath = $file.FullName.Substring($hackTheCartRoot.Length).TrimStart("\", "/").Replace("\", "/")
    $fileSummary = [ordered]@{
        file = "hackthecart/$relativePath"
        has_private_or_secret_tokens = $hasQualifiers
        private_secret_token_count = $qualifierMatches.Count
        private_secret_diagnostic_count = $privateSecretDiagnosticCount
        exit_code = $exitCode
        parse_error = $parseError
        errors = $errors
        warnings = $warnings
        diagnostics_count = $diagnostics.Count
        checklist_relevant = $isChecklistRelevant
        clean = $isClean
    }
    $fileSummaries.Add($fileSummary)

    if (-not $isClean) {
        $nonCleanFiles.Add([ordered]@{
            file = $fileSummary.file
            has_private_or_secret_tokens = $hasQualifiers
            private_secret_token_count = $qualifierMatches.Count
            private_secret_diagnostic_count = $privateSecretDiagnosticCount
            exit_code = $exitCode
            parse_error = $parseError
            errors = $errors
            warnings = $warnings
            diagnostics = $diagnostics
            stderr = $stderrText
        })
    }

    if ($isChecklistRelevant -and -not $isClean) {
        $checklistBlockers.Add([ordered]@{
            file = $fileSummary.file
            reason = "checklist blocker for '$checklistItem'"
            has_private_or_secret_tokens = $hasQualifiers
            private_secret_token_count = $qualifierMatches.Count
            private_secret_diagnostic_count = $privateSecretDiagnosticCount
            exit_code = $exitCode
            parse_error = $parseError
            errors = $errors
            warnings = $warnings
            diagnostics = $diagnostics
            stderr = $stderrText
        })
    }
}

$report = [ordered]@{
    generated_at_utc = $stamp
    root_dir = $RootDir
    checklist_item = $checklistItem
    compiler_command = "tallow check --format json <file>"
    warnings_suppressed = $false
    totals = [ordered]@{
        tl_files_scanned = $files.Count
        files_with_private_or_secret_tokens = $filesWithQualifiers
        non_clean_files = $nonCleanFiles.Count
        total_errors = $totalErrors
        total_warnings = $totalWarnings
        checklist_relevant_files = @($fileSummaries | Where-Object { $_.checklist_relevant }).Count
        checklist_blockers = $checklistBlockers.Count
        checklist_pass = ($checklistBlockers.Count -eq 0)
    }
    checklist_blockers = $checklistBlockers
    non_clean_files = $nonCleanFiles
    files = $fileSummaries
}

$reportPath = Join-Path $outDir "private_secret_compile_audit.json"
$blockersPath = Join-Path $outDir "private_secret_compile_blockers.json"
$latestReportPath = Join-Path $ReportRoot "latest_private_secret_compile_audit.json"
$latestBlockersPath = Join-Path $ReportRoot "latest_private_secret_compile_blockers.json"
$latestPathFile = Join-Path $ReportRoot "latest_private_secret_report_path.txt"

$reportJson = $report | ConvertTo-Json -Depth 64
$blockersJson = $checklistBlockers | ConvertTo-Json -Depth 64

$reportJson | Set-Content -Path $reportPath -Encoding ascii
$blockersJson | Set-Content -Path $blockersPath -Encoding ascii
$reportJson | Set-Content -Path $latestReportPath -Encoding ascii
$blockersJson | Set-Content -Path $latestBlockersPath -Encoding ascii
$outDir | Set-Content -Path $latestPathFile -Encoding ascii

Write-Host ("[private-secret-audit] scanned {0} .tl files" -f $files.Count)
Write-Host ("[private-secret-audit] checklist blockers: {0}" -f $checklistBlockers.Count)
Write-Host ("[private-secret-audit] report: {0}" -f $reportPath)

if ($FailOnChecklistBlockers -and $checklistBlockers.Count -gt 0) {
    throw "[private-secret-audit] checklist blocker present: $checklistItem"
}
