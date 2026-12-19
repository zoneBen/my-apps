AppHub for Windows (x86_64, Windows 10+)
========================================

Layout
------
apphub.exe                    Main server binary (embedded web UI)
config.example.toml           Example configuration
README.txt                    This file

Default directories:
  %ProgramData%\apphub\config\config.toml   (copied from config.example.toml)
  %ProgramData%\apphub\data\                (database, uploaded files)
  %ProgramData%\apphub\logs\
  %ProgramData%\apphub\run\

Quick start (foreground console)
--------------------------------
  mkdir "%ProgramData%\apphub\config"
  copy config.example.toml "%ProgramData%\apphub\config\config.toml"
  apphub.exe serve --config "%ProgramData%\apphub\config\config.toml"
  apphub.exe version

Install as a Windows service (run from an elevated prompt)
-----------------------------------------------------------
  apphub.exe install-service --config "%ProgramData%\apphub\config\config.toml"
  sc.exe start AppHub
  sc.exe query AppHub

The service is registered as "AppHub" with automatic startup and restart on
failure (5s delay). Stop/remove it with:
  sc.exe stop AppHub
  apphub.exe uninstall-service
  apphub.exe uninstall-service --purge-data   # also removes %ProgramData%\apphub

First-time administrator setup
-------------------------------
  apphub.exe admin create --username admin
  set APPHUB_ADMIN_PASSWORD=...   # optional non-interactive password

Service logs are written to %ProgramData%\apphub\logs and are also visible in
the Windows Event Log (Application).

Firewall (optional, run as Administrator)
-----------------------------------------
  New-NetFirewallRule -DisplayName "AppHub" -Direction Inbound -LocalPort 8080 -Protocol TCP -Action Allow

For plain-HTTP LAN access set cookie_secure = false under [server] in the
config file, or place AppHub behind an HTTPS reverse proxy (recommended).
