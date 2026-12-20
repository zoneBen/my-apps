# AppHub

固件、镜像、手机 APP、PC 程序、CLI 程序等软件资产的统一管理平台：Rust (Axum) 后端 + 内嵌 Vue 3 前端，单二进制交付。

完整设计见 [docs/README.md](docs/README.md)。

## 当前状态：M0 骨架 + M1 核心管理 + M2 公开站互动 + M3 客户端协议与看板 + M4 打包发布 + M5 安全加固 + M6 Open API

已实现：

- Rust workspace：`apphub-core`（领域规则、SemVer、密码哈希与令牌）、`apphub-db`（SQLite / PostgreSQL 双驱动访问层与仓库）、`apphub-storage`（本地存储、路径安全、分片组装与校验和）、`apphub-api`（Axum 路由、认证/CSRF、上传、产品/通道/发布、公开站点基础接口、内嵌 SPA）、`crates/apphub-server`（包名 `apphub`：二进制入口、配置、日志、CLI、Windows 服务、后台任务、优雅停机）
- 管理员：CLI `apphub admin create` / `reset-password`；Argon2id + 服务端会话 Cookie + CSRF；登录失败限流；修改密码吊销其他会话；审计日志
- 分片上传：init / 分片上传 / 进度查询（续传）/ complete / cancel；SHA-256 校验、可重试；临时文件过期清理
- 产品管理：树形分类、产品 CRUD（草稿/上下架/归档与已归档恢复发布/隐藏/精选）、客户端 AppKey 查看复制、标签、媒体、关联产品（多对多单向关联，仅在当前产品详情展示）、通道（默认通道约束）、发布草稿/发布/撤回、制品挂载（支持上传文件或外部 http/https 链接制品）；未发布文件保持私有
- 公开站与互动（M2）：首页三榜、搜索/分类/类型筛选/排序/分页（URL 状态恢复）、产品详情（含关联产品与外部链接制品，隐藏产品仅详情直链可访问）、版本下载（Range 支持）、访客标识、接入教程（总览 + 独立的 AI 助手发布教程与程序接入教程子页面）；浏览上报（访客日内去重 + 内存缓冲每 5 秒落库）、点赞/取消（幂等、10 次/分钟/IP 限流）、热度算法与定时重算（服务启动即重算并每 5 分钟/按设置周期重算）
- 客户端协议与看板（M3）：设备注册/心跳/卸载（含重装与升级事件）、AppKey 鉴权与可选 HMAC 请求签名（时间戳窗口 + nonce 防重放）、升级检查（SemVer、强制升级、最低支持版本、灰度分桶、撤回排除）、开屏广告与安全通知（定向/时间窗/版本区间、加权与优先级、展示点击统计、确认状态）；后台数据概览、实时在线轮询、产品指标趋势（小时/天聚合）、设备列表与事件；服务端在线采样（60 秒）、小时→天指标聚合（15 分钟）、浏览缓冲落库与热度重算后台任务
- 后台界面：登录、产品列表与编辑（封面上传、图库、关联产品、通道管理、AppKey 查看复制、隐藏开关）、树形产品分类管理、版本/制品管理（平台/架构可下拉或自定义输入，支持上传文件与外链制品）与分片上传器、开屏广告管理、安全通知管理、实时概览、趋势指标图表、设备与事件列表、系统设置、审计日志
- Open API 与 AI 自动上传（M6）：有作用域的 API Key（`ahk_` 前缀，仅存哈希、创建时展示一次、过期与吊销、按 Key 限流、最近使用记录）与管理后台密钥页面；`/api/v1/open/*` 提供产品/通道/发布/上传/指标接口，并支持 `POST /api/v1/open/products/{id}/publish` 上架产品（需 `releases:publish`）；一次性 multipart 与分片上传（GB 级）；默认“仅草稿”模板，`publish=true` 无权限时返回 403 不静默降级；`Idempotency-Key` 幂等回放与冲突检测；全量 API Key 审计；公开 OpenAPI 3.1 描述 `/api/v1/open/openapi.json`
- 安全加固与演练（M5）：管理端写请求 Origin/Host 同源校验；图片/视频上传魔数识别与类型规范化；SQLite 在线备份命令 `apphub backup` 与迁移前自动备份（`data/backups/pre-migrate-*.db`）；SQLite 写事务使用 `BEGIN IMMEDIATE` 与 15 秒忙等待超时，避免并发写入时的 `database is locked`；新增 0002 索引迁移；前端单测补齐（http 封装、访客标识、日期工具）；备份恢复与升级演练记录见 `docs/11-m5-security-hardening.md`
- 打包与发布（M4）：Windows 服务子命令（`install-service` / `uninstall-service` / `run-service`，开机自启与失败重启）；cargo-deb / cargo-generate-rpm 元数据与 deb/rpm 维护脚本；tar.gz 构建与 `install.sh` / `uninstall.sh`；`.github/workflows/release.yml` 支持 tag `v*` 自动发布与手动触发（版本解析、Linux/Windows 构建矩阵、deb/rpm/tar.gz/exe 打包、目标发行版容器安装冒烟、Windows 服务冒烟、SHA256SUMS、GitHub Release）

测试：后端 61 个单元/集成测试；前端 Vitest 19 个单元测试 + 关键模块 80% 覆盖率阈值；Playwright 浏览器 E2E（公开站、管理后台、AI Key 上传→人工发布→客户端升级可见、分类管理、关联产品/外链制品与教程页）见 `web/e2e/`，CI `e2e` 任务自动运行。后端覆盖率基线统计（`cargo llvm-cov`）可在后续迭代补齐。

## 本地运行

前置：Rust 稳定版、Node.js 22+、pnpm 10+。

```bash
# 1) 构建前端
pnpm --dir web install
pnpm --dir web build

# 2) 创建管理员（交互输入密码；非交互可设置 APPHUB_ADMIN_PASSWORD）
cargo run -p apphub -- admin create --username admin --data-dir ./data

# 3) 启动后端（默认内嵌 web/dist；数据/日志写入 ./data）
APPHUB__SERVER__COOKIE_SECURE=false cargo run -p apphub -- serve --data-dir ./data
# 访问 http://127.0.0.1:8080/ ，后台 http://127.0.0.1:8080/admin ，健康检查 /healthz
```

开发模式（前端热更新）：

```bash
cargo run -p apphub -- serve --data-dir ./data   # 后端 8080
pnpm --dir web dev                                      # 前端 5173，代理 /api 到 8080
```

配置：`APPHUB__SERVER__LISTEN=127.0.0.1:9090`、`APPHUB__DATABASE__DRIVER=postgres` 等环境变量，或通过 `--config <path>` 指定 TOML（示例见 `packaging/config/config.toml.example`）。

## 验证

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --dir web lint
pnpm --dir web typecheck
pnpm --dir web test --run
pnpm --dir web build
```
