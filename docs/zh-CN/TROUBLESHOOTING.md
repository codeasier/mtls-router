# 桌面应用故障排查

[English](../TROUBLESHOOTING.md)

删除状态前，先使用 Router、日志和设置页面。诊断摘要和界面日志会经过安全过滤，但原始本地文件仍应按内部诊断数据处理。未经 API key 检查，不要附上 Agent 配置或备份内容。

## 会话登录与迁移

本分支使用固定 gateway 的 `gitcode_oauth/1`，已发布个人 mTLS 版本仍使用受保护旧通道。错误/操作矩阵、升级及回滚见[应用层认证](APPLICATION-AUTH.md)；不能把旧 CA/CRL/网络迁移指令用于新服务。

- 未登录、家族过期、浏览器拒绝与确认非成员是不同状态；在浏览器输入客户端授权码，核对账号、组织和设备，必要时发起新事务，不把 token 粘贴到 Agent 或靠换 API key 修复成员资格。
- `AUTH_UNAVAILABLE` 是可用性故障，不是确认退组；保留账号并检查网络/时钟/服务。模型 key/额度错误不会使 GitCode 登出。
- `remote_revocation_pending` 表示本地退出但远端撤销未确认；保留私有待办，联网后由原生维护完成。已有准入流可完成，确认退出后新请求被拒绝。
- `AUTH_STATE_INVALID` / `AUTH_STORAGE_UNAVAILABLE` 时保留私有状态，核对用户/目录/权限/磁盘，不重置 `auth/`、不恢复旧快照、不改安装元数据。只导出受支持诊断包，不附整目录或回调 URL。
- 门控仍可进入「更新与诊断」。无准入时 `/health` 仍 HTTP 200，须读安全降级/会话字段；认证或网络失败不会自动重放已发送模型正文。

## 包被阻止或 release 状态不明确

Release workflow 会构建五个原生桌面包，并在匹配的目标 runner 上检查每个包，包括只覆盖初始化的启动 smoke test，但签名是有条件的，而且包检查不会安装或正常启动应用。

1. 确认包与操作系统和架构匹配：Windows x86_64 NSIS、macOS Intel/Apple Silicon DMG，或 Linux x86_64/arm64 AppImage。
2. 用 `SHA256SUMS` 中的条目验证包。GitHub asset 可用 release digest 作为第二校验。
3. 阅读匹配的 `signing-status-<os>-<arch>.txt`。签名凭据不可用时，Windows 和 macOS 包可能未签名；notarization 凭据不可用时，macOS 包可能已签名但未 notarize。Linux 状态会明确报告未配置包签名。
4. 向分发方索取匹配目标 runner 上成功安装/启动的独立证据。成功的包检查 job 或状态文件不属于启动证据。

除非已经审查包 checksum、记录状态、分发策略和所需目标平台启动证据，否则不要绕过操作系统警告。详见[桌面应用](DESKTOP.md#安装)和[构建与发布](BUILD.md#包验证)。

## 内嵌 manager 校验失败

常见现象包括 `SIDECAR_INVALID`（内嵌 manager 身份与桌面构建不一致）、`INSTALLATION_INVALID`、`MANAGER_INIT_FAILED` 或提示重新安装。router 与 manager 运行在桌面进程内部，因此这些错误码指向损坏的安装或安装元数据，而不是缺失的组件文件。

1. 退出应用。
2. 确认桌面包与操作系统和 CPU 架构匹配。
3. 从可信 release 来源重新安装完整包。
4. 不要单独下载 manager/router、把历史 CLI 二进制放到应用旁边，也不要把编辑 `installation.json` 当作绕过方式。

桌面应用不会独立下载或替换组件。如果重新安装已验证包后仍失败，请保留错误和包标识并交给维护者。

## 端口 19099 被占用

桌面应用使用本安装配置的唯一回环监听（出厂默认 `127.0.0.1:19099`），绝不会自动选择其他端口或自动终止占用者。常规停止、退出、登录时启动和托盘操作都不会终止未知占用者。

1. 核实 listener 所有者/supervisor 与记录的 OS 身份。Rust 用户 CLI 检查所属用户 unit 和同目录 `codeasier-router auth status`（会话状态不证明进程所有权）；仅已核实历史 Go 安装才使用 `./setup.sh router status` 或 `.\setup.ps1 router status`。
2. 如果桌面应用报告兼容外部 router，复用属于预期行为；桌面应用不会拥有或停止它。
3. 阅读结构化诊断。`force_terminate` 表示目标可在显式确认后终止；`manual_stop_required` 表示 service、权限不足或其他用户必须在应用外处理。`insufficient_privilege` 包括 Windows PPL 等操作系统保护拒绝终止访问的情况；访问被拒绝并不能可靠识别 PPL。`unavailable` 表示生命周期已知的目标为 `protected_process`，或无法安全建立身份。阻断诊断不包含确认 token。
4. 所有平台默认只有在完整 listener 身份和当前用户进程所有权通过验证后，Router 页面才会提供**强制终止占用进程**。请核对进程名称和 PID，再在确认对话框中核对完整可执行文件路径。macOS 和 Linux 没有仅 PID 例外。
5. Windows 会把可读取的不同 SID 拒绝为 `different_user`，绝不降级为仅 PID。SID 或完整进程身份不可用时可以考虑仅 PID，但前提是 TCP4 owner table 为精确 listener 找到唯一 PID、已排除桌面/manager/托管 router 等受保护目标，并且无副作用的终止权限预检成功。此视图只显示 PID，因为身份、所有者、启动时间和可执行文件仍未验证。除非接受这些残余风险，否则请选择取消。
6. 如果识别出 Windows Service 或 Linux systemd service，请使用界面显示的有界标识和人工引导。Windows 示例使用 `services.msc` 或 `sc.exe stop`；用户 service 使用 `systemctl --user stop`；系统 service 使用 `sudo systemctl stop`。复制的 Windows 命令经过安全引用，但仅适用于管理员 PowerShell，不能粘贴到 `cmd.exe`。应用只渲染和复制这些文本：绝不执行命令、控制 SCM/systemd 或请求提权。权限或用户阻断必须在进程所属身份和权限上下文中处理；不要以 administrator 或 root 运行桌面应用。
7. macOS 不推断 launchd label。经过验证的普通同用户进程可能允许终止；如果它再次出现，请先使用活动监视器或 `launchctl` 识别负责的 job，再人工停止。
8. 强制终止会立即执行，不会先尝试优雅停止，并可能导致未保存数据丢失。发送信号前一刻，完整身份模式会重新验证全部身份；Windows 仅 PID 模式会重复精确 owner 和保护检查并重新取得终止权限。listener 消失、变化、重复、wildcard、格式错误、不明确或此时无权访问都会被拒绝且不发送信号。无法读取的 Windows 生命周期状态和 PID 重用仍是仅 PID 的残余风险。
9. Manager 成功会精确返回 `termination: process_terminated` 和 `port_state: released`，但证据取决于 verification mode。完整身份模式证明已确认的进程身份变为不存在且端口曾被观察到释放；Windows 仅 PID 模式证明终止请求成功，并且原 listener PID 已从精确端口消失，但不独立证明该进程完全结束。桌面端随后在约 10 秒内定期采样状态。Released 结果表示采样检查发现端口已释放且未检测到重新占用，不是连续观察或稳定释放证明；采样发现新占用者时会报告重新占用并再次检查。主动启动 router 会取消观察。
10. `OCCUPANT_PERMISSION_DENIED` 表示确认阶段失去或无法取得终止权限；`OCCUPANT_TERMINATION_FAILED` 表示已尝试终止，但原进程没有按要求退出；`PORT_RELEASE_TIMEOUT` 表示 manager 未能在短同步窗口内证明端口释放。出现任一错误后都应重新检查；系统不会终止替代进程。
11. 如果检查或恢复不可用、你不接受警告或引导，或终止失败，请用操作系统工具独立识别并停止或重新配置 listener，再从 Router 页面重试。

手工 router 会被有意视为未知，除非有效 CLI 进程记录证明其 OS 身份、deployment/protocol 和认证代际。v4 `per_user_mtls/1` 不兼容 `gitcode_oauth/1`，不能弱化授信或停止未知占用者绕过。

## Windows 本地端口被系统保留（WSL / Hyper-V）

若 Router 页显示启动失败 / 无法打开本地端口，且**没有占用恢复面板**，则 Windows 可能通过 WinNAT 或 Hyper-V 保留了已配置的回环端口（出厂默认 `127.0.0.1:19099`）。安装 WSL2 后很常见。此时没有 listener，强制终止帮不上忙。

1. 复制诊断快照。`listen_refusal=access_denied` 且 `os_error=10013`（WSAEACCES）表示保留段；`os_error=10048` / `listen_refusal=address_in_use` 才是真实占用，请按[端口 19099 被占用](#端口-19099-被占用)处理。
2. 在管理员 PowerShell 中运行 `netsh interface ipv4 show excludedportrange protocol=tcp`。若已配置端口落在某段内，`netstat` / TCP owner 表不会显示 listener。
3. 执行 `wsl --shutdown` 或重启 Windows，让排除段重新划分，再从 Router 页重试。
4. 若保留段无法清除，请在 Router 页输入另一个 `127.0.0.1` 端口（`1–65535`）。应用会把它持久化为本安装的唯一监听并重启，不会自行选端口。仍指向旧 URL 的 Agent 文件需要重新预览并写入。重置则回到 `127.0.0.1:19099`。
5. 若覆盖或降级后 Router 页停在状态不可用，`{data_dir}/listen-override.json` 可能已损坏或 schema 不兼容。启动会 fail closed（`LISTEN_OVERRIDE_INVALID`），避免静默绑回 `19099`。请在 Router 页选择**恢复为 127.0.0.1:19099**：即使 manager 未启动也会删除该文件并重启。若页面没有重置控件，请删除 `{data_dir}/listen-override.json`（设置页会显示数据目录）后重新打开应用。
6. 不要强制终止不存在的占用者。不要绑定 `0.0.0.0`、局域网地址、`localhost` 或 `[::1]`。

## Router 状态陈旧

Stale 表示记录的 PID、进程启动标识或可执行文件标识不再匹配。manager 不会发送信号。只有已配置监听端口空闲，并且 OS 证明记录的 PID 现在属于另一个完整活进程（启动标识明确不同）时，才会自动删除残留的桌面记录。不可读或仍关联的记录继续 fail closed。

1. 复制诊断快照或导出支持包。锁存的启动失败应包含 `stage=`/`code=`（例如 `state_reconcile` / `ROUTER_STATE_STALE`），并可能带上脱敏的记录 PID 与可执行文件 basename，而不是原始状态文件。
2. 独立检查报告的 PID 和可执行文件。
3. 如果真实 router 仍在运行，请使用拥有它的工具停止；只有确认身份后才能人工停止。
4. 原因不清楚时保留状态和日志；不要通过修改 PID 让状态看似有效。
5. 确认进程消失后重启桌面应用。如果 stale 持续出现，请联系维护者。

## 运行中但上游不可用

该状态表示本地 router 进程可用，但上游或会话准入降级。已发布个人 mTLS 版本可报告证书/relay 健康，本分支还报告会话状态。超过 30 秒的健康结果会显示为 stale，而不是健康。

1. 在 Router 页，若标题为状态不可用，应视为控制面未读到，而不是当前上游结论。
2. 选择重试健康检查。
3. 检查本地网络、DNS、proxy/VPN 策略、时钟和上游可用性。
4. 在 Router（或日志）页复制诊断快照或导出日志包，并发送给维护者。该 zip 包含 `mtls-router-logs/` 下的全部会话日志（含应用事件日志 `app.log`）以及快照，不含凭据、Agent 配置或备份。删除该目录中的 `app.log`、`app.log.1` 和 `app.log.2` 即可清理本地应用事件。这些日志不会自动上传。
5. 仍需要时再重启，按会话错误/操作矩阵处理登录或撤销待办；不要导入证书、不要手工替换内嵌证书、不要关闭 HTTPS 校验或修改固定 gateway，凭据或 deployment 轮换需要兼容的完整替代 release。

Router 进程状态和上游健康彼此独立。仅因短暂上游检查降级，不需要停止健康的本地进程。

## Router 退出或 manager 不可用

Router 意外退出后不会进入无限重启循环。manager 退出时，桌面应用最多尝试一次有界恢复；恢复失败会禁用生命周期命令，直到应用重启。

1. 在 Router 页，若标题为状态不可用，应视为控制面未读到，而不是当前上游结论。
2. 在 Router（或日志）页复制诊断快照或导出日志包，并发送给维护者。该 zip 包含 `mtls-router-logs/` 下的全部会话日志（含应用事件日志 `app.log`）以及快照，不含凭据、Agent 配置或备份。删除该目录中的 `app.log`、`app.log.1` 和 `app.log.2` 即可清理本地应用事件。这些日志不会自动上传。
3. 仍需要时再只重启一次桌面应用。如果错误指向内嵌 manager 校验问题，请重新安装。不要通过在其他端口启动另一个 router 来绕过。

如果新构建或新安装的桌面以 `MANAGER_INIT_FAILED` 报告内嵌 Agent model preset 无效，则其非空构建期 `AGENT_MODEL_PRESET_BASE64` 无效。Manager 会有意隐藏原始编码和解码 preset 内容，并且不会提供任何 Agent 方法。用户应重新安装修正后的完整 release；维护者应修正或清空 repository variable，再重新构建桌面。preset 由 `desktop/src-tauri/build.rs` 编译进桌面；router 绝不会收到它。

`SIMPLIFY` 目录策略同样在构建期固定：`build.rs` 只接受未设置/空值或 `true`/`false` 的任意 ASCII 大小写形式，其他值会直接让构建失败，因此已安装的桌面不可能携带无效值。它不是 router 运行时设置。

## Agent 配置不可用或不可写

- Claude Code、opencode 和 Codex 始终作为受支持的配置目标可用；桌面应用不会安装或启动它们的 CLI。
- Agent 检测不会搜索 `PATH` 或报告 CLI 安装状态。Protocol v4 保留兼容字段，并固定返回 `detected=true` 和 `command=""`。
- 启动桌面应用前，确认 `CLAUDE_CONFIG_DIR`、`OPENCODE_CONFIG` 或 `CODEX_HOME` 指向预期的当前用户位置。
- 恢复当前用户对配置文件及其目录的写权限。不要以 administrator 或 root 运行桌面应用来绕过所有权问题。

## Agent 配置无效

`CONFIG_INVALID` 表示无法安全解析现有 JSON、JSONC、TOML 或 Codex auth JSON。不会修改任何文件。

应优先手工修复并使用正常保留 merge。停止拥有该文件的 Agent，打开检测结果显示的每个路径，修复语法，再刷新检测并生成新预览。语法有效但根结构不受支持时不能 rebuild。Parser 兼容性缺陷同样不能重建：已接受的 BOM 前缀 JSON、带引号 TOML key 等有效形式必须保持有效并正常 merge，不能被丢弃。

只有至少一个文件语法无效，并且该 Agent 完整托管集合中的每个文件都没有其他恢复 blocker 时，桌面端才提供**备份并重建**。文件不可读、超限、非普通文件、是链接或不可写，父目录不可用，结构有效但不受支持，存在待恢复事务，或禁用写入时，都不符合条件。对于 Codex，该判断始终同时覆盖 `config.toml` 和 `auth.json`。

**重建具有破坏性。**它会丢弃无关设置、注释、格式和有效伴随 metadata。Claude 会替换为仅含托管 `env` 的文件；opencode 会在已批准路径替换为 strict 纯托管 JSON，即使该路径以 `.jsonc` 结尾；Codex 会替换两个文件。不存在自动或全局强制覆盖 fallback。

如果可以接受这些损失：

1. 停止所有已选 Agent 并刷新检测。
2. 只为符合条件的无效 Agent 选择**备份并重建**；有效 Agent 可独立保持**合并**。
3. 输入 key、配置模型，并检查每个脱敏托管片段、受影响路径、创建/替换操作和计划备份 pattern。
4. 确认单独的破坏性提示。Write 会在创建产物前重新检查语法、安全性、完整文件集、revision 和目录。
5. 成功时，在结果中记录每个修改路径和实际备份路径。任何替换开始前，已批准的每个现有目标都已逐字节备份。失败时，即使没有显示产物路径，也应保留错误。

备份属于敏感数据，可能包含 API key 或其他凭据，绝不能未经脱敏直接附上或共享。恢复时，应停止拥有文件的 Agent，并保留诊断所需的事务 journal 和当前文件。验证原路径及父目录仍是预期当前用户所有且不是链接，再通过同目录私有临时文件写入备份并原子替换目标；绝不能经链接复制。对于 Codex，应恢复事务前存在的每个文件。只有已审查 preview/result 能证明伴随文件由该事务新建时才能删除它；如果之前状态不确定或恢复尚未解决，应改为联系维护者。之后重新刷新检测和预览；在证明恢复完成前，不要删除其余备份或事务状态。

## 预览已陈旧

`PREVIEW_STALE` 表示所选目标在预览后发生变化。写入会在修改前被拒绝。

客户端允许时，请返回配置，使用保留的无 key 目录/config 生成新预览。如果 catalog token 同样 stale，则重新输入 key 并发现模型。对于 rebuild，手工修复源文件、伴随文件存在状态变化、新 blocker 或任意路径/revision 变化也会使批准 stale，并可能使重建不再符合条件。不要用旧 revision token 重试，也不能在没有新预览和破坏性确认时从 merge 切换到 rebuild。

对于 cleanup，不需要 key 或重新发现目录。请选择**重新预览清理**，根据当前 Agent 文件和 sidecar 重建计划。不要重试旧 cleanup token，也不要在传输结果不明确后 replay cleanup write。

## 托管清理不可用或失败

只有 Agent 存在有效 last-applied sidecar 所有权条目时，界面才会提供自动清理。它绝不会根据 `mtls-router` provider 名称猜测所有权，也不使用 router、模型目录或全局 API key。

| Code 或状态 | 处理方式 |
|---|---|
| `not_managed` / `AGENT_NOT_MANAGED` | 不存在可信所有权条目。不要通过创建或编辑 sidecar 来启用清理。停止 Agent，保留当前文件和备份，然后只手工删除能独立确认所有权的字段。 |
| `model_state_invalid` / `MODEL_STATE_INVALID` | 保留完整 `agent-transactions` 目录和 Agent 文件。先解决 journal/recovery 问题；不要只替换 signing key 或 sidecar。 |
| `writes_disabled` / `ROLLBACK_FAILED` | 在证明事务恢复完成前，清理和正常写入都会保持阻断。重启或删除 journal 不能绕过该失败。 |
| `CONFIG_INVALID` | 记录文件、路径身份、JSON/JSONC/TOML 结构或托管 provider container 无法安全清理。应手工修复、刷新检测并请求新 cleanup preview。此错误不会开始备份或修改。 |
| `CONFIG_NOT_WRITABLE` | 恢复当前用户对每个记录目标及父目录的写权限。不要提升桌面应用权限。 |
| `MANAGED_CONFIG_DRIFT` | 检查列出的托管路径和文件影响。只有确实应删除这些 namespace 时才勾选专用漂移确认；该确认不授权删除无关内容。 |
| `PREVIEW_STALE` | 记录的 Agent 文件或 sidecar 在预览后发生变化。重新预览，不要复用 token。 |
| `AGENT_OPERATION_BUSY` / `OPERATION_TIMEOUT` | 等待其他操作或有界 deadline 结束，刷新检测并重新预览。不要删除 lock 或事务状态。 |
| `BACKUP_FAILED` / `WRITE_FAILED` / `ROLLBACK_FAILED` | 按[写入或回滚失败](#写入或回滚失败)处理。清理使用与配置写入相同的已验证备份、journal、rollback 和 fail-closed 恢复引擎。 |

清理只删除所选 Agent 中已证明受管的 provider/model/认证路径。它有意保留桌面全局 API key、所有历史备份和新生成的清理备份。已记录但已经不存在的文件会在漂移批准后视为已清理，不会创建备份或执行修改；其他读取错误仍为 `CONFIG_INVALID`。显示为 `delete` 的现存文件会先备份，再因语义根已经为空或删除托管字段后为空而被移除；`replace` 会保留剩余用户数据。备份可能含 key 或其他凭据，绝不能未经脱敏直接共享。对于 Codex，清理会删除文件认证字段，但不会删除 OS keyring 凭据，也不会重建先前写入时被替换的 auth 字段。

## 模型配置错误

所有模型错误都会安全失败：不会修改 Agent 或 last-applied sidecar 文件，也不会使用静态模型、缓存目录、现有模型或替代模型 fallback。

构建 preset 不可用时会采用不同报告方式：`agent.models` 仍成功，省略受影响 Agent 的完整 preset section，并在 `preset.unavailable_agents` 下以 `MODEL_NOT_AVAILABLE` 列出缺失 base ID。Existing section 和其他 Agent 的有效 preset section 仍可使用。请明确选择模型或要求分发方更新 release；manager 不会部分使用、修复或替换不可用 section。Preset notice 只是可编辑推荐，不证明模型支持 Claude 1M context。

Manager 的构建过滤目录是可用性边界。默认构建策略会有意排除包含 ASCII `/` 的有效 ID；引用这些 ID 的 existing 和 preset section 会报告为不可用，选择这些 ID 的导入配置会以 `MODEL_CONFIG_INVALID` 失败。请使用当前 manager 显示的模型，或要求分发方提供使用 `SIMPLIFY=False` 构建的 release；该策略不能作为运行时偏好更改。全角斜杠和反斜杠不会触发过滤，proxy 路由支持保持不变。

| Code | 处理方式 |
|---|---|
| `MODEL_AUTH_FAILED` | 重新输入 API key；目录 endpoint 返回了 401 或 403。 |
| `MODEL_DISCOVERY_FAILED` | 检查可信本地 router、网络和上游服务后重试。Redirect 和非认证 HTTP 失败使用此 code。 |
| `MODEL_RESPONSE_INVALID` | 报告上游服务契约失败；成功响应 malformed、超限，或不是标准 `data[].id` JSON。完整响应会在过滤前校验，因此即使 malformed ID 原本会被过滤，仍返回此错误。 |
| `MODEL_CATALOG_EMPTY` | 响应中没有被当前 manager 保留的有效 ID。确认账户/key 可见性；如果全部可见 ID 都含 ASCII `/`，请使用 `SIMPLIFY=False` 构建的 release，或要求服务提供适合的 ID，然后重新发现。写入时刷新出现同一错误表示写入尚未开始。 |
| `MODEL_CATALOG_STALE` | 重新发现模型。Router 地址、deployment、protocol、owner 或 token trust state 已变化。 |
| `MODEL_CONFIG_INVALID` | 按报告的 JSON Pointer 修正规范 model config。导入内容选择过滤目录之外的 ID 时仍无效。不要在 `extra`/`options` 中放入凭据、URL、provider/header 字段或任意 Agent 配置。 |
| `MODEL_NOT_AVAILABLE` | 写入时刷新发现所选模型已从过滤目录消失。重新发现并明确选择；manager 不会自动替代。如果刷新后没有保留任何 ID，则改为 `MODEL_CATALOG_EMPTY`。 |
| `MANAGED_CONFIG_DRIFT` | 生成新预览，只检查列出的托管 namespace，然后明确批准覆盖或取消。 |
| `MODEL_STATE_INVALID` | 保留 Agent 备份，并先解决 transaction journal。仅在审查后整体移走无效 `agent-transactions` 目录；不要只替换 signing key 或 sidecar。 |
| `AGENT_OPERATION_BUSY` | 等待另一个桌面/CLI Agent 操作结束后重试。不要删除 lock 或 transaction state。 |
| `CODEX_AUTH_UNSUPPORTED` | 重试前解决 forced ChatGPT login、managed policy 或不兼容 credential-store policy。Manager 不会降低 policy，也不会删除 OS keyring 凭据。 |

检测中的 `configured=true` 不是授权结果，只表示本地托管结构完整。使用模型发现检查当前 key visibility。目录只能手工刷新：重新进入 Agent 配置并提供 key。详见 [Agent 模型配置](AGENT_MODELS.md)。

对于 Claude，规范 `context` 只接受精确 `"1m"`；`model` 中必须填写已认证 base ID，绝不能使用以 `[1m]` 结尾的 ID。Manager 只在渲染 Claude settings 时追加该 suffix，不会推断能力。如果 Claude 或上游在运行时拒绝 1M，请选择 Standard 或其他经过显式验证的选择并写入新预览；系统不会自动 fallback 或重写配置。

Fable 是可选的。启用时，其显式模型必须仍在认证目录中；Fable 模型不可用会使整个 Claude section 不可用，而不是只删除 Fable。如果已有手工 `ANTHROPIC_DEFAULT_FABLE_MODEL` 或 `ANTHROPIC_DEFAULT_FABLE_MODEL_NAME` 引发 collision，请检查预览，并且只在 manager 应替换该精确值时批准认领所有权。禁用 Fable 会保留从未取得所有权的手工 key，只删除先前 sidecar 能证明由 manager 所有的 stale 路径。Fable alias 需要 Claude Code 2.1.170 或更高版本。该要求与数值 context override 兼容性相互独立：未知 custom model 名称的直接数值 override 需要 Claude Code 2.1.193 或更高版本，更早版本可能忽略它。

## 写入或回滚失败

Agent merge/rebuild 写入和单 Agent cleanup 写入都是事务性的：

- `BACKUP_FAILED` 发生在替换前，不会修改任何目标，已创建的备份产物已清理；修正底层文件/目录问题后仍可写入。如果无法证明清理完成，结果会改为 `ROLLBACK_FAILED`。
- `WRITE_FAILED` 且成功 rollback 表示每个已修改目标和 manager sidecar 都已恢复。诊断备份和原始备份会保留以供检查。
- `ROLLBACK_FAILED` 表示无法证明 rollback 或启动时事务恢复完成。在未解决恢复问题前，后续 Agent 写入和重建资格都会禁用；重启不能绕过该状态。

调查期间不要删除备份或 manager 事务状态。记录成功结果显示的修改、备份和 rollback-backup 路径；失败的桌面操作即使留下本地诊断产物，也可能只显示错误。退出拥有这些文件的 Agent，然后联系维护者。备份可能含旧 API key，不能未经脱敏直接附上。绝不能强制再次写入、只移除 Codex 文件对中的一部分，也不能替换 signing key/sidecar 来绕过未解决恢复。

## 登录启动或卸载准备失败

设置变更只作用于当前用户，不应要求提权。如果**准备卸载**无法确认登录启动已禁用，应用会保持打开，此时不能继续删除。

macOS/Linux 上请重试**准备卸载**，确认应用退出后再删除。Windows 上应使用生产安装器的卸载器，由它负责删除当前用户注册。卸载不会删除 Agent 文件、备份、日志或状态。
