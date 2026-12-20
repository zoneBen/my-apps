# 03 API 设计

## 1. 通用约定

### 1.1 基础

- 协议：HTTP/1.1、HTTP/2（反向代理提供 HTTPS 时）。请求与响应默认 `application/json; charset=utf-8`；文件上传/下载除外。
- 路径前缀：`/api/v1/{public|admin|client|open}`。版本通过路径管理，破坏性变更发布 `/api/v2` 并保留旧版本过渡期。
- 时间：请求/响应中的时间为 UTC 毫秒整数；客户端展示时本地化。
- ID：字符串 UUIDv7。
- 请求追踪：服务端为每个请求生成 `request_id`，响应头 `X-Request-ID` 返回；客户端可传入合法 `X-Request-ID` 便于串联，非法则忽略。
- 分页：查询参数 `page`（默认 1，≥1）、`page_size`（默认 20，最大 100）；响应 `meta.pagination = { page, page_size, total, total_pages }`。
- 排序：`sort` 白名单枚举（如 `latest|hot|likes|views|downloads`），禁止拼接原始 SQL。
- 条件 GET：列表与详情响应带 `ETag`（可选）；首期以 `Cache-Control` 为主。

### 1.2 响应信封

成功（HTTP 2xx）：

```json
{
  "success": true,
  "data": { },
  "error": null,
  "meta": {
    "request_id": "0193b8f0-...",
    "pagination": { "page": 1, "page_size": 20, "total": 42, "total_pages": 3 }
  }
}
```

分页信息仅列表接口出现；非分页接口 `meta` 只含 `request_id`。

失败（HTTP 4xx/5xx）：

```json
{
  "success": false,
  "data": null,
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "字段校验失败",
    "details": [
      { "field": "version", "message": "必须是合法的 SemVer 版本号" }
    ]
  },
  "meta": { "request_id": "0193b8f0-..." }
}
```

- `message` 面向用户/调用方可读，不泄露堆栈、SQL、文件系统路径等内部细节；详细原因只写日志（带 `request_id`）。
- `details` 结构随错误码而定，可为 `null` 或对象/数组。

### 1.3 错误码

| HTTP | code | 场景 |
|---|---|---|
| 400 | `BAD_REQUEST` | 请求格式错误、无法解析 |
| 422 | `VALIDATION_ERROR` | 字段校验失败（`details` 给出字段级错误） |
| 401 | `UNAUTHORIZED` | 未登录 / 会话过期 / API Key 无效 |
| 401 | `APP_KEY_INVALID` | 客户端 `X-App-Key` 不存在或产品不可用 |
| 401 | `SIGNATURE_INVALID` | 客户端 HMAC 签名错误 / 时间戳超窗 / nonce 重放 |
| 403 | `FORBIDDEN` | 已认证但无权限（如 API Key 缺少作用域） |
| 403 | `CSRF_INVALID` | 管理端 CSRF Token 缺失或不匹配 |
| 404 | `NOT_FOUND` | 资源不存在或对当前访问者不可见 |
| 405 | `METHOD_NOT_ALLOWED` | 方法不支持 |
| 409 | `CONFLICT` | 唯一约束冲突（slug、版本、标签等） |
| 409 | `IDEMPOTENCY_CONFLICT` | 相同幂等键但请求内容不同 |
| 413 | `PAYLOAD_TOO_LARGE` | 超过体积上限 |
| 415 | `UNSUPPORTED_MEDIA_TYPE` | Content-Type 不支持 |
| 422 | `CHECKSUM_MISMATCH` | 上传文件 size / sha256 校验失败 |
| 422 | `RELEASE_INCOMPLETE` | 发布缺少制品或版本不合法 |
| 429 | `RATE_LIMITED` | 触发限流，响应带 `Retry-After` |
| 500 | `INTERNAL_ERROR` | 未预期错误 |
| 503 | `SERVICE_UNAVAILABLE` | 启动中 / 依赖不可用 / 维护中 |

### 1.4 默认响应头与限流

- 所有响应：`X-Request-ID`、`X-Content-Type-Options: nosniff`、`X-Frame-Options: DENY`、`Referrer-Policy`。
- 管理端 Bearer/会话写请求检查 `Origin`（同源）。
- 限流基于窗口计数器（`tower_governor` 或自实现 Token Bucket），按以下维度独立计数：

| 范围 | 默认限制 |
|---|---|
| 管理端登录 | 5 次 / 分钟 / IP，连续失败 10 次锁定 15 分钟 |
| 公开点赞 | 10 次 / 分钟 / IP；同一访客对同一产品只能赞一次 |
| 公开浏览上报 | 60 次 / 分钟 / IP；同访客同产品每日最多计 1 次 |
| 公开文件下载 | 600 次 / 分钟 / IP（Range 请求按次计） |
| 客户端心跳 | 2 次 / 分钟 / 设备 |
| 客户端注册/升级/广告/通知 | 30 次 / 分钟 / 设备 |
| 客户端注册/卸载 | 10 次 / 分钟 / IP |
| Open API | 60 次 / 分钟 / Key；上传分片 600 次 / 分钟 / Key；可配置 |
| 其他 | 全局兜底 1200 次 / 分钟 / IP |

所有阈值可通过配置调整；反向代理后需配置 `server.trusted_proxies` 才信任 `X-Forwarded-For`（否则一律使用对端地址）。

### 1.5 幂等

- 自然幂等：`PUT` 分片、`POST heartbeat`（upsert）、`PUT` 管理资源、`DELETE` 资源。
- 唯一约束幂等：点赞 `UNIQUE(product_id, visitor_id)`，重复点赞返回当前状态。
- Open API 创建/发布类接口支持 `Idempotency-Key` 请求头（8–128 字符）：首次请求结果保存 24 小时，重复请求（同 actor、key、method、path、body 哈希）直接回放原响应；body 不同返回 `409 IDEMPOTENCY_CONFLICT`。详见 [09-open-api-ai.md](./09-open-api-ai.md)。

## 2. 认证与鉴权

### 2.1 管理端（面向浏览器）

- 登录：`POST /api/v1/admin/auth/login`，成功后 `Set-Cookie: apphub_session=<opaque>; Path=/; HttpOnly; SameSite=Lax; Secure`（纯 HTTP 内网部署可配置是否加 `Secure`，默认加）。
- 会话：服务端 `admin_sessions` 存 Token 的 SHA-256；绝对有效期 7 天，空闲 12 小时失效。
- CSRF：除 `GET/HEAD/OPTIONS` 外的管理端请求必须携带 `X-CSRF-Token`，值来自登录响应或 `GET /admin/auth/me`；会话 Cookie 与 Token 双校验 + `Origin` 校验。
- 密码策略：长度 ≥ 12，至少包含字母与数字（管理端创建时校验）；Argon2id（m=19456, t=2, p=1 或 OWASP 推荐档位）。
- 初始化：不设默认账号密码。安装后通过 CLI `apphub admin create --username admin` 交互输入密码（非交互场景读环境变量 `APPHUB_ADMIN_PASSWORD`），或 `admin reset-password` 重置。
- API Key 管理也走此会话鉴权；API Key 本身不能调用 `/admin/*`，只能调用 `/open/*`。

### 2.2 客户端（AppKey）

- 请求头：
  - `X-App-Key: ak_xxx`：产品标识，必须存在且产品非 `archived`；
  - `X-Device-Id: <uuid>`：客户端持久化设备 ID，注册与写操作必须提供；
  - 可选签名（当产品 `require_client_signature = 1` 时写操作必须）：
    - `X-Timestamp: <毫秒>`（与服务端时间偏差 ≤ 5 分钟）
    - `X-Nonce: <8–64 位随机串>`（5 分钟内不可重复）
    - `X-Signature: hex(HMAC-SHA256(app_secret, canonical))`
    - `canonical = timestamp + "\n" + nonce + "\n" + METHOD + "\n" + path + "\n" + hex(sha256(body))`
- 签名算法是防滥用/防篡改层，不是强身份认证（AppSecret 内置于客户端可能被提取）；固件/软件包完整性由制品 `sha256` + 可选 `signature` 保证。

### 2.3 Open API（API Key）

- 请求头：`Authorization: Bearer ahk_...`。
- 服务端按键前缀查找 `api_keys`，校验 SHA-256 哈希、`revoked_at IS NULL`、未过期、作用域包含所需 scope。
- 所有写操作记录审计日志（`actor_type = 'api_key'`）。
- 详见 [09-open-api-ai.md](./09-open-api-ai.md)。

### 2.4 匿名公开访问

- 无登录。点赞/浏览通过请求头 `X-Visitor-Id`（或请求体 `visitor_id`）携带本地生成的 UUID；服务端校验格式 `^[0-9a-fA-F-]{16,64}$`，不合法返回 `422 VALIDATION_ERROR`。
- 服务端记录 IP 加盐哈希用于限流与防刷，不保存原始 IP（除非配置了审计需求）。

## 3. 公开接口 `/api/v1/public`

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/home` | 首页三榜：`featured`、`latest`、`hot` 各返回精简产品卡片；可选 `limit`（默认 8，最大 20） |
| GET | `/products` | 列表/搜索：`q`、`type`、`category`（slug）、`tag`、`sort`（`latest` 默认 / `hot` / `likes` / `views` / `downloads`）、`featured`、分页 |
| GET | `/products/{slug}` | 产品详情：路径参数支持产品 slug 或产品 id；隐藏产品仅可通过详情直链访问。返回基本信息、Markdown 详情、媒体、标签、统计、主发布通道摘要、版本列表（可选）与 `related_products`（仅已发布且未隐藏的关联产品卡片） |
| GET | `/products/{slug}/releases` | 已发布版本列表：可选 `platform`、`arch`、`channel`、分页；不含草稿/已撤回 |
| POST | `/products/{slug}/view` | 浏览上报；头 `X-Visitor-Id`；返回 204 或当前计数 |
| POST | `/products/{slug}/like` | 点赞；头 `X-Visitor-Id`；幂等；返回 `{ liked, like_count }` |
| DELETE | `/products/{slug}/like` | 取消点赞；头 `X-Visitor-Id`；返回 `{ liked, like_count }` |
| GET | `/categories` | 分类列表 |
| GET | `/files/{id}` | 公开文件内容；仅 `visibility = public`；支持 `Range`；`?download=1` 强制 `Content-Disposition: attachment` |

**产品卡片字段**（`ProductCard`）：`id, slug, name, summary, type, cover_url, video_url, video_poster_url, category { id, slug, name } | null, tags, like_count, view_count, download_count, featured, published_at, latest_version`（`latest_version` 为默认通道最新已发布版本，可空）。

**详情字段**：卡片字段 + `description_md, gallery [{ kind, url, poster_url, alt }], releases_summary [{ channel, version, platform, arch, published_at }], related_products [ProductCard], created_at, updated_at`。

**列表搜索**：`q` 对 `name` / `summary` 做不区分大小写的子串匹配（`%`、`_` 转义），长度 ≤ 64；带索引字段的过滤先做，`LIKE` 仅作最后过滤。空结果正常返回。

**文件下载**：
- 服务端校验文件存在且 public；`Content-Type` 取存储值；`Content-Disposition` 文件名做 RFC 5987 编码转义；禁止路径拼接。
- `Range: bytes=start-end` 返回 `206 Partial Content`、`Content-Range`、`Accept-Ranges: bytes`；并发下载使用流式响应，不整文件读入内存。
- 下载计数：对 `release_artifacts.file_id` 命中时异步累加 `download_count`（制品与产品），并写入当前小时指标桶；图片/视频展示请求不计下载。

## 4. 管理接口 `/api/v1/admin`

除认证接口外均需管理员会话 + CSRF（写操作）。以下列出资源与关键操作，请求/响应字段以数据模型为准。

### 4.1 认证

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | `/auth/login` | `{ username, password }` → 设置 Cookie，返回 `{ admin, csrf_token }` |
| POST | `/auth/logout` | 删除当前会话并清 Cookie |
| GET | `/auth/me` | 当前管理员信息、`csrf_token` |
| PUT | `/auth/password` | `{ current_password, new_password }`；成功后使其他会话失效 |

### 4.2 产品、媒体、分类

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/products` | 管理列表：`q`、`status`、`type`、`featured`、分页；含草稿/归档 |
| POST | `/products` | 创建产品（默认 draft，自动生成 AppKey/AppSecret 与默认 `stable` 通道）；`slug` 唯一冲突返回 409 |
| GET | `/products/{id}` | 产品完整信息（含隐藏字段；AppSecret 不回显，仅返回掩码） |
| PUT | `/products/{id}` | 全量更新可编辑字段（不含计数、AppKey）；支持 `hidden` 隐藏开关与 `related_product_ids` 多选单向关联产品（最多 50 个），详情返回当前产品的 `related_products` 摘要 |
| DELETE | `/products/{id}` | 归档（`status=archived`）并下架；物理删除仅允许无发布记录且无设备的草稿产品 |
| POST | `/products/{id}/publish` | 校验至少有一个已发布版本或封面后上架为 `published`，写 `published_at`；草稿与已归档产品均可发布（恢复发布） |
| POST | `/products/{id}/unpublish` | 下架为 `draft`（保留数据） |
| PUT | `/products/{id}/featured` | `{ featured, featured_rank }` |
| GET | `/products/{id}/app-key` | 查看 AppKey（掩码/完整）与签名要求 |
| POST | `/products/{id}/app-key/rotate` | 轮换 AppSecret（返回新值一次）；旧密钥立即失效 |
| PUT | `/products/{id}/signing-key` | 设置/清除客户端验签公钥 |
| GET/POST | `/categories` | 分类列表 / 新建 `{ slug, name, sort_order, parent_id? }`（返回扁平列表含 `parent_id`，前端递归构建任意层级树） |
| PUT/DELETE | `/categories/{id}` | 更新（校验上级存在且不能移动到自身或子分类下）/ 删除（子分类 `parent_id` 与产品 `category_id` 置空） |

媒体管理通过上传文件后绑定 `file_id` 完成：产品更新接口接收 `cover_file_id`、`video_file_id`、`video_poster_file_id`、`media: [{ kind, file_id, poster_file_id, alt_text, sort_order }]`；服务层校验文件存在并属于允许的 `purpose`。

### 4.3 通道、发布与制品

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/products/{id}/channels` | 通道列表 |
| POST | `/products/{id}/channels` | 新建通道 `{ slug, name, description, is_default, sort_order }`；设默认时自动取消其他默认 |
| PUT | `/channels/{id}` | 更新通道；不可删除默认通道（需先转移默认） |
| DELETE | `/channels/{id}` | 删除非默认且无发布记录的通道；否则 409 |
| GET | `/products/{id}/releases` | 发布列表：`channel_id`、`platform`、`arch`、`status`、分页 |
| POST | `/products/{id}/releases` | 创建发布草稿 `{ channel_id, version, platform, arch, title, notes_md, artifacts?: [{ file_id 或 url, name, kind, signature?, sort_order?, sha256?, size_bytes? }] }`；制品来源二选一（上传文件或外部 http/https 链接）；唯一约束冲突 409 |
| GET | `/releases/{id}` | 发布详情 + 制品列表 |
| PUT | `/releases/{id}` | 更新草稿（已发布版本仅允许更新 title、notes_md（审计记录）与 `yanked` 操作；版本号/通道/平台/架构不可改） |
| DELETE | `/releases/{id}` | 仅允许删除草稿发布 |
| POST | `/releases/{id}/artifacts` | 挂载制品 `{ file_id 或 url, name, kind, signature?, sha256?, size_bytes? }`；响应含 `is_external` / `external_url`，外部链接 `file_url` 即外链地址 |
| PUT | `/releases/{id}/artifacts/{artifactId}` | 修改制品名称/排序/签名 |
| DELETE | `/releases/{id}/artifacts/{artifactId}` | 仅草稿可移除制品；移除后文件转回 private（若无其他公开引用） |
| POST | `/releases/{id}/publish` | 校验制品 ≥ 1、版本合法 → `published`、写 `published_at`、制品文件置 public、重算热度、审计 |
| POST | `/releases/{id}/yank` | 置 `yanked`，停止下发新升级；已发布客户端不受影响 |

### 4.4 文件与分片上传

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | `/uploads/init` | 初始化分片上传（见 4.5） |
| GET | `/uploads/{uploadId}` | 查询上传进度（已上传分片索引列表、状态、过期时间） |
| PUT | `/uploads/{uploadId}/chunks/{index}` | 上传单个分片（`application/octet-stream`）；幂等覆盖 |
| POST | `/uploads/{uploadId}/complete` | 合并并校验整文件；成功返回 `file_id` |
| DELETE | `/uploads/{uploadId}` | 取消上传，清理临时分片 |
| GET | `/files/{id}` | 下载/预览任意文件（含私有）；支持 Range |
| DELETE | `/files/{id}` | 仅删除无引用的私有文件 |

### 4.5 分片上传协议

**1) 初始化** `POST /api/v1/admin/uploads/init`

```json
{
  "filename": "fw-1.3.0.bin",
  "content_type": "application/octet-stream",
  "size_bytes": 536870912,
  "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
  "chunk_size": 8388608,
  "purpose": "artifact"
}
```

响应：

```json
{
  "success": true,
  "data": {
    "upload_id": "0193b8f0-...",
    "chunk_size": 8388608,
    "total_chunks": 64,
    "uploaded_chunks": [],
    "expires_at": 1760000000000
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

约束：`size_bytes` 1 B – 4 GiB（`upload.max_size_bytes` 可配）；`chunk_size` 缺省 8 MiB，范围 1–64 MiB；最后一片长度 ≤ `chunk_size`；`total_chunks ≤ 10000`；`filename` 仅取 basename，长度 ≤ 255；`content_type` 合法 MIME。

**2) 上传分片** `PUT /api/v1/admin/uploads/{uploadId}/chunks/{index}`

- `index` 从 0 开始；请求体为原始字节（非 multipart），`Content-Type: application/octet-stream`，`Content-Length` ≤ `chunk_size`。
- 服务端写入 `data/uploads/tmp/{uploadId}/{index}.part`（先写临时文件再原子重命名），返回 `204`；同索引重复上传视为覆盖，可安全重试。
- 支持并发上传（前端建议 3 并发）；会话过期或已取消返回 `404/409`。

**3) 查询进度** `GET /api/v1/admin/uploads/{uploadId}` → `{ upload_id, status, total_chunks, uploaded_chunks, expires_at }`，用于断点续传（客户端比较本地已上传集合，缺失项重传）。

**4) 完成** `POST /api/v1/admin/uploads/{uploadId}/complete`

- 校验全部分片存在；按索引顺序流式合并到临时整文件，同时计算 SHA-256；与声明 `size_bytes`、`sha256` 比对。
- 一致：生成文件 ID，移动到 `data/files/{id前2位}/{id第3-4位}/{id}`（同文件系统原子 rename），插入 `files`（`visibility = private`），更新会话为 `completed`，返回 `{ file_id, file: { id, original_name, content_type, size_bytes, sha256, visibility } }`。
- 不一致：返回 `422 CHECKSUM_MISMATCH`，保留分片（会话仍为 `uploading`，允许重传错误分片后重试 complete）；合并临时文件清理。
- 完成操作幂等：已完成的会话再次调用返回同一 `file_id`。

**5) 取消** `DELETE /api/v1/admin/uploads/{uploadId}` → 置 `aborted` 并删除临时目录。

小文件（如封面图、小于 32 MiB 的制品）可先沿用同一分片流程（单片上传）；Open API 额外提供一次性 multipart 接口（见 09）。

### 4.6 开屏广告与安全通知

| 方法 | 路径 | 说明 |
|---|---|---|
| GET/POST | `/splash-ads` | 列表（`enabled`、`product_id`、分页）/ 创建 |
| GET/PUT/DELETE | `/splash-ads/{id}` | 详情 / 更新 / 删除 |
| GET/POST | `/notices` | 列表 / 创建 |
| GET/PUT/DELETE | `/notices/{id}` | 详情 / 更新 / 删除 |

创建/更新时校验 `min_version`/`max_version` 为合法 SemVer 且 `min <= max`；`media_file_id` 必须为已上传的 `image`/`video` 文件；启用中的广告/通知引用的文件自动置 public。定向匹配规则见 05。

### 4.7 设备、指标与看板

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/dashboard` | 全局概览：产品数、已发布数、实时在线总数、当前安装总数、今日新增安装、今日浏览/点赞/下载、待处理项（草稿发布数、即将过期通知/广告数） |
| GET | `/dashboard/live` | 各产品实时在线与当前安装量快照（轻量，供 10 秒轮询） |
| GET | `/products/{id}/stats/live` | 单产品实时在线、当前安装量、累计安装量、累计卸载 |
| GET | `/products/{id}/metrics` | 趋势：`from`、`to`（毫秒，默认近 7 天）、`interval=hour|day`；返回时间序列：views、likes_delta、downloads、new_installs、uninstalls、peak_online、avg_online |
| GET | `/products/{id}/devices` | 设备列表：`online=true|false`、`version`、`channel_id`、`q`（device_id）、分页 |
| GET | `/products/{id}/events` | 安装/卸载/升级事件列表（分页、时间范围） |
| GET | `/audit-logs` | 审计日志：`actor_type`、`action`、`resource_type`、时间范围、分页 |
| GET/PUT | `/settings` | 读取/批量更新 `settings` 白名单键 |
| GET/POST | `/api-keys` | API Key 列表 / 创建（明文仅创建响应返回一次） |
| DELETE | `/api-keys/{id}` | 吊销（置 `revoked_at`，立即生效） |
| GET | `/sessions`、DELETE `/sessions/{id}` | 查看并吊销管理员会话（可选） |

实时看板首期使用 10 秒轮询 `GET /dashboard/live` 与 `/products/{id}/stats/live`；不引入 WebSocket/SSE（后续可加）。

### 4.8 API 密钥管理

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api-keys` | 列表：`id, name, key_prefix, scopes, expires_at, last_used_at, revoked_at, created_at`（不返回明文与哈希） |
| POST | `/api-keys` | `{ name, scopes: [...], expires_at? }` → 返回一次 `token`（`ahk_...`）+ 记录；默认建议 `expires_at = now + 90 天` |
| DELETE | `/api-keys/{id}` | 吊销（幂等） |
| PUT | `/api-keys/{id}` | 更新名称、作用域、过期时间（不能重新启用已吊销密钥） |

预设作用域模板（创建时可选）：`AI 上传（仅草稿）` = `products:read, products:write, channels:write, uploads:write, releases:read, releases:write`；`AI 上传并可发布` = 上述 + `releases:publish`；`只读监控` = `products:read, releases:read, metrics:read`。

## 5. 客户端接口 `/api/v1/client`

完整语义与示例见 [05-client-protocol.md](./05-client-protocol.md)，接口清单：

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | `/devices/register` | 设备注册 / 重装：请求头 `X-Device-Id` 必需；body `{ platform, arch, os_version?, channel?, app_version }` |
| POST | `/devices/uninstall` | 卸载上报（`X-Device-Id` + AppKey） |
| POST | `/heartbeat` | 心跳：`{ app_version, channel?, platform, arch, os_version? }`；返回 `server_time`、`next_heartbeat_seconds` |
| POST | `/updates/check` | 升级检查：`{ current_version, channel?, platform, arch }`；返回可用更新或空 |
| GET | `/splash-ad` | 获取开屏广告（按产品/平台/通道/版本定向，返回单个或空）；支持 `Cache-Control: private, max-age=60` |
| POST | `/splash-ad/{id}/impression` | 广告展示计数 |
| GET | `/splash-ad/{id}/click` | 点击跳转（302 到 `click_url`，计数 +1；无 `click_url` 返回 204） |
| GET | `/notices` | 获取当前生效安全通知列表（含 `acked` 状态） |
| POST | `/notices/{noticeId}/ack` | 确认通知（需 `requires_ack` 的通知） |

## 6. Open API `/api/v1/open`

完整说明、工作流与安全边界见 [09-open-api-ai.md](./09-open-api-ai.md)。核心接口：

| 方法 | 路径 | 所需作用域 | 说明 |
|---|---|---|---|
| GET | `/openapi.json` | 无 | OpenAPI 3.1 描述（不含内部管理接口） |
| GET | `/me` | 任意有效 Key | 当前 Key 名称、作用域、过期时间 |
| GET | `/products` | `products:read` | 查询产品（含草稿）；`q`、`slug`、`type`、`status` |
| POST | `/products` | `products:write` | 创建产品草稿（若 slug 已存在返回 409 并附现有 id） |
| GET | `/products/{id}` | `products:read` | 产品详情 |
| PUT | `/products/{id}` | `products:write` | 更新产品信息/媒体引用 |
| GET | `/products/{id}/channels` | `products:read` 或 `releases:read` | 通道列表 |
| POST | `/products/{id}/channels` | `channels:write` | 创建通道 |
| GET | `/products/{id}/releases` | `releases:read` | 发布列表（含草稿） |
| POST | `/products/{id}/releases` | `releases:write` | 创建发布（可内联 `artifacts`）；`publish=true` 时需要 `releases:publish` |
| GET | `/releases/{id}` | `releases:read` | 发布详情 |
| PUT | `/releases/{id}` | `releases:write` | 更新草稿字段（`title`、`notes_md`、`mandatory`、`min_supported_version`、`rollout_percent`）；已发布版本不可改 |
| POST | `/releases/{id}/artifacts` | `releases:write` | 为草稿发布追加制品 `{ file_id, name, kind, signature? }` |
| DELETE | `/releases/{id}/artifacts/{artifactId}` | `releases:write` | 从草稿发布移除制品（发布后不可移除） |
| POST | `/releases/{id}/publish` | `releases:publish` | 发布（若无该作用域 → 403 `FORBIDDEN`） |
| POST | `/releases/{id}/yank` | `releases:publish` | 撤回 |
| POST | `/uploads` | `uploads:write` | 小文件一次性 `multipart/form-data` 上传（默认上限 256 MiB） |
| POST | `/uploads/init`、PUT `/uploads/{id}/chunks/{index}`、POST `/uploads/{id}/complete`、GET `/uploads/{id}` | `uploads:write` | 分片上传，语义与管理端一致 |
| GET | `/metrics/overview` | `metrics:read` | 产品与设备概览 |

## 7. 接口文档与类型生成

- 后端用 `utoipa` 为 `/api/v1/open/*`、`/api/v1/admin/*`、`/api/v1/client/*`、`/api/v1/public/*` 生成 OpenAPI 3.1 描述；`/api/v1/open/openapi.json` 仅暴露 `/open/*` 路径（面向 AI 助手与外部自动化），完整描述可在管理端或构建产物中导出。
- 前端不依赖手写类型：CI 中由 OpenAPI 生成 `web/src/api/schema.d.ts`（`openapi-typescript`），配合轻量 `fetch` 封装与 TanStack Query；如生成器引入不便，可退化为手写 `types.ts` + 契约测试，但需保持与后端 DTO 一致。
- 客户端协议以 [05-client-protocol.md](./05-client-protocol.md) 为准，OpenAPI 作为补充参考。

## 8. 向后兼容规则

- 新增字段向下兼容；不得重命名/删除已发布字段，除非升级主版本。
- 新增枚举值（如产品类型、错误码）时，客户端/前端必须容忍未知值（前端做兜底文案）。
- 排序默认值变化、分页上限调整视为行为变更，需在文档与更新日志中注明。
