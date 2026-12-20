# 04 前端架构与页面设计

## 1. 技术栈

| 类别 | 选型 | 说明 |
|---|---|---|
| 框架 | Vue 3（`<script setup>` + Composition API） | 与 Element Plus 生态匹配 |
| 构建 | Vite + TypeScript（strict） | 快速开发、产物小、支持 dev 代理 |
| 路由 | Vue Router 4（History 模式） | 公开站与后台共用路由表，生产环境由 Rust 做 SPA fallback |
| 客户端状态 | Pinia | 仅存管理员会话态、访客标识、UI 偏好；不复制服务端数据 |
| 服务端状态 | @tanstack/vue-query | 缓存、失效、重试、乐观更新（点赞） |
| UI 组件 | Element Plus（仅后台按需引入）+ 公开站自研组件 | 公开站不套用后台风格，避免“模板感” |
| Markdown | `markdown-it` + `DOMPurify`（禁用原始 HTML） | 产品详情、更新日志、通知内容安全渲染 |
| 图表 | ECharts（按需引入 `LineChart` 等） | 后台指标趋势 |
| 表单校验 | Element Plus Form 规则 + 少量共享校验函数 | 客户端校验仅提升体验，最终以服务端为准 |
| 测试 | Vitest + Vue Test Utils；Playwright E2E | 见 [10-roadmap.md](./10-roadmap.md) |
| 包管理 | pnpm | 锁文件 `pnpm-lock.yaml` |

不引入 SSR/SSG、不引入外部 CDN 字体或脚本（与内网部署、CSP 及离线环境兼容）。

## 2. 目录结构

```text
web/
├── index.html
├── vite.config.ts
├── tsconfig.json
├── pnpm-lock.yaml
└── src/
    ├── main.ts
    ├── App.vue
    ├── router/
    │   └── index.ts                # 路由与守卫
    ├── api/
    │   ├── http.ts                 # fetch 封装、信封解包、CSRF、错误归一化
    │   ├── public.ts / admin.ts / client-types.ts
    │   └── schema.d.ts             # OpenAPI 生成（CI）
    ├── stores/
    │   ├── auth.ts                 # 管理员会话、csrf token
    │   └── visitor.ts              # visitor_id（localStorage）
    ├── layouts/
    │   ├── PublicLayout.vue
    │   └── AdminLayout.vue
    ├── features/
    │   ├── public/
    │   │   ├── home/               # 首页三榜
    │   │   ├── products/           # 列表、搜索、筛选
    │   │   └── product-detail/     # 详情、媒体、点赞、版本下载
    │   ├── admin/
    │   │   ├── login/
    │   │   ├── dashboard/          # 概览、实时在线轮询、趋势图
    │   │   ├── products/           # 列表、编辑表单、媒体
    │   │   ├── releases/           # 通道、版本、制品、发布
    │   │   ├── uploads/            # 分片上传器（可复用）
    │   │   ├── ads/                # 开屏广告
    │   │   ├── notices/            # 安全通知
    │   │   ├── devices/            # 设备与事件
    │   │   ├── api-keys/           # Open API 密钥
    │   │   ├── audit/              # 审计日志
    │   │   └── settings/
    │   └── shared/
    │       ├── MarkdownView.vue
    │       ├── FileUploader.vue    # 分片 + 续传 + 进度
    │       ├── VersionForm.vue
    │       └── ...
    ├── components/ui/              # 公开站基础组件（Button、Tag、Skeleton 等）
    ├── composables/
    │   ├── useUpload.ts
    │   ├── usePolling.ts
    │   └── useVisitorId.ts
    └── styles/
        ├── tokens.css              # 设计令牌
        ├── base.css
        ├── public.css              # 公开站视觉
        └── admin.css               # Element Plus 主题覆盖
```

按**功能域**组织（`features/<domain>`），公共组件与 API 封装下沉到共享目录；单文件 ≤ 400 行，超过时拆分子组件/composable。

## 3. 路由设计

| 路径 | 页面 | 布局 | 鉴权 |
|---|---|---|---|
| `/` | 首页（优秀 / 最新 / 最火） | Public | 否 |
| `/products` | 产品列表（搜索、类型/分类筛选、排序、分页） | Public | 否 |
| `/products/:slug` | 产品详情 | Public | 否 |
| `/tutorials` | 接入教程总览（两条独立接入路径与边界对比） | Public | 否 |
| `/tutorials/ai-publish` | AI 助手发布教程（Open API Key、制品上传/外链、发布草稿与发布） | Public | 否 |
| `/tutorials/client-integration` | 程序接入教程（AppKey、设备生命周期、心跳、升级、广告、通知、签名） | Public | 否 |
| `/admin/login` | 管理员登录 | 空白 | 否 |
| `/admin` | 重定向 `/admin/dashboard` | Admin | 是 |
| `/admin/dashboard` | 数据概览、实时在线、趋势图 | Admin | 是 |
| `/admin/products` | 产品列表（草稿/发布/归档、精选、排序） | Admin | 是 |
| `/admin/categories` | 产品分类管理（树形父级、名称、Slug、排序） | Admin | 是 |
| `/admin/products/new`、`/admin/products/:id/edit` | 产品编辑（基础信息、媒体、标签、通道） | Admin | 是 |
| `/admin/products/:id/releases` | 发布与制品管理 | Admin | 是 |
| `/admin/products/:id/devices` | 设备列表、在线筛选、事件 | Admin | 是 |
| `/admin/ads` | 开屏广告 | Admin | 是 |
| `/admin/notices` | 安全通知 | Admin | 是 |
| `/admin/api-keys` | Open API 密钥管理 | Admin | 是 |
| `/admin/audit` | 审计日志 | Admin | 是 |
| `/admin/settings` | 系统设置（站点、热度权重） | Admin | 是 |
| `/:pathMatch(.*)*` | 404（区分公开/后台） | — | — |

守卫逻辑（`router.beforeEach`）：
- 首次进入 `/admin/*` 调用 `GET /api/v1/admin/auth/me` 恢复会话；401 跳转 `/admin/login?redirect=...`。
- 公开页面无需守卫；`/admin/login` 已登录时重定向到 `/admin/dashboard`。
- 路由级懒加载：`() => import(...)`，按功能域分 chunk；Element Plus 组件在后台布局内按需注册。

## 4. 状态与数据流

- **服务端状态**：全部走 TanStack Query（`useQuery` / `useMutation`）；禁用把产品列表等塞进 Pinia。Query key 规范：`['public','products',params]`、`['public','product',slug]`、`['admin','products',params]`、`['admin','dashboard','live']`。
- **客户端状态**：Pinia `auth`（`csrfToken`、`admin`）、`visitor`（`visitorId`，首次生成 `crypto.randomUUID()` 存 `localStorage['apphub_vid']`）。
- **HTTP 封装**：
  - 统一解包 `{ success, data, error, meta }`；`success=false` 抛出带 `code/message/details/requestId` 的 `ApiError`。
  - 非 GET 管理端请求自动附 `X-CSRF-Token`；`credentials: 'same-origin'`。
  - 401 清空会话态并跳转登录；429 展示 `Retry-After` 提示；网络错误统一提示并保留重试。
  - 客户端上传走 `XMLHttpRequest`/`fetch` 流式上传分片（需进度时用 XHR `upload.onprogress`）。
- **点赞乐观更新**：点击立即切换状态与计数，请求失败回滚并提示；同一访客重复点击由服务端幂等兜底。
- **浏览上报**：进入详情页后延迟 3 秒发送一次 `POST /view`，使用 `sessionStorage` 避免同会话刷新重复上报（服务端仍按日去重）。
- **实时看板**：`usePolling` 每 10 秒刷新 `/admin/dashboard/live`（页面隐藏时暂停 `document.visibilityState`），避免请求堆积（上一次未完成则跳过）。

## 5. 公开站设计方向

### 5.1 视觉定位

**“未来科技感 / 深空数据平台”**，而非通用 SaaS 模板：

- 深海军蓝 / 墨黑底色（`#030712`–`#050B1D`）+ 荧光青（`#22D3EE`）与电光蓝（`#3B82F6`）强调色；成功/警告/危险使用独立语义色，保证暗色下对比度。
- 毛玻璃卡片（半透明深蓝底 + 细描边 + `backdrop-filter`）、柔和霓虹辉光、背景发光网格与缓慢漂移的光束；数据节点、网络连线与 3D 倾斜设备模型构建层次感。
- 展示标题使用现代几何无衬线系统字体栈（`Space Grotesk` / `MiSans` / `HarmonyOS Sans SC` 等，不加载网络字体），正文使用无衬线系统栈，编号、版本、统计与标签使用等宽字体栈。
- 首页顶部为**全宽大横屏 APP 宣传 Hero**：左侧大标题与行动入口，右侧为悬浮智能手机模型（展示资产总览、健康度环图、流量柱状图与版本列表），周围悬浮实时在线、最新发布、SHA-256 校验玻璃卡片，并以 SVG 网络连线与发光六边形数据节点串联；下方接四格平台能力条。
- 动效克制：仅 `transform`/`opacity`/`stroke-dashoffset` 等合成友好属性；尊重 `prefers-reduced-motion`；不做滚动劫持。
- 状态完整：加载、空状态、错误重试、图片占位；键盘焦点可见（`:focus-visible`）；移动端自适应缩放 Hero 场景并堆叠布局。

### 5.2 设计令牌（示例）

```css
:root {
  --bg-base: #030712;
  --bg-deep: #050b1d;
  --color-surface: rgba(11, 22, 52, 0.62);
  --color-ink: #e8f2ff;
  --color-ink-muted: #8ba2c7;
  --color-line: rgba(96, 165, 250, 0.18);
  --color-accent: #22d3ee;
  --color-accent-2: #3b82f6;
  --color-accent-3: #8b5cf6;
  --color-accent-ink: #02131f;

  --font-display: "Space Grotesk", "MiSans", "HarmonyOS Sans SC", "PingFang SC", sans-serif;
  --font-body: "Inter", "MiSans", "HarmonyOS Sans SC", "PingFang SC", "Microsoft YaHei", sans-serif;
  --font-mono: "JetBrains Mono", "Cascadia Code", "SFMono-Regular", Menlo, Consolas, monospace;

  --space-1: 4px; --space-2: 8px; --space-3: 12px; --space-4: 16px;
  --space-6: 24px; --space-8: 32px; --space-12: 48px; --space-16: 64px;

  --radius-sm: 10px; --radius-md: 18px; --radius-lg: 28px;
  --ease-out: cubic-bezier(0.16, 1, 0.3, 1);
  --duration-fast: 160ms; --duration-normal: 300ms;
}
```

后台沿用 Element Plus 并启用暗色主题，覆盖主题令牌（`element-theme.css` + `admin.css`）：深蓝网格画布、毛玻璃侧栏与卡片、青色主操作色与公开站一致，表格与弹窗统一暗色玻璃质感；信息密度优先，表格斑马纹弱化。

### 5.3 页面构成

**首页**
- 顶部导航：玻璃吸顶栏、六边形品牌标志、产品列表与管理后台入口。
- 全宽 Hero 宣传区：大标题、行动按钮、展示作品/分发架构/开放协议指标，右侧手机模型与悬浮玻璃卡片、SVG 数据网络、六边形节点和发光网格背景。
- 平台能力条：统一资产库、分片断点续传、心跳与灰度升级、AI / CI 开放接口四格玻璃卡片。
- 优秀作品：精选产品玻璃大卡（主图/主视频封面、名称、摘要、类型标签、点赞/浏览数、主版本号），最多 8 个；`featured_rank` 决定顺序。
- 最新作品：按发布时间倒序的玻璃卡片网格（移动端单列）；展示封面、名称、摘要、类型、发布时间。
- 最火作品：带序号玻璃榜单（1–10），展示热度相关的点赞/浏览/下载数据，点击进入详情。
- 页脚：品牌与产品类型说明。

**产品列表页 `/products`**
- 搜索框（防抖 300ms，同步 URL query `?q=`），类型筛选（固件/镜像/APP/PC/CLI）、分类筛选、排序（最新/最火/最多赞/最多浏览/最多下载）；筛选状态写入 URL，便于分享与刷新恢复。
- 卡片展示主图（悬停可播放静音主视频预览，移动端不自动播放）、类型标签、名称、摘要、统计；分页或“加载更多”（首期使用分页，URL 带 `page`）。
- 无结果时给出清空筛选入口与推荐产品（最新 4 个）。

**产品详情页 `/products/:slug`**
- 顶部媒体区：主视频（有则优先，带 poster，`preload="metadata"`）或主图；图库缩略图切换；移动端自适应。
- 信息区：名称、类型、分类、标签、摘要、点赞按钮（乐观更新）、浏览数、下载数、最新版本/支持平台。
- 正文：Markdown 安全渲染（禁用原始 HTML，外链 `rel="noopener noreferrer nofollow"` 且新窗口打开，图片懒加载并限制最大宽度）。
- 关联产品：展示 `related_products` 卡片网格（仅已发布关联产品，点击进入对应详情）；无关联时不渲染该区块。
- 版本与下载：按通道/平台展示已发布版本（折叠面板），制品列表带大小、SHA-256、下载按钮（`?download=1`，触发统计）；外部链接制品显示“外链”徽标并以新窗口打开外链地址；支持签名标识提示。

**接入教程 `/tutorials` 与两个子页面**
- 首页导航、Hero 行动按钮与页脚提供“教程”入口；`/tutorials` 为总览页，展示两条互相独立接入路径的卡片与边界对比表（凭据、接口前缀、核心目标、不涉及能力）。
- `/tutorials/ai-publish` 为《AI 助手发布教程》：限定 Open API Key（`ahk_`）与 `/api/v1/open/*`，按步骤说明创建 API Key、配置 AI 助手、查询/创建产品与通道、选择一次性/分片/外链制品、创建发布草稿、幂等与回读确认、管理员人工审核发布、自动发布与撤回、发布后验证、错误排查与安全要点。
- `/tutorials/client-integration` 为《程序接入教程》：限定产品 AppKey（`ak_`）与 `/api/v1/client/*`，按步骤说明获取 AppKey 与设备 ID、公共请求头、安装注册、心跳、升级检查与下载校验、卸载上报、开屏广告、安全通知、可选 HMAC 请求签名、错误处理/重试/隐私规范与接入自测清单。
- 两个子页面顶部均有醒目的“本教程边界”提示与互跳链接；侧边目录锚点导航，代码块提供一键复制（共用 `TutorialCode` 组件与 `tutorial.css` 样式）。
- 底部：同类/最新产品推荐（可选，首期可只放“返回列表”）。

### 5.4 媒体与性能

- 图片使用 `loading="lazy"`（首屏主图 `fetchpriority="high"`）、显式宽高或 `aspect-ratio` 防 CLS；优先复用服务端已上传的优化后资源，首期不做自动转码（后续可加）。
- 视频 `preload="metadata"`、`poster`、`playsinline`；列表悬停预览仅在桌面端且用户未开启“减少动态效果”时启用。
- 路由级代码分割；公开站不引入 Element Plus；Element Plus、ECharts 仅在后台路由 chunk 加载。
- 构建产物预算：公开站首屏 JS（gzip）< 150 KB，后台 < 300 KB；超预算需拆分或移除依赖。

## 6. 后台页面设计

### 6.1 布局

- 左侧导航（可折叠）：概览、产品、产品分类、开屏广告、安全通知、API 密钥、审计日志、系统设置；产品相关子页（发布、设备）在产品上下文内以 Tab 展示。
- 顶部栏：面包屑、当前管理员、退出登录。
- 内容区：列表页统一“筛选栏 + 操作栏 + 表格 + 分页”；编辑页“主表单 + 侧栏元信息/状态操作”。

### 6.2 关键交互

**登录**：用户名/密码 → 成功后跳转 `redirect` 或 `/admin/dashboard`；错误统一提示，不区分“用户名不存在/密码错误”；连续失败提示稍后再试。

**数据概览**
- 指标卡：实时在线总数、当前安装总数、累计安装、今日新增安装、今日浏览/点赞/下载、草稿发布数。
- 产品维度表：产品名、实时在线、当前安装、累计安装、近 7 天趋势迷你图；每 10 秒轮询刷新。
- 单产品详情页：时间范围（24h / 7d / 30d）+ 指标折线图（ECharts，按需加载）；在线/安装/新增/卸载/浏览/点赞/下载。

**产品编辑**
- 基础信息：名称、slug（创建后不可改或改动需确认）、类型、树形分类、标签、摘要、Markdown 详情（文本域 + 实时预览，预览使用同一清洗组件）、精选开关与排序、隐藏产品开关（隐藏后不在首页/列表/检索展示，仅详情直链可访问）。
- 客户端接入面板：展示只读 AppKey 与复制按钮（用于客户端 `X-App-Key` 请求头），并链接程序接入教程。
- 关联产品：多选下拉（支持搜索、折叠标签），可关联多个产品；关系单向生效，仅在当前产品的公开详情页展示已发布关联产品（例如 APP 关联其运行的固件，固件不反向展示所有 APP）。
- 媒体：封面上传（`FileUploader`，图片校验类型与大小）、主视频 + 封面、图库（拖拽排序可简化为上下移动按钮）；上传完成回填 `file_id`，保存产品时统一提交。
- 通道：列表 + 新建/编辑；默认通道标记；删除受限时给出原因。
- 发布：按通道/平台/架构分组；创建草稿填入 SemVer，平台与架构使用可搜索下拉并支持自定义输入，填写更新日志、强制升级、最低支持版本、灰度比例；制品通过分片上传挂载，显示进度/失败重试/续传，也可通过“添加链接制品”弹窗填写外部 http/https 链接（可选 SHA-256 与文件大小）；制品表格标识外链并允许直接打开；`发布` 前二次确认清单（版本号、制品校验和、是否强制）；支持撤回并提示影响。

**产品分类**
- 列表以树形表格无限层级递归展示分类（行首展开/折叠箭头并带层级缩进），展示名称、Slug、排序与分类 ID 摘要；支持新建、编辑、删除，删除前二次确认并提示子分类变为顶级分类、关联产品变为未分类。
- 表单字段：名称（≤80 字符）、Slug（2–63 位小写字母/数字/连字符，以字母或数字开头）、上级分类（树形缩进选项，编辑时排除自身及子分类）、排序值（整数，同级越小越靠前）；前端校验失败与后端错误均在弹窗内就地提示。
- 产品编辑页分类下拉按层级缩进展示支持搜索，并提供“管理分类”新窗口入口；公开站列表的分类筛选按树形层级缩进展示最新分类。

**开屏广告 / 安全通知**
- 列表显示状态、时间窗、定向条件、开关；表单单页完成；上传媒体；版本范围使用 SemVer 输入并校验；启用前预览。
- 安全通知支持 Markdown 预览与严重级别颜色标识。

**API 密钥**
- 创建弹窗：名称、作用域勾选（提供三个预设模板）、过期时间（默认 90 天）；创建成功后在弹窗中**仅此一次**展示明文 Token，提供复制按钮与“我已保存”确认，关闭后不可再查看。
- 列表显示前缀、作用域、最近使用、过期时间、状态；吊销需二次确认；明确提示“默认草稿密钥不含发布权限”。

**设备**
- 列表：device_id（截断+复制）、平台/架构、当前版本、通道、状态（在线/离线/已卸载）、最后心跳、安装时间；支持仅看在线筛选；事件时间线（安装/卸载/升级）。

**通用**
- 所有删除/发布/轮换/吊销操作二次确认；成功后触发相关 Query 失效与 toast；表单离开未保存提示。
- 错误提示使用服务端 `error.message` + `request_id`（便于排查），字段错误回填到对应表单项。

### 6.3 分片上传器（`FileUploader` / `useUpload`）

1. 选择文件后计算 SHA-256（Web Crypto `crypto.subtle.digest`；大文件流式分块计算：按 8 MiB 分片读取并增量计算，避免整文件进内存）——首期若浏览器兼容性受限，可先由服务端在 complete 阶段计算并与客户端声明比对；客户端声明仍建议提供。
2. `POST /uploads/init` 获取 `upload_id`、`chunk_size`、`total_chunks`。
3. 并发（默认 3）切片上传 `PUT /chunks/{index}`；每片失败自动重试 3 次（指数退避）；进度 = 已成功分片数 / 总数（或字节数）。
4. 全部完成后 `POST /complete`；`CHECKSUM_MISMATCH` 时提示并允许重新上传；网络中断后重新进入可先用 `GET /uploads/{id}` 续传（`upload_id` 存 `sessionStorage`，24 小时内有效）。
5. 取消上传调用 `DELETE /uploads/{id}`；组件卸载时若正在上传先保留会话，下次可续传。
6. 大文件哈希计算使用 Web Worker，避免阻塞 UI。

## 7. 与 Rust 的集成

### 7.1 开发模式

- 前端：`pnpm dev`（Vite 默认 5173），`vite.config.ts` 配置代理：`/api` → `http://127.0.0.1:8080`，`/healthz` 同理。
- 后端：`cargo run -p apphub -- serve --config config/dev.toml`；开发模式下未内嵌前端时，非 `/api` 路径 404，开发者访问 Vite 端口即可。
- CORS：开发环境可不启用（通过 Vite 代理同源）；生产环境不开放跨域。

### 7.2 生产模式（内嵌资源）

- 构建顺序：`pnpm --dir web build` → 产出 `web/dist/` → `cargo build --release`（`rust-embed` 编译期嵌入 `web/dist`，特性默认开启）。
- 服务器路由：
  - `/assets/*`：哈希文件名，`Cache-Control: public, max-age=31536000, immutable`；
  - `index.html` 与其他根文件：`Cache-Control: no-cache`；
  - 非 `/api`、非 `/healthz`、无扩展名路径回退 `index.html`；
  - 开启 `CompressionLayer`（gzip/br，按客户端 Accept-Encoding）。
- 资源版本一致性：`index.html` 内引用带哈希的资源；新版本发布后旧页面刷新即拿到新 `index.html`，不存在旧资源 404 问题（旧构建产物已被新二进制替换，但页面加载的资源名与当次 index 一致，只要不是跨版本缓存 index 即可；`index.html` 禁止缓存）。
- CSP 与内嵌资源兼容：`script-src 'self'`；`style-src 'self' 'unsafe-inline'`（Element Plus 与部分组件运行时内联样式需要）；`img-src 'self' data: blob:`；`media-src 'self' blob:`；`connect-src 'self'`；`font-src 'self' data:`；不使用任何外部域名。

## 8. 可访问性与国际化

- 语义化标签：`header/nav/main/section/article/footer`；标题层级连续；图片 `alt`（产品媒体 alt 可后台填写，缺省用产品名）。
- 交互控件可键盘操作，焦点顺序合理；弹窗焦点捕获与 Esc 关闭（Element Plus 自带，自研组件需补齐）。
- 颜色对比度满足 WCAG AA（正文 ≥ 4.5:1）；不仅靠颜色传达状态（配文字/图标）。
- 首期仅中文界面，所有文案集中在 `src/locales/zh-CN.ts`（即使不做多语言也便于统一管理，后续接 vue-i18n 成本低）。

## 9. 测试要点

- 单元测试：`useUpload` 分片/重试逻辑、HTTP 错误归一化、SemVer 展示、`visitorId` 生成、Markdown 清洗。
- 组件测试：产品卡片、点赞乐观更新回滚、上传器进度/失败态、API 密钥一次性展示弹窗。
- E2E（Playwright）：访客首页→列表搜索→详情→点赞→下载；管理员登录→创建产品→上传制品→发布→前台可见；AI Key 创建流程 UI 冒烟。
- 视觉回归：首页、列表、详情、后台概览在 320/768/1440 宽度截图对比（可选但推荐）。
