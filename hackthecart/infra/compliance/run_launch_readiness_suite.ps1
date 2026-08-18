param(
    [string]$RootDir = "",
    [string]$OutputDir = "",
    [switch]$FailOnAnyFailure
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RootDir)) {
    $RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}

$stamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RootDir "hackthecart\legal\launch-evidence\generated\suites\$stamp"
}
New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null

function Get-AbsPath {
    param([string]$Path)
    if ([System.IO.Path]::IsPathRooted($Path)) {
        return $Path
    }
    return (Join-Path $RootDir $Path)
}

function Invoke-ExternalCheck {
    param(
        [string]$Name,
        [string]$Executable,
        [string[]]$Arguments
    )

    $stdoutPath = Join-Path $OutputDir ("{0}.stdout.txt" -f $Name)
    $stderrPath = Join-Path $OutputDir ("{0}.stderr.txt" -f $Name)

    $startUtc = (Get-Date).ToUniversalTime().ToString("o")
    $proc = Start-Process `
        -FilePath $Executable `
        -ArgumentList $Arguments `
        -NoNewWindow `
        -PassThru `
        -Wait `
        -RedirectStandardOutput $stdoutPath `
        -RedirectStandardError $stderrPath
    $endUtc = (Get-Date).ToUniversalTime().ToString("o")

    [ordered]@{
        check = $Name
        executable = $Executable
        arguments = $Arguments
        started_at_utc = $startUtc
        finished_at_utc = $endUtc
        exit_code = $proc.ExitCode
        status = if ($proc.ExitCode -eq 0) { "PASS" } else { "FAIL" }
        stdout_path = $stdoutPath
        stderr_path = $stderrPath
    }
}

$checks = @(
    [pscustomobject]@{
        Name = "brand_ip_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/legal/external-blockers/scripts/validate_brand_ip_evidence.ps1")
        )
    }
    [pscustomobject]@{
        Name = "counsel_review_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_counsel_review_signoffs_strict.ps1"),
            "-Root","."
        )
    }
    [pscustomobject]@{
        Name = "privacy_ops_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_privacy_ops_readiness.ps1"),
            "-RootDir",".","-RequireComplete",
            "-OutputJsonPath","hackthecart/legal/privacy-ops/checks/privacy_ops_readiness_strict_current.json",
            "-OutputTextPath","hackthecart/legal/privacy-ops/checks/privacy_ops_readiness_strict_current.txt"
        )
    }
    [pscustomobject]@{
        Name = "payments_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_stripe_operational_readiness.ps1"),
            "-RequireComplete",
            "-OutputJsonPath","hackthecart/legal/payments-readiness/checks/stripe_operational_readiness_strict_v2.json",
            "-OutputTextPath","hackthecart/legal/payments-readiness/checks/stripe_operational_readiness_strict_v2.txt"
        )
    }
    [pscustomobject]@{
        Name = "support_ops_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_support_ops_live.ps1"),
            "-RootDir",".","-RequireLaunchReady",
            "-OutputJsonPath","hackthecart/legal/support-ops/checks/support_ops_live_check.json",
            "-OutputTextPath","hackthecart/legal/support-ops/checks/support_ops_live_check.txt"
        )
    }
    [pscustomobject]@{
        Name = "insurance_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_insurance_readiness.ps1"),
            "-RootDir",".","-RequireComplete",
            "-OutputJsonPath","hackthecart/legal/insurance/checks/insurance_readiness_strict_current.json",
            "-OutputTextPath","hackthecart/legal/insurance/checks/insurance_readiness_strict_current.txt"
        )
    }
    [pscustomobject]@{
        Name = "signoff_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_signoff_readiness.ps1"),
            "-RootDir",".","-RequireComplete",
            "-OutputJsonPath","hackthecart/legal/signoff/checks/signoff_readiness_strict_current.json",
            "-OutputTextPath","hackthecart/legal/signoff/checks/signoff_readiness_strict_current.txt"
        )
    }
    [pscustomobject]@{
        Name = "security_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_security_readiness.ps1"),
            "-RootDir",".","-Strict",
            "-OutputJsonPath","hackthecart/infra/security-readiness/checks/security_readiness_strict_latest.json",
            "-OutputTextPath","hackthecart/infra/security-readiness/checks/security_readiness_strict_latest.txt"
        )
    }
    [pscustomobject]@{
        Name = "backup_restore_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_backup_restore_evidence.ps1"),
            "-OutputJsonPath","hackthecart/legal/audit-reports/latest_restore_drill_verification.json"
        )
    }
    [pscustomobject]@{
        Name = "private_secret_report_strict"
        Executable = "powershell"
        Arguments = @(
            "-NoProfile","-ExecutionPolicy","Bypass","-File",
            (Get-AbsPath "hackthecart/infra/compliance/verify_private_secret_audit_report.ps1"),
            "-RequireChecklistPass",
            "-OutputJsonPath","hackthecart/legal/audit-reports/private-secret/latest_private_secret_verify.json",
            "-OutputTextPath","hackthecart/legal/audit-reports/private-secret/latest_private_secret_verify.txt"
        )
    }
)

$results = @()
foreach ($check in $checks) {
    Write-Host ("[launch-suite] running {0}" -f $check.Name)
    $result = Invoke-ExternalCheck -Name $check.Name -Executable $check.Executable -Arguments $check.Arguments
    $results += $result
}

$passCount = @($results | Where-Object { $_.status -eq "PASS" }).Count
$failCount = @($results | Where-Object { $_.status -eq "FAIL" }).Count

$suite = [ordered]@{
    schema_version = "hackthecart.launch_readiness_suite.v1"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    output_dir = $OutputDir
    strict_checks = $checks.Name
    summary = [ordered]@{
        total = $results.Count
        passed = $passCount
        failed = $failCount
    }
    checks = $results
}

$jsonPath = Join-Path $OutputDir "launch_readiness_suite.json"
$txtPath = Join-Path $OutputDir "launch_readiness_suite.txt"
$latestJsonPath = Join-Path (Split-Path -Parent $OutputDir) "latest_launch_readiness_suite.json"
$latestTxtPath = Join-Path (Split-Path -Parent $OutputDir) "latest_launch_readiness_suite.txt"
$latestPathFile = Join-Path (Split-Path -Parent $OutputDir) "latest_launch_readiness_suite_path.txt"

($suite | ConvertTo-Json -Depth 10) | Set-Content -Path $jsonPath -Encoding ascii
($suite | ConvertTo-Json -Depth 10) | Set-Content -Path $latestJsonPath -Encoding ascii

$lines = @()
$lines += "[launch-suite] generated_at_utc: $($suite.generated_at_utc)"
$lines += "[launch-suite] output_dir: $OutputDir"
$lines += "[launch-suite] total: $($results.Count), pass: $passCount, fail: $failCount"
$lines += ""
foreach ($r in $results) {
    $lines += ("{0}: {1} (exit={2})" -f $r.check, $r.status, $r.exit_code)
}
$lines -join [Environment]::NewLine | Set-Content -Path $txtPath -Encoding ascii
$lines -join [Environment]::NewLine | Set-Content -Path $latestTxtPath -Encoding ascii
$OutputDir | Set-Content -Path $latestPathFile -Encoding ascii

Write-Host ("[launch-suite] complete: pass={0} fail={1}" -f $passCount, $failCount)
Write-Host ("[launch-suite] report: {0}" -f $jsonPath)

if ($FailOnAnyFailure -and $failCount -gt 0) {
    exit 1
}
