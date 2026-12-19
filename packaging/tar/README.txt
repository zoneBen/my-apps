AppHub – Linux generic tarball
==============================

Install (as root):
  sudo ./install.sh

What install.sh does:
  - Creates the system user/group `apphub` (if missing).
  - Installs the binary to /opt/apps/apphub/bin/apphub and the systemd unit
    to /etc/systemd/system/apphub.service.
  - Creates /opt/apps/apphub/{config,data,logs,run}; copies the example
    config to config/config.toml only if it does not exist yet.
  - Enables and starts apphub.service when systemd is available.

After installation create the administrator account:
  sudo -u apphub /opt/apps/apphub/bin/apphub admin create --username admin \
    --config /opt/apps/apphub/config/config.toml

Open http://<host>:8080/ (admin console at /admin).

Uninstall:
  sudo ./uninstall.sh            # keeps config, data and logs
  sudo ./uninstall.sh --purge    # removes everything under /opt/apps/apphub

Note: if the web UI is accessed over plain HTTP on a LAN, set
`cookie_secure = false` under [server] in /opt/apps/apphub/config/config.toml
or serve AppHub behind an HTTPS reverse proxy.
