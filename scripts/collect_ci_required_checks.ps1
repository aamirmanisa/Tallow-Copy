[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$Repository = "",
    [string]$Ref = "",
    [string]$Branch = "main",
    [string[]]$RequiredChecks = @(),
    [string]$RequiredChecksPath = "",
    [string]$ChecksJsonPath = "",
    [string[]]$PassingConclusions = @("success"),
    [string]$OutputJsonPath = "",
    [string]$OutputTextPath = "",
    [switch]$ReportOnly,
    [int]$GhPerPage = 100,
    [int]$GhMaxPages = 10
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false

function Ensure-ParentDirectory {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    $parent = Split-Path -Parent $PathValue
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
}

function Read-JsonFile {
    param([Parameter(Mandatory = $true)][string]$PathValue)

    $raw = Get-Content -LiteralPath $PathValue -Raw -ErrorAction Stop
    return ($raw | ConvertFrom-Json -ErrorAction Stop)
}

function Get-JsonPropertyValue {
    param(
        [object]$Object,
        [string]$PropertyName
    )

    if ($null -eq $Object -or [string]::IsNullOrWhiteSpace($PropertyName)) {
        return $null
    }

    $prop = $Object.PSObject.Properties[$PropertyName]
    if ($null -eq $prop) {
        return $null
    }

    return $prop.Value
}

function Get-RepositoryFromRemoteUrl {
    param([string]$RemoteUrl)

    if ([string]::IsNullOrWhiteSpace($RemoteUrl)) {
        return $null
    }

    $trimmed = $RemoteUrl.Trim()
    if ($trimmed -match "github\.com[:/](?<owner>[^/:\s]+)/(?<repo>[^/\s]+?)(?:\.git)?$") {
        return ("{0}/{1}" -f $Matches.owner, $Matches.repo)
    }

    return $null
}

function Resolve-RepositoryFromGit {
    param([Parameter(Mandatory = $true)][string]$RepoRootPath)

    $gitCmd = Get-Command -Name "git" -ErrorAction SilentlyContinue
    if ($null -eq $gitCmd) {
        return $null
    }

    try {
        $remoteUrl = (& $gitCmd.Source -C $RepoRootPath remote get-url origin 2>&1 | Out-String).Trim()
        if ($LASTEXITCODE -ne 0) {
            return $null
        }
        return (Get-RepositoryFromRemoteUrl -RemoteUrl $remoteUrl)
    } catch {
        return $null
    }
}

function Resolve-RefFromGit {
    param([Parameter(Mandatory = $true)][string]$RepoRootPath)

    $gitCmd = Get-Command -Name "git" -ErrorAction SilentlyContinue
    if ($null -eq $gitCmd) {
        return $null
    }

    try {
        $sha = (& $gitCmd.Source -C $RepoRootPath rev-parse HEAD 2>&1 | Out-String).Trim()
        if ($LASTEXITCODE -ne 0) {
            return $null
        }
        if ($sha -match "^[0-9a-f]{7,40}$") {
            return $sha
        }
        return $null
    } catch {
        return $null
    }
}

function Get-NormalizedList {
    param([object[]]$Values)

    $result = New-Object System.Collections.Generic.List[string]
    foreach ($value in @($Values)) {
        $text = ""
        if ($null -ne $value) {
            $text = ([string]$value).Trim()
        }
        if (-not [string]::IsNullOrWhiteSpace($text)) {
            $result.Add($text)
        }
    }
    return @($result | Select-Object -Unique)
}

function Resolve-RequiredChecksConfig {
    param(
        [string]$RequiredChecksPathValue,
        [string[]]$RequiredChecksValue
    )

    $config = [ordered]@{
        source_mode    = "branch_protection"
        required_checks = @()
        repository     = ""
        branch         = ""
        schema_version = $null
    }

    $explicitChecks = @(Get-NormalizedList -Values @($RequiredChecksValue))

    if (-not [string]::IsNullOrWhiteSpace($RequiredChecksPathValue)) {
        if (-not (Test-Path -LiteralPath $RequiredChecksPathValue -PathType Leaf)) {
            throw "Required checks file not found: $RequiredChecksPathValue"
        }

        $loaded = Read-JsonFile -PathValue $RequiredChecksPathValue
        if ($loaded -is [System.Array]) {
            $config.source_mode = "static"
            $config.required_checks = @(Get-NormalizedList -Values $loaded)
            return $config
        }

        if ($loaded -isnot [psobject]) {
            throw "Required checks JSON must be an array or object."
        }

        $schemaVersionValue = Get-JsonPropertyValue -Object $loaded -PropertyName "schema_version"
        if ($null -ne $schemaVersionValue) {
            $config.schema_version = $schemaVersionValue
        }

        $requiredChecksValue = Get-JsonPropertyValue -Object $loaded -PropertyName "required_checks"
        if ($null -ne $requiredChecksValue) {
            $config.required_checks = @(Get-NormalizedList -Values @($requiredChecksValue))
        }

        $repositoryValue = Get-JsonPropertyValue -Object $loaded -PropertyName "repository"
        if ($null -ne $repositoryValue) {
            $repositoryText = ([string]$repositoryValue).Trim()
            if (-not [string]::IsNullOrWhiteSpace($repositoryText)) {
                $config.repository = $repositoryText
            }
        }

        $branchValue = Get-JsonPropertyValue -Object $loaded -PropertyName "branch"
        if ($null -ne $branchValue) {
            $branchText = ([string]$branchValue).Trim()
            if (-not [string]::IsNullOrWhiteSpace($branchText)) {
                $config.branch = $branchText
            }
        }

        $branchProtection = Get-JsonPropertyValue -Object $loaded -PropertyName "branch_protection"
        if ($null -ne $branchProtection) {
            $bpRepository = Get-JsonPropertyValue -Object $branchProtection -PropertyName "repository"
            if ($null -ne $bpRepository) {
                $bpRepositoryText = ([string]$bpRepository).Trim()
                if (-not [string]::IsNullOrWhiteSpace($bpRepositoryText)) {
                    $config.repository = $bpRepositoryText
                }
            }

            $bpBranch = Get-JsonPropertyValue -Object $branchProtection -PropertyName "branch"
            if ($null -ne $bpBranch) {
                $bpBranchText = ([string]$bpBranch).Trim()
                if (-not [string]::IsNullOrWhiteSpace($bpBranchText)) {
                    $config.branch = $bpBranchText
                }
            }
        }

        $sourceModeText = ""
        foreach ($field in @("source_mode", "source")) {
            $sourceValue = Get-JsonPropertyValue -Object $loaded -PropertyName $field
            if ($null -ne $sourceValue) {
                $sourceModeText = ([string]$sourceValue).Trim()
                if (-not [string]::IsNullOrWhiteSpace($sourceModeText)) {
                    break
                }
            }
        }

        if (-not [string]::IsNullOrWhiteSpace($sourceModeText)) {
            $sourceModeLower = $sourceModeText.ToLowerInvariant()
            if ($sourceModeLower -eq "branch_protection") {
                $config.source_mode = "branch_protection"
            } elseif ($sourceModeLower -eq "static") {
                $config.source_mode = "static"
            } else {
                throw "Unsupported source_mode '$sourceModeText' in required checks config."
            }
        } elseif ($config.required_checks.Count -gt 0) {
            $config.source_mode = "static"
        }

        if ($explicitChecks.Count -gt 0 -and $config.required_checks.Count -eq 0) {
            $config.required_checks = $explicitChecks
            if ([string]::IsNullOrWhiteSpace($sourceModeText)) {
                $config.source_mode = "static"
            }
        }

        return $config
    }

    if ($explicitChecks.Count -gt 0) {
        $config.source_mode = "static"
        $config.required_checks = $explicitChecks
    }

    return $config
}

function Resolve-CheckRunsFromPayload {
    param([object]$Payload)

    if ($Payload -is [System.Array]) {
        return @($Payload)
    }

    if ($null -eq $Payload) {
        return @()
    }

    $checkRunsProp = $Payload.PSObject.Properties["check_runs"]
    if ($null -ne $checkRunsProp -and $null -ne $checkRunsProp.Value) {
        return @($checkRunsProp.Value)
    }

    $itemsProp = $Payload.PSObject.Properties["items"]
    if ($null -ne $itemsProp -and $null -ne $itemsProp.Value) {
        return @($itemsProp.Value)
    }

    return @()
}

function Parse-DateOrMin {
    param([object]$Value)

    if ($null -eq $Value) {
        return [DateTime]::MinValue
    }

    $text = ([string]$Value).Trim()
    if ([string]::IsNullOrWhiteSpace($text)) {
        return [DateTime]::MinValue
    }

    try {
        return [DateTime]::Parse($text, [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::AssumeUniversal)
    } catch {
        return [DateTime]::MinValue
    }
}

function Get-RunSortTimestamp {
    param([object]$Run)

    foreach ($field in @("completed_at", "started_at", "created_at", "updated_at")) {
        $prop = $Run.PSObject.Properties[$field]
        if ($null -ne $prop) {
            $parsed = Parse-DateOrMin -Value $prop.Value
            if ($parsed -gt [DateTime]::MinValue) {
                return $parsed
            }
        }
    }

    return [DateTime]::MinValue
}

function Get-RunIdForSort {
    param([object]$Run)

    if ($null -eq $Run) {
        return [Int64]::MinValue
    }

    $idProp = $Run.PSObject.Properties["id"]
    if ($null -eq $idProp -or $null -eq $idProp.Value) {
        return [Int64]::MinValue
    }

    $idValue = [Int64]::MinValue
    if ([Int64]::TryParse(([string]$idProp.Value), [ref]$idValue)) {
        return $idValue
    }

    return [Int64]::MinValue
}

function Collect-CheckRunsFromGhApi {
    param(
        [Parameter(Mandatory = $true)][string]$GhPath,
        [Parameter(Mandatory = $true)][string]$RepositoryValue,
        [Parameter(Mandatory = $true)][string]$RefValue,
        [Parameter(Mandatory = $true)][int]$PerPage,
        [Parameter(Mandatory = $true)][int]$MaxPages
    )

    if ($PerPage -lt 1 -or $PerPage -gt 100) {
        throw "-GhPerPage must be between 1 and 100."
    }
    if ($MaxPages -lt 1) {
        throw "-GhMaxPages must be >= 1."
    }

    $allRuns = New-Object System.Collections.Generic.List[object]
    $pagesFetched = 0
    $truncated = $false

    for ($page = 1; $page -le $MaxPages; $page++) {
        $endpoint = "repos/$RepositoryValue/commits/$RefValue/check-runs?per_page=$PerPage&page=$page"
        $ghArgs = @("api", "--method", "GET", "-H", "Accept: application/vnd.github+json", $endpoint)
        $ghOutput = & $GhPath @ghArgs 2>&1
        $ghExitCode = if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE }

        if ($ghExitCode -ne 0) {
            throw ("gh api failed for page {0} with exit code {1}: {2}" -f $page, $ghExitCode, ($ghOutput | Out-String).Trim())
        }

        $rawJson = ($ghOutput | Out-String).Trim()
        $payload = $rawJson | ConvertFrom-Json -ErrorAction Stop
        $pageRuns = @(Resolve-CheckRunsFromPayload -Payload $payload)
        $pagesFetched++

        foreach ($run in $pageRuns) {
            $allRuns.Add($run) | Out-Null
        }

        if ($pageRuns.Count -lt $PerPage) {
            break
        }
    }

    if ($pagesFetched -eq $MaxPages -and $allRuns.Count -ge ($PerPage * $MaxPages)) {
        $truncated = $true
    }

    return [ordered]@{
        runs          = @($allRuns.ToArray())
        pages_fetched = $pagesFetched
        per_page      = $PerPage
        max_pages     = $MaxPages
        truncated     = $truncated
    }
}

function Collect-BranchPolicyFromGhApi {
    param(
        [Parameter(Mandatory = $true)][string]$GhPath,
        [Parameter(Mandatory = $true)][string]$RepositoryValue,
        [Parameter(Mandatory = $true)][string]$BranchValue
    )

    $endpoint = "repos/$RepositoryValue/branches/$BranchValue"
    $ghArgs = @("api", "--method", "GET", "-H", "Accept: application/vnd.github+json", $endpoint)
    $ghOutput = & $GhPath @ghArgs 2>&1
    $ghExitCode = if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE }

    if ($ghExitCode -ne 0) {
        throw ("gh api failed for branch policy query (exit {0}): {1}" -f $ghExitCode, ($ghOutput | Out-String).Trim())
    }

    $rawJson = ($ghOutput | Out-String).Trim()
    $payload = $rawJson | ConvertFrom-Json -ErrorAction Stop

    $resolvedBranch = ([string](Get-JsonPropertyValue -Object $payload -PropertyName "name")).Trim()
    if ([string]::IsNullOrWhiteSpace($resolvedBranch)) {
        $resolvedBranch = $BranchValue
    }

    $protected = $false
    $protectedValue = Get-JsonPropertyValue -Object $payload -PropertyName "protected"
    if ($null -ne $protectedValue) {
        try {
            $protected = [bool]$protectedValue
        } catch {
            $protected = $false
        }
    }

    $protectionEnabled = $false
    $enforcementLevel = ""
    $requiredStatusChecks = $null

    $protection = Get-JsonPropertyValue -Object $payload -PropertyName "protection"
    if ($null -ne $protection) {
        $enabledValue = Get-JsonPropertyValue -Object $protection -PropertyName "enabled"
        if ($null -ne $enabledValue) {
            try {
                $protectionEnabled = [bool]$enabledValue
            } catch {
                $protectionEnabled = $false
            }
        }
        $requiredStatusChecks = Get-JsonPropertyValue -Object $protection -PropertyName "required_status_checks"
    }

    if ($null -eq $requiredStatusChecks) {
        $requiredStatusChecks = Get-JsonPropertyValue -Object $payload -PropertyName "required_status_checks"
    }

    $requiredCheckCandidates = New-Object System.Collections.Generic.List[string]
    if ($null -ne $requiredStatusChecks) {
        $enforcementLevelValue = Get-JsonPropertyValue -Object $requiredStatusChecks -PropertyName "enforcement_level"
        if ($null -ne $enforcementLevelValue) {
            $enforcementLevel = ([string]$enforcementLevelValue).Trim()
        }

        foreach ($context in @(Get-JsonPropertyValue -Object $requiredStatusChecks -PropertyName "contexts")) {
            $contextText = ""
            if ($null -ne $context) {
                $contextText = ([string]$context).Trim()
            }
            if (-not [string]::IsNullOrWhiteSpace($contextText)) {
                $requiredCheckCandidates.Add($contextText) | Out-Null
            }
        }

        foreach ($check in @(Get-JsonPropertyValue -Object $requiredStatusChecks -PropertyName "checks")) {
            if ($null -eq $check) {
                continue
            }

            if ($check -is [string]) {
                $checkText = ([string]$check).Trim()
                if (-not [string]::IsNullOrWhiteSpace($checkText)) {
                    $requiredCheckCandidates.Add($checkText) | Out-Null
                }
                continue
            }

            $contextValue = Get-JsonPropertyValue -Object $check -PropertyName "context"
            if ($null -eq $contextValue) {
                continue
            }

            $contextText = ([string]$contextValue).Trim()
            if (-not [string]::IsNullOrWhiteSpace($contextText)) {
                $requiredCheckCandidates.Add($contextText) | Out-Null
            }
        }
    }

    $headSha = ""
    $commitObject = Get-JsonPropertyValue -Object $payload -PropertyName "commit"
    if ($null -ne $commitObject) {
        $shaValue = Get-JsonPropertyValue -Object $commitObject -PropertyName "sha"
        if ($null -ne $shaValue) {
            $headSha = ([string]$shaValue).Trim()
        }
    }

    return [ordered]@{
        required_checks    = @(Get-NormalizedList -Values @($requiredCheckCandidates.ToArray()))
        repository         = $RepositoryValue
        branch             = $resolvedBranch
        protected          = $protected
        protection_enabled = $protectionEnabled
        enforcement_level  = $enforcementLevel
        source_endpoint    = $endpoint
        head_sha           = $headSha
    }
}

function Write-CiArtifacts {
    param(
        [Parameter(Mandatory = $true)][hashtable]$Result,
        [Parameter(Mandatory = $true)][string]$JsonPath,
        [Parameter(Mandatory = $true)][string]$TextPath
    )

    Ensure-ParentDirectory -PathValue $JsonPath
    Ensure-ParentDirectory -PathValue $TextPath

    ($Result | ConvertTo-Json -Depth 14) | Set-Content -LiteralPath $JsonPath -Encoding UTF8

    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("ci_required_checks status=$($Result.status)")
    $lines.Add("generated_at_utc=$($Result.generated_at_utc)")
    $lines.Add("source_mode=$($Result.source_mode)")
    $lines.Add("required_checks_source=$($Result.required_checks_source)")
    $lines.Add("required_checks_mode=$($Result.required_checks_mode)")
    $lines.Add("repository=$($Result.repository)")
    $lines.Add("branch=$($Result.branch)")
    $lines.Add("ref=$($Result.ref)")
    $lines.Add("branch_policy_protected=$($Result.branch_policy.protected)")
    $lines.Add("branch_policy_enabled=$($Result.branch_policy.protection_enabled)")
    $lines.Add("branch_policy_enforcement_level=$($Result.branch_policy.enforcement_level)")
    $lines.Add("branch_policy_endpoint=$($Result.branch_policy.source_endpoint)")
    $lines.Add("deterministic=$($Result.collection_metadata.deterministic)")
    $lines.Add("gh_per_page=$($Result.collection_metadata.gh_per_page)")
    $lines.Add("gh_max_pages=$($Result.collection_metadata.gh_max_pages)")
    $lines.Add("gh_pages_fetched=$($Result.collection_metadata.pages_fetched)")
    $lines.Add("gh_truncated=$($Result.collection_metadata.truncated)")
    $lines.Add("required_total=$($Result.counts.required_total)")
    $lines.Add("passed=$($Result.counts.passed)")
    $lines.Add("failed=$($Result.counts.failed)")
    foreach ($row in @($Result.required_check_results)) {
        $lines.Add(("check={0}|found={1}|status={2}|conclusion={3}|pass={4}|note={5}" -f `
                $row.check_name,
                $row.found,
                $row.status,
                $row.conclusion,
                $row.pass,
                $row.note))
    }
    foreach ($lineRow in @($Result.checklist_line_results)) {
        $lines.Add(("checklist_line={0}|section={1}|status={2}|item={3}|note={4}" -f `
                $lineRow.line_key,
                $lineRow.section,
                $lineRow.status,
                $lineRow.item_text,
                $lineRow.note))
    }
    $lines.Add("message=$($Result.message)")
    Set-Content -LiteralPath $TextPath -Value $lines -Encoding UTF8
}

$scriptRoot = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($scriptRoot)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $scriptRoot "..")).Path
} else {
    $RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)
}

if ([string]::IsNullOrWhiteSpace($RequiredChecksPath)) {
    $defaultRequiredChecksPath = Join-Path $RepoRoot "tallow-search\docs\signoff\ci_required_checks_expected.json"
    if (Test-Path -LiteralPath $defaultRequiredChecksPath -PathType Leaf) {
        $RequiredChecksPath = $defaultRequiredChecksPath
    }
}

if (-not [string]::IsNullOrWhiteSpace($ChecksJsonPath)) {
    $ChecksJsonPath = [System.IO.Path]::GetFullPath($ChecksJsonPath)
}
if (-not [string]::IsNullOrWhiteSpace($RequiredChecksPath)) {
    $RequiredChecksPath = [System.IO.Path]::GetFullPath($RequiredChecksPath)
}

if ([string]::IsNullOrWhiteSpace($OutputJsonPath)) {
    $OutputJsonPath = Join-Path $RepoRoot "tallow-search\docs\signoff\ci_required_checks_latest.json"
}
if ([string]::IsNullOrWhiteSpace($OutputTextPath)) {
    $OutputTextPath = Join-Path $RepoRoot "tallow-search\docs\signoff\ci_required_checks_latest.txt"
}

$passingConclusionsNormalized = @(Get-NormalizedList -Values @($PassingConclusions) | ForEach-Object { $_.ToLowerInvariant() })
if ($passingConclusionsNormalized.Count -eq 0) {
    $passingConclusionsNormalized = @("success")
}

$result = [ordered]@{
    schema_version          = 2
    generated_at_utc        = [DateTime]::UtcNow.ToString("o")
    status                  = "FAIL"
    message                 = ""
    source_mode             = "none"
    required_checks_source  = "unresolved"
    required_checks_mode    = "unresolved"
    repository              = ""
    branch                  = ""
    ref                     = ""
    required_checks_path    = $RequiredChecksPath
    checks_source_path      = $ChecksJsonPath
    required_checks         = @()
    passing_conclusions     = $passingConclusionsNormalized
    counts                  = [ordered]@{
        required_total = 0
        passed         = 0
        failed         = 0
    }
    collection_metadata     = [ordered]@{
        deterministic = $true
        gh_per_page   = $GhPerPage
        gh_max_pages  = $GhMaxPages
        pages_fetched = 0
        truncated     = $false
    }
    branch_policy           = [ordered]@{
        fetched             = $false
        source_endpoint     = ""
        protected           = $false
        protection_enabled  = $false
        enforcement_level   = ""
        head_sha            = ""
    }
    required_checks_config  = [ordered]@{
        source_mode = ""
        repository  = ""
        branch      = ""
        schema_version = $null
    }
    required_check_results  = @()
    checklist_line_results  = @()
    observed_check_runs     = 0
    observed_check_names    = @()
    report_only             = [bool]$ReportOnly
    error                   = $null
}

$requiredChecksConfig = $null
try {
    $requiredChecksConfig = Resolve-RequiredChecksConfig -RequiredChecksPathValue $RequiredChecksPath -RequiredChecksValue $RequiredChecks
    $result.required_checks_mode = $requiredChecksConfig.source_mode
    $result.required_checks_config = [ordered]@{
        source_mode    = $requiredChecksConfig.source_mode
        repository     = $requiredChecksConfig.repository
        branch         = $requiredChecksConfig.branch
        schema_version = $requiredChecksConfig.schema_version
    }
} catch {
    $result.error = $_.Exception.Message
    $result.message = "Failed resolving required checks configuration."
    Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
    Write-Error $result.error
    exit 1
}

if ([string]::IsNullOrWhiteSpace($Repository)) {
    if (-not [string]::IsNullOrWhiteSpace($requiredChecksConfig.repository)) {
        $Repository = $requiredChecksConfig.repository
    } else {
        $Repository = Resolve-RepositoryFromGit -RepoRootPath $RepoRoot
    }
} elseif (-not [string]::IsNullOrWhiteSpace($requiredChecksConfig.repository)) {
    if ($Repository.Trim().ToLowerInvariant() -ne $requiredChecksConfig.repository.Trim().ToLowerInvariant()) {
        $result.error = "Repository mismatch between script input ('$Repository') and required checks config ('$($requiredChecksConfig.repository)')."
        $result.message = "Conflicting repository values for required-check policy resolution."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }
}

$effectiveBranch = $Branch
if (-not [string]::IsNullOrWhiteSpace($requiredChecksConfig.branch)) {
    $effectiveBranch = $requiredChecksConfig.branch
}
if ([string]::IsNullOrWhiteSpace($effectiveBranch)) {
    $effectiveBranch = "main"
}

if ([string]::IsNullOrWhiteSpace($Ref)) {
    $Ref = Resolve-RefFromGit -RepoRootPath $RepoRoot
}

$result.repository = if ([string]::IsNullOrWhiteSpace($Repository)) { "" } else { $Repository }
$result.branch = $effectiveBranch
$result.ref = if ([string]::IsNullOrWhiteSpace($Ref)) { "" } else { $Ref }

$needsGh = ($requiredChecksConfig.source_mode -eq "branch_protection") -or [string]::IsNullOrWhiteSpace($ChecksJsonPath)
$ghCmd = $null
if ($needsGh) {
    $ghCmd = Get-Command -Name "gh" -ErrorAction SilentlyContinue
    if ($null -eq $ghCmd) {
        $result.error = "gh CLI not found in PATH."
        $result.message = "Cannot resolve required-check policy/check-runs without gh."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }
}

if ($requiredChecksConfig.source_mode -eq "branch_protection") {
    if ([string]::IsNullOrWhiteSpace($Repository)) {
        $result.error = "Repository is required to resolve branch protection required checks."
        $result.message = "Missing repository for branch protection query."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }

    try {
        $branchPolicy = Collect-BranchPolicyFromGhApi `
            -GhPath $ghCmd.Source `
            -RepositoryValue $Repository `
            -BranchValue $effectiveBranch
        $result.branch_policy.fetched = $true
        $result.branch_policy.source_endpoint = $branchPolicy.source_endpoint
        $result.branch_policy.protected = $branchPolicy.protected
        $result.branch_policy.protection_enabled = $branchPolicy.protection_enabled
        $result.branch_policy.enforcement_level = $branchPolicy.enforcement_level
        $result.branch_policy.head_sha = $branchPolicy.head_sha
        $result.required_checks = @($branchPolicy.required_checks)
        $result.required_checks_source = "branch_protection_api"
    } catch {
        $result.error = $_.Exception.Message
        $result.message = "Failed resolving branch protection required checks from GitHub."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }
} else {
    $result.required_checks = @($requiredChecksConfig.required_checks)
    $result.required_checks_source = if (-not [string]::IsNullOrWhiteSpace($RequiredChecksPath)) { "required_checks_config" } else { "required_checks_argument" }

    if (@($result.required_checks).Count -eq 0) {
        $result.error = "Static required checks mode was selected but no required checks were provided."
        $result.message = "Missing required checks in static mode."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }
}

$runs = @()
$needCheckRuns = @($result.required_checks).Count -gt 0
if (-not [string]::IsNullOrWhiteSpace($ChecksJsonPath)) {
    try {
        if (-not (Test-Path -LiteralPath $ChecksJsonPath -PathType Leaf)) {
            throw "Checks JSON file not found: $ChecksJsonPath"
        }
        $payload = Read-JsonFile -PathValue $ChecksJsonPath
        $runs = Resolve-CheckRunsFromPayload -Payload $payload
        $result.source_mode = "checks_json"
    } catch {
        if ($needCheckRuns) {
            $result.error = $_.Exception.Message
            $result.message = "Failed loading checks JSON payload."
            Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
            Write-Error $result.error
            exit 1
        }

        $runs = @()
        $result.source_mode = "checks_json_unavailable_no_required_checks"
        $result.message = ("No required checks configured; checks payload was optional and unavailable: {0}" -f $_.Exception.Message)
    }
} else {
    if ([string]::IsNullOrWhiteSpace($Repository)) {
        $result.error = "Repository could not be resolved. Pass -Repository, provide required checks config repository, or use -ChecksJsonPath."
        $result.message = "Missing repository for gh API query."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }

    if ($needCheckRuns -and [string]::IsNullOrWhiteSpace($Ref)) {
        $result.error = "Ref could not be resolved. Pass -Ref, or provide -ChecksJsonPath."
        $result.message = "Missing ref for required check-runs query."
        Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
        Write-Error $result.error
        exit 1
    }

    if ($needCheckRuns) {
        try {
            $collection = Collect-CheckRunsFromGhApi `
                -GhPath $ghCmd.Source `
                -RepositoryValue $Repository `
                -RefValue $Ref `
                -PerPage $GhPerPage `
                -MaxPages $GhMaxPages
            $runs = @($collection.runs)
            $result.collection_metadata.pages_fetched = $collection.pages_fetched
            $result.collection_metadata.per_page = $collection.per_page
            $result.collection_metadata.max_pages = $collection.max_pages
            $result.collection_metadata.truncated = $collection.truncated
            $result.source_mode = "gh_api"
        } catch {
            $result.error = $_.Exception.Message
            $result.message = "Failed querying/parsing paged GitHub check-runs API."
            $result.source_mode = "gh_api"
            Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
            Write-Error $result.error
            exit 1
        }
    } else {
        $result.source_mode = "branch_policy_only"
    }
}

$result.observed_check_runs = @($runs).Count
$result.observed_check_names = @(
    $runs |
    ForEach-Object {
        $nameProp = $_.PSObject.Properties["name"]
        if ($null -ne $nameProp -and $null -ne $nameProp.Value) {
            ([string]$nameProp.Value).Trim()
        }
    } |
    Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
    Sort-Object -Unique
)

$requiredRows = New-Object System.Collections.Generic.List[object]
$passedCount = 0
$failedCount = 0

foreach ($requiredName in @($result.required_checks)) {
    $requiredLower = $requiredName.ToLowerInvariant()
    $matchingRuns = @($runs | Where-Object {
            $nameProp = $_.PSObject.Properties["name"]
            if ($null -eq $nameProp -or $null -eq $nameProp.Value) {
                return $false
            }
            ([string]$nameProp.Value).Trim().ToLowerInvariant() -eq $requiredLower
        })

    $selectedRun = $null
    if ($matchingRuns.Count -gt 0) {
        $selectedRun = $matchingRuns | Sort-Object -Property `
            @{ Expression = { Get-RunSortTimestamp -Run $_ }; Descending = $true }, `
            @{ Expression = { Get-RunIdForSort -Run $_ }; Descending = $true }, `
            @{ Expression = {
                    $nameProp = $_.PSObject.Properties["name"]
                    if ($null -eq $nameProp -or $null -eq $nameProp.Value) {
                        return ""
                    }
                    return ([string]$nameProp.Value).Trim().ToLowerInvariant()
                }; Descending = $false } | Select-Object -First 1
    }

    if ($null -eq $selectedRun) {
        $failedCount++
        $requiredRows.Add([ordered]@{
                check_name    = $requiredName
                found         = $false
                status        = ""
                conclusion    = ""
                details_url   = ""
                started_at    = ""
                completed_at  = ""
                pass          = $false
                note          = "Required check not found in check-runs payload."
            }) | Out-Null
        continue
    }

    $statusValue = ""
    $statusProp = $selectedRun.PSObject.Properties["status"]
    if ($null -ne $statusProp -and $null -ne $statusProp.Value) {
        $statusValue = ([string]$statusProp.Value).Trim()
    }

    $conclusionValue = ""
    $conclusionProp = $selectedRun.PSObject.Properties["conclusion"]
    if ($null -ne $conclusionProp -and $null -ne $conclusionProp.Value) {
        $conclusionValue = ([string]$conclusionProp.Value).Trim()
    }

    $detailsUrl = ""
    foreach ($urlField in @("details_url", "html_url", "url")) {
        $urlProp = $selectedRun.PSObject.Properties[$urlField]
        if ($null -ne $urlProp -and $null -ne $urlProp.Value) {
            $detailsUrl = ([string]$urlProp.Value).Trim()
            if (-not [string]::IsNullOrWhiteSpace($detailsUrl)) {
                break
            }
        }
    }

    $startedAtValue = ""
    $startedAtProp = $selectedRun.PSObject.Properties["started_at"]
    if ($null -ne $startedAtProp -and $null -ne $startedAtProp.Value) {
        $startedAtValue = ([string]$startedAtProp.Value).Trim()
    }

    $completedAtValue = ""
    $completedAtProp = $selectedRun.PSObject.Properties["completed_at"]
    if ($null -ne $completedAtProp -and $null -ne $completedAtProp.Value) {
        $completedAtValue = ([string]$completedAtProp.Value).Trim()
    }

    $statusLower = $statusValue.ToLowerInvariant()
    $conclusionLower = $conclusionValue.ToLowerInvariant()
    $isCompleted = $statusLower -eq "completed"
    $isPassingConclusion = $passingConclusionsNormalized -contains $conclusionLower
    $passes = $isCompleted -and $isPassingConclusion

    if ($passes) {
        $passedCount++
    } else {
        $failedCount++
    }

    $note = if ($passes) {
        "Completed with passing conclusion."
    } elseif (-not $isCompleted) {
        ("Check is not completed (status={0})." -f $statusValue)
    } else {
        ("Non-passing conclusion '{0}'." -f $conclusionValue)
    }

    $requiredRows.Add([ordered]@{
            check_name    = $requiredName
            found         = $true
            status        = $statusValue
            conclusion    = $conclusionValue
            details_url   = $detailsUrl
            started_at    = $startedAtValue
            completed_at  = $completedAtValue
            pass          = $passes
            note          = $note
        }) | Out-Null
}

$requiredTotal = @($result.required_checks).Count
$result.required_check_results = @($requiredRows.ToArray())
$result.counts.required_total = $requiredTotal
$result.counts.passed = $passedCount
$result.counts.failed = $failedCount

if ($requiredTotal -eq 0) {
    $result.status = "PASS"
    $result.message = ("No required checks are configured by GitHub branch protection for {0}@{1}." -f $result.repository, $result.branch)
} elseif ($failedCount -eq 0) {
    $result.status = "PASS"
    $result.message = "All required checks are passing."
} else {
    $result.status = "FAIL"
    $result.message = ("{0} of {1} required checks are not passing." -f $failedCount, $requiredTotal)
}

$derivedChecklistStatus = if ($result.status -eq "PASS") { "PASS" } else { "FAIL" }
if ($result.required_checks_source -eq "branch_protection_api") {
    if ($requiredTotal -eq 0) {
        $lineStatusNote = ("Derived from GitHub branch protection for '{0}' (no required checks configured)." -f $result.branch)
    } elseif ($result.source_mode -eq "gh_api") {
        $lineStatusNote = "Required checks derived from GitHub branch protection and evaluated via deterministic paged check-runs collection."
    } elseif ($result.source_mode -eq "checks_json") {
        $lineStatusNote = "Required checks derived from GitHub branch protection and evaluated against provided check-runs payload."
    } else {
        $lineStatusNote = "Required checks derived from GitHub branch protection."
    }
} elseif ($result.source_mode -eq "checks_json") {
    $lineStatusNote = "Derived from provided check-runs payload."
} elseif ($result.source_mode -eq "gh_api") {
    $lineStatusNote = "Derived from deterministic paged check-runs collection."
} else {
    $lineStatusNote = "Derived from available resolver data."
}

$result.checklist_line_results = @(
    [ordered]@{
        line_key   = "S6-L184"
        section    = 6
        item_text  = "CI pipeline required checks all green on release branch."
        status     = $derivedChecklistStatus
        note       = $lineStatusNote
    },
    [ordered]@{
        line_key   = "S10-L303"
        section    = 10
        item_text  = "CI required checks PASS"
        status     = $derivedChecklistStatus
        note       = $lineStatusNote
    }
)

Write-CiArtifacts -Result $result -JsonPath $OutputJsonPath -TextPath $OutputTextPath
if ($ReportOnly) {
    exit 0
}

if ($result.status -eq "PASS") {
    exit 0
}

exit 1

