#!/bin/sh
if ! getent group apphub >/dev/null 2>&1; then
  groupadd --system apphub >/dev/null 2>&1 || true
fi
if ! getent passwd apphub >/dev/null 2>&1; then
  useradd --system --gid apphub --home-dir /opt/apps/apphub \
    --shell /sbin/nologin apphub >/dev/null 2>&1 || true
fi
exit 0
