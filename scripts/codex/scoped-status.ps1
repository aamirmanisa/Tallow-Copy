param(
  [string]$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path,
  [string[]]$Path = @('docs/codex','scripts/codex'),
  [switch]$WithDiff
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $RepoRoot)) {
  throw "Repo root not found: $RepoRoot"
}

if ($Path.Count -eq 1 -and $Path[0] -match ',') {
  $Path = $Path[0] -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ }
}

Write-Host "Repo root: $RepoRoot"
Write-Host "Paths:"
$Path | ForEach-Object { Write-Host "  - $_" }
Write-Host ""

& git -C $RepoRoot status --short -- @Path

if ($WithDiff) {
  Write-Host ""
  Write-Host "Name-status diff:"
  & git -C $RepoRoot diff --name-status --find-renames -- @Path
}
