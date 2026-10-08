#!/bin/sh
# Tallow installer — SECURE build.
#
# Verifies the release archive before installing:
#   1. SHA-256 checksum against the published .sha256 sidecar.
#   2. Ed25519 signature (raw 64-byte .sig) against the pinned public key,
#      over the SHA-256 hex-string bytes of the archive (matches `tallow sign`).
#
# FAILS CLOSED: if the archive, checksum, signature, or pinned public key are
# missing, or any verification step fails, the installer REFUSES to install.
# It never installs a TLS-only unverified download.
#
# The release public key must be pinned OUT-OF-BAND. Provide it via:
#   export TALLOW_PUBKEY="<base64 of 32-byte ed25519 public key>"
# or drop the raw 32-byte key file at:
#   "${TALLOW_KEY_FILE:-$HOME/.tallow/tallow.pub}"
# A placeholder is embedded below; the maintainer MUST replace it with the real
# release key. Until a key is available, the installer will not install.

set -e

REPO="tallow-lang/tallow"
INSTALL_DIR="${TALLOW_INSTALL_DIR:-$HOME/.tallow/bin}"
KEY_FILE="${TALLOW_KEY_FILE:-$HOME/.tallow/tallow.pub}"
# Base64 of the 32-byte Ed25519 release public key. Replace with the real key.
PINNED_PUBKEY_B64="${TALLOW_PUBKEY:-REPLACE_WITH_BASE64_ED25519_PUBLIC_KEY}"

# ── helpers ──────────────────────────────────────────────────────────────
die() { echo "ERROR: $*" >&2; exit 1; }

verify_ed25519() {
    # $1 = archive path, $2 = sig path, $3 = pubkey file (raw 32 bytes)
    # The signature is over the SHA-256 hex-string BYTES of the archive.
    if command -v python3 >/dev/null 2>&1 && \
       python3 -c "import cryptography" >/dev/null 2>&1; then
        python3 - "$1" "$2" "$3" <<'PY'
import sys, hashlib
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from cryptography.exceptions import InvalidSignature
archive, sigfile, pubfile = sys.argv[1], sys.argv[2], sys.argv[3]
h = hashlib.sha256(open(archive,'rb').read()).hexdigest().encode('ascii')
sig = open(sigfile,'rb').read()
pub = Ed25519PublicKey.from_public_bytes(open(pubfile,'rb').read())
try:
    pub.verify(sig, h)
    print("signature: VALID")
except InvalidSignature:
    print("signature: INVALID", file=sys.stderr)
    sys.exit(1)
PY
    elif command -v openssl >/dev/null 2>&1; then
        # openssl ed25519: convert raw pubkey -> DER SPKI, then verify.
        tmpdir="$(mktemp -d)"
        trap 'rm -rf "$tmpdir"' EXIT
        # Build SPKI: 302a300506032b6570032100 || <32-byte key>
        ( printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; cat "$3" ) > "$tmpdir/pub.spki"
        # Recompute the exact signed message (sha256 hex-string bytes)
        sha=$(sha256sum "$1" | cut -d' ' -f1)
        printf '%s' "$sha" > "$tmpdir/msg"
        if openssl pkeyutl -verify -pubin -inkey "$tmpdir/pub.spki" \
            -sigfile "$2" -rawin -in "$tmpdir/msg" 2>"$tmpdir/err"; then
            echo "signature: VALID"
        else
            cat "$tmpdir/err" >&2
            return 1
        fi
    else
        die "cannot verify Ed25519 signature: need python3+cryptography or openssl. Refusing to install unverified archive."
    fi
}

# ── resolve public key ───────────────────────────────────────────────────
pubfile="$KEY_FILE"
if [ ! -f "$pubfile" ]; then
    if [ "$PINNED_PUBKEY_B64" = "REPLACE_WITH_BASE64_ED25519_PUBLIC_KEY" ] || [ -z "$PINNED_PUBKEY_B64" ]; then
        die "no release public key configured. Set TALLOW_PUBKEY or ${KEY_FILE}. Refusing to install unverified archive."
    fi
    mkdir -p "$(dirname "$pubfile")"
    echo "$PINNED_PUBKEY_B64" | base64 -d > "$pubfile" 2>/dev/null || \
        die "TALLOW_PUBKEY is not valid base64 (expected base64 of a 32-byte ed25519 public key)."
fi
[ "$(wc -c < "$pubfile")" -eq 32 ] || die "public key must be exactly 32 bytes (got $(wc -c < "$pubfile"))."

# ── detect OS / arch ─────────────────────────────────────────────────────
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$OS" in
    linux)  PLATFORM="linux" ;;
    darwin) PLATFORM="macos" ;;
    *)      die "unsupported OS: $OS" ;;
esac
case "$ARCH" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *) die "unsupported architecture: $ARCH" ;;
esac

if [ "$PLATFORM" = "linux" ]; then
    ARCHIVE="tallow-${PLATFORM}-${ARCH}-musl.tar.gz"
else
    ARCHIVE="tallow-${PLATFORM}-${ARCH}.tar.gz"
fi

LATEST=$(curl -sL "https://api.github.com/repos/${REPO}/releases/latest" | grep "browser_download_url.*${ARCHIVE}" | cut -d '"' -f 4)
[ -n "$LATEST" ] || die "could not find release for ${ARCHIVE}"

# ── download archive + sidecars ──────────────────────────────────────────
echo "Downloading Tallow for ${PLATFORM}/${ARCH}..."
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

curl -sL -o "$TMP/${ARCHIVE}" "$LATEST" || die "download failed: ${ARCHIVE}"
# Ed25519 installer signature (`.tallow.sig`) — produced in CI from the
# TALLOW_SIGN_KEY secret. This is what installers verify (over the sha256 hex
# string), matching `tallow sign`. Also pull the Sigstore `.sig` + `.sha256`.
curl -sL -o "$TMP/${ARCHIVE}.tallow.sig" "$LATEST.tallow.sig" || \
    die "signature download failed (release not signed? missing .tallow.sig)"
curl -sL -o "$TMP/${ARCHIVE}.sha256" "$LATEST.sha256" || \
    die "checksum download failed (release not signed?)"

# ── verify checksum ──────────────────────────────────────────────────────
echo "Verifying SHA-256 checksum..."
( cd "$TMP" && sha256sum -c "${ARCHIVE}.sha256" ) || \
    die "checksum MISMATCH — archive is corrupt or tampered. Refusing to install."

# ── verify Ed25519 signature ─────────────────────────────────────────────
echo "Verifying Ed25519 signature against pinned public key..."
verify_ed25519 "$TMP/${ARCHIVE}" "$TMP/${ARCHIVE}.tallow.sig" "$pubfile" || \
    die "signature INVALID — archive was not produced by the pinned maintainer key. Refusing to install."

# ── install ──────────────────────────────────────────────────────────────
mkdir -p "$INSTALL_DIR"
tar xz -C "$INSTALL_DIR" -f "$TMP/${ARCHIVE}"

echo ""
echo "Tallow installed to: ${INSTALL_DIR}/tallow"
echo "Verified: sha256 checksum + Ed25519 signature (pinned public key)."
echo ""
echo "Add to PATH:"
echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
echo ""
echo "Or add to your shell profile:"
echo "  echo 'export PATH=\"${INSTALL_DIR}:\$PATH\"' >> ~/.bashrc"
echo ""
tallow_path="${INSTALL_DIR}/tallow"
if [ -x "$tallow_path" ]; then
    "$tallow_path" version
fi
