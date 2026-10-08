param(
  [string]$Root = ".",
  [string]$PolicyPath = "docs/codex/root-artifact-policy.md",
  [string]$OutputPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$resolvedRoot = (Resolve-Path -LiteralPath $Root).Path
$resolvedPolicy = Join-Path $resolvedRoot $PolicyPath

if (-not (Test-Path -LiteralPath $resolvedPolicy)) {
  throw "Policy file not found: $resolvedPolicy"
}

$patterns = @("*.png","*.jpg","*.jpeg","*.webp","*.gif","*.html","*.json","*.csv","*.log","*.sql")
$exclude = @("package.json","package-lock.json")

$current = @(Get-ChildItem -LiteralPath $resolvedRoot -File -Force |
  Where-Object {
    $name = $_.Name
    ($exclude -notcontains $name) -and (@($patterns | Where-Object { $name -like $_ }).Count -gt 0)
  } |
  Select-Object -ExpandProperty Name |
  Sort-Object -Unique)

$policyText = Get-Content -Raw -LiteralPath $resolvedPolicy
$tick = [string][char]96
$policyPattern = [regex]::Escape($tick) + "([^" + [regex]::Escape($tick) + "]+\.(?:png|jpg|jpeg|webp|gif|html|json|csv|log|sql))" + [regex]::Escape($tick)
$policyMatches = [regex]::Matches($policyText, $policyPattern)
$policy = @($policyMatches |
  ForEach-Object { $_.Groups[1].Value } |
  Sort-Object -Unique)

$nonPolicyCurrent = @($current | Where-Object { $_ -notin $policy })
$missingCurrent = @($policy | Where-Object { $_ -notin $current })

$result = [PSCustomObject]@{
  root_path = $resolvedRoot
  policy_path = $resolvedPolicy
  current_count = $current.Count
  policy_count = $policy.Count
  non_policy_current_count = $nonPolicyCurrent.Count
  missing_current_count = $missingCurrent.Count
}

$result | Format-Table -AutoSize

if ($nonPolicyCurrent.Count -gt 0) {
  Write-Host ""
  Write-Host "Non-policy current root clutter entries:"
  $nonPolicyCurrent | ForEach-Object { Write-Host "  - $_" }
}

if ($missingCurrent.Count -gt 0) {
  Write-Host ""
  Write-Host "Policy entries not currently present at root:"
  $missingCurrent | ForEach-Object { Write-Host "  - $_" }
}

if ($OutputPath -ne "") {
  $outFull = Join-Path $resolvedRoot $OutputPath
  $outParent = Split-Path -Parent $outFull
  if ($outParent -and -not (Test-Path -LiteralPath $outParent)) {
    New-Item -ItemType Directory -Path $outParent -Force | Out-Null
  }

  $date = Get-Date -Format "yyyy-MM-dd"
  $lines = @(
    "# Root Artifact Manifest",
    "",
    "Generated: $date",
    "Root: $resolvedRoot",
    "Policy: $PolicyPath",
    "",
    "| Metric | Value |",
    "| --- | --- |",
    "| current_count | $($current.Count) |",
    "| policy_count | $($policy.Count) |",
    "| non_policy_current_count | $($nonPolicyCurrent.Count) |",
    "| missing_current_count | $($missingCurrent.Count) |",
    "",
    "## Non-Policy Current Entries"
  )

  if ($nonPolicyCurrent.Count -eq 0) {
    $lines += ""
    $lines += "None."
  } else {
    $lines += ""
    foreach ($name in $nonPolicyCurrent) {
      $lines += "- $tick$name$tick"
    }
  }

  $lines += ""
  $lines += "## Policy Entries Not Currently Present"

  if ($missingCurrent.Count -eq 0) {
    $lines += ""
    $lines += "None."
  } else {
    $lines += ""
    foreach ($name in $missingCurrent) {
      $lines += "- $tick$name$tick"
    }
  }

  Set-Content -LiteralPath $outFull -Value $lines -Encoding UTF8
  Write-Host ""
  Write-Host "Wrote manifest markdown: $outFull"
}
