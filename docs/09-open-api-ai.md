# 09 Open API 与 AI 助手自动上传

## 1. 目标

在不开放管理员账号的前提下，让 **AI 助手、CI 流水线、运维脚本** 通过稳定的 HTTP API + API Key 按需完成：

1. 查询产品（按 slug / 名称 / 类型）与通道；
2. 上传软件制品（小文件一次性上传，大文件分片断点续传）；
3. 创建或更新产品草稿、发布草稿并挂载制品；
4. 在获得明确授权（`releases:publish` 作用域）时发布或撤回发布；
5. 读取上传结果与基础指标用于确认。

设计取向：**默认最小权限（上传只能产出草稿，人工发布），需要全自动时显式授予发布权限**；全流程可审计、可限流、可吊销、可幂等重试，并同时适合人类阅读和 AI 工具调用。

## 2. 与客户端 AppKey 的区别

| 维度 | 客户端 AppKey（`ak_*`） | Open API Key（`ahk_*`） |
|---|---|---|
| 使用者 | 被托管的软件客户端 | AI 助手 / CI / 脚本 |
| 权限范围 | 仅 `/api/v1/client/*`（心跳、升级、广告、通知） | `/api/v1/open/*`（产品、上传、发布等） |
| 管理方式 | 每个产品一对，后台轮换 AppSecret | 后台创建多个，命名、作用域、过期时间、可吊销 |
| 传递方式 | `X-App-Key` 请求头 | `Authorization: Bearer ahk_...` |
| 机密性假设 | 内置于客户端，视为低敏感 | 视为高敏感凭据，只存哈希、仅显示一次 |

两组凭据互不通用：AppKey 不能调用 Open API，Open API Key 不能调用管理端会话接口或客户端上报接口。

## 3. API Key 生命周期

### 3.1 生成与存储

- 创建（仅管理员会话，`POST /api/v1/admin/api-keys`）：生成 32 字节 CSPRNG 随机值，编码为 `ahk_<base64url>`（约 47 字符）。
- 响应仅在创建时返回一次 `token`；数据库存 `key_prefix`（前 12 字符，用于展示与查找）与 `key_hash = SHA-256(token)`。
- 字段：名称、作用域集合、过期时间（建议默认创建后 90 天，可设为不过期但界面强提示）、`last_used_at`、`revoked_at`。
- 轮换：创建新 Key → 更新调用方 → 吊销旧 Key；**不支持**查看旧明文。

### 3.2 作用域

| 作用域 | 允许的操作 |
|---|---|
| `products:read` | 读取产品（含草稿）、通道、媒体引用 |
| `products:write` | 创建产品草稿、更新产品信息与媒体引用（产品上架需 `products:publish`；下架/归档/删除不在 Open API 提供） |
| `products:publish` | 产品上架（草稿或已归档产品恢复发布） |
| `channels:write` | 创建/更新通道 |
| `uploads:write` | 一次性上传、分片上传、查询/取消上传进度 |
| `releases:read` | 读取发布与制品（含草稿） |
| `releases:write` | 创建/更新发布草稿、挂载或移除制品、删除草稿 |
| `releases:publish` | 发布版本草稿、撤回（yank）已发布版本 |
| `ads:write` | 开屏广告管理（首期 Open API 可不实现，保留作用域） |
| `notices:write` | 安全通知管理（首期 Open API 可不实现，保留作用域） |
| `metrics:read` | 读取设备与指标概览 |

预设模板（创建 Key 时在管理界面一键选择）：

| 模板 | 作用域 | 适用场景 |
|---|---|---|
| **AI 上传（仅草稿）**（默认推荐） | `products:read, products:write, channels:write, uploads:write, releases:read, releases:write` | AI 按用户要求把构建产物上传成草稿，由管理员在后台审核发布 |
| **AI 上传并可发布** | 上述 + `releases:publish`（版本发布/撤回）+ `products:publish`（产品上架） | 受信任的自动化流水线/助手，要求端到端自动上线 |
| **只读监控** | `products:read, releases:read, metrics:read` | 看板/报表类脚本 |

- 调用接口缺少所需作用域时返回 `403 FORBIDDEN`，`details.required_scope` 指出缺哪个权限。
- 示例：`publish=true` 但 Key 无 `releases:publish` **必须返回 403，不得静默降级为草稿**（避免调用方误以为已发布）；调用产品上架接口缺少 `products:publish` 同样返回 403。版本发布权限与产品上架权限相互独立。

### 3.3 吊销与过期

- 管理员 `DELETE /api/v1/admin/api-keys/{id}` 吊销后立即生效（每次请求查库校验，不缓存鉴权结果）。
- `expires_at` 到期自动失效；`last_used_at` 每次鉴权成功时低频更新（可每 60 秒更新一次以减少写入）。
- 管理界面显示前缀、名称、作用域、最近使用时间与状态，支持按名称筛选。

## 4. 认证与通用约定

- 请求头：`Authorization: Bearer ahk_...`；禁止通过查询参数传递 Token。
- 响应信封、错误码、分页、`X-Request-ID` 与 [03-api-design.md](./03-api-design.md) 一致。
- 限流：默认 60 次/分钟/Key；上传分片 600 次/分钟/Key；超限返回 `429` + `Retry-After`。限流按 Key 独立计数，不影响管理端。
- **幂等**：`POST /open/products`、`POST /open/products/{id}/releases`、`POST /open/releases/{id}/publish`、`POST /open/uploads/{id}/complete` 支持 `Idempotency-Key` 请求头（8–128 字符，建议 UUID）。同一 Key 相同 Key + 方法 + 路径 + 请求体哈希在 24 小时内返回首次响应；同 Key 不同请求体返回 `409 IDEMPOTENCY_CONFLICT`。
- 请求追踪：调用方可自带 `X-Request-Id`，响应与审计日志均记录。
- OpenAPI 描述：`GET /api/v1/open/openapi.json`（无需认证，仅包含 `/api/v1/open/*` 接口、schema、示例与安全定义）。AI 助手应先读取该描述以获取最新参数结构。

## 5. 接口清单

### 5.1 密钥信息

`GET /api/v1/open/me` → `{ id, name, key_prefix, scopes, expires_at, last_used_at }`。用于调用方自检权限。

### 5.2 产品与通道

| 方法 | 路径 | 作用域 | 说明 |
|---|---|---|---|
| GET | `/open/products` | `products:read` | 查询：`q`（名称/summary 模糊）、`slug`（精确）、`type`、`status`、`page`、`page_size` |
| POST | `/open/products` | `products:write` | 创建产品草稿 `{ slug, name, type, summary?, description_md?, category_id?, tags? }`；slug 已存在返回 `409 CONFLICT` 且 `details.existing_product_id` 给出既有产品 id |
| GET | `/open/products/{id}` | `products:read` | 产品详情（含草稿、`app_key`；不返回 `app_secret`） |
| PUT | `/open/products/{id}` | `products:write` | 更新 `name/summary/description_md/type/category_id/tags/cover_file_id/video_file_id/video_poster_file_id/media`；不允许改 slug（避免破坏外部引用）。产品 `status` 不能通过更新接口修改，上架请使用专用 publish 接口 |
| POST | `/open/products/{id}/publish` | `products:publish` | 上架产品（草稿或已归档产品恢复发布）：要求产品已有封面图或至少一个已发布版本；已发布产品幂等返回当前详情；缺少作用域返回 403 |
| GET | `/open/products/{id}/channels` | `products:read` 或 `releases:read` | 通道列表（含 `is_default`、`id`、`slug`、`name`） |
| POST | `/open/products/{id}/channels` | `channels:write` | 创建通道 `{ slug, name, description? }`；冲突 409 |

产品类型 `type`：`firmware | image | app | pc | cli`。创建产品时自动生成默认通道 `stable`。

### 5.3 上传

**方式 A：小文件一次性上传** `POST /api/v1/open/uploads`（`multipart/form-data`）

- 字段：`file`（必需，文件内容）、`purpose`（可选，默认 `artifact`；可选 `image|video|artifact|ad|other`）。
- 限制：文件大小 ≤ 256 MiB（`upload.multipart_max_bytes`，可配）；超限返回 `413 PAYLOAD_TOO_LARGE`，调用方应改用分片上传。
- 服务端计算 SHA-256 与大小，校验图片/视频类型（若 `purpose` 为 `image`/`video`）；文件默认 `visibility = private`。
- 响应：`{ file_id, file: { id, original_name, content_type, size_bytes, sha256, visibility } }`。

```bash
curl -sS -X POST "$BASE/api/v1/open/uploads" \
  -H "Authorization: Bearer $APP_HUB_KEY" \
  -F "purpose=artifact" \
  -F "file=@./build/fw-1.3.0.bin"
```

**方式 B：分片上传（GB 级文件，推荐 AI/CI 对大文件使用）**

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | `/open/uploads/init` | body 同管理端：`{ filename, content_type, size_bytes, sha256, chunk_size?, purpose }`；返回 `upload_id, chunk_size, total_chunks, expires_at` |
| PUT | `/open/uploads/{uploadId}/chunks/{index}` | 原始字节体（`application/octet-stream`），返回 204；可并发、可重试、幂等 |
| GET | `/open/uploads/{uploadId}` | 查询 `uploaded_chunks`，用于续传 |
| POST | `/open/uploads/{uploadId}/complete` | 合并校验；成功返回 `file_id`；校验失败 `422 CHECKSUM_MISMATCH`（会话保留，可重传错误分片后重试）；幂等 |
| DELETE | `/open/uploads/{uploadId}` | 取消上传并清理临时分片 |

分片规则与管理端一致：默认 8 MiB/片、最大 4 GiB。首期 `sha256` 为必填，AI/CI 可用 `sha256sum` 或语言标准库预计算后传入，服务端在 complete 时按声明值校验。

```bash
# 分片上传伪脚本（bash 示意；实际由 AI/CI 按 OpenAPI 调用）
FILE=./build/fw-1.3.0.bin
SIZE=$(stat -c%s "$FILE"); SHA=$(sha256sum "$FILE" | cut -d' ' -f1)
INIT=$(curl -sS -X POST "$BASE/api/v1/open/uploads/init" \
  -H "Authorization: Bearer $APP_HUB_KEY" -H 'Content-Type: application/json' \
  -d "{\"filename\":\"fw-1.3.0.bin\",\"content_type\":\"application/octet-stream\",\"size_bytes\":$SIZE,\"sha256\":\"$SHA\",\"purpose\":\"artifact\"}")
# 解析 upload_id / total_chunks / chunk_size 后逐片 PUT .../chunks/{index}
# 全部成功后 POST .../complete 得到 file_id
```

### 5.4 发布与制品

| 方法 | 路径 | 作用域 | 说明 |
|---|---|---|---|
| GET | `/open/products/{id}/releases` | `releases:read` | 列表（含草稿），可按 `channel`、`platform`、`arch`、`status` 过滤 |
| POST | `/open/products/{id}/releases` | `releases:write`（`publish=true` 还需 `releases:publish`） | 创建发布草稿，可内联制品；见下方示例 |
| GET | `/open/releases/{id}` | `releases:read` | 发布详情与制品（含草稿） |
| PUT | `/open/releases/{id}` | `releases:write` | 更新草稿字段（`title`、`notes_md`、`mandatory`、`min_supported_version`、`rollout_percent`）；已发布版本不可改 |
| POST | `/open/releases/{id}/artifacts` | `releases:write` | 为草稿发布追加制品：`{ file_id 或 url, name, kind, signature?, sha256?, size_bytes? }`（上传文件与外部 http/https 链接二选一） |
| DELETE | `/open/releases/{id}/artifacts/{artifactId}` | `releases:write` | 从草稿发布移除制品（发布后不可移除） |
| POST | `/open/releases/{id}/publish` | `releases:publish` | 发布：要求至少 1 个制品；成功后 `status=published`，制品文件转 public，客户端升级检查可见 |
| POST | `/open/releases/{id}/yank` | `releases:publish` | 撤回发布，停止新下发 |

创建发布请求示例：

```json
{
  "channel": "stable",
  "version": "1.3.0",
  "platform": "firmware",
  "arch": "arm64",
  "title": "1.3.0 稳定版",
  "notes_md": "## 修复\n- 修复已知问题",
  "mandatory": false,
  "min_supported_version": "1.0.0",
  "rollout_percent": 100,
  "artifacts": [
    {
      "file_id": "0193b8f3-...",
      "name": "fw-1.3.0.bin",
      "kind": "firmware",
      "signature": null
    }
  ],
  "publish": false
}
```

- `channel` 可用通道 slug（如 `stable`，默认通道可省略），或显式传 `channel_id`；
- `version` 必须是合法 SemVer，不带 `v` 前缀；同一通道+版本+平台+架构唯一，冲突返回 409；
- `publish = false`（缺省）：只创建草稿，适合默认的“AI 上传（仅草稿）”密钥；管理员在后台审核后发布；
- `publish = true`：要求 Key 具有 `releases:publish`；在同一请求中创建并发布（等价于创建草稿后调用 publish），校验失败时整体不发布；
- 同一发布可在发布前通过 `POST /open/releases/{id}/artifacts` 追加制品（`releases:write`），或通过 `PUT /open/releases/{id}` 更新 `title/notes_md/mandatory/min_supported_version/rollout_percent`。
- 制品除使用上传返回的 `file_id` 外，也可提供外部链接 `url`（仅 http/https），可选 `sha256`（64 位十六进制）与 `size_bytes`；两者只能二选一。外链制品的 `file_url` / 客户端 `download_url` 直接指向该外链地址。

### 5.5 指标概览

`GET /api/v1/open/metrics/overview?product_id=<id>`（`metrics:read`）→ 产品列表及当前安装量、实时在线、累计安装、今日下载/浏览/点赞；用于 AI/CI 发布后确认或生成报告。字段与管理端 `/products/{id}/stats/live` 一致，不包含设备级隐私字段。

## 6. AI 助手标准工作流

### 6.1 “按要求上传一个新版本”（仅草稿权限）

```mermaid
sequenceDiagram
  participant User as 用户
  participant AI as AI 助手
  participant API as AppHub Open API
  participant Admin as 管理员
  User->>AI: 把这个固件构建上传成 1.3.0 版本
  AI->>API: GET /openapi.json（首次缓存接口说明）
  AI->>API: GET /open/products?slug=fw-x & GET /open/products/{id}/channels
  API-->>AI: 产品 id、默认通道 stable
  AI->>AI: 确认版本号、平台、架构（缺失则向用户询问）
  AI->>API: POST /open/uploads（小文件）或分片上传（大文件）
  API-->>AI: file_id + sha256
  AI->>API: POST /open/products/{id}/releases {version, artifacts:[file_id], publish:false}
  API-->>AI: release id + status=draft
  AI->>API: GET /open/releases/{id}（确认草稿与制品挂载成功）
  AI-->>User: 已上传为草稿待审核；给出后台链接与校验和
  Admin->>API: 后台审核并发布（/api/v1/admin/releases/{id}/publish）
```

要点：
1. 先查产品与通道，不凭空猜测 `product_id`/`channel`；找不到产品时，若有 `products:write` 可创建草稿（需用户确认 slug/名称/类型），否则请用户先在后台创建。
2. 版本号、平台、架构、通道缺失时必须询问用户或从构建产物元数据推断并请用户确认，不得随意填写。
3. 上传大文件优先分片上传；上传后用 `GET /open/releases/{id}` 回读确认，向用户报告 `release_id`、`file_id`、`sha256` 与草稿状态。
4. 草稿发布后由管理员在后台确认；AI 不应尝试调用管理端接口（无权限且会被审计）。

### 6.2 “自动发布”（具备 `releases:publish` 与 `products:publish` 权限）

在 6.1 基础上，创建请求带 `"publish": true`（或创建后调用 `POST /open/releases/{id}/publish`），并携带 `Idempotency-Key`；成功后回读 `GET /open/releases/{id}` 确认 `status = "published"`，再向用户报告。若产品仍为草稿或已归档，调用 `POST /open/products/{id}/publish`（需要独立的 `products:publish` 作用域）完成上架。发布是线上可见操作，AI 应在执行前获得用户明确指令，并避免重复发布同一版本（409 时提示版本已存在）。

### 6.3 给 AI 的系统提示建议

部署方可把以下信息写入 AI 集成配置：
- OpenAPI 地址：`$BASE/api/v1/open/openapi.json`；
- 环境变量名（如 `APP_HUB_KEY`，禁止在对话/日志中输出明文）；
- Base URL（`APP_HUB_BASE_URL`）；
- 工作流规则：默认只创建草稿；确认“版本号/平台/架构/通道/制品文件”后再调用；写操作使用 `Idempotency-Key`；上传后回读确认；错误时按 `error.code` 处理（`FORBIDDEN` 表示缺少作用域，联系管理员授权；`409` 不重复创建）。

### 6.4 完整调用序列（curl 示例，草稿模式）

```bash
BASE="https://apps.example.com"
H_AUTH="Authorization: Bearer $APP_HUB_KEY"

# 1. 查产品
curl -sS "$BASE/api/v1/open/products?slug=fw-x" -H "$H_AUTH"

# 2. 上传文件（小文件）
FILE_ID=$(curl -sS -X POST "$BASE/api/v1/open/uploads" -H "$H_AUTH" \
  -F "purpose=artifact" -F "file=@./fw-1.3.0.bin" | jq -r '.data.file_id')

# 3. 创建发布草稿（带幂等键）
curl -sS -X POST "$BASE/api/v1/open/products/$PRODUCT_ID/releases" \
  -H "$H_AUTH" -H 'Content-Type: application/json' \
  -H "Idempotency-Key: upload-fw-x-1.3.0-arm64" \
  -d "{\"channel\":\"stable\",\"version\":\"1.3.0\",\"platform\":\"firmware\",\"arch\":\"arm64\",
       \"title\":\"1.3.0\",\"notes_md\":\"...\",\"artifacts\":[{\"file_id\":\"$FILE_ID\",\"name\":\"fw-1.3.0.bin\",\"kind\":\"firmware\"}],
       \"publish\":false}"

# 4. 回读确认
curl -sS "$BASE/api/v1/open/releases/$RELEASE_ID" -H "$H_AUTH"
```

## 7. 错误处理指引（AI 可自动决策）

| 错误码 | 含义 | 建议动作 |
|---|---|---|
| `401 UNAUTHORIZED` | Key 无效、过期或已吊销 | 停止重试，告知用户联系管理员更新 Key |
| `403 FORBIDDEN` | 缺少作用域 | 读取 `details.required_scope`，告知用户需要授权的权限（如 `releases:publish`）；不要绕过 |
| `404 NOT_FOUND` | 产品/发布/上传会话不存在 | 重新查询产品/通道；检查 `upload_id` 是否过期（24h） |
| `409 CONFLICT` | slug/版本已存在或幂等冲突 | 产品已存在则改用既有 id；版本已存在则告知用户（不要覆盖已发布版本）；同版本新构建应升版本号 |
| `413 PAYLOAD_TOO_LARGE` | 超过一次性上传上限 | 改用分片上传或减小分片外的单次请求体 |
| `422 VALIDATION_ERROR` | 参数格式错误（SemVer、平台、字段） | 按 `details` 修正后重试 |
| `422 CHECKSUM_MISMATCH` | 分片上传校验失败 | 查询已上传分片，重传损坏分片后重试 complete |
| `409 IDEMPOTENCY_CONFLICT` | 同幂等键不同请求体 | 生成新的幂等键或修正请求体 |
| `429 RATE_LIMITED` | 超限 | 按 `Retry-After` 退避重试 |
| `5xx` | 服务端错误 | 指数退避重试（最多 3 次），仍失败则报告用户并附 `request_id` |

## 8. 安全边界与审计

- Open API **不提供**：产品删除/归档/下架、管理员认证、API Key 管理、系统设置、审计日志读取、设备明细、文件删除、发布删除（草稿删除仅在管理端）。产品上架仅通过 `POST /open/products/{id}/publish` 且需要独立的 `products:publish` 作用域；作用域与控制面最小化。
- 所有写请求（产品、通道、上传完成、发布、撤回）写 `audit_logs`：`actor_type = 'api_key'`、`actor_id = key.id`、动作与资源 ID、摘要、请求 IP 哈希、`request_id`；不记录密钥与文件内容。
- 上传的文件进入私有区，只有被发布或用于公开内容后才对外可读；AI 无法直接把文件设为 public（发布动作由发布权限控制）。
- 建议密钥有效期 ≤ 90 天；不再使用的 Key 立即吊销；泄露时按 08 事件响应处理。
- 首期不提供 Key 级 IP 白名单与细粒度速率配置（可按后续需求扩展 `api_keys` 字段）；通过短有效期、最小作用域、只读/草稿默认、TLS、限流与审计控制风险。
- 后续扩展（不在首期）：MCP Server 适配层（把 Open API 封装为 MCP 工具）、按 Key 的 IP 白名单、Webhook 回调通知“草稿已发布”。

## 9. 验收清单（针对本能力）

- [ ] 管理员可创建三种预设模板的 Key，明文仅展示一次；列表不返回明文/哈希；
- [ ] 吊销后下一次请求立即 401；过期后 401；`last_used_at` 可见；
- [ ] `uploads:write` Key 可完成小文件与分片上传、续传、校验失败重试、取消；
- [ ] `AI 上传（仅草稿）` Key 创建发布后状态为 `draft`，前台与客户端升级接口均不可见；
- [ ] 同一 Key 尝试 `publish=true` 返回 403 且不产生发布副作用；
- [ ] `releases:publish` Key 可发布/撤回版本；`products:publish` Key 可上架产品（含已归档产品恢复发布）；发布后客户端升级检查可见、制品可下载且 SHA-256 一致；
- [ ] OpenAPI JSON 可被标准工具解析；重复 `Idempotency-Key` 返回同一结果；
- [ ] 所有 Open API 写操作可在后台审计日志中按 API Key 查见。
