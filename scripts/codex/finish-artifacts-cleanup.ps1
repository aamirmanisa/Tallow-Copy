param(
  [string]$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
)

$ErrorActionPreference = 'Stop'

function Test-IsAdministrator {
  $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
  $principal = New-Object Security.Principal.WindowsPrincipal($identity)
  $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-SafeTarget([string]$WorkspaceRoot, [string]$RelativePath) {
  $workspace = [System.IO.Path]::GetFullPath($WorkspaceRoot)
  $candidate = [System.IO.Path]::GetFullPath((Join-Path $workspace $RelativePath))

  $expectedPrefix = [System.IO.Path]::GetFullPath((Join-Path $workspace $RelativePath.TrimEnd('\')))
  if (($candidate -ne $expectedPrefix) -and (-not $candidate.StartsWith($expectedPrefix + '\'))) {
    throw "Unsafe target path: $candidate"
  }

  return $candidate
}

if (-not (Test-IsAdministrator)) {
  throw 'Run this script from an elevated PowerShell session.'
}

$workspaceRoot = [System.IO.Path]::GetFullPath($Root)
$target = Get-SafeTarget -WorkspaceRoot $workspaceRoot -RelativePath 'artifacts'

if (-not (Test-Path -LiteralPath $target)) {
  Write-Host "Target already absent: $target"
  exit 0
}

$beforeFiles = (Get-ChildItem -LiteralPath $target -Recurse -Force -File | Measure-Object).Count
$beforeDirs = (Get-ChildItem -LiteralPath $target -Recurse -Force -Directory | Measure-Object).Count
$currentUser = '{0}\{1}' -f $env:COMPUTERNAME, $env:USERNAME

Write-Host "Taking ownership of $target"
& takeown /F $target /R /D Y | Out-Null

Write-Host "Granting full control to $currentUser"
& icacls $target /grant "${currentUser}:(OI)(CI)F" /T /C | Out-Null

Write-Host "Removing $target"
Remove-Item -LiteralPath $target -Recurse -Force

$existsAfter = Test-Path -LiteralPath $target
$countsScript = Join-Path $workspaceRoot 'scripts\codex\root-clutter-counts.ps1'
$counts = if (Test-Path -LiteralPath $countsScript) {
  & powershell -File $countsScript | Out-String
} else {
  'root-clutter-counts.ps1 not found'
}

[pscustomobject]@{
  root = $workspaceRoot
  target = $target
  before_files = $beforeFiles
  before_dirs = $beforeDirs
  exists_after = $existsAfter
  counts = $counts.Trim()
} | Format-List
