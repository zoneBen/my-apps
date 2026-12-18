# 07 CI/CD 与 GitHub Actions

## 1. 工作流总览

| 文件 | 触发 | 目标 |
|---|---|---|
| `.github/workflows/ci.yml` | `pull_request`、`push` 到 `main`（忽略仅 docs 变更） | 代码质量、测试、前端构建、Linux/Windows 基础构建冒烟 |
| `.github/workflows/release.yml` | `push` tag `v*`；`workflow_dispatch` 手动触发 | 全平台制品构建、打包、校验和、GitHub Release 发布 |

原则：
- 所有第三方 Actions 使用版本标签或 commit SHA 固定；默认 `permissions: contents: read`，仅 release 任务提升为 `contents: write`。
- 不依赖任何必须配置的 Secrets 即可完成构建与发布（`GITHUB_TOKEN` 由 GitHub 提供）；可选的制品签名密钥不存在时自动跳过签名步骤。
- 工具链版本由 `rust-toolchain.toml`、`web/package.json#packageManager`、`pnpm-lock.yaml` 固定，保证本地与 CI 一致。
- 构建产物保留 14 天；Release 资产永久保留。

## 2. CI 工作流（`ci.yml`）

```mermaid
flowchart LR
  pr["PR / push"] --> fe["frontend<br/>lint · typecheck · test · build"]
  pr --> be["backend<br/>fmt · clippy · test(SQLite)"]
  pr --> pg["backend-postgres<br/>test(PostgreSQL)"]
  fe --> smoke["build-smoke (linux x86_64 + windows)"]
  be --> smoke
```

### 2.1 触发与权限

```yaml
name: CI
on:
  pull_request:
  push:
    branches: [main]
    paths-ignore: ['docs/**', '*.md']
permissions:
  contents: read
concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true
```

### 2.2 任务

**`frontend`**（ubuntu-latest）
- `pnpm install --frozen-lockfile`（缓存 pnpm store）
- `pnpm lint`、`pnpm typecheck`、`pnpm test --run`（Vitest，输出覆盖率）
- `pnpm build`；上传 `web/dist` 为 artifact `web-dist`（供后续构建复用）

**`backend`**（ubuntu-latest）
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`（默认 `db-sqlite` 特性；使用临时 SQLite 文件，不依赖外部服务）
- 可选：`cargo llvm-cov` 生成覆盖率并输出摘要（门槛见 10-roadmap）

**`backend-postgres`**（ubuntu-latest，`services: postgres:16`）
- 以 `--features db-postgres` 运行数据库/API 集成测试；环境变量 `DATABASE_URL=postgres://apphub:apphub@localhost:5432/apphub_test`
- 确保两套迁移脚本均通过（`sqlx migrate` 在测试初始化中执行）

**`build-smoke`**（needs: frontend, backend；ubuntu-latest）
- 下载 `web-dist` 放入 `web/dist`，`cargo build --release -p apphub-server`
- 以临时目录启动 `apphub serve`，轮询 `/healthz`、`/readyz`，执行 `apphub version`，关闭进程
- 检查二进制动态依赖（`ldd`）不包含 `libssl`、`libsqlite3`
- 确认内嵌 SPA 可访问（`GET /` 返回 `index.html`，`GET /api/v1/public/home` 返回 JSON）

> 注：完整多架构打包与安装冒烟放在 release 工作流（或手动触发的 `ci-packaging`），避免每个 PR 都跑 QEMU 交叉构建；主干合并后可按需开启 nightly 的打包验证。

## 3. 发布工作流（`release.yml`）

### 3.1 触发方式

```yaml
name: Release
on:
  push:
    tags: ['v*']          # 默认规则：tag v* 自动触发
  workflow_dispatch:       # 手动触发
    inputs:
      version:
        description: '发布版本号（SemVer，不带 v 前缀，例如 1.2.0）'
        required: true
        type: string
      prerelease:
        description: '标记为预发布'
        required: false
        default: false
        type: boolean
      draft:
        description: '创建为草稿 Release'
        required: false
        default: false
        type: boolean
permissions:
  contents: read
concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: false
```

### 3.2 版本解析（`prepare` 任务）

- 若为 tag 触发：校验 tag 匹配 `^v[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.-]+)?$`，去掉前缀 `v` 得到 `version`；若为预发布 SemVer（含 `-`）自动设 `prerelease=true`。
- 若为手动触发：校验 `inputs.version` 为合法 SemVer（不带 `v`），`release_tag = v<version>`。
- 输出 `version`、`release_tag`、`package_version`（预发布时把 `-` 之后的部分按 `~` 规则转换为 `1.0.0~beta.1` 供 deb/rpm 使用）、`prerelease`、`draft`。
- 手动触发且对应 tag 不存在时，仅在创建 GitHub Release 时由 `gh release create v<version>` 在目标提交上自动创建 tag（如不需要创建 tag，可在发布说明中注明）；tag 触发不重复创建。

### 3.3 任务图

```mermaid
flowchart TB
  prep["prepare<br/>解析版本 / 校验"] --> verify["verify<br/>前后端测试 · clippy"]
  verify --> web["build-web<br/>web/dist artifact"]
  web --> deb["package-linux matrix<br/>deb / rpm / tar.gz"]
  verify --> win["build-windows<br/>x86_64-pc-windows-msvc + zip"]
  deb --> smoke["package-smoke<br/>容器内安装/运行冒烟"]
  win --> win_smoke["windows-smoke<br/>version / healthz"]
  smoke --> rel["release<br/>SHA256SUMS · GitHub Release"]
  win_smoke --> rel
```

### 3.4 构建矩阵

| 任务 | runner | Rust target | glibc 目标 | 产物 | 打包工具 |
|---|---|---|---|---|---|
| package-linux | ubuntu-latest | `x86_64-unknown-linux-gnu` | 2.17 | deb（amd64）、rpm（x86_64）、tar.gz（x86_64） | cargo-deb、cargo-generate-rpm、tar 脚本 |
| package-linux | ubuntu-latest | `aarch64-unknown-linux-gnu` | 2.17 | deb（arm64）、rpm（aarch64）、tar.gz（aarch64） | 同上 |
| package-linux | ubuntu-latest | `armv7-unknown-linux-gnueabihf` | 2.27 | deb（armhf） | cargo-deb |
| build-windows | windows-latest | `x86_64-pc-windows-msvc` | — | zip（含 `apphub.exe`） | cargo build + zip |

Linux 打包要点：
- 安装 `zig`、`cargo-zigbuild`、`cargo-deb`、`cargo-generate-rpm`（固定版本，可用 `cargo-binstall` 或 `cargo install --locked`，缓存 `~/.cargo/bin`）。
- 下载 `web-dist` artifact 到 `web/dist` 后再执行 `cargo zigbuild --release -p apphub-server --target <triple>.<glibc>`。
- `cargo-deb`：`--no-build --target <triple> --output target/dist`，通过 `--` 参数或元数据映射 Debian 架构（`amd64`/`arm64`/`armhf`）；版本使用 `package_version`（`~` 规则）。
- `cargo-generate-rpm`：`--target <triple> --output target/dist`，Release 固定 `1`；rpm 架构自动为 `x86_64`/`aarch64`；预发布版本号在 metadata 中按 `~` 转换。
- tar.gz：由 `packaging/tar/build.sh` 组装目录、`install.sh`、`uninstall.sh`、示例配置、systemd 单元、README，产出 `apphub-<version>-linux-<arch>.tar.gz`。
- 每个矩阵任务上传 artifact：`dist-<os>-<arch>`（deb/rpm/tar.gz 分别上传或合并）。

Windows 打包要点：
- 安装 Node/pnpm、Rust target `x86_64-pc-windows-msvc`；先构建前端并放入 `web/dist`。
- `cargo build --release -p apphub-server --target x86_64-pc-windows-msvc`；将 `apphub.exe`、`packaging/windows/config.example.toml`、`README.txt` 打入 `apphub-<version>-windows-x86_64.zip`。

### 3.5 打包冒烟测试（`package-smoke`）

- 使用 QEMU + Docker（`docker/setup-qemu-action`）在目标发行版容器中验证：
  - Ubuntu 18.04：`amd64`、`arm64`、`armhf` 安装 `.deb`（`dpkg -i`），检查目录结构，运行 `/opt/apps/apphub/bin/apphub version`，以临时配置启动服务并请求 `/healthz`；
  - CentOS 7：`x86_64`、`aarch64` 安装 `.rpm`（`rpm -ivh` / `yum localinstall`），同样冒烟；
  - 容器内通常无 systemd：使用 `--no-start`/手动启动二进制验证，另在 Ubuntu 2004+ 容器用 `systemd-analyze verify` 校验单元语法（若可用）；`install.sh` 另在干净的 Ubuntu 18.04 容器中验证安装与卸载。
- 若某个旧镜像在 CI 中拉取不稳定（CentOS 7 已归档），固定使用可访问的镜像源；失败时作为阻断项处理，不得静默跳过（确需临时降级须在发布说明注明）。
- Windows 冒烟：PowerShell 运行 `apphub.exe version`，启动 `serve` 并轮询 `/healthz`，停止进程。

### 3.6 Release 汇总与发布（`release` 任务）

- `needs` 所有构建与冒烟任务，仅在全部成功时运行。
- 下载全部 `dist-*` artifacts；校验预期文件齐全（2 个 rpm、3 个 deb、2 个 tar.gz、1 个 Windows zip）；生成 `SHA256SUMS`（`sha256sum` / `shasum -a 256`）。
- 创建 GitHub Release：
  - `gh release create "$TAG" dist/* --title "AppHub $TAG" --notes-file <生成的发布说明> [--prerelease] [--draft]`；
  - 发布说明包含：变更摘要（自动生成 commit 列表）、需求/修复条目、制品清单与 SHA-256 摘要、升级注意事项（数据库迁移/配置变更）。
- 权限：该任务 `permissions: contents: write`；其他任务保持只读。
- 可选签名：若仓库配置了 `COSIGN_PRIVATE_KEY` 等 Secrets，使用 cosign 对 `SHA256SUMS` 与制品签名并上传 `.sig`/`.pem`；未配置时跳过，不阻塞发布。

## 4. 缓存与优化

| 内容 | 方式 |
|---|---|
| Cargo 依赖与 target | `Swatinem/rust-cache`（按 target、feature、job 分 key） |
| pnpm store | `actions/setup-node` cache: pnpm / `pnpm/action-setup` |
| cargo-zigbuild / zig | 缓存 `~/.cargo/bin` 与 `~/.cache/zig`（可选） |
| 前端产物 | `build-web` 生成一次，打包任务下载 artifact，避免重复构建 |
| 测试数据库 | 使用 service 容器，不缓存数据目录 |

## 5. 发布流程操作手册

1. 确认主干 CI 全绿，更新 `CHANGELOG.md`（或由 Release 自动生成）。
2. 打 tag 并推送（自动触发）：

   ```bash
   git tag -a v1.2.0 -m "release v1.2.0"
   git push origin v1.2.0
   ```

3. 或手动触发：Actions → Release → Run workflow，选择分支，填写 `version`（如 `1.2.0`），按需勾选 `prerelease` / `draft`。
4. 观察任务完成，检查 GitHub Release 资产与 `SHA256SUMS`；下载对应平台包按 [06-deployment-and-packaging.md](./06-deployment-and-packaging.md) 验证安装。
5. 若失败：修复后重新运行失败任务或删除并重新打 tag（已发布的 tag 不要强制覆盖）；制品不完整的 Release 应设为 draft 或删除后重发。

## 6. 质量门槛（合并/发布前）

- `cargo fmt`、`clippy -D warnings` 通过；
- 后端测试在 SQLite 与 PostgreSQL 下均通过；
- 前端 lint、typecheck、单测、构建通过；
- 新增数据库变更同时提供两套迁移脚本，并在 Postgres 测试中验证；
- Release 要求所有打包任务与冒烟任务成功。
