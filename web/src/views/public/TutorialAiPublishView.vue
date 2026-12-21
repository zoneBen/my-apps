<script setup lang="ts">
import { RouterLink } from 'vue-router'
import TutorialCode from '../../components/TutorialCode.vue'

const snippets = {
  step1Check: `# 环境变量（仅在本地 shell / 密钥管理器中保存，不要提交到代码仓库）
export BASE="https://apps.example.com"
export APP_HUB_KEY="ahk_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"

# 1) 校验 Key 是否有效并查看作用域
curl -sS "$BASE/api/v1/open/me" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 2) 首次接入建议读取 OpenAPI 描述并缓存
curl -sS "$BASE/api/v1/open/openapi.json" > apphub-openapi.json`,
  step2Product: `# 1) 按 slug 精确查询产品或按 q 模糊搜索
curl -sS "$BASE/api/v1/open/products?slug=fw-x" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 2) 若产品不存在，且 Key 拥有 products:write，可创建产品草稿
curl -sS -X POST "$BASE/api/v1/open/products" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Content-Type: application/json" \\
  -H "Idempotency-Key: create-product-fw-x" \\
  -d '{
    "slug": "fw-x",
    "name": "示例固件",
    "type": "firmware",
    "summary": "AI 助手创建的固件草稿",
    "description_md": "# 示例固件\\n\\n由自动化流程创建。",
    "tags": ["firmware", "ai"]
  }'

# 3) 查看可用升级通道（创建产品时会自动生成默认通道 stable）
curl -sS "$BASE/api/v1/open/products/$PRODUCT_ID/channels" \\
  -H "Authorization: Bearer $APP_HUB_KEY"`,
  step3OneShot: `# 小文件一次性上传：multipart/form-data，默认上限 256 MiB
curl -sS -X POST "$BASE/api/v1/open/uploads" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -F "purpose=artifact" \\
  -F "file=@./build/fw-x-1.3.0.bin"

# 响应中读取 file_id：
# {"success":true,"data":{"file_id":"0193...","file":{"sha256":"...","size_bytes":...,...}}}`,
  step3Chunked: `# 1) 计算大小与 SHA-256
FILE="./build/fw-x-1.3.0.bin"
SIZE=$(stat -c%s "$FILE")
SHA=$(sha256sum "$FILE" | cut -d' ' -f1)

# 2) 初始化分片上传
curl -sS -X POST "$BASE/api/v1/open/uploads/init" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Content-Type: application/json" \\
  -d "{
    \\"filename\\": \\"fw-x-1.3.0.bin\\",
    \\"content_type\\": \\"application/octet-stream\\",
    \\"size_bytes\\": $SIZE,
    \\"sha256\\": \\"$SHA\\",
    \\"chunk_size\\": 8388608,
    \\"purpose\\": \\"artifact\\"
  }"

# 3) 按返回的 chunk_size / total_chunks 逐片上传（可并发，最多建议 3 并发）
curl -sS -X PUT "$BASE/api/v1/open/uploads/$UPLOAD_ID/chunks/0" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Content-Type: application/octet-stream" \\
  --data-binary @chunk-0.part

# 4) 断点续传前查询已上传分片
curl -sS "$BASE/api/v1/open/uploads/$UPLOAD_ID" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 5) 全部分片完成后合并校验，返回 file_id
curl -sS -X POST "$BASE/api/v1/open/uploads/$UPLOAD_ID/complete" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Idempotency-Key: complete-fw-x-1.3.0-arm64"

# 6) 放弃上传时取消会话
curl -sS -X DELETE "$BASE/api/v1/open/uploads/$UPLOAD_ID" \\
  -H "Authorization: Bearer $APP_HUB_KEY"`,
  step4ReleaseJson: `{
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
      "name": "fw-x-1.3.0.bin",
      "kind": "firmware"
    },
    {
      "url": "https://downloads.example.com/fw-x-1.3.0.sha256",
      "name": "fw-x-1.3.0.sha256",
      "kind": "checksum",
      "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
      "size_bytes": 64
    }
  ],
  "publish": false
}`,
  step4ReleaseCurl: `curl -sS -X POST "$BASE/api/v1/open/products/$PRODUCT_ID/releases" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Content-Type: application/json" \\
  -H "Idempotency-Key: release-fw-x-1.3.0-arm64" \\
  -d @release.json`,
  step4AppendArtifact: `# 仅草稿发布可追加或移除制品
curl -sS -X POST "$BASE/api/v1/open/releases/$RELEASE_ID/artifacts" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{
    "url": "https://downloads.example.com/fw-x-1.3.0.tar.gz",
    "name": "fw-x-1.3.0.tar.gz",
    "kind": "archive"
  }'

# 移除草稿中的制品
curl -sS -X DELETE "$BASE/api/v1/open/releases/$RELEASE_ID/artifacts/$ARTIFACT_ID" \\
  -H "Authorization: Bearer $APP_HUB_KEY"`,
  step5Readback: `# 回读发布详情，确认状态为 draft 且制品已挂载
curl -sS "$BASE/api/v1/open/releases/$RELEASE_ID" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 也可列出该产品的全部发布（含草稿）
curl -sS "$BASE/api/v1/open/products/$PRODUCT_ID/releases?status=draft" \\
  -H "Authorization: Bearer $APP_HUB_KEY"`,
  step6AutoPublish: `# 方式 A：创建草稿时直接发布（需要 releases:publish 作用域）
curl -sS -X POST "$BASE/api/v1/open/products/$PRODUCT_ID/releases" \\
  -H "Authorization: Bearer $APP_HUB_KEY" \\
  -H "Content-Type: application/json" \\
  -H "Idempotency-Key: release-fw-x-1.3.1-arm64" \\
  -d '{
    "channel": "stable",
    "version": "1.3.1",
    "platform": "firmware",
    "arch": "arm64",
    "artifacts": [
      { "file_id": "0193...", "name": "fw-x-1.3.1.bin", "kind": "firmware" }
    ],
    "publish": true
  }'

# 方式 B：对已有草稿调用发布接口
curl -sS -X POST "$BASE/api/v1/open/releases/$RELEASE_ID/publish" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 产品上架（草稿或已归档产品均可；需要 products:publish，且产品已有封面或已发布版本）
curl -sS -X POST "$BASE/api/v1/open/products/$PRODUCT_ID/publish" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 撤回已发布版本（停止下发新升级，已下载客户端不受影响）
curl -sS -X POST "$BASE/api/v1/open/releases/$RELEASE_ID/yank" \\
  -H "Authorization: Bearer $APP_HUB_KEY"`,
  step7Verify: `# 公开站点：产品与已发布版本
curl -sS "$BASE/api/v1/public/products/fw-x"
curl -sS "$BASE/api/v1/public/products/fw-x/releases"

# Open API：确认最终状态与制品
curl -sS "$BASE/api/v1/open/releases/$RELEASE_ID" \\
  -H "Authorization: Bearer $APP_HUB_KEY"

# 可选：具备 metrics:read 时读取产品概览
curl -sS "$BASE/api/v1/open/metrics/overview?product_id=$PRODUCT_ID" \\
  -H "Authorization: Bearer $APP_HUB_KEY"`,
}
</script>

<template>
  <div class="container tutorial-shell">
    <header class="tutorial-hero glass-panel">
      <RouterLink to="/tutorials" class="tutorial-back">← 全部教程</RouterLink>
      <div class="tut-hero__title-row">
        <div class="eyebrow">Tutorial 01 · Open API</div>
        <span class="tut-track-tag">AI / CI / 脚本</span>
      </div>
      <h1>AI 助手发布教程</h1>
      <p class="tutorial-lead">
        本教程完整说明 AI 助手、CI 流水线或运维脚本如何通过带作用域的 Open API Key（<code>ahk_...</code>）
        调用 <code>/api/v1/open/*</code>：从创建密钥、查询产品与通道、上传文件或使用外部链接制品，
        到创建发布草稿、回读确认、人工审核发布或自动发布，并给出每一步的请求示例与排错方式。
      </p>
      <div class="tutorial-boundary">
        <div>
          <strong>本教程边界</strong>
          <p>
            只涉及「发布侧」自动化：产品草稿、制品上传/外链、发布草稿与发布/撤回。
            客户端的心跳、在线统计、升级检查、开屏广告与安全通知属于另一条路径，
            请阅读《程序接入教程》。
          </p>
        </div>
        <RouterLink to="/tutorials/client-integration" class="boundary-link">
          程序接入教程 →
        </RouterLink>
      </div>
    </header>

    <div class="tutorial-layout">
      <aside class="tutorial-aside">
        <nav class="tut-toc" aria-label="AI 助手发布教程目录">
          <div class="tut-toc__group">准备</div>
          <a href="#ai-overview">适用场景与边界</a>
          <a href="#ai-key">1. 创建 API Key</a>
          <a href="#ai-config">2. 配置 AI 助手</a>
          <div class="tut-toc__group">发布步骤</div>
          <a href="#ai-product">3. 查询或创建产品</a>
          <a href="#ai-artifact">4. 准备制品</a>
          <a href="#ai-release">5. 创建发布草稿</a>
          <a href="#ai-readback">6. 回读确认与报告</a>
          <a href="#ai-review">7. 人工审核发布</a>
          <a href="#ai-auto">8. 自动发布与撤回</a>
          <a href="#ai-verify">9. 发布后验证</a>
          <div class="tut-toc__group">参考</div>
          <a href="#ai-errors">10. 错误处理与安全</a>
        </nav>
      </aside>

      <div class="tutorial-content">
        <section id="ai-overview" class="tut-card">
          <div class="eyebrow">Overview</div>
          <h2>适用场景与边界</h2>
          <p>
            当用户对 AI 助手说“把这个构建上传成 1.3.0 版本”时，助手应通过本教程的步骤调用 Open API；
            CI 流水线也可以在构建完成后执行同样的流程。核心原则是：
            <strong>先查询、再上传、默认只产出草稿、由人工审核发布</strong>；
            只有显式授予 <code>releases:publish</code>（版本发布/撤回）与 <code>products:publish</code>（产品上架）作用域的 Key 才允许端到端自动发布。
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
                  <td>Open API Key，格式 <code>ahk_...</code>，仅通过请求头 <code>Authorization: Bearer ahk_...</code> 传递，禁止放进 URL/query</td>
                </tr>
                <tr>
                  <td>接口前缀</td>
                  <td><code>/api/v1/open/*</code>；OpenAPI 描述为 <code>GET /api/v1/open/openapi.json</code></td>
                </tr>
                <tr>
                  <td>限流</td>
                  <td>普通接口每 Key 60 次/分钟；上传分片接口每 Key 600 次/分钟；超限返回 <code>429</code> 与 <code>Retry-After</code></td>
                </tr>
                <tr>
                  <td>幂等</td>
                  <td>创建产品、创建发布、发布、上传完成等写操作建议携带 <code>Idempotency-Key</code>（8–128 字符，如 UUID），24 小时内同 Key + 同请求体安全重放；同 Key 不同请求体返回 <code>409 IDEMPOTENCY_CONFLICT</code></td>
                </tr>
                <tr>
                  <td>不提供的能力</td>
                  <td>Open API 不能删除/归档/下架产品、管理管理员或 API Key、读取审计日志与设备明细、删除已发布版本；产品上架需 <code>products:publish</code> 作用域（见第 8 节），其余操作由管理员在后台完成</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="tut-note">
            <strong>与程序接入的区别：</strong>本教程使用 <code>ahk_</code> Key 调用 <code>/open/*</code>；
            程序接入教程使用产品 <code>AppKey（ak_*）</code> 调用 <code>/client/*</code>。两组凭据互不通用，
            Open API Key 无法调用客户端上报接口，AppKey 也无法调用 Open API。
          </div>
        </section>

        <section id="ai-key" class="tut-card">
          <h3>1. 管理员创建 API Key</h3>
          <p>API Key 只能由管理员在后台创建，明文仅在创建成功时显示一次。</p>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">登录管理后台</span>
              打开 <code>/admin</code>，使用管理员账号登录，进入左侧 <strong>API 密钥</strong> 页面。
            </li>
            <li>
              <span class="tut-step-title">创建密钥并选择权限模板</span>
              点击 <strong>创建密钥</strong>，填写便于识别的名称（例如“AI 助手 - 固件上传”），
              选择权限模板并设置有效期（推荐 90 天；过期后 Key 自动失效）。
            </li>
            <li>
              <span class="tut-step-title">立即保存明文 Token</span>
              创建成功后会弹出一次性 Token（以 <code>ahk_</code> 开头）。复制并保存到环境变量
              <code>APP_HUB_KEY</code> 或密钥管理器；关闭弹窗后无法再次查看。若泄露，请在后台立即吊销并新建。
            </li>
          </ol>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>权限模板</th>
                  <th>包含作用域</th>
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
                  <td>AI 上传产品或版本草稿，由管理员在后台审核后发布</td>
                </tr>
                <tr>
                  <td>AI 上传并可发布</td>
                  <td>上述作用域 + <code>releases:publish</code>（版本发布/撤回）+ <code>products:publish</code>（产品上架）</td>
                  <td>受信任的自动化流水线，允许创建即发布或调用发布接口</td>
                </tr>
                <tr>
                  <td>只读监控</td>
                  <td><code>products:read</code> <code>releases:read</code> <code>metrics:read</code></td>
                  <td>查询产品/发布状态、生成发布后指标报告</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="tut-warn">
            <strong>最小权限原则：</strong>默认选择“AI 上传（仅草稿）”。缺少某作用域时接口会返回
            <code>403 FORBIDDEN</code>，并在 <code>error.details.required_scope</code> 指出缺少的权限；
            调用方不应尝试绕过，也不要申请不需要的 <code>releases:publish</code>。
          </div>
        </section>

        <section id="ai-config" class="tut-card">
          <h3>2. 配置 AI 助手并自检凭据</h3>
          <p>在 AI 助手或 CI 环境中提供以下信息，不要把明文 Key 写入提示词或代码仓库：</p>
          <div class="tut-endpoints">
            <div class="tut-endpoint">
              <span>BASE URL</span>
              <code>APP_HUB_BASE_URL=https://apps.example.com</code>
            </div>
            <div class="tut-endpoint">
              <span>API KEY</span>
              <code>APP_HUB_KEY=ahk_...</code>
            </div>
            <div class="tut-endpoint">
              <span>OPENAPI 描述</span>
              <code>GET /api/v1/open/openapi.json</code>
            </div>
          </div>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">检查 Key 是否有效与作用域</span>
              调用 <code>GET /api/v1/open/me</code>，响应返回当前 Key 名称、前缀、作用域、过期时间与最近使用时间。
              如果返回 <code>401 UNAUTHORIZED</code>，说明 Key 无效、已过期或已吊销，应停止重试并通知管理员。
            </li>
            <li>
              <span class="tut-step-title">读取 OpenAPI 描述</span>
              <code>GET /api/v1/open/openapi.json</code> 无需认证，仅包含 <code>/open/*</code> 接口、
              字段 schema 与安全定义。AI 助手首次接入时读取并缓存，参数结构变化时以服务端为准。
            </li>
            <li>
              <span class="tut-step-title">统一处理响应信封与错误</span>
              成功响应格式为 <code>{ "success": true, "data": ..., "error": null, "meta": { "request_id": "..." } }</code>；
              失败时 <code>success = false</code> 且 <code>error = { code, message, details }</code>。
              记录 <code>meta.request_id</code> 便于排查；遵循第 10 节错误码表处理。
            </li>
          </ol>
          <TutorialCode label="Shell · 自检 Key 与读取 OpenAPI" :code="snippets.step1Check" />
        </section>

        <section id="ai-product" class="tut-card">
          <h3>3. 查询产品或创建产品草稿</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">先按 slug 或名称查询既有产品</span>
              调用 <code>GET /api/v1/open/products?slug=fw-x</code>（或 <code>?q=关键字</code>、<code>?type=firmware</code>）。
              不要凭空猜测 <code>product_id</code>；从响应 <code>data.items[0].id</code> 读取产品 ID。
              类型 <code>type</code> 可选：<code>firmware</code>、<code>image</code>、<code>app</code>、<code>pc</code>、<code>cli</code>。
            </li>
            <li>
              <span class="tut-step-title">不存在时创建产品草稿（需要 products:write）</span>
              调用 <code>POST /api/v1/open/products</code>，至少提供 <code>slug</code>、<code>name</code>、<code>type</code>；
              可选 <code>summary</code>、<code>description_md</code>、<code>category_id</code>、<code>tags</code>。
              slug 必须为 2–63 位小写字母/数字/连字符；已存在时返回 <code>409 CONFLICT</code>，
              <code>details.existing_product_id</code> 会给出既有产品 ID，此时直接改用该 ID 即可，不要重复创建。
            </li>
            <li>
              <span class="tut-step-title">读取升级通道</span>
              调用 <code>GET /api/v1/open/products/{id}/channels</code>，找到默认通道（通常 slug 为
              <code>stable</code>）。创建发布时建议显式传 <code>channel</code> 或 <code>channel_id</code>，
              避免因默认通道变化导致版本归属错误；如确需新通道，可用 <code>POST .../channels</code>（需
              <code>channels:write</code>）创建，slug 冲突返回 409。
            </li>
            <li>
              <span class="tut-step-title">更新产品信息（可选）</span>
              使用 <code>PUT /api/v1/open/products/{id}</code> 更新
              <code>name / summary / description_md / type / category_id / tags / cover_file_id / media</code> 等字段；
              slug 不可修改，产品发布/下架/归档也无法通过 Open API 操作。
            </li>
          </ol>
          <TutorialCode label="Shell · 查询产品、创建草稿、读取通道" :code="snippets.step2Product" />
        </section>

        <section id="ai-artifact" class="tut-card">
          <h3>4. 准备制品：上传文件、分片上传或使用外部链接</h3>
          <p>
            发布版本至少需要挂载 1 个制品。制品支持三种来源：小文件一次性上传、大文件分片上传、
            或直接提供外部 http/https 链接。上传后的文件默认是私有（<code>visibility = private</code>），
            只有在版本发布后才会转为公开可下载。
          </p>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>上传方式</th>
                  <th>接口</th>
                  <th>适用场景与限制</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>一次性 multipart</td>
                  <td><code>POST /api/v1/open/uploads</code></td>
                  <td>小文件（默认上限 256 MiB）；表单字段 <code>file</code> 与 <code>purpose=artifact</code>；返回 <code>file_id</code>、SHA-256、大小</td>
                </tr>
                <tr>
                  <td>分片上传</td>
                  <td><code>POST /open/uploads/init</code> → <code>PUT /open/uploads/{uploadId}/chunks/{index}</code> → <code>POST /open/uploads/{uploadId}/complete</code></td>
                  <td>GB 级大文件；默认 8 MiB/片、最大 4 GiB；需预先提供 <code>size_bytes</code> 与 <code>sha256</code>；支持并发、重试与断点续传（<code>GET /open/uploads/{uploadId}</code>）</td>
                </tr>
                <tr>
                  <td>外部链接</td>
                  <td>无需上传，在发布/追加制品的 <code>artifacts</code> 中传 <code>url</code></td>
                  <td>文件已托管在其他对象存储或下载站；仅允许 <code>http/https</code>；可选填写 <code>sha256</code>（64 位十六进制）与 <code>size_bytes</code> 供客户端校验</td>
                </tr>
              </tbody>
            </table>
          </div>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">选择上传方式</span>
              文件小于 256 MiB 用一次性上传最简单；更大的文件使用分片上传；
              已在其他 CDN/对象存储的文件可直接使用外部链接，减少重复存储。
            </li>
            <li>
              <span class="tut-step-title">一次性上传</span>
              调用 <code>POST /api/v1/open/uploads</code>，表单字段为 <code>purpose=artifact</code> 与
              <code>file=@本地文件</code>。从响应读取 <code>data.file_id</code> 与 <code>data.file.sha256</code>，
              后续创建发布时放入 <code>artifacts[].file_id</code>。
            </li>
            <li>
              <span class="tut-step-title">分片上传</span>
              先计算文件大小与 SHA-256；调用 <code>init</code> 获取 <code>upload_id</code>、
              <code>chunk_size</code>、<code>total_chunks</code>、<code>expires_at</code>；
              对每个分片执行 <code>PUT .../chunks/{index}</code>（<code>Content-Type: application/octet-stream</code>，
              原始字节体，返回 204，可并发重试）；全部分片成功后调用 <code>complete</code> 合并校验并得到
              <code>file_id</code>。若返回 <code>422 CHECKSUM_MISMATCH</code>，会话会保留，
              可查询已上传分片、重传错误分片后再次 <code>complete</code>；放弃时调用 <code>DELETE</code> 取消。
            </li>
            <li>
              <span class="tut-step-title">使用外部链接制品</span>
              不调用上传接口，直接在后续发布或追加制品的 <code>artifacts</code> 中填写
              <code>{ "url": "https://...", "name": "显示名称", "kind": "类型", "sha256": "可选", "size_bytes": 可选 }</code>。
              URL 必须为 <code>http/https</code> 且不含空白；建议填写校验和与大小，客户端获得更新时可校验完整性。
              外部链接制品在客户端与公开站作为直接下载地址返回，下载计数不经本站统计。
            </li>
          </ol>
          <TutorialCode label="Shell · 小文件一次性上传" :code="snippets.step3OneShot" />
          <TutorialCode label="Shell · 大文件分片上传" :code="snippets.step3Chunked" />
          <div class="tut-note">
            <strong>提示：</strong>上传接口返回的 <code>file_id</code> 可重复用于多个发布草稿；
            在没有发布引用前文件保持私有，公开下载接口会返回 404。
          </div>
        </section>

        <section id="ai-release" class="tut-card">
          <h3>5. 创建发布草稿</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">确认版本与目标元数据</span>
              <code>version</code> 必须是合法 SemVer（例如 <code>1.3.0</code> 或 <code>1.3.0-beta.1</code>，不带
              <code>v</code> 前缀）；<code>platform</code> 与 <code>arch</code> 必须与后续客户端升级检查请求一致
              （如 <code>firmware</code> / <code>arm64</code>）。同一通道 + 版本 + 平台 + 架构唯一，重复创建返回
              <code>409 CONFLICT</code>，同一版本的新构建应提升版本号，不要覆盖已发布版本。
            </li>
            <li>
              <span class="tut-step-title">组装请求体</span>
              必填字段：<code>version</code>、<code>platform</code>、<code>arch</code>；推荐显式传
              <code>channel</code> 或 <code>channel_id</code>。可选：<code>title</code>、<code>notes_md</code>、
              <code>mandatory</code>、<code>min_supported_version</code>、<code>rollout_percent</code>（0–100）、
              <code>artifacts[]</code>。每个制品提供 <code>file_id</code> 或 <code>url</code> 之一（不可同时提供），
              以及 <code>name</code>、<code>kind</code>（<code>installer</code> / <code>firmware</code> / <code>image</code> /
              <code>archive</code> / <code>checksum</code> / <code>signature</code> / <code>other</code>）。
            </li>
            <li>
              <span class="tut-step-title">设置 publish 与幂等键</span>
              默认 <code>"publish": false</code>，只创建草稿；携带
              <code>Idempotency-Key</code>（建议包含产品、版本、平台、架构，如
              <code>release-fw-x-1.3.0-arm64</code>），网络超时重试时复用同一个 Key 可安全获得首次响应。
            </li>
            <li>
              <span class="tut-step-title">创建请求</span>
              调用 <code>POST /api/v1/open/products/{productId}/releases</code>，从响应 <code>data.id</code>
              读取 <code>release_id</code>，确认 <code>data.status == "draft"</code>。草稿不会出现在公开站，
              客户端升级检查也不可见。
            </li>
            <li>
              <span class="tut-step-title">追加或调整草稿制品与字段</span>
              发布前可通过 <code>POST /api/v1/open/releases/{releaseId}/artifacts</code> 追加制品
              （<code>file_id</code> 或 <code>url</code> 二选一）、<code>DELETE .../artifacts/{artifactId}</code> 移除制品，
              或 <code>PUT /api/v1/open/releases/{releaseId}</code> 更新 <code>title</code>、
              <code>notes_md</code>、<code>mandatory</code>、<code>min_supported_version</code>、<code>rollout_percent</code>。
            </li>
          </ol>
          <TutorialCode label="JSON · release.json" :code="snippets.step4ReleaseJson" />
          <TutorialCode label="Shell · 创建发布草稿" :code="snippets.step4ReleaseCurl" />
          <TutorialCode label="Shell · 追加或移除草稿制品" :code="snippets.step4AppendArtifact" />
        </section>

        <section id="ai-readback" class="tut-card">
          <h3>6. 回读确认与向用户报告</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">回读发布详情</span>
              调用 <code>GET /api/v1/open/releases/{releaseId}</code>，确认
              <code>status = "draft"</code>、版本号/平台/架构/通道正确、制品列表包含预期文件或外链、
              校验和与大小符合预期。
            </li>
            <li>
              <span class="tut-step-title">向用户汇报结果</span>
              向用户说明：草稿已创建但尚未发布，列出产品名、版本号、平台/架构、通道、
              <code>release_id</code>、<code>file_id</code> 或外链地址、SHA-256，以及需要管理员在后台审核发布。
              在管理员发布前，不要声称版本已上线或已被客户端可见。
            </li>
          </ol>
          <TutorialCode label="Shell · 回读确认草稿" :code="snippets.step5Readback" />
        </section>

        <section id="ai-review" class="tut-card">
          <h3>7. 管理员审核并发布（人工流程）</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">进入发布管理</span>
              管理员登录后台，打开 <strong>产品管理</strong> → 找到对应产品 → 点击 <strong>编辑</strong> →
              顶部 <strong>版本与发布</strong>，在左侧发布列表中选择待审核草稿。
            </li>
            <li>
              <span class="tut-step-title">核对发布内容与制品</span>
              检查版本号、平台/架构、通道、标题、更新日志、强制升级、最低支持版本、灰度比例；
              在“制品文件”表格中核对文件名、类型、大小与 SHA-256。
              需要补充外链制品时，草稿状态可点击 <strong>添加链接制品</strong> 填写名称、类型、http/https 链接与可选校验和/大小；
              也可移除不正确的制品。
            </li>
            <li>
              <span class="tut-step-title">发布版本</span>
              点击 <strong>发布版本</strong> 并二次确认。成功后状态变为“已发布”，本站上传的制品文件自动转为公开可下载；
              该版本立刻出现在公开产品详情页，并纳入客户端升级检查（受灰度与最低支持版本策略约束）。
            </li>
            <li>
              <span class="tut-step-title">上架产品（如仍是草稿）</span>
              若产品本身仍为草稿，回到 <strong>产品管理</strong> 点击该产品的 <strong>发布</strong>。
              上架前要求产品至少有封面图或存在已发布版本；发布后公开详情与客户端协议均可访问该产品。
            </li>
          </ol>
        </section>

        <section id="ai-auto" class="tut-card">
          <h3>8. 自动发布、撤回与权限边界</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">使用具备 releases:publish 的 Key 发布版本</span>
              创建发布时传 <code>"publish": true</code>，服务端会在同一流程中创建并发布版本（要求至少 1 个制品）；
              或先创建草稿，再调用 <code>POST /api/v1/open/releases/{releaseId}/publish</code>。
              如果 Key 缺少 <code>releases:publish</code>，即使传了 <code>publish: true</code> 也一定返回
              <code>403 FORBIDDEN</code>（不会静默降级为草稿），请显式向管理员申请权限。
            </li>
            <li>
              <span class="tut-step-title">上架产品（草稿 / 已归档产品恢复发布）</span>
              版本发布后，若产品本身仍为草稿或已归档，调用 <code>POST /api/v1/open/products/{productId}/publish</code>
              （需要独立的 <code>products:publish</code> 作用域，<code>releases:publish</code> 仅用于版本发布/撤回）。上架要求产品至少有封面图或存在已发布版本；已发布产品重复调用会幂等返回当前产品信息；
              响应为更新后的产品详情（<code>status = "published"</code>）。Open API 仍不提供下架、归档或删除产品接口。
            </li>
            <li>
              <span class="tut-step-title">最短上架闭环</span>
              创建产品草稿后，可选择以下任一方式满足上架前置条件：
              <strong>（A）</strong> 上传封面图（<code>POST /open/uploads</code>，<code>purpose=image</code>，再通过
              <code>PUT /open/products/{id}</code> 写入 <code>cover_file_id</code>）；或 <strong>（B）</strong> 发布首个版本
              （上传制品 → 创建发布并 <code>publish=true</code> / 调用版本发布接口）。然后调用
              <code>POST /open/products/{id}/publish</code> 上架产品。两者都不满足时上架接口返回 <code>422</code>。
            </li>
            <li>
              <span class="tut-step-title">发布前确认</span>
              自动发布是线上可见操作：AI 应在执行前获得用户明确指令，使用幂等键避免重复发布；
              遇到 <code>409 CONFLICT</code> 提示版本已存在时停止并告知用户，不要自动递增版本号。
            </li>
            <li>
              <span class="tut-step-title">撤回版本</span>
              需要停止下发新升级时，调用 <code>POST /api/v1/open/releases/{releaseId}/yank</code>（需
              <code>releases:publish</code>）；已发布版本无法通过 Open API 删除，撤回后已安装客户端不受影响。
            </li>
          </ol>
          <TutorialCode label="Shell · 自动发布与撤回" :code="snippets.step6AutoPublish" />
        </section>

        <section id="ai-verify" class="tut-card">
          <h3>9. 发布后验证</h3>
          <ol class="tut-steps">
            <li>
              <span class="tut-step-title">验证公开接口</span>
              <code>GET /api/v1/public/products/{slug}</code> 应返回产品详情，
              <code>GET /api/v1/public/products/{slug}/releases</code> 应包含新发布的版本与制品；
              本站文件制品的 <code>download_url</code> 为 <code>/api/v1/public/files/{id}?download=1</code>，
              外链制品直接返回外部链接地址并带 <code>is_external = true</code>。
            </li>
            <li>
              <span class="tut-step-title">验证 Open API 状态</span>
              <code>GET /api/v1/open/releases/{releaseId}</code> 应返回 <code>status = "published"</code>；
              具备 <code>metrics:read</code> 时可读取 <code>GET /api/v1/open/metrics/overview?product_id=...</code>
              查看安装、在线与下载概览。
            </li>
            <li>
              <span class="tut-step-title">通知客户端升级</span>
              客户端通过升级检查接口会自动看到新版本；客户端接入细节见
              <RouterLink to="/tutorials/client-integration" class="boundary-link" style="margin-left: 6px">
                程序接入教程 →
              </RouterLink>
            </li>
          </ol>
          <TutorialCode label="Shell · 发布后验证" :code="snippets.step7Verify" />
        </section>

        <section id="ai-errors" class="tut-card">
          <h3>10. 错误处理与安全指引</h3>
          <div class="tut-table-wrap">
            <table>
              <thead>
                <tr>
                  <th>错误码 / 场景</th>
                  <th>含义</th>
                  <th>建议动作</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><code>401 UNAUTHORIZED</code></td>
                  <td>Key 缺失、无效、过期或已吊销</td>
                  <td>停止重试，告知用户联系管理员更新 Key</td>
                </tr>
                <tr>
                  <td><code>403 FORBIDDEN</code></td>
                  <td>缺少所需作用域</td>
                  <td>读取 <code>details.required_scope</code>，告知用户需要授权的权限，不要绕过</td>
                </tr>
                <tr>
                  <td><code>404 NOT_FOUND</code></td>
                  <td>产品、发布或上传会话不存在</td>
                  <td>重新查询产品/通道；检查上传会话是否已过期（默认 24 小时）</td>
                </tr>
                <tr>
                  <td><code>409 CONFLICT</code></td>
                  <td>slug 或版本已存在</td>
                  <td>产品已存在改用 <code>existing_product_id</code>；版本已存在则告知用户，不覆盖已发布版本</td>
                </tr>
                <tr>
                  <td><code>409 IDEMPOTENCY_CONFLICT</code></td>
                  <td>同一幂等键对应了不同请求体</td>
                  <td>修正请求体或为新操作生成新的 <code>Idempotency-Key</code></td>
                </tr>
                <tr>
                  <td><code>413 PAYLOAD_TOO_LARGE</code></td>
                  <td>超过一次性上传大小上限</td>
                  <td>改用分片上传，或减小单次请求体大小</td>
                </tr>
                <tr>
                  <td><code>422 VALIDATION_ERROR</code></td>
                  <td>字段格式错误（SemVer、平台、URL、校验和等）</td>
                  <td>按 <code>error.details</code> 定位字段修正后重试</td>
                </tr>
                <tr>
                  <td><code>422 CHECKSUM_MISMATCH</code></td>
                  <td>分片合并后大小或 SHA-256 不匹配</td>
                  <td>查询已上传分片，重传损坏分片后重新调用 <code>complete</code></td>
                </tr>
                <tr>
                  <td><code>429 RATE_LIMITED</code></td>
                  <td>超过每 Key 限流阈值</td>
                  <td>读取 <code>Retry-After</code> 退避重试</td>
                </tr>
                <tr>
                  <td><code>5xx</code></td>
                  <td>服务端临时错误</td>
                  <td>指数退避重试（最多 3 次），仍失败则报告用户并附 <code>request_id</code></td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="tut-warn">
            <strong>安全要点：</strong>API Key 明文只在创建时展示一次，请存放在环境变量或密钥管理器中，
            不要写进代码、日志、对话或提交到 Git；建议有效期不超过 90 天并定期轮换；所有写操作都会写入审计日志
            （操作者类型为 API Key）；外部链接制品仅允许 http/https，请确保链接长期有效。
          </div>
        </section>

        <div class="tutorial-end">
          <span class="eyebrow">Next Step</span>
          <p>客户端软件接入心跳、升级、开屏广告与安全通知，请阅读另一条独立教程。</p>
          <div class="tutorial-end__actions">
            <RouterLink to="/tutorials/client-integration" class="btn btn--primary">
              前往程序接入教程 →
            </RouterLink>
            <RouterLink to="/tutorials" class="btn">返回全部教程</RouterLink>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
