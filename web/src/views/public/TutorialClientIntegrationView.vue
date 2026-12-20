<script setup lang="ts">
import { RouterLink } from 'vue-router'
import TutorialCode from '../../components/TutorialCode.vue'

const snippets = {
  register: `export BASE="https://apps.example.com"
export APP_KEY="ak_xxxxxxxxxxxxxxxxxxxx"
export DEVICE_ID="6f1c2a8e-4b1d-4c55-9f9c-2f6e0d1a7b30"

# 首次安装完成或首次启动时注册设备
curl -sS -X POST "$BASE/api/v1/client/devices/register" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "Content-Type: application/json" \\
  -d '{
    "platform": "android",
    "arch": "arm64",
    "os_version": "Android 14",
    "channel": "stable",
    "app_version": "1.2.0"
  }'`,
  heartbeat: `# 运行期间按 next_heartbeat_seconds 周期发送（默认 60 秒）
curl -sS -X POST "$BASE/api/v1/client/heartbeat" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "Content-Type: application/json" \\
  -d '{
    "app_version": "1.2.0",
    "channel": "stable",
    "platform": "android",
    "arch": "arm64",
    "os_version": "Android 14"
  }'

# 响应示例：
# {"success":true,"data":{"server_time":1760000060000,"next_heartbeat_seconds":60}}`,
  uninstall: `# 卸载/移除前尽力上报，body 可为空，成功返回 204 No Content
curl -sS -X POST "$BASE/api/v1/client/devices/uninstall" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"`,
  updateCheck: `# 启动后延迟约 10 秒并每 6 小时检查一次；X-Device-Id 用于灰度分桶
curl -sS -X POST "$BASE/api/v1/client/updates/check" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "Content-Type: application/json" \\
  -d '{
    "current_version": "1.2.0",
    "channel": "stable",
    "platform": "android",
    "arch": "arm64"
  }'`,
  updateResponse: `{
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
      "notes_md": "## 更新内容\\n- 修复已知问题",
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
}`,
  splashAd: `# 冷启动获取开屏广告；无匹配时 data.ad 为 null
curl -sS "$BASE/api/v1/client/splash-ad" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "X-Platform: android" \\
  -H "X-Channel: stable" \\
  -H "X-App-Version: 1.2.0"

# 响应示例：
# {"success":true,"data":{"ad":{
#   "id":"0193b8f4-...",
#   "media_type":"image",
#   "media_url":"https://apps.example.com/api/v1/public/files/0193b8f5-...",
#   "click_url":"/api/v1/client/splash-ad/0193b8f4-.../click",
#   "impression_url":"/api/v1/client/splash-ad/0193b8f4-.../impression",
#   "display_seconds":3
# }},"error":null,"meta":{"request_id":"..."}}

# 广告展示完成后调用一次（POST，无 body，返回 204）
curl -sS -X POST "$BASE/api/v1/client/splash-ad/$AD_ID/impression" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"

# 用户点击广告时打开 click_url（GET）；配置了目标链接时 302 跳转并计数，无目标时返回 204
curl -sS -i "$BASE/api/v1/client/splash-ad/$AD_ID/click" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"`,
  notices: `# 启动后、每 4 小时或用户手动检查时获取
curl -sS "$BASE/api/v1/client/notices" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "X-Platform: android" \\
  -H "X-Channel: stable" \\
  -H "X-App-Version: 1.2.0"

# 响应示例：
# {"success":true,"data":{"notices":[{
#   "id":"0193b8f6-...",
#   "title":"发现高危安全问题，请尽快升级",
#   "content_md":"请升级到 **1.3.0** 及以上版本。",
#   "severity":"critical",
#   "pinned":true,
#   "requires_ack":true,
#   "acked":false,
#   "created_at":1760000000000,
#   "updated_at":1760000000000
# }]},"error":null,"meta":{"request_id":"..."}}

# 用户确认阅读 requires_ack = true 的通知后调用（POST，无 body，返回 204）
curl -sS -X POST "$BASE/api/v1/client/notices/$NOTICE_ID/ack" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"`,
  signature: `canonical =
  X-Timestamp + "\\n" +
  X-Nonce     + "\\n" +
  HTTP_METHOD + "\\n" +
  request_path + "\\n" +      // 仅路径，不含 query，如 /api/v1/client/heartbeat
  lower_hex(SHA256(raw_body)) // 空 body 为 SHA256("")

X-Signature = lower_hex(HMAC-SHA256(app_secret, canonical))

// 计算示例（Node.js）
const timestamp = Date.now().toString()
const nonce = crypto.randomBytes(16).toString('hex')
const body = JSON.stringify(payload)
const bodyHash = crypto.createHash('sha256').update(body).digest('hex')
const canonical = [timestamp, nonce, 'POST', '/api/v1/client/heartbeat', bodyHash].join('\\n')
const signature = crypto.createHmac('sha256', appSecret).update(canonical).digest('hex')`,
}
</script>

<template>
  <div class="container tutorial-shell">
    <header class="tutorial-hero glass-panel">
      <RouterLink to="/tutorials" class="tutorial-back">← 全部教程</RouterLink>
      <div class="tut-hero__title-row">
        <div class="eyebrow">Tutorial 02 · Client Protocol</div>
        <span class="tut-track-tag tut-track-tag--violet">APP / PC / CLI / 固件</span>
      </div>
      <h1>程序接入教程</h1>
      <p class="tutorial-lead">
        本教程面向接入 AppHub 的客户端程序（手机 APP、PC 程序、CLI、固件/镜像内置的更新代理），
        完整说明如何使用产品 AppKey（<code>ak_...</code>）调用 <code>/api/v1/client/*</code>：
        安装注册、心跳、卸载上报、升级检查与下载校验、开屏广告、安全通知、可选请求签名以及重试与隐私规范。
      </p>
      <div class="tutorial-boundary">
        <div>
          <strong>本教程边界</strong>
          <p>
            只涉及「客户端运行侧」协议：设备生命周期、升级、广告与通知。
            通过 AI 助手 / CI 使用 <code>ahk_</code> API Key 上传与发布软件草稿属于另一条路径，
            请阅读《AI 助手发布教程》。
          </p>
        </div>
        <RouterLink to="/tutorials/ai-publish" class="boundary-link">AI 助手发布教程 →</RouterLink>
      </div>
    </header>

    <div class="tutorial-layout">
      <aside class="tutorial-aside">
        <nav class="tut-toc" aria-label="程序接入教程目录">
          <div class="tut-toc__group">准备</div>
          <a href="#client-overview">适用场景与边界</a>
          <a href="#client-appkey">1. 获取 AppKey 与设备 ID</a>
          <a href="#client-headers">2. 公共请求头与约定</a>
          <div class="tut-toc__group">客户端协议</div>
          <a href="#client-install">3. 安装与注册</a>
          <a href="#client-heartbeat">4. 心跳</a>
          <a href="#client-upgrades">5. 升级检查与下载</a>
          <a href="#client-uninstall">6. 卸载上报</a>
          <a href="#client-ads">7. 开屏广告</a>
          <a href="#client-notices">8. 安全通知</a>
          <div class="tut-toc__group">安全与验收</div>
          <a href="#client-signature">9. 请求签名（可选）</a>
          <a href="#client-errors">10. 错误处理与隐私</a>
          <a href="#client-checklist">11. 接入自测清单</a>
        </nav>
      </aside>

      <div class="tutorial-content">
        <section id="client-overview" class="tut-card">
          <div class="eyebrow">Overview</div>
          <h2>适用场景与边界</h2>
          <p>
            当客户端软件希望被 AppHub 统计在线与安装量、接收版本升级、展示开屏广告与安全通知时，
            需要在软件中内置本教程描述的客户端协议。所有请求使用产品专属的
            <code>AppKey（ak_*）</code>，调用 <code>/api/v1/client/*</code> 接口。
          </p>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>项目</th>
                  <th>说明</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>凭据</td>
                  <td>产品 AppKey（<code>ak_*</code>），通过请求头 <code>X-App-Key</code> 传递；产品必须已发布为 <code>published</code>，草稿或已归档产品返回 <code>401 APP_KEY_INVALID</code></td>
                </tr>
                <tr>
                  <td>Base URL</td>
                  <td>部署方提供的站点地址（如 <code>https://apps.example.com</code>），接口路径前缀 <code>/api/v1/client</code></td>
                </tr>
                <tr>
                  <td>数据格式</td>
                  <td>JSON UTF-8；所有时间均为 UTC 毫秒整数；响应统一信封 <code>{ success, data, error, meta }</code></td>
                </tr>
                <tr>
                  <td>兼容性</td>
                  <td>客户端必须忽略未知字段；服务端只做向下兼容的新增字段</td>
                </tr>
                <tr>
                  <td>不提供的能力</td>
                  <td>客户端接口不能上传制品、不能发布产品版本、不能管理 API Key 或调用管理后台接口</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="tut-note">
            <strong>与 AI 发布教程的区别：</strong>本教程使用 <code>AppKey（ak_*）</code> 调用
            <code>/client/*</code>；AI 助手/CI 使用 <code>ahk_</code> API Key 调用 <code>/open/*</code>。
            两组凭据互不通用。
          </div>
        </section>

        <section id="client-appkey" class="tut-card">
          <h3>1. 获取 AppKey 与生成设备 ID</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">获取产品 AppKey</span>
              管理后台创建产品时会自动生成 <code>app_key</code>（<code>ak_</code> 开头）。
              管理员可在后台「产品管理 → 编辑产品 → 客户端接入」面板直接查看并复制 AppKey，再提供给客户端内置到配置或安装包（AppKey 用于识别产品，不属于高敏感密钥）。
              若产品仍为草稿，需管理员先在后台发布产品，否则客户端请求会返回 <code>401 APP_KEY_INVALID</code>。
            </li>
            <li>
              <span class="tut-step-title">生成并持久化 device_id</span>
              客户端首次运行时生成一个 UUID（如 UUID v4）作为设备号，并持久化到本地私有数据目录/配置文件。
              同一设备的多个进程应共享同一 <code>device_id</code>，不要每次启动重新生成，否则会被统计为新设备。
              <code>X-Device-Id</code> 允许 8–64 位 <code>[A-Za-z0-9._:-]</code> 字符。
            </li>
            <li>
              <span class="tut-step-title">了解可选的产品级开关</span>
              管理员可在后台为产品开启“强制客户端签名”（<code>require_client_signature</code>）。
              开启后所有写操作必须附带 HMAC 签名请求头，详见第 9 节；未开启时只需 AppKey 与设备 ID。
              若需签名，请向部署方获取该产品的 <code>app_secret</code>（<code>as_*</code>）并妥善保护。
            </li>
          </ol>
          <div class="tut-note">
            <strong>版本号要求：</strong><code>app_version</code> 与升级检查的 <code>current_version</code>
            都必须是合法 SemVer 2.0（如 <code>1.2.0</code>、<code>1.2.0-beta.1</code>，不带 <code>v</code> 前缀）。
            预发布版本低于同号正式版。
          </div>
        </section>

        <section id="client-headers" class="tut-card">
          <h3>2. 公共请求头与基础约定</h3>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>请求头</th>
                  <th>必需</th>
                  <th>说明</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><code>X-App-Key</code></td>
                  <td>所有客户端请求</td>
                  <td>产品 AppKey（<code>ak_*</code>）</td>
                </tr>
                <tr>
                  <td><code>X-Device-Id</code></td>
                  <td>设备接口与写操作</td>
                  <td>持久化设备 ID；注册、心跳、卸载、通知确认、升级灰度分桶都需要</td>
                </tr>
                <tr>
                  <td><code>X-App-Version</code></td>
                  <td>定向接口</td>
                  <td>当前应用版本（SemVer）；用于开屏广告/安全通知的版本定向匹配</td>
                </tr>
                <tr>
                  <td><code>X-Platform</code></td>
                  <td>定向接口</td>
                  <td>建议值：<code>android</code> <code>ios</code> <code>windows</code> <code>linux</code> <code>macos</code> <code>firmware</code> <code>generic</code></td>
                </tr>
                <tr>
                  <td><code>X-Arch</code></td>
                  <td>升级与统计</td>
                  <td>建议值：<code>x86_64</code> <code>arm64</code> <code>armv7</code> <code>any</code></td>
                </tr>
                <tr>
                  <td><code>X-Channel</code></td>
                  <td>否</td>
                  <td>通道 slug（如 <code>stable</code>）；缺省使用产品默认通道</td>
                </tr>
                <tr>
                  <td><code>Content-Type</code></td>
                  <td>POST 请求</td>
                  <td><code>application/json</code></td>
                </tr>
                <tr>
                  <td><code>X-Timestamp</code> / <code>X-Nonce</code> / <code>X-Signature</code></td>
                  <td>开启强制签名时</td>
                  <td>写操作的 HMAC-SHA256 签名，详见第 9 节</td>
                </tr>
              </tbody>
            </table>
          </div>
          <p class="tut-small">
            开屏广告接口同时支持 query 参数 <code>platform</code>、<code>channel</code>、<code>version</code>，
            query 优先于同名请求头。所有响应均返回 <code>meta.request_id</code>，遇到异常时建议记录到本地日志。
          </p>
        </section>

        <section id="client-install" class="tut-card">
          <h3>3. 安装与注册（POST /api/v1/client/devices/register）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">调用时机</span>
              在首次启动、安装完成或重装完成后调用一次。安装器/启动流程在调用前应已生成并持久化
              <code>device_id</code>。
            </li>
            <li>
              <span class="tut-step-title">请求头与请求体</span>
              请求头：<code>X-App-Key</code>、<code>X-Device-Id</code>、<code>Content-Type: application/json</code>。
              请求体字段：<code>app_version</code>（必填，SemVer）、<code>platform</code>（必填）、<code>arch</code>（必填）、
              <code>os_version</code>（可选，如 <code>Android 14</code> / <code>Windows 11</code>）、
              <code>channel</code>（可选，通道 slug，不存在时回退默认通道）。
            </li>
            <li>
              <span class="tut-step-title">响应与统计口径</span>
              成功响应包含 <code>device_id</code>、<code>product_id</code>、<code>channel</code>（实际采用通道）、
              <code>server_time</code>、<code>heartbeat_interval_sec</code>。首次注册会记录一次 <code>install</code>
              事件并计入新增安装；活跃设备重复注册只刷新信息，不重复计安装；已卸载设备重新注册会清除卸载标记并计一次新安装。
            </li>
            <li>
              <span class="tut-step-title">容错与幂等</span>
              接口可安全重试。即使客户端遗漏注册直接发送心跳，服务端也会按首次安装自动登记设备
              （心跳需携带 <code>platform</code> 与 <code>arch</code>），不会丢失安装统计。
            </li>
          </ol>
          <TutorialCode label="Shell · 设备注册" :code="snippets.register" />
        </section>

        <section id="client-heartbeat" class="tut-card">
          <h3>4. 心跳（POST /api/v1/client/heartbeat）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">发送周期</span>
              应用在前台或运行期间持续发送心跳。初始建议 60 秒一次，并以响应中的
              <code>next_heartbeat_seconds</code>（服务端范围 30–3600 秒）为下一次间隔。
              进入后台可按平台策略降低频率，但不要低于服务端给出的建议值。
            </li>
            <li>
              <span class="tut-step-title">请求体</span>
              <code>app_version</code>（必填，SemVer）、<code>channel</code>（可选）、<code>platform</code>（建议始终携带）、
              <code>arch</code>（建议始终携带）、<code>os_version</code>（可选）。已注册设备省略
              <code>platform</code>/<code>arch</code> 时会沿用上次记录，但显式携带最稳妥。
            </li>
            <li>
              <span class="tut-step-title">响应与在线判定</span>
              响应返回 <code>server_time</code> 与 <code>next_heartbeat_seconds</code>。
              服务端更新设备的 <code>last_seen_at</code>、当前版本、通道与系统版本；默认在线窗口 300 秒
              （部署方可通过 <code>online_window_ms</code> 配置），在窗口内有心跳即视为在线。
              心跳不写事件流水，避免写放大。
            </li>
            <li>
              <span class="tut-step-title">失败重试与停止条件</span>
              网络失败按 2 秒 / 4 秒 / 8 秒退避，最多 3 次；<code>429</code> 遵守 <code>Retry-After</code>；
              <code>401 APP_KEY_INVALID</code> 表示产品未发布或 AppKey 无效，应停止该产品的所有客户端请求并记录本地日志，
              不要无限重试；<code>401 SIGNATURE_INVALID</code> 应校准系统时钟、检查签名实现与 AppSecret。
            </li>
          </ol>
          <TutorialCode label="Shell · 心跳上报" :code="snippets.heartbeat" />
        </section>

        <section id="client-upgrades" class="tut-card">
          <h3>5. 升级检查与下载校验（POST /api/v1/client/updates/check）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">检查时机</span>
              应用启动后延迟约 10 秒检查一次，之后每 6 小时检查一次（或按产品策略在心跳后触发，但不要求每次心跳都查）。
              检查失败应静默重试，不阻塞启动与主功能。
            </li>
            <li>
              <span class="tut-step-title">请求头与请求体</span>
              请求头：<code>X-App-Key</code>、<code>X-Device-Id</code>（用于灰度分桶；缺失时灰度版本不会命中，100% 版本仍可命中）、
              <code>Content-Type: application/json</code>。请求体：<code>current_version</code>（当前版本，严格 SemVer；
              新设备可传空字符串或 <code>0.0.0</code>）、<code>channel</code>（可选，未知通道返回 422）、
              <code>platform</code> 与 <code>arch</code>（必填，需与发布时填写的一致）。
            </li>
            <li>
              <span class="tut-step-title">理解响应字段</span>
              无更新时 <code>update_available = false</code>、<code>release = null</code>。
              有更新时返回 <code>mandatory</code>、<code>reason</code>、<code>latest_version</code> 与 <code>release</code>：
              <ul class="tut-bullets">
                <li><code>reason = "newer_version"</code>：存在更高版本且当前设备命中灰度；</li>
                <li><code>reason = "mandatory_release"</code>：更高版本被标记为强制升级（<code>mandatory = true</code>），跳过灰度直接命中；</li>
                <li><code>reason = "below_min_supported"</code>：当前版本低于最新发布设置的 <code>min_supported_version</code>，强制升级到最新版本，<code>mandatory = true</code>。</li>
              </ul>
            </li>
            <li>
              <span class="tut-step-title">选择并下载制品</span>
              <code>release.artifacts[]</code> 包含 <code>id</code>、<code>name</code>、<code>kind</code>、<code>size_bytes</code>、
              <code>sha256</code>、<code>signature</code>、<code>download_url</code>。按平台/安装方式选择合适的 <code>kind</code>
              （如 <code>installer</code>、<code>firmware</code>、<code>archive</code>）。<code>download_url</code> 可能是本站公开文件地址
              （支持 HTTP Range 断点续传），也可能是管理员配置的外部链接地址；若为相对路径需拼接 Base URL。
            </li>
            <li>
              <span class="tut-step-title">完整性校验（必须）</span>
              下载完成后必须校验：若提供了非空 <code>sha256</code> 与 <code>size_bytes</code>，校验大小与 SHA-256；
              若 <code>signature</code> 非空且客户端内置了产品公钥，则按 Ed25519 约定验证签名。
              任一校验失败都<strong>不得安装</strong>。外部链接制品建议管理员填写校验和与大小，否则
              <code>sha256</code> 为空字符串表示未提供校验和，客户端应结合 HTTPS 与来源可信度谨慎处理。
            </li>
            <li>
              <span class="tut-step-title">安装与强制升级</span>
              安装新版本后，下次心跳/注册会携带新的 <code>app_version</code>，服务端可记录升级事件。
              <code>mandatory = true</code> 时客户端应按产品交互阻止继续使用旧版本并提供升级入口；
              检查到当前版本高于所有已发布版本（例如版本被撤回）时返回无更新，不提示降级。
            </li>
          </ol>
          <TutorialCode label="Shell · 升级检查请求" :code="snippets.updateCheck" />
          <TutorialCode label="JSON · 有更新时的响应示例" :code="snippets.updateResponse" />
        </section>

        <section id="client-uninstall" class="tut-card">
          <h3>6. 卸载上报（POST /api/v1/client/devices/uninstall）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">调用时机</span>
              在卸载流程中尽力调用：安装器/卸载脚本在停止服务、删除文件之前执行；移动端在用户确认卸载时调用。
            </li>
            <li>
              <span class="tut-step-title">请求与响应</span>
              请求头携带 <code>X-App-Key</code> 与 <code>X-Device-Id</code>，请求体可为空。
              设备存在且首次卸载时记录 <code>uninstall</code> 事件并置为已卸载，返回 <code>204 No Content</code>；
              已卸载设备重复调用同样返回 <code>204</code>（幂等，不重复记录事件）。
              若设备从未注册/不存在，服务端返回 <code>404 NOT_FOUND</code>，客户端可忽略该错误直接继续卸载。
            </li>
            <li>
              <span class="tut-step-title">重装与失败处理</span>
              重装后再次调用注册或心跳会清除卸载标记并计一次新安装。卸载上报失败不应阻塞本地卸载流程，
              可记录一次失败后继续清理，不要无限等待网络。
            </li>
          </ol>
          <TutorialCode label="Shell · 卸载上报" :code="snippets.uninstall" />
        </section>

        <section id="client-ads" class="tut-card">
          <h3>7. 开屏广告（GET /api/v1/client/splash-ad）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">获取时机与请求头</span>
              冷启动时请求一次。携带 <code>X-App-Key</code>（必需）、<code>X-Device-Id</code>（建议）、
              <code>X-Platform</code>、<code>X-Channel</code>、<code>X-App-Version</code> 用于定向匹配；
              也可通过 query 参数 <code>platform</code> / <code>channel</code> / <code>version</code> 传入（query 优先）。
            </li>
            <li>
              <span class="tut-step-title">解析响应</span>
              有匹配广告时 <code>data.ad</code> 包含 <code>id</code>、<code>media_type</code>（<code>image</code> 或 <code>video</code>）、
              <code>media_url</code>、<code>click_url</code>（未配置跳转链接时为 <code>null</code>）、<code>impression_url</code>、
              <code>display_seconds</code>（当前固定 3 秒）。无匹配广告时 <code>data.ad = null</code>（HTTP 200），直接跳过开屏。
            </li>
            <li>
              <span class="tut-step-title">展示规则</span>
              冷启动展示一次，同一次启动内不重复；视频应静音自动播放，播放失败时降级为首帧海报或跳过。
              服务端响应带 <code>Cache-Control: private, max-age=60</code>，客户端可按该时长缓存结果。
            </li>
            <li>
              <span class="tut-step-title">曝光与点击上报</span>
              展示完成后调用一次 <code>impression_url</code>（POST，无 body，返回 204），同一次展示不要重复上报。
              用户点击广告且 <code>click_url</code> 非空时，打开 <code>click_url</code>：服务端记录点击并 302 跳转到配置的目标地址
              （仅允许 http/https）；未配置点击链接时该接口返回 204，客户端不跳转。
            </li>
          </ol>
          <TutorialCode label="Shell · 开屏广告获取、曝光与点击" :code="snippets.splashAd" />
        </section>

        <section id="client-notices" class="tut-card">
          <h3>8. 安全通知（GET /api/v1/client/notices）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">获取时机与请求头</span>
              启动后、每 4 小时以及用户主动点击“检查通知”时调用。请求头携带 <code>X-App-Key</code>、
              <code>X-Device-Id</code>（用于返回确认状态 <code>acked</code>）、<code>X-Platform</code>、<code>X-Channel</code>、
              <code>X-App-Version</code>。
            </li>
            <li>
              <span class="tut-step-title">解析通知列表</span>
              响应 <code>data.notices[]</code> 字段：<code>id</code>、<code>title</code>、<code>content_md</code>、
              <code>severity</code>（<code>info</code> / <code>warning</code> / <code>critical</code>）、<code>pinned</code>、
              <code>requires_ack</code>、<code>acked</code>、<code>created_at</code>、<code>updated_at</code>。
              服务端按严重级别（critical &gt; warning &gt; info）、置顶优先、创建时间倒序返回；
              响应带 <code>Cache-Control: private, max-age=60</code>。
            </li>
            <li>
              <span class="tut-step-title">安全渲染 Markdown</span>
              客户端渲染 <code>content_md</code> 时必须进行安全清洗：禁止执行原始 HTML 与脚本，
              链接仅允许 http/https，避免存储型 XSS。
            </li>
            <li>
              <span class="tut-step-title">确认通知</span>
              当 <code>requires_ack = true</code> 且 <code>acked = false</code> 时，在用户确认阅读后调用
              <code>POST /api/v1/client/notices/{noticeId}/ack</code>：请求头携带 <code>X-App-Key</code> 与
              <code>X-Device-Id</code>，无 body，成功返回 <code>204</code>。接口幂等，重复确认只更新确认时间；
              对不存在或未生效的通知返回 <code>404</code>。
            </li>
          </ol>
          <TutorialCode label="Shell · 获取安全通知与确认" :code="snippets.notices" />
        </section>

        <section id="client-signature" class="tut-card">
          <h3>9. 请求签名（可选，产品级开关）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">何时需要签名</span>
              当管理员为产品开启“强制客户端签名”（<code>require_client_signature = true</code>）时，
              所有写操作（注册、心跳、卸载、广告曝光、通知确认等非 GET/HEAD/OPTIONS 请求）必须附带签名请求头；
              GET 请求不验签。未开启强制签名时无需计算签名。
            </li>
            <li>
              <span class="tut-step-title">准备签名请求头</span>
              使用产品 <code>app_secret</code>（<code>as_*</code>）：
              <ul class="tut-bullets">
                <li><code>X-Timestamp</code>：当前 UTC 毫秒时间戳，与服务端时间偏差不能超过 5 分钟；</li>
                <li><code>X-Nonce</code>：8–64 位随机可打印 ASCII 字符串，同一 AppKey 下 5 分钟内不可重复；</li>
                <li><code>X-Signature</code>：对 canonical 字符串计算 HMAC-SHA256 后的小写十六进制；</li>
                <li>canonical 使用原始 HTTP 方法、仅请求路径（不含 query）与原始请求体字节的 SHA-256 小写十六进制；</li>
                <li>空请求体的 hash 为 <code>e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855</code>。</li>
              </ul>
            </li>
            <li>
              <span class="tut-step-title">校验失败处理</span>
              验签失败、时间戳超窗、nonce 重复统一返回 <code>401 SIGNATURE_INVALID</code>。
              客户端应校准系统时钟、检查签名拼接顺序与 AppSecret，并有限重试；
              AppSecret 内置于客户端可能被逆向提取，签名用于防误用、防重放与简单篡改，不构成强身份认证。
            </li>
          </ol>
          <TutorialCode label="Signature · 规范字符串与计算示例" :code="snippets.signature" />
        </section>

        <section id="client-errors" class="tut-card">
          <h3>10. 错误处理、重试与隐私规范</h3>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>场景 / 错误码</th>
                  <th>客户端行为</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>网络超时 / 连接失败</td>
                  <td>指数退避重试 2s / 4s / 8s，最多 3 次；不阻塞主流程</td>
                </tr>
                <tr>
                  <td><code>429 RATE_LIMITED</code></td>
                  <td>读取 <code>Retry-After</code> 延后重试；心跳按服务端建议间隔恢复</td>
                </tr>
                <tr>
                  <td><code>401 APP_KEY_INVALID</code></td>
                  <td>停止该产品的所有客户端请求并记录本地日志（配置错误或产品未发布）</td>
                </tr>
                <tr>
                  <td><code>401 SIGNATURE_INVALID</code></td>
                  <td>校准时钟、检查签名实现与 AppSecret；不要无限重试</td>
                </tr>
                <tr>
                  <td><code>404 NOT_FOUND</code> / <code>422 VALIDATION_ERROR</code></td>
                  <td>升级/广告/通知视为无数据或参数错误；卸载时 404 可忽略；记录日志，不无限重试</td>
                </tr>
                <tr>
                  <td><code>5xx</code></td>
                  <td>退避重试；心跳可跳过本轮，不阻塞用户功能</td>
                </tr>
                <tr>
                  <td><code>403 FORBIDDEN</code></td>
                  <td>客户端接口通常不返回；若出现请检查请求路径与凭据类型</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="tut-warn">
            <strong>隐私最小化：</strong>客户端仅上报 <code>device_id</code>、版本、通道、平台、架构与可选 OS 版本，
            禁止采集 IMEI、MAC 地址、手机号、广告 ID 等硬件唯一标识；服务端对 IP 仅保存加盐哈希用于限流与粗粒度分析，
            不保存原始 IP。客户端更新不得依赖未校验的通道下发，必须校验制品的 SHA-256 与大小。
          </div>
        </section>

        <section id="client-checklist" class="tut-card">
          <h3>11. 接入自测清单</h3>
          <ul class="tut-bullets">
            <li>首次启动生成并持久化 <code>device_id</code>，重启后保持不变；</li>
            <li>调用注册接口成功，后台设备列表出现该设备且状态为在线/已安装；</li>
            <li>按 <code>next_heartbeat_seconds</code> 周期发送心跳，后台实时在线数在在线窗口内正确反映；</li>
            <li>后台发布新版本后，升级检查返回 <code>update_available = true</code> 且版本/制品信息正确；</li>
            <li>下载制品后完成大小、SHA-256 与（若存在）签名校验，安装后心跳上报新版本；</li>
            <li>管理员配置开屏广告后，冷启动获取广告并上报一次曝光；点击触发跳转与计数；</li>
            <li>管理员发布安全通知后，客户端可见；<code>requires_ack</code> 通知确认后再次获取 <code>acked = true</code>；</li>
            <li>卸载前调用卸载上报返回 204，后台设备变为“已卸载”；重装后重新注册恢复为已安装；</li>
            <li>若开启强制客户端签名，写操作签名正确通过，篡改请求体后返回 <code>401 SIGNATURE_INVALID</code>；</li>
            <li>弱网、429、401 场景按第 10 节策略处理，不影响主功能。</li>
          </ul>
        </section>

        <div class="tutorial-end">
          <span class="eyebrow">Next Step</span>
          <p>需要通过 AI 助手或 CI 上传并发布新版本？请阅读另一条独立教程。</p>
          <div class="tutorial-end__actions">
            <RouterLink to="/tutorials/ai-publish" class="btn btn--primary">
              前往 AI 助手发布教程 →
            </RouterLink>
            <RouterLink to="/tutorials" class="btn">返回全部教程</RouterLink>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
