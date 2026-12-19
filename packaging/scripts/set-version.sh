#!/usr/bin/env bash
# Set the workspace package version in Cargo.toml (used by release builds).
# Usage: packaging/scripts/set-version.sh 1.2.3
set -euo pipefail

VERSION="${1:-}"
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "error: invalid SemVer version: $VERSION" >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CARGO_TOML="${ROOT_DIR}/Cargo.toml"

awk -v version="$VERSION" '
  BEGIN { in_pkg = 0; done = 0 }
  /^\[workspace\.package\]/ { in_pkg = 1 }
  /^\[/ && !/^\[workspace\.package\]/ { in_pkg = 0 }
  {
    if (!done && in_pkg && $0 ~ /^version[[:space:]]*=/) {
      print "version = \"" version "\""
      done = 1
    } else {
      print
    }
  }
  END {
    if (!done) {
      print "error: [workspace.package] version not found" > "/dev/stderr"
      exit 1
    }
  }
' "$CARGO_TOML" > "${CARGO_TOML}.tmp"
mv "${CARGO_TOML}.tmp" "$CARGO_TOML"
echo "workspace version set to ${VERSION}"
