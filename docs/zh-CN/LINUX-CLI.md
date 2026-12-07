# Linux 命令行客户端

[English](../LINUX-CLI.md) · [应用层认证](APPLICATION-AUTH.md)

`codeasier-router` 是新的 Linux amd64/arm64 无 GUI Rust 客户端，与桌面共享原生会话和流式传输核心，不需要 Tauri/WebKit、DISPLAY 或密钥环，也没有 API key/token/private key 参数入口。历史 Go `mtls-router`、manager、setup 继续冻结，旧归档不能替代此客户端。

本开发分支使用 GitCode 组织会话与原模型 API key 访问固定 `https://gateway.codeasier.top`，保留正常服务端证书校验，不使用客户端证书。现有发布版本仍使用个人 mTLS；签名安装包、真实 OAuth 和原生 Linux 验收仍待完成。下载示例不代表会话版已经发布。

新构建无需证书/CA 或占位身份输入，仍校验 release 版本/deployment、固定 gateway 与协议；CLI 归档继续只有可执行文件，provenance 独立验证。

## 下载与验签

选择已发布版本和架构。每架构只发布 `CodeasierRouter-cli-linux-<arch>.tar.gz` 及 `.tar.gz.sigstore.json` provenance bundle，均纳入 `SHA256SUMS`；producer `.sha256` 只作预检，不对外发布。归档内只有 `codeasier-router`。CLI 使用 GitHub OIDC/Sigstore，桌面继续使用独立的 Tauri updater 签名与五平台 feed。

在下载目录使用较新的 GitHub CLI：

```sh
version=vX.Y.Z
arch=amd64
gh release download "$version" --repo codeasier/mtls-router --pattern "CodeasierRouter-cli-linux-$arch.*" --pattern SHA256SUMS
awk -v name="CodeasierRouter-cli-linux-$arch.tar.gz" '$2 == name || $2 == name ".sigstore.json" { print }' SHA256SUMS >cli-checksums.txt
test "$(wc -l <cli-checksums.txt)" -eq 2
sha256sum -c cli-checksums.txt
sha=$(gh api "repos/codeasier/mtls-router/commits/$version" --jq .sha)
gh attestation verify "CodeasierRouter-cli-linux-$arch.tar.gz" --repo codeasier/mtls-router --signer-workflow codeasier/mtls-router/.github/workflows/release.yml --source-ref "refs/tags/$version" --source-digest "$sha" --bundle "CodeasierRouter-cli-linux-$arch.tar.gz.sigstore.json" --deny-self-hosted-runners
tar -xzf "CodeasierRouter-cli-linux-$arch.tar.gz"
```

未验签不执行，不能用镜像提供的 repo/workflow 身份替换固定身份。把已验证二进制安装为 `~/.local/bin/codeasier-router`。`--version` 只输出公有构建/协议元数据，不需要证书。

## 无需操作证书文件的登录

```sh
codeasier-router login --no-browser
codeasier-router auth status
codeasier-router serve
```

在手机/另一设备打开输出的**公信 HTTPS 链接**，登录 GitCode，核对账号、组织、设备和短码后批准。原 Linux 进程私有生成事务 verifier，将批准兑换为会话；浏览器不接触 verifier 或会话 token，CLI 不输出这些秘密，也不接受其参数输入，无需回调监听端口。不带 `--no-browser` 且存在图形会话时可调用 `xdg-open`；无 GUI 仍输出链接。业务 API key 与 Agent 配置保持独立。

默认状态目录为 `${XDG_STATE_HOME:-$HOME/.local/state}/codeasier-router/`；`--data-dir` / `MTLS_ROUTER_DATA_DIR` 显式改为其他私有目录，`--listen` / `MTLS_ROUTER_LISTEN` 指定 `127.0.0.1:<port>`（默认 19099），flag 优先。登录、状态、退出与服务必须使用**同一用户、同一目录**。桌面只在预期 XDG 状态位置关联 CLI，并校验 OS 身份、deployment 和认证代际，不信任 HTTP 自报任意状态路径。

`--no-browser` 的 env 孪生为 `MTLS_ROUTER_NO_BROWSER=true`，显式 `--no-browser=false` 等 flag 优先，且只作用于 login。

私有 `auth/state.json` 含会话与待办证明，不复制到日志或支持包；旧 `identity/` 不读取、不转换、不自动删除。独立 `router-state.json` 只含进程/公有协议元数据，仅由本进程清理。

## 会话状态、恢复与退出

`auth status` 是本地只读操作，仅输出生命周期、账号元数据、过期时间、安全错误码与 `remote_revocation_pending`，不输出会话 token 或私有证明。旧 `identity status`、`identity renew` 仅输出 `CLI_AUTH_MIGRATION_REQUIRED` 及新命令提示，不打开旧存储、不访问证书服务。

access 有效 10 分钟，refresh 在固定 30 天家族期限内轮换。`serve` 以有界退避维护共享会话，每次操作读取同一私有目录；另一进程重新登录或退出无需重启服务，已准入 SSE 可完成。兑换/刷新响应丢失或轮换中断后需重新登录，不重放旧证明/token。不可读或未知状态闭合拒绝，不自动重置，管理端点仍可诊断。

`logout` 先停用本地会话，再尝试远端撤销。离线时输出 `remote_revocation_pending: true` 并保留私有待办，由 `serve` 或再次 logout 重试，不删除 API key、不改 Agent 文件。本地退出不等于远端撤销已确认。

无可用会话仍提供 loopback `/version`、`/health`（health HTTP 200），业务返回封闭认证错误。端口冲突明确失败，不换端口、不终止占用者；`serve` 前台运行并有界处理 SIGTERM。

## 同用户 systemd 与替换

使用[用户 unit](../../deploy/cli/codeasier-router.service)，不换成另一账户的系统服务。unit 显式使用 `~/.local/state/codeasier-router`；自定义 XDG 时同时调整 unit 与交互命令。

```sh
codeasier-router --data-dir "$HOME/.local/state/codeasier-router" login --no-browser
systemctl --user daemon-reload
systemctl --user enable --now codeasier-router.service
```

执行前将 unit 放在 `~/.config/systemd/user/codeasier-router.service`，不传后台参数。更新时停止本用户拥有的服务、验签新归档、替换二进制，再重启同一 unit；保留 `auth/`、旧 `identity/` 和全部现有 Agent/API-key 文件。旧 Go 服务须先明确归属后单独处理，新 CLI 不会终止未知占用者或借用内嵌共享凭据。

工作流配置了无 GUI 软件包的原生 Linux amd64/arm64 检查，但配置不等于实际 runner 已完成；真实跨设备批准、运行中重新登录、升级与服务替换仍需目标节点验收。
