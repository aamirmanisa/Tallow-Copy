[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InputPath,
    [string]$ReportPath = "",
    [ValidateRange(1, 600)]
    [int]$TimeoutSec = 30,
    [ValidateRange(0, 50)]
    [int]$MaximumRedirection = 5,
    [ValidateRange(1, 1000000)]
    [int]$MaxReplay = 1000000,
    [ValidateRange(32, 8192)]
    [int]$BodySnippetChars = 512,
    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Info {
    param([string]$Message)
    Write-Host "[INFO] $Message"
}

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
    param([Parameter(Mandatory = $true)][string]$PathValue)

    if (-not (Test-Path -LiteralPath $PathValue -PathType Container)) {
        New-Item -ItemType Directory -Path $PathValue -Force | Out-Null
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

function Get-ObjectPropertyValue {
    param(
        [Parameter(Mandatory = $true)][object]$InputObject,
        [Parameter(Mandatory = $true)][string[]]$Names
    )

    foreach ($name in $Names) {
        if (Test-ObjectHasProperty -InputObject $InputObject -Name $name) {
            $value = if ($InputObject -is [System.Collections.IDictionary]) { $InputObject[$name] } else { $InputObject.$name }
            if ($null -ne $value -and -not [string]::IsNullOrWhiteSpace("$value")) {
                return $value
            }
        }
    }

    return $null
}

function To-BoolLike {
    param($Value)

    if ($null -eq $Value) {
        return $false
    }

    $text = "$Value".Trim().ToLowerInvariant()
    return @("1", "true", "yes", "y") -contains $text
}

function To-IntOrNull {
    param($Value)

    if ($null -eq $Value) {
        return $null
    }

    try {
        return [int]$Value
    }
    catch {
        return $null
    }
}

function Get-FirstMatchingFile {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [Parameter(Mandatory = $true)][string]$Filter
    )

    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        return $null
    }

    $matches = Get-ChildItem -LiteralPath $Directory -Filter $Filter -File -ErrorAction SilentlyContinue |
        Sort-Object Name, FullName
    if (@($matches).Count -eq 0) {
        return $null
    }

    return $matches[0].FullName
}

function Read-JsonDocumentOrNull {
    param([string]$PathValue)

    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return $null
    }
    if (-not (Test-Path -LiteralPath $PathValue -PathType Leaf)) {
        return $null
    }

    $raw = Get-Content -LiteralPath $PathValue -Raw
    if ([string]::IsNullOrWhiteSpace($raw)) {
        return $null
    }

    try {
        return ($raw | ConvertFrom-Json)
    }
    catch {
        return $null
    }
}

function Convert-HeadersToHashtable {
    param($InputHeaders)

    $result = @{}
    if ($null -eq $InputHeaders) {
        return $result
    }

    if ($InputHeaders -is [System.Collections.IDictionary]) {
        foreach ($key in $InputHeaders.Keys) {
            $name = "$key"
            if ([string]::IsNullOrWhiteSpace($name)) {
                continue
            }
            $result[$name] = "$($InputHeaders[$key])"
        }
        return $result
    }

    foreach ($p in $InputHeaders.PSObject.Properties) {
        if ([string]::IsNullOrWhiteSpace($p.Name)) {
            continue
        }
        $result[$p.Name] = "$($p.Value)"
    }

    return $result
}

function Get-FullJsonRows {
    param($FullDoc)

    if ($null -eq $FullDoc) {
        return @()
    }

    if ($FullDoc -is [System.Array]) {
        return @($FullDoc)
    }

    if (Test-ObjectHasProperty -InputObject $FullDoc -Name "rows") {
        return @($FullDoc.rows)
    }

    return @()
}

function Get-RunContexts {
    param(
        [Parameter(Mandatory = $true)][string]$ResolvedInputPath
    )

    $item = Get-Item -LiteralPath $ResolvedInputPath
    $contexts = New-Object System.Collections.Generic.List[object]

    function Add-RunContext {
        param(
            [Parameter(Mandatory = $true)][string]$RunDir,
            [string]$CsvOverride,
            [string]$FullOverride
        )

        $csvPath = if ([string]::IsNullOrWhiteSpace($CsvOverride)) {
            Get-FirstMatchingFile -Directory $RunDir -Filter "*.csv"
        }
        else {
            $CsvOverride
        }

        $fullPath = if ([string]::IsNullOrWhiteSpace($FullOverride)) {
            Get-FirstMatchingFile -Directory $RunDir -Filter "*_full.json"
        }
        else {
            $FullOverride
        }

        $fullDoc = Read-JsonDocumentOrNull -PathValue $fullPath
        $runHeaders = @{}
        if (($null -ne $fullDoc) -and (Test-ObjectHasProperty -InputObject $fullDoc -Name "headers")) {
            $runHeaders = Convert-HeadersToHashtable -InputHeaders $fullDoc.headers
        }

        $contexts.Add([pscustomobject]@{
                run_id = Split-Path -Path $RunDir -Leaf
                run_dir = $RunDir
                csv_path = $csvPath
                full_json_path = $fullPath
                full_doc = $fullDoc
                headers = $runHeaders
            }) | Out-Null
    }

    if ($item.PSIsContainer) {
        $runDirs = Get-ChildItem -LiteralPath $ResolvedInputPath -Directory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match "^run_[0-9]+$" } |
            Sort-Object Name

        if (@($runDirs).Count -gt 0) {
            foreach ($runDir in $runDirs) {
                Add-RunContext -RunDir $runDir.FullName
            }
        }
        else {
            Add-RunContext -RunDir $ResolvedInputPath
        }

        return $contexts.ToArray()
    }

    $leaf = Split-Path -Path $ResolvedInputPath -Leaf
    $parent = Split-Path -Path $ResolvedInputPath -Parent

    if ($leaf -ieq "launch_report.json") {
        $runDirs = Get-ChildItem -LiteralPath $parent -Directory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match "^run_[0-9]+$" } |
            Sort-Object Name

        if (@($runDirs).Count -eq 0) {
            throw "Input launch report has no run_* directories: $parent"
        }

        foreach ($runDir in $runDirs) {
            Add-RunContext -RunDir $runDir.FullName
        }
        return $contexts.ToArray()
    }

    if ($leaf -like "*_full.json") {
        Add-RunContext -RunDir $parent -FullOverride $ResolvedInputPath
        return $contexts.ToArray()
    }

    if ($leaf -like "*.csv") {
        Add-RunContext -RunDir $parent -CsvOverride $ResolvedInputPath
        return $contexts.ToArray()
    }

    throw "Unsupported InputPath file type: $ResolvedInputPath. Use a launch dir, run dir, launch_report.json, *_full.json, or *.csv."
}

function Get-MethodFromRow {
    param([Parameter(Mandatory = $true)][object]$Row)

    $methodRaw = Get-ObjectPropertyValue -InputObject $Row -Names @("request_method", "method", "http_method")
    if ($null -eq $methodRaw) {
        $bodyRaw = Get-ObjectPropertyValue -InputObject $Row -Names @("request_body", "request_payload", "payload", "graphql_payload")
        if ($null -ne $bodyRaw) {
            return "POST"
        }
        return "GET"
    }

    $methodText = "$methodRaw".Trim().ToUpperInvariant()
    if ([string]::IsNullOrWhiteSpace($methodText)) {
        return "GET"
    }
    return $methodText
}

function Get-BodyFromRow {
    param([Parameter(Mandatory = $true)][object]$Row)

    $value = Get-ObjectPropertyValue -InputObject $Row -Names @("request_body", "request_payload", "payload", "graphql_payload")
    if ($null -eq $value) {
        return $null
    }
    return "$value"
}

function Get-ContentTypeFromRowOrHeaders {
    param(
        [Parameter(Mandatory = $true)][object]$Row,
        [Parameter(Mandatory = $true)][hashtable]$Headers
    )

    $fromRow = Get-ObjectPropertyValue -InputObject $Row -Names @("request_content_type", "content_type")
    if ($null -ne $fromRow) {
        return "$fromRow"
    }

    foreach ($name in @("Content-Type", "content-type", "CONTENT-TYPE")) {
        if ($Headers.ContainsKey($name)) {
            return "$($Headers[$name])"
        }
    }

    return $null
}

function Get-RetryableFromStatus {
    param([int]$StatusCode)

    if ($StatusCode -eq 0) { return $true }
    if ($StatusCode -ge 500) { return $true }
    if ($StatusCode -eq 429) { return $true }
    return $false
}

function Get-ErrorKindFromStatus {
    param([int]$StatusCode)

    if ($StatusCode -eq 0) { return "transport" }
    if ($StatusCode -eq 429) { return "rate_limited" }
    if ($StatusCode -eq 401 -or $StatusCode -eq 403) { return "auth" }
    if ($StatusCode -ge 500) { return "server" }
    if ($StatusCode -ge 200 -and $StatusCode -lt 300) { return "none" }
    return "other"
}

function New-RequestHeadersAndUserAgent {
    param([Parameter(Mandatory = $true)][hashtable]$SavedHeaders)

    $headers = @{}
    $userAgent = $null

    foreach ($key in $SavedHeaders.Keys) {
        $name = "$key"
        $value = "$($SavedHeaders[$key])"
        if ([string]::IsNullOrWhiteSpace($name)) {
            continue
        }

        if ($name -ieq "User-Agent") {
            $userAgent = $value
            continue
        }

        $restricted = $false
        try {
            $restricted = [System.Net.WebHeaderCollection]::IsRestricted($name)
        }
        catch {
            $restricted = $false
        }

        if (-not $restricted) {
            $headers[$name] = $value
        }
    }

    return [pscustomobject]@{
        headers = $headers
        user_agent = $userAgent
    }
}

function Get-BodySnippet {
    param(
        [string]$Text,
        [int]$MaxChars
    )

    if ([string]::IsNullOrEmpty($Text)) {
        return ""
    }
    if ($Text.Length -le $MaxChars) {
        return $Text
    }
    return $Text.Substring(0, $MaxChars)
}

$resolvedInputPath = Resolve-AbsolutePath -PathValue $InputPath -MustExist
$runContexts = @(Get-RunContexts -ResolvedInputPath $resolvedInputPath)
if ($runContexts.Count -eq 0) {
    throw "No run contexts found from input path: $resolvedInputPath"
}

$candidateMap = @{}

foreach ($ctx in $runContexts) {
    $runId = "$($ctx.run_id)"
    $headersForRun = @{}
    foreach ($k in $ctx.headers.Keys) {
        $headersForRun[$k] = $ctx.headers[$k]
    }

    $csvRows = @()
    if (-not [string]::IsNullOrWhiteSpace($ctx.csv_path) -and (Test-Path -LiteralPath $ctx.csv_path -PathType Leaf)) {
        try {
            $csvRows = @(Import-Csv -LiteralPath $ctx.csv_path)
        }
        catch {
            Write-Warning "Failed to parse CSV in ${runId}: $($ctx.csv_path) ($($_.Exception.Message))"
        }
    }

    for ($i = 0; $i -lt $csvRows.Count; $i++) {
        $row = $csvRows[$i]
        if (-not (To-BoolLike -Value $row.retryable)) {
            continue
        }

        $url = "$($row.url)"
        if ([string]::IsNullOrWhiteSpace($url)) {
            continue
        }

        $status = To-IntOrNull -Value $row.status
        if ($null -eq $status) { $status = -1 }
        $wave = "$($row.wave)"
        $err = "$($row.error_kind)"
        $key = ("{0}|{1}|{2}|{3}|{4}" -f $runId, $wave.ToLowerInvariant(), $url.ToLowerInvariant(), $status, $err.ToLowerInvariant())

        $candidateMap[$key] = [pscustomobject]@{
            run_id = $runId
            run_dir = $ctx.run_dir
            source = "csv"
            source_row_index = $i
            wave = $wave
            url = $url
            original_status = $status
            original_error_kind = $err
            original_retryable = $true
            is_graphql = (To-BoolLike -Value $row.is_graphql)
            method = "GET"
            request_body = $null
            request_content_type = $null
            headers = $headersForRun
        }
    }

    $fullRows = @(Get-FullJsonRows -FullDoc $ctx.full_doc)
    for ($i = 0; $i -lt $fullRows.Count; $i++) {
        $row = $fullRows[$i]
        if ($null -eq $row) {
            continue
        }
        if (-not (To-BoolLike -Value (Get-ObjectPropertyValue -InputObject $row -Names @("retryable")))) {
            continue
        }

        $urlRaw = Get-ObjectPropertyValue -InputObject $row -Names @("url")
        if ($null -eq $urlRaw) {
            continue
        }
        $url = "$urlRaw"
        if ([string]::IsNullOrWhiteSpace($url)) {
            continue
        }

        $statusRaw = Get-ObjectPropertyValue -InputObject $row -Names @("status")
        $status = To-IntOrNull -Value $statusRaw
        if ($null -eq $status) { $status = -1 }

        $waveRaw = Get-ObjectPropertyValue -InputObject $row -Names @("wave")
        $wave = if ($null -eq $waveRaw) { "" } else { "$waveRaw" }

        $errRaw = Get-ObjectPropertyValue -InputObject $row -Names @("error_kind")
        $err = if ($null -eq $errRaw) { "" } else { "$errRaw" }

        $key = ("{0}|{1}|{2}|{3}|{4}" -f $runId, $wave.ToLowerInvariant(), $url.ToLowerInvariant(), $status, $err.ToLowerInvariant())

        $candidateMap[$key] = [pscustomobject]@{
            run_id = $runId
            run_dir = $ctx.run_dir
            source = "full_json"
            source_row_index = $i
            wave = $wave
            url = $url
            original_status = $status
            original_error_kind = $err
            original_retryable = $true
            is_graphql = (To-BoolLike -Value (Get-ObjectPropertyValue -InputObject $row -Names @("is_graphql")))
            method = (Get-MethodFromRow -Row $row)
            request_body = (Get-BodyFromRow -Row $row)
            request_content_type = (Get-ContentTypeFromRowOrHeaders -Row $row -Headers $headersForRun)
            headers = $headersForRun
        }
    }
}

$candidates = @($candidateMap.Values | Sort-Object run_id, source_row_index, url)
if ($candidates.Count -gt $MaxReplay) {
    $candidates = @($candidates | Select-Object -First $MaxReplay)
}

$reportItems = New-Object System.Collections.Generic.List[object]
$counts = [ordered]@{
    runs_scanned = $runContexts.Count
    candidates_total = $candidates.Count
    replay_attempted = 0
    replay_success_status = 0
    replay_transport_error = 0
    replay_still_retryable = 0
    replay_resolved = 0
}

foreach ($candidate in $candidates) {
    $counts.replay_attempted = $counts.replay_attempted + 1

    $replayStatus = $null
    $replayErrorKind = $null
    $replayRetryable = $null
    $replayBodyLen = $null
    $replayBodySnippet = ""
    $replayError = ""
    $responseHeaders = @{}
    $durationMs = $null

    if ($DryRun) {
        $replayStatus = $candidate.original_status
        $replayErrorKind = $candidate.original_error_kind
        $replayRetryable = $candidate.original_retryable
        $durationMs = 0
    }
    else {
        $headerBundle = New-RequestHeadersAndUserAgent -SavedHeaders $candidate.headers

        $invokeParams = @{
            Uri = $candidate.url
            Method = $candidate.method
            TimeoutSec = $TimeoutSec
            MaximumRedirection = $MaximumRedirection
            UseBasicParsing = $true
            ErrorAction = "Stop"
        }

        if ($headerBundle.headers.Count -gt 0) {
            $invokeParams["Headers"] = $headerBundle.headers
        }
        if (-not [string]::IsNullOrWhiteSpace($headerBundle.user_agent)) {
            $invokeParams["UserAgent"] = $headerBundle.user_agent
        }

        $methodAllowsBody = @("POST", "PUT", "PATCH", "DELETE") -contains $candidate.method
        if ($methodAllowsBody -and -not [string]::IsNullOrWhiteSpace($candidate.request_body)) {
            $invokeParams["Body"] = $candidate.request_body
            if (-not [string]::IsNullOrWhiteSpace($candidate.request_content_type)) {
                $invokeParams["ContentType"] = $candidate.request_content_type
            }
        }

        $watch = [System.Diagnostics.Stopwatch]::StartNew()
        try {
            $response = Invoke-WebRequest @invokeParams
            $watch.Stop()
            $durationMs = [int][math]::Round($watch.Elapsed.TotalMilliseconds, 0)

            $replayStatus = To-IntOrNull -Value $response.StatusCode
            if ($null -eq $replayStatus) {
                $replayStatus = 0
            }

            $responseHeaders = Convert-HeadersToHashtable -InputHeaders $response.Headers

            $content = if ($null -eq $response.Content) { "" } else { "$($response.Content)" }
            $replayBodyLen = $content.Length
            $replayBodySnippet = Get-BodySnippet -Text $content -MaxChars $BodySnippetChars
        }
        catch {
            $watch.Stop()
            $durationMs = [int][math]::Round($watch.Elapsed.TotalMilliseconds, 0)
            $replayError = $_.Exception.Message

            $respObj = $null
            if ($null -ne $_.Exception -and $null -ne $_.Exception.Response) {
                $respObj = $_.Exception.Response
            }
            elseif ($null -ne $_.Exception -and $null -ne $_.Exception.InnerException -and $null -ne $_.Exception.InnerException.Response) {
                $respObj = $_.Exception.InnerException.Response
            }

            if ($null -ne $respObj) {
                try {
                    if ($null -ne $respObj.StatusCode) {
                        $replayStatus = To-IntOrNull -Value $respObj.StatusCode
                    }
                }
                catch {
                    $replayStatus = $null
                }

                try {
                    if ($null -ne $respObj.Headers) {
                        $responseHeaders = Convert-HeadersToHashtable -InputHeaders $respObj.Headers
                    }
                }
                catch {
                }

                try {
                    $stream = $respObj.GetResponseStream()
                    if ($null -ne $stream) {
                        $reader = New-Object System.IO.StreamReader($stream)
                        try {
                            $rawBody = $reader.ReadToEnd()
                            $replayBodyLen = $rawBody.Length
                            $replayBodySnippet = Get-BodySnippet -Text $rawBody -MaxChars $BodySnippetChars
                        }
                        finally {
                            $reader.Dispose()
                        }
                    }
                }
                catch {
                }
            }

            if ($null -eq $replayStatus) {
                $replayStatus = 0
            }
        }

        $replayRetryable = Get-RetryableFromStatus -StatusCode $replayStatus
        $replayErrorKind = Get-ErrorKindFromStatus -StatusCode $replayStatus
    }

    if ($replayStatus -ge 200 -and $replayStatus -lt 300) {
        $counts.replay_success_status = $counts.replay_success_status + 1
    }
    if ($replayStatus -eq 0) {
        $counts.replay_transport_error = $counts.replay_transport_error + 1
    }
    if ($replayRetryable) {
        $counts.replay_still_retryable = $counts.replay_still_retryable + 1
    }
    if (-not $replayRetryable) {
        $counts.replay_resolved = $counts.replay_resolved + 1
    }

    $reportItems.Add([pscustomobject]@{
            run_id = $candidate.run_id
            run_dir = $candidate.run_dir
            source = $candidate.source
            source_row_index = $candidate.source_row_index
            wave = $candidate.wave
            url = $candidate.url
            request_method = $candidate.method
            request_content_type = $candidate.request_content_type
            original_status = $candidate.original_status
            original_error_kind = $candidate.original_error_kind
            original_retryable = [bool]$candidate.original_retryable
            replay_status = $replayStatus
            replay_error_kind = $replayErrorKind
            replay_retryable = [bool]$replayRetryable
            replay_duration_ms = $durationMs
            replay_body_len = $replayBodyLen
            replay_body_snippet = $replayBodySnippet
            replay_error = $replayError
            response_headers = $responseHeaders
            resolved = [bool](-not $replayRetryable)
        }) | Out-Null
}

$runsForReport = @()
foreach ($ctx in $runContexts) {
    $runsForReport += [pscustomobject]@{
        run_id = $ctx.run_id
        run_dir = $ctx.run_dir
        csv_path = $ctx.csv_path
        full_json_path = $ctx.full_json_path
    }
}

$replayItemsArray = @($reportItems.ToArray())

$reportObj = [ordered]@{
    schema_version = "tallow.failure_replay.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    input_path = $resolvedInputPath
    dry_run = [bool]$DryRun
    timeout_sec = $TimeoutSec
    maximum_redirection = $MaximumRedirection
    max_replay = $MaxReplay
    body_snippet_chars = $BodySnippetChars
    counts = $counts
    runs = $runsForReport
    replay_items = $replayItemsArray
}

$resolvedReportPath = if ([string]::IsNullOrWhiteSpace($ReportPath)) {
    $baseDir = if ((Get-Item -LiteralPath $resolvedInputPath).PSIsContainer) {
        $resolvedInputPath
    }
    else {
        Split-Path -Path $resolvedInputPath -Parent
    }
    Join-Path -Path $baseDir -ChildPath "failure_replay_report.json"
}
else {
    Resolve-AbsolutePath -PathValue $ReportPath
}

$reportDir = Split-Path -Path $resolvedReportPath -Parent
if (-not [string]::IsNullOrWhiteSpace($reportDir)) {
    Ensure-Directory -PathValue $reportDir
}

$reportJson = $reportObj | ConvertTo-Json -Depth 12
Set-Content -LiteralPath $resolvedReportPath -Value $reportJson -Encoding UTF8

Write-Info ("Runs scanned: {0}" -f $counts.runs_scanned)
Write-Info ("Retryable candidates: {0}" -f $counts.candidates_total)
Write-Info ("Replay attempted: {0}" -f $counts.replay_attempted)
Write-Info ("Resolved after replay: {0}" -f $counts.replay_resolved)
Write-Info ("Report: {0}" -f $resolvedReportPath)
