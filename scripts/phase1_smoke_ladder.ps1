param(
    [string]$TallowBinary = ".tallow-bin\tallow.exe"
)

$ErrorActionPreference = "Continue"

$ScriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent $ScriptRoot
$ArtifactDir = Join-Path $RepoRoot "artifacts\phase1"
$ReportPath = Join-Path $ArtifactDir "phase1_smoke_ladder_report.json"
$HelloPath = Join-Path $ArtifactDir "phase1_hello_smoke.tl"

New-Item -ItemType Directory -Force -Path $ArtifactDir | Out-Null

function Resolve-SmokePath {
    param([string]$Path)

    if ([System.IO.Path]::IsPathRooted($Path)) {
        return $Path
    }

    return Join-Path $RepoRoot $Path
}

function New-SmokeResult {
    param(
        [string]$Name,
        [string]$Status,
        [string]$Message,
        [string]$Command = $null,
        $ExitCode = $null,
        [double]$DurationSeconds = 0,
        [string]$Output = ""
    )

    [pscustomobject]@{
        name = $Name
        status = $Status
        message = $Message
        command = $Command
        exit_code = $ExitCode
        duration_seconds = [math]::Round($DurationSeconds, 3)
        output = $Output
    }
}

function Add-Result {
    param([pscustomobject]$Result)

    $script:Results += $Result
    $label = $Result.status.ToUpperInvariant()
    Write-Host ("[{0}] {1}: {2}" -f $label, $Result.name, $Result.message)
}

function Convert-Output {
    param($Output)

    if ($null -eq $Output) {
        return ""
    }

    $lines = @()
    foreach ($item in $Output) {
        if ($null -ne $item) {
            $lines += $item.ToString()
        }
    }

    $text = $lines -join [Environment]::NewLine
    if ($text.Length -gt 12000) {
        return $text.Substring(0, 12000) + [Environment]::NewLine + "... truncated ..."
    }

    return $text
}

function Invoke-SmokeCommand {
    param(
        [string]$Name,
        [string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkingDirectory = $RepoRoot,
        [string]$SuccessMessage = "command completed",
        [string]$FailureMessage = "command failed"
    )

    if (-not (Test-Path -LiteralPath $FilePath -PathType Leaf)) {
        Add-Result (New-SmokeResult -Name $Name -Status "warn" -Message "skipped; command not found: $FilePath" -Command $FilePath)
        return
    }

    $commandText = @($FilePath) + $Arguments
    $commandText = $commandText -join " "
    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    $previousLocation = Get-Location

    try {
        Set-Location -LiteralPath $WorkingDirectory
        $output = & $FilePath @Arguments 2>&1
        $exitCode = [int]$LASTEXITCODE
        $timer.Stop()
        $status = if ($exitCode -eq 0) { "pass" } else { "fail" }
        $message = if ($exitCode -eq 0) { $SuccessMessage } else { "$FailureMessage (exit $exitCode)" }
        Add-Result (New-SmokeResult -Name $Name -Status $status -Message $message -Command $commandText -ExitCode $exitCode -DurationSeconds $timer.Elapsed.TotalSeconds -Output (Convert-Output $output))
    } catch {
        $timer.Stop()
        Add-Result (New-SmokeResult -Name $Name -Status "fail" -Message "$FailureMessage ($($_.Exception.Message))" -Command $commandText -ExitCode 1 -DurationSeconds $timer.Elapsed.TotalSeconds -Output (Convert-Output $_))
    } finally {
        Set-Location -LiteralPath $previousLocation
    }
}

function Test-PathTool {
    param([string]$Name)

    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) {
        try {
            $output = & $cmd.Source --version 2>&1
            $exitCode = [int]$LASTEXITCODE
            $text = Convert-Output $output
            if ($exitCode -eq 0) {
                Add-Result (New-SmokeResult -Name "tool:$Name" -Status "pass" -Message "found and executable" -Command "$($cmd.Source) --version" -ExitCode $exitCode -Output $text)
            } else {
                Add-Result (New-SmokeResult -Name "tool:$Name" -Status "warn" -Message "found but version probe failed (exit $exitCode)" -Command "$($cmd.Source) --version" -ExitCode $exitCode -Output $text)
            }
        } catch {
            Add-Result (New-SmokeResult -Name "tool:$Name" -Status "warn" -Message "found but could not execute: $($_.Exception.Message)" -Command "$($cmd.Source) --version" -ExitCode 1 -Output (Convert-Output $_))
        }
    } else {
        Add-Result (New-SmokeResult -Name "tool:$Name" -Status "warn" -Message "not found on PATH")
    }
}

$Results = @()
$StartedAt = (Get-Date).ToUniversalTime().ToString("o")
$ResolvedTallowBinary = Resolve-SmokePath $TallowBinary

Add-Result (New-SmokeResult -Name "workspace" -Status "pass" -Message "repo root: $RepoRoot")

if (Test-Path -LiteralPath $ResolvedTallowBinary -PathType Leaf) {
    Add-Result (New-SmokeResult -Name "tallow-binary" -Status "pass" -Message "found: $ResolvedTallowBinary")
} else {
    Add-Result (New-SmokeResult -Name "tallow-binary" -Status "fail" -Message "missing: $ResolvedTallowBinary")
}

@"
fn main() {
    print("hello from phase1 smoke ladder")
}
"@ | Set-Content -LiteralPath $HelloPath -Encoding UTF8
Add-Result (New-SmokeResult -Name "hello-source" -Status "pass" -Message "wrote smoke source: $HelloPath")

foreach ($tool in @("cargo", "rustc", "git", "rg", "node", "npm", "pnpm")) {
    Test-PathTool $tool
}

Invoke-SmokeCommand -Name "tallow-version" -FilePath $ResolvedTallowBinary -Arguments @("--version") -SuccessMessage "version reported" -FailureMessage "version probe failed"
Invoke-SmokeCommand -Name "tallow-help" -FilePath $ResolvedTallowBinary -Arguments @("--help") -SuccessMessage "help rendered" -FailureMessage "help probe failed"
Invoke-SmokeCommand -Name "tallow-check-hello" -FilePath $ResolvedTallowBinary -Arguments @("check", $HelloPath, "--format", "json") -SuccessMessage "hello source checked" -FailureMessage "hello check failed"
Invoke-SmokeCommand -Name "tallow-run-hello" -FilePath $ResolvedTallowBinary -Arguments @("run", $HelloPath) -SuccessMessage "hello source ran" -FailureMessage "hello run failed"
Invoke-SmokeCommand -Name "tallow-browser-path" -FilePath $ResolvedTallowBinary -Arguments @("browser", "path") -SuccessMessage "browser path reported" -FailureMessage "browser path probe failed"

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if ($cargo) {
    Invoke-SmokeCommand -Name "cargo-check" -FilePath $cargo.Source -Arguments @("check") -SuccessMessage "cargo check passed" -FailureMessage "cargo check failed"
} else {
    Add-Result (New-SmokeResult -Name "cargo-check" -Status "warn" -Message "skipped; cargo is not available on PATH")
}

$passCount = @($Results | Where-Object { $_.status -eq "pass" }).Count
$warnCount = @($Results | Where-Object { $_.status -eq "warn" }).Count
$failCount = @($Results | Where-Object { $_.status -eq "fail" }).Count

$Report = [pscustomobject]@{
    schema_version = 1
    name = "phase1_smoke_ladder"
    started_at = $StartedAt
    finished_at = (Get-Date).ToUniversalTime().ToString("o")
    repo_root = $RepoRoot
    tallow_binary = $ResolvedTallowBinary
    report_path = $ReportPath
    summary = [pscustomobject]@{
        pass = $passCount
        warn = $warnCount
        fail = $failCount
    }
    results = $Results
}

$Report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $ReportPath -Encoding UTF8

Write-Host ""
Write-Host ("Summary: pass={0} warn={1} fail={2}" -f $passCount, $warnCount, $failCount)
Write-Host "Report: $ReportPath"

if ($failCount -gt 0) {
    exit 1
}

exit 0
