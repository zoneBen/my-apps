# AppHub 设计文档

AppHub 是面向**固件、镜像、手机 APP、PC 程序、CLI 程序**等软件资产的统一管理平台：对外提供作品展示站点，对后台提供产品、版本、心跳、升级通道、开屏广告、安全通知等管理能力，对客户端提供心跳与升级协议，并开放带作用域的 Open API 供 AI 助手、CI 等自动化程序按需上传软件。

> 项目代号暂定 `apphub`，包名、服务名、安装目录、环境变量前缀均为可配置项，正式落地前可整体替换。

## 文档导航

| 文档 | 内容 |
|---|---|
| [01-architecture.md](./01-architecture.md) | 总体架构、技术选型、模块划分、关键流程、部署形态 |
| [02-data-model.md](./02-data-model.md) | 领域模型、数据库表结构（SQLite / PostgreSQL 双支持）、索引与统计口径 |
| [03-api-design.md](./03-api-design.md) | REST API 约定、认证与鉴权、公开 / 管理 / 客户端接口、分片上传 |
| [04-frontend.md](./04-frontend.md) | Vue 3 前端架构、路由、页面设计、视觉方向、与 Rust 的集成 |
| [05-client-protocol.md](./05-client-protocol.md) | 客户端心跳、安装上报、升级检查、开屏广告、安全通知协议 |
| [06-deployment-and-packaging.md](./06-deployment-and-packaging.md) | 目录规范、systemd、Windows 服务、deb / rpm / tar.gz / exe 打包 |
| [07-cicd.md](./07-cicd.md) | GitHub Actions：CI、tag `v*` 自动发布、手动触发、构建矩阵 |
| [08-security-operations.md](./08-security-operations.md) | 安全基线、限流、备份恢复、健康检查、后台任务、日志与监控 |
| [09-open-api-ai.md](./09-open-api-ai.md) | 面向 AI 助手的 Open API + API Key 设计、上传工作流与安全边界 |
| [10-roadmap.md](./10-roadmap.md) | 里程碑、验收标准、测试策略与首期范围边界 |
| [11-m5-security-hardening.md](./11-m5-security-hardening.md) | M5 安全加固清单、测试现状、备份恢复/升级演练、发布检查清单 |

## 关键决策速览

| 主题 | 决策 |
|---|---|
| 后端 | Rust + Axum + Tokio + SQLx；单二进制交付，内嵌前端构建产物（`rust-embed`） |
| 前端 | Vue 3 + TypeScript + Vite + Element Plus（后台）；公开站与后台共用代码库，纯 SPA，不做 SSR/SEO |
| 数据库 | 默认 SQLite（WAL），配置切换 PostgreSQL；SQL 使用可移植子集，CI 双库验证 |
| 账号模型 | 仅单一管理员；公开访客匿名浏览 / 点赞（限流 + 访客去重）；客户端使用 AppKey |
| 自动化接入 | Open API + 高熵 API Key（`ahk_` 前缀），按作用域授权；默认密钥只能创建草稿，人工发布；发布权限单独授予 |
| 制品存储 | 本地文件系统（`/opt/apps/<name>/data`），浏览器分片断点续传 + 小文件直传；`Storage` 抽象预留 S3 |
| 平台矩阵 | Linux：x86_64/amd64、arm64/aarch64、armv7（仅 deb）；Windows：x86_64 exe（内置 Windows 服务子命令）；忽略 32 位 x86 等小众架构 |
| 目录规范 | Linux 固定 `/opt/apps/<name>/{bin,config,data,logs,run}`；Windows 数据目录 `%ProgramData%\<name>` |
| 自启动 | Linux 使用 systemd 单元并默认启用；Windows 使用 `install-service` / `run-service` 子命令 |
| 发布触发 | GitHub Actions：push tag `v*` 自动构建发布；`workflow_dispatch` 手动触发 |
| 运行假设 | 单实例（SQLite 场景天然单实例；PostgreSQL 场景首期也按单实例设计，保留横向扩展接口） |

## 术语表

| 术语 | 含义 |
|---|---|
| 产品（Product） | 一个被管理的软件资产，如某固件、某镜像、某手机 APP、某 PC 程序或 CLI 程序 |
| 发布（Release） | 某产品在某个升级通道下、针对某平台/架构的一个具体版本 |
| 制品（Artifact） | 发布下挂载的具体文件，如安装包、固件镜像、压缩包、校验文件、签名文件 |
| 通道（Channel） | 升级通道，如 `stable`、`beta`、`canary`，每个产品至少有一个默认通道 |
| 设备（Device） | 安装了某个产品、并上报过安装/心跳的客户端实例，以客户端生成并持久化的 `device_id` 标识 |
| AppKey | 产品维度的客户端标识（`ak_*`），用于心跳、升级检查、广告与通知获取 |
| Open API Key | 面向 AI 助手 / CI / 运维脚本的机器访问密钥（`ahk_*`），有作用域、有效期，可吊销 |
| 访客标识（visitor_id） | 公开站点匿名访客的浏览器本地随机 ID，用于点赞去重与浏览统计 |
| 优秀 / 最新 / 最火 | 首页三榜：优秀 = 人工精选；最新 = 发布时间倒序；最火 = 点赞/浏览/下载加权并按时间衰减 |

## 约定

- 文档中的时间为 UTC 毫秒时间戳（`BIGINT`），接口展示按用户时区转换。
- 接口路径统一前缀 `/api/v1`；Open API 为 `/api/v1/open`。
- 所有标识符（ID）为服务端生成的 UUIDv7 文本（小写 36 位）。
- 金额/大小类字段一律用整数；文件大小单位为字节。
- 文档为活文档，实现阶段如与文档产生偏差，应先更新文档再改代码。
- 初始需求来源：仓库根目录 `初步设计.txt`（该文件不纳入版本管理，不提交 git）。
