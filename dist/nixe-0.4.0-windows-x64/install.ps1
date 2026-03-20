# Nixe v0.4.0 Installer for Windows
# Run: powershell -ExecutionPolicy Bypass -File install.ps1

$version = "0.4.0"
$installDir = "$env:LOCALAPPDATA\nixe"
$binDir = "$installDir\bin"
$currentDir = Split-Path -Parent $MyInvocation.MyCommand.Path

Write-Host ""
Write-Host "  NIXE v$version Installer" -ForegroundColor Cyan
Write-Host "  Privacy-first systems language" -ForegroundColor Gray
Write-Host ""

# Create install directory
if (!(Test-Path $binDir)) {
    New-Item -ItemType Directory -Path $binDir -Force | Out-Null
}

# Copy binary
Write-Host "  [1/4] Copying nixe.exe..." -ForegroundColor White
Copy-Item "$currentDir\nixe.exe" "$binDir\nixe.exe" -Force
$size = [math]::Round((Get-Item "$binDir\nixe.exe").Length / 1MB, 1)
Write-Host "         $binDir\nixe.exe ($size MB)" -ForegroundColor Gray

# Copy stdlib
Write-Host "  [2/4] Installing stdlib..." -ForegroundColor White
$stdlibDir = "$installDir\stdlib"
if (Test-Path "$currentDir\stdlib") {
    if (Test-Path $stdlibDir) { Remove-Item $stdlibDir -Recurse -Force }
    Copy-Item "$currentDir\stdlib" $stdlibDir -Recurse
    $stdlibCount = (Get-ChildItem "$stdlibDir\*.nx" | Measure-Object).Count
    Write-Host "         $stdlibCount modules installed" -ForegroundColor Gray
}

# Copy docs
Write-Host "  [3/4] Installing docs..." -ForegroundColor White
$docsDir = "$installDir\docs"
if (Test-Path "$currentDir\docs") {
    if (Test-Path $docsDir) { Remove-Item $docsDir -Recurse -Force }
    Copy-Item "$currentDir\docs" $docsDir -Recurse
    $docCount = (Get-ChildItem "$docsDir\*.html" | Measure-Object).Count
    Write-Host "         $docCount documents installed" -ForegroundColor Gray
}

# Add to PATH if not already there
Write-Host "  [4/4] Configuring PATH..." -ForegroundColor White
$userPath = [Environment]::GetEnvironmentVariable("PATH", "User")
if ($userPath -notlike "*$binDir*") {
    [Environment]::SetEnvironmentVariable("PATH", "$binDir;$userPath", "User")
    Write-Host "         Added $binDir to PATH" -ForegroundColor Green
} else {
    Write-Host "         Already in PATH" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "  Nixe v$version installed successfully!" -ForegroundColor Green
Write-Host ""
Write-Host "  Binary:  $binDir\nixe.exe" -ForegroundColor Gray
Write-Host "  Stdlib:  $stdlibDir" -ForegroundColor Gray
Write-Host "  Docs:    $docsDir" -ForegroundColor Gray
Write-Host ""
Write-Host "  Open a NEW terminal, then run:" -ForegroundColor White
Write-Host "    nixe version              # Verify install" -ForegroundColor Cyan
Write-Host "    nixe run hello.nx         # Run a program" -ForegroundColor Cyan
Write-Host "    nixe browser install      # Install Chrome for browser automation" -ForegroundColor Cyan
Write-Host "    nixe send file.txt        # Send a file to someone" -ForegroundColor Cyan
Write-Host ""
