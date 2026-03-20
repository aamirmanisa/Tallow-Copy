# Tallow installer for Windows
$ErrorActionPreference = "Stop"

$repo = "tallow-lang/tallow"
$installDir = if ($env:TALLOW_INSTALL_DIR) { $env:TALLOW_INSTALL_DIR } else { "$env:USERPROFILE\.tallow\bin" }
$archive = "tallow-windows-x86_64.zip"

Write-Host "Downloading Tallow for Windows..."
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

$latest = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").assets |
    Where-Object { $_.name -eq $archive } |
    Select-Object -First 1 -ExpandProperty browser_download_url

if (-not $latest) {
    Write-Host "Could not find release. Download from: https://github.com/$repo/releases"
    exit 1
}

$tmpZip = Join-Path $env:TEMP "tallow-download.zip"
Invoke-WebRequest -Uri $latest -OutFile $tmpZip
Expand-Archive -Path $tmpZip -DestinationPath $installDir -Force
Remove-Item $tmpZip

Write-Host ""
Write-Host "Tallow installed to: $installDir\tallow.exe"
Write-Host ""
Write-Host "Add to PATH:"
Write-Host "  [System.Environment]::SetEnvironmentVariable('Path', `"$installDir;`" + [System.Environment]::GetEnvironmentVariable('Path', 'User'), 'User')"
Write-Host ""

$tallowPath = Join-Path $installDir "tallow.exe"
if (Test-Path $tallowPath) { & $tallowPath version }
