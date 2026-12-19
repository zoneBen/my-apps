#!/bin/sh
APP="apphub"
ROOT="/opt/apps/${APP}"

install -d -m 0755 "$ROOT" "$ROOT/bin" "$ROOT/config"
install -d -m 0750 "$ROOT/data" "$ROOT/data/files" "$ROOT/data/uploads" \
  "$ROOT/data/uploads/tmp" "$ROOT/data/backups" "$ROOT/logs" "$ROOT/run"

if [ ! -f "$ROOT/config/config.toml" ] && [ -f "$ROOT/config/config.toml.example" ]; then
  install -m 0640 "$ROOT/config/config.toml.example" "$ROOT/config/config.toml"
fi

chown -R "$APP:$APP" "$ROOT" || true

if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
  systemctl enable "${APP}.service" >/dev/null 2>&1 || true
  systemctl restart "${APP}.service" >/dev/null 2>&1 \
    || systemctl start "${APP}.service" >/dev/null 2>&1 || true
fi
exit 0
