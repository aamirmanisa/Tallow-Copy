param(
  [string[]]$Path = @(
    'E:\Nixe',
    'E:\Nixe\hackthecart',
    'E:\Nixe\tallow-search',
    'E:\Nixe\firecrawl-self-hosted\apps\api'
  )
)

$ErrorActionPreference = 'Stop'

function Get-GitRoot([string]$TargetPath) {
  $output = & git -C $TargetPath rev-parse --show-toplevel 2>$null
  if ($LASTEXITCODE -ne 0 -or -not $output) {
    return $null
  }
  return (Resolve-Path ([string]$output).Trim()).Path
}

function Get-InstructionChain([string]$TargetPath) {
  $resolvedTarget = (Resolve-Path $TargetPath).Path
  $gitRoot = Get-GitRoot $resolvedTarget
  if (-not $gitRoot) {
    return [pscustomobject]@{
      target = $resolvedTarget
      repo_root = $null
      files = @()
      note = 'No git root found'
    }
  }

  $files = New-Object System.Collections.Generic.List[string]
  $rootCodexConfig = Join-Path $gitRoot '.codex\config.toml'
  if (Test-Path $rootCodexConfig) {
    $files.Add($rootCodexConfig)
  }

  $normalizedTarget = $resolvedTarget -replace '/', '\'
  $normalizedRoot = $gitRoot -replace '/', '\'

  if ($normalizedTarget.StartsWith($normalizedRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
    $relative = $normalizedTarget.Substring($normalizedRoot.Length).TrimStart('\','/')
  } else {
    $relative = ''
  }
  $segments = @()
  if ($relative -and $relative -ne '.') {
    $segments = $relative -split '[\\/]'
  }

  $dirs = New-Object System.Collections.Generic.List[string]
  $dirs.Add($gitRoot)
  $current = $gitRoot
  foreach ($segment in $segments) {
    $current = Join-Path $current $segment
    $dirs.Add($current)
  }

  foreach ($dir in $dirs) {
    foreach ($candidate in @('AGENTS.md','AGENTS.override.md')) {
      $full = Join-Path $dir $candidate
      if (Test-Path $full) {
        $files.Add($full)
      }
    }
  }

  return [pscustomobject]@{
    target = $resolvedTarget
    repo_root = $gitRoot
    files = $files
    note = 'Repo-local instruction chain only'
  }
}

foreach ($targetPath in $Path) {
  $chain = Get-InstructionChain $targetPath
  Write-Host "Target: $($chain.target)"
  Write-Host "Repo root: $($chain.repo_root)"
  Write-Host "Note: $($chain.note)"
  if ($chain.files.Count -eq 0) {
    Write-Host 'Files: none'
  } else {
    Write-Host 'Files:'
    foreach ($file in $chain.files) {
      Write-Host "  - $file"
    }
  }
  Write-Host ''
}
