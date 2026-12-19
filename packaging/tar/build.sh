#!/usr/bin/env bash
# Build a self-contained Linux tarball with install/uninstall scripts.
# Usage: packaging/tar/build.sh <version> <arch> <binary-path> <output-dir>
set -euo pipefail

VERSION="${1:?version required}"
ARCH="${2:?architecture required}"
BINARY="${3:?binary path required}"
OUT_DIR="${4:?output directory required}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ ! -f "$BINARY" ]]; then
  echo "error: binary not found: $BINARY" >&2
  exit 1
fi

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

NAME="apphub-${VERSION}-linux-${ARCH}"
PKG_DIR="${STAGE_DIR}/${NAME}"
mkdir -p "${PKG_DIR}/bin" "${PKG_DIR}/config" "${PKG_DIR}/systemd"

install -m 0755 "$BINARY" "${PKG_DIR}/bin/apphub"
install -m 0644 "${ROOT_DIR}/packaging/config/config.toml.example" "${PKG_DIR}/config/config.toml.example"
install -m 0644 "${ROOT_DIR}/packaging/systemd/apphub.service" "${PKG_DIR}/systemd/apphub.service"
install -m 0755 "${ROOT_DIR}/packaging/tar/install.sh" "${PKG_DIR}/install.sh"
install -m 0755 "${ROOT_DIR}/packaging/tar/uninstall.sh" "${PKG_DIR}/uninstall.sh"
install -m 0644 "${ROOT_DIR}/packaging/tar/README.txt" "${PKG_DIR}/README.txt"

mkdir -p "$OUT_DIR"
tar -C "$STAGE_DIR" -czf "${OUT_DIR}/${NAME}.tar.gz" "${NAME}"
echo "built ${OUT_DIR}/${NAME}.tar.gz"
