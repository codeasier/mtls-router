# AGENTS.md

本仓库的工作流偏好说明。项目理解、架构、构建元数据及各包 INDEX 导航见 [INDEX.md](INDEX.md) 及各子目录下的 `INDEX.md`。

> 本文件及全仓库所有 `INDEX.md` 均以中文撰写；README 等用户可见文档仍需保持中英对齐（见下方「文档偏好」）。

## 导航

- 项目概览与架构：[INDEX.md](INDEX.md)
- 各子包详情：见 [INDEX.md#包索引](INDEX.md#包索引) 中的链接
- 本文件仅承载开发生命周期各类偏好。

## 本地开发偏好

### Go

```bash
go test ./...                              # 全部 Go 测试
go test ./internal/proxy/...               # 单个包
go test -run TestName ./internal/proxy     # 按名称跑单个测试
go test ./internal/manager/occupant -count=1  # 必跑：CI/release 单列且禁用缓存
go vet ./...
test -z "$(gofmt -l .)"                    # 格式检查（CI 强制）
./scripts/build.sh                         # 仅冻结 Go 实现：占位证书 + 两个历史二进制
```

- `internal/manager/occupant` 依赖真实 OS 行为，`go test ./...` 的缓存结果不足以代表 CI —— 改动该包或其依赖后，务必单独跑一次带 `-count=1` 的版本。

### 代码规范

- Go 文件必须通过 `gofmt` 检查；CI 强制 `test -z "$(gofmt -l .)"`。
- 日志 API 统一用 `slog`；访问日志的请求和响应字段只允许 method/path/status/bytes/latency，允许附加 UTC 时间戳作为日志元数据，绝不记录请求体、请求头或凭据。
- 运行时 flag 都有 `MTLS_` 前缀的 env 孪生项；优先级为 `flag > env > build-time > default`。
- `mtls-router` 二进制只做路由生命周期管理；Agent 配置属于 manager 和 setup 脚本。
- Manager 协议错误码是稳定的、可用于分支判断；错误消息仅作诊断用途。
- `.worktrees/` 是 git worktree 产物；分析产品代码时忽略它。

### 架构边界（不可逾越）

- 不要在 `internal/proxy` 中添加 pass-through 请求管线包装器；hook 应在 mux 调用点组合。
- 不要缓冲请求体；让 `httputil.ReverseProxy` 自行流式处理。
- 不要让 `/health` 在 HTTP 层因 upstream 降级而失败。
- `/version` 与 `/health` 必须以精确 pattern 注册在与反向代理同一个 mux 上；ServeMux 按最具体 pattern 匹配（与注册顺序无关），二者因此不会进入代理链路。新增管理端点一律用精确 pattern，不要引入与 `/` 有歧义的前缀 pattern。
- 不要对精确 `/version` 与 `/health` 套用 `router_core` supervisor 的请求超时或并发上限；二者必须在代理饱和或上游慢首包时仍完成 HTTP 层处理（`/health` 恒 200）。

### 密钥与 API key 安全

- 不要提交真实密钥；`.gitignore` 已将 `secrets/` 标记为永不提交。
- 不要部分覆盖 `secrets/`；三个文件要么全部存在，要么全部用占位符生成。
- 不要把 API key 放进环境变量、CLI 参数、model config、日志或临时文件。
- 不要在错误 JSON 中泄露 upstream/证书/key 细节；测试会断言脱敏。
- 不要公开暴露 `/version` 或 `/health`；`/version` 含 commit/构建元数据。

### 桌面 webview 沙箱

- 不要授予桌面 webview 超过 `core:default` 的 shell/fs/http/opener 能力。

### 应用层认证与迁移

- 修改认证时同步核对[当前架构与构建](INDEX.md#发布与公有构建)和[双语用户指南](docs/zh-CN/APPLICATION-AUTH.md)，不要把旧领证/网络迁移指令用于新 gateway。
- 不要把旧证书兑换成会话、自动删除旧 `identity/`、重置损坏 `auth/` 或重放已消费证明；退出待办未确认前不得写“已全网退出”。
- 不要因管理协议相同而信任旧认证代际，不得弱化 OS 进程身份证据或擅自终止未知占用者。
- 新客户端构建不得重新读入专用 CA/证书或生成占位身份；冻结 Go 构建与新客户端构建须分别说明。
- 备份恢复须先 fence 旧写端，不得把两个持久域一起回滚；不能证明连续性时使用显式新实例和全员重登，不得关闭准入恢复可用性。
- 模板、合成测试与文档完成不能作为真实 OAuth/多平台/生产验收；生产切换和旧服务退役须分别确认。

### 进程与监管行为

- 不要在 service manager（NSSM/systemd/Docker）下传 `-backend`；后台化由监管器负责。

## 本地测试偏好

### 测试构建

- 需要测试构建时，优先选择使用 `mtls-router-github-test-build` skill 在 GitHub Action 中完成，而非本地构建。

### Shell 集成测试

```bash
make test-shell                        # 在临时目录运行所有 tests/setup_*_test.sh
bash tests/setup_clean_test.sh         # 直接跑单个 shell 测试
make test-workflows                    # 桌面 + agent preset + 发布打包 + INDEX 文档一致性
bash tests/index_docs_test.sh          # 仅跑 INDEX 覆盖与链接校验
```

- Go 测试以 `*_test.go` 形式与包同目录存放；shell 集成测试位于 `tests/setup_*_test.sh`。

### 桌面前端（desktop/ 目录）

```bash
cd desktop && npm ci
npm run dev:mock                       # 仅 Vite + 浏览器 mock DesktopApi（无 Go/Cargo/Tauri）
npm run dev:mock:live                  # 同上，但对话生图经 Vite 代理打本机 127.0.0.1:19099
npm run dev:tauri:reuse                # tauri dev，内嵌 router/manager，无需前置准备
npm run dev:agent                      # 隔离 Agent/桌面数据目录后走 reuse
npm run static:check                   # eslint + prettier
npm run typecheck                      # tsc --noEmit
npm test                               # vitest run
npm run build                          # tsc + vite build
npm run verify                         # 以上全部 + rust 格式 + rust 测试
make desktop-verify                    # 同上，仓库根目录入口
```

- 分层开发命令与边界见 [desktop/INDEX.md](desktop/INDEX.md) 与 [docs/BUILD.md](docs/BUILD.md)。
- 不要为加速本地调试而绕过 manager 握手、preview/revision 或事务写入保护。
- 不要给桌面重新引入 Go 子进程：`bundle.externalBin` 保持为空，Rust 不依赖 shell 插件，`lib.rs` 与 `tests/desktop_workflow_test.sh` 会检查这一点。
- `dev:mock` 仅允许 `import.meta.env.DEV && VITE_MOCK=true`；`dev:mock:live` 另需 `VITE_WORKBENCH_LIVE=true`。生产构建必须仍绑定真实 Tauri API，不得把 live 代理或浏览器持 Key 带进包内。

### 桌面 Rust（desktop/src-tauri/）

```bash
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml --all -- --check
cargo test --manifest-path desktop/src-tauri/Cargo.toml --locked
cargo test --workspace --locked             # 共享核心、CLI 与桌面
```

## 提交偏好

- 提交保持聚焦；不要把无关重构与功能/修复混在一起。
- 暂存时优先按文件名添加，避免 `git add -A` / `git add .`，以防误入密钥或大文件。
- 绝不提交疑似含密钥的文件（`.env`、`credentials.json`、`secrets/` 下的文件）。
- commit message 应体现「为什么」；diff 本身已说明「做了什么」。

## PR 提交偏好

- 提交 PR 前优先确认所关联的 issue；若无 issue 相关背景，先询问用户是否需要先提交 issue。
- 提交 PR 前尽量 squash 同一职责边界的 commit，使 PR 内的 commit 序列清晰、每个 commit 自洽。

## 构建与发布偏好

### 桌面完整打包构建

```bash
make desktop-package-current           # tauri build → package:verify（新客户端无证书输入）
```

### 发布产物命名

历史 Go `mtls-router*`、manager/setup/服务包装继续冻结，不重建、不覆盖旧 tag。新 Rust CLI 只允许精确 Linux amd64/arm64 命名及校验/provenance；不能扩大归档 allowlist，不能混入桌面包或 updater feed。具体资产与构建事实见 [INDEX.md](INDEX.md#发布与公有构建)。

桌面应用包（GitHub Release 用户可见）：
- macOS：`CodeasierRouter-darwin-amd64.dmg`、`CodeasierRouter-darwin-arm64.dmg`
- Windows：`CodeasierRouter-windows-amd64.exe`（NSIS installer；不再发布 Windows arm64）
- Linux：`CodeasierRouter-linux-amd64.AppImage`、`CodeasierRouter-linux-arm64.AppImage`

附属：stable 的 updater `.sig`、`latest.json`、`SHA256SUMS`（不含 signing-status 文件）+ `signing-status-${os}-${arch}.txt`（5 个）。不要再发布 sidecar `*.sha256`（GitHub asset digest 已覆盖；流水线仍用它们做聚合预检）。macOS `CodeasierRouter-darwin-${arch}.app.tar.gz` 及其 `.sig` 只进入 `release.codeasier.top` 镜像，供 Tauri updater 使用，不挂到 GitHub Release。

客户端构建不得读入或编入个人/共享 client key、issuing key 或 OAuth secret，也不得重新引入专用 client-auth CA 输入。保留正常 HTTPS 服务端验证、固定 origin、deployment/protocol、updater 与平台签名保护；release 不能通过占位身份蒙混。私有会话/证明/旧身份目录必须排除在支持包之外。
`setup.ps1` 必须保留 UTF-8 BOM 以兼容 Windows PowerShell 5.1；`main_test.go` 会断言这一点（冻结实现仍受测试）。

## 文档偏好

- `INDEX.md` 与 `AGENTS.md`（全仓库，含各子目录）一律以中文撰写。
- README 及其他用户可见文档在变更用户可见行为时，仍需保持英文版与 `docs/zh-CN/` 版本对齐。

### INDEX 层级与同步规则

- **每一个 `internal/` 下的 Go 包都必须有自己的 `INDEX.md`**（中文），含文件映射、关键导出、不变量与依赖。这条覆盖到最深一层，包括 `internal/manager/*` 与 `internal/manager/agent/modelconfig`。
- 导航分两级，新增包时两处都要更新：
  - `internal/` 的顶层包 → 在根 [INDEX.md](INDEX.md) 的 [包索引](INDEX.md#包索引) 追加一行。
  - `internal/manager/` 的子包 → 在 [internal/manager/INDEX.md](internal/manager/INDEX.md) 的子包表追加一行并链到其 `INDEX.md`；根 INDEX 不逐个列出。
- 覆盖范围**不含** `cmd/`、`scripts/`、`tests/`、`systemd/`：这些目录刻意不设专属 INDEX。
- `make test-workflows`（CI 的 "Scope and workflow assertions" job）会校验上述覆盖与所有 `INDEX.md` / `AGENTS.md` 中相对链接的可解析性，漏建或漏登记会直接失败。
- 事实类内容只写在 `INDEX.md`，`AGENTS.md` 只写「做/不做」并链接过去 —— 同一事实写两遍必然分裂。
