#!/bin/sh
# $1 is the number of package versions remaining after this action (0 on erase).
if [ "${1:-0}" -eq 0 ] 2>/dev/null; then
  if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    systemctl stop apphub.service >/dev/null 2>&1 || true
    systemctl disable apphub.service >/dev/null 2>&1 || true
  fi
fi
exit 0
