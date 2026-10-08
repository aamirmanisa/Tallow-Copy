[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputPath,

    [string]$ReportPath,

    [string[]]$ExpectedCsvHeaders = @(
        'wave',
        'url',
        'status',
        'body_len',
        'is_json',
        'is_graphql',
        'auth_blocked',
        'rate_limited',
        'retryable',
        'error_kind'
    ),

    [string[]]$RequiredFullJsonRowKeys = @(
        'wave',
        'url',
        'status',
        'body',
        'body_len',
        'is_json',
        'is_graphql',
        'auth_blocked',
        'rate_limited',
        'retryable',
        'error_kind'
    )
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Resolve-AbsolutePath {
    param(
        [Parameter(Mandatory = $true)][string]$PathValue,
        [switch]$MustExist
    )

    $candidate = if ([System.IO.Path]::IsPathRooted($PathValue)) {
        $PathValue
    }
    else {
        Join-Path -Path (Get-Location).Path -ChildPath $PathValue
    }

    if ($MustExist) {
        if (-not (Test-Path -LiteralPath $candidate)) {
            throw "Path not found: $candidate"
        }
        return (Resolve-Path -LiteralPath $candidate).Path
    }

    return [System.IO.Path]::GetFullPath($candidate)
}

function Test-ObjectHasProperty {
    param(
        [Parameter(Mandatory = $true)][object]$InputObject,
        [Parameter(Mandatory = $true)][string]$Name
    )

    if ($InputObject -is [System.Collections.IDictionary]) {
        return $InputObject.Contains($Name)
    }

    return $null -ne $InputObject.PSObject.Properties[$Name]
}

function Get-RunDirectories {
    param([Parameter(Mandatory = $true)][string]$ResolvedInputPath)

    $item = Get-Item -LiteralPath $ResolvedInputPath
    if (-not $item.PSIsContainer) {
        throw "InputPath must be a directory (run folder or launch folder): $ResolvedInputPath"
    }

    $runs = @(Get-ChildItem -LiteralPath $ResolvedInputPath -Directory | Where-Object { $_.Name -match '^run_[0-9]+$' } | Sort-Object Name)
    if ($runs.Count -gt 0) {
        return @($runs.FullName)
    }

    return @($ResolvedInputPath)
}

function Get-RunArtifactPath {
    param(
        [Parameter(Mandatory = $true)][string]$RunDir,
        [Parameter(Mandatory = $true)][string]$Filter
    )

    $matches = @(Get-ChildItem -LiteralPath $RunDir -Filter $Filter -File -ErrorAction SilentlyContinue | Sort-Object Name)
    if ($matches.Count -eq 0) {
        return $null
    }

    if ($matches.Count -gt 1) {
        throw "Multiple artifacts matched '$Filter' in '$RunDir': $($matches.Name -join ', ')"
    }

    return $matches[0].FullName
}

function Parse-CsvHeaderLine {
    param([Parameter(Mandatory = $true)][string]$HeaderLine)

    $pieces = $HeaderLine -split ','
    $normalized = @()
    foreach ($piece in $pieces) {
        $token = $piece.Trim()
        if ($token.StartsWith('"') -and $token.EndsWith('"') -and $token.Length -ge 2) {
            $token = $token.Substring(1, $token.Length - 2)
        }
        $normalized += $token
    }

    return $normalized
}

function Validate-CsvHeaderOrder {
    param(
        [Parameter(Mandatory = $true)][string]$CsvPath,
        [Parameter(Mandatory = $true)][string[]]$ExpectedHeaders
    )

    $line = Get-Content -LiteralPath $CsvPath -TotalCount 1
    if ([string]::IsNullOrWhiteSpace($line)) {
        return [pscustomobject]@{
            passed = $false
            actual_headers = @()
            mismatches = @('CSV header line is empty.')
        }
    }

    $actual = @(Parse-CsvHeaderLine -HeaderLine $line)
    $mismatches = @()

    if ($actual.Count -ne $ExpectedHeaders.Count) {
        $mismatches += "Header count mismatch. expected=$($ExpectedHeaders.Count) actual=$($actual.Count)."
    }

    $max = [Math]::Max($actual.Count, $ExpectedHeaders.Count)
    for ($i = 0; $i -lt $max; $i++) {
        $expected = if ($i -lt $ExpectedHeaders.Count) { $ExpectedHeaders[$i] } else { '<missing>' }
        $seen = if ($i -lt $actual.Count) { $actual[$i] } else { '<missing>' }

        if ($expected -ne $seen) {
            $mismatches += "Column[$i] expected='$expected' actual='$seen'."
        }
    }

    return [pscustomobject]@{
        passed = ($mismatches.Count -eq 0)
        actual_headers = $actual
        mismatches = $mismatches
    }
}

function Get-FullJsonRows {
    param([Parameter(Mandatory = $true)][string]$FullJsonPath)

    $raw = Get-Content -LiteralPath $FullJsonPath -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        throw "Full JSON file is empty: $FullJsonPath"
    }

    try {
        $parsed = $raw | ConvertFrom-Json
    }
    catch {
        throw "Invalid JSON in '$FullJsonPath': $($_.Exception.Message)"
    }

    if ($parsed -is [System.Array]) {
        return @($parsed)
    }

    if (Test-ObjectHasProperty -InputObject $parsed -Name 'rows') {
        return @($parsed.rows)
    }

    throw "Unsupported full JSON shape in '$FullJsonPath'. Expected top-level array or object with 'rows'."
}

function Validate-FullJsonRows {
    param(
        [Parameter(Mandatory = $true)][object[]]$Rows,
        [Parameter(Mandatory = $true)][string[]]$RequiredKeys
    )

    $violations = @()
    for ($i = 0; $i -lt $Rows.Count; $i++) {
        $row = $Rows[$i]
        if ($null -eq $row) {
            $violations += "Row[$i] is null."
            continue
        }

        foreach ($key in $RequiredKeys) {
            if (-not (Test-ObjectHasProperty -InputObject $row -Name $key)) {
                $violations += "Row[$i] missing required key '$key'."
            }
        }
    }

    return [pscustomobject]@{
        passed = ($violations.Count -eq 0)
        violations = $violations
        rows_total = $Rows.Count
    }
}

$resolvedInputPath = Resolve-AbsolutePath -PathValue $InputPath -MustExist
$runDirs = @(Get-RunDirectories -ResolvedInputPath $resolvedInputPath)

$runReports = @()
foreach ($runDir in $runDirs) {
    $runName = Split-Path -Path $runDir -Leaf

    $runErrors = @()
    $csvPath = $null
    $fullJsonPath = $null
    $csvHeaderResult = $null
    $jsonRowsResult = $null

    try {
        $csvPath = Get-RunArtifactPath -RunDir $runDir -Filter '*.csv'
        if ($null -eq $csvPath) {
            throw "No CSV file found in run directory."
        }
        $csvHeaderResult = Validate-CsvHeaderOrder -CsvPath $csvPath -ExpectedHeaders $ExpectedCsvHeaders
    }
    catch {
        $runErrors += "CSV validation error: $($_.Exception.Message)"
    }

    try {
        $fullJsonPath = Get-RunArtifactPath -RunDir $runDir -Filter '*_full.json'
        if ($null -eq $fullJsonPath) {
            throw "No '*_full.json' file found in run directory."
        }

        $rows = Get-FullJsonRows -FullJsonPath $fullJsonPath
        $jsonRowsResult = Validate-FullJsonRows -Rows $rows -RequiredKeys $RequiredFullJsonRowKeys
    }
    catch {
        $runErrors += "Full JSON validation error: $($_.Exception.Message)"
    }

    $runPassed = ($runErrors.Count -eq 0) -and
        ($null -ne $csvHeaderResult) -and $csvHeaderResult.passed -and
        ($null -ne $jsonRowsResult) -and $jsonRowsResult.passed

    $csvHeaderActual = @()
    $csvHeaderMismatches = @()
    $csvHeaderValid = $false
    if ($null -ne $csvHeaderResult) {
        $csvHeaderActual = @($csvHeaderResult.actual_headers)
        $csvHeaderMismatches = @($csvHeaderResult.mismatches)
        $csvHeaderValid = [bool]$csvHeaderResult.passed
    }

    $fullJsonRowsTotal = 0
    $fullJsonKeyViolations = @()
    $fullJsonRequiredKeysValid = $false
    if ($null -ne $jsonRowsResult) {
        $fullJsonRowsTotal = [int]$jsonRowsResult.rows_total
        $fullJsonKeyViolations = @($jsonRowsResult.violations)
        $fullJsonRequiredKeysValid = [bool]$jsonRowsResult.passed
    }

    $runReports += [pscustomobject]@{
        run_id = $runName
        run_dir = $runDir
        csv_path = $csvPath
        csv_header_expected = $ExpectedCsvHeaders
        csv_header_actual = $csvHeaderActual
        csv_header_mismatches = $csvHeaderMismatches
        csv_header_valid = $csvHeaderValid
        full_json_path = $fullJsonPath
        required_full_json_row_keys = $RequiredFullJsonRowKeys
        full_json_rows_total = $fullJsonRowsTotal
        full_json_key_violations = $fullJsonKeyViolations
        full_json_required_keys_valid = $fullJsonRequiredKeysValid
        errors = $runErrors
        passed = $runPassed
    }
}

$runsPassed = @($runReports | Where-Object { $_.passed }).Count
$runsFailed = $runReports.Count - $runsPassed

$report = [ordered]@{
    schema_version = 'tallow.output.schema.validation.v1'
    validated_at_utc = (Get-Date).ToUniversalTime().ToString('o')
    input_path = $resolvedInputPath
    expected_csv_headers = $ExpectedCsvHeaders
    required_full_json_row_keys = $RequiredFullJsonRowKeys
    runs_total = $runReports.Count
    runs_passed = $runsPassed
    runs_failed = $runsFailed
    passed = ($runsFailed -eq 0)
    runs = $runReports
}

$resolvedReportPath = if ([string]::IsNullOrWhiteSpace($ReportPath)) {
    Join-Path -Path $resolvedInputPath -ChildPath 'output_schema_validation_report.json'
}
else {
    Resolve-AbsolutePath -PathValue $ReportPath
}

$reportDir = Split-Path -Path $resolvedReportPath -Parent
if (-not [string]::IsNullOrWhiteSpace($reportDir) -and -not (Test-Path -LiteralPath $reportDir)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}

$json = $report | ConvertTo-Json -Depth 100
Set-Content -LiteralPath $resolvedReportPath -Value $json -Encoding UTF8

Write-Host "[validate_output_schema] Report: $resolvedReportPath"
Write-Host "[validate_output_schema] Runs: $($report.runs_total) | Passed: $($report.runs_passed) | Failed: $($report.runs_failed)"
Write-Host "[validate_output_schema] Overall: $($report.passed)"
