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

echo "$VERSION" | grep -Eq '^v[0-9]+[.][0-9]+[.][0-9]+$' || exit 1
case "$VERSION" in *[!v0-9.]*) exit 1;; esac
case "$INSTALL_DIR" in /*) ;; *) exit 1;; esac

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS-$ARCH" in
  Linux-x86_64)   ARCHIVE="lifeline-linux-x86_64.tar.gz" ;;
  Darwin-arm64)   ARCHIVE="lifeline-macos-aarch64.tar.gz" ;;

  *)
    echo "Error: unsupported platform $OS-$ARCH" >&2
    exit 1
    ;;
esac

URL="https://github.com/$REPO/releases/download/$VERSION/$ARCHIVE"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading $ARCHIVE ($VERSION)..."
curl --proto '=https' --proto-redir '=https' --fail --silent --show-error --location --max-time 60 -o "$TMP_DIR/$ARCHIVE" "$URL"
curl --proto '=https' --proto-redir '=https' --fail --silent --show-error --location --max-time 30 -o "$TMP_DIR/$ARCHIVE.sha256" "$URL.sha256"

echo "Verifying SHA-256 checksum..."
(
  cd "$TMP_DIR"
  if command -v sha256sum >/dev/null 2>&1; then
    hash=$(sha256sum "$ARCHIVE")
  else
    hash=$(shasum -a 256 "$ARCHIVE")
  fi
  test "$hash" = "$(cat "$ARCHIVE.sha256")" || { echo "Checksum mismatch" >&2; exit 1; }
)
mkdir -p "$INSTALL_DIR"
stage=$(mktemp -d "$INSTALL_DIR/.lifeline.XXXXXXXX")
trap 'rm -rf "$TMP_DIR" "$stage"' EXIT
listing=$(tar -tvzf "$TMP_DIR/$ARCHIVE" lifeline)
test "$(printf '%s\n' "$listing" | wc -l)" -eq 1
case "$listing" in -*) ;; *) echo "Expected a regular executable" >&2; exit 1;; esac
tar -xOzf "$TMP_DIR/$ARCHIVE" lifeline > "$stage/lifeline"
test -s "$stage/lifeline"
chmod 755 "$stage/lifeline"
test ! -d "$INSTALL_DIR/lifeline"
ln "$stage/lifeline" "$INSTALL_DIR/lifeline"

echo "Installed lifeline to $INSTALL_DIR/lifeline"
echo "If not on PATH, add: export PATH=\"$INSTALL_DIR:\$PATH\""
