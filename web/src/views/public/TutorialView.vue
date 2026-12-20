<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { RouterLink } from 'vue-router'

const copied = ref<string | null>(null)
let copyTimer: number | undefined

const snippets: Record<string, string> = {
  aiCheck: `# 1. 自检 Key 作用域，并读取最新的 OpenAPI 描述
curl -sS "$BASE/api/v1/open/me" -H "Authorization: Bearer $APP_HUB_KEY"
curl -sS "$BASE/api/v1/open/openapi.json"

# 2. 按 slug 查询产品与默认通道（找不到时再询问管理员或创建草稿）
curl -sS "$BASE/api/v1/open/products?slug=fw-x" -H "Authorization: Bearer $APP_HUB_KEY"
curl -sS "$BASE/api/v1/open/products/$PRODUCT_ID/channels" -H "Authorization: Bearer $APP_HUB_KEY"`,
  releaseJson: `{
  "channel": "stable",
  "version": "1.3.0",
  "platform": "firmware",
  "arch": "arm64",
  "title": "1.3.0 稳定版",
  "notes_md": "## 更新内容\\n- 修复已知问题",
  "mandatory": false,
  "min_supported_version": "1.0.0",
  "rollout_percent": 100,
  "artifacts": [
    {
      "file_id": "0193b8f3-...",
      "name": "fw-1.3.0.bin",
      "kind": "firmware"
    },
    {
      "url": "https://downloads.example.com/fw-1.3.0.md5.txt",
      "name": "fw-1.3.0.md5.txt",
      "kind": "checksum",
      "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
      "size_bytes": 64
    }
  ],
  "publish": false
}`,
  aiUpload: `# 小文件：一次性 multipart 上传（默认上限 256 MiB）
FILE_ID=$(curl -sS -X POST "$BASE/api/v1/open/uploads" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -F "purpose=artifact" \\
  -F "file=@./fw-1.3.0.bin" | jq -r '.data.file_id')

# 大文件：POST /api/v1/open/uploads/init -> PUT .../chunks/{index} -> POST .../complete
# 分片上传需预先提供 size_bytes 与 sha256，complete 成功后同样返回 file_id`,
  clientRegister: `curl -sS -X POST "$BASE/api/v1/client/devices/register" \\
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
  clientHeartbeat: `curl -sS -X POST "$BASE/api/v1/client/heartbeat" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "Content-Type: application/json" \\
  -d '{
    "app_version": "1.2.0",
    "channel": "stable",
    "platform": "android",
    "arch": "arm64",
    "os_version": "Android 14"
  }'`,
  clientUninstall: `# 卸载 / 移除前尽力上报，body 可为空，返回 204 No Content
curl -sS -X POST "$BASE/api/v1/client/devices/uninstall" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"

# 确认安全通知（requires_ack = true 时）
curl -sS -X POST "$BASE/api/v1/client/notices/$NOTICE_ID/ack" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"`,
  clientAd: `# 冷启动获取开屏广告；无匹配时 data.ad 为 null
curl -sS "$BASE/api/v1/client/splash-ad" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "X-Platform: android" \\
  -H "X-Channel: stable" \\
  -H "X-App-Version: 1.2.0"

# 展示后调用一次 impression_url；点击时打开 click_url
curl -sS -X POST "$BASE$IMPRESSION_URL" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID"`,
  clientNotices: `# 启动后、每 4 小时或用户手动检查时获取
curl -sS "$BASE/api/v1/client/notices" \\
  -H "X-App-Key: $APP_KEY" \\
  -H "X-Device-Id: $DEVICE_ID" \\
  -H "X-Platform: android" \\
  -H "X-Channel: stable" \\
  -H "X-App-Version: 1.2.0"`,
  signature: `canonical =
  X-Timestamp + "\\n" +
  X-Nonce     + "\\n" +
  HTTP_METHOD + "\\n" +
  request_path + "\\n" +      // 不含 query，如 /api/v1/client/heartbeat
  lower_hex(SHA256(raw_body)) // 空 body 为 SHA256("")

X-Signature = lower_hex(HMAC-SHA256(app_secret, canonical))`,
}

function copyCode(key: string): void {
  const text = snippets[key]
  if (!text || typeof navigator === 'undefined' || !navigator.clipboard) return
  void navigator.clipboard
    .writeText(text)
    .then(() => {
      copied.value = key
      window.clearTimeout(copyTimer)
      copyTimer = window.setTimeout(() => {
        copied.value = null
      }, 1800)
    })
    .catch(() => {
      // Clipboard access may be denied by the browser; ignore silently.
    })
}

onBeforeUnmount(() => {
  window.clearTimeout(copyTimer)
})
</script>

<template>
  <div class="container tutorial-shell">
    <header class="tutorial-hero glass-panel">
      <div class="eyebrow">Integration Guide · 接入文档</div>
      <h1>接入教程</h1>
      <p class="tutorial-lead">
        从 AI 助手通过开放 API 上传软件草稿，到客户端使用 AppKey 接入注册、心跳、升级检查、开屏广告、
        安全通知与卸载上报的完整说明。按本文档即可完成一次端到端接入。
      </p>
      <div class="tutorial-quick">
        <a href="#ai-publish" class="quick-card">
          <span class="quick-card__index">01</span>
          <div>
            <strong>AI 助手发布流程</strong>
            <span>API Key、上传制品、创建发布草稿与人工审核发布</span>
          </div>
          <span class="quick-card__arrow" aria-hidden="true">→</span>
        </a>
        <a href="#client-integration" class="quick-card">
          <span class="quick-card__index quick-card__index--blue">02</span>
          <div>
            <strong>软件接入流程</strong>
            <span>安装注册、心跳、升级、开屏广告、安全通知与卸载规范</span>
          </div>
          <span class="quick-card__arrow" aria-hidden="true">→</span>
        </a>
      </div>
    </header>

    <div class="tutorial-layout">
      <aside class="tutorial-aside">
        <nav class="tut-toc" aria-label="教程目录">
          <div class="tut-toc__group">AI 助手发布</div>
          <a href="#ai-publish">流程总览</a>
          <a href="#ai-key">1. 创建 API Key</a>
          <a href="#ai-upload">2. 上传或链接制品</a>
          <a href="#ai-release">3. 创建发布与审核</a>
          <div class="tut-toc__group">软件接入</div>
          <a href="#client-integration">接入总览</a>
          <a href="#client-headers">公共请求头</a>
          <a href="#client-install">安装与注册</a>
          <a href="#client-heartbeat">心跳规范</a>
          <a href="#client-uninstall">卸载规范</a>
          <a href="#client-upgrades">升级检查</a>
          <a href="#client-ads">开屏广告</a>
          <a href="#client-notices">安全通知</a>
          <a href="#client-security">签名、重试与隐私</a>
        </nav>
      </aside>

      <div class="tutorial-content">
        <section id="ai-publish" class="tut-card">
          <div class="eyebrow">Part 01 — AI Assistant</div>
          <h2>AI 助手发布流程</h2>
          <p>
            AI 助手、CI 流水线或脚本通过带作用域的 API Key 调用
            <code>/api/v1/open/*</code>，完成“查产品 → 传制品 → 建发布草稿 → 人工审核发布”。
            默认推荐使用<strong>仅草稿权限</strong>，由管理员在后台确认后发布，避免误操作直接影响线上。
          </p>
          <div class="tut-note">
            <strong>凭据区别：</strong>Open API Key 以 <code>ahk_</code> 开头，通过
            <code>Authorization: Bearer ahk_...</code> 传递，只能调用 <code>/api/v1/open/*</code>；
            请勿与客户端 AppKey（<code>ak_...</code>）混用。
          </div>
        </section>

        <section id="ai-key" class="tut-card">
          <h3>1. 创建 API Key 并配置 AI 助手</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">在后台创建密钥</span>
              登录管理后台 → 左侧“API 密钥” → “创建密钥”，填写名称并选择权限模板。
              明文 Token 仅在创建成功后显示一次，请立即保存到环境变量（例如
              <code>APP_HUB_KEY</code>）或密钥管理器中，不要提交到代码仓库。
            </li>
            <li>
              <span class="tut-step-title">确认作用域与 Base URL</span>
              将 <code>APP_HUB_BASE_URL</code>（站点地址）与 <code>APP_HUB_KEY</code>
              提供给 AI 助手。助手可先调用 <code>GET /api/v1/open/me</code> 自检作用域，并读取
              <code>GET /api/v1/open/openapi.json</code> 获取最新的参数结构。
            </li>
          </ol>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>模板</th>
                  <th>作用域</th>
                  <th>适用场景</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><strong>AI 上传（仅草稿）</strong>（推荐）</td>
                  <td>
                    <code>products:read</code> <code>products:write</code>
                    <code>channels:write</code> <code>uploads:write</code>
                    <code>releases:read</code> <code>releases:write</code>
                  </td>
                  <td>AI 上传构建产物为草稿，由管理员审核发布</td>
                </tr>
                <tr>
                  <td>AI 上传并可发布</td>
                  <td>上述作用域 + <code>releases:publish</code></td>
                  <td>受信任的自动化流水线，需要端到端自动上线</td>
                </tr>
                <tr>
                  <td>只读监控</td>
                  <td><code>products:read</code> <code>releases:read</code> <code>metrics:read</code></td>
                  <td>看板、报表与发布后状态确认</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('aiCheck')">
                {{ copied === 'aiCheck' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.aiCheck }}</code></pre>
          </div>
          <p class="tut-small">
            写操作（创建产品、发布、上传完成）建议携带 <code>Idempotency-Key</code>（8–128 字符，如
            UUID），24 小时内相同 Key+请求体可安全重试；缺少作用域返回
            <code>403 FORBIDDEN</code>，不会静默降级。
          </p>
        </section>

        <section id="ai-upload" class="tut-card">
          <h3>2. 查询产品或创建草稿，上传制品</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">查询产品与升级通道</span>
              <code>GET /api/v1/open/products?slug=...</code> 查询产品，再通过
              <code>GET /api/v1/open/products/{id}/channels</code> 读取通道（默认通道通常为
              <code>stable</code>）。找不到产品时，如 Key 具备 <code>products:write</code>，可调用
              <code>POST /api/v1/open/products</code> 创建草稿（slug 冲突返回 409，并附带既有产品 id）。
            </li>
            <li>
              <span class="tut-step-title">上传制品文件</span>
              小文件使用 <code>POST /api/v1/open/uploads</code>（<code>multipart/form-data</code>，字段
              <code>file</code> 与 <code>purpose=artifact</code>，默认上限 256 MiB）；大文件使用分片上传：
              <code>init</code> → 逐片 <code>PUT .../chunks/{index}</code> → <code>complete</code>。
              响应返回 <code>file_id</code>、大小与 SHA-256。
            </li>
            <li>
              <span class="tut-step-title">也可以使用外部链接制品</span>
              无需上传文件时，可直接提供外部链接 <code>url</code>（仅允许 <code>http/https</code>），
              并可选填写 <code>sha256</code>（64 位十六进制）与 <code>size_bytes</code> 供客户端校验。
              在创建发布或追加制品的 <code>artifacts</code> 中填写 <code>url</code> 即可；后台发布页的
              “添加链接制品”与 Open API 均支持该方式。
            </li>
          </ol>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('aiUpload')">
                {{ copied === 'aiUpload' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.aiUpload }}</code></pre>
          </div>
        </section>

        <section id="ai-release" class="tut-card">
          <h3>3. 创建发布草稿、回读确认与人工发布</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">创建发布草稿</span>
              调用 <code>POST /api/v1/open/products/{id}/releases</code>。版本号必须为 SemVer（不带
              <code>v</code> 前缀）；<code>platform</code> / <code>arch</code> 与客户端检查时保持一致
              （如 <code>firmware</code> / <code>arm64</code>）；<code>publish</code> 缺省为
              <code>false</code>，只生成草稿，公开站与客户端升级接口均不可见。
            </li>
            <li>
              <span class="tut-step-title">回读并报告结果</span>
              调用 <code>GET /api/v1/open/releases/{id}</code> 确认状态为
              <code>draft</code>、制品已挂载，然后向用户报告版本号、<code>file_id</code>、
              <code>sha256</code> 以及待审核状态。
            </li>
            <li>
              <span class="tut-step-title">管理员审核发布</span>
              管理员进入后台“产品管理 → 版本与发布”，选择草稿并点击“发布版本”；若产品本身仍是草稿，
              再在“产品管理”中点击“发布”。具备 <code>releases:publish</code> 作用域的 Key
              可在创建请求中传 <code>"publish": true</code>，或调用
              <code>POST /api/v1/open/releases/{id}/publish</code> 直接发布；缺少该作用域时将返回
              <code>403 FORBIDDEN</code>，需显式申请授权。
            </li>
          </ol>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>JSON · POST /api/v1/open/products/{id}/releases</span>
              <button type="button" class="tut-copy" @click="copyCode('releaseJson')">
                {{ copied === 'releaseJson' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.releaseJson }}</code></pre>
          </div>
          <div class="tut-warn">
            <strong>防误操作：</strong>AI 助手没有管理端会话权限；默认草稿流程可由管理员检查制品来源、
            校验和与更新日志后再发布。发布后该版本才会出现在公开详情页、升级检查和客户端下发中。
          </div>
        </section>

        <section id="client-integration" class="tut-card">
          <div class="eyebrow">Part 02 — Client Integration</div>
          <h2>软件接入流程</h2>
          <p>
            手机 APP、PC 程序、CLI、固件或镜像内置的更新代理通过产品专属的
            <code>AppKey（ak_...）</code> 调用 <code>/api/v1/client/*</code>。一份典型接入包含：
            安装完成时注册 → 运行期间定时心跳 → 启动后与定时检查升级 → 冷启动获取开屏广告 →
            定期获取安全通知 → 卸载前上报卸载。
          </p>
          <div class="tut-note">
            <strong>接入准备：</strong>管理后台创建产品后会自动生成 <code>app_key</code>；客户端首次运行生成
            并持久化一个 UUID 作为 <code>device_id</code>（同一设备多进程共享，不要每次启动重新生成）。
            响应均为统一信封 <code>{ success, data, error, meta }</code>，客户端应忽略未知字段以保持向前兼容。
          </div>
        </section>

        <section id="client-headers" class="tut-card">
          <h3>公共请求头与基础约定</h3>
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
                  <td>产品 AppKey（<code>ak_*</code>），产品必须处于可访问状态</td>
                </tr>
                <tr>
                  <td><code>X-Device-Id</code></td>
                  <td>写操作与设备接口</td>
                  <td>客户端持久化设备 ID，8–64 字符 <code>[A-Za-z0-9._:-]</code>；用于心跳、灰度分桶与通知确认</td>
                </tr>
                <tr>
                  <td><code>X-App-Version</code> / <code>X-Platform</code> / <code>X-Arch</code></td>
                  <td>定向接口</td>
                  <td>当前版本（SemVer）、平台（<code>android</code> / <code>ios</code> / <code>windows</code> / <code>linux</code> / <code>macos</code> / <code>firmware</code> / <code>generic</code>）与架构（<code>x86_64</code> / <code>arm64</code> / <code>armv7</code> / <code>any</code>）</td>
                </tr>
                <tr>
                  <td><code>X-Channel</code></td>
                  <td>否</td>
                  <td>升级通道 slug；缺省使用产品默认通道</td>
                </tr>
                <tr>
                  <td><code>Content-Type</code></td>
                  <td>POST 时</td>
                  <td><code>application/json</code></td>
                </tr>
                <tr>
                  <td><code>X-Timestamp</code> / <code>X-Nonce</code> / <code>X-Signature</code></td>
                  <td>开启强制签名时</td>
                  <td>产品启用 <code>require_client_signature</code> 时，写操作必须附带 HMAC-SHA256 签名，见文末</td>
                </tr>
              </tbody>
            </table>
          </div>
          <p class="tut-small">
            所有时间均为 UTC 毫秒整数；不确定的错误可记录 <code>meta.request_id</code> 便于服务端排查。
          </p>
        </section>

        <section id="client-install" class="tut-card">
          <h3>安装与注册规范</h3>
          <p>
            首次启动、安装完成或重装完成后调用 <code>POST /api/v1/client/devices/register</code>，
            上报设备平台、架构、系统版本、通道与当前应用版本。服务端按“首次安装”登记设备并返回实际使用的通道、
            服务器时间与建议心跳间隔。
          </p>
          <ul class="tut-bullets">
            <li>请求头：<code>X-App-Key</code>、<code>X-Device-Id</code>；请求体：<code>platform</code>、<code>arch</code>、<code>os_version</code>（可选）、<code>channel</code>（可选）、<code>app_version</code>。</li>
            <li>接口幂等：活跃设备重复注册只刷新信息，不重复计安装；已卸载设备重新注册会清除卸载标记并计一次新安装。</li>
            <li>即使客户端错过注册直接发送心跳，服务端也会按首次安装自动登记，避免安装统计丢失。</li>
            <li>安装脚本/客户端应把 <code>device_id</code> 写入用户私有配置目录；卸载时仅清理自身数据，不上报额外硬件标识。</li>
          </ul>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('clientRegister')">
                {{ copied === 'clientRegister' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.clientRegister }}</code></pre>
          </div>
        </section>

        <section id="client-heartbeat" class="tut-card">
          <h3>心跳规范</h3>
          <p>
            应用运行或位于前台期间，按服务端建议间隔调用
            <code>POST /api/v1/client/heartbeat</code>。建议初始间隔 60 秒，并以响应中的
            <code>next_heartbeat_seconds</code>（范围 30–3600）为准。服务端通过
            <code>last_seen_at</code> 判断在线状态，默认在线窗口 300 秒（<code>online_window_ms</code>）。
          </p>
          <ul class="tut-bullets">
            <li>请求体：<code>app_version</code>、<code>channel</code>、<code>platform</code>、<code>arch</code>、<code>os_version</code>（可选）。</li>
            <li>响应：<code>server_time</code> 与 <code>next_heartbeat_seconds</code>；心跳只更新设备在线状态与当前版本，不写事件流水。</li>
            <li>失败重试：按 2s / 4s / 8s 退避，最多 3 次；收到 <code>429</code> 遵守 <code>Retry-After</code>；收到 <code>401 APP_KEY_INVALID</code> 停止重试并记录本地日志。</li>
            <li>进入后台时可降低频率，但不要低于服务端给出的下限；网络不可用不应阻塞主功能。</li>
          </ul>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('clientHeartbeat')">
                {{ copied === 'clientHeartbeat' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.clientHeartbeat }}</code></pre>
          </div>
        </section>

        <section id="client-uninstall" class="tut-card">
          <h3>卸载上报规范</h3>
          <p>
            在删除程序文件前、卸载脚本停止服务后，或移动端用户确认卸载时，应尽力调用
            <code>POST /api/v1/client/devices/uninstall</code>。请求头携带 <code>X-App-Key</code> 与
            <code>X-Device-Id</code>，请求体可为空，成功返回 <code>204 No Content</code>。
          </p>
          <ul class="tut-bullets">
            <li>接口幂等：已卸载设备重复调用不会重复记录卸载事件。</li>
            <li>卸载上报后设备状态变为“已卸载”；重装后再次调用注册或心跳会恢复为在装并计一次新安装。</li>
            <li>卸载上报失败不阻塞卸载流程，可在本地记录一次失败后继续清理；不要无限等待网络。</li>
            <li>移动端与桌面端均建议在上报完成后保留匿名设备 ID 的策略由产品自定，重装同一设备可沿用或重新生成。</li>
          </ul>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('clientUninstall')">
                {{ copied === 'clientUninstall' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.clientUninstall }}</code></pre>
          </div>
        </section>

        <section id="client-upgrades" class="tut-card">
          <h3>升级检查规范</h3>
          <p>
            启动后延迟约 10 秒以及之后每 6 小时调用一次
            <code>POST /api/v1/client/updates/check</code>，请求头携带 <code>X-App-Key</code> 与
            <code>X-Device-Id</code>（用于灰度分桶）。建议在升级前先询问用户或按产品策略执行。
          </p>
          <ul class="tut-bullets">
            <li>请求体：<code>current_version</code>（严格 SemVer；新设备可传空字符串或 <code>0.0.0</code>）、<code>channel</code>（可选）、<code>platform</code>、<code>arch</code>（与后台发布保持一致）。</li>
            <li>响应关键字段：<code>update_available</code>、<code>mandatory</code>、<code>reason</code>（<code>newer_version</code> / <code>mandatory_release</code> / <code>below_min_supported</code>）、<code>latest_version</code> 与 <code>release</code>。</li>
            <li><code>release.artifacts[]</code> 包含 <code>name</code>、<code>kind</code>、<code>size_bytes</code>、<code>sha256</code>、<code>signature</code> 与 <code>download_url</code>。<code>download_url</code> 可能是本站公开文件地址，也可能是管理员配置的外部链接地址。</li>
            <li>下载后必须校验版本与服务端一致；若提供了非空 <code>sha256</code> 与 <code>size_bytes</code>，必须校验大小与 SHA-256；若 <code>signature</code> 非空且客户端内置产品公钥，则校验 Ed25519 签名。校验失败不得安装。</li>
            <li>下载支持 HTTP Range 断点续传；<code>mandatory = true</code> 时客户端应阻止继续使用旧版本并按产品交互引导升级；<code>below_min_supported</code> 表示当前版本已不被支持。</li>
          </ul>
          <div class="tut-note">
            <strong>外部链接制品：</strong>当制品通过 <code>url</code> 提供时，客户端拿到的是该外部链接；
            建议管理员在配置链接时填写 SHA-256 与文件大小，使客户端能够完成完整性校验。外链下载不经本站计数。
          </div>
        </section>

        <section id="client-ads" class="tut-card">
          <h3>开屏广告规范</h3>
          <p>
            冷启动时调用 <code>GET /api/v1/client/splash-ad</code>，通过请求头
            <code>X-App-Key</code>、<code>X-Device-Id</code>、<code>X-Platform</code>、
            <code>X-Channel</code>、<code>X-App-Version</code> 定向匹配（也可通过同名 query
            <code>platform</code> / <code>channel</code> / <code>version</code> 传入）。
          </p>
          <ul class="tut-bullets">
            <li>响应 <code>data.ad</code> 包含 <code>id</code>、<code>media_type</code>（image/video）、<code>media_url</code>、<code>click_url</code>、<code>impression_url</code> 与 <code>display_seconds</code>；无匹配时 <code>data.ad = null</code>，直接跳过开屏即可。</li>
            <li>展示时机：冷启动展示一次，同一次启动内不重复；<code>display_seconds</code> 首期固定 3 秒。视频应静音自动播放，失败时降级为首帧或跳过。</li>
            <li>展示完成后调用一次 <code>impression_url</code>（POST，无 body），携带公共请求头；同一次展示不要重复上报。</li>
            <li>用户点击广告时打开 <code>click_url</code>，由服务端 302 跳转并计数；未配置跳转链接时返回 204，客户端不跳转。</li>
            <li>服务端响应带 <code>Cache-Control: private, max-age=60</code>，客户端可按时长缓存结果，但每次冷启动仍应正常请求。</li>
          </ul>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('clientAd')">
                {{ copied === 'clientAd' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.clientAd }}</code></pre>
          </div>
        </section>

        <section id="client-notices" class="tut-card">
          <h3>安全通知规范</h3>
          <p>
            启动后、每 4 小时以及用户主动点击“检查通知”时调用
            <code>GET /api/v1/client/notices</code>。请求头携带 <code>X-App-Key</code>、
            <code>X-Device-Id</code>、<code>X-Platform</code>、<code>X-Channel</code> 与
            <code>X-App-Version</code>，服务端按产品、平台、通道、版本与时间窗过滤。
          </p>
          <ul class="tut-bullets">
            <li>响应 <code>data.notices[]</code> 字段：<code>id</code>、<code>title</code>、<code>content_md</code>、<code>severity</code>（<code>info</code> / <code>warning</code> / <code>critical</code>）、<code>pinned</code>、<code>requires_ack</code>、<code>acked</code>、<code>created_at</code>、<code>updated_at</code>。</li>
            <li>服务端按严重级别（critical &gt; warning &gt; info）、置顶优先、创建时间倒序返回，客户端可按该顺序展示。</li>
            <li>渲染 <code>content_md</code> 时必须安全清洗：禁止执行原始 HTML/脚本，链接仅允许 http/https；建议复用与站内一致的 Markdown 渲染策略。</li>
            <li>当 <code>requires_ack = true</code> 且用户已确认阅读时，调用
              <code>POST /api/v1/client/notices/{noticeId}/ack</code>（请求头 <code>X-App-Key</code> 与
              <code>X-Device-Id</code>，无 body，返回 204），接口幂等，重复确认只更新确认时间。</li>
            <li>响应带 <code>Cache-Control: private, max-age=60</code>；失败时按通用重试策略处理，不阻塞启动流程。</li>
          </ul>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Shell</span>
              <button type="button" class="tut-copy" @click="copyCode('clientNotices')">
                {{ copied === 'clientNotices' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.clientNotices }}</code></pre>
          </div>
        </section>

        <section id="client-security" class="tut-card">
          <h3>请求签名、重试与隐私规范</h3>
          <p>
            当产品在后台开启“强制客户端签名”（<code>require_client_signature</code>）时，
            所有写操作（注册、心跳、卸载、广告展示计数、通知确认等）必须附加
            <code>X-Timestamp</code>、<code>X-Nonce</code> 与 <code>X-Signature</code>：
            时间戳与服务端偏差不超过 5 分钟，<code>X-Nonce</code> 为 8–64 位随机串且 5 分钟内不可重复。
          </p>
          <div class="tut-code">
            <div class="tut-code__head">
              <span>Signature Canonical String</span>
              <button type="button" class="tut-copy" @click="copyCode('signature')">
                {{ copied === 'signature' ? '已复制' : '复制' }}
              </button>
            </div>
            <pre><code>{{ snippets.signature }}</code></pre>
          </div>
          <ul class="tut-bullets">
            <li>签名使用产品 <code>app_secret</code>（<code>as_*</code>），结果以小写 hex 放入 <code>X-Signature</code>；验签失败、时间戳超窗、nonce 重放统一返回 <code>401 SIGNATURE_INVALID</code>。</li>
            <li>AppSecret 内置于客户端，可能被逆向提取；签名用于防误用、防重放与简单篡改，<strong>不构成强身份认证</strong>。安装包完整性依赖 SHA-256 与可选 Ed25519 签名。</li>
            <li>弱网重试：连接失败按 2s / 4s / 8s 退避、最多 3 次；<code>429</code> 读取 <code>Retry-After</code>；<code>401 APP_KEY_INVALID</code> 停止该产品的客户端请求并记录日志；<code>401 SIGNATURE_INVALID</code> 校准时钟、检查签名实现后有限重试；<code>5xx</code> 退避重试。</li>
            <li>隐私最小化：客户端仅上报 <code>device_id</code>、版本、通道、平台、架构与可选 OS 版本，禁止采集 IMEI、MAC、手机号、广告 ID 等硬件唯一标识；服务端 IP 仅保存加盐哈希用于限流与粗粒度分析。</li>
          </ul>
          <div class="tut-warn">
            <strong>错误码速查：</strong><code>401 APP_KEY_INVALID</code> 配置错误/产品不可用；
            <code>403 FORBIDDEN</code> 缺少作用域；<code>404</code> 资源不存在；
            <code>409</code> 唯一约束或幂等冲突；<code>422</code> 参数校验失败；
            <code>429</code> 请求过于频繁；<code>5xx</code> 服务端异常。
          </div>
        </section>

        <div class="tutorial-end">
          <span class="eyebrow">Ready to ship?</span>
          <p>完成接入后可在后台创建产品与版本，并回到公开站查看展示效果。</p>
          <div class="tutorial-end__actions">
            <RouterLink to="/products" class="btn btn--primary">浏览产品</RouterLink>
            <RouterLink to="/admin" class="btn">进入管理后台</RouterLink>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tutorial-shell {
  padding-top: 40px;
  padding-bottom: 80px;
}

.tutorial-hero {
  position: relative;
  overflow: hidden;
  padding: clamp(28px, 4vw, 48px);
  border-radius: var(--radius-lg);
  border: 1px solid rgba(96, 165, 250, 0.18);
  background:
    radial-gradient(circle at 12% 0%, rgba(34, 211, 238, 0.16), transparent 42%),
    radial-gradient(circle at 92% 20%, rgba(139, 92, 246, 0.16), transparent 46%),
    linear-gradient(150deg, rgba(13, 28, 62, 0.72), rgba(5, 12, 32, 0.68));
  box-shadow: var(--shadow-card);
}

.tutorial-hero::before {
  content: "";
  position: absolute;
  inset: 0;
  background:
    linear-gradient(rgba(96, 165, 250, 0.06) 1px, transparent 1px),
    linear-gradient(90deg, rgba(96, 165, 250, 0.06) 1px, transparent 1px);
  background-size: 42px 42px;
  mask-image: radial-gradient(ellipse 80% 90% at 30% 20%, #000 10%, transparent 78%);
  -webkit-mask-image: radial-gradient(ellipse 80% 90% at 30% 20%, #000 10%, transparent 78%);
  pointer-events: none;
}

.tutorial-hero > * {
  position: relative;
}

.tutorial-hero h1 {
  margin: 12px 0 14px;
  font-family: var(--font-display);
  font-size: clamp(34px, 5vw, 56px);
  font-weight: 700;
  letter-spacing: -0.035em;
  line-height: 1.1;
  color: #f4faff;
  text-shadow: 0 0 36px rgba(34, 211, 238, 0.18);
}

.tutorial-lead {
  margin: 0;
  max-width: 72ch;
  font-size: 15px;
  line-height: 1.85;
  color: #a9bfe0;
}

.tutorial-quick {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
  margin-top: 26px;
}

.quick-card {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 16px 18px;
  border-radius: var(--radius-md);
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: linear-gradient(150deg, rgba(16, 34, 72, 0.66), rgba(6, 14, 36, 0.52));
  backdrop-filter: blur(14px);
  transition: transform var(--duration-normal) var(--ease-out), border-color var(--duration-normal) var(--ease-out), box-shadow var(--duration-normal) var(--ease-out);
}

.quick-card:hover {
  transform: translateY(-3px);
  border-color: rgba(34, 211, 238, 0.42);
  box-shadow: 0 16px 38px rgba(0, 0, 0, 0.34), 0 0 24px rgba(34, 211, 238, 0.12);
}

.quick-card__index {
  width: 38px;
  height: 38px;
  border-radius: 12px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 700;
  color: #02131f;
  background: linear-gradient(140deg, #67e8f9, #22d3ee);
  box-shadow: 0 0 18px rgba(34, 211, 238, 0.32);
}

.quick-card__index--blue {
  background: linear-gradient(140deg, #a78bfa, #3b82f6);
  color: #f8faff;
  box-shadow: 0 0 18px rgba(99, 102, 241, 0.34);
}

.quick-card div {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.quick-card strong {
  font-family: var(--font-display);
  font-size: 15px;
  color: #eef8ff;
}

.quick-card div span {
  font-size: 12px;
  color: var(--color-ink-muted);
  line-height: 1.55;
}

.quick-card__arrow {
  margin-left: auto;
  color: var(--color-accent);
  font-family: var(--font-mono);
  transition: transform var(--duration-fast) var(--ease-out);
}

.quick-card:hover .quick-card__arrow {
  transform: translateX(3px);
}

.tutorial-layout {
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
  gap: 26px;
  align-items: start;
  margin-top: 26px;
}

.tutorial-aside {
  position: sticky;
  top: calc(var(--header-height) + 20px);
}

.tut-toc {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 14px 10px;
  border-radius: var(--radius-md);
  border: 1px solid rgba(96, 165, 250, 0.14);
  background: rgba(8, 18, 42, 0.62);
  backdrop-filter: blur(16px);
}

.tut-toc__group {
  padding: 10px 10px 4px;
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: #5f7a9f;
}

.tut-toc__group:first-child {
  padding-top: 4px;
}

.tut-toc a {
  padding: 6px 10px;
  border-radius: 8px;
  font-size: 12.5px;
  color: var(--color-ink-muted);
  transition: color var(--duration-fast) var(--ease-out), background var(--duration-fast) var(--ease-out);
}

.tut-toc a:hover {
  color: #9ff3fc;
  background: rgba(34, 211, 238, 0.08);
}

.tutorial-content {
  display: flex;
  flex-direction: column;
  gap: 18px;
  min-width: 0;
}

.tut-card {
  scroll-margin-top: calc(var(--header-height) + 24px);
  padding: clamp(22px, 3vw, 34px);
  border-radius: 22px;
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  backdrop-filter: blur(16px) saturate(140%);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.26);
}

.tut-card h2 {
  font-family: var(--font-display);
  font-size: clamp(23px, 2.8vw, 30px);
  font-weight: 700;
  letter-spacing: -0.025em;
  color: #f2f9ff;
  margin: 8px 0 14px;
}

.tut-card h3 {
  font-family: var(--font-display);
  font-size: clamp(18px, 2vw, 21px);
  font-weight: 600;
  color: #e9f6ff;
  margin: 0 0 12px;
}

.tut-card p,
.tut-card li {
  font-size: 14px;
  line-height: 1.85;
  color: #a9bfe0;
}

.tut-card p {
  margin: 0 0 12px;
}

.tut-card p:last-child {
  margin-bottom: 0;
}

.tut-card strong {
  color: #eaf6ff;
  font-weight: 600;
}

.tut-small {
  font-size: 12.5px !important;
  color: #8ba2c7 !important;
}

.tut-card code {
  font-family: var(--font-mono);
  font-size: 12px;
  padding: 2px 6px;
  border-radius: 6px;
  color: #a5f3fc;
  background: rgba(34, 211, 238, 0.09);
  border: 1px solid rgba(34, 211, 238, 0.14);
  word-break: break-word;
}

.tut-note,
.tut-warn {
  margin: 14px 0;
  padding: 12px 14px;
  border-radius: 12px;
  font-size: 13px;
  line-height: 1.8;
  color: #aec6e8;
}

.tut-note {
  border: 1px solid rgba(34, 211, 238, 0.2);
  background: rgba(34, 211, 238, 0.06);
}

.tut-warn {
  border: 1px solid rgba(251, 191, 36, 0.24);
  background: rgba(251, 191, 36, 0.06);
  color: #d7c698;
}

.tut-warn strong,
.tut-note strong {
  color: #f3fbff;
}

.tut-steps {
  counter-reset: step;
  list-style: none;
  padding: 0;
  margin: 12px 0 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.tut-steps > li {
  position: relative;
  counter-increment: step;
  padding: 13px 16px 13px 54px;
  border-radius: 14px;
  border: 1px solid rgba(96, 165, 250, 0.14);
  background: rgba(6, 14, 34, 0.42);
}

.tut-steps > li::before {
  content: counter(step, decimal-leading-zero);
  position: absolute;
  left: 14px;
  top: 14px;
  width: 28px;
  height: 28px;
  border-radius: 9px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 700;
  color: #02131f;
  background: linear-gradient(140deg, #67e8f9, #3b82f6);
  box-shadow: 0 0 16px rgba(34, 211, 238, 0.26);
}

.tut-step-title {
  display: block;
  margin-bottom: 3px;
  font-size: 14.5px;
  font-weight: 600;
  color: #eaf6ff;
}

.tut-bullets {
  margin: 10px 0 14px;
  padding-left: 20px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.tut-bullets li::marker {
  color: #22d3ee;
}

.tut-table-wrap {
  margin: 14px 0 16px;
  overflow-x: auto;
  border: 1px solid rgba(96, 165, 250, 0.14);
  border-radius: 14px;
}

.tut-table-wrap table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

.tut-table-wrap th {
  padding: 10px 12px;
  text-align: left;
  background: rgba(16, 32, 68, 0.62);
  font-family: var(--font-mono);
  font-size: 10.5px;
  font-weight: 500;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: #9db4d8;
  white-space: nowrap;
}

.tut-table-wrap td {
  padding: 10px 12px;
  border-top: 1px solid rgba(96, 165, 250, 0.12);
  vertical-align: top;
  line-height: 1.7;
  color: #aec6e8;
}

.tut-code {
  margin: 14px 0 16px;
  border-radius: 14px;
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: rgba(2, 8, 20, 0.72);
  overflow: hidden;
}

.tut-code__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 12px;
  border-bottom: 1px solid rgba(96, 165, 250, 0.12);
  background: rgba(10, 22, 48, 0.6);
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.08em;
  color: #6d8ab5;
}

.tut-copy {
  padding: 3px 10px;
  border-radius: 999px;
  border: 1px solid rgba(34, 211, 238, 0.24);
  background: rgba(34, 211, 238, 0.08);
  color: #8eedfa;
  font-family: var(--font-mono);
  font-size: 10px;
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-out), border-color var(--duration-fast) var(--ease-out);
}

.tut-copy:hover {
  background: rgba(34, 211, 238, 0.16);
  border-color: rgba(34, 211, 238, 0.5);
}

.tut-code pre {
  margin: 0;
  padding: 14px 16px;
  overflow-x: auto;
  max-height: 420px;
}

.tut-code code {
  display: block;
  padding: 0;
  border: none;
  background: none;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.7;
  color: #cfe9ff;
  white-space: pre;
  word-break: normal;
}

.tutorial-end {
  padding: 24px 26px;
  border-radius: 20px;
  border: 1px dashed rgba(96, 165, 250, 0.24);
  background: rgba(7, 15, 38, 0.46);
  text-align: center;
}

.tutorial-end p {
  margin: 8px 0 16px;
  font-size: 13px;
  color: var(--color-ink-muted);
}

.tutorial-end__actions {
  display: flex;
  justify-content: center;
  flex-wrap: wrap;
  gap: 10px;
}

@media (max-width: 960px) {
  .tutorial-layout {
    grid-template-columns: minmax(0, 1fr);
  }

  .tutorial-aside {
    position: static;
  }

  .tut-toc {
    flex-direction: row;
    flex-wrap: wrap;
    gap: 4px;
    padding: 10px;
  }

  .tut-toc__group {
    display: none;
  }

  .tut-toc a {
    padding: 5px 10px;
    border: 1px solid rgba(96, 165, 250, 0.14);
    font-size: 12px;
  }
}

@media (max-width: 640px) {
  .tutorial-shell {
    padding-top: 24px;
    padding-bottom: 56px;
  }

  .tutorial-quick {
    grid-template-columns: minmax(0, 1fr);
  }

  .tut-card {
    padding: 18px 16px;
    border-radius: 18px;
  }

  .tut-steps > li {
    padding: 12px 12px 12px 48px;
  }

  .tut-steps > li::before {
    left: 10px;
    top: 12px;
    width: 26px;
    height: 26px;
  }
}
</style>
