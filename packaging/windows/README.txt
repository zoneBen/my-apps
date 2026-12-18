AppHub for Windows (x86_64, Windows 10+)
========================================

Layout
------
apphub.exe                    Main server binary (embedded web UI)
config.example.toml           Example configuration
README.txt                    This file

Default data directories (created on first run, when config paths are empty):
  %ProgramData%\apphub\config\config.toml
  %ProgramData%\apphub\data\
  %ProgramData%\apphub\logs\
  %ProgramData%\apphub\run\

Quick start (foreground console)
--------------------------------
  apphub.exe serve --config "%ProgramData%\apphub\config\config.toml"
  apphub.exe version

Install as a Windows service (run as Administrator)
---------------------------------------------------
  copy config.example.toml "%ProgramData%\apphub\config\config.toml"
  apphub.exe install-service --config "%ProgramData%\apphub\config\config.toml"
  apphub.exe uninstall-service

First-time administrator setup (M1+)
------------------------------------
  apphub.exe admin create --username admin

Firewall (optional, run as Administrator)
-----------------------------------------
  New-NetFirewallRule -DisplayName "AppHub" -Direction Inbound -LocalPort 8080 -Protocol TCP -Action Allow

Note: This is the M0 skeleton build. Administrator auth, product management,
uploads and other milestones are tracked in docs/10-roadmap.md.
