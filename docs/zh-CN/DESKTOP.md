# 桌面应用

[English](../DESKTOP.md)

Tauri 桌面应用是固定服务 router 的当前用户控制面板，并带有本地「对话生图」工作台。manager 与 router 都运行在桌面进程内部：router 由独立、受监督的运行时线程监听本安装配置的回环地址（出厂默认 `127.0.0.1:19099`），manager 控制面响应 management protocol v4 方法。工作台是独立数据面：Rust 经不可重拨的 HTTP/1.1 连接访问该 loopback router，聊天与生图不走 manager protocol v4。应用不会启动 `mtls-router` 或 `mtls-router-manager` 子进程，不会向 `PATH` 安装任何内容，也不提供证书、上游或组件替换控件。

> **认证代际。** 本开发分支使用固定 gateway 的 GitCode 组织原生会话与原模型 API key；已发布个人 mTLS 版本保留 relay/enroll 通道。真实 OAuth、平台包与生产迁移仍待验收。登录、升级、退出与恢复见[应用层认证](APPLICATION-AUTH.md)。
>
> **历史 Go CLI 停止维护。** Go router/manager、`setup.sh` / `setup.ps1` 及其 systemd/Docker/NSSM 包装冻结在 v0.4.1 和更早 tag；独立的 [Rust Linux CLI](LINUX-CLI.md)有两个精确架构归档、不使用桌面 updater。桌面不会启动 CLI，复用与旧代迁移必须经过文档规定的身份和所有权校验。

> 当前仓库中的 release workflow 会构建五个原生桌面包：Windows x86_64 NSIS 安装器、macOS Intel/Apple Silicon DMG，以及 Linux x86_64/arm64 AppImage。CI 抽检未签名的 Windows x86_64 与 Linux arm64 包。每个 package job 都在匹配的目标 runner 上执行检查和只覆盖初始化的启动 smoke test。Release 签名取决于平台凭据，macOS notarization/stapling 还需要完整的 Apple notarization 凭据；每个目标的状态文件会记录结果。包检查不会安装或正常启动应用，因此仍需单独提供目标 runner 上成功启动的证据。详见[构建与发布](BUILD.md)。

## 安装

从可信的内部分发渠道获取与操作系统及 CPU 架构匹配的包。包内只有一个内嵌了 router 与 manager 的桌面可执行文件，没有可以移出、替换或单独运行的组件。

- Windows：运行当前用户 x86_64 安装器。应用设计不要求管理员提权。
- macOS：打开与 Intel 或 Apple Silicon 匹配的 DMG，然后把 `CodeasierRouter.app` 拖到 Applications 快捷方式上。
- Linux：给与 x86_64 或 arm64 匹配的 AppImage 添加执行权限，再以当前用户启动。

如果操作系统提示包未签名、未 notarize、已损坏或发布者未知，请停止安装并向分发方核实 release 状态。不要只根据包文件名绕过平台安全检查。

Release asset 集包含覆盖全部已发布包的 `SHA256SUMS`，以及每个桌面包对应的 `signing-status-<os>-<arch>.txt` 文件。GitHub asset 另外提供 digest。它们证明记录的 checksum 和签名/notarization 结果，不证明安装或启动成功。还必须取得[包验证](BUILD.md#包验证)要求的独立目标平台启动证据。

## 首次启动

应用首次启动时会：

1. 在进程内启动内嵌 manager，并校验其目标平台、版本、deployment ID 和 management protocol 与桌面构建一致。
2. 检查已配置的回环监听（出厂默认 `127.0.0.1:19099`）。
3. 仅在 OS 身份、deployment、协议与认证代际一致时复用可信 CLI；对关联历史桌面 router 在完整身份校验后一次性迁移；端口空闲时启动内嵌 router。同为 v4 的 mTLS CLI 不兼容会话版。
4. 打开 Router 页面，分别检查进程可用性、上游和会话健康。门控时选择「连接 GitCode 账号」，点击「复制授权码」，在浏览器中粘贴并登录 GitCode，核对账号、组织和设备后批准；未登录仍可使用「更新与诊断」。
5. 默认启用当前用户登录时启动。无需管理员权限即可立即在设置中关闭。可从顶栏或设置页选择暖沙、浅色、深色主题。两个入口同步生效，选择只保存在本机，不会发给 manager。

首次启动绝不会修改 Claude Code、opencode 或 Codex 文件。第二次启动应用只会激活现有窗口，不会再启动一组 manager/router。

登录启动注册失败不会阻断手动启动或 router 使用。设置页面会显示可恢复的自启动诊断，成功设置该选项后清除诊断。Windows 刷新已启用注册时直接更新，不会先删除注册。

如果内嵌 manager 无法通过校验，或安装元数据无法读取，启动会安全失败并提示需要重新安装。应用绝不会单独下载或替换某个组件；请从可信来源重新安装完整桌面包，或在已安装应用仍能执行更新时使用有效的桌面整包更新。

## 在线更新

Stable 桌面 release 在 Windows x86_64、macOS Intel/Apple Silicon 和 Linux x86_64/arm64 上支持整包在线更新。更新会替换完整的桌面应用，其中已包含内嵌的 manager 和 router。该能力仅属于桌面应用；已冻结的 CLI 二进制与安装脚本没有更新器。

应用每次启动会静默检查一次 `https://release.codeasier.top/latest.json`；检查失败不会阻断启动。设置页面会显示当前和最新桌面版本，以及手动**检查更新**。它旁边的**历史更新**用悬浮窗展示本构建带入的各已发布版本说明，正文按 Markdown 渲染。GitHub 标志打开 `https://github.com/codeasier/mtls-router/releases`。确认对话框会在开始下载前，按当前界面语言再展示一次可用更新的日志。Stable feed 的 `notes` 来自[更新日志](CHANGELOG.md)中对应版本的章节，先简体中文、后 English；`pub_date` 是该章节日期的午夜 UTC。构建里还没有的更新版本，会用 feed 中的说明补在历史列表最上方。feed 没有说明时仍可安装，设置页会标明无法在这里核对改动。由于 manager 与 router 已编译进桌面二进制，设置页面只列出一个应用版本；只有在复用历史 CLI 安装的兼容外部 router 时才会单独列出其版本。应用只接受更高版本的 stable SemVer release；不会提供 prerelease 或含 build metadata 的版本，validation/非 stable 构建也不会发布到桌面更新 channel。

应用绝不会在未经确认时下载或安装更新。你确认界面显示的 stable 版本后，应用才会下载平台包、报告进度、校验强制的 Tauri updater 签名、停止经过验证的桌面所属 router 或关联的历史桌面 router、安装完整包并重启应用。已锁存且 `owner=desktop` 的 `start_failed` 不阻断整包替换：更新替换的是桌面进程，不要求 router 先处于可监听状态。若关联的历史 router 无法通过完整进程身份停止，或关联状态仍为 stale、unknown 或无法验证，更新会被拒绝。兼容的外部 router 不会被停止。如果停止桌面端所属 router 后安装失败，应用会尝试重新启动该 router。应用日志会在这次尝试之前记下安装失败。Windows 上的记录会标明失败步骤（`format`、`temp_dir`、`restrict_dir`、`create_file`、`restrict_file`、`write`、`sync` 或 `launch`）。文件或目录失败在操作系统给出数值时包含 `os_error`。`launch` 失败包含 `result`，即 `ShellExecuteW` 在其自身 0–32 失败范围内的返回码；返回值超出该范围时记为 `out_of_range`。其他平台的步骤记为 `plugin`。`update.restore` 是单独事件，只有 router 启动调用返回成功时才算成功。日志不保存原始错误文本，也不保存临时安装包路径。下载或安装失败时，设置页会展示稳定命令错误码。恢复本身失败时，返回的安装错误仍是 `UPDATE_INSTALL_FAILED`。

Windows 应用会先检查经过签名验证的 NSIS 安装器是否成功启动，再退出。启动被拒时应用保持打开，并尝试恢复为更新而停止的 router。安装器启动后，安装与成功重启由 NSIS 负责；已退出的应用无法恢复该进程外阶段的失败。此时请重新打开已安装应用，必要时从可信 release 渠道重新安装完整包。更新不会请求提权。

各平台在线安装均要求受支持的安装位置和文件系统布局。如果 updater 无法替换已安装包，请退出应用，再从可信 release 渠道手工安装完整新包。仍在运行 v0.5.3 的桌面使用的是旧更新器。它在准备安装器时失败，就无法把自己换成会记录失败步骤的构建，失败仍只表现为没有 phase 的 `UPDATE_INSTALL_FAILED`。请从托盘退出，让进程结束，再把当前 stable Windows 安装包覆盖安装到原目录。在从 v0.5.3 更新到 v0.6.0 失败的那台机器上没有执行过这次手工覆盖，因此该恢复步骤仍未实测。之后的在线更新验收需要从已经包含这套记录的构建开始。

## Router 所有权和状态

Router 页面会区分本地进程和上游健康。运行中的进程可能处于健康、当前降级、尚在等待当前结果，或健康结果已超过 30 秒的 stale 状态。当前 unknown 检查会标成等待结果。过期健康（含过期的 unknown 检查）会标成结果已过期，而不是当前上游失败。这两种情况下进程读数仍用进程标签（如运行中 / 外部托管）。manager 明确上报的 degraded 状态即使健康时间戳也已过期，仍保留“上游不可用”文案。先前桌面会话或旧协议世代留下的仍在运行的 router 会显示为关联的历史进程。当前桌面可以在不停止进程的情况下接管兼容世代；不兼容世代只有在用户明确执行“启动”、且 router 与前一 manager 的完整身份均通过校验后，才会停止并重建。普通 manager 传输恢复绝不会触发该迁移。
Rust 桌面运行时是 `installation.json` 的唯一所有者。稳定 installation ID 用于建立当前安装谱系；会话运行时 package generation 为 `3`（进程内个人 mTLS 为 `2`、sidecar 时代为 `1`）。旧 router 属于迁移候选，不能因同为 v4 就视为兼容。旧版本写入的 sidecar 哈希会被读取后清除；它们从未授权 protocol 1 或 protocol 3 迁移，迁移授权仍仅依赖受支持的协议谱系以及完整的 router 与前一 manager 进程身份。每个代际的迁移尝试都会在 `legacy-migration.json` 中记录一次，因此重试或重新启动绝不会向同一历史 router 发送第二次终止信号。

- **桌面托管 router：**应用在自身进程内的独立运行时线程上监督内嵌 router，并在 router 运行期间把自身进程身份记录到 `desktop-state.json`。停止和退出只会停止这个受监督的 router；其他进程记录的 router 绝不会在已验证的迁移路径之外被发信号。
- **外部 router：**CLI 进程记录的 OS 身份、`deployment_id`、管理协议和 `gitcode_oauth/1` 能力均匹配时才能复用；不能只根据手工进程的 `/version` 响应结构授信。不兼容或未知占用者拿不到 API key，也不会被自动停止。
- **保留端口监听覆盖：**当启动失败为 `listen_failed` / `listen_refusal=access_denied` 且已配置回环地址没有占用者时，Router 页提供显式的 `127.0.0.1:<port>` 覆盖（`1–65535`）。应用绝不会自行选端口。写入 `{data_dir}/listen-override.json` 后，该地址成为本安装下次启动的唯一监听，不会先试 `19099`。重置则回到 `127.0.0.1:19099`。拒绝局域网、`0.0.0.0`、`localhost` 和 `[::1]`。覆盖后仍指向旧 URL 的 Agent 文件视为 drift，需要重新预览并写入。发现、占用恢复和 CLI 复用只看已配置监听；之后绑到 `127.0.0.1:19099` 的进程在重置前不可见。若 `listen-override.json` 损坏或不兼容，启动会 fail closed，Router 页可删除该文件并重启；见[故障排除](TROUBLESHOOTING.md)。
- **未知端口占用者：**应用绝不会自动终止它，也不会切换到其他端口。Protocol v4 检查会返回结构化恢复 action 和稳定 reason：符合条件的目标为 `force_terminate`，service、权限不足或其他用户为 `manual_stop_required`，生命周期已知的受保护进程或身份不可用为 `unavailable`。`insufficient_privilege` 也涵盖 Windows PPL 等操作系统保护拒绝终止访问的情况；访问被拒绝并不能可靠识别 PPL。`protected_process` 仍只用于应用生命周期已知的受保护目标。只有 `force_terminate` 包含短时、一次性确认 token。默认要求完整身份：只有 manager 验证当前用户所有权、进程名称、PID、启动标识、完整可执行文件路径和 listener 身份后，Router 页面才会提供**强制终止占用进程**。确认对话框会显示已验证详情，并警告终止会立即执行且可能导致未保存数据丢失。
- **Windows 仅 PID 例外：**如果进程 SID 可读且与桌面用户不同，Windows 会以 `different_user` 拒绝，绝不会把该已知身份降级为仅 PID。SID 或完整进程身份无法读取时可以考虑仅 PID，但前提是 TCP4 owner table 为精确的已配置 `127.0.0.1:<port>` listener 找到唯一 PID、已排除受保护生命周期目标，并且无副作用的 `PROCESS_TERMINATE` 权限预检成功。面板只显示 PID，并警告身份、所有者、启动时间和可执行文件仍未验证。终止前一刻，manager 会重复精确 owner 和保护检查并重新取得终止权限；listener 消失、变化、重复、wildcard、格式错误、不明确或此时无权访问都会被拒绝且不发送信号。无法读取的生命周期状态和 PID 重用仍是残余风险。应用绝不请求提权。
- **受 supervisor 管理或被阻断的占用者：**可靠识别的 Windows Service 或 Linux systemd 用户/系统 service 绝不会被强制终止。页面会显示有界且经过验证的 service/unit 标识，以及 `services.msc` / `sc.exe stop`、`systemctl --user stop` 或 `sudo systemctl stop` 固定示例。复制的 Windows `sc.exe` 命令经过安全引用，但仅适用于管理员 **PowerShell** 会话，不是 `cmd.exe` 命令。所有示例都只供人工参考：应用既不执行命令，也不请求 administrator/root 权限。权限不足和其他用户进程同样必须在正确身份或权限上下文中人工处理；不要提升桌面应用权限。macOS manager 不猜测 launchd label，因此经过验证的普通同用户进程仍可能允许强制终止；随后重新占用时只提供通用活动监视器/`launchctl` 引导。
- **终止与观察：**在完整身份模式下，manager 成功证明已确认的进程身份变为不存在且端口曾被观察到释放。在 Windows 仅 PID 模式下，成功只证明终止请求成功，并且原 listener PID 已从该精确端口消失；它不独立证明进程已完全结束。两种模式都不启动 router，也不承诺持续释放。桌面端随后在约 10 秒内定期采样状态。**端口保持释放**表示采样检查发现端口已释放且未检测到重新占用；采样发现新占用者时会显示**服务或守护程序重新占用端口**并触发新检查。两次检查之间的重新占用可能无法检测。主动启动 router 会取消观察，避免把桌面自有 router 误报为重新占用。
- **人工恢复与错误：**如果恢复不可用、你不接受引导或终止失败，请使用操作系统工具识别并停止或重新配置 listener，然后重试。确认阶段权限丢失、终止请求失败和未能及时证明端口释放会分别报告 `OCCUPANT_PERMISSION_DENIED`、`OCCUPANT_TERMINATION_FAILED` 和 `PORT_RELEASE_TIMEOUT`；这些错误都不表示向替代进程发送过信号。
- **陈旧状态：**PID 或可执行文件不匹配会报告 stale，且不会发送信号。若能证明记录的 PID 已被复用（OS 返回完整活进程身份且启动标识明确不同），并且已配置监听端口空闲，则会删除残留的 `desktop-state.json`，以便新的 router 绑定。不可读、不完整或仍关联的记录继续 fail closed；人工清理前先核实进程和状态。
- **降级或陈旧健康：**router 进程可能仍接受本地连接。当前检查失败显示为降级 / 上游不可用；当前 unknown 检查显示为等待结果；超过 30 秒的结果显示为 stale / 已过期。请重试健康检查并查看日志；不要把 stale 或尚未返回的健康结果当作健康，也不要把当前上游失败写成仅仅过期。

桌面端管理的每次启动都会分别写入应用数据目录下的 `mtls-router-logs/YYYY-MM-DD/HH-MM-SS.log`。日志页面跟随当前或最近一次启动；**打开日志位置**则可用于人工查看按会话分组的历史记录。

应用事件另写在 `mtls-router-logs/app.log`（JSON Lines）。单文件达到 5 MiB 后轮转到 `app.log.1` 和 `app.log.2`。内容覆盖启动、退出、更新检查与安装失败、router 启动和停止、设置变更，以及失败的桌面命令。字段是闭集（`ts`、`level`、`event`、`component`、`code`、`stage`，以及很小的 `detail` 白名单）。文件不含 API key、token、私钥、证书、请求或响应体、文件内容，也不会自动上传。日志页可以按 component 和 level 过滤这些事件。在**打开日志位置**打开的目录中删除 `app.log`、`app.log.1` 和 `app.log.2` 即可清理。

每次 poll 时，桌面端会用当前内存中的诊断快照覆盖写入 `{data_dir}/last-diagnostics.json`。已锁存的 `start_failed` 会把脱敏后的 `last_error` 写成封闭 `stage`/`code` 以及可选 `os_error`/`listen_refusal`；成功解析的 `desktop-state.json` 只可附加 PID、启动标识和可执行文件 basename。Router 与日志页可不经 manager 复制该快照。**导出支持包**会写入用户选定的 zip，内含 `last-diagnostics.json` 以及 `mtls-router-logs/` 下的全部文件（含 router 会话日志和 `app.log`）；不包含凭据、Agent 配置或备份。原始会话日志仅供维护者使用。对应 Tauri 命令为 `diagnostics_snapshot` 与 `export_support_bundle`。

恢复步骤见[故障排查](TROUBLESHOOTING.md)。

## 托盘、关闭和退出

关闭主窗口只会把它隐藏到系统托盘，不会改变 router。在 macOS 上应用还会取消激活，让先前前台应用重新获得焦点；通过托盘图标或再次启动可重新激活并聚焦窗口。可以通过托盘图标打开窗口、启动或停止符合条件的 router、打开日志或退出。

退出与关闭窗口不同。退出会停止经过验证且由桌面应用所有的 router，然后退出应用。它绝不会停止兼容的外部 router 或无法验证的进程。未知占用者不能使用常规停止操作，托盘也不提供强制终止操作；只能在 Router 页面显式确认后终止占用进程。登录时启动会在下次用户登录后启动桌面应用，并执行同样的发现和所有权规则；它绝不会终止占用者，也不会盲目启动第二个 router。关闭标题栏仍然只隐藏窗口，并保留内存中的 Agent 草稿。在应用内离开 Agent 面板或通过任何可拦截路径真正退出时，未保存草稿都需要先确认放弃；preview、write 和写后 reload 执行期间不能离开。

## 配置 Agent

Agent 向导第 2 步始终以独立卡片展示 Claude Code、OpenCode、Codex 和 dsh。每张卡片只显示配置文件是否存在、是否可写、是否有效、是否已配置以及恢复资格，并提供独立的清理入口。检测只返回元数据，绝不返回已保存的 API key 明文，也不在 `PATH` 中查找或依赖 Agent CLI 命令。检测遵循 `CLAUDE_CONFIG_DIR`、`OPENCODE_CONFIG`、`CODEX_HOME` 和 `DSH_HOME`。

只要目标路径可写，每个受支持 Agent 都始终可以进入配置管理。每张卡片只会为对应的一个 Agent 打开持续面板；写入成功后编辑器仍然可用，可以反复维护配置。桌面端不会安装、启动或调用 Agent CLI，也不会在同一面板中选择或批量处理多个 Agent。

当 `agent.detect` 确认该 Agent 存在有效的 last-applied sidecar 条目且 Agent 写入可用时，卡片还会提供**清理 CodeasierRouter 配置**。清理按单个 Agent 执行，不是批量操作；它不使用 router、模型目录、model flow 或全局 API key。所有权缺失、无效或因未解决事务恢复而受阻时，自动清理会安全失败，不会根据配置外观猜测所有权；应保留文件和备份，并且只在解决事务状态后手工处理托管字段。

清理会先显示无 key 审阅，其中包含精确托管路径名称、文件 `replace` 或 `delete` 影响、计划备份及其敏感性，以及 last-applied sidecar 变化。它只删除由 sidecar 和当前结构共同证明的所有权：Claude 的托管 `env.*` key；OpenCode 的 `provider.cRouter`、各协议块 `provider.cRouter<Route>`、旧版 `provider.mtls-router`，以及在该根字段受管且当前值仍是受管 `<provider>/<model>` 引用时的根 `model`；Codex 的 `model_providers.cRouter` 与旧版 `model_providers.mtls-router`、必需托管 model/auth-store 根字段、仅由已保存 Codex model config 表明曾生成的可选根字段，以及 `auth.json` 中的 `auth_mode` 和 `OPENAI_API_KEY`。其他 provider、设置和认证 metadata 会保留。Codex OS keyring 凭据不会删除，先前配置写入时被替换的 auth 字段也不会重建。

即使只改变了无关字段，整文件 revision 漂移也需要单独确认。已记录但已经不存在的 Agent 目标会视为已清理并要求该确认；不会为它创建备份或执行修改，其他目标和 sidecar 仍会继续纳入事务。其他目标读取错误仍会 fail closed。已签名 cleanup preview 会在写入前和 journal 前重新校验；已缺失目标还会在每次修改前，以及 sidecar 变更后、commit 前立即再次校验。目标重新出现时返回 `PREVIEW_STALE`，回滚先前变更并保留 sidecar 所有权。修改前，每个受影响的现有 Agent 目标和 manager sidecar 都会创建并验证私有备份，然后在同一个 journal 事务中变更，sidecar 始终最后处理。所有 Agent 文件备份都标记为敏感，因为保留的用户字段可能含凭据；manager sidecar 备份不敏感。现存文件的语义根已经为空，或删除托管字段后变空时，都会先备份再删除；否则会用保留后的内容替换。移除最后一个 Agent 条目时会删除最终 sidecar。操作失败或中断时，rollback 和启动恢复会一起恢复 Agent 文件与 sidecar。

清理会删除所选 Agent 文件中的托管认证字段，但绝不会删除桌面 `credentials.json` 中的全局 key，也不会删除任何历史 `*.bak-*` / `*.rollback-*` 文件。新生成的清理备份在成功后同样保留，并可能含 API key 或其他凭据。应把它们作为敏感恢复产物保护和审查；确认不再需要后再单独删除。

正常**合并**会保留受支持的无关配置。**备份并重建**是独立的破坏性恢复操作，只会为符合条件的语法无效文件显示。它会用纯托管输出替换完整的已批准 Agent 文件集；无关设置、注释、格式以及有效伴随文件中的元数据都会丢失。备份可能包含 API key。继续前必须确认这些损失并保护每个备份。

Agent 配置采用模型优先的单页向导（选模型 → 选 Agent → 配置 → 预览 → 写入 → 结果）：

1. 进入向导即执行 `agent.detect` 并只读取凭据摘要；存在 key 时为全部四个 Agent 调用一次 `agent.models`，得到共享模型目录、目录详情与基线比对。没有 key、认证失败或目录不可用时，向导只展示安全检测 metadata 与恢复入口，不暴露字段级配置；这是因为 render 与 preview 都需要由已认证 `agent.models` discovery 签发的 catalog token。Webview 绝不会收到 key。
2. 选模型：在目录中多选模型，并指定 Codex 与 OpenCode 使用的**主模型**；Claude 单独选择默认模型，规则见下文。所选模型还会进入 OpenCode `models` 与 dsh route。每个模型展示目录给出的上下文窗口、输出上限、输入模态、推理与工具能力；目录未提供的项标注「未知」，绝不臆造默认值。
   表头复选框只影响当前筛选结果。「清空选择」会移除全部已选模型，包括被筛选隐藏的模型。预览时按 Agent 筛选只改变显示内容，确认区会列出本次写入的全部 Agent。
3. 选 Agent：勾选要应用所选模型的目标，可多选。清理仍是独立入口，不参与写入事务。目标是否可写、是否具备恢复资格由检测决定。
4. 配置：每个已选 Agent 只暴露其原生字段——Claude 的角色继承与 context/max output、OpenCode 的默认模型与逐模型高级字段、Codex 的选项，以及 dsh 的 profile 多选、引用名与模型。能力字段由目录推导，但**只填未定义字段**：已填写的值视为用户覆盖，目录刷新或主模型变化都不会回退它；每个字段标注「目录推导 / 手动填写 / 目录未提供」。dsh 的 route、协议与 base URL 由每个模型在目录中建议的协议派生，route key 不再手动输入。

   Claude 要求 `accepted_protocols` 明确包含 `anthropic-messages`（含协议转换）。仅当该字段缺失时，才按 `protocols` 判断原生支持；空数组或格式错误均不放行。合格模型按 `capability_score` 降序排序（同分按选择顺序）。默认模型和 FABLE 使用最高分，OPUS、SONNET、HAIKU 依次使用后续模型；不足时复用最低档的合格模型。已有或手动编辑的角色以及显式关闭的 FABLE 会保留。FABLE 要求 Claude Code 2.1.170 或更高版本。协议合格但评分未知时，须将该模型排除出 Claude 排序或手动分配给角色；协议未知或不合格时不能分配。没有合格模型时，可修改选择、刷新目录，或移除 Claude 后继续配置其他 Agent。这些字段依赖上游 9router 目录；缺失时保持未知。目标集合变化会按所选 Agent 重新绑定 discovery flow；新 flow 中不存在的模型会从选择中移除并提示。
   Claude 角色详情仅在其标签页展示。部分模型缺少评分时，仍用有评分的合格模型预填新角色。没有可排名的模型时，新角色留空，需手动选择模型或开启继承。
5. 生成一次覆盖全部所选 Agent 的结构化预览，审查脱敏片段以及每个创建、替换、保留、迁移、漂移批准、状态与备份操作；预览必须精确属于所选 Agent 集合，跨 Agent 的片段、文件、漂移或碰撞都会让写入 fail-closed。
6. 批准并写入：一次 `agent.write` 事务覆盖全部所选 Agent。托管漂移与 Codex 认证变更仍需显式批准；rebuild 需要单独的破坏性确认，并且必须与预览精确一致。写入前 Rust 会重新加载已保存的全局 key，manager 会刷新目录。成功后同页显示结果，并重新读取磁盘状态作为新的基线；结果可以关闭，无需离开向导。

要用当前排序替换已有或手动选择的 Claude 角色，请在配置步骤选择**按能力分重新分配 Claude 角色**。已关闭的 FABLE 保持关闭，其他 Agent 不受影响；之后更改所选模型时，自动角色会跟随更新。须先排除评分未知的合格模型，并处理未完成的文本草稿。写入前仍需审阅预览。

Claude 预览绑定所选模型及其可信协议与评分快照。写入时目录变化或无法验证会拒绝写入，须刷新并重新审阅预览；manager 不信任 webview 自报的协议或评分。

可编辑面板打开期间，原生窗口 focus 事件最多每 15 秒检查一次外部文件变化。手动刷新可以绕过该间隔，但所有刷新始终保持 single-flight。Clean 草稿会采用最新配置；未保存草稿绝不会被覆盖：外部状态未变时保留草稿，发生变化时必须选择保留草稿或加载磁盘状态，目标变为不兼容或不可写时则阻止编辑，直到在 active flow 仍有效时导出、放弃草稿或安全恢复。刷新不轮询，也绝不会写 Agent 文件。

导入与导出是所选 Agent 集合的无 key 规范 JSON 操作，但都要求有效 active model flow。导入会替换当前草稿并使已有 preview 失效；导出不改变草稿、preview 或 approval 状态。存在冲突时必须先解决冲突才能导入。如果 stale/expired flow 无法重新发现，内存草稿仍然可见，但在恢复有效 flow 前不能执行受 catalog 校验的导出。

重建资格要求至少一个文件语法无效，并且完整托管文件集没有其他 blocker。结构有效但不受支持、文件不可读或超限、非普通文件、链接、路径不可写、父目录不可用、存在待恢复事务或禁用写入时，都不符合条件。语法有效和 parser 兼容性问题必须修复，不能重建。重建只应用于打开当前工作流的 Agent；不存在自动恢复、解析绕过、全局强制覆盖，也不会在 merge 失败后 fallback 到 rebuild。

Rebuild 输出有意只包含托管内容：Claude `settings.json` 只包含托管 `env`；opencode strict JSON 只包含根 `model` 与受管 `provider.cRouter*` 块（按目录建议协议每种一个）；Codex `config.toml` 只包含托管 model/provider 设置，`auth.json` 只包含 `auth_mode` 和 `OPENAI_API_KEY`。精确输出和资格契约见 [Agent 模型配置](AGENT_MODELS.md#破坏性重建恢复)。

写入前，manager 会再次确认文件仍与已批准的 revision 一致。`PREVIEW_STALE` 表示目标已变化；此时不会开始写入，必须重新预览。替换现有文件前会创建备份。桌面端一次事务提交所选的全部 Agent，并保留每个 Agent 完整文件集的事务安全：失败时会回滚本事务已经修改的文件，但保留诊断备份。如果无法证明回滚成功，后续写入会安全失败。

备份保留在原配置旁边，可能包含旧 API key。它们属于敏感恢复产物，应当像原 Agent 文件一样保护、保留或删除。预览只显示计划的 sibling 备份 pattern；创建并逐字节验证备份后，成功结果才显示实际路径。两者都绝不会显示备份内容，失败操作可能只显示错误。存在事务 journal 或未解决恢复时绝不能手工还原；应联系维护者，因为修改目标会导致恢复无法证明其身份。恢复问题解决后，应停止拥有文件的 Agent，保留当前文件，验证原路径及父目录仍是预期当前用户所有且不是链接，再通过同目录私有临时文件加原子替换恢复。对于 Codex，只恢复事务前存在的文件；只有已审查操作能证明伴随文件之前不存在时，才能删除该事务新建的文件，否则应联系维护者。

检测中的 `configured` 仅表示本地托管字段结构完整且内部一致，不证明所选模型当前已获授权。进入面板、手动刷新和节流后的原生 focus 刷新都会使用已保存的全局 key 获取新目录；系统不会轮询或在后台重写 Agent 文件。目录/认证/校验失败、模型消失、未批准漂移或所有权状态无效都会安全失败，不使用静态/cache fallback，也不会部分写入。服务契约、规范 schema、省略、迁移与所有权规则见 [Agent 模型配置](AGENT_MODELS.md)。

对于 Claude，规范配置会分别存储认证 base model ID 和可选精确字段 `context: "1m"`。启用 Fable 会渲染 `ANTHROPIC_DEFAULT_FABLE_MODEL` 及可选的 `ANTHROPIC_DEFAULT_FABLE_MODEL_NAME`；省略 Fable 时不会渲染或认领这两个 key。启用 Fable 要认领已有未托管值时，预览会显示 collision；禁用时只删除能证明之前由 manager 所有的 stale 路径，并保留从未取得所有权的手工 key。Manager 只在渲染 Claude 模型环境变量时追加 `[1m]`；它不会推断 1M 支持，也不会写入 `CLAUDE_CODE_DISABLE_1M_CONTEXT`。运行时拒绝不会触发 fallback 或重写。Fable alias 要求 Claude Code 2.1.170 或更高版本。与此独立，数值 custom-model context override 从 Claude Code 2.1.193 起可直接作用于未知模型名称；更早版本可能忽略它。Preset discovery 本身不会写 Agent 文件或 manager 事务状态，preset 数据在桌面 flow 中只作为不含 key 的模型状态保存。

每个显式 Claude 模型在目录上下文窗口严格大于 1,000,000 时默认选择 **1M**，否则默认选择标准模式；可以手动修改，继承角色使用主模型模式。任一 1M 选择都与全局数字 Claude 上下文窗口冲突：向导会省略目录推导的数字值，已有或手动覆盖的数字值则保留，由用户处理冲突。目录窗口大小不保证运行时支持 1M。

配置步骤可用 Agent 按钮切换所选 Agent。Claude 将主模型与 Token 预算和角色分配分别展示，模型兼容性与评分可在上方展开。切换分区会保留未完成的文本草稿及其校验状态。

### dsh

dsh 是第四个 Agent 目标，完全由进程内 Rust manager 管理。它的 route 配置不会进入共享 v1 model 文档、冻结的 Go 实现、`modelcatalog::parse()`、sidecar schema 或协议版本 `4`；只有 additive 的可选 `dsh` 字段随 `agent.config` 与 `agent.write` 传输。它只能通过桌面的进程内 manager 使用。

检测会报告 harness home（`DSH_HOME`，默认 `~/.dsh`）、每个已安装 profile（包含 `package.json` 的 `profiles/<name>`）、harness 凭据文档，以及 home patch 是否定义了 `llm-pi-ai` 配置。不含 `package.json` 的目录不算 profile。

按目录建议协议派生的每条受管 route 都会写入每个**被选中** profile 的 `cordis.patch.yml`，作为既有 `llm-pi-ai` entry 内的 `config.providers.<route key>` 条目，并在 `$DSH_HOME/.credentials.yaml` 中写入一个引用。未选中的 profile、其他 route、其他 entry、注释、`records` 与其他引用都逐字节保持不变。dsh 没有 rebuild 路径，也不提供 v1 导入/导出。

- route key：由协议派生——`openai-completions` 使用 `cRouterChat`、`openai-responses` 使用 `cRouterResp`、`anthropic-messages` 使用 `cRouterMsg`、`google-generative-ai` 使用 `cRouterGemini`——且不得与已安装的 pi-ai catalog provider id 冲突。旧写入（包括 `codeasier-router`）的 route key 会在同一写入中迁移。
- 凭据引用名：POSIX 标识符，最长 64 字节。
- 协议：按每个模型在目录中建议的协议派生：`openai-completions`、`openai-responses`、`anthropic-messages` 或 `google-generative-ai`。
- 模型：至少一个；`contextWindow` 与 `maxTokens` 必须为正整数；输入模态为 `text` 与 `image`。能力值来自目录推导，并标注为自动推导、已手动覆盖或目录未提供；目录刷新绝不会回退用户手动输入的值。
- baseURL 由 router origin 与协议派生：`openai-completions` 与 `openai-responses` 使用 `<origin>/v1`，`anthropic-messages` 使用 `<origin>`，`google-generative-ai` 使用 `<origin>/v1beta`。
- 一次受管写入最多选择 11 个 profile：revision token 的 16 文件上限保持冻结，而三个共享 v1 Agent 最多已占用四个文件。

dsh 的启动器 overlay（`--patch` 等）无法静态检查。如果 home patch 或启动器 overlay 覆盖同一 entry，dsh 自身会拒绝 profile 改动；桌面端会显示拒绝原因并且不写入任何内容。home patch 不可读或无法解析时，按"覆盖"处理。

清理只删除每个受管 profile 中的受管 route key 与凭据文档中的受管引用，保留其他 route、entry、record、引用与注释，并且不会删除仅因清理而变空的容器。

## API key 边界和限制

API 密钥页面会在桌面凭据存储中保存、替换或删除一个全局 API key；webview 只能读取摘要，绝不能回读明文。删除已保存密钥前会先要求确认。主导航中独立的「用量」页面展示当前密钥的用量窗口：周期选择按滚动（`1h` / `12h` / `24h` / `7d` / `30d`）与日历（`today` / `this_week` / `this_month`）分组，按模型明细表支持模型多选筛选、固定每页 10 行的分页，以及请求、Token、费用列排序；筛选时表格整体高度保持固定，总 token 数与按模型 token 数在达到 100 万及以上时附带一位小数的 M 值（如 `1,000,000(1.0M)`）。供应商限额渲染为独立卡片并在用量周期切换时保留，各条限额标明自身的预算窗口（每日/每周/每月）与重置时间，进度条按健康（0–30%）、警告（30–70%）、危险（70% 以上）着色。日历文案写明北京时间 08:00 起点（与上游 UTC 日 / ISO 周 / 月边界对齐）。Rust 为所选窗口计算 RFC 3339 `start`/`end` 查询参数，同时发送旧版 `period` token；不会从 `quotas[]` 合成总览配额。Rust 一次性加载 key，manager 经可信本地路由查询 `GET /v1/usage`，webview 只收到有界的 per-key 快照（请求数、token、费用、可选总览配额、可选供应商 `quotas[]` 与按模型明细）。解析同时支持旧版 `summary`/`by_model` 与 relay 的 `recorded_usage` 响应（`total`/`byModel` 和窗口对象）；relay 的 key id/name 元数据会丢弃，窗口结束时间作为快照 `as_of`。快照 `as_of` 与重置时间均按 `Asia/Shanghai` 格式化。若服务尚未提供该接口，窗口只报告用量不可用，不泄露 key 或上游细节。Agent 总览既不读取也不验证该 key。只有点击卡片操作后，Rust 才会按需为 `agent.models` 加载它，并在 `agent.write` 前再次加载当前保存值。桌面 `ModelFlow` 只包含 Agent、目录和预览模式状态，不包含 API key。Timeout、malformed response、manager restart 或 uncertain delivery 后，secret-bearing 调用绝不会自动 replay。除凭据存储以及 Agent 文件或已批准备份外，应用不会有意把 key 放入桌面或 manager 持久状态、进程参数、环境变量、日志、诊断、model config、catalog/revision token、预览响应或写入响应。

顶部限额卡在同时收到两种配额格式时优先展示供应商 `quotas[]`，不重复显示总览 `quota`；仅有总览配额时，该卡片改为展示总览配额。

在清理该 Agent 前，目标 Agent 的配置文件仍需按该 Agent 的要求持久化 key。单 Agent 清理会删除 Agent 文件中的托管凭据，但有意保留桌面全局 key。用户批准的恢复与清理备份也可能持久化旧 key。Rust 每次按需使用 key 时都会把它保存在 zeroizing 内存中，但清除应用引用只是 best effort，不保证能从进程或操作系统内存中进行取证级擦除。

`MTLS_ROUTER_OPENAI_API_KEY` 已移除，不再提供 key。精确的非交互 manager 自动化见 [stdin manager 自动化](#stdin-manager-自动化)。

## 对话生图工作台

「对话生图」是本地创作面：「发送」只闲聊；「出图」仍先聊天但强制要图。Rust 在已经通过 `/version`、router 进程身份与 `/health` 的同一条不可重拨 loopback 连接上编排 `POST /v1/chat/completions`（SSE）和 `POST /v1/images/generations?response_format=binary`。改图请求同时带 `image` 与 `images: [data URI]`。成功时优先按 magic bytes 识别图片；仅当 body 是 JSON 时读取 `data[0].b64_json`。不会下载远程 `url`。

对话模型是本次 `/v1/models` 里不含 `/` 的 ID，目录含 `gemini-3.8-flash` 时默认选中。生图模型由 `/v1/models/image` 独立解析并原样呈现：每个上游 ID 都以自身名称展示，不做别名映射、过滤或白名单；默认 ID 缺失时自动选中目录第一项。目录整体缺失时禁用提交，直到用户从目录另选。未核验参考图改图的模型在将发送 edit 时显示警告，请求仍发往当前所选模型。

显式参考图（引用、原生对话框上传、粘贴或拖入）使全部 job 为 `edit`。无参考图时点「出图」为 `generate`，即使会话已有图。隐式中英改图闭集只复用本会话上一张图。「重新生成」复用已存 prompt，不再打聊天。全应用同时只有一个工作台操作；「停止」中止当前 HTTP。草稿（含参考图）按会话隔离，重启不恢复。

数据在 `{data_dir}/image-workbench/`（`index.json` 与内容寻址的 `assets/`）。`index.json` 带 `version` 与 `min_reader_version`：旧档就地升级，未知字段回写时保留，更新版本的破坏性格式不会自动覆盖。未额外加密，不写 IndexedDB。删除会话或卸载应用即可清掉。图片经 `image-asset://localhost/<sha256>` 展示（Windows 为 `http://image-asset.localhost/<sha256>`）。另存走原生对话框，不给 opener。上限：文本 20 KiB，解码后静态 PNG/JPEG/WebP 20 MiB，生图响应 32 MiB。页面不出现网关 URL 或 API key 表单。

## stdin manager 自动化

自动化必须调用经安装 receipt 验证的 `mtls-router-manager serve`，要求 `manager.info` protocol `4`，使用临时 key 调用 `agent.models`，构造规范 model config，调用无 key 的 `agent.render` 或 `agent.preview`，最后使用 revision token、显式 approval 和临时 key 调用 `agent.write`。Key 不得出现在参数、导出的环境变量、model-config value、日志或临时请求文件中。Catalog token 可以有意跨 one-shot manager 进程验证。精确流程见 [protocol v4 自动化契约](AGENT_MODELS.md#protocol-v4-自动化)。

## 凭据模型

会话版构建绑定固定 gateway/deployment，不含客户端证书、私钥、签发密钥或 OAuth secret；HTTPS 服务端验证及 updater/平台签名保护保持。Router 会话只在原生私有 `auth/`，不进入 WebView IPC、日志或 Agent 文件，模型 API key 单独处理。这是开发目标，不代表现有个人 mTLS 发布已被替换。

退出先本地停用，再请求撤销设备家族；离线退出明确为 pending。重新登录或换账号保留模型 API key 和 Agent 配置，损坏或未知会话状态不重置。不支持运行时导入证书、profile 切换或独立组件更新，整包更新继续要求签名与用户确认。受控恢复、回滚及旧 `identity/` 保留见[应用层认证](APPLICATION-AUTH.md)。

本地 listener 是可信 localhost 上的 plain HTTP。不要把管理端点或 listener 暴露到公网。

## 卸载

- Windows：先退出应用，再从 Windows 设置中卸载。生产安装器必须在卸载时移除桌面应用的当前用户登录启动注册。
- macOS 和 Linux：打开设置，选择**准备卸载**并确认。等待应用移除当前用户登录启动项并退出，之后才能删除 macOS 应用或 Linux AppImage。

普通卸载保留应用数据。Windows 明确勾选**删除应用数据**时，会清理私有业务目录 `%APPDATA%\com.codeasier.mtls-router`，包括已保存凭据、工作台会话和图片、manager 状态及诊断，同时清理 Tauri 自身的数据目录。更新、未勾选或静默卸载均保留这些目录。外部 Agent 配置及其相邻的敏感备份始终保留，卸载不会恢复或重写它们。选择删除或单独移除保留文件前，请先确认恢复和诊断保留需求。
