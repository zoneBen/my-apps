#!/bin/sh
# Package install smoke test executed inside a target distribution container.
# Usage: package-smoke.sh <deb|rpm> <arch> <package_version> <binary_version>
set -eu

PKG_TYPE="${1:?package type (deb|rpm) required}"
ARCH="${2:?architecture required}"
PKG_VERSION="${3:?package version required}"
BIN_VERSION="${4:?binary version required}"
LISTEN_ADDR="127.0.0.1:18080"

health_check() {
  i=0
  while [ "$i" -lt 40 ]; do
    if bash -c 'exec 3<>/dev/tcp/127.0.0.1/18080' 2>/dev/null; then
      response="$(bash -c 'exec 3<>/dev/tcp/127.0.0.1/18080 || exit 1; printf "GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n" >&3; cat <&3' 2>/dev/null || true)"
      case "$response" in
        *'"status":"ok"'*) return 0 ;;
      esac
    fi
    sleep 0.5
    i=$((i + 1))
  done
  return 1
}

run_binary_smoke() {
  version_output="$(/opt/apps/apphub/bin/apphub version)"
  echo "binary reports: ${version_output}"
  case "$version_output" in
    *"${BIN_VERSION}"*) ;;
    *) echo "error: unexpected version output: ${version_output}" >&2; exit 1 ;;
  esac

  TMPD="$(mktemp -d)"
  APPHUB__SERVER__LISTEN="$LISTEN_ADDR" \
  APPHUB__SERVER__COOKIE_SECURE=false \
  APPHUB__STORAGE__ROOT="${TMPD}/storage" \
  APPHUB__LOG__DIR="${TMPD}/logs" \
  /opt/apps/apphub/bin/apphub serve --data-dir "${TMPD}/data" >"${TMPD}/server.log" 2>&1 &
  PID=$!
  if health_check; then
    echo "healthz ok"
  else
    echo "error: service did not become healthy" >&2
    cat "${TMPD}/server.log" >&2 || true
    kill "$PID" 2>/dev/null || true
    exit 1
  fi
  kill "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
  rm -rf "$TMPD"
}

configured_files_exist() {
  test -x /opt/apps/apphub/bin/apphub
  test -f /opt/apps/apphub/config/config.toml
  test -d /opt/apps/apphub/data/files
  test -d /opt/apps/apphub/logs
}

if [ "$PKG_TYPE" = "deb" ]; then
  FILE="/dist/apphub_${PKG_VERSION}_${ARCH}.deb"
  test -f "$FILE"
  export DEBIAN_FRONTEND=noninteractive
  dpkg -i "$FILE" >/dev/null
  configured_files_exist
  test -f /lib/systemd/system/apphub.service
  run_binary_smoke

  dpkg -r apphub >/dev/null
  # Data and config are preserved on remove.
  test -f /opt/apps/apphub/config/config.toml
  test ! -e /lib/systemd/system/apphub.service
  dpkg --purge apphub >/dev/null
  test ! -e /opt/apps/apphub
elif [ "$PKG_TYPE" = "rpm" ]; then
  FILE="/dist/apphub-${PKG_VERSION}-1.${ARCH}.rpm"
  test -f "$FILE"
  rpm -ivh "$FILE" >/dev/null
  configured_files_exist
  test -f /usr/lib/systemd/system/apphub.service
  run_binary_smoke

  rpm -e apphub >/dev/null
  # Data and config are preserved on erase.
  test -f /opt/apps/apphub/config/config.toml
  test ! -e /usr/lib/systemd/system/apphub.service
else
  echo "unsupported package type: $PKG_TYPE" >&2
  exit 2
fi

echo "package smoke test passed (${PKG_TYPE} ${ARCH})"
