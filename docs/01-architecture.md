# 01 总体架构

## 1. 目标与范围

AppHub 用一个 Rust 二进制 + 一套内嵌的 Vue 3 前端，覆盖三类访问面：

1. **公开站点**：首页三榜（优秀 / 最新 / 最火）、产品列表与搜索、产品详情、点赞、浏览、制品下载、发布历史。
2. **管理后台**：单管理员登录；产品、媒体、分类标签、升级通道、发布与制品、分片上传、开屏广告、安全通知、设备与指标看板、API 密钥、审计日志、系统设置。
3. **机器接口**：
   - 客户端协议（AppKey）：安装上报、心跳、升级检查、开屏广告、安全通知；
   - Open API（API Key）：供 AI 助手、CI、脚本主动查询产品并上传软件、创建草稿或按权限发布（详见 [09-open-api-ai.md](./09-open-api-ai.md)）。

非目标（首期）：多租户/开发者入驻、C 端账号体系、SEO/SSR、多节点集群、S3 实现、32 位 x86、iOS/Android 应用商店对接、支付。

## 2. 系统上下文

```mermaid
flowchart LR
  visitor["匿名访客<br/>浏览器"] -->|HTTPS| spa["公开站点 SPA"]
  admin["管理员<br/>浏览器"] -->|HTTPS + Cookie| spa
  spa -->|/api/v1/public/*<br/>/api/v1/admin/*| server["AppHub 服务<br/>Rust / Axum 单二进制"]
  client["托管客户端<br/>APP / 固件 / PC / CLI"] -->|/api/v1/client/*<br/>AppKey| server
  ai["AI 助手 / CI / 脚本"] -->|/api/v1/open/*<br/>Bearer API Key| server
  server --> db[("SQLite 或 PostgreSQL")]
  server --> files[("本地文件存储<br/>data/files")]
  server --> logs[("日志文件<br/>logs/")]
```

部署形态：单个服务进程，监听一个 HTTP 端口；HTTPS 由前置反向代理（Nginx/Caddy）或内网直接 HTTP 提供。前端静态资源编译进二进制，无需单独部署 Node 或 Nginx 静态目录。

```mermaid
flowchart TB
  subgraph one["apphub 单进程"]
    http["Axum HTTP 服务<br/>API + 内嵌 SPA + 文件下载"]
    jobs["Tokio 后台任务<br/>在线采样 / 指标聚合 / 热度计算 / 过期清理"]
    storage["Storage 抽象<br/>LocalStorage"]
    adapter["数据访问层<br/>SQLx + 方言适配"]
  end
  http --> adapter
  jobs --> adapter
  http --> storage
  jobs --> storage
  adapter --> sqlite[("SQLite 文件<br/>data/apphub.db")]
  adapter -.可选.-> pg[("PostgreSQL")]
  storage --> disk[("data/files + data/uploads")]
```

## 3. 技术选型

| 领域 | 选型 | 理由 |
|---|---|---|
| Web 框架 | Axum + Tokio + Tower / tower-http | 生态成熟、中间件组合灵活、与 SQLx 集成顺畅；单二进制体积与性能合适 |
| 数据库 | SQLx（运行时查询）+ SQLite（默认）/ PostgreSQL（可选） | 避免编译期绑定数据库 URL；SQLite 零依赖契合打包；PostgreSQL 承接更大规模部署 |
| 迁移 | SQLx `migrate`，`migrations/sqlite` 与 `migrations/postgres` 双目录 | 两个方言分别维护、启动时按配置选择并执行，CI 双库验证 |
| 静态资源 | `rust-embed` + SPA fallback | 前端产物内嵌进二进制，满足单文件安装与目录规范 |
| HTTP 中间件 | `tower-http`（trace、compression、cors 关闭、limit、set-header）+ 自定义限流 | 请求 ID、访问日志、压缩、安全响应头、体积限制 |
| 序列化 / 校验 | `serde`、`validator` | DTO 边界校验，失败统一映射错误码 |
| 密码 / 会话 | `argon2`、随机 Session Token + DB 会话表 | 单管理员场景下服务端会话比 JWT 更容易吊销与审计 |
| 日志 / 追踪 | `tracing` + `tracing-subscriber` + `tracing-appender` | 结构化日志、按天滚动、请求级 span |
| 时间 / ID | `time` 或 `chrono`、`uuid`（v7） | 时间统一 UTC 毫秒；UUIDv7 有序、利于索引与分片 |
| TLS/加密依赖 | 仅 `rustls`，禁止 `native-tls` / OpenSSL | 消除不同发行版的 OpenSSL 版本差异，简化跨平台打包 |
| SQLite | `libsqlite3-sys` 的 `bundled` 特性 | 不依赖系统 sqlite3，Ubuntu 18 / CentOS 7 行为一致 |
| API 文档 | `utoipa` 生成 OpenAPI 3.1，兼容路径静态托管 | 供前端类型生成与 AI 助手读取（见 09） |
| Markdown | 服务端存储 Markdown 原文 + 前端 `markdown-it` + `DOMPurify` 渲染清洗；导入/导出时可用 `ammonia` 兜底 | 防止存储型 XSS |
| 版本比较 | 自实现严格 SemVer 2.0 比较（`apphub-core`） | 升级判断是核心逻辑，需完全可控并配单测 |
| 加密签名 | `sha2`、`hmac`、`ed25519-dalek`（可选制品签名验证） | 制品 SHA-256 校验、客户端请求签名、可选 Ed25519 签名 |
| 前端 | Vue 3 + TypeScript + Vite + Vue Router + Pinia + TanStack Query；Element Plus（后台） | 已确认；公开站独立视觉，后台高信息密度 |
| 打包 | `cargo-zigbuild`（Linux 交叉编译旧 glibc）、`cargo-deb`、`cargo-generate-rpm`、`zip` | 见 [06-deployment-and-packaging.md](./06-deployment-and-packaging.md) |

## 4. 仓库与代码模块划分

单仓库结构（实现阶段落地）：

```text
.
├── Cargo.toml                    # Rust workspace
├── crates/
│   ├── apphub-core/              # 领域模型、错误、SemVer、热度算法、作用域定义（不依赖框架）
│   ├── apphub-db/                # DB 连接、迁移、方言适配、Repository
│   ├── apphub-storage/           # Storage trait、LocalStorage、分片组装、路径安全
│   ├── apphub-api/               # Axum 路由、Handler、DTO、中间件、OpenAPI、静态资源
│   └── apphub-server/            # 二进制入口：配置、CLI 子命令、后台任务、Windows 服务
├── migrations/
│   ├── sqlite/
│   └── postgres/
├── web/                          # Vue 3 SPA（pnpm）
├── packaging/                    # systemd 单元、deb/rpm 资源、install.sh/uninstall.sh
├── docs/                         # 本设计文档
└── .github/workflows/            # ci.yml、release.yml
```

### 4.1 分层与依赖方向

```mermaid
flowchart LR
  api["apphub-api<br/>路由 / DTO / 鉴权中间件"] --> core["apphub-core<br/>领域模型 / 业务规则"]
  api --> db["apphub-db<br/>Repository / 事务"]
  api --> storage["apphub-storage<br/>Storage trait"]
  server["apphub-server<br/>启动 / 配置 / 任务 / 服务"] --> api
  server --> db
  server --> storage
  db --> core
  storage --> core
```

约定：
- `apphub-core` 不依赖 Axum/SQLx；包含实体、枚举、SemVer 比较、热度公式、密钥作用域、错误类型。
- `apphub-db` 只暴露 Repository 方法与事务边界，不泄露 SQLx 类型给上层。
- `apphub-api` 只做协议转换、参数校验、鉴权、错误映射，不承载复杂 SQL；业务规则尽量下沉到领域服务/Repository 事务。
- `apphub-server` 负责依赖装配、配置加载、CLI 子命令、后台任务与生命周期。

### 4.2 API 模块

| 前缀 | 访问者 | 鉴权 |
|---|---|---|
| `/api/v1/public/*` | 匿名访客 | 无；点赞/浏览带 `visitor_id` + IP 限流 |
| `/api/v1/admin/*` | 管理员 | 会话 Cookie + CSRF；管理 API 密钥等 |
| `/api/v1/client/*` | 托管客户端 | `X-App-Key` + `X-Device-Id`，可选 HMAC 签名 |
| `/api/v1/open/*` | AI 助手 / CI / 脚本 | `Authorization: Bearer ahk_*` + 作用域 + 限流 |
| `/api/v1/open/openapi.json` | 公开只读 | 无（仅接口描述，不含密钥与内部信息） |
| `/healthz`、`/readyz` | 探针 | 无（只返回最小状态） |

## 5. 请求处理管线

```mermaid
flowchart LR
  req["请求"] --> rid["Request-ID / Trace"]
  rid --> sec["安全响应头 / 体积限制"]
  sec --> static{"路径是否为 /api 或 /healthz?"}
  static -- 否 --> spa["内嵌静态资源 / SPA fallback"]
  static -- 是 --> limit["限流（IP / 会话 / AppKey / API Key）"]
  limit --> auth["按前缀鉴权<br/>Session / AppKey / Bearer"]
  auth --> handler["Handler：校验 → 领域服务 → Repository / Storage"]
  handler --> resp["统一响应信封 / 错误映射"]
```

- 所有请求生成 `request_id`（UUIDv7），写入响应头 `X-Request-ID` 并进入日志与错误信封。
- 安全响应头：`X-Content-Type-Options: nosniff`、`X-Frame-Options: DENY`、`Referrer-Policy: strict-origin-when-cross-origin`、`Permissions-Policy`、CSP（见 08）。
- `/api` 下的未知路径返回 JSON 404，绝不回退到 SPA；其他路径回退 `index.html`（静态资源缺失返回 404）。

## 6. 关键流程

### 6.1 匿名访客：浏览、浏览计数、点赞

```mermaid
sequenceDiagram
  participant B as 浏览器 SPA
  participant A as Axum API
  participant DB as 数据库
  B->>A: GET /api/v1/public/products/{slug}
  A->>DB: 查询已发布产品 + 媒体 + 发布
  DB-->>A: 产品详情
  A-->>B: 返回详情（含 like_count / view_count）
  B->>B: 从 localStorage 读取或生成 visitor_id
  B->>A: POST /products/{slug}/view（X-Visitor-Id）
  A->>A: 限流 + 访客日内去重（内存缓存）
  A-->>B: 202/200（计数异步批量落库）
  B->>A: POST /products/{slug}/like（X-Visitor-Id）
  A->>DB: INSERT likes ON CONFLICT DO NOTHING + 更新 like_count
  A-->>B: 最新 like_count、liked=true
```

- 浏览计数先在内存聚合（每产品每 5 秒或定量 flush 一次），减少 SQLite 写放大；进程优雅退出时 flush。
- 点赞通过 `UNIQUE(product_id, visitor_id)` 去重；取消点赞删除记录并原子扣减计数。
- 无账号体系，`visitor_id` 可被清空重刷，属于可接受的产品取舍；通过 IP 限流 + UA/IP 哈希兜底降低滥用。

### 6.2 管理端：上传制品并发布

```mermaid
sequenceDiagram
  participant UI as 管理后台
  participant A as Axum API
  participant DB as 数据库
  participant FS as 本地存储
  UI->>A: POST /admin/uploads/init {filename,size,sha256,chunk_size,purpose}
  A->>DB: 创建 upload_sessions
  A-->>UI: upload_id、chunk_size、total_chunks
  loop 每个分片（并发 3，可重试/续传）
    UI->>A: PUT /admin/uploads/{id}/chunks/{index}
    A->>FS: 写 tmp/{upload_id}/{index}.part
    A-->>UI: 200
  end
  UI->>A: POST /admin/uploads/{id}/complete
  A->>FS: 校验分片齐全、合并、校验 size + sha256、原子移动到 files/
  A->>DB: 创建 files 记录，更新 upload_sessions
  A-->>UI: file_id
  UI->>A: POST /admin/releases/{id}/artifacts {file_id,...}
  UI->>A: POST /admin/releases/{id}/publish
  A->>DB: 事务内校验、置 published、填充 published_at、标记文件 public
  A->>DB: 重算 product.hot_score
  A-->>UI: 发布结果
```

### 6.3 客户端：安装、心跳与在线统计

```mermaid
sequenceDiagram
  participant C as 客户端
  participant A as Axum API
  participant DB as 数据库
  C->>A: POST /client/devices/register（AppKey、device_id、版本、平台、架构）
  A->>DB: upsert devices；记录 install 事件
  A-->>C: server_time、heartbeat_interval_sec
  loop 每 60 秒（服务端可调）
    C->>A: POST /client/heartbeat（版本、通道、平台、架构）
    A->>DB: upsert devices.last_seen_at / current_version
    A-->>C: next_heartbeat_seconds、server_time
  end
  Note over A,DB: 后台任务每 60 秒采样在线数<br/>线上 = last_seen_at ≥ now - online_window 且未卸载
  C->>A: POST /client/devices/uninstall
  A->>DB: 置 uninstalled_at；记录 uninstall 事件
```

- 在线判定窗口默认 300 秒（`client.online_window_sec`），可配置；心跳建议间隔 60 秒，服务端在响应里下发。
- 心跳不写事件流水表，只 upsert 设备行；安装/卸载/升级等低频事件写 `device_events`。
- 单实例下内存缓冲 + 定时批量更新同样可行，首期先直接 upsert（每设备每分钟 1 次写），留出批量化优化点。

### 6.4 客户端：升级检查

```mermaid
sequenceDiagram
  participant C as 客户端
  participant A as Axum API
  participant DB as 数据库
  C->>A: POST /client/updates/check {current_version, channel, platform, arch, device_id}
  A->>DB: 查询通道下匹配平台/架构的已发布版本
  A->>A: SemVer 比较、最低支持版本判断、灰度分桶
  alt 有新版本
    A-->>C: update_available=true、mandatory、release、artifacts（含 sha256 / 下载地址）
  else 已是最新
    A-->>C: update_available=false
  end
  C->>C: 下载、校验 sha256（及可选签名）、安装、上报 upgrade 事件
```

- 版本比较为严格 SemVer 2.0；高于当前版本才提示升级；支持 `mandatory`、`min_supported_version`、`rollout_percent` 灰度。
- 制品下载地址为公共文件地址（带 `public_base_url`），支持 Range 断点续传。

### 6.5 Open API：AI 助手按需上传软件

```mermaid
sequenceDiagram
  participant AI as AI 助手
  participant A as Axum API
  participant DB as 数据库
  participant FS as 本地存储
  AI->>A: Authorization: Bearer ahk_***（作用域：uploads:write, releases:write）
  AI->>A: GET /open/products?q=... 或 POST /open/products（创建草稿）
  A->>DB: 校验密钥 + 作用域，查询/创建产品草稿
  AI->>A: POST /open/uploads（小文件 multipart）或 init/chunk/complete（大文件）
  A->>FS: 校验并落盘
  A->>DB: 创建 files 记录
  A-->>AI: file_id
  AI->>A: POST /open/products/{id}/releases {version, channel, platform, arch, artifacts:[{file_id,...}]}
  A->>DB: 创建发布草稿（若密钥无 releases:publish）
  AI-->>AI: 若带 releases:publish 且请求 publish=true 则直接发布，否则留给管理员审核
  Note over A,DB: 所有写操作写入 audit_logs，actor_type=api_key
```

详见 [09-open-api-ai.md](./09-open-api-ai.md)。

## 7. 配置与运行模型

- 配置格式：TOML；优先级 **内置默认值 < 配置文件 < 环境变量**。环境变量前缀 `APPHUB__`，嵌套用双下划线，例如 `APPHUB__SERVER__LISTEN=0.0.0.0:8080`、`APPHUB__DATABASE__URL=postgres://...`。
- 启动流程：
  1. 解析 CLI 子命令与 `--config` / `--data-dir`；
  2. 加载配置，确定平台默认目录（Linux `/opt/apps/apphub/...`，Windows `%ProgramData%\apphub\...`）；
  3. 初始化日志与目录权限检查；
  4. 连接数据库并执行迁移；
  5. 初始化存储、后台任务；
  6. 启动 HTTP 服务，注册优雅停机信号（SIGTERM/SIGINT/Windows 服务停止）。
- CLI 子命令：`serve`（默认）、`version`、`admin create|reset-password`、`db migrate`、`backup`、`install-service`、`uninstall-service`、`run-service`（后三个仅 Windows 有效）。
- 单实例假设：内存缓存（浏览计数、限流、HMAC nonce、访客日内去重）以单进程为前提。若未来多实例，需要将限流/nonce/计数迁移到 PostgreSQL 或 Redis，并调整后台任务选主；数据模型与接口已为此保留扩展点（见 09-roadmap）。

## 8. 非功能需求

| 维度 | 目标 |
|---|---|
| 安全 | 管理端 Argon2id + 会话 + CSRF；上传文件不可执行、路径不可穿越；所有输入服务端校验；开放密钥可吊销、最小权限；详见 08 |
| 性能 | 1 万设备规模：心跳写入 < 20ms（SQLite WAL）；公开列表 P95 < 200ms；文件下载流式、支持 Range |
| 容量 | 单文件默认上限 4 GiB（可配），分片 8 MiB；支持 GB 级固件/镜像 |
| 可用性 | 进程异常自动重启（systemd / Windows 服务失败恢复）；健康检查 `/healthz`、`/readyz`；优雅停机不超过 15 秒 |
| 可运维性 | 日志按天滚动保留 14 天；SQLite 一键备份；后台清理临时上传与会话 |
| 可移植性 | Linux 旧 glibc 基线（CentOS 7 / Ubuntu 18.04）到 Windows 10+；无 OpenSSL、无系统 SQLite 依赖 |
| 可测试性 | 领域规则单测；Repository / API 集成测试同时覆盖 SQLite 与 PostgreSQL；打包产物冒烟安装 |

## 9. 主要风险与对策

| 风险 | 影响 | 对策 |
|---|---|---|
| SQLite 与 PostgreSQL SQL 方言差异 | 双库行为不一致 | 只用可移植子集 + 方言封装；两份迁移脚本；CI 双库跑集成测试 |
| 旧 glibc 兼容（CentOS 7 glibc 2.17） | 二进制无法运行 | 使用 `cargo-zigbuild` 指定 glibc 2.17 目标编译；`rustls` + bundled SQLite 消除系统库依赖 |
| 大文件上传中断 | 上传失败重试成本高 | 分片 + 续传 + 服务端校验 SHA-256；临时文件定时清理 |
| 匿名点赞/浏览被刷 | 热度失真 | 访客去重、IP 限流、访问频率上限；热度定期重算 |
| 客户端 AppSecret 可被逆向 | 伪造请求 | 明确其仅作 AppKey 级防滥用；制品 SHA-256/可选 Ed25519 签名保证安装包完整性；关键写操作可要求 HMAC 签名 |
| AI / 自动化密钥泄露 | 未授权上传甚至发布 | 默认无发布权限；密钥高熵、只存哈希、可设过期与吊销；全量审计；独立限流 |
| 单实例内存状态丢失 | 计数少量丢失、限流重置 | 浏览计数可接受丢失；关键状态（会话、点赞、设备）全在数据库；内存状态仅作优化 |
| 内置 SPA 与 API 缓存冲突 | 更新后旧资源 404 | 带哈希资源长缓存、`index.html` 不缓存；SPA fallback 不拦截 `/api` |
