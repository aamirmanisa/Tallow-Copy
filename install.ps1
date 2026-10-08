# Tallow installer for Windows — SECURE build.
#
# Verifies the release archive before installing:
#   1. SHA-256 checksum against the published .sha256 sidecar.
#   2. Ed25519 signature (raw 64-byte .sig) against the pinned public key,
#      over the SHA-256 hex-string bytes of the archive (matches `tallow sign`).
#
# FAILS CLOSED: missing archive/checksum/signature/key, or any failed
# verification step, stops the install. It never installs a TLS-only download.
#
# Release public key (32 raw bytes) must be pinned OUT-OF-BAND. Provide via:
#   $env:TALLOW_PUBKEY_B64 = "<base64 of 32-byte ed25519 public key>"
# or drop the raw key file at $env:TALLOW_KEY_FILE (default
# "$env:USERPROFILE\.tallow\tallow.pub"). Replace the placeholder below with
# the real release key.

$ErrorActionPreference = "Stop"

# ── Ed25519 signature verification helper ───────────────────────────────
# Tries .NET's native Ed25519 (PowerShell 7.5+ / .NET 8+); falls back to
# python3 + cryptography. Fails closed if neither is available.
function Verify-Ed25519 {
    param(
        [byte[]]$Message,
        [byte[]]$Signature,
        [byte[]]$PublicKey
    )
    # .NET 8+ exposes Ed25519 via OpenSsl (Unix) / CNG (Windows).
    $dotnetOk = $false
    try {
        if ([System.Security.Cryptography.Ed25519] -ne $null) {
            $alg = [System.Security.Cryptography.Ed25519]::new()
            $dotnetOk = $alg.VerifyData($Message, $Signature, $PublicKey)
        }
    } catch {
        $dotnetOk = $false
    }
    if ($dotnetOk) { return $true }

    # Fall back to python3 + cryptography (same verifier as install.sh).
    $py = Get-Command python3 -ErrorAction SilentlyContinue
    if (-not $py) { throw "cannot verify Ed25519 signature: no .NET Ed25519 and no python3. Refusing to install unverified archive." }
    $pubB64 = [Convert]::ToBase64String($PublicKey)
    $sigB64 = [Convert]::ToBase64String($Signature)
    $msgB64 = [Convert]::ToBase64String($Message)
    $script = @"
import base64, sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from cryptography.exceptions import InvalidSignature
pub = Ed25519PublicKey.from_public_bytes(base64.b64decode('$pubB64'))
try:
    pub.verify(base64.b64decode('$sigB64'), base64.b64decode('$msgB64'))
except InvalidSignature:
    sys.exit(1)
"@
    $tmpPy = Join-Path $env:TEMP ("tallow-verify-" + [guid]::NewGuid().ToString("N") + ".py")
    [System.IO.File]::WriteAllText($tmpPy, $script)
    try {
        & python3 $tmpPy
        if ($LASTEXITCODE -eq 0) { return $true }
        return $false
    } finally {
        Remove-Item $tmpPy -Force -ErrorAction SilentlyContinue
    }
}

$repo = "tallow-lang/tallow"
$installDir = if ($env:TALLOW_INSTALL_DIR) { $env:TALLOW_INSTALL_DIR } else { "$env:USERPROFILE\.tallow\bin" }
$keyFile = if ($env:TALLOW_KEY_FILE) { $env:TALLOW_KEY_FILE } else { "$env:USERPROFILE\.tallow\tallow.pub" }
$pinnedB64 = if ($env:TALLOW_PUBKEY_B64) { $env:TALLOW_PUBKEY_B64 } else { "REPLACE_WITH_BASE64_ED25519_PUBLIC_KEY" }
$archive = "tallow-windows-x86_64.zip"

# ── resolve public key (fail closed) ────────────────────────────────────
$pubBytes = $null
if (Test-Path $keyFile) {
    $pubBytes = [System.IO.File]::ReadAllBytes($keyFile)
} elseif ($pinnedB64 -ne "REPLACE_WITH_BASE64_ED25519_PUBLIC_KEY" -and $pinnedB64) {
    try {
        $pubBytes = [Convert]::FromBase64String($pinnedB64)
    } catch {
        Write-Error "TALLOW_PUBKEY_B64 is not valid base64."
        exit 1
    }
} else {
    Write-Error "No release public key configured. Set TALLOW_PUBKEY_B64 or place the raw key at $keyFile. Refusing to install unverified archive."
    exit 1
}
if ($pubBytes.Length -ne 32) {
    Write-Error "Public key must be exactly 32 bytes (got $($pubBytes.Length))."
    exit 1
}

# ── resolve release URL ─────────────────────────────────────────────────
$latest = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").assets |
    Where-Object { $_.name -eq $archive } |
    Select-Object -First 1 -ExpandProperty browser_download_url
if (-not $latest) {
    Write-Host "Could not find release. Download from: https://github.com/$repo/releases"
    exit 1
}

# ── download archive + sidecars ─────────────────────────────────────────
Write-Host "Downloading Tallow for Windows..."
$tmpDir = Join-Path $env:TEMP ("tallow-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
try {
    $tmpZip = Join-Path $tmpDir $archive
    Invoke-WebRequest -Uri $latest -OutFile $tmpZip
    # Ed25519 installer signature (`.tallow.sig`) — produced in CI from the
    # TALLOW_SIGN_KEY secret; installers verify it over the sha256 hex string.
    Invoke-WebRequest -Uri "$latest.tallow.sig" -OutFile (Join-Path $tmpDir "$archive.tallow.sig")
    Invoke-WebRequest -Uri "$latest.sha256" -OutFile (Join-Path $tmpDir "$archive.sha256")

    # ── verify checksum ─────────────────────────────────────────────────
    Write-Host "Verifying SHA-256 checksum..."
    $actualHash = (Get-FileHash -Path $tmpZip -Algorithm SHA256).Hash.ToLowerInvariant()
    $expectedHash = (Get-Content (Join-Path $tmpDir "$archive.sha256")).Trim().Split(' ')[0].ToLowerInvariant()
    if ($actualHash -ne $expectedHash) {
        Write-Error "Checksum MISMATCH (expected $expectedHash, got $actualHash). Archive corrupt or tampered. Refusing to install."
        exit 1
    }

    # ── verify Ed25519 signature ────────────────────────────────────────
    Write-Host "Verifying Ed25519 signature against pinned public key..."
    $sigBytes = [System.IO.File]::ReadAllBytes((Join-Path $tmpDir "$archive.tallow.sig"))
    $stream = [System.IO.File]::OpenRead($tmpZip)
    try {
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $hashBytes = $sha.ComputeHash($stream)
        $signedMsg = [System.Text.Encoding]::ASCII.GetBytes(([BitConverter]::ToString($hashBytes).Replace("-", "")).ToLowerInvariant())
    } finally {
        $stream.Dispose()
    }
    if (-not (Verify-Ed25519 -Message $signedMsg -Signature $sigBytes -PublicKey $pubBytes)) {
        Write-Error "Signature INVALID — archive not produced by the pinned maintainer key. Refusing to install."
        exit 1
    }
    Write-Host "signature: VALID"

    # ── install ─────────────────────────────────────────────────────────
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    Expand-Archive -Path $tmpZip -DestinationPath $installDir -Force
} finally {
    Remove-Item $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host ""
Write-Host "Tallow installed to: $installDir\tallow.exe"
Write-Host "Verified: sha256 checksum + Ed25519 signature (pinned public key)."
Write-Host ""
Write-Host "Add to PATH:"
Write-Host "  [System.Environment]::SetEnvironmentVariable('Path', `"$installDir;`" + [System.Environment]::GetEnvironmentVariable('Path', 'User'), 'User')"
Write-Host ""

$tallowPath = Join-Path $installDir "tallow.exe"
if (Test-Path $tallowPath) { & $tallowPath version }
