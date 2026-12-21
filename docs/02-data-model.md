# 02 领域模型与数据设计

## 1. 数据建模原则

1. **双数据库可移植**：SQLite（默认）与 PostgreSQL 使用同一套逻辑模型；SQL 只使用可移植子集，方言差异封装在 `apphub-db`。
2. **ID 统一**：所有主键为服务端生成的 UUIDv7 文本，小写 36 位；不在数据库使用自增或原生 UUID 类型。
3. **时间统一**：所有时间为 UTC 毫秒时间戳 `BIGINT`；禁止使用数据库本地时区函数（如 `NOW()`）参与业务判断，统一由应用层传入。
4. **枚举文本化**：枚举用 `TEXT` + `CHECK` 约束，应用层用 Rust enum 映射。
5. **JSON 文本化**：少量可变结构使用 `TEXT` 存 JSON 字符串，由应用层校验，不依赖方言 JSON 函数。
6. **计数缓存列**：`products` 冗余 `like_count` / `view_count` / `download_count` / `hot_score` 以支撑列表排序展示，所有写入在同一事务中维护，后台任务兜底重算。
7. **软删除/归档优先**：产品用 `archived` 状态；发布用 `yanked` 状态；文件通过后台清理孤儿，不做级联物理删除历史数据（隐私类临时数据除外）。
8. **密码学**：密码使用 Argon2id；会话 Token、API Key 只存哈希；`app_secret` 属于共享的低敏感客户端密钥，按产品存储并支持轮换（详见 08）。

## 2. 实体关系概览

```mermaid
erDiagram
  products ||--o{ product_media : has
  products ||--o{ product_tags : has
  products ||--o{ product_relations : "related to"
  products ||--o{ channels : has
  products ||--o{ releases : has
  products ||--o{ devices : has
  products ||--o{ likes : has
  products ||--o{ splash_ads : targets
  products ||--o{ notices : targets
  products ||--o{ metrics_hourly : has
  products ||--o{ metrics_daily : has
  channels ||--o{ releases : contains
  releases ||--o{ release_artifacts : contains
  files ||--o{ upload_sessions : produces
  files ||--o{ release_artifacts : stores
  files ||--o{ product_media : stores
  files ||--o{ splash_ads : stores
  notices ||--o{ notice_acks : acknowledged_by
  api_keys ||--o{ audit_logs : acts
  admin_users ||--o{ admin_sessions : owns
```

说明：`release_artifacts`（上传文件制品）、`product_media`、`splash_ads` 通过 `file_id` 引用 `files`，外部链接制品使用 `external_url`；同一文件可被多处引用，删除文件前需检查引用（或由孤儿清理任务处理）。

**产品关联（`product_relations`）**：产品之间为多对多**单向**关联（例如 APP 关联其运行的固件，固件不会因此反向展示所有 APP；一个产品可关联多个产品，也可被多个产品关联）。表结构为 `(product_id, related_product_id, created_at)` 复合主键，并约束 `product_id <> related_product_id`；每行表示 `product_id` 的公开详情页展示 `related_product_id`，更新某产品的关联时仅重建该产品的出向关系。管理端返回当前产品的全部出向关联产品，公开详情仅返回其中状态为 `published` 的产品。

## 3. 类型约定

| 逻辑类型 | SQLite | PostgreSQL | 说明 |
|---|---|---|---|
| ID / 短文本 | `TEXT` | `TEXT` | UUIDv7、slug、枚举 |
| 时间 | `BIGINT` | `BIGINT` | UTC 毫秒 |
| 大小 / 计数 | `BIGINT` / `INTEGER` | `BIGINT` / `INTEGER` | 大小用 `BIGINT` |
| 布尔 | `BOOLEAN`（0/1） | `BOOLEAN` | 默认 0 / FALSE |
| 浮点 | `REAL` | `DOUBLE PRECISION` | 仅 `hot_score` 使用 |
| JSON | `TEXT` | `TEXT` | 应用层 `serde_json` 校验 |
| 字符串哈希 | `TEXT`（定长 hex） | `TEXT` | SHA-256 64 位小写 hex |

通用列：`created_at BIGINT NOT NULL`、`updated_at BIGINT NOT NULL`（如无更新语义的表可省略 `updated_at`）。外键统一 `ON DELETE` 策略按表定义，且 SQLite 连接必须执行 `PRAGMA foreign_keys = ON`。

SQLite 连接初始化（每次建连）：`PRAGMA journal_mode = WAL`、`PRAGMA synchronous = NORMAL`、`PRAGMA foreign_keys = ON`、`PRAGMA busy_timeout = 15000`；写事务使用 `BEGIN IMMEDIATE` 避免读事务升级写锁时的 `SQLITE_BUSY_SNAPSHOT`（数据库被锁）；连接池建议 `max_connections = 8`。PostgreSQL 连接池默认 10。

迁移目录：`migrations/sqlite/*.sql` 与 `migrations/postgres/*.sql` 版本号一一对应，启动时按配置的方言执行 `sqlx::migrate!`。任何模型变更必须同时提交两份迁移。

## 4. 表结构

### 4.1 管理员与会话

#### `admin_users`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| username | TEXT | NOT NULL, UNIQUE |
| password_hash | TEXT | NOT NULL，Argon2id PHC 字符串 |
| last_login_at | BIGINT | NULL |
| created_at / updated_at | BIGINT | NOT NULL |

业务约束：首期只允许一行（单管理员），服务层在创建时检查；CLI `admin create` / `admin reset-password` 维护。

#### `admin_sessions`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK，会话 Token 的 SHA-256 哈希（原始 Token 仅存在于 Cookie） |
| admin_id | TEXT | NOT NULL, FK → admin_users(id) ON DELETE CASCADE |
| csrf_token | TEXT | NOT NULL，随机 32 字节 base64url |
| ip_hash | TEXT | NULL，SHA-256(IP + 服务端盐) |
| user_agent | TEXT | NULL，截断至 512 字符 |
| created_at | BIGINT | NOT NULL |
| last_seen_at | BIGINT | NOT NULL |
| expires_at | BIGINT | NOT NULL，绝对过期（默认 7 天）；空闲 12 小时自动失效由查询条件控制 |

索引：`(admin_id)`、`(expires_at)`。

### 4.2 文件与上传

#### `files`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK；同时作为存储对象名的一部分 |
| storage_key | TEXT | NOT NULL, UNIQUE；相对存储根的键，如 `files/ab/cd/<uuid>` |
| original_name | TEXT | NOT NULL，用户上传时的文件名（仅展示与下载头使用，不参与路径拼接） |
| content_type | TEXT | NOT NULL，服务端结合扩展名与魔数白名单推断/校验 |
| size_bytes | BIGINT | NOT NULL, CHECK ≥ 0 |
| sha256 | TEXT | NOT NULL，64 位小写 hex |
| visibility | TEXT | NOT NULL DEFAULT 'private'，CHECK IN ('private','public') |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(sha256)`、`(visibility, created_at)`。文件被发布内容引用后置为 `public`；`/api/v1/public/files/{id}` 仅返回 `public` 文件。

#### `upload_sessions`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK，即 `upload_id` |
| filename | TEXT | NOT NULL |
| content_type | TEXT | NOT NULL |
| size_bytes | BIGINT | NOT NULL，CHECK > 0 |
| sha256 | TEXT | NOT NULL，客户端声明的整文件校验值 |
| chunk_size | INTEGER | NOT NULL，默认 8 MiB，范围 1–64 MiB |
| total_chunks | INTEGER | NOT NULL，CHECK 1–10000 |
| purpose | TEXT | NOT NULL，CHECK IN ('image','video','artifact','ad','other') |
| status | TEXT | NOT NULL，CHECK IN ('uploading','completed','expired','aborted') |
| file_id | TEXT | NULL, FK → files(id) ON DELETE SET NULL |
| expires_at | BIGINT | NOT NULL，默认创建后 24 小时 |
| completed_at | BIGINT | NULL |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(status, expires_at)`。分片文件落盘于 `data/uploads/tmp/{upload_id}/{index}.part`，进度以磁盘文件是否存在为准（不额外建分片表）。

### 4.3 产品与展示

#### `categories`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| slug | TEXT | NOT NULL, UNIQUE |
| name | TEXT | NOT NULL |
| parent_id | TEXT | NULL，FK → categories(id) ON DELETE SET NULL，支持无限层级树形分类 |
| sort_order | INTEGER | NOT NULL DEFAULT 0 |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(parent_id)`。删除父分类时子分类 `parent_id` 置空成为顶级分类，关联产品 `category_id` 置空。

#### `products`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| slug | TEXT | NOT NULL, UNIQUE，`^[a-z0-9][a-z0-9-]{1,62}$` |
| name | TEXT | NOT NULL，1–120 字符 |
| summary | TEXT | NOT NULL DEFAULT ''，一句话介绍，≤ 300 字符 |
| description_md | TEXT | NOT NULL DEFAULT ''，Markdown 原文 |
| type | TEXT | NOT NULL，CHECK IN ('firmware','image','app','pc','cli') |
| status | TEXT | NOT NULL DEFAULT 'draft'，CHECK IN ('draft','published','archived') |
| category_id | TEXT | NULL, FK → categories(id) ON DELETE SET NULL |
| cover_file_id | TEXT | NULL, FK → files(id) ON DELETE SET NULL |
| video_file_id | TEXT | NULL，主视频；FK → files(id) ON DELETE SET NULL |
| video_poster_file_id | TEXT | NULL，视频封面；FK → files(id) ON DELETE SET NULL |
| featured | BOOLEAN | NOT NULL DEFAULT 0，是否“优秀作品” |
| featured_rank | INTEGER | NOT NULL DEFAULT 0，越小越靠前 |
| hidden | BOOLEAN | NOT NULL DEFAULT FALSE，隐藏产品不在首页/列表/检索页展示，仅可通过详情直链（slug 或产品 id）访问 |
| app_key | TEXT | NOT NULL, UNIQUE，`ak_` + 20 位 base62 |
| app_secret | TEXT | NOT NULL，`as_` + 43 位 base64url（32 字节随机），可轮换 |
| signing_public_key | TEXT | NULL，可选 Ed25519 公钥（PEM/base64），用于客户端校验制品签名 |
| require_client_signature | BOOLEAN | NOT NULL DEFAULT 0，是否强制客户端请求 HMAC 签名 |
| like_count | BIGINT | NOT NULL DEFAULT 0，CHECK ≥ 0 |
| view_count | BIGINT | NOT NULL DEFAULT 0，CHECK ≥ 0 |
| download_count | BIGINT | NOT NULL DEFAULT 0，CHECK ≥ 0 |
| hot_score | REAL / DOUBLE | NOT NULL DEFAULT 0 |
| published_at | BIGINT | NULL，从 draft 变为 published（首次上架/重新上架）时写入 |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(status, featured, featured_rank)`、`(status, published_at)`、`(status, hot_score)`、`(category_id)`、`(type, status)`、`(status, hidden, published_at)`。公开首页、列表与检索统一过滤 `status = 'published' AND hidden = FALSE`；已归档产品可由管理员重新发布。
搜索：`LOWER(name) LIKE ? ESCAPE '\'` 或 `LOWER(summary) LIKE ?`，输入长度 ≤ 64，转义 `%`、`_`、`\`。首期不使用 SQLite FTS5 / PostgreSQL 全文索引，保持双库一致；后续可通过独立表/索引扩展。

#### `product_tags`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| product_id | TEXT | FK → products(id) ON DELETE CASCADE |
| tag | TEXT | 1–32 字符，小写化存储 |
| PK | (product_id, tag) | 复合主键 |

索引：`(tag)`。

#### `product_media`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| kind | TEXT | NOT NULL，CHECK IN ('image','video') |
| file_id | TEXT | NOT NULL, FK → files(id) ON DELETE RESTRICT |
| poster_file_id | TEXT | NULL，视频封面；FK → files(id) ON DELETE SET NULL |
| alt_text | TEXT | NOT NULL DEFAULT '' |
| sort_order | INTEGER | NOT NULL DEFAULT 0 |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(product_id, sort_order)`。

### 4.4 通道、发布与制品

#### `channels`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| slug | TEXT | NOT NULL，如 `stable`、`beta`、`canary`；`^[a-z0-9][a-z0-9-]{0,31}$` |
| name | TEXT | NOT NULL，如“稳定版” |
| description | TEXT | NOT NULL DEFAULT '' |
| is_default | BOOLEAN | NOT NULL DEFAULT 0，每个产品至多一个默认通道 |
| sort_order | INTEGER | NOT NULL DEFAULT 0 |
| created_at / updated_at | BIGINT | NOT NULL |
| UNIQUE | (product_id, slug) | |

新建产品时自动创建默认通道 `stable`（`is_default = 1`）。

#### `releases`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| channel_id | TEXT | NOT NULL, FK → channels(id) ON DELETE CASCADE |
| version | TEXT | NOT NULL，SemVer 2.0 规范字符串（不带前缀 `v`，如 `1.2.0-beta.1`） |
| platform | TEXT | NOT NULL，自由文本建议值：`android` `ios` `windows` `linux` `macos` `firmware` `generic` |
| arch | TEXT | NOT NULL，建议值：`x86_64` `arm64` `armv7` `any` |
| title | TEXT | NOT NULL DEFAULT '' |
| notes_md | TEXT | NOT NULL DEFAULT ''，更新日志 Markdown |
| status | TEXT | NOT NULL DEFAULT 'draft'，CHECK IN ('draft','published','yanked') |
| mandatory | BOOLEAN | NOT NULL DEFAULT 0，强制升级 |
| min_supported_version | TEXT | NULL，低于该版本必须升级到当前发布 |
| rollout_percent | INTEGER | NOT NULL DEFAULT 100，CHECK 0–100，灰度比例 |
| published_at | BIGINT | NULL，发布时写入 |
| created_at / updated_at | BIGINT | NOT NULL |
| UNIQUE | (channel_id, version, platform, arch) | |

索引：`(product_id, status, published_at)`、`(channel_id, platform, arch, status, version)`。
规则：同一通道、平台、架构下，SemVer 更高的 `published` 版本被视为较新；`yanked` 不再下发但已下载客户端不受影响；`draft` 对外不可见。

#### `release_artifacts`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| release_id | TEXT | NOT NULL, FK → releases(id) ON DELETE CASCADE |
| file_id | TEXT | NULL，FK → files(id) ON DELETE RESTRICT；与 `external_url` 二选一 |
| external_url | TEXT | NULL，外部 http/https 制品链接；与 `file_id` 二选一（CHECK 保证至少一项非空） |
| name | TEXT | NOT NULL，下载展示文件名（如 `fw-1.2.0.bin`） |
| kind | TEXT | NOT NULL，CHECK IN ('installer','firmware','image','archive','checksum','signature','other') |
| size_bytes | BIGINT | NOT NULL，上传文件冗余自 files（外部链接可由管理员填写，默认 0） |
| sha256 | TEXT | NOT NULL，上传文件冗余自 files（外部链接可选填写 64 位十六进制，默认空串） |
| signature | TEXT | NULL，可选 Ed25519 签名（如 `ed25519:<base64>`，对 sha256 摘要签名） |
| sort_order | INTEGER | NOT NULL DEFAULT 0 |
| download_count | BIGINT | NOT NULL DEFAULT 0，CHECK ≥ 0（外部链接下载不经本站计数） |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(release_id, sort_order)`、`(file_id)`。发布时同一 release 下的制品文件置为 `public`。每个发布至少允许 0 个制品存在（草稿阶段），**发布时要求至少 1 个制品**（校验层强制执行）。

### 4.5 设备、心跳与指标

#### `devices`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| device_id | TEXT | NOT NULL，客户端生成并持久化的 UUID/随机串（8–64 字符，`^[A-Za-z0-9._:-]+$`） |
| platform | TEXT | NOT NULL |
| arch | TEXT | NOT NULL |
| os_version | TEXT | NULL |
| channel_id | TEXT | NULL, FK → channels(id) ON DELETE SET NULL |
| current_version | TEXT | NULL |
| first_seen_at | BIGINT | NOT NULL |
| installed_at | BIGINT | NOT NULL，最近一次安装时间 |
| last_seen_at | BIGINT | NOT NULL，最近心跳时间 |
| uninstalled_at | BIGINT | NULL，非 NULL 表示当前已卸载 |
| last_ip_hash | TEXT | NULL，IP 加盐哈希，仅用于粗粒度分析 |
| created_at / updated_at | BIGINT | NOT NULL |
| UNIQUE | (product_id, device_id) | |

索引：`(product_id, last_seen_at)`（在线统计）、`(product_id, uninstalled_at)`（安装量）、`(product_id, current_version)`、`(product_id, channel_id)`。
口径：
- **实时在线**：`uninstalled_at IS NULL AND last_seen_at >= now - online_window_ms`（默认 300 秒）。
- **当前安装量**：`uninstalled_at IS NULL AND installed_at IS NOT NULL`。
- **累计安装量**：`device_events` 中 `event_type = 'install'` 的记录数（重装会再计一次）。

#### `device_events`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| device_id | TEXT | NOT NULL，客户端 device_id 文本（不引用 devices.id） |
| event_type | TEXT | NOT NULL，CHECK IN ('install','uninstall','upgrade') |
| from_version | TEXT | NULL |
| to_version | TEXT | NULL |
| occurred_at | BIGINT | NOT NULL，事件发生时间（服务端接收时间） |
| created_at | BIGINT | NOT NULL |

索引：`(product_id, occurred_at)`、`(product_id, device_id)`、`(product_id, event_type, occurred_at)`。心跳不写入本表；保留期默认 180 天，由清理任务按批删除。

#### `metrics_hourly`

按产品、小时桶聚合，支撑后台趋势图。桶起点为 UTC 整点毫秒。

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| product_id | TEXT | FK → products(id) ON DELETE CASCADE |
| bucket_start_ms | BIGINT | UTC 整点毫秒 |
| views | BIGINT | NOT NULL DEFAULT 0 |
| likes_delta | BIGINT | NOT NULL DEFAULT 0（点赞 +1，取消 -1） |
| downloads | BIGINT | NOT NULL DEFAULT 0 |
| new_installs | INTEGER | NOT NULL DEFAULT 0 |
| uninstalls | INTEGER | NOT NULL DEFAULT 0 |
| online_sum | BIGINT | NOT NULL DEFAULT 0，每分钟在线采样之和 |
| online_samples | INTEGER | NOT NULL DEFAULT 0，采样次数 |
| peak_online | INTEGER | NOT NULL DEFAULT 0 |
| PK | (product_id, bucket_start_ms) | |

`online_avg = online_sum / online_samples`（展示时计算）。保留 30 天，后台任务滚动聚合到 `metrics_daily` 后清理旧数据。

#### `metrics_daily`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| day_start_ms | BIGINT | UTC 零点毫秒 |
| views | BIGINT | NOT NULL DEFAULT 0 |
| likes_delta | BIGINT | NOT NULL DEFAULT 0 |
| downloads | BIGINT | NOT NULL DEFAULT 0 |
| new_installs | INTEGER | NOT NULL DEFAULT 0 |
| uninstalls | INTEGER | NOT NULL DEFAULT 0 |
| peak_online | INTEGER | NOT NULL DEFAULT 0 |
| avg_online | REAL / DOUBLE | NOT NULL DEFAULT 0 |
| PK | (product_id, day_start_ms) | |

保留 730 天。

### 4.6 互动数据

#### `likes`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| product_id | TEXT | NOT NULL, FK → products(id) ON DELETE CASCADE |
| visitor_id | TEXT | NOT NULL，访客本地随机 UUID |
| ip_hash | TEXT | NULL |
| created_at | BIGINT | NOT NULL |
| UNIQUE | (product_id, visitor_id) | |

索引：`(product_id, created_at)`。取消点赞删除对应行。

浏览计数不建原始流水表（隐私与写放大考虑）：内存聚合后更新 `products.view_count` 与 `metrics_hourly.views` / `metrics_daily.views`。

### 4.7 开屏广告与安全通知

#### `splash_ads`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| name | TEXT | NOT NULL，后台备注名 |
| product_id | TEXT | NULL，NULL 表示所有产品；FK → products(id) ON DELETE CASCADE |
| platform | TEXT | NULL，NULL 表示不限 |
| channel_id | TEXT | NULL，NULL 表示不限；FK → channels(id) ON DELETE SET NULL |
| min_version | TEXT | NULL，SemVer 下界（含） |
| max_version | TEXT | NULL，SemVer 上界（含） |
| media_type | TEXT | NOT NULL，CHECK IN ('image','video') |
| media_file_id | TEXT | NOT NULL, FK → files(id) ON DELETE RESTRICT |
| click_url | TEXT | NULL，点击跳转链接，仅允许 http/https |
| start_at | BIGINT | NULL，开始时间（含） |
| end_at | BIGINT | NULL，结束时间（不含） |
| weight | INTEGER | NOT NULL DEFAULT 100，CHECK 1–10000，加权随机 |
| priority | INTEGER | NOT NULL DEFAULT 0，越大越优先 |
| enabled | BOOLEAN | NOT NULL DEFAULT 1 |
| impression_count | BIGINT | NOT NULL DEFAULT 0 |
| click_count | BIGINT | NOT NULL DEFAULT 0 |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(enabled, product_id, start_at, end_at)`。定向匹配规则见 [05-client-protocol.md](./05-client-protocol.md)。

#### `notices`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| title | TEXT | NOT NULL |
| content_md | TEXT | NOT NULL |
| severity | TEXT | NOT NULL，CHECK IN ('info','warning','critical') |
| product_id | TEXT | NULL，NULL 表示所有产品；FK → products(id) ON DELETE CASCADE |
| platform | TEXT | NULL |
| channel_id | TEXT | NULL；FK → channels(id) ON DELETE SET NULL |
| min_version / max_version | TEXT | NULL |
| start_at / end_at | BIGINT | NULL |
| pinned | BOOLEAN | NOT NULL DEFAULT 0 |
| requires_ack | BOOLEAN | NOT NULL DEFAULT 0 |
| enabled | BOOLEAN | NOT NULL DEFAULT 1 |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(enabled, severity, start_at, end_at)`。

#### `notice_acks`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| notice_id | TEXT | FK → notices(id) ON DELETE CASCADE |
| device_id | TEXT | 客户端 device_id 文本 |
| acked_at | BIGINT | NOT NULL |
| PK | (notice_id, device_id) | |

### 4.8 Open API 与审计

#### `api_keys`

面向 AI 助手 / CI / 脚本的机器访问密钥。

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| name | TEXT | NOT NULL，用途标签（如 “AI 助手-固件上传”） |
| key_prefix | TEXT | NOT NULL, UNIQUE，前 12 字符（如 `ahk_ab12cd34`），用于 UI 展示与查找 |
| key_hash | TEXT | NOT NULL，完整 Token 的 SHA-256（hex），不存明文 |
| scopes_json | TEXT | NOT NULL，作用域数组 JSON，如 `["uploads:write","releases:write"]` |
| expires_at | BIGINT | NULL，过期时间；NULL 表示不过期（不建议） |
| last_used_at | BIGINT | NULL |
| last_used_ip_hash | TEXT | NULL |
| revoked_at | BIGINT | NULL，非 NULL 即已吊销 |
| created_at / updated_at | BIGINT | NOT NULL |

索引：`(key_prefix)`、`(revoked_at, expires_at)`。完整 Token 仅在创建响应中出现一次，格式 `ahk_<base64url(32 字节随机)>`。

作用域定义（详见 09）：

| 作用域 | 含义 |
|---|---|
| `products:read` | 读取产品（含草稿） |
| `products:write` | 创建/更新产品草稿与媒体引用 |
| `channels:write` | 创建/更新/删除通道 |
| `uploads:write` | 上传文件、查询上传状态 |
| `releases:read` | 读取发布与制品（含草稿） |
| `releases:write` | 创建/更新发布草稿、挂载/卸载制品、删除草稿 |
| `releases:publish` | 发布 / 撤回版本（`publish` / `yank`） |
| `products:publish` | 产品上架（草稿 / 已归档产品恢复发布） |
| `ads:write` | 开屏广告管理（可选扩展） |
| `notices:write` | 安全通知管理（可选扩展） |
| `metrics:read` | 读取设备与指标统计 |

#### `idempotency_keys`

用于 Open API 创建类/发布类写操作的幂等重试（`Idempotency-Key` 请求头）。

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| actor | TEXT | NOT NULL，如 `api_key:<id>` |
| idempotency_key | TEXT | NOT NULL，客户端提供，8–128 字符 |
| method | TEXT | NOT NULL |
| path | TEXT | NOT NULL |
| request_hash | TEXT | NOT NULL，请求体 SHA-256 |
| response_status | INTEGER | NOT NULL |
| response_body | TEXT | NOT NULL |
| created_at | BIGINT | NOT NULL |
| expires_at | BIGINT | NOT NULL，默认 24 小时 |
| PK | (actor, idempotency_key, method, path) | |

同 Key 但 `request_hash` 不同返回 `409 IDEMPOTENCY_CONFLICT`；过期由后台任务清理。

#### `audit_logs`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| id | TEXT | PK |
| actor_type | TEXT | NOT NULL，CHECK IN ('admin','api_key','system') |
| actor_id | TEXT | NULL，管理员 id 或 API Key id |
| action | TEXT | NOT NULL，如 `product.create`、`release.publish`、`upload.complete` |
| resource_type | TEXT | NOT NULL，如 `product`、`release`、`api_key` |
| resource_id | TEXT | NULL |
| summary | TEXT | NOT NULL，可读摘要 |
| detail_json | TEXT | NULL，脱敏后的变更详情（禁止记录密码、密钥明文、Cookie） |
| ip_hash | TEXT | NULL |
| created_at | BIGINT | NOT NULL |

索引：`(created_at)`、`(actor_type, actor_id, created_at)`、`(resource_type, resource_id)`。保留 365 天。

### 4.9 其他

#### `settings`

| 字段 | 类型 | 约束 / 说明 |
|---|---|---|
| key | TEXT | PK，点分命名，如 `hot.like_weight` |
| value_json | TEXT | NOT NULL |
| updated_at | BIGINT | NOT NULL |

系统设置键（首期）：

| key | 默认值 | 说明 |
|---|---|---|
| `site.name` | `AppHub` | 站点名称 |
| `hot.like_weight` | `5.0` | 热度：点赞权重 |
| `hot.view_weight` | `1.0` | 热度：浏览权重 |
| `hot.download_weight` | `3.0` | 热度：下载权重 |
| `hot.gravity` | `1.5` | 热度：时间衰减指数 |
| `hot.recompute_interval_sec` | `300` | 热度重算周期 |

其余运行参数（监听地址、数据库 URL、对外基地址 `server.public_base_url`、在线窗口、上传上限、限流阈值等）属于启动配置（TOML/环境变量），不放数据库，便于启动前生效。

## 5. 热度算法

“最火作品”按 `products.hot_score` 倒序排列。定义：

```text
age_hours = max(0, (now_ms - published_at) / 3_600_000)
hot_score = (w_like * like_count + w_view * view_count + w_download * download_count)
            / (age_hours + 2) ^ gravity
```

- 默认 `w_like = 5.0`、`w_view = 1.0`、`w_download = 3.0`、`gravity = 1.5`，存于 `settings`，可在后台调整。
- 重算时机：后台任务每 5 分钟重算所有 `status = 'published'` 的产品；产品发布、取消发布时立即重算单个产品。
- `age_hours` 基于 `published_at`（产品从草稿变为已发布/重新上架时更新；发布新版本默认不更新 `published_at`），产品长期未更新会自然衰减；后台可在产品编辑中选择“重新上架”以刷新上架时间。
- 首页三榜口径：
  - **优秀作品**：`status = 'published' AND featured = 1`，按 `featured_rank ASC, published_at DESC` 排序，默认取 8 个；
  - **最新作品**：`status = 'published'`，按 `published_at DESC` 排序；
  - **最火作品**：`status = 'published'`，按 `hot_score DESC, published_at DESC` 排序。

## 6. 数据一致性与后台任务

| 任务 | 周期 | 内容 |
|---|---|---|
| 浏览计数 flush | 每 5 秒或累计 100 次 | 内存计数累加到 `products.view_count` 及当前小时指标桶 |
| 在线采样 | 每 60 秒 | 对每个 `published` 产品统计在线数，写入 `metrics_hourly` 的 `online_sum` / `online_samples` / `peak_online` |
| 指标聚合 | 每 15 分钟 | 小时桶 → 天桶（完成的小时）；清理 30 天前小时桶 |
| 热度重算 | 每 5 分钟 | 按公式更新 `products.hot_score` |
| 上传清理 | 每小时 | `upload_sessions` 过期（>24h）置 `expired`，删除对应临时分片目录 |
| 会话清理 | 每小时 | 删除过期 `admin_sessions`、`idempotency_keys` |
| 事件清理 | 每天 | 删除超过 180 天的 `device_events`、365 天的 `audit_logs` |
| 文件孤儿清理 | 每天（可选开关） | 删除无任何引用且创建超过 24 小时的私有文件（谨慎，默认仅报告不删除） |

关键事务：
- 发布 release：校验 + 更新 release 状态 + 标记制品文件 public + 写审计日志，同一事务。
- 点赞：插入 `likes` 与 `products.like_count + 1` 同一事务；冲突时不增加计数。
- 发布时对默认通道的选择、唯一性校验均在事务内完成。
