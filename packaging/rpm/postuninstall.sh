#!/bin/sh
# $1 is the number of package versions remaining after this action (0 on erase).
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
if [ "${1:-0}" -gt 0 ] 2>/dev/null; then
  if [ -d /run/systemd/system ]; then
    systemctl try-restart apphub.service >/dev/null 2>&1 || true
  fi
fi
# Configuration, data and logs under /opt/apps/apphub are preserved on erase.
exit 0
