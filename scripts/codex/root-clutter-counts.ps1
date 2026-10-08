param(
  [string]$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path,
  [switch]$AsJson
)

$ErrorActionPreference = 'Stop'

function Count-Files([string]$Path) {
  if (Test-Path $Path) {
    (rg --files --hidden --glob '!**/.git/**' $Path 2>$null | Measure-Object -Line).Lines
  } else {
    0
  }
}

$patterns = @('*.png','*.jpg','*.jpeg','*.webp','*.gif','*.html','*.json','*.csv','*.log','*.sql')
$allowedRootFiles = @('package.json','package-lock.json')

$result = [ordered]@{
  root_path = $Root
  playwright_files = Count-Files (Join-Path $Root '.playwright-mcp')
  artifacts_files = Count-Files (Join-Path $Root 'artifacts')
  tmp_files = Count-Files (Join-Path $Root 'tmp')
  probe_root_entries = (Get-ChildItem $Root -Force -Name | Where-Object { $_ -like 'probe_*' } | Measure-Object).Count
  tmp_root_entries = (Get-ChildItem $Root -Force -Name | Where-Object { $_ -like 'tmp_*' } | Measure-Object).Count
  dot_tmp_root_entries = (Get-ChildItem $Root -Force -Name | Where-Object { $_ -like '.tmp*' } | Measure-Object).Count
  root_loose_clutter_files = (
    Get-ChildItem $Root -Force -File |
    Where-Object {
      $name = $_.Name
      ($allowedRootFiles -notcontains $name) -and (@($patterns | Where-Object { $name -like $_ }).Count -gt 0)
    } |
    Measure-Object
  ).Count
}

if ($AsJson) {
  $result | ConvertTo-Json -Depth 4
} else {
  [pscustomobject]$result | Format-Table -AutoSize
}
