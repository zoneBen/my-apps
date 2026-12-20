# 05 客户端协议（心跳 / 升级 / 广告 / 通知）

本文档面向**接入 AppHub 的客户端**（手机 APP、PC 程序、CLI、固件/镜像内置的更新代理）以及后端实现者。客户端通过 AppKey 调用 `/api/v1/client/*` 接口，完成设备注册、心跳、安装/卸载上报、升级检查、开屏广告与安全通知获取。

## 1. 基础约定

- Base URL：部署方提供，如 `https://apps.example.com`，路径前缀 `/api/v1/client`。
- 编码：JSON UTF-8；时间均为 UTC 毫秒整数。
- 响应信封与错误码同 [03-api-design.md](./03-api-design.md)。
- 兼容性：客户端必须忽略未知响应字段；服务端只做向下兼容的新增。

### 1.1 公共请求头

| 请求头 | 必需 | 说明 |
|---|---|---|
| `X-App-Key` | 是（所有客户端请求） | 产品 AppKey（`ak_*`），后台创建产品时生成 |
| `X-Device-Id` | 视接口 | 客户端首次运行生成并持久化的 UUID（8–64 字符 `[A-Za-z0-9._:-]`），不得每次启动重新生成 |
| `X-App-Version` | 视接口 | 当前版本，SemVer 字符串；用于 GET 接口的定向匹配 |
| `X-Platform` | 视接口 | 建议值：`android` `ios` `windows` `linux` `macos` `firmware` `generic` |
| `X-Arch` | 视接口 | 建议值：`x86_64` `arm64` `armv7` `any` |
| `X-Channel` | 否 | 通道 slug；缺省使用产品默认通道 |
| `Content-Type` | POST 时 | `application/json` |
| `X-Request-Id` | 否 | 客户端生成的请求 ID，便于日志关联 |

### 1.2 请求签名（可选，产品级开关）

当后台为产品开启“强制客户端签名”（`require_client_signature = 1`）时，所有**写操作**（注册、心跳、卸载、通知确认、广告上报）必须附加：

| 请求头 | 说明 |
|---|---|
| `X-Timestamp` | 当前毫秒时间戳，与服务端时间偏差 ≤ 5 分钟 |
| `X-Nonce` | 8–64 位随机字符串，同一 AppKey 下 5 分钟内不可重复 |
| `X-Signature` | `hex(HMAC-SHA256(app_secret, canonical))` 小写 hex |

```text
canonical =
  X-Timestamp + "\n" +
  X-Nonce + "\n" +
  HTTP_METHOD  + "\n" +
  request_path  + "\n" +          // 不含 query，如 /api/v1/client/heartbeat
  lower_hex(SHA256(raw_body))     // 空 body 为 SHA256("")
```

- 客户端与服务端时钟偏差可通过任意响应中的 `server_time` 校准。
- 验签失败、时间戳超窗、nonce 重复统一返回 `401 SIGNATURE_INVALID`。
- AppSecret 内置于客户端，可能被逆向提取；签名用于防误用、重放与简单篡改，**不构成强身份认证**。安装包完整性依赖制品 `sha256` 与可选 Ed25519 `signature`（客户端本地验签公钥）。

## 2. 设备生命周期

```mermaid
stateDiagram-v2
  [*] --> 已安装: 客户端首次启动生成 device_id
  已安装 --> 在线: 注册 / 心跳
  在线 --> 离线: 超过 online_window 无心跳
  离线 --> 在线: 下次心跳
  在线 --> 已卸载: 卸载前上报 uninstall
  离线 --> 已卸载: 卸载前上报 uninstall
  已卸载 --> 已安装: 重装后 register / heartbeat
```

- 设备 ID 建议使用 UUID v4，保存在客户端私有数据目录/配置中；同一设备的多个进程共享同一 ID。
- 服务端判定：
  - **在线**：`uninstalled_at IS NULL` 且 `last_seen_at >= now - online_window_ms`（默认 300 秒）；
  - **当前安装**：`uninstalled_at IS NULL`；
  - **已卸载**：`uninstalled_at IS NOT NULL`，重装后清除并再次计入安装事件。

### 2.1 注册 / 重装 `POST /api/v1/client/devices/register`

首次启动、安装完成或重装后调用。可重复调用（幂等）：活跃设备只刷新信息，不重复计安装；已卸载设备会清除卸载标记并计一次新安装。

请求头必须携带 `X-Device-Id`；请求体：

```json
{
  "platform": "android",
  "arch": "arm64",
  "os_version": "Android 14",
  "channel": "stable",
  "app_version": "1.2.0"
}
```

响应：

```json
{
  "success": true,
  "data": {
    "device_id": "6f1c2a8e-4b1d-4c55-9f9c-2f6e0d1a7b30",
    "product_id": "0193b8f0-...",
    "channel": "stable",
    "server_time": 1760000000000,
    "heartbeat_interval_sec": 60
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

说明：
- `channel` 为客户端的通道 slug；不存在或未提供时回退到产品默认通道，响应返回实际采用的通道。
- 未知设备直接调用 `heartbeat` 时，服务端按“首次安装”自动登记（容错），因此客户端即使错过注册也不会丢安装数据。

### 2.2 心跳 `POST /api/v1/client/heartbeat`

建议间隔 60 秒（以服务端响应 `next_heartbeat_seconds` 为准，范围 30–3600，默认 60）。应用在前台/运行期间持续发送；进入后台时按平台策略可降低频率（不低于服务端下限）。

请求头：`X-App-Key`、`X-Device-Id`（必需）。请求体：

```json
{
  "app_version": "1.2.0",
  "channel": "stable",
  "platform": "android",
  "arch": "arm64",
  "os_version": "Android 14"
}
```

响应：

```json
{
  "success": true,
  "data": {
    "server_time": 1760000060000,
    "next_heartbeat_seconds": 60
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

规则：
- 服务端 upsert 设备行，更新 `last_seen_at`、`current_version`、`channel_id`、`os_version`、平台/架构；不写事件流水。
- 若当前版本与上次记录不同且注册过，可记录一次 `upgrade` 事件（`from_version → to_version`），用于升级统计。
- 客户端重试：失败后按 2s / 4s / 8s 退避，最多 3 次；429 时遵守 `Retry-After`；401 `APP_KEY_INVALID` 停止重试并记录本地日志；网络不可用不影响主功能。

### 2.3 卸载上报 `POST /api/v1/client/devices/uninstall`

卸载流程中尽力调用（安装器/卸载脚本在删除文件前执行；移动端在用户确认卸载时调用）。请求头 `X-App-Key`、`X-Device-Id`；请求体可为空。

响应：`204 No Content`。幂等：已卸载设备重复调用不重复记录事件。

## 3. 升级检查

### 3.1 接口 `POST /api/v1/client/updates/check`

请求头：`X-App-Key`、`X-Device-Id`（建议携带，用于灰度分桶；缺失时按全量判定）。请求体：

```json
{
  "current_version": "1.2.0",
  "channel": "stable",
  "platform": "android",
  "arch": "arm64"
}
```

- `current_version`：当前运行的版本，严格 SemVer；新设备可传空字符串或 `"0.0.0"` 以获取最新版本；
- `channel`：省略或空 → 产品默认通道；未知通道 → `422 VALIDATION_ERROR`；
- `platform` / `arch`：必填，与发布匹配。

响应（有更新）：

```json
{
  "success": true,
  "data": {
    "current_version": "1.2.0",
    "channel": "stable",
    "update_available": true,
    "mandatory": false,
    "reason": "newer_version",
    "latest_version": "1.3.0",
    "release": {
      "id": "0193b8f1-...",
      "version": "1.3.0",
      "title": "1.3.0 稳定版",
      "notes_md": "## 更新内容\n- 修复...\n",
      "published_at": 1760000000000,
      "min_supported_version": "1.0.0",
      "artifacts": [
        {
          "id": "0193b8f2-...",
          "name": "myapp-1.3.0.apk",
          "kind": "installer",
          "size_bytes": 52428800,
          "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
          "signature": null,
          "download_url": "https://apps.example.com/api/v1/public/files/0193b8f3-...?download=1"
        }
      ]
    }
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

响应（无更新）：

```json
{
  "success": true,
  "data": {
    "current_version": "1.3.0",
    "channel": "stable",
    "update_available": false,
    "mandatory": false,
    "reason": null,
    "latest_version": null,
    "release": null
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

### 3.2 选择算法（服务端）

1. 解析通道；查询该通道、匹配 `platform` + `arch`、`status = 'published'` 的全部发布，按 SemVer 降序排序。
2. 若 `current_version` 为空/`0.0.0`：返回最新可下发版本（受灰度约束，见下），`reason = "newer_version"`，`mandatory` 取该发布的 `mandatory`。
3. **最低支持版本**：取候选集中最高版本（最新发布）的 `min_supported_version`；若 `current_version < min_supported_version`，则强制升级到最新已发布版本，**跳过灰度**，`mandatory = true`、`reason = "below_min_supported"`。
4. 否则筛选 `version > current_version` 的候选，按版本从高到低逐一判断灰度：
   - `release.mandatory = 1` → 直接命中，`mandatory = true`、`reason = "mandatory_release"`；
   - 否则计算分桶 `bucket = xxh32(product_id + ":" + device_id + ":" + release.version) % 100`；`bucket < rollout_percent` 则命中（`rollout_percent = 100` 恒命中）；
   - 未命中则尝试下一个较低版本；全部未命中 → 无更新。
   - 缺少 `X-Device-Id` 时：`rollout_percent = 100` 的版本可命中，`< 100` 的灰度版本不命中。
5. 若 `current_version` 高于所有已发布版本（如已撤回 `yanked`），返回无更新，不提示降级。

### 3.3 客户端处理要求

- 版本比较必须遵循 **SemVer 2.0**：`1.2.0 < 1.2.1 < 1.3.0-alpha.1 < 1.3.0-alpha.2 < 1.3.0`（预发布低于同号正式版；构建元数据 `+build` 忽略）。
- 下载制品后必须校验 `size_bytes` 与 `sha256`；若 `signature` 非空且客户端内置了产品公钥，必须验证 Ed25519 签名（对 `sha256` 摘要字节或制品内容，按后台配置约定，见 08）——校验失败不得安装。制品来源可以是本站公开文件或管理员配置的外部链接（`download_url` 直接返回外链）；外链制品建议填写 `sha256` 与 `size_bytes`，当 `sha256` 为空字符串时表示未提供校验和。
- `mandatory = true` 时客户端应阻止继续使用旧版本并提供升级入口（由客户端产品自行定义交互）；`below_min_supported` 表示当前版本已不被支持。
- 检查时机：启动后延迟 10 秒 + 每 6 小时一次（或每次心跳响应后由客户端策略决定，不要求每次心跳都查）；失败静默重试，不阻塞启动。
- 下载使用 `download_url`：支持 HTTP Range 断点续传；若返回相对路径，拼接 Base URL。

## 4. 开屏广告

### 4.1 获取 `GET /api/v1/client/splash-ad`

请求头：`X-App-Key`（必需）、`X-Device-Id`（建议）、`X-Platform`、`X-Channel`、`X-App-Version`（定向匹配用；也可通过 query `platform`、`channel`、`version` 传入，query 优先）。

响应（有匹配广告）：

```json
{
  "success": true,
  "data": {
    "ad": {
      "id": "0193b8f4-...",
      "media_type": "image",
      "media_url": "https://apps.example.com/api/v1/public/files/0193b8f5-...",
      "click_url": "/api/v1/client/splash-ad/0193b8f4-.../click",
      "impression_url": "/api/v1/client/splash-ad/0193b8f4-.../impression",
      "display_seconds": 3
    }
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

无匹配时 `data.ad = null`（HTTP 200）。响应头 `Cache-Control: private, max-age=60`。

- `media_url` 为公开文件地址（图片或视频）；视频应静音自动播放，失败时降级为首帧/跳过。
- `click_url` 指向服务端点击跟踪接口，客户端点击后打开；服务端 302 跳转到配置的目标地址（仅允许 `http/https`）并计数；未配置目标地址时返回 204，客户端不跳转。
- 展示后调用一次 `impression_url`（POST，无 body），携带公共请求头；同一次展示不要重复上报。
- 展示时机：冷启动展示一次；同一次启动内不重复。`display_seconds` 首期固定 3 秒（可在后续作为广告字段扩展）。

### 4.2 定向与排序规则

候选广告需同时满足：`enabled = 1`、当前时间在 `[start_at, end_at)`（为空表示不限）、产品匹配（`product_id IS NULL` 或等于当前产品）、平台匹配（`platform IS NULL` 或等于请求平台）、通道匹配（`channel_id IS NULL` 或等于当前通道）、版本区间匹配（`min_version` / `max_version` 非空时，要求请求版本存在、合法且满足范围）。

- 若广告声明了平台/版本定向，而请求未提供对应信息，则视为不匹配。
- 在所有匹配广告中，取 `priority` 最高的一组，再按 `weight` 加权随机选取 1 条。
- 媒体文件在广告启用时由后台置为 public。

## 5. 安全通知

### 5.1 获取 `GET /api/v1/client/notices`

请求头：`X-App-Key`（必需）、`X-Device-Id`（建议，用于返回确认状态）、`X-Platform`、`X-Channel`、`X-App-Version`（定向）。

响应：

```json
{
  "success": true,
  "data": {
    "notices": [
      {
        "id": "0193b8f6-...",
        "title": "发现高危安全问题，请尽快升级",
        "content_md": "请升级到 **1.3.0** 及以上版本。",
        "severity": "critical",
        "pinned": true,
        "requires_ack": true,
        "acked": false,
        "created_at": 1760000000000,
        "updated_at": 1760000000000
      }
    ]
  },
  "error": null,
  "meta": { "request_id": "..." }
}
```

- 筛选条件：`enabled = 1`、时间窗有效、产品/平台/通道/版本定向匹配（规则同广告，未提供定向字段时不匹配带该定向的通知）。
- 排序：`severity` 权重 `critical > warning > info`，其次 `pinned DESC`，再按 `created_at DESC`。
- 客户端渲染 `content_md` 时必须进行安全清洗（禁止原始 HTML/脚本，链接仅允许 http/https）。
- 获取时机：启动后、每 4 小时、以及收到用户主动“检查通知”时；`Cache-Control: private, max-age=60`。

### 5.2 确认 `POST /api/v1/client/notices/{noticeId}/ack`

请求头：`X-App-Key`、`X-Device-Id`（必需）；无 body。响应 `204`。幂等，重复确认更新 `acked_at`。仅对 `requires_ack = true` 且当前生效的通知有意义；对不存在/未生效通知返回 `404`。

## 6. 错误处理与重试总则

| 场景 | 客户端行为 |
|---|---|
| 网络超时 / 连接失败 | 指数退避重试（2s/4s/8s，最多 3 次），不阻塞主流程 |
| `429 RATE_LIMITED` | 读取 `Retry-After`，延后重试；心跳按服务端建议间隔恢复 |
| `401 APP_KEY_INVALID` | 停止该产品所有客户端请求，记录本地日志（配置错误） |
| `401 SIGNATURE_INVALID` | 校准时钟、检查签名实现与 AppSecret；不要无限重试 |
| `404/422`（升级/广告/通知） | 视为无数据或参数错误，记录日志，不重试 |
| `5xx` | 退避重试；心跳可跳过本轮 |
| 响应缺少未知字段 | 忽略未知字段，保证向前兼容 |

## 7. 接入示例（伪代码）

```text
# 启动时
device_id = config.get_or_create("device_id", random_uuid())
register(device_id, platform, arch, os_version, channel, app_version)
start_heartbeat_loop(interval = 60s):
  every interval:
    resp = POST /heartbeat {app_version, channel, platform, arch, os_version}
    interval = clamp(resp.next_heartbeat_seconds, 30, 3600)
    on failure: backoff / skip

# 启动后 10 秒及每 6 小时
update = POST /updates/check {current_version, channel, platform, arch}
if update.update_available:
    artifact = select_artifact(update.release.artifacts)
    download_with_resume(artifact.download_url)
    verify(sha256, artifact.sha256)
    if artifact.signature: verify_ed25519(artifact.signature)
    install(update.release.version, mandatory=update.mandatory)

# 冷启动
ad = GET /splash-ad
if ad: show(ad); POST ad.impression_url; on_click -> open(ad.click_url)

# 启动后及每 4 小时
for n in GET /notices: show_notice(n); if n.requires_ack: POST /notices/{n.id}/ack

# 卸载前
POST /devices/uninstall
```

签名计算（语言无关）：

```text
body_hash = hex(sha256(body_bytes))
canonical = timestamp + "\n" + nonce + "\n" + method + "\n" + path + "\n" + body_hash
signature = hex(hmac_sha256(app_secret, canonical))
```

## 8. 隐私与数据最小化

- 客户端仅上报 `device_id`、版本、通道、平台、架构、可选 OS 版本；**禁止**采集 IMEI、MAC、手机号、广告 ID 等设备唯一硬件标识。
- 服务端对 IP 仅保存加盐哈希（用于限流与粗粒度分析），不保存原始 IP；保留期见 02。
- `notes_md` 与通知内容由客户端渲染时清洗，不以任何形式执行远程代码。
- 客户端更新不得依赖未校验的 HTTPS 之外通道下发；强制校验 SHA-256。
