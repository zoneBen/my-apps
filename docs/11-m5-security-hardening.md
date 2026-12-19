# 11 M5 安全加固、测试与演练

本文记录 M5 阶段的加固实现、验证方式、备份/恢复与升级演练步骤，以及发布前检查清单。

## 1. 安全加固清单与落地情况

| 项目 | 实现 / 文件 | 验证 |
|---|---|---|
| 管理端 CSRF | 会话 Cookie 绑定 CSRF Token，写请求校验 `X-CSRF-Token` | `apphub-api/tests/m1.rs`、`m5.rs` |
| 跨站 Origin 校验 | 写请求携带 `Origin` 时要求与 `Host` 同源，否则 `403 CSRF_INVALID`（登录接口同样校验） | `m5.rs::security_headers_origin_checks_and_cookie_flags` |
| 会话 Cookie | `HttpOnly; SameSite=Lax`，HTTPS 下加 `Secure`；生产配置默认 `cookie_secure = true` | `m5.rs`、`auth.rs` |
| 密码存储 | Argon2id（19 MiB / t=2 / p=1），随机 16 字节盐；密码策略 ≥12 位且含字母数字 | `apphub-core/src/crypto.rs` 单测 |
| 登录限流 | 按 IP 15 分钟内 10 次失败锁定 15 分钟，成功登录重置 | `apphub-api/src/auth.rs`、`m1.rs` |
| 客户端请求签名 | 可选 HMAC-SHA256（时间戳 ±5 分钟、nonce 防重放），常量时间校验 | `m3.rs`、`crypto.rs` 单测 |
| 安全响应头 | `CSP`、`X-Content-Type-Options: nosniff`、`X-Frame-Options: DENY`、`Referrer-Policy`、`Permissions-Policy` 全响应注入 | `m5.rs`、`router.rs` |
| 上传校验 | 分片大小/总数/总大小限制、SHA-256 校验；`image`/`video` 用途在合并后按**魔数**识别真实类型并规范化 `content_type`（PNG/JPEG/WebP/GIF，MP4/WebM），伪装文件删除并拒绝 | `m5.rs::media_uploads_are_validated_by_magic_bytes` |
| 路径安全 | 存储键仅允许服务器生成的 `files/ab/cd/<uuid>`，拒绝绝对路径、`..`、反斜杠与异常字符 | `apphub-storage` 单测 |
| 文件可见性 | 未发布制品/媒体保持 private；发布后才公开；已公开/被引用文件禁止删除 | `m1.rs` |
| Markdown/XSS | 前端不使用 `v-html` 渲染用户内容；Markdown 以文本展示（后续接入渲染器时必须经 DOMPurify 清洗） | 代码审查 |
| 密钥脱敏 | 响应不返回 `app_secret` / 密码哈希；日志与错误信息不包含 SQL、路径、会话令牌 | `m1.rs`、`m5.rs` |
| 限流 | 登录、点赞（10/min/IP）、浏览（60/min/IP）、公开下载（600/min/IP） | `m2.rs` |
| 上传与临时文件清理 | 过期上传会话每小时清理临时分片；服务退出 flush 浏览计数 | `apphub-server/src/main.rs` |

## 2. 自动化测试现状

- 后端：`cargo test --workspace` 覆盖领域规则（SemVer、密码/HMAC、费率计算）、仓库（SQLite 双库兼容封装、备份恢复、迁移前备份）、API 集成（认证/CSRF/Origin、分片上传与魔数校验、产品/通道/发布、公开互动、客户端协议、广告通知、看板指标）。
- 前端：`pnpm test --run` 使用 Vitest 覆盖 `http` 请求封装（信封解包、CSRF、错误映射、网络错误）、访客标识（生成/复用/纠错）、日期工具与格式化函数；`pnpm test:coverage` 对关键模块（`api/http.ts`、`stores/visitor.ts`、`utils/*`）启用 80% 阈值（当前行覆盖率 93.95%、分支 90.69%）。
- CI：`.github/workflows/ci.yml` 运行前端 lint/typecheck/test/build、后端 fmt/clippy/test、PostgreSQL 迁移测试、内嵌 SPA 构建运行冒烟。
- 浏览器 E2E：`web/e2e/app.spec.ts`（Playwright）覆盖公开站浏览/搜索/点赞/下载、管理员 UI 创建产品→上传封面→建发布→上传制品→发布、AI Key 创建→Open API 上传草稿→人工发布→客户端升级可见；CI `e2e` 任务在 Chromium 上执行。
- 待补齐（后续迭代）：后端 `cargo llvm-cov` 覆盖率基线统计与按模块阈值校准（当前以后端单元/集成测试 + 前端关键模块 80% 门槛 + E2E 为主）。

## 3. 备份与恢复

### 3.1 在线备份（SQLite）

```bash
apphub backup --config /opt/apps/apphub/config/config.toml \
  --out /opt/apps/apphub/data/backups/apphub-$(date -u +%Y%m%dT%H%M%SZ).db
```

- 使用 `VACUUM INTO` 生成一致性快照，不阻塞读；目标文件已存在时命令报错，避免误覆盖。
- 备份数据库后仍需备份 `data/files`（媒体与制品内容），建议与数据库快照尽量同一时间点。
- PostgreSQL 部署请使用 `pg_dump --format=custom`，`apphub backup` 会明确提示不支持。

### 3.2 迁移前自动备份

- SQLite 启动并检测到**待执行迁移**且数据库文件已存在时，会先写入 `data/backups/pre-migrate-<毫秒时间戳>.db`，再执行迁移。
- 已通过测试模拟“旧库缺少 0002 迁移”的场景，确认备份生成且迁移成功补齐。

### 3.3 恢复步骤与演练结果

1. 停止服务；
2. 将备份文件复制为 `data/apphub.db`（删除遗留的 `apphub.db-wal`、`apphub.db-shm`），确认属主为 `apphub`；
3. 恢复 `data/files` 目录；
4. 启动服务，访问 `/readyz` 并登录后台验证数据。

演练记录（本地 CLI）：

- 创建管理员 → `apphub backup --out backup/restored.db` 生成 392 KB 快照；
- 将快照恢复为新数据目录的 `apphub.db` 后再次执行 `admin create`，返回“管理员已存在”，确认恢复后的数据完整可用；
- 对已存在的目标再次执行 `backup` 返回明确错误（覆盖保护生效）。

## 4. 升级演练

- 通过“删除 `_sqlx_migrations` 中 0002 记录并移除对应索引”构造旧版本数据库，重新启动连接 `auto_migrate = true`：
  - 自动生成 `backups/pre-migrate-*.db`；
  - 重新执行 0002 迁移并恢复索引 `idx_notices_product_enabled`；
  - 既有数据保留。
- 正式升级建议：升级前手动执行一次 `apphub backup` 并备份 `data/files`，替换二进制/安装包后重启，检查 `/readyz` 与后台数据。

## 5. 发布前检查清单

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `pnpm --dir web lint && pnpm --dir web typecheck && pnpm --dir web test:coverage && pnpm --dir web build`
- [ ] `cargo build -p apphub && pnpm --dir web e2e`（或 CI `e2e` 任务）
- [ ] `.github/workflows/ci.yml` 在目标分支通过
- [ ] 发布前完成 SQLite/文件备份；确认配置中 `cookie_secure` 与 `public_base_url` 正确
- [ ] 生产部署置于 HTTPS 反向代理之后，确认响应头（CSP、nosniff、X-Frame-Options）生效
- [ ] 确认管理员密码强度、无默认密码；Open API Key 按最小权限与有效期创建（推荐默认仅草稿模板，发布权限单独授予）
- [ ] 版本变更：如需发布，提交改动并打 `vX.Y.Z` 标签触发 `release.yml`（或手动 `workflow_dispatch`）
- [ ] 发布后检查 8 个制品（3 deb / 2 rpm / 2 tar.gz / 1 Windows zip）与 `SHA256SUMS`，核对 Release Notes
