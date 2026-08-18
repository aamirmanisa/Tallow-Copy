param(
    [string]$RootDir = "",
    [string]$PacketPath = "",
    [switch]$Strict,
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = ""
)

$ErrorActionPreference = "Stop"

function Add-Finding {
    param(
        [string]$Category,
        [string]$Severity,
        [string]$Item,
        [string]$Message
    )
    $script:Findings.Add([pscustomobject]@{
            category = $Category
            severity = $Severity
            item     = $Item
            message  = $Message
        }) | Out-Null
}

function Test-PlaceholderText {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $false
    }
    $pattern = "(?i)(\bTBD\b|\bTODO\b|REPLACE_WITH_|PLACEHOLDER|EXAMPLE\.COM|CHANGEME|<[^>]+>|TEMPLATE ARTIFACT ONLY)"
    return [regex]::IsMatch($Value, $pattern)
}

function Resolve-InputPath {
    param(
        [string]$BasePath,
        [string]$InputPath
    )

    if ([string]::IsNullOrWhiteSpace($InputPath)) {
        throw "path must not be empty"
    }

    if ([System.IO.Path]::IsPathRooted($InputPath)) {
        if (-not (Test-Path -LiteralPath $InputPath)) {
            throw "path not found: $InputPath"
        }
        return (Resolve-Path -LiteralPath $InputPath).Path
    }

    $fromBase = Join-Path $BasePath $InputPath
    if (Test-Path -LiteralPath $fromBase) {
        return (Resolve-Path -LiteralPath $fromBase).Path
    }

    $fromRoot = Join-Path $script:RepoRoot $InputPath
    if (Test-Path -LiteralPath $fromRoot) {
        return (Resolve-Path -LiteralPath $fromRoot).Path
    }

    throw "path not found: $InputPath"
}

function Resolve-ArtifactPath {
    param([string]$PathValue)
    if ([string]::IsNullOrWhiteSpace($PathValue)) {
        return ""
    }
    if ([System.IO.Path]::IsPathRooted($PathValue)) {
        return $PathValue
    }
    return (Join-Path $script:RepoRoot $PathValue)
}

function Try-ParseDate {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $null
    }
    $parsed = [datetime]::MinValue
    if ([datetime]::TryParse($Value, [ref]$parsed)) {
        return $parsed.ToUniversalTime()
    }
    return $null
}

function Ensure-StringField {
    param(
        [object]$Object,
        [string]$FieldName,
        [string]$Category,
        [string]$Item
    )
    if ($null -eq $Object.PSObject.Properties[$FieldName]) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "missing field '$FieldName'"
        return ""
    }
    $value = [string]$Object.$FieldName
    if ([string]::IsNullOrWhiteSpace($value)) {
        Add-Finding -Category $Category -Severity "error" -Item $Item -Message "field '$FieldName' is empty"
    }
    return $value
}

function Validate-Artifacts {
    param(
        [string]$ControlId,
        [object[]]$Artifacts,
        [switch]$StrictMode
    )

    if ($null -eq $Artifacts -or $Artifacts.Count -eq 0) {
        Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "at least one artifact is required"
        return
    }

    foreach ($artifact in $Artifacts) {
        $kind = Ensure-StringField -Object $artifact -FieldName "kind" -Category "artifacts" -Item $ControlId
        $path = Ensure-StringField -Object $artifact -FieldName "path" -Category "artifacts" -Item $ControlId
        $sha = Ensure-StringField -Object $artifact -FieldName "sha256" -Category "artifacts" -Item $ControlId
        $collectedAt = Ensure-StringField -Object $artifact -FieldName "collected_at_utc" -Category "artifacts" -Item $ControlId

        if ($null -eq $artifact.PSObject.Properties["size_bytes"]) {
            Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "field 'size_bytes' is missing"
            $expectedSize = -1
        } else {
            $expectedSize = [int64]$artifact.size_bytes
            if ($expectedSize -lt 0) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "size_bytes must be >= 0"
            }
        }

        if ($null -eq (Try-ParseDate -Value $collectedAt)) {
            Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "invalid collected_at_utc '$collectedAt'"
        }

        if ($StrictMode) {
            if (
                (Test-PlaceholderText -Value $kind) -or
                (Test-PlaceholderText -Value $path) -or
                (Test-PlaceholderText -Value ([string]$artifact.notes))
            ) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "placeholder text present in artifact metadata"
            }

            if ($sha -notmatch "^[0-9a-fA-F]{64}$") {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "sha256 must be a 64-char hex digest"
                continue
            }

            $artifactPath = Resolve-ArtifactPath -PathValue $path
            if (-not (Test-Path -LiteralPath $artifactPath -PathType Leaf)) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "artifact file not found: $path"
                continue
            }

            if ($artifactPath.ToLowerInvariant().Contains("\templates\")) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "template artifact path is not valid for strict mode: $path"
            }

            $actualHash = (Get-FileHash -LiteralPath $artifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($actualHash -ne $sha.ToLowerInvariant()) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "sha256 mismatch for $path"
            }

            $actualSize = (Get-Item -LiteralPath $artifactPath).Length
            if ($actualSize -ne $expectedSize) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "size_bytes mismatch for $path (expected=$expectedSize actual=$actualSize)"
            }
            if ($actualSize -lt 64) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "artifact too small to be credible evidence (<64 bytes): $path"
            }

            $raw = ""
            try {
                $raw = Get-Content -LiteralPath $artifactPath -Raw
            } catch {
                $raw = ""
            }
            if (-not [string]::IsNullOrWhiteSpace($raw) -and (Test-PlaceholderText -Value $raw)) {
                Add-Finding -Category "artifacts" -Severity "error" -Item $ControlId -Message "placeholder text found inside artifact file: $path"
            }
        }
    }
}

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
}
$script:RepoRoot = $RootDir

$packageRoot = Join-Path $RootDir "hackthecart\infra\security-readiness"
if (-not (Test-Path -LiteralPath $packageRoot -PathType Container)) {
    throw "security-readiness package not found: $packageRoot"
}

if ([string]::IsNullOrWhiteSpace($PacketPath)) {
    $PacketPath = "hackthecart\infra\security-readiness\templates\security_readiness_packet.template.json"
}
$resolvedPacketPath = Resolve-InputPath -BasePath $packageRoot -InputPath $PacketPath

$script:Findings = New-Object System.Collections.Generic.List[object]
$rawJson = Get-Content -LiteralPath $resolvedPacketPath -Raw
$packet = $null
try {
    $packet = $rawJson | ConvertFrom-Json
} catch {
    Add-Finding -Category "packet" -Severity "error" -Item $resolvedPacketPath -Message "invalid JSON: $($_.Exception.Message)"
}

if ($null -eq $packet) {
    $errorResult = [ordered]@{
        schema_version   = "hackthecart.security_readiness_check.v1"
        generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        strict           = [bool]$Strict
        packet_path      = $resolvedPacketPath
        status           = "FAIL"
        summary          = @{
            errors   = 1
            warnings = 0
        }
        findings         = @([pscustomobject]@{
                category = "packet"
                severity = "error"
                item     = $resolvedPacketPath
                message  = "unable to parse packet JSON"
            })
    }
    $errorResult | ConvertTo-Json -Depth 10 | Write-Output
    exit 1
}

$schemaVersion = Ensure-StringField -Object $packet -FieldName "schema_version" -Category "packet" -Item "schema_version"
if ($schemaVersion -ne "hackthecart.security_readiness.v1") {
    Add-Finding -Category "packet" -Severity "error" -Item "schema_version" -Message "unexpected schema_version '$schemaVersion'"
}

$generatedAt = Ensure-StringField -Object $packet -FieldName "generated_at_utc" -Category "packet" -Item "generated_at_utc"
if ($null -eq (Try-ParseDate -Value $generatedAt)) {
    Add-Finding -Category "packet" -Severity "error" -Item "generated_at_utc" -Message "invalid UTC datetime"
}

$launchDateRaw = Ensure-StringField -Object $packet -FieldName "launch_date_utc" -Category "packet" -Item "launch_date_utc"
$launchDate = Try-ParseDate -Value $launchDateRaw
if ($null -eq $launchDate) {
    Add-Finding -Category "packet" -Severity "error" -Item "launch_date_utc" -Message "invalid launch date"
}

$environment = Ensure-StringField -Object $packet -FieldName "environment" -Category "packet" -Item "environment"
$packetOwner = Ensure-StringField -Object $packet -FieldName "owner" -Category "packet" -Item "owner"
if ($Strict -and ((Test-PlaceholderText -Value $environment) -or (Test-PlaceholderText -Value $packetOwner))) {
    Add-Finding -Category "packet" -Severity "error" -Item "metadata" -Message "placeholder text found in top-level metadata"
}

if ($null -eq $packet.PSObject.Properties["controls"] -or $null -eq $packet.controls) {
    Add-Finding -Category "packet" -Severity "error" -Item "controls" -Message "controls array is missing"
    $controls = @()
} else {
    $controls = @($packet.controls)
}

$requiredControls = [ordered]@{
    "SEC-TLS-PQC-001"  = "TLS 1.3 with PQC hybrid enabled"
    "SEC-ARGON2ID-001" = "Argon2id password hashing live"
    "SEC-PENTEST-001"  = "Penetration test scheduled within 90 days of launch"
}

$allowedStatuses = @("pending", "in_progress", "pass", "failed", "waived")
$seenControlIds = New-Object System.Collections.Generic.HashSet[string]

foreach ($control in $controls) {
    $id = Ensure-StringField -Object $control -FieldName "id" -Category "control" -Item "<control>"
    if ([string]::IsNullOrWhiteSpace($id)) {
        continue
    }

    if (-not $seenControlIds.Add($id)) {
        Add-Finding -Category "control" -Severity "error" -Item $id -Message "duplicate control id"
    }

    if (-not $requiredControls.Contains($id)) {
        Add-Finding -Category "control" -Severity "warning" -Item $id -Message "unexpected extra control id"
    }

    $title = Ensure-StringField -Object $control -FieldName "title" -Category "control" -Item $id
    if ($requiredControls.Contains($id)) {
        $expectedTitle = [string]$requiredControls[$id]
        if ($title -ne $expectedTitle) {
            Add-Finding -Category "control" -Severity "error" -Item $id -Message "title mismatch (expected '$expectedTitle')"
        }
    }

    $status = (Ensure-StringField -Object $control -FieldName "status" -Category "control" -Item $id).Trim().ToLowerInvariant()
    if ($allowedStatuses -notcontains $status) {
        Add-Finding -Category "control" -Severity "error" -Item $id -Message "invalid status '$status'"
    }
    if ($Strict -and $status -ne "pass") {
        Add-Finding -Category "control" -Severity "error" -Item $id -Message "strict mode requires status=pass"
    }

    $owner = Ensure-StringField -Object $control -FieldName "owner" -Category "control" -Item $id
    $verifiedAt = Ensure-StringField -Object $control -FieldName "verified_at_utc" -Category "control" -Item $id
    if ($null -eq (Try-ParseDate -Value $verifiedAt)) {
        Add-Finding -Category "control" -Severity "error" -Item $id -Message "invalid verified_at_utc"
    }
    if ($Strict -and (Test-PlaceholderText -Value $owner)) {
        Add-Finding -Category "control" -Severity "error" -Item $id -Message "owner contains placeholder text"
    }

    if ($null -eq $control.PSObject.Properties["evidence"] -or $null -eq $control.evidence) {
        Add-Finding -Category "control" -Severity "error" -Item $id -Message "evidence object is missing"
        continue
    }

    $evidence = $control.evidence
    $artifacts = @()
    if ($null -ne $control.PSObject.Properties["artifacts"] -and $null -ne $control.artifacts) {
        $artifacts = @($control.artifacts)
    }
    Validate-Artifacts -ControlId $id -Artifacts $artifacts -StrictMode:$Strict

    switch ($id) {
        "SEC-TLS-PQC-001" {
            $endpoint = Ensure-StringField -Object $evidence -FieldName "endpoint" -Category "tls_pqc" -Item $id
            $tool = Ensure-StringField -Object $evidence -FieldName "tool" -Category "tls_pqc" -Item $id
            $command = Ensure-StringField -Object $evidence -FieldName "command" -Category "tls_pqc" -Item $id
            $tlsVersion = Ensure-StringField -Object $evidence -FieldName "negotiated_tls_version" -Category "tls_pqc" -Item $id
            $kexGroup = Ensure-StringField -Object $evidence -FieldName "negotiated_kex_group" -Category "tls_pqc" -Item $id

            if ($null -eq $evidence.PSObject.Properties["pqc_hybrid_observed"]) {
                Add-Finding -Category "tls_pqc" -Severity "error" -Item $id -Message "missing field 'pqc_hybrid_observed'"
                $hybridObserved = $false
            } else {
                $hybridObserved = [bool]$evidence.pqc_hybrid_observed
            }

            if ($Strict) {
                if (
                    (Test-PlaceholderText -Value $endpoint) -or
                    (Test-PlaceholderText -Value $tool) -or
                    (Test-PlaceholderText -Value $command) -or
                    (Test-PlaceholderText -Value $kexGroup)
                ) {
                    Add-Finding -Category "tls_pqc" -Severity "error" -Item $id -Message "placeholder text found in TLS/PQC evidence"
                }
                if ($tlsVersion -ne "TLSv1.3") {
                    Add-Finding -Category "tls_pqc" -Severity "error" -Item $id -Message "negotiated_tls_version must be TLSv1.3"
                }
                if (-not $hybridObserved) {
                    Add-Finding -Category "tls_pqc" -Severity "error" -Item $id -Message "pqc_hybrid_observed must be true"
                }
                if ($kexGroup -notmatch "(?i)(mlkem|kyber|hybrid|x25519mlkem)") {
                    Add-Finding -Category "tls_pqc" -Severity "error" -Item $id -Message "negotiated_kex_group must include a PQC hybrid marker"
                }
            }

            $kinds = @($artifacts | ForEach-Object { [string]$_.kind })
            if ($kinds -notcontains "tls_probe_output") {
                Add-Finding -Category "tls_pqc" -Severity "error" -Item $id -Message "artifacts must include kind=tls_probe_output"
            }
        }

        "SEC-ARGON2ID-001" {
            $serviceName = Ensure-StringField -Object $evidence -FieldName "service_name" -Category "argon2id" -Item $id
            $runtimeCommand = Ensure-StringField -Object $evidence -FieldName "runtime_check_command" -Category "argon2id" -Item $id
            $variant = (Ensure-StringField -Object $evidence -FieldName "argon2_variant" -Category "argon2id" -Item $id).Trim().ToLowerInvariant()

            if ($null -eq $evidence.PSObject.Properties["memory_kib"]) {
                Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "missing field 'memory_kib'"
                $memoryKiB = 0
            } else {
                $memoryKiB = [int]$evidence.memory_kib
            }

            if ($null -eq $evidence.PSObject.Properties["iterations"]) {
                Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "missing field 'iterations'"
                $iterations = 0
            } else {
                $iterations = [int]$evidence.iterations
            }

            if ($null -eq $evidence.PSObject.Properties["parallelism"]) {
                Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "missing field 'parallelism'"
                $parallelism = 0
            } else {
                $parallelism = [int]$evidence.parallelism
            }

            if ($null -eq $evidence.PSObject.Properties["sample_count"]) {
                Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "missing field 'sample_count'"
                $sampleCount = 0
            } else {
                $sampleCount = [int]$evidence.sample_count
            }

            if ($null -eq $evidence.PSObject.Properties["argon2id_verified"]) {
                Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "missing field 'argon2id_verified'"
                $argon2Verified = $false
            } else {
                $argon2Verified = [bool]$evidence.argon2id_verified
            }

            if ($Strict) {
                if ((Test-PlaceholderText -Value $serviceName) -or (Test-PlaceholderText -Value $runtimeCommand)) {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "placeholder text found in Argon2 evidence"
                }
                if ($variant -ne "argon2id") {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "argon2_variant must be argon2id"
                }
                if (-not $argon2Verified) {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "argon2id_verified must be true"
                }
                if ($memoryKiB -lt 19456) {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "memory_kib must be >= 19456"
                }
                if ($iterations -lt 2) {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "iterations must be >= 2"
                }
                if ($parallelism -lt 1) {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "parallelism must be >= 1"
                }
                if ($sampleCount -lt 1) {
                    Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "sample_count must be >= 1"
                }
            }

            $kinds = @($artifacts | ForEach-Object { [string]$_.kind })
            if ($kinds -notcontains "argon2_runtime_probe") {
                Add-Finding -Category "argon2id" -Severity "error" -Item $id -Message "artifacts must include kind=argon2_runtime_probe"
            }
        }

        "SEC-PENTEST-001" {
            $vendorName = Ensure-StringField -Object $evidence -FieldName "vendor_name" -Category "pentest" -Item $id
            $contractReference = Ensure-StringField -Object $evidence -FieldName "contract_reference" -Category "pentest" -Item $id
            $scheduledDateRaw = Ensure-StringField -Object $evidence -FieldName "scheduled_date_utc" -Category "pentest" -Item $id
            $windowStartRaw = Ensure-StringField -Object $evidence -FieldName "engagement_window_start_utc" -Category "pentest" -Item $id
            $windowEndRaw = Ensure-StringField -Object $evidence -FieldName "engagement_window_end_utc" -Category "pentest" -Item $id

            if ($null -eq $evidence.PSObject.Properties["sow_signed"]) {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "missing field 'sow_signed'"
                $sowSigned = $false
            } else {
                $sowSigned = [bool]$evidence.sow_signed
            }
            if ($null -eq $evidence.PSObject.Properties["calendar_invite_sent"]) {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "missing field 'calendar_invite_sent'"
                $calendarSent = $false
            } else {
                $calendarSent = [bool]$evidence.calendar_invite_sent
            }

            $scheduledDate = Try-ParseDate -Value $scheduledDateRaw
            $windowStart = Try-ParseDate -Value $windowStartRaw
            $windowEnd = Try-ParseDate -Value $windowEndRaw

            if ($null -eq $scheduledDate) {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "invalid scheduled_date_utc"
            }
            if ($null -eq $windowStart) {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "invalid engagement_window_start_utc"
            }
            if ($null -eq $windowEnd) {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "invalid engagement_window_end_utc"
            }

            if ($Strict) {
                if ((Test-PlaceholderText -Value $vendorName) -or (Test-PlaceholderText -Value $contractReference)) {
                    Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "placeholder text found in pentest evidence"
                }
                if (-not $sowSigned) {
                    Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "sow_signed must be true"
                }
                if (-not $calendarSent) {
                    Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "calendar_invite_sent must be true"
                }

                if ($null -ne $launchDate -and $null -ne $scheduledDate) {
                    $maxDate = $launchDate.AddDays(90)
                    if ($scheduledDate -lt $launchDate -or $scheduledDate -gt $maxDate) {
                        Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "scheduled_date_utc must be within launch_date_utc + 90 days"
                    }
                }
                if ($null -ne $windowStart -and $null -ne $windowEnd -and $windowStart -gt $windowEnd) {
                    Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "engagement_window_start_utc must be <= engagement_window_end_utc"
                }
            }

            $kinds = @($artifacts | ForEach-Object { [string]$_.kind })
            if ($kinds -notcontains "pentest_sow") {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "artifacts must include kind=pentest_sow"
            }
            if ($kinds -notcontains "pentest_calendar_confirmation") {
                Add-Finding -Category "pentest" -Severity "error" -Item $id -Message "artifacts must include kind=pentest_calendar_confirmation"
            }
        }
    }
}

foreach ($requiredId in $requiredControls.Keys) {
    if (-not $seenControlIds.Contains($requiredId)) {
        Add-Finding -Category "control" -Severity "error" -Item $requiredId -Message "required control missing"
    }
}

$errorCount = @($script:Findings | Where-Object { $_.severity -eq "error" }).Count
$warningCount = @($script:Findings | Where-Object { $_.severity -eq "warning" }).Count
$status = if ($errorCount -eq 0) { "PASS" } else { "FAIL" }

$result = [ordered]@{
    schema_version   = "hackthecart.security_readiness_check.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    strict           = [bool]$Strict
    packet_path      = $resolvedPacketPath
    status           = $status
    summary          = @{
        errors   = $errorCount
        warnings = $warningCount
    }
    findings         = $script:Findings.ToArray()
}

$lines = New-Object System.Collections.Generic.List[string]
$lines.Add("status=$status") | Out-Null
$lines.Add("strict=$([bool]$Strict)") | Out-Null
$lines.Add("packet_path=$resolvedPacketPath") | Out-Null
$lines.Add("errors=$errorCount") | Out-Null
$lines.Add("warnings=$warningCount") | Out-Null
foreach ($finding in $script:Findings) {
    $lines.Add(("finding={0}|{1}|{2}|{3}" -f $finding.category, $finding.severity, $finding.item, $finding.message)) | Out-Null
}

if (-not [string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $jsonTarget = if ([System.IO.Path]::IsPathRooted($OutputJsonPath)) {
        $OutputJsonPath
    } else {
        Join-Path $script:RepoRoot $OutputJsonPath
    }
    $jsonDir = Split-Path -Parent $jsonTarget
    if (-not [string]::IsNullOrWhiteSpace($jsonDir)) {
        New-Item -ItemType Directory -Force -Path $jsonDir | Out-Null
    }
    $result | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $jsonTarget -Encoding ascii
}

if (-not [string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $textTarget = if ([System.IO.Path]::IsPathRooted($OutputTextPath)) {
        $OutputTextPath
    } else {
        Join-Path $script:RepoRoot $OutputTextPath
    }
    $textDir = Split-Path -Parent $textTarget
    if (-not [string]::IsNullOrWhiteSpace($textDir)) {
        New-Item -ItemType Directory -Force -Path $textDir | Out-Null
    }
    $lines | Set-Content -LiteralPath $textTarget -Encoding ascii
}

$result | ConvertTo-Json -Depth 12 | Write-Output
if ($status -ne "PASS") {
    exit 1
}
