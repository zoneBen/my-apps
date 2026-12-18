# AppHub

固件、镜像、手机 APP、PC 程序、CLI 程序等软件资产的统一管理平台：Rust (Axum) 后端 + 内嵌 Vue 3 前端，单二进制交付。

完整设计见 [docs/README.md](docs/README.md)。

## 当前状态：M0 项目骨架

已搭建：

- Rust workspace：`apphub-core`（领域规则）、`apphub-db`（SQLite / PostgreSQL 迁移与连接）、`apphub-storage`（本地存储与路径安全）、`apphub-api`（Axum 路由、中间件、内嵌 SPA）、`apphub-server`（二进制入口、配置、日志、优雅停机）
- 初始数据库结构：`migrations/sqlite/0001_init.sql` 与 `migrations/postgres/0001_init.sql`
- 前端：Vue 3 + TypeScript + Vite + Pinia + Vue Router + TanStack Query + Element Plus，公开站布局、后台布局与页面骨架
- 健康检查 `/healthz`、`/readyz`；公开占位接口 `/api/v1/public/home`、`/api/v1/public/products`；OpenAPI 占位文档 `/api/v1/open/openapi.json`
- 打包资产骨架：`packaging/`（systemd 单元、配置示例、tar.gz 安装/卸载脚本、Windows 说明）
- CI 骨架：`.github/workflows/ci.yml`

尚未实现（按路线图推进）：管理员认证与产品/发布/上传（M1）、公开站真实数据与互动（M2）、客户端心跳/升级/广告/通知（M3）、完整打包发布流水线（M4）、安全加固与测试补齐（M5）、Open API Key 与 AI 上传接口（M6）。

## 本地运行

前置：Rust 稳定版、Node.js 22+、pnpm 10+。

```bash
# 1) 构建前端
pnpm --dir web install
pnpm --dir web build

# 2) 启动后端（默认内嵌 web/dist；数据/日志写入临时目录）
cargo run -p apphub-server -- serve --data-dir ./data
# 访问 http://127.0.0.1:8080/ ，健康检查 http://127.0.0.1:8080/healthz
```

开发模式（前端热更新）：

```bash
cargo run -p apphub-server -- serve --data-dir ./data   # 后端 8080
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
