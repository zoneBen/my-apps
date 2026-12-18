# 06 部署与打包规范

## 1. 目录规范

### 1.1 Linux（所有安装形态统一）

```text
/opt/apps/apphub/
├── bin/
│   └── apphub                    # 单个二进制（内嵌前端资源）
├── config/
│   ├── config.toml               # 主配置（安装时从示例生成，升级不覆盖）
│   └── apphub.env                # 可选 EnvironmentFile（KEY=VALUE），用于覆盖敏感/环境配置
├── data/
│   ├── apphub.db                 # SQLite 数据库（使用 PostgreSQL 时无此文件）
│   ├── files/                    # 制品与媒体文件（按 UUID 前 4 位分片）
│   ├── uploads/tmp/              # 分片上传临时目录
│   └── backups/                  # 迁移前/手动备份
├── logs/                         # 按天滚动日志
└── run/                          # 运行时文件（PID 等）
```

- 运行用户：系统用户 `apphub`，系统组 `apphub`（`useradd --system --home-dir /opt/apps/apphub --shell /usr/sbin/nologin apphub`）。
- 权限：`/opt/apps/apphub` 及其子目录 `apphub:apphub`；`data/`、`logs/`、`run/` 为 `0750`；`config/config.toml` 为 `0640`；二进制 `0755`。
- 所有默认路径均可通过配置项覆盖（适配自定义挂载盘），但**默认值必须落在 `/opt/apps/apphub/` 下**。
- 服务单元：`/etc/systemd/system/apphub.service`。

### 1.2 Windows

```text
%ProgramData%\apphub\
├── config\config.toml
├── data\apphub.db
├── data\files\
├── data\uploads\tmp\
├── logs\
└── run\
```

- 程序 `apphub.exe` 放在安装目录（如 `C:\Program Files\AppHub\apphub.exe`），数据/日志/配置默认位于 `%ProgramData%\apphub\`。
- 服务通过 `apphub.exe install-service --exe-path <path> --config <path>` 注册，默认以 `LocalSystem` 运行、开机自启、失败自动重启（失败 5 秒后重启，最多 3 次后每天重置计数）；也可在服务管理器中改用专用账号，并授予其对 `%ProgramData%\apphub` 的读写权限。

## 2. 配置

### 2.1 优先级

**内置默认值 < `config.toml` < 环境变量**，环境变量前缀 `APPHUB__`，嵌套用双下划线：

```text
APPHUB__SERVER__LISTEN=0.0.0.0:8080
APPHUB__DATABASE__URL=postgres://apphub:secret@127.0.0.1:5432/apphub
APPHUB__LOG__LEVEL=debug
```

- `--config <path>` 指定配置文件；`--data-dir <path>` 仅覆盖数据目录（便于测试/便携运行）；配置内可用相对路径，相对于配置文件所在目录解析。
- 未显式指定时，按平台默认目录查找 `config/config.toml`。
- 为避免安装包内写死平台路径：`database.url` 留空且 `driver = "sqlite"` 时，程序自动使用 `<数据目录>/apphub.db`；`storage.root` 留空时自动使用 `<数据目录>`；`log.dir` 留空时使用平台默认日志目录。示例配置中给出 Linux 路径供参考，Windows 包内示例使用 `%ProgramData%\apphub` 对应路径。
- 敏感配置（数据库密码、`server.cookie_secure` 等）优先放环境/`apphub.env`，文件权限 `0640`。

### 2.2 配置示例

```toml
[server]
listen = "0.0.0.0:8080"
public_base_url = "https://apps.example.com"   # 生成下载/升级链接用；为空则返回相对路径
cookie_secure = true                            # 纯 HTTP 内网测试可设为 false
trusted_proxies = []                            # 可信反代 IP/CIDR，仅在此时信任 X-Forwarded-For
max_body_bytes = 1048576                        # 普通 JSON 请求体上限（分片上传单独控制）

[database]
driver = "sqlite"                               # sqlite | postgres
url = "sqlite:///opt/apps/apphub/data/apphub.db?mode=rwc"
max_connections = 8
auto_migrate = true

[storage]
driver = "local"                                # 预留 s3
root = "/opt/apps/apphub/data"

[auth]
session_ttl_hours = 168                         # 绝对过期 7 天
session_idle_hours = 12
argon2_memory_kib = 19456
argon2_iterations = 2
argon2_parallelism = 1

[client]
online_window_sec = 300
heartbeat_interval_sec = 60
min_heartbeat_interval_sec = 30
max_heartbeat_interval_sec = 3600

[upload]
chunk_size_bytes = 8388608                      # 8 MiB
max_size_bytes = 4294967296                     # 4 GiB
multipart_max_bytes = 268435456                 # Open API 一次性上传上限 256 MiB
session_ttl_hours = 24

[log]
level = "info"                                  # trace|debug|info|warn|error
format = "text"                                 # text|json
dir = "/opt/apps/apphub/logs"
retention_days = 14
```

未列出的限流阈值、后台任务周期等使用代码内默认值并可扩展为配置项；系统展示类参数（站点名、热度权重）在后台 `settings` 中维护，不写配置文件。

## 3. systemd 服务

`/etc/systemd/system/apphub.service`（需兼容 systemd 219 / CentOS 7 与 systemd 237 / Ubuntu 18.04，只使用旧版本支持的指令）：

```ini
[Unit]
Description=AppHub asset management service
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=apphub
Group=apphub
WorkingDirectory=/opt/apps/apphub
ExecStart=/opt/apps/apphub/bin/apphub serve --config /opt/apps/apphub/config/config.toml
Restart=on-failure
RestartSec=3
TimeoutStopSec=20
KillSignal=SIGTERM
LimitNOFILE=65535
Environment=RUST_LOG=info
EnvironmentFile=-/opt/apps/apphub/config/apphub.env
NoNewPrivileges=true
ProtectSystem=full
ProtectHome=true
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

说明：
- `ProtectSystem=full` 只读化 `/usr`、`/boot`、`/etc`，不影响 `/opt/apps/apphub` 下的数据/日志写入；不使用 `ReadWritePaths`、`ProtectClock` 等较新指令，避免 CentOS 7 不支持。
- 进程收到 `SIGTERM` 后优雅停机：停止接收新请求、等待在途请求（最长 15 秒）、flush 指标/浏览计数、关闭连接；`TimeoutStopSec=20` 留余量。
- 日志同时输出到 stdout（journald）与 `logs/` 下的按天滚动文件；若不需要 journald 可在 unit 加 `StandardOutput=null`（不推荐，默认保留）。
- 开机自启：安装脚本执行 `systemctl daemon-reload && systemctl enable --now apphub.service`；在无 systemd 的容器/构建环境中跳过并提示手动启动。

## 4. 打包矩阵与命名

| 产物 | 发行版/系统 | 架构 | 命名示例 | 构建工具 |
|---|---|---|---|---|
| deb | Ubuntu 18.04+ | amd64（x86_64） | `apphub_1.0.0_amd64.deb` | `cargo-deb` |
| deb | Ubuntu 18.04+ | arm64（aarch64） | `apphub_1.0.0_arm64.deb` | `cargo-deb` |
| deb | Ubuntu 18.04+ | armhf（armv7） | `apphub_1.0.0_armhf.deb` | `cargo-deb` |
| rpm | CentOS 7+ | x86_64 | `apphub-1.0.0-1.x86_64.rpm` | `cargo-generate-rpm` |
| rpm | CentOS 7+ | aarch64 | `apphub-1.0.0-1.aarch64.rpm` | `cargo-generate-rpm` |
| tar.gz | Linux 通用（glibc 2.17+） | x86_64、aarch64 | `apphub-1.0.0-linux-x86_64.tar.gz` | 脚本打包 |
| zip（内含 exe） | Windows 10+ | x86_64 | `apphub-1.0.0-windows-x86_64.zip` | `cargo build` + `zip` |
| 校验 | — | — | `SHA256SUMS` | `sha256sum` |

说明：
- 需求中的“x86”按主流 64 位 `x86_64/amd64` 交付；32 位 x86（i386/i686）不在首期范围。armv7 仅交付 deb（按初步设计要求），不构建 armv7 rpm 与 Windows 32 位。
- 版本号来自 Git Tag `v<semver>`（去掉前缀 `v`）。预发布版本（如 `1.0.0-beta.1`）：deb/rpm 包版本转换为 `1.0.0~beta.1`（保证排序低于正式版且符合两包管理器规则）；文件命名保留原 SemVer。
- Release 版本（rpm Release、deb Revision）固定从 `1` 开始。

## 5. 构建策略与兼容性

### 5.1 最低 glibc 基线

- Ubuntu 18.04：glibc 2.27；CentOS 7：glibc 2.17。glibc 向后兼容（旧版本编译的程序可运行在更新的 glibc 上），因此统一按各架构需要的**最低基线**构建：
  - x86_64 / aarch64：glibc **2.17**（同时满足 CentOS 7 与 Ubuntu 18.04+）；
  - armv7（armhf）：glibc **2.27**（Ubuntu 18.04 armhf）。
- 使用 `cargo-zigbuild` + `zig` 交叉编译指定 glibc 目标，无需维护老旧的构建容器：

```bash
# 以 x86_64 为例
cargo zigbuild --release -p apphub-server --target x86_64-unknown-linux-gnu.2.17
cargo zigbuild --release -p apphub-server --target aarch64-unknown-linux-gnu.2.17
cargo zigbuild --release -p apphub-server --target armv7-unknown-linux-gnueabihf.2.27
```

- 依赖约束：
  - 启用 `rustls`（`ring` 或 `aws-lc-rs` 需评估 armv7 交叉编译可行性；优先 `ring`），禁用 `native-tls`/OpenSSL；
  - SQLite 使用 `libsqlite3-sys` 的 `bundled` 特性静态编入；
  - 其他 C 依赖尽量为纯 Rust 或静态链接；构建后在目标系统执行 `ldd apphub` 确认仅依赖 glibc 基础库（`libc`、`libm`、`libdl`、`libpthread`、`librt`、`ld-linux`）。
- Rust 工具链版本固定（`rust-toolchain.toml`）并在 CI 中使用；Rust 稳定版支持的最低 glibc 为 2.17，如未来工具链提高基线，需重新评估并在发布说明中注明。
- 内核/系统调用：目标为 CentOS 7（内核 3.10）与 Ubuntu 18.04（内核 4.15）；CI 中在对应容器/QEMU 下执行 `apphub version`、启动 `serve`、调用 `/healthz` 做真实冒烟测试。

### 5.2 构建命令（本地可复现）

```bash
# 0) 前端构建（产物嵌入二进制）
pnpm --dir web install --frozen-lockfile
pnpm --dir web build

# 1) Linux 二进制（cargo-zigbuild）
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu armv7-unknown-linux-gnueabihf
cargo zigbuild --release -p apphub-server --target x86_64-unknown-linux-gnu.2.17
cargo zigbuild --release -p apphub-server --target aarch64-unknown-linux-gnu.2.17
cargo zigbuild --release -p apphub-server --target armv7-unknown-linux-gnueabihf.2.27

# 2) deb（每个目标分别打包；--no-build 复用上一步产物）
# cargo-deb 依据目标三元组映射 Debian 架构：x86_64→amd64、aarch64→arm64、armv7→armhf
cargo deb --no-build --target x86_64-unknown-linux-gnu --output target/dist
cargo deb --no-build --target aarch64-unknown-linux-gnu --output target/dist
cargo deb --no-build --target armv7-unknown-linux-gnueabihf --output target/dist

# 3) rpm
cargo generate-rpm --target x86_64-unknown-linux-gnu --output target/dist

# 4) tar.gz：packaging/tar 下脚本复制对应二进制、示例配置、systemd 单元与安装/卸载脚本后打包

# 5) Windows
cargo build --release -p apphub-server --target x86_64-pc-windows-msvc
# 生成 zip：apphub.exe + config.example.toml + README.txt
```

`cargo-deb` 与 `cargo-generate-rpm` 的元数据（维护者、依赖、文件清单、维护脚本）放在 `packaging/` 与 `Cargo.toml` 的 `[package.metadata.*]` 中，由 CI 调用。

## 6. 各形态安装 / 卸载行为

### 6.1 deb

- 依赖：`libc6`（按 glibc 基线）、`systemd`（Ubuntu 18.04 均有）；无 OpenSSL、无 sqlite3 依赖。
- `prerm`（升级时由包管理器传入 `upgrade` 参数则跳过停止）：`systemctl disable --now apphub.service`（若系统运行 systemd）。
- `postinst`：
  1. 若用户不存在则创建 `apphub` 系统用户/组；
  2. 创建目录并修正属主：`/opt/apps/apphub/{config,data,data/files,data/uploads/tmp,data/backups,logs,run}`；
  3. 若 `config/config.toml` 不存在则从 `/opt/apps/apphub/config/config.toml.example` 复制（升级不覆盖已有配置）；
  4. `systemctl daemon-reload`；若 systemd 可用则 `systemctl enable --now apphub.service`；否则打印手动启动提示。
- `postrm`：
  - `remove`：`systemctl disable --now apphub.service || true`、`daemon-reload`；**保留** `/opt/apps/apphub` 下的配置、数据、日志；
  - `purge`：停止服务后删除 `/opt/apps/apphub` 与用户（仅 `apt purge` 时）。
- 升级：替换二进制与 unit，重新执行 `postinst`（不覆盖配置）；启动时自动执行数据库迁移。

### 6.2 rpm

- 依赖：`glibc`、`systemd`；不依赖 openssl-libs、sqlite。
- `%pre`：创建 `apphub` 系统用户/组。
- `%post`：创建目录并赋权（`%dir` 声明目录，配置文件标记 `%config(noreplace)`）；`systemctl daemon-reload`；`systemctl enable --now apphub.service`（无 systemd 环境跳过）。
- `%preun`：仅卸载（`$1 -eq 0`）时 `systemctl disable --now apphub.service`；升级不停止（由包替换后重启，建议升级脚本中 `systemctl try-restart`，或 `%post` 中 `systemctl restart` 若此前 active）。
- `%postun`：`systemctl daemon-reload`；卸载保留数据与配置（`/opt/apps/apphub/data`、`logs` 不在文件清单中，由脚本创建）。
- 支持 CentOS 7（systemd 219、glibc 2.17）与更新版本（EL8/EL9 等，若包依赖满足）。

### 6.3 tar.gz

包内结构：

```text
apphub-1.0.0-linux-x86_64/
├── bin/apphub
├── config/config.toml.example
├── systemd/apphub.service
├── install.sh
├── uninstall.sh
└── README.md
```

`install.sh`：
1. 检查 root 权限、目标架构与 glibc 版本（不满足则报错退出）；
2. 复制二进制到 `/opt/apps/apphub/bin/apphub`，安装示例配置（不覆盖已有配置）与 systemd 单元；
3. 创建 `apphub` 用户（不存在时）与目录，设置权限；
4. `systemctl daemon-reload && systemctl enable --now apphub.service`（无 systemd 则提示手动运行）。

`uninstall.sh [--purge]`：
- 停止并禁用服务、删除 systemd 单元与二进制；
- 默认保留 `/opt/apps/apphub/{config,data,logs}` 并打印保留路径；
- `--purge` 时额外删除整个 `/opt/apps/apphub`（需二次确认，非交互传 `--yes`）。

### 6.4 Windows exe

- 构建产物：`apphub.exe`；发布为 zip：`apphub-<version>-windows-x86_64.zip`，内含 `apphub.exe`、`config.example.toml`、`README.txt`（安装服务与防火墙说明）。
- 子命令：

| 命令 | 说明 |
|---|---|
| `apphub.exe serve --config <path>` | 前台控制台运行（开发/调试/手动启动） |
| `apphub.exe install-service --config <path> [--exe-path <path>]` | 注册 Windows 服务：名称 `AppHub`，自动启动，服务失败自动重启；默认配置路径 `%ProgramData%\apphub\config\config.toml` |
| `apphub.exe uninstall-service` | 停止并删除服务（保留数据；`--purge-data` 可选清理目录） |
| `apphub.exe run-service` | 服务控制管理器入口（由 SCM 调用，不手动执行） |
| `apphub.exe admin create --username admin` | 初始化管理员（交互输入密码，或环境变量 `APPHUB_ADMIN_PASSWORD`） |
| `apphub.exe version`、`apphub.exe backup --config <path>` | 版本、在线备份 |

- 服务实现基于 `windows-service` crate：处理 Stop/Shutdown 控制码，优雅停机；失败恢复策略在 `install-service` 时通过 SCM 配置（`sc failure AppHub reset= 86400 actions= restart/5000/restart/5000/restart/5000` 等效 API）。
- 防火墙：不自动修改，README 提供 `New-NetFirewallRule -DisplayName "AppHub" -Direction Inbound -LocalPort 8080 -Protocol TCP -Action Allow` 示例。
- 默认目录：`%ProgramData%\apphub\{config,data,logs,run}`；配置示例中路径使用 Windows 风格或由程序按平台默认解析（配置项留空时使用平台默认值）。
- 卸载：`uninstall-service` 删除服务但保留 `%ProgramData%\apphub`；`--purge-data` 才清理数据。

### 6.5 首次启动：初始化管理员

安装包不创建默认账号与弱密码。安装/启动服务后执行一次初始化命令：

```bash
# Linux（交互输入密码）
sudo -u apphub /opt/apps/apphub/bin/apphub admin create --username admin \
  --config /opt/apps/apphub/config/config.toml
```

```powershell
# Windows（交互输入密码）
& 'C:\Program Files\AppHub\apphub.exe' admin create --username admin
```

非交互场景可通过环境变量 `APPHUB_ADMIN_PASSWORD` 提供初始密码（使用后建议立即在后台修改，且不要把变量写入 shell 历史/持久化配置）。管理员创建完成后即可访问 `http://<host>:8080/admin` 登录；然后按需在后台创建 Open API Key（见 09）并配置反向代理 HTTPS。

## 7. 升级、备份与迁移

- **升级流程**：替换包/二进制 → 重启服务 → 启动时自动迁移。迁移前对 SQLite 执行在线备份到 `data/backups/pre-migrate-<UTC时间>.db`（保留最近 5 份）；PostgreSQL 由运维在升级前 `pg_dump`（文档给出命令）。
- **迁移策略**：只前向迁移；迁移脚本尽量向后兼容（先加列/表，再在后续版本清理），使用 `PRAGMA foreign_keys` / 事务保证原子性（SQLite 的 `ALTER TABLE` 在事务内执行）。
- **备份**：
  - SQLite：`apphub backup --config ... --out <path>` 使用 `VACUUM INTO` 生成一致性快照；备份需同时包含 `data/files`（或对两者做同一时间点的快照）。
  - PostgreSQL：`pg_dump --format=custom`；文件目录用文件系统快照/rsync。
  - 恢复步骤写入 08 文档。
- **卸载/重装**：默认保留数据与配置；重装同版本可直接接管既有数据。`purge` 属于破坏性操作，需明确确认。
- **升级后校验**：`systemctl status apphub`、`curl http://127.0.0.1:8080/healthz`、查看日志无迁移错误；首次升级后建议人工访问后台确认产品与设备数据。

## 8. 故障排查入口

| 现象 | 排查 |
|---|---|
| 服务起不来 | `journalctl -u apphub -n 200`、`logs/` 最新文件；检查端口占用、目录权限、配置语法 |
| 数据库锁/写入失败 | 确认只有一个实例运行；检查磁盘空间与 `data/` 属主；SQLite WAL 文件权限 |
| 大文件上传失败 | 检查反向代理 `client_max_body_size`（分片请求本身 ≤ chunk_size，通常 8 MiB；一次性上传 ≤ 256 MiB）与超时设置 |
| 升级提示不出现 | 检查发布状态、通道、平台/架构匹配、灰度比例、`min_supported_version`、SemVer 排序 |
| 在线数异常 | 核对设备心跳间隔与 `online_window_sec`；检查服务器时间同步（NTP） |
| Windows 服务无法启动 | 事件查看器 → 应用程序日志；手动 `apphub.exe serve --config ...` 验证配置与端口权限 |
