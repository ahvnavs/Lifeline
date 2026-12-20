#!/usr/bin/env sh
# Safe user-local installer for Lifeline (Linux / macOS).
# Does NOT require sudo and does NOT modify shell startup files.
set -eu

REPO="ahvnavs/Lifeline"
INSTALL_DIR="${LIFELINE_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${LIFELINE_VERSION:-}"

if [ -z "$VERSION" ]; then
  echo "Usage: LIFELINE_VERSION=v0.1.0 sh install.sh" >&2
  echo "       (Public release tag must exist on github.com/$REPO/releases.)" >&2
  exit 1
fi

case "$VERSION" in
  v[0-9]*.[0-9]*.[0-9]*) ;;
  *)
    echo "Error: invalid version '$VERSION' (expected format vX.Y.Z)" >&2
    exit 1
    ;;
esac

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS-$ARCH" in
  Linux-x86_64)   ARCHIVE="lifeline-linux-x86_64.tar.gz" ;;
  Darwin-arm64)   ARCHIVE="lifeline-macos-aarch64.tar.gz" ;;
  Darwin-x86_64)  ARCHIVE="lifeline-macos-x86_64.tar.gz" ;;
  *)
    echo "Error: unsupported platform $OS-$ARCH" >&2
    exit 1
    ;;
esac

URL="https://github.com/$REPO/releases/download/$VERSION/$ARCHIVE"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading $ARCHIVE ($VERSION)..."
curl --fail --silent --show-error --location --max-time 60 -o "$TMP_DIR/$ARCHIVE" "$URL"
curl --fail --silent --show-error --location --max-time 30 -o "$TMP_DIR/$ARCHIVE.sha256" "$URL.sha256"

echo "Verifying SHA-256 checksum..."
(
  cd "$TMP_DIR"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c "$ARCHIVE.sha256"
  else
    shasum -a 256 -c "$ARCHIVE.sha256"
  fi
)

tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR" lifeline
mkdir -p "$INSTALL_DIR"
mv "$TMP_DIR/lifeline" "$INSTALL_DIR/lifeline.new"
chmod 755 "$INSTALL_DIR/lifeline.new"
mv "$TMP_DIR/lifeline.new" "$INSTALL_DIR/lifeline" 2>/dev/null || mv "$INSTALL_DIR/lifeline.new" "$INSTALL_DIR/lifeline"

echo "Installed lifeline to $INSTALL_DIR/lifeline"
echo "If not on PATH, add: export PATH=\"$INSTALL_DIR:\$PATH\""
