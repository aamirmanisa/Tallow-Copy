[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputPath,

    [string]$ReportPath = "",
    [string]$QuarantinePath = "",

    [switch]$FailOnInvalid
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RequiredRowKeys = @(
    "wave",
    "url",
    "status",
    "body",
    "body_len",
    "is_json",
    "is_graphql",
    "auth_blocked",
    "rate_limited",
    "retryable",
    "error_kind"
)

$AllowedErrorKinds = @(
    "none",
    "transport",
    "server",
    "rate_limited",
    "auth",
    "other"
)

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

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$DirectoryPath)

    if (-not (Test-Path -LiteralPath $DirectoryPath -PathType Container)) {
        New-Item -ItemType Directory -Path $DirectoryPath -Force | Out-Null
    }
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

function Get-PropertyValue {
    param(
        [Parameter(Mandatory = $true)][object]$InputObject,
        [Parameter(Mandatory = $true)][string]$Name
    )

    if ($InputObject -is [System.Collections.IDictionary]) {
        return $InputObject[$Name]
    }

    return $InputObject.PSObject.Properties[$Name].Value
}

function Get-ValueTypeName {
    param($Value)

    if ($null -eq $Value) {
        return "null"
    }

    return $Value.GetType().Name
}

function Format-ValuePreview {
    param($Value)

    if ($null -eq $Value) {
        return "<null>"
    }

    $text = "$Value"
    if ($text.Length -gt 160) {
        return ($text.Substring(0, 160) + "...")
    }

    return $text
}

function Get-RunIdFromPath {
    param([Parameter(Mandatory = $true)][string]$FullJsonPath)

    $dir = Split-Path -Path $FullJsonPath -Parent
    while (-not [string]::IsNullOrWhiteSpace($dir)) {
        $leaf = Split-Path -Path $dir -Leaf
        if ($leaf -match '^run_[0-9]+$') {
            return $leaf
        }
        $parent = Split-Path -Path $dir -Parent
        if ($parent -eq $dir) {
            break
        }
        $dir = $parent
    }

    return [System.IO.Path]::GetFileNameWithoutExtension($FullJsonPath)
}

function Get-FullJsonTargets {
    param([Parameter(Mandatory = $true)][string]$ResolvedInputPath)

    $item = Get-Item -LiteralPath $ResolvedInputPath
    if (-not $item.PSIsContainer) {
        if ($item.Extension -ne ".json") {
            throw "Input file must be a JSON file: $ResolvedInputPath"
        }
        return @($item.FullName)
    }

    $runDirs = @(Get-ChildItem -LiteralPath $ResolvedInputPath -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^run_[0-9]+$' } |
        Sort-Object Name)

    $fullFiles = @()
    if ($runDirs.Count -gt 0) {
        foreach ($runDir in $runDirs) {
            $matches = @(Get-ChildItem -LiteralPath $runDir.FullName -Filter '*_full.json' -File -ErrorAction SilentlyContinue | Sort-Object Name)
            if ($matches.Count -eq 0) {
                continue
            }
            foreach ($match in $matches) {
                $fullFiles += $match.FullName
            }
        }
    }
    else {
        $fullFiles = @(Get-ChildItem -LiteralPath $ResolvedInputPath -Filter '*_full.json' -File -ErrorAction SilentlyContinue |
            Sort-Object FullName |
            Select-Object -ExpandProperty FullName)
    }

    if ($fullFiles.Count -eq 0) {
        throw "No full JSON artifacts found under: $ResolvedInputPath"
    }

    return @($fullFiles)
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

    if (Test-ObjectHasProperty -InputObject $parsed -Name "rows") {
        return @($parsed.rows)
    }

    throw "Unsupported full JSON shape in '$FullJsonPath'. Expected top-level array or object with 'rows'."
}

function Test-UrlValue {
    param($Value)

    $result = [ordered]@{
        valid = $false
        value = $null
        coerced = $false
        from_type = $null
        to_type = "String"
        reason = $null
    }

    if ($null -eq $Value) {
        $result.reason = "url is null"
        return [pscustomobject]$result
    }

    if (-not ($Value -is [string])) {
        $result.coerced = $true
        $result.from_type = Get-ValueTypeName $Value
        $Value = "$Value"
    }

    $candidate = $Value.Trim()
    if ([string]::IsNullOrWhiteSpace($candidate)) {
        $result.reason = "url is empty"
        return [pscustomobject]$result
    }

    if (-not ($candidate -match '^https?://')) {
        $result.reason = "url must start with http:// or https://"
        return [pscustomobject]$result
    }

    $uri = $null
    if (-not [System.Uri]::TryCreate($candidate, [System.UriKind]::Absolute, [ref]$uri)) {
        $result.reason = "url is not a valid absolute URI"
        return [pscustomobject]$result
    }

    if (-not ($uri.Scheme -in @("http", "https"))) {
        $result.reason = "url scheme must be http or https"
        return [pscustomobject]$result
    }

    $result.valid = $true
    $result.value = $candidate
    return [pscustomobject]$result
}

function Test-WaveValue {
    param($Value)

    $result = [ordered]@{
        valid = $false
        value = $null
        coerced = $false
        from_type = $null
        to_type = "String"
        reason = $null
    }

    if ($null -eq $Value) {
        $result.reason = "wave is null"
        return [pscustomobject]$result
    }

    if (-not ($Value -is [string])) {
        $result.coerced = $true
        $result.from_type = Get-ValueTypeName $Value
        $Value = "$Value"
    }

    $candidate = $Value.Trim().ToUpperInvariant()
    if ($candidate -notmatch '^L[1-9][0-9]*$') {
        $result.reason = "wave must match ^L[1-9][0-9]*$"
        return [pscustomobject]$result
    }

    $result.valid = $true
    $result.value = $candidate
    return [pscustomobject]$result
}

function Test-IntInRangeValue {
    param(
        $Value,
        [Parameter(Mandatory = $true)][string]$Field,
        [Parameter(Mandatory = $true)][int]$Min,
        [Parameter(Mandatory = $true)][int]$Max
    )

    $result = [ordered]@{
        valid = $false
        value = $null
        coerced = $false
        from_type = $null
        to_type = "Int32"
        reason = $null
    }

    if ($null -eq $Value) {
        $result.reason = "$Field is null"
        return [pscustomobject]$result
    }

    $intValue = $null
    if ($Value -is [int]) {
        $intValue = [int]$Value
    }
    elseif ($Value -is [int64] -or $Value -is [int16] -or $Value -is [byte]) {
        $result.coerced = $true
        $result.from_type = Get-ValueTypeName $Value
        $intValue = [int]$Value
    }
    elseif ($Value -is [double] -or $Value -is [single] -or $Value -is [decimal]) {
        if ([Math]::Floor([double]$Value) -ne [double]$Value) {
            $result.reason = "$Field must be an integer"
            return [pscustomobject]$result
        }
        $result.coerced = $true
        $result.from_type = Get-ValueTypeName $Value
        $intValue = [int]$Value
    }
    elseif ($Value -is [string]) {
        $trimmed = $Value.Trim()
        $parsedInt = 0
        if (-not [int]::TryParse($trimmed, [ref]$parsedInt)) {
            $result.reason = "$Field string is not parseable as integer"
            return [pscustomobject]$result
        }
        $result.coerced = $true
        $result.from_type = "String"
        $intValue = $parsedInt
    }
    else {
        $result.reason = "$Field has unsupported type: $(Get-ValueTypeName $Value)"
        return [pscustomobject]$result
    }

    if ($intValue -lt $Min -or $intValue -gt $Max) {
        $result.reason = "$Field must be in range [$Min,$Max]"
        return [pscustomobject]$result
    }

    $result.valid = $true
    $result.value = $intValue
    return [pscustomobject]$result
}

function Test-BodyValue {
    param($Value)

    $result = [ordered]@{
        valid = $false
        value = $null
        coerced = $false
        from_type = $null
        to_type = "String"
        reason = $null
    }

    if ($null -eq $Value) {
        $result.reason = "body is null"
        return [pscustomobject]$result
    }

    if ($Value -is [string]) {
        $result.valid = $true
        $result.value = $Value
        return [pscustomobject]$result
    }

    $result.coerced = $true
    $result.from_type = Get-ValueTypeName $Value

    try {
        if ($Value -is [System.Collections.IEnumerable] -and -not ($Value -is [string])) {
            $result.value = $Value | ConvertTo-Json -Depth 20 -Compress
        }
        else {
            $result.value = "$Value"
        }
        $result.valid = $true
    }
    catch {
        $result.reason = "body coercion failed: $($_.Exception.Message)"
    }

    return [pscustomobject]$result
}

function Test-FlagValue {
    param(
        $Value,
        [Parameter(Mandatory = $true)][string]$Field
    )

    $result = [ordered]@{
        valid = $false
        value = $null
        coerced = $false
        from_type = $null
        to_type = "Boolean"
        reason = $null
    }

    if ($null -eq $Value) {
        $result.reason = "$Field is null"
        return [pscustomobject]$result
    }

    if ($Value -is [bool]) {
        $result.valid = $true
        $result.value = [bool]$Value
        return [pscustomobject]$result
    }

    if ($Value -is [byte] -or $Value -is [int16] -or $Value -is [int] -or $Value -is [int64]) {
        if ([int64]$Value -eq 0) {
            $result.valid = $true
            $result.value = $false
            $result.coerced = $true
            $result.from_type = Get-ValueTypeName $Value
            return [pscustomobject]$result
        }

        if ([int64]$Value -eq 1) {
            $result.valid = $true
            $result.value = $true
            $result.coerced = $true
            $result.from_type = Get-ValueTypeName $Value
            return [pscustomobject]$result
        }

        $result.reason = "$Field integer must be 0 or 1"
        return [pscustomobject]$result
    }

    if ($Value -is [string]) {
        $v = $Value.Trim().ToLowerInvariant()
        switch ($v) {
            "0" {
                $result.valid = $true
                $result.value = $false
                $result.coerced = $true
                $result.from_type = "String"
                return [pscustomobject]$result
            }
            "1" {
                $result.valid = $true
                $result.value = $true
                $result.coerced = $true
                $result.from_type = "String"
                return [pscustomobject]$result
            }
            "false" {
                $result.valid = $true
                $result.value = $false
                $result.coerced = $true
                $result.from_type = "String"
                return [pscustomobject]$result
            }
            "true" {
                $result.valid = $true
                $result.value = $true
                $result.coerced = $true
                $result.from_type = "String"
                return [pscustomobject]$result
            }
            default {
                $result.reason = "$Field string must be one of: 0, 1, false, true"
                return [pscustomobject]$result
            }
        }
    }

    $result.reason = "$Field has unsupported type: $(Get-ValueTypeName $Value)"
    return [pscustomobject]$result
}

function Test-ErrorKindValue {
    param($Value)

    $result = [ordered]@{
        valid = $false
        value = $null
        coerced = $false
        from_type = $null
        to_type = "String"
        reason = $null
    }

    if ($null -eq $Value) {
        $result.reason = "error_kind is null"
        return [pscustomobject]$result
    }

    if (-not ($Value -is [string])) {
        $result.coerced = $true
        $result.from_type = Get-ValueTypeName $Value
        $Value = "$Value"
    }

    $candidate = $Value.Trim().ToLowerInvariant()
    if ($AllowedErrorKinds -notcontains $candidate) {
        $result.reason = "error_kind must be one of: $($AllowedErrorKinds -join ', ')"
        return [pscustomobject]$result
    }

    $result.valid = $true
    $result.value = $candidate
    return [pscustomobject]$result
}

function New-RowError {
    param(
        [Parameter(Mandatory = $true)][string]$Code,
        [Parameter(Mandatory = $true)][string]$Field,
        [Parameter(Mandatory = $true)][string]$Message,
        [string]$ExpectedType = "",
        [string]$ActualType = "",
        $ActualValue = $null
    )

    return [pscustomobject]@{
        code = $Code
        field = $Field
        message = $Message
        expected_type = $ExpectedType
        actual_type = $ActualType
        actual_value_preview = Format-ValuePreview $ActualValue
    }
}

function Validate-RowStrict {
    param(
        [Parameter(Mandatory = $true)][object]$Row,
        [Parameter(Mandatory = $true)][int]$RowIndex
    )

    try {
        $errors = New-Object System.Collections.Generic.List[object]
        $coercions = New-Object System.Collections.Generic.List[object]

        if ($null -eq $Row) {
            $errors.Add((New-RowError -Code "row_null" -Field "*" -Message "Row is null.")) | Out-Null
            return [pscustomobject]@{
                row_index = $RowIndex
                is_valid = $false
                errors = $errors.ToArray()
                coercions = $coercions.ToArray()
                normalized = $null
            }
        }

        foreach ($key in $RequiredRowKeys) {
            if (-not (Test-ObjectHasProperty -InputObject $Row -Name $key)) {
                $errors.Add((New-RowError -Code "missing_required_field" -Field $key -Message "Missing required field '$key'." -ExpectedType "required")) | Out-Null
            }
        }

        $knownSet = @{}
        foreach ($k in $RequiredRowKeys) {
            $knownSet[$k] = $true
        }

        foreach ($prop in $Row.PSObject.Properties) {
            if (-not $knownSet.ContainsKey($prop.Name)) {
                $errors.Add((New-RowError -Code "unexpected_field" -Field $prop.Name -Message "Unexpected field '$($prop.Name)' present.")) | Out-Null
            }
        }

        $normalized = [ordered]@{}
        foreach ($key in $RequiredRowKeys) {
            $normalized[$key] = $null
        }

        if ($errors.Count -eq 0) {
            Write-Verbose "Row[$RowIndex] validate wave"
            $vWave = Test-WaveValue (Get-PropertyValue -InputObject $Row -Name "wave")
            if ($vWave.valid) {
                $normalized.wave = $vWave.value
                if ($vWave.coerced) {
                    $coercions.Add([pscustomobject]@{ field = "wave"; from_type = $vWave.from_type; to_type = $vWave.to_type; normalized_value = $vWave.value }) | Out-Null
                }
            }
            else {
                $errors.Add((New-RowError -Code "invalid_type_or_value" -Field "wave" -Message $vWave.reason -ExpectedType "String pattern ^L[1-9][0-9]*$" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name "wave")) -ActualValue (Get-PropertyValue -InputObject $Row -Name "wave"))) | Out-Null
            }

            Write-Verbose "Row[$RowIndex] validate url"
            $vUrl = Test-UrlValue (Get-PropertyValue -InputObject $Row -Name "url")
            if ($vUrl.valid) {
                $normalized.url = $vUrl.value
                if ($vUrl.coerced) {
                    $coercions.Add([pscustomobject]@{ field = "url"; from_type = $vUrl.from_type; to_type = $vUrl.to_type; normalized_value = $vUrl.value }) | Out-Null
                }
            }
            else {
                $errors.Add((New-RowError -Code "invalid_type_or_value" -Field "url" -Message $vUrl.reason -ExpectedType "String URI (http/https)" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name "url")) -ActualValue (Get-PropertyValue -InputObject $Row -Name "url"))) | Out-Null
            }

            Write-Verbose "Row[$RowIndex] validate status"
            $vStatus = Test-IntInRangeValue -Value (Get-PropertyValue -InputObject $Row -Name "status") -Field "status" -Min 0 -Max 599
            if ($vStatus.valid) {
                $normalized.status = $vStatus.value
                if ($vStatus.coerced) {
                    $coercions.Add([pscustomobject]@{ field = "status"; from_type = $vStatus.from_type; to_type = $vStatus.to_type; normalized_value = $vStatus.value }) | Out-Null
                }
            }
            else {
                $errors.Add((New-RowError -Code "invalid_type_or_value" -Field "status" -Message $vStatus.reason -ExpectedType "Int32 [0..599]" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name "status")) -ActualValue (Get-PropertyValue -InputObject $Row -Name "status"))) | Out-Null
            }

            Write-Verbose "Row[$RowIndex] validate body"
            $vBody = Test-BodyValue (Get-PropertyValue -InputObject $Row -Name "body")
            if ($vBody.valid) {
                $normalized.body = $vBody.value
                if ($vBody.coerced) {
                    $coercions.Add([pscustomobject]@{ field = "body"; from_type = $vBody.from_type; to_type = $vBody.to_type; normalized_value = Format-ValuePreview $vBody.value }) | Out-Null
                }
            }
            else {
                $errors.Add((New-RowError -Code "invalid_type_or_value" -Field "body" -Message $vBody.reason -ExpectedType "String" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name "body")) -ActualValue (Get-PropertyValue -InputObject $Row -Name "body"))) | Out-Null
            }

            Write-Verbose "Row[$RowIndex] validate body_len"
            $vBodyLen = Test-IntInRangeValue -Value (Get-PropertyValue -InputObject $Row -Name "body_len") -Field "body_len" -Min 0 -Max ([int]::MaxValue)
            if ($vBodyLen.valid) {
                $normalized.body_len = $vBodyLen.value
                if ($vBodyLen.coerced) {
                    $coercions.Add([pscustomobject]@{ field = "body_len"; from_type = $vBodyLen.from_type; to_type = $vBodyLen.to_type; normalized_value = $vBodyLen.value }) | Out-Null
                }
            }
            else {
                $errors.Add((New-RowError -Code "invalid_type_or_value" -Field "body_len" -Message $vBodyLen.reason -ExpectedType "Int32 >= 0" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name "body_len")) -ActualValue (Get-PropertyValue -InputObject $Row -Name "body_len"))) | Out-Null
            }

            Write-Verbose "Row[$RowIndex] validate flags"
            foreach ($flag in @("is_json", "is_graphql", "auth_blocked", "rate_limited", "retryable")) {
                $flagResult = Test-FlagValue -Value (Get-PropertyValue -InputObject $Row -Name $flag) -Field $flag
                if ($flagResult.valid) {
                    $normalized[$flag] = $flagResult.value
                    if ($flagResult.coerced) {
                        $coercions.Add([pscustomobject]@{ field = $flag; from_type = $flagResult.from_type; to_type = $flagResult.to_type; normalized_value = $flagResult.value }) | Out-Null
                    }
                }
                else {
                    $errors.Add((New-RowError -Code "invalid_type_or_value" -Field $flag -Message $flagResult.reason -ExpectedType "Boolean or 0/1-compatible" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name $flag)) -ActualValue (Get-PropertyValue -InputObject $Row -Name $flag))) | Out-Null
                }
            }

            Write-Verbose "Row[$RowIndex] validate error_kind"
            $vErrorKind = Test-ErrorKindValue (Get-PropertyValue -InputObject $Row -Name "error_kind")
            if ($vErrorKind.valid) {
                $normalized.error_kind = $vErrorKind.value
                if ($vErrorKind.coerced) {
                    $coercions.Add([pscustomobject]@{ field = "error_kind"; from_type = $vErrorKind.from_type; to_type = $vErrorKind.to_type; normalized_value = $vErrorKind.value }) | Out-Null
                }
            }
            else {
                $errors.Add((New-RowError -Code "invalid_type_or_value" -Field "error_kind" -Message $vErrorKind.reason -ExpectedType "String enum" -ActualType (Get-ValueTypeName (Get-PropertyValue -InputObject $Row -Name "error_kind")) -ActualValue (Get-PropertyValue -InputObject $Row -Name "error_kind"))) | Out-Null
            }

            if ($null -ne $normalized.body -and $null -ne $normalized.body_len) {
                if ($normalized.body.Length -ne $normalized.body_len) {
                    $errors.Add((New-RowError -Code "body_length_mismatch" -Field "body_len" -Message "body_len does not match body string length." -ExpectedType "Int32 = body.Length" -ActualType "Int32" -ActualValue $normalized.body_len)) | Out-Null
                }
            }
        }

        return [pscustomobject]@{
            row_index = $RowIndex
            is_valid = ($errors.Count -eq 0)
            errors = $errors.ToArray()
            coercions = $coercions.ToArray()
            normalized = $normalized
        }
    }
    catch {
        throw "Validate-RowStrict failed for row_index=${RowIndex}: $($_.Exception.Message)"
    }
}

$resolvedInputPath = Resolve-AbsolutePath -PathValue $InputPath -MustExist
$fullJsonPaths = @(Get-FullJsonTargets -ResolvedInputPath $resolvedInputPath)

$runReports = New-Object System.Collections.Generic.List[object]
$quarantineRows = New-Object System.Collections.Generic.List[object]

foreach ($fullJsonPath in $fullJsonPaths) {
    $runId = Get-RunIdFromPath -FullJsonPath $fullJsonPath
    $rows = Get-FullJsonRows -FullJsonPath $fullJsonPath

    $invalidRows = New-Object System.Collections.Generic.List[object]
    $coercionsByField = [ordered]@{}
    $validCount = 0
    $invalidCount = 0
    $rowsWithCoercionCount = 0

    for ($rowIndex = 0; $rowIndex -lt $rows.Count; $rowIndex++) {
        $row = $rows[$rowIndex]
        try {
            $rowResult = Validate-RowStrict -Row $row -RowIndex $rowIndex
        }
        catch {
            throw "Row validation runtime error in run '$runId' row_index=$rowIndex file='$fullJsonPath': $($_.Exception.Message)"
        }

        if (@($rowResult.coercions).Count -gt 0) {
            $rowsWithCoercionCount++
        }

        foreach ($c in $rowResult.coercions) {
            if (-not $coercionsByField.Contains($c.field)) {
                $coercionsByField[$c.field] = 0
            }
            $coercionsByField[$c.field] = [int]$coercionsByField[$c.field] + 1
        }

        if ($rowResult.is_valid) {
            $validCount++
            continue
        }

        $invalidCount++

        $invalidEntry = [pscustomobject]@{
            run_id = $runId
            full_json_path = $fullJsonPath
            row_index = $rowResult.row_index
            errors = $rowResult.errors
            coercions = $rowResult.coercions
            row = $row
        }

        $invalidRows.Add($invalidEntry) | Out-Null
        $quarantineRows.Add($invalidEntry) | Out-Null
    }

    $errorCodes = [ordered]@{}
    foreach ($invalid in $invalidRows) {
        foreach ($err in $invalid.errors) {
            if (-not $errorCodes.Contains($err.code)) {
                $errorCodes[$err.code] = 0
            }
            $errorCodes[$err.code] = [int]$errorCodes[$err.code] + 1
        }
    }

    $runReports.Add([pscustomobject]@{
        run_id = $runId
        full_json_path = $fullJsonPath
        rows_total = $rows.Count
        rows_valid = $validCount
        rows_invalid = $invalidCount
        rows_with_coercion = $rowsWithCoercionCount
        coercion_counts_by_field = $coercionsByField
        invalid_error_counts = $errorCodes
        invalid_rows = $invalidRows
    }) | Out-Null
}

$totalRows = 0
$totalValid = 0
$totalInvalid = 0
foreach ($run in $runReports) {
    $totalRows += [int]$run.rows_total
    $totalValid += [int]$run.rows_valid
    $totalInvalid += [int]$run.rows_invalid
}

$coercionCounts = [ordered]@{}
foreach ($run in $runReports) {
    foreach ($kv in $run.coercion_counts_by_field.GetEnumerator()) {
        if (-not $coercionCounts.Contains($kv.Key)) {
            $coercionCounts[$kv.Key] = 0
        }
        $coercionCounts[$kv.Key] = [int]$coercionCounts[$kv.Key] + [int]$kv.Value
    }
}

$errorCounts = [ordered]@{}
foreach ($run in $runReports) {
    foreach ($kv in $run.invalid_error_counts.GetEnumerator()) {
        if (-not $errorCounts.Contains($kv.Key)) {
            $errorCounts[$kv.Key] = 0
        }
        $errorCounts[$kv.Key] = [int]$errorCounts[$kv.Key] + [int]$kv.Value
    }
}

$resolvedReportPath = if ([string]::IsNullOrWhiteSpace($ReportPath)) {
    if ((Get-Item -LiteralPath $resolvedInputPath).PSIsContainer) {
        Join-Path -Path $resolvedInputPath -ChildPath "row_validation_report.json"
    }
    else {
        $dir = Split-Path -Path $resolvedInputPath -Parent
        $name = [System.IO.Path]::GetFileNameWithoutExtension($resolvedInputPath)
        Join-Path -Path $dir -ChildPath ($name + "_row_validation_report.json")
    }
}
else {
    Resolve-AbsolutePath -PathValue $ReportPath
}

$resolvedQuarantinePath = if ([string]::IsNullOrWhiteSpace($QuarantinePath)) {
    if ((Get-Item -LiteralPath $resolvedInputPath).PSIsContainer) {
        Join-Path -Path $resolvedInputPath -ChildPath "row_quarantine.json"
    }
    else {
        $dir = Split-Path -Path $resolvedInputPath -Parent
        $name = [System.IO.Path]::GetFileNameWithoutExtension($resolvedInputPath)
        Join-Path -Path $dir -ChildPath ($name + "_row_quarantine.json")
    }
}
else {
    Resolve-AbsolutePath -PathValue $QuarantinePath
}

Ensure-Directory -DirectoryPath (Split-Path -Path $resolvedReportPath -Parent)
Ensure-Directory -DirectoryPath (Split-Path -Path $resolvedQuarantinePath -Parent)

$report = [ordered]@{
    schema_version = "tallow.row.validation.v1"
    validated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    input_path = $resolvedInputPath
    required_row_keys = $RequiredRowKeys
    full_json_files_total = $fullJsonPaths.Count
    runs_total = $runReports.Count
    rows_total = $totalRows
    rows_valid = $totalValid
    rows_invalid = $totalInvalid
    coercion_counts_by_field = $coercionCounts
    invalid_error_counts = $errorCounts
    passed = ($totalInvalid -eq 0)
    runs = $runReports
}

$quarantine = [ordered]@{
    schema_version = "tallow.row.quarantine.v1"
    created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    input_path = $resolvedInputPath
    rows_invalid = $totalInvalid
    invalid_rows = $quarantineRows
}

$reportJson = $report | ConvertTo-Json -Depth 100
$quarantineJson = $quarantine | ConvertTo-Json -Depth 100

[System.IO.File]::WriteAllText($resolvedReportPath, $reportJson, [System.Text.UTF8Encoding]::new($false))
[System.IO.File]::WriteAllText($resolvedQuarantinePath, $quarantineJson, [System.Text.UTF8Encoding]::new($false))

Write-Host "[INFO] Row validation complete."
Write-Host "[INFO] Input: $resolvedInputPath"
Write-Host "[INFO] Report: $resolvedReportPath"
Write-Host "[INFO] Quarantine: $resolvedQuarantinePath"
Write-Host "[INFO] Totals: rows_total=$totalRows rows_valid=$totalValid rows_invalid=$totalInvalid"

if ($FailOnInvalid -and $totalInvalid -gt 0) {
    Write-Error "Strict row validation failed: invalid rows found ($totalInvalid)."
    exit 1
}

exit 0
