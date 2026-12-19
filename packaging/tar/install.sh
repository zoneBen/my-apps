#!/usr/bin/env bash
# AppHub generic tarball installer (Linux).
# Usage: sudo ./install.sh
set -euo pipefail

APP_NAME="apphub"
INSTALL_ROOT="/opt/apps/${APP_NAME}"
BIN_DIR="${INSTALL_ROOT}/bin"
CONFIG_DIR="${INSTALL_ROOT}/config"
DATA_DIR="${INSTALL_ROOT}/data"
LOG_DIR="${INSTALL_ROOT}/logs"
RUN_DIR="${INSTALL_ROOT}/run"
SERVICE_FILE="/etc/systemd/system/${APP_NAME}.service"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ "${EUID}" -ne 0 ]]; then
  echo "error: please run as root (sudo ./install.sh)" >&2
  exit 1
fi

if [[ ! -x "${SCRIPT_DIR}/bin/${APP_NAME}" ]]; then
  echo "error: binary not found at ${SCRIPT_DIR}/bin/${APP_NAME}" >&2
  exit 1
fi

# Basic architecture sanity check.
ARCH="$(uname -m)"
case "${ARCH}" in
  x86_64|aarch64|armv7l) ;;
  *) echo "warning: untested architecture ${ARCH}; continuing" >&2 ;;
esac

if ! id -u "${APP_NAME}" >/dev/null 2>&1; then
  useradd --system --home-dir "${INSTALL_ROOT}" --shell /usr/sbin/nologin "${APP_NAME}"
fi

install -d -m 0755 "${BIN_DIR}" "${CONFIG_DIR}"
install -d -m 0750 "${DATA_DIR}" "${DATA_DIR}/files" "${DATA_DIR}/uploads" "${DATA_DIR}/uploads/tmp" "${DATA_DIR}/backups" "${LOG_DIR}" "${RUN_DIR}"

if systemctl is-active --quiet "${APP_NAME}.service" 2>/dev/null; then
  systemctl stop "${APP_NAME}.service"
fi

install -m 0755 "${SCRIPT_DIR}/bin/${APP_NAME}" "${BIN_DIR}/${APP_NAME}"

if [[ ! -f "${CONFIG_DIR}/config.toml" ]]; then
  install -m 0640 "${SCRIPT_DIR}/config/config.toml.example" "${CONFIG_DIR}/config.toml"
  echo "installed example config: ${CONFIG_DIR}/config.toml"
else
  echo "keeping existing config: ${CONFIG_DIR}/config.toml"
fi

install -m 0644 "${SCRIPT_DIR}/systemd/${APP_NAME}.service" "${SERVICE_FILE}"
chown -R "${APP_NAME}:${APP_NAME}" "${INSTALL_ROOT}"

if command -v systemctl >/dev/null 2>&1 && [[ -d /run/systemd/system ]]; then
  systemctl daemon-reload
  systemctl enable --now "${APP_NAME}.service"
  echo "service enabled and started: ${APP_NAME}.service"
else
  echo "systemd not available; start manually:"
  echo "  ${BIN_DIR}/${APP_NAME} serve --config ${CONFIG_DIR}/config.toml"
fi

cat <<EOF

AppHub installed under ${INSTALL_ROOT}.

Next steps:
  1. Create the administrator account:
       sudo -u ${APP_NAME} ${BIN_DIR}/${APP_NAME} admin create --username admin \\
         --config ${CONFIG_DIR}/config.toml
  2. Open the web UI at http://<host>:8080/
EOF
