#!/usr/bin/env bash
# AppHub generic tarball uninstaller (Linux).
# Usage: sudo ./uninstall.sh [--purge] [--yes]
# By default configuration, data and logs are preserved.
set -euo pipefail

APP_NAME="apphub"
INSTALL_ROOT="/opt/apps/${APP_NAME}"
SERVICE_FILE="/etc/systemd/system/${APP_NAME}.service"
PURGE=0
ASSUME_YES=0

for arg in "$@"; do
  case "${arg}" in
    --purge) PURGE=1 ;;
    --yes) ASSUME_YES=1 ;;
    *) echo "unknown option: ${arg}" >&2; exit 2 ;;
  esac
done

if [[ "${EUID}" -ne 0 ]]; then
  echo "error: please run as root (sudo ./uninstall.sh)" >&2
  exit 1
fi

if [[ "${PURGE}" -eq 1 && "${ASSUME_YES}" -eq 0 ]]; then
  read -r -p "This will permanently delete ${INSTALL_ROOT} including data. Continue? [y/N] " reply
  case "${reply}" in
    y|Y|yes|YES) ;;
    *) echo "aborted"; exit 1 ;;
  esac
fi

if command -v systemctl >/dev/null 2>&1; then
  systemctl disable --now "${APP_NAME}.service" 2>/dev/null || true
fi
rm -f "${SERVICE_FILE}"
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload 2>/dev/null || true
fi

rm -f "${INSTALL_ROOT}/bin/${APP_NAME}"

if [[ "${PURGE}" -eq 1 ]]; then
  rm -rf "${INSTALL_ROOT}"
  userdel "${APP_NAME}" 2>/dev/null || true
  echo "AppHub removed completely."
else
  echo "AppHub binaries and service removed."
  echo "Preserved configuration, data and logs under ${INSTALL_ROOT}."
  echo "Re-run with --purge to remove them."
fi
