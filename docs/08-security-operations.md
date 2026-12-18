# 08 安全、运维与可观测性

## 1. 安全原则与威胁模型

AppHub 是单管理员、单实例部署的内部/半公开管理平台，主要资产是**制品文件**与**后台管理权限**。安全目标按优先级：

1. 未授权者不能进入后台、不能修改产品/发布/广告/通知、不能调用 Open API 写接口；
2. 上传的文件不能被当作脚本执行，不能读写服务器任意路径；
3. 公开页面、客户端渲染的 Markdown 不产生存储型 XSS；
4. 后台操作与自动化操作可追溯（审计日志），密钥可吊销、可过期；
5. 不泄露敏感配置/密码/内部路径；错误信息不携带内部细节。

信任边界：
- 公网/内网用户（含匿名访客、托管客户端）均不可信；
- 反向代理可选，仅在配置 `trusted_proxies` 时信任其 `X-Forwarded-For`；
- 客户端内置的 AppSecret 视为“可能泄露”，不作为强身份凭据；
- API Key 持有者视为被授权的自动化程序，按作用域限制能力，默认只能产出草稿。

## 2. 认证与授权

### 2.1 管理员

- **密码**：Argon2id；默认参数 m=19456 KiB、t=2、p=1（可按 06 配置调整）；密码长度 ≥ 12，需包含字母与数字；禁止在日志、审计、错误响应中出现密码。
- **初始化**：不设默认密码；通过 CLI `apphub admin create`（交互输入或环境变量 `APPHUB_ADMIN_PASSWORD`，后者不落盘且建议一次性使用）创建。首次启动日志提示尚未创建管理员，但绝不自动生成弱密码。
- **会话**：
  - 登录成功后生成 32 字节随机 Token，放入 `apphub_session` Cookie（`HttpOnly`、`SameSite=Lax`、`Path=/`、HTTPS 下 `Secure`）；数据库只存其 SHA-256 哈希；
  - 绝对过期 7 天，空闲 12 小时失效；登录时轮换 Session（删除旧会话）；
  - 修改密码后注销该管理员的其他会话（可选保留当前会话）；
  - 登录失败不区分“用户不存在/密码错误”；5 次/分钟/IP 限流 + 连续失败 10 次锁定 15 分钟（按用户名+IP 计，单实例内存实现）；
  - Cookie 名固定，不暴露用户名；`SameSite=Lax` 配合 CSRF Token 与 Origin 校验防止跨站请求伪造。
- **CSRF**：非 GET/HEAD/OPTIONS 的管理端请求必须带 `X-CSRF-Token`（与会话绑定）；服务端校验 Origin/Host 同源；`/api/v1/admin/auth/login` 除外（登录接口自身用 Content-Type JSON + 同源 Origin 校验）。
- **会话清理**：定时任务删除过期会话。

### 2.2 公开访客与互动防刷

- 点赞：`visitor_id` 由浏览器生成（`crypto.randomUUID()`），存在 `localStorage`；服务端按 `(product_id, visitor_id)` 唯一约束去重；同时限制 10 次/分钟/IP，防止单 IP 批量刷赞。
- 浏览：同一 `visitor_id` 对同一产品每日最多计 1 次（内存/查询去重）；60 次/分钟/IP。
- 说明：无账号体系下这些措施只能抬高滥用成本，不能完全阻止清缓存换 ID 的刷量；热度算法本身带时间衰减，且后台可查看数据异常。首期接受该风险，不引入验证码/注册体系。

### 2.3 客户端 AppKey

- `app_key` 公开用于识别产品；`app_secret` 用于可选 HMAC 签名（见 05），后台不完整回显，仅支持轮换（旧密钥立即失效，客户端需同步更新）。
- 若产品开启 `require_client_signature`，所有写操作强制验签；时间戳偏差 5 分钟、nonce 5 分钟内不可重放（单实例内存缓存，过期清理）。
- 客户端更新安全依赖制品 `sha256`（强制校验）及可选 Ed25519 `signature`（产品配置公钥后客户端验签）。
- 心跳/升级接口按 AppKey 校验产品状态：`archived` 产品返回 `401 APP_KEY_INVALID`；`draft` 产品是否允许客户端访问由业务决定，首期规则：仅 `published` 产品允许客户端协议访问（方便草稿阶段接口调试可在配置中放宽，默认关闭）。

### 2.4 Open API Key

详见 [09-open-api-ai.md](./09-open-api-ai.md)。安全要点：
- Token 为 32 字节随机值（`ahk_` 前缀），仅创建时返回一次；数据库只存 SHA-256 与 12 位前缀；
- 按作用域校验，默认模板不含 `releases:publish`；所有写操作审计；
- 支持过期时间（建议 ≤ 90 天）与即时吊销；可配置每 Key 限流与可选 IP 白名单（配置/env 中维护，或后续表字段扩展）；
- 密钥仅通过 `Authorization: Bearer` 头传输，禁止放在 URL/query 中；日志中脱敏为 `ahk_ab12…`。
- **AI 生成内容安全**：AI 上传的 `name`、`summary`、`description_md`、`notes_md` 与文件名均按不可信输入处理（长度限制、Markdown 清洗、文件名 sanitize）；不因来源是 AI 而跳过校验；默认草稿状态需人工发布，避免 AI 误操作直接影响线上。

## 3. 输入校验与注入防护

- 所有 API 入参使用 `serde` + `validator` 在边界校验（类型、长度、范围、枚举、格式）；未通过返回 `422`，不进入服务层。
- **SQL 注入**：全部使用参数化查询（SQLx bind）；排序字段、筛选字段映射白名单枚举；`LIKE` 模式转义 `%`、`_`、`\`。
- **路径穿越**：上传文件名只取 basename 且仅用于展示；磁盘路径由服务端生成（UUID/固定目录结构），任何用户输入不参与 `Path::join`；解析存储路径后校验 `canonicalize` 仍在存储根内；下载接口按 `file_id` 查库取 `storage_key`，不接受客户端路径参数。
- **XSS**：
  - 前端 Markdown 渲染禁用原始 HTML，渲染结果经 `DOMPurify` 清洗；链接强制协议白名单（http/https），外链加 `rel="noopener noreferrer nofollow"`；
  - 所有动态文本用 Vue 文本插值（禁止随意 `v-html`）；`click_url` 等 URL 在服务端校验 `http/https`；
  - 下载文件时 `Content-Type` 使用服务端白名单（或 `application/octet-stream`），`Content-Disposition: attachment` 并对文件名 RFC 5987 转义；不把用户上传的 HTML/SVG 作为同源页面直接渲染（图片类只允许位图格式，不允许 SVG 作为可执行文档直接内联展示，SVG 如必须支持则强制下载）。
- **SSRF**：首期不提供“从 URL 拉取远程文件”功能；如后续增加，需限制协议/域名/IP 段（禁止内网地址）。
- **请求体限制**：普通 JSON 请求体默认 1 MiB（可配）；分片上传按分片大小限制；一次性 multipart 上传上限 256 MiB；超限返回 `413`。

## 4. 文件上传与存储安全

- **允许类型**：
  - `image`：`image/png`、`image/jpeg`、`image/webp`、`image/gif`（校验魔数，不只信 `Content-Type` 与扩展名）；拒绝 SVG 作为在线展示；
  - `video`：`video/mp4`、`video/webm`（校验容器头）；可选 `video/quicktime` 等按需扩展；
  - `artifact`：任意二进制（不限制 MIME 白名单），但始终以附件下载、不以内联执行；文件名展示做转义。
- **校验**：初始化时校验大小/分片数/MIME；完成时校验分片齐全、总大小与 SHA-256；不一致拒绝并保留分片允许重传。
- **隔离**：文件存储目录在 Web 根之外（本来也没有 Web 根，全部经处理器流式返回）；存储文件无执行权限（目录 0750，文件默认 0640）；二进制不解析上传内容（不做自动解压/反序列化）。
- **配额与清理**：单文件上限 4 GiB（可配）；临时上传 24 小时过期清理；后台可配置磁盘使用告警阈值（日志警告；后续接监控）。
- **必填校验**：上传接口仅管理员/带 `uploads:write` 的 Open API Key 可调用；公开接口只能读取 `public` 文件。

## 5. 传输、响应头与 Web 安全

- 生产环境必须置于 HTTPS 反向代理之后（或后续内置 TLS 终结，首期由反代负责）；后台 Cookie `Secure` 默认开启；HSTS 由反代设置推荐值。
- 安全响应头（服务端统一注入）：

```text
Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: strict-origin-when-cross-origin
Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=()
```

- 不开放 CORS（同源 SPA 不需要）；如确需跨域调用 Open API，可按来源白名单配置（默认空）。
- 管理端响应 `Cache-Control: no-store`；公开 JSON 使用短缓存或 `no-cache`；`/api` 响应不缓存敏感数据。

## 6. 密钥、配置与审计

- 不在源码/镜像/仓库中硬编码任何密钥、密码、Token；`app_secret` 在首次创建产品时随机生成，`AHK` Key 由 CSPRNG 生成；数据库密码、签名私钥等经环境变量/`apphub.env` 注入（文件权限 0640）。
- 日志脱敏：`Authorization`、`Cookie`、`X-Signature`、密码字段不写入日志；API Key 只记录前缀；查询字符串中的敏感参数不记录。
- **审计日志**记录所有管理端写操作与 Open API 写操作：登录成功/失败（失败按 IP 聚合记录）、产品创建/更新/发布/下架/归档/删除、AppSecret 轮换、通道与发布变更、发布/撤回、广告与通知变更、API Key 创建/吊销、设置修改、管理员密码修改。审计不可通过 API 修改/删除；仅按保留期清理。
- 审计 `detail_json` 仅记录变更前后关键字段（脱敏），不存完整请求体。

## 7. 运维：健康检查、生命周期与后台任务

### 7.1 探针

| 路径 | 语义 | 响应 |
|---|---|---|
| `/healthz` | 进程存活（liveness）：事件循环可响应即可，不依赖 DB | `200 {"status":"ok"}` |
| `/readyz` | 就绪（readiness）：DB 可查询、迁移已完成、存储目录可写 | `200 {"status":"ready"}` 或 `503 {"status":"not_ready","reason":"..."}`（不暴露内部路径/堆栈） |

- 两个探针不需要认证，但不返回版本号、配置等敏感信息。
- 启动顺序：迁移完成、后台任务启动后再监听端口（避免流量在迁移中进入）；可先绑定监听但 `/readyz` 返回 503 直到就绪，推荐后者便于容器探针区分。

### 7.2 优雅停机

- 信号：Linux `SIGTERM`/`SIGINT`；Windows 服务停止控制码。
- 步骤：停止接收新连接 → 停止后台任务新轮次 → 等待在途请求（上限 15 秒）→ flush 浏览计数/指标缓冲 → 关闭数据库连接池 → 退出。
- 超时未完成请求直接终止；下次启动时未 flush 的内存计数允许丢失（非关键数据），临时上传分片保留待续传/清理。

### 7.3 后台任务

任务清单与周期见 [02-data-model.md](./02-data-model.md) 第 6 节。实现约束：
- 单实例每个任务只运行一个实例，使用 `tokio::select!` 响应停机；
- 任务失败记录 `error` 日志并继续下一轮，不 panic 整个进程；数据库暂时不可用时退避重试；
- 任务耗时监控：超过设定阈值（如 30 秒）记录 `warn`；
- 启动时如发现过期任务（如上次聚合未完成），按幂等方式补齐（按桶 ID upsert）。

## 8. 日志与可观测性

### 8.1 日志

- 输出：stdout（journald）+ `logs/apphub.YYYY-MM-DD.log` 按天滚动（`tracing-appender`），保留 14 天；格式 `text` 开发、`json` 生产可选（配置 `log.format`）。
- 字段约定：`ts`、`level`、`target`、`request_id`、`method`、`path`、`status`、`latency_ms`、`actor`（`admin:<id>` / `api_key:<id>` / `app:<product_id>` / `anonymous`）、`error_code`、`message`。
- 访问日志由 Tower 中间件输出（跳过静态资源或降级为 debug，避免刷屏）；错误日志包含 `request_id` 便于与用户反馈对应。
- 敏感字段脱敏见第 6 节。

### 8.2 指标

首期以日志 + 数据库指标表为主，提供轻量可选 Prometheus 文本端点（`/metrics`，默认仅监听内网/需管理员 Cookie 或配置开关启用，不对外公开）。关注指标：

| 指标 | 说明 |
|---|---|
| `apphub_http_requests_total{route,method,status}` | 请求量 |
| `apphub_http_request_duration_seconds` | 延迟直方图 |
| `apphub_online_devices{product}` | 实时在线（Gauge，采样/查询时更新） |
| `apphub_upload_bytes_total` | 上传字节数 |
| `apphub_db_errors_total` | 数据库错误计数 |
| `apphub_job_last_success_timestamp` | 各后台任务最近成功时间 |
| `apphub_public_views_total` / `likes_total` / `downloads_total` | 业务累计（可选） |

不强制部署 Prometheus；运维可通过 `/admin/dashboard` 与日志完成基本观测。

### 8.3 磁盘与容量

- 数据目录（`data/files`、`data/uploads/tmp`、`logs`、SQLite 文件）需纳入磁盘监控；推荐阈值：磁盘使用率 > 80% 告警、> 90% 暂停大文件上传（可配置，后续实现）。
- 日志与临时上传按保留策略自动清理；SQLite 建议定期 `PRAGMA wal_checkpoint(TRUNCATE)`（备份或清理任务时）并监控数据库文件大小。

## 9. 备份与恢复

### 9.1 备份

**SQLite**

```bash
# 在线一致性备份（服务运行中可执行）
/opt/apps/apphub/bin/apphub backup --config /opt/apps/apphub/config/config.toml \
  --out /opt/apps/apphub/data/backups/apphub-$(date -u +%Y%m%dT%H%M%SZ).db
```

- 命令内部使用 `VACUUM INTO` 生成一致性快照（不阻塞读，短暂阻塞写）；备份前检查剩余空间。
- 同时备份文件目录：`tar -C /opt/apps/apphub/data -czf files-<ts>.tar.gz files`（或文件系统快照/rsync），与数据库备份时间点尽量一致。
- 保留策略：最近 7 份日备 + 4 份周备（运维脚本/外部定时任务实现，程序不内置云端上传）。

**PostgreSQL**

```bash
pg_dump --format=custom --no-owner --dbname="postgres://..." --file=apphub-<ts>.dump
```

- 同样需备份 `data/files`；数据库与文件备份应配套。

### 9.2 恢复

1. 停止服务（`systemctl stop apphub` / 停止 Windows 服务）；
2. 恢复数据库：
   - SQLite：将备份文件复制为 `data/apphub.db`（同时删除旧的 `apphub.db-wal`、`apphub.db-shm`），确认属主为 `apphub`；
   - PostgreSQL：`pg_restore --clean --if-exists --no-owner --dbname=... apphub-<ts>.dump`；
3. 恢复 `data/files` 目录（解压/rsync 到原路径）；
4. 启动服务，检查 `/readyz`、后台数据与公开页面；如备份来自旧版本，迁移会在启动时自动执行（建议恢复后先验证再对外）；
5. 记录恢复操作与时间点。

### 9.3 迁移前保护

- SQLite 启动自动迁移前，若检测到有待执行迁移，先调用备份逻辑生成 `data/backups/pre-migrate-<ts>.db`；PostgreSQL 由升级流程负责 `pg_dump`。
- 迁移失败时进程启动失败并记录明确错误，不带着半迁移状态对外服务（迁移在事务内执行；SQLite 部分 DDL 也支持事务）。

## 10. 事件响应速查

| 事件 | 处置 |
|---|---|
| Open API Key 泄露 | 管理后台立即吊销该 Key → 审计日志排查调用记录与上传内容 → 必要时下架相关草稿/发布 → 创建新 Key |
| 管理员密码泄露 | `apphub admin reset-password --username admin`（会使现有会话失效）→ 检查审计日志、轮换 AppSecret 与 API Key |
| 恶意制品被发布 | 后台撤回（yank）发布并下架产品 → 删除/替换制品文件 → 通知客户端安全通知 → 审计追溯 |
| 疑似刷赞/刷量 | 查看内存指标/日志异常 IP 哈希 → 临时调低阈值或限制来源 → 后台手动修正数据需谨慎（热度算法定期重算） |
| 磁盘写满 | 清理过期上传临时目录/日志 → 扩容 → 检查上传中断任务续传 |
| 数据库损坏 | 停止服务 → 保留损坏文件副本 → 用最近备份恢复 → 校验数据与文件 → 启动 |
