# Nixe Installer for Windows
# Run: powershell -ExecutionPolicy Bypass -File install.ps1

$installDir = "$env:LOCALAPPDATA\nixe"
$binDir = "$installDir\bin"
$currentDir = Split-Path -Parent $MyInvocation.MyCommand.Path

Write-Host "Installing Nixe 0.2.0..." -ForegroundColor Cyan

# Create install directory
if (!(Test-Path $binDir)) {
    New-Item -ItemType Directory -Path $binDir -Force | Out-Null
}

# Copy binary
Copy-Item "$currentDir\nixe.exe" "$binDir\nixe.exe" -Force

# Copy stdlib
$stdlibDir = "$installDir\stdlib"
if (Test-Path "$currentDir\stdlib") {
    if (Test-Path $stdlibDir) { Remove-Item $stdlibDir -Recurse -Force }
    Copy-Item "$currentDir\stdlib" $stdlibDir -Recurse
}

# Copy examples
$examplesDir = "$installDir\examples"
if (Test-Path "$currentDir\examples") {
    if (Test-Path $examplesDir) { Remove-Item $examplesDir -Recurse -Force }
    Copy-Item "$currentDir\examples" $examplesDir -Recurse
}

# Add to PATH if not already there
$userPath = [Environment]::GetEnvironmentVariable("PATH", "User")
if ($userPath -notlike "*$binDir*") {
    [Environment]::SetEnvironmentVariable("PATH", "$binDir;$userPath", "User")
    Write-Host "  Added $binDir to PATH" -ForegroundColor Green
} else {
    Write-Host "  $binDir already in PATH" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "Nixe 0.2.0 installed successfully!" -ForegroundColor Green
Write-Host "  Binary:   $binDir\nixe.exe" -ForegroundColor Gray
Write-Host "  Stdlib:   $stdlibDir" -ForegroundColor Gray
Write-Host "  Examples: $examplesDir" -ForegroundColor Gray
Write-Host ""
Write-Host "Open a new terminal and run: nixe version" -ForegroundColor Cyan
