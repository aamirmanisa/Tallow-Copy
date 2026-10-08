[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputPath,

    [string]$OutputPath,

    [string[]]$ExpectedHeaders = @(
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

    [switch]$Recurse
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

function Get-TargetCsvFiles {
    param(
        [Parameter(Mandatory = $true)][string]$ResolvedInputPath,
        [switch]$ScanRecursively
    )

    $item = Get-Item -LiteralPath $ResolvedInputPath
    if (-not $item.PSIsContainer) {
        if ([System.IO.Path]::GetExtension($item.Name).ToLowerInvariant() -ne '.csv') {
            throw "InputPath must be a .csv file or a directory containing .csv files: $ResolvedInputPath"
        }
        return @($item.FullName)
    }

    $files = @(Get-ChildItem -LiteralPath $ResolvedInputPath -Filter '*.csv' -File -Recurse:$ScanRecursively | Sort-Object FullName)
    if ($files.Count -eq 0) {
        throw "No CSV files found under: $ResolvedInputPath"
    }

    return @($files.FullName)
}

function Parse-CsvHeaderLine {
    param([Parameter(Mandatory = $true)][string]$HeaderLine)

    if ([string]::IsNullOrWhiteSpace($HeaderLine)) {
        return @()
    }

    Add-Type -AssemblyName Microsoft.VisualBasic
    $reader = [System.IO.StringReader]::new($HeaderLine)
    $parser = [Microsoft.VisualBasic.FileIO.TextFieldParser]::new($reader)
    $parser.TextFieldType = [Microsoft.VisualBasic.FileIO.FieldType]::Delimited
    $parser.SetDelimiters(',')
    $parser.HasFieldsEnclosedInQuotes = $true

    try {
        $fields = $parser.ReadFields()
    }
    finally {
        $parser.Close()
        $parser.Dispose()
        $reader.Dispose()
    }

    if ($null -eq $fields) {
        return @()
    }

    return @($fields)
}

function Get-ActualHeaders {
    param(
        [Parameter(Mandatory = $true)][string]$CsvPath,
        [Parameter(Mandatory = $true)][object[]]$Rows
    )

    if ($Rows.Count -gt 0) {
        return @($Rows[0].PSObject.Properties.Name)
    }

    $headerLine = Get-Content -LiteralPath $CsvPath -TotalCount 1
    return @(Parse-CsvHeaderLine -HeaderLine $headerLine)
}

function Get-OrderedColumns {
    param(
        [Parameter(Mandatory = $true)][string[]]$Expected,
        [Parameter(Mandatory = $true)][string[]]$Actual
    )

    $seen = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    $ordered = [System.Collections.Generic.List[string]]::new()

    foreach ($header in $Expected) {
        if ([string]::IsNullOrWhiteSpace($header)) {
            continue
        }

        if ($seen.Add($header)) {
            $ordered.Add($header)
        }
    }

    $extras = [System.Collections.Generic.List[string]]::new()
    foreach ($header in $Actual) {
        if ([string]::IsNullOrWhiteSpace($header)) {
            continue
        }

        if ($seen.Add($header)) {
            $extras.Add($header)
        }
    }

    $extrasArray = @($extras.ToArray())
    [Array]::Sort($extrasArray, [System.StringComparer]::Ordinal)

    foreach ($header in $extrasArray) {
        $ordered.Add($header)
    }

    return @($ordered.ToArray())
}

function Convert-RowToOrderedObject {
    param(
        [Parameter(Mandatory = $true)]$Row,
        [Parameter(Mandatory = $true)][string[]]$ColumnOrder
    )

    $result = [ordered]@{}
    foreach ($name in $ColumnOrder) {
        $value = $null
        if ($null -ne $Row.PSObject.Properties[$name]) {
            $value = $Row.$name
        }
        $result[$name] = $value
    }

    return [pscustomobject]$result
}

function Format-CsvField {
    param([AllowNull()][object]$Value)

    if ($null -eq $Value) {
        return ''
    }

    $text = [string]$Value
    if ($text.IndexOfAny([char[]]@(',', '"', "`r", "`n")) -ge 0) {
        return '"' + ($text -replace '"', '""') + '"'
    }

    return $text
}

function Write-NormalizedCsv {
    param(
        [Parameter(Mandatory = $true)][string]$CsvPath,
        [Parameter(Mandatory = $true)][string[]]$ColumnOrder,
        [Parameter(Mandatory = $true)][object[]]$Rows
    )

    $parent = Split-Path -Path $CsvPath -Parent
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }

    if ($Rows.Count -eq 0) {
        $header = ($ColumnOrder | ForEach-Object { Format-CsvField -Value $_ }) -join ','
        Set-Content -LiteralPath $CsvPath -Value $header -Encoding UTF8
        return
    }

    $Rows | Export-Csv -LiteralPath $CsvPath -NoTypeInformation -Encoding UTF8 -Force
}

$resolvedInputPath = Resolve-AbsolutePath -PathValue $InputPath -MustExist
$csvFiles = @(Get-TargetCsvFiles -ResolvedInputPath $resolvedInputPath -ScanRecursively:$Recurse)

if (-not [string]::IsNullOrWhiteSpace($OutputPath) -and $csvFiles.Count -ne 1) {
    throw "-OutputPath is only supported when InputPath resolves to exactly one CSV file."
}

$normalized = @()
foreach ($csvPath in $csvFiles) {
    $rows = @(Import-Csv -LiteralPath $csvPath)
    $actualHeaders = @(Get-ActualHeaders -CsvPath $csvPath -Rows $rows)
    $columnOrder = @(Get-OrderedColumns -Expected $ExpectedHeaders -Actual $actualHeaders)

    $orderedRows = @()
    foreach ($row in $rows) {
        $orderedRows += (Convert-RowToOrderedObject -Row $row -ColumnOrder $columnOrder)
    }

    $destination = if ([string]::IsNullOrWhiteSpace($OutputPath)) {
        $csvPath
    }
    else {
        Resolve-AbsolutePath -PathValue $OutputPath
    }

    Write-NormalizedCsv -CsvPath $destination -ColumnOrder $columnOrder -Rows $orderedRows

    $normalized += [pscustomobject]@{
        csv_path = $csvPath
        output_path = $destination
        rows = $rows.Count
        expected_headers = @($ExpectedHeaders)
        output_headers = @($columnOrder)
    }
}

$report = [ordered]@{
    normalized_at_utc = (Get-Date).ToUniversalTime().ToString('o')
    files_total = $normalized.Count
    files = $normalized
}

$report | ConvertTo-Json -Depth 8
