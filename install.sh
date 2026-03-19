#!/bin/sh
set -e

REPO="nixe-lang/nixe"
INSTALL_DIR="${NIXE_INSTALL_DIR:-$HOME/.nixe/bin}"

# Detect OS and arch
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"

case "$OS" in
    linux)  PLATFORM="linux" ;;
    darwin) PLATFORM="macos" ;;
    *)      echo "Unsupported OS: $OS"; exit 1 ;;
esac

case "$ARCH" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *)             echo "Unsupported architecture: $ARCH"; exit 1 ;;
esac

# Use musl for Linux (static binary, runs everywhere)
if [ "$PLATFORM" = "linux" ]; then
    ARCHIVE="nixe-${PLATFORM}-${ARCH}-musl.tar.gz"
else
    ARCHIVE="nixe-${PLATFORM}-${ARCH}.tar.gz"
fi

# Get latest release URL
LATEST=$(curl -sL "https://api.github.com/repos/${REPO}/releases/latest" | grep "browser_download_url.*${ARCHIVE}" | cut -d '"' -f 4)

if [ -z "$LATEST" ]; then
    echo "Could not find release for ${ARCHIVE}"
    echo "Download manually from: https://github.com/${REPO}/releases"
    exit 1
fi

echo "Downloading Nixe for ${PLATFORM}/${ARCH}..."
mkdir -p "$INSTALL_DIR"
curl -sL "$LATEST" | tar xz -C "$INSTALL_DIR"

echo ""
echo "Nixe installed to: ${INSTALL_DIR}/nixe"
echo ""
echo "Add to PATH:"
echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
echo ""
echo "Or add to your shell profile:"
echo "  echo 'export PATH=\"${INSTALL_DIR}:\$PATH\"' >> ~/.bashrc"
echo ""
nixe_path="${INSTALL_DIR}/nixe"
if [ -x "$nixe_path" ]; then
    "$nixe_path" version
fi
