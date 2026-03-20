# Tallow v0.4.0 Installer for Windows
# Run: powershell -ExecutionPolicy Bypass -File install.ps1

$version = "0.4.0"
$installDir = "$env:LOCALAPPDATA\tallow"
$binDir = "$installDir\bin"
$currentDir = Split-Path -Parent $MyInvocation.MyCommand.Path

Write-Host ""
Write-Host "  TALLOW v$version Installer" -ForegroundColor Cyan
Write-Host "  Privacy-first systems language" -ForegroundColor Gray
Write-Host ""

# Create install directory
if (!(Test-Path $binDir)) {
    New-Item -ItemType Directory -Path $binDir -Force | Out-Null
}

# Copy binary
Write-Host "  [1/4] Copying tallow.exe..." -ForegroundColor White
Copy-Item "$currentDir\tallow.exe" "$binDir\tallow.exe" -Force
$size = [math]::Round((Get-Item "$binDir\tallow.exe").Length / 1MB, 1)
Write-Host "         $binDir\tallow.exe ($size MB)" -ForegroundColor Gray

# Copy stdlib
Write-Host "  [2/4] Installing stdlib..." -ForegroundColor White
$stdlibDir = "$installDir\stdlib"
if (Test-Path "$currentDir\stdlib") {
    if (Test-Path $stdlibDir) { Remove-Item $stdlibDir -Recurse -Force }
    Copy-Item "$currentDir\stdlib" $stdlibDir -Recurse
    $stdlibCount = (Get-ChildItem "$stdlibDir\*.tl" | Measure-Object).Count
    Write-Host "         $stdlibCount modules installed" -ForegroundColor Gray
}

# Copy docs
Write-Host "  [3/4] Installing docs..." -ForegroundColor White
$docsDir = "$installDir\docs"
if (Test-Path "$currentDir\docs") {
    if (Test-Path $docsDir) { Remove-Item $docsDir -Recurse -Force }
    Copy-Item "$currentDir\docs" $docsDir -Recurse
    $docCount = (Get-ChildItem "$docsDir\*.html" -Recurse | Measure-Object).Count
    Write-Host "         $docCount documents installed" -ForegroundColor Gray
}

# Add to PATH
Write-Host "  [4/4] Configuring PATH..." -ForegroundColor White
$userPath = [Environment]::GetEnvironmentVariable("PATH", "User")
if ($userPath -notlike "*$binDir*") {
    [Environment]::SetEnvironmentVariable("PATH", "$binDir;$userPath", "User")
    Write-Host "         Added $binDir to PATH" -ForegroundColor Green
} else {
    Write-Host "         Already in PATH" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "  Tallow v$version installed successfully!" -ForegroundColor Green
Write-Host ""
Write-Host "  Binary:  $binDir\tallow.exe" -ForegroundColor Gray
Write-Host "  Stdlib:  $stdlibDir" -ForegroundColor Gray
Write-Host "  Docs:    $docsDir" -ForegroundColor Gray
Write-Host ""
Write-Host "  Open a NEW terminal, then run:" -ForegroundColor White
Write-Host "    tallow version            # Verify install" -ForegroundColor Cyan
Write-Host "    tallow run hello.tl       # Run a program" -ForegroundColor Cyan
Write-Host "    tallow send file.txt      # Send a file" -ForegroundColor Cyan
Write-Host ""
