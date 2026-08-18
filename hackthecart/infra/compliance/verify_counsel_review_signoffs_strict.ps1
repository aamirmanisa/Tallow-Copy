[CmdletBinding()]
param(
    [Parameter(Mandatory = $false)]
    [string]$Root = ".",

    [Parameter(Mandatory = $false)]
    [string]$ReportPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Normalize-RelPath {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PathValue
    )

    $normalized = $PathValue.Replace("\", "/").Trim()
    while ($normalized.StartsWith("./", [System.StringComparison]::Ordinal)) {
        $normalized = $normalized.Substring(2)
    }

    return $normalized
}

function Get-FileSha256Hex {
    param(
        [Parameter(Mandatory = $true)]
        [string]$LiteralPath
    )

    return (Get-FileHash -LiteralPath $LiteralPath -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-TextSha256Hex {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Text
    )

    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($Text)
        $hash = $sha.ComputeHash($bytes)
        return ([System.BitConverter]::ToString($hash)).Replace("-", "").ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Test-IsHex64 {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Value
    )

    return $Value -match "^[a-fA-F0-9]{64}$"
}

function Test-IsPlaceholder {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Value
    )

    if ([string]::IsNullOrWhiteSpace($Value)) {
        return $true
    }

    $trimmed = $Value.Trim()
    if ($trimmed -match "(?i)REPLACE_|TBD|TODO|UNSIGNED|YOUR_|<.+>") {
        return $true
    }

    return $false
}

$resolvedRoot = (Resolve-Path -LiteralPath $Root).Path
$failures = New-Object System.Collections.Generic.List[string]
$passedDocs = New-Object System.Collections.Generic.List[string]
$requirementResults = New-Object System.Collections.Generic.List[object]

function Add-Failure {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Message
    )

    $script:failures.Add($Message)
}

$requirements = @(
    @{
        Label       = "Terms of Service"
        DocumentKey = "TERMS_OF_SERVICE"
        DocumentRel = "hackthecart/legal/TERMS_OF_SERVICE.md"
        ArtifactRel = "hackthecart/legal/counsel-review/artifacts/terms_of_service.review.json"
    },
    @{
        Label       = "Privacy Policy"
        DocumentKey = "PRIVACY_POLICY"
        DocumentRel = "hackthecart/legal/PRIVACY_POLICY.md"
        ArtifactRel = "hackthecart/legal/counsel-review/artifacts/privacy_policy.review.json"
    },
    @{
        Label       = "Scraping Legal Basis"
        DocumentKey = "SCRAPING_LEGAL_BASIS"
        DocumentRel = "hackthecart/legal/SCRAPING_LEGAL_BASIS.md"
        ArtifactRel = "hackthecart/legal/counsel-review/artifacts/scraping_legal_basis.review.json"
    }
)

foreach ($requirement in $requirements) {
    $failuresBefore = $failures.Count
    try {
        $artifactPath = Join-Path -Path $resolvedRoot -ChildPath ($requirement.ArtifactRel.Replace("/", "\"))
        $documentPath = Join-Path -Path $resolvedRoot -ChildPath ($requirement.DocumentRel.Replace("/", "\"))

        if (-not (Test-Path -LiteralPath $artifactPath -PathType Leaf)) {
            Add-Failure "$($requirement.Label): missing artifact $($requirement.ArtifactRel)"
            continue
        }

        if (-not (Test-Path -LiteralPath $documentPath -PathType Leaf)) {
            Add-Failure "$($requirement.Label): target document missing at $($requirement.DocumentRel)"
            continue
        }

        $rawArtifact = Get-Content -LiteralPath $artifactPath -Raw
        $artifact = $null
        try {
            $artifact = $rawArtifact | ConvertFrom-Json
        }
        catch {
            Add-Failure "$($requirement.Label): artifact is not valid JSON ($($requirement.ArtifactRel))"
            continue
        }

        $artifactId = [string]$artifact.artifact_id
        if (Test-IsPlaceholder -Value $artifactId) {
            Add-Failure "$($requirement.Label): artifact_id is blank or placeholder"
        }

        $artifactVersion = $artifact.artifact_version
        if ($artifactVersion -ne 1) {
            Add-Failure "$($requirement.Label): artifact_version must be 1"
        }

        $documentKey = [string]$artifact.document_key
        if ($documentKey -ne $requirement.DocumentKey) {
            Add-Failure "$($requirement.Label): document_key must be $($requirement.DocumentKey)"
        }

        $claimedDocumentPath = [string]$artifact.target_document.path
        if (Test-IsPlaceholder -Value $claimedDocumentPath) {
            Add-Failure "$($requirement.Label): target_document.path is blank or placeholder"
        }
        else {
            $normalizedClaimedPath = Normalize-RelPath -PathValue $claimedDocumentPath
            $normalizedExpectedPath = Normalize-RelPath -PathValue $requirement.DocumentRel
            if ($normalizedClaimedPath -ne $normalizedExpectedPath) {
                Add-Failure "$($requirement.Label): target_document.path must be $($requirement.DocumentRel)"
            }
        }

        $claimedDocumentHash = [string]$artifact.target_document.sha256
        if (-not (Test-IsHex64 -Value $claimedDocumentHash)) {
            Add-Failure "$($requirement.Label): target_document.sha256 must be a 64-char hex SHA256"
        }
        else {
            $actualDocumentHash = Get-FileSha256Hex -LiteralPath $documentPath
            if ($claimedDocumentHash.ToLowerInvariant() -ne $actualDocumentHash) {
                Add-Failure "$($requirement.Label): target_document.sha256 does not match current document hash"
            }
        }

        $reviewStatus = [string]$artifact.review.status
        if (Test-IsPlaceholder -Value $reviewStatus) {
            Add-Failure "$($requirement.Label): review.status is blank or placeholder"
        }
        elseif ($reviewStatus.ToLowerInvariant() -ne "approved") {
            Add-Failure "$($requirement.Label): review.status must be approved"
        }

        if ($artifact.review.open_issues -ne $false) {
            Add-Failure "$($requirement.Label): review.open_issues must be false"
        }

        $approvedScope = [string]$artifact.review.approved_scope
        if (Test-IsPlaceholder -Value $approvedScope) {
            Add-Failure "$($requirement.Label): review.approved_scope is blank or placeholder"
        }

        $requiredCounselFields = @("name", "email", "organization", "jurisdiction", "license_id")
        foreach ($field in $requiredCounselFields) {
            $value = [string]$artifact.counsel.$field
            if (Test-IsPlaceholder -Value $value) {
                Add-Failure "$($requirement.Label): counsel.$field is blank or placeholder"
            }
        }

        $signedAtUtc = [string]$artifact.signature.signed_at_utc
        if (Test-IsPlaceholder -Value $signedAtUtc) {
            Add-Failure "$($requirement.Label): signature.signed_at_utc is blank or placeholder"
        }
        else {
            $parsedSignedAt = [System.DateTimeOffset]::MinValue
            $parsedOk = [System.DateTimeOffset]::TryParse($signedAtUtc, [ref]$parsedSignedAt)
            if (-not $parsedOk) {
                Add-Failure "$($requirement.Label): signature.signed_at_utc must be a valid date-time"
            }
            elseif ($parsedSignedAt.ToUniversalTime() -gt [System.DateTimeOffset]::UtcNow.AddMinutes(5)) {
                Add-Failure "$($requirement.Label): signature.signed_at_utc cannot be in the future"
            }
        }

        $signatureMethod = [string]$artifact.signature.method
        if (Test-IsPlaceholder -Value $signatureMethod) {
            Add-Failure "$($requirement.Label): signature.method is blank or placeholder"
        }

        $signatureText = [string]$artifact.signature.signature_text
        if (Test-IsPlaceholder -Value $signatureText) {
            Add-Failure "$($requirement.Label): signature.signature_text is blank or placeholder"
        }

        $signatureHash = [string]$artifact.signature.signature_hash_sha256
        if (-not (Test-IsHex64 -Value $signatureHash)) {
            Add-Failure "$($requirement.Label): signature.signature_hash_sha256 must be a 64-char hex SHA256"
        }
        elseif (-not (Test-IsPlaceholder -Value $signatureText)) {
            $actualSignatureHash = Get-TextSha256Hex -Text $signatureText
            if ($signatureHash.ToLowerInvariant() -ne $actualSignatureHash) {
                Add-Failure "$($requirement.Label): signature.signature_hash_sha256 does not match signature.signature_text"
            }
        }

        if ($artifact.attestation.accepted -ne $true) {
            Add-Failure "$($requirement.Label): attestation.accepted must be true"
        }

        $attestationStatement = [string]$artifact.attestation.statement
        if (Test-IsPlaceholder -Value $attestationStatement) {
            Add-Failure "$($requirement.Label): attestation.statement is blank or placeholder"
        }
        elseif ($attestationStatement.ToLowerInvariant().Contains("review") -eq $false) {
            Add-Failure "$($requirement.Label): attestation.statement must explicitly confirm review"
        }

        if ($failures.Count -eq $failuresBefore) {
            $passedDocs.Add($requirement.Label) | Out-Null
        }
    }
    finally {
        $requirementFailures = New-Object System.Collections.Generic.List[string]
        for ($idx = $failuresBefore; $idx -lt $failures.Count; $idx++) {
            $requirementFailures.Add($failures[$idx]) | Out-Null
        }

        $requirementResults.Add([ordered]@{
            label = $requirement.Label
            document_key = $requirement.DocumentKey
            document_path = $requirement.DocumentRel
            artifact_path = $requirement.ArtifactRel
            passed = ($requirementFailures.Count -eq 0)
            failures = @($requirementFailures)
        }) | Out-Null
    }
}

if (-not [string]::IsNullOrWhiteSpace($ReportPath)) {
    $resolvedReportPath = $ReportPath
    if (-not [System.IO.Path]::IsPathRooted($resolvedReportPath)) {
        $resolvedReportPath = Join-Path -Path $resolvedRoot -ChildPath $resolvedReportPath
    }

    $reportDir = Split-Path -Path $resolvedReportPath -Parent
    if ($reportDir -and -not (Test-Path -LiteralPath $reportDir -PathType Container)) {
        New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
    }

    $overallStatus = "fail"
    if ($failures.Count -eq 0) {
        $overallStatus = "pass"
    }

    $failureArray = New-Object System.Collections.Generic.List[string]
    foreach ($failure in $failures) {
        $failureArray.Add([string]$failure) | Out-Null
    }

    $requirementArray = New-Object System.Collections.Generic.List[object]
    foreach ($result in $requirementResults) {
        $requirementArray.Add($result) | Out-Null
    }
    $failureValues = $failureArray.ToArray()
    $requirementValues = $requirementArray.ToArray()

    $reportObject = New-Object PSObject
    $reportObject | Add-Member -MemberType NoteProperty -Name schema_version -Value "hackthecart.counsel_review_gate.v1"
    $reportObject | Add-Member -MemberType NoteProperty -Name generated_at_utc -Value ((Get-Date).ToUniversalTime().ToString("o"))
    $reportObject | Add-Member -MemberType NoteProperty -Name root -Value $resolvedRoot
    $reportObject | Add-Member -MemberType NoteProperty -Name status -Value $overallStatus
    $reportObject | Add-Member -MemberType NoteProperty -Name failure_count -Value $failures.Count
    $reportObject | Add-Member -MemberType NoteProperty -Name failures -Value $failureValues
    $reportObject | Add-Member -MemberType NoteProperty -Name requirements -Value $requirementValues

    ($reportObject | ConvertTo-Json -Depth 8) | Set-Content -LiteralPath $resolvedReportPath -Encoding UTF8
    Write-Host "[counsel-review] report written: $resolvedReportPath"
}

if ($failures.Count -gt 0) {
    Write-Host "[counsel-review] FAIL: $($failures.Count) issue(s) found."
    foreach ($failure in $failures) {
        Write-Host " - $failure"
    }
    exit 1
}

Write-Host "[counsel-review] OK: all counsel-review artifacts are signed and valid."
foreach ($doc in $passedDocs) {
    Write-Host " - validated: $doc"
}
exit 0
