# 更新日志

[English](../CHANGELOG.md)

## v0.6.5 - 2026-12-20

本次发布让 GitCode 登录与设备领证改为在浏览器中输入客户端授权码，避免仅凭转发授权链接就能批准设备。会话刷新现在可容忍客户端时钟偏慢而不会丢失刚轮换的会话，时钟偏差失败保持可诊断，Router 页面也会区分 GitCode 会话缺失、被拒绝或认证不可用与上游故障。

### 新增

- GitCode 登录与设备领证的浏览器批准页不再显示授权码，改为要求输入客户端显示的授权码，因此仅访问或转发批准链接无法批准设备。两种流程都使用精简的中文表单，生成不含易混淆字符的 8 位授权码并由服务端校验，输错 5 次后结束本次尝试；桌面端在待确认授权码旁新增「复制授权码」，Linux CLI 打印用于浏览器输入的 `short_code`。
- Router 健康结果会携带无秘密的认证生命周期（`status` 与 `remote_revocation_pending`），使降级的 router 可以与上游故障区分开来。

### 修复

- 客户端时钟偏慢时不再丢失刚轮换的会话：登录与刷新响应接受最多 90 秒时钟偏差，客户端在访问凭据到期前 120 秒开始刷新（即使本地时钟偏慢也保留两次维护周期），且被 30 天家族期限截断的凭据会使用到过期，不再重复刷新。响应若已过期或到期时间超出预期有效期加 90 秒，则返回 `AUTH_CLOCK_SKEW`，不会重放可能已被消费的 refresh token。
- `AUTH_CLOCK_SKEW` 作为独立诊断显示，同时保持落盘 schema 可被 0.6.4 读取：终态快照仍保存 `SessionExpired`，仅在没有活跃或待处理会话时由独立的同代标记保留时钟诊断。回滚到 0.6.4 后时钟相关失败显示为 `ROUTER_SESSION_EXPIRED`。
- Router 页面不再把缺失、过期或被拒绝的 GitCode 会话报告为上游故障：有关联的降级 router 会保留自报的健康状态与认证阶段，显示「未认证」「访问被拒绝」或「认证不可用」，同时进程状态仍显示 router 正在运行，并提供前往设置的入口；健康与管理协议只传递认证阶段和远端撤销标志，不携带账号或 token 材料。始终无响应的端点保持未知，过期结果或无法识别的阶段沿用原有文案。
- Linux CLI `serve` 会把认证维护失败连同 UTC 时间戳和错误码写入标准错误，访问日志记录也会附带 UTC 时间戳。

### 升级说明

- 0.6.4 → 0.6.5：安装整包更新即可；账号会话、模型 API key 与 Agent 文件均保留。
- 登录、领证与重新认证现在需要在浏览器页面输入客户端显示的授权码；输错 5 次后需从客户端重新发起。
- 若回滚至 0.6.4，时钟相关失败会显示为 `ROUTER_SESSION_EXPIRED`；请同步系统时间后重新登录，不要删除 `auth/`。
- 历史 Go CLI、manager、setup 包与既有 release 继续冻结，不重建、不重新发布。

---

## v0.6.4 - 2026-12-13

本次发布让桌面 Agent 向导的 Claude 角色映射感知协议并按能力评分排序，为较大的目录上下文默认启用 1M，并用统一主题系统整理控制台，同时把 router 控制与诊断分区。Claude 选择、模型批量选择与写入预览现在都会明确说明哪些模型可用、选中了什么，以及写入为何被阻止。

### 新增

- Claude 角色映射只考虑明确接受 `anthropic-messages` 的所选模型（含翻译输入协议）；缺少输入协议列表时保守回退到原生协议，空或格式错误的列表不授予资格。可用模型按 `capability_score` 排名：最高分填入默认与 FABLE，OPUS、SONNET、HAIKU 依次取后续分数，候选不足时重复最低分的可用模型。既有或手动选择的角色与显式关闭的 FABLE 会保留，直到选择「按能力重新分配 Claude 角色」；该操作只重排 Claude，不影响其他 Agent。可用模型若没有评分，必须从 Claude 自动排名中排除或手动指派；协议不兼容的模型无法指派。Claude 的模型控件只列出兼容模型。
- 新选择的 Claude 模型在目录上下文超过 1,000,000 时默认 1M，否则默认 Standard；继承角色沿用主模型的模式。已保存或手动修改的模式保持不变，目录大小不作为运行时支持 1M 的证明。
- 模型选择器新增协议筛选、未知协议筛选与输入模态筛选，逐行显示建议协议，并可用表头复选框选择或清除当前筛选出的行。「清除选择」会移除全部已选模型（包括被筛选隐藏的行）；预览按 Agent 过滤只改变审阅视图，不再收窄写入范围，确认面板会列出所有将被更新的 Agent。
- 顶栏与设置页共用同一个 Warm sand / Light / Dark 主题切换器，并共享设备本地偏好。导航与 router 面板重新整理，router 启停控制与诊断分区。

### 变更

- Claude 预览会绑定所选模型及受信任的协议与评分快照。写入时若目录已变化或无法核验，写入会被拒绝并要求重新预览；manager 从不信任 webview 提供的协议或评分值。
- Agent 工作区改为紧凑单页布局与冷色调配色，Claude 的默认模型、角色、兼容性与评分为便于浏览而分组。macOS 外观选择器的主题标签不再被遮挡。
- 目录核对无法确认 router 状态时会说明可以继续编辑，但写入前必须完成目录核验。

### 修复

- 写入预览被阻止时会在操作旁列出原因——目录正在核对或存在冲突、草稿无效、dsh 字段未解决，或 Claude 模型与角色仍需决定——不再只把按钮置灰而不解释。
- Agent 写入响应在没有错误码时不再输出 `error_code`，并将已知错误码映射为稳定名称，成功的写入不再因空错误码被桌面响应契约拒绝。
- Claude 角色提示只出现在 Claude 标签页；即使其他模型缺少评分，有评分的模型也会预填新角色；排名与写入校验按接受的输入协议放行翻译路由，而不是猜测支持情况。

### 升级说明

- 0.6.3 → 0.6.4：安装整包更新即可；账号会话、模型 API key 与 Agent 文件均保留。
- 既有 Claude 角色在新版本中保持不变，除非选择「按能力重新分配 Claude 角色」。Claude 写入要求每个角色都引用一个明确支持 Anthropic Messages 的已选模型；评分未知的模型必须排除或手动指派。
- 1M 默认只依据目录上下文窗口推导。若运行时拒绝，请手动修改模式；拒绝不会重写配置，也不会回退到其他模型。
- 历史 Go CLI、manager、setup 包与既有 release 继续冻结，不重建、不重新发布。

---

## v0.6.3 - 2026-12-10

本次发布把 Agent 配置改为模型优先：先从 router 模型目录选择模型，再勾选要应用这些模型的 Agent，并在同一个事务中写入全部所选 Agent。目录详情现在会为各 Agent 填充能力字段；只读的目录核对会在写入失败前报告 router 侧变化；dsh 成为第四个受管目标，其 route 按每个模型建议的协议自动派生；受管 provider id 切换到 `cRouter`，旧 `mtls-router` 块在同一写入中迁移。认证刷新可容忍时钟偏差与连接失败，且不会重放可能已被消费的 token；gateway 放行更大的模型请求体，同时不放松认证端点限制。

### 新增

- 模型优先的 Agent 向导：从目录选择任意数量模型并指定一个主模型，勾选要接收这些模型的 Agent，配置各 Agent 原生字段，然后一次预览并一起写入。主模型填充 Codex 的单模型槽、Claude 的 `primary` 与 OpenCode 的 `default_model`；其余模型进入 OpenCode `models` 与 dsh route。更改 Agent 选择会按新集合重新绑定 discovery，并提示移除新目录不再提供的模型。
- 为所有 Agent 从目录详情推导能力字段：OpenCode 的 limit、modality、reasoning 与 tool call，Claude 的 context 与 max output，Codex 的 context window，以及 dsh 的 route 模型。推导只填未定义字段；每个字段标注来自目录、手动填写或目录未提供，目录刷新或主模型变化不会回退用户已填的值。
- dsh 成为第四个 Agent 目标，仅由进程内 Rust manager 管理：选择已安装 profile、一个凭据引用名与模型。manager 按每个模型在目录中建议的协议派生 route（`cRouterChat`、`cRouterResp`、`cRouterMsg`、`cRouterGemini`），使用匹配的 dsh 协议与 base URL，向每个所选 profile 的 `cordis.patch.yml` 写入一个 provider entry，并在 `$DSH_HOME/.credentials.yaml` 增加一个引用。其他 route、entry、注释、records 与引用保持不变；一次最多选择 11 个 profile。
- 只读的 router 目录核对会在流程就绪时执行一次并可手动重试：分别列出能力变化、已配置但被 router 移除的模型，以及 router 新增的模型。目录基线会随 Agent 写入事务一起提交与回滚。采用 router 新值只是一次普通草稿修改，仍需重新预览并写入。核对失败不阻塞配置，只显示「无法确认」或「无法判断」。

### 变更

- 受管 provider id 现在为 `cRouter`。OpenCode 为目录建议的每种协议各写一个 provider 块（`cRouterChat`、`cRouterResp`、`cRouterMsg`、`cRouterGemini`），每块使用自己的 npm 包与 base URL；Codex 使用 `model_providers.cRouter`。旧 `provider.mtls-router`/`model_providers.mtls-router`、旧 `cRouter` 与较长协议名块，以及受管的 `mtls-router/<id>` 根 model 引用会在同一写入事务中迁移；清理同时识别当前与旧 id。dsh 旧写入（包括 `codeasier-router`）的 route key 也会在同一写入中迁移。冻结的 Go 实现仍写 `mtls-router`。
- Agent 配置改为单页向导，预览、写入与结果都在原页完成，每个可编辑步骤都有明确的下一步操作。步骤改为紧凑文本并用 `aria-current` 标记，目录核对收为单条状态栏，较长的能力标签换行而不再撑开模型行。
- 导入与导出作用于所选 Agent 集合，一次 `agent.write` 覆盖全部所选 Agent。

### 修复

- 选择多个 Agent 后预览不再无响应：校验现在确认文档恰好包含所选共享 Agent 的 section，再逐一校验各 section，并在文档被拒绝时给出原因，而不是静默返回。
- 刷新响应允许 30 秒时钟偏差，客户端时钟略慢于服务器时不再丢弃本来有效的访问或刷新窗口。
- 无法建立连接的刷新会保留会话并稍后重试，因为 token 并未发出；已连接但结果未知的刷新中断不再复用会话，而是要求重新登录，避免重放可能已被消费的 token。
- 会话已推进后，迟到的 session-expired 反馈会被忽略，不再把当前会话标记为需要刷新。
- gateway 示例把模型请求体上限改为 64 MiB，并把 16 KiB 限制显式收在认证端点，因此更大的模型请求可以通行，认证面保持更严格的限制。

### 升级说明

- 0.6.2 → 0.6.3：安装整包更新即可；账号会话、模型 API key 与 Agent 文件均保留。
- 下次 Agent 写入会把受管的 `mtls-router` 与旧 `cRouter*` id 迁移为当前 `cRouter` id；已有预览随之失效，需要重新生成。
- dsh 仅在检测到其 home 与至少一个已安装 profile 时出现，route、协议与 base URL 由目录派生；dsh 没有 v1 导入/导出或 rebuild 路径，清理只删除受管 route 与凭据引用。
- 历史 Go CLI、manager、setup 包与既有 release 继续冻结，不重建、不重新发布。

---

## v0.6.2 - 2026-12-09

本次发布把桌面应用与 Linux CLI 从个人设备客户端证书切换为 GitCode 组织会话，模型 API key 仍是独立凭据。设备通过固定 gateway 登录一次；会话自动刷新、定期复核组织成员资格，服务可达时退出会撤销设备会话。已保存的 API key、Agent 配置与旧身份材料均保留。账号、成员资格与服务可用性故障现在给出不同处置，桌面账号面板移入设置页。

### 新增

- 桌面 GitCode 登录：点击「连接 GitCode 账号」，在浏览器中核对账号、组织、设备与短码后确认。取消只在本机结束该次尝试，迟到的结果不能重新激活；刷新界面会恢复待确认的登录。原生宿主独立完成并刷新会话，不经过 WebView。设置页新增「账号与认证」区块，提供连接、刷新与退出登录，以及账号与到期信息。退出登录或切换账号不会删除模型 API key、Agent 文件或既有预览/修订状态。
- 登录失败状态可区分且可处置：需要登录、会话过期、已确认非组织成员（`ORG_MEMBERSHIP_REQUIRED`）、服务暂不可用（`AUTH_UNAVAILABLE`）、登录取消/拒绝/过期，以及待远端撤销。模型 API key 或配额错误不会使 GitCode 账号退出登录。
- 会话生命周期：访问令牌 10 分钟；刷新令牌每次使用都轮换，整个 family 最长 30 天；重放已消费令牌会撤销 family。组织成员资格最多复用 300 秒的租约。`/health` 仍恒为 HTTP 200，只报告安全的生命周期与待撤销状态；`/version` 报告 `gitcode_oauth/1`，与 `per_user_mtls/1` 不兼容。
- Linux CLI 新增 `login [--no-browser]`、只读 `auth status`、`logout` 与感知会话的前台 `serve`。已退役的 `identity status`、`identity renew` 返回 `CLI_AUTH_MIGRATION_REQUIRED`，不读取也不转换旧状态。其他进程完成重新登录或退出后，无需重启 `serve` 即生效；已放行的流可以自然结束。
- `codeasier-router-auth` gateway 服务：GitCode OAuth 登录事务与浏览器确认、CSRF 保护，哈希存储的访问/刷新令牌及轮换与重放撤销，组织成员租约，仅挂载于受保护 Unix socket 的内部校验端点，以及带外 checkpoint 的加密 SQLite 状态。`init` 与 `serve` 在状态缺失、不一致或回滚时 fail closed，只有显式 `init` 才创建新实例。
- 路由在转发模型 API key 前校验认证代际、部署、管理协议与记录的进程身份，并拒绝发往认证控制面的模型请求。

### 变更

- 桌面认证不再是全局模态框，也不再出现在运行日志页；账号面板位于设置页，未登录时其他页面仍可用。模型请求仍要求会话，缺失时返回 `ROUTER_LOGIN_REQUIRED`。
- 会话材料私有保存在 `auth/state.json`，与旧 `identity/` 目录分离；旧目录不会被读取、转换或删除，支持包同时排除这两类私有目录。
- 客户端构建不再读取证书/CA 输入、生成占位身份或内嵌客户端私钥。共享构建脚本强制固定 gateway、管理协议 4 与非默认发布标识；发布校验拒绝桌面包内的 CLI 可执行文件，并核对封闭的客户端元数据。
- 发布验证 dispatch 可在不发布的情况下产出带 updater 签名的产物；正式发布与 stable 频道推进仍要求精确的 `vX.Y.Z` tag。产物扫描会指出被拒绝的条目，并豁免包内的 ELF 共享库，同时继续扫描客户端可执行文件。

### 修复

- Windows 更新安装失败会在恢复路由前记录失败阶段与数值 OS 错误；安装器句柄打开失败时先关闭再删除临时目录，后续恢复不会掩盖原始故障。
- 浏览器授权页采用领证页的视觉语言，CSP 仅允许摘要固定的样式表；路由、CSRF 与确认字段保持不变。

### 升级说明

- 0.6.1 → 0.6.2：整包更新后，在设置页连接具备所需组织成员资格的 GitCode 账号。模型 API key 与 Agent 配置保留；未登录时仍可打开更新、诊断与本地管理页。
- 观察窗口内保留旧 `identity/` 目录与现有个人 mTLS relay/enroll 通道。不要把 `auth/` 复制进 `identity/`、恢复旧会话快照，或强行复用 v4 `per_user_mtls/1` 路由。
- Linux CLI 的 `auth/` 与旧 `identity/` 并存；按已验证的服务替换流程替换二进制并重新登录。历史 Go CLI、manager 与 setup 包继续冻结，不重新发布。

---

## v0.6.1 - 2026-10-27

本次补丁发布让桌面更新在安装前后都可核对：设置页保留历史更新，stable 更新源携带对应版本的更新日志，并用有界、脱敏的本地应用日志记录更新与路由失败。领证流程不再把 GitCode 授权问题一律报成网络或服务故障。

### 新增

- 设置页在「检查更新」旁新增「历史更新」，列出本构建包含的各版本并按 Markdown 渲染对应更新日志；GitHub 标志打开公开发布页。stable 更新源现在把每个版本的中英文更新日志作为 `notes` 发布；有可用更新时，会在安装前按当前界面语言展示该说明，并在确认对话框中再展示一次。没有附带说明的更新仍可安装，设置页会提示无法核对改动。
- 桌面在 `mtls-router-logs/app.log` 写入有界、脱敏的应用事件日志（JSON Lines，达到 5 MiB 轮转为 `app.log.1`、`app.log.2`）。记录启动、退出、更新检查与安装失败、路由启停、设置变更和桌面命令失败；字段为封闭白名单，绝不包含 API key、token、私钥、证书、请求或响应正文以及文件内容，也不会上传。日志页可展示这些事件，并按组件与级别筛选；「导出日志包」会包含该文件。

### 修复

- GitCode 领证现在区分真实原因：缺少 `all_user`/`read_groups` scope 或授权过期时要求重新授权；已确认非组织成员时返回 `ORG_MEMBERSHIP_REQUIRED`；服务不可达时返回 `IDENTITY_NETWORK_UNAVAILABLE`；供应商故障或未确认的成员查询返回 `CERT_SERVICE_UNAVAILABLE`，提示为服务端问题。只有明确的非活跃成员身份才会撤销设备；`invalid_client`/`unauthorized_client` 等应用凭据故障保持服务错误，不再引导用户重新授权；提示也不再写死默认组织名。
- 日志页保持安装证据可见：身份状态仅在阶段变化时记录；来源或组件切换后忽略迟到的响应；延迟退出前先持久化 `update.succeeded`。
- 桌面并行测试不再共用进程级应用日志 sink 与 simplify 默认值，更新与模型目录测试结果稳定。

---

## v0.6.0 - 2026-10-25

本次发布把共享客户端证书与私钥替换为经 GitCode 授权的个人设备身份。桌面与新的 Linux CLI 通过个人 mTLS 和原 API key 访问固定 `relay.codeasier.top` 模型入口。这是一次破坏性升级：每台设备需登录一次获取证书；已保存的 API key 与 Agent 文件保留。迁移期间，现有 0.5.x 客户端可继续使用旧共享入口。

### 新增

- `enroll.codeasier.top` 个人设备领证：一键 GitCode 授权，批准前展示账号、组织、设备与一次性短码。私钥与 CSR 留在设备，浏览器只处理公开链接与确认信息。证书在到期前自动续期，设备可退出或撤销；模型请求不会访问 GitCode 或领证服务。
- 桌面身份体验：全屏登录门控替换旧证书横幅；连接、续期、断开状态提供中英文；支持包排除私有身份材料。
- 新的无 GUI Linux 客户端 `codeasier-router`（`login [--no-browser]`、`identity status/renew`、`logout`、`serve`、`--version`），支持 Linux amd64/arm64。无需 GUI 或密钥环，不接受 token、私钥或 API key 作为参数或环境变量。发布归档带 GitHub OIDC/Sigstore provenance。
- `codeasier-router-enroll` 控制面：单写 SQLite/AES-GCM 状态、受限 clientAuth 签发 CA、可重放追加日志、设备/证书/签发台账、CRL 发布与逐网关加载确认；与客户端发布分开部署。
- 发布资产新增两个 Linux CLI 归档，与桌面安装包一起校验精确 allowlist 与 provenance。

### 变更

- 桌面包不再内嵌共享客户端证书或私钥。每台安装运行时生成私有设备身份；证书代际推进到 generation 3，旧安装仅在完整身份校验后迁移。API key 与 Agent 文件仍与身份独立。
- 模型流量在构建期固定为 `https://relay.codeasier.top`，客户端不能指向其他上游。迁移期间旧共享入口继续对 0.5.x 客户端可用。
- 用量页读取 jump2 relay 的 `recorded_usage` 响应，并发送明确的 UTC `start`/`end` 窗口；滚动与日历周期（含北京时间 08:00 边界）与选择一致。供应商限额改为满宽进度条，金额保留两位小数并显示百分比。
- 新桌面 release 只发布五个安装包（Windows x86_64、macOS Intel/Apple Silicon DMG、Linux x86_64/arm64），不再构建或分发 Windows arm64。sidecar `*.sha256` 仍用于聚合预检，但不再挂到 GitHub Release。macOS `.app.tar.gz` updater 归档继续放到 `release.codeasier.top`；完整校验清单留在镜像。

### 修复

- macOS 与 Windows 的「用量」页不再对 jump2 relay 报“用量响应无法识别”；所有滚动/日历周期可用，模型筛选不再被裁剪，清空筛选时卡片高度保持稳定。
- TLS 失败按原因分类：服务器证书本地校验与传输错误归为 upstream；TLS 1.3 握手后拒绝客户端证书返回 `403 CLIENT_CERT_REJECTED`，不再报通用 `502`。
- Windows 原生安全与恢复：凭据、Agent 事务材料与敏感备份使用私有 DACL；按 SCM/SID 校验占用者；已锁存且 owner=desktop 的 `start_failed` 可直接更新，不再尝试停止不存在的 router，stale/不可验证状态仍 fail closed。设置页展示稳定的安装错误码。
- 领证修复：接受不带 AKI 的既有 root CRL，兼容 GitCode 回调附加参数与 `all_user` scope，浏览器表单保持同源 Referrer-Policy，`gateway-load` ack 输出到 stdout。
- 发布打包测试不再继承 runner 的 `GITHUB_REF`，各 runner 的发布断言行为一致。
- 诊断快照与支持包保留锁存的启动 `last_error`，写成封闭的 `stage`/`code` 以及可选 `os_error`/`listen_refusal`；若 `desktop-state.json` 解析成功，还可带上脱敏的记录身份（PID、启动标识、可执行文件 basename）。
- 残留桌面状态文件的 PID 已被其他完整活进程占用、且已配置监听端口空闲时，会在不发信号的前提下删除该记录，以便随后启动可以绑定。不可读、不完整、仍关联或笼统的 stale 记录仍 fail closed。

### 升级说明

- 0.5.x → 0.6.0：升级后用具备所需组织成员资格的 GitCode 账号登录一次；首次启动显示授权门控，API key 与 Agent 配置保留。
- Windows arm64 不再发布。现有 arm64 安装停留在 0.5.3，可继续使用旧共享入口；改装 x86_64 包才能进入 0.6.0。
- 新 Linux 客户端与历史 Go CLI 是两套实现。历史 Go 版本仍可从各自 tag 下载；0.6.0 不重发、也不替换它们。

---

## v0.5.3 - 2026-09-10

本次补丁发布让 Windows 安装在 `19099` 被系统保留时，可以持久化操作员指定的回环端口，并避免用量页与「对话生图」把真实失败藏起来。

### 新增

- 当 Windows 启动失败为 `listen_failed` / `listen_refusal=access_denied`，且已配置回环地址没有占用者时，Router 页接受显式的 `127.0.0.1:<port>` 覆盖（`1–65535`）。应用绝不会自行选端口。写入 `{data_dir}/listen-override.json` 后，该地址成为本安装下次启动的唯一监听，不会先试 `19099`。重置则回到 `127.0.0.1:19099`。拒绝局域网、`0.0.0.0`、`localhost` 和 `[::1]`。覆盖文件损坏或不兼容时 fail closed（`LISTEN_OVERRIDE_INVALID`）；即使 manager 未启动，Router 页也可删除该文件并重启。覆盖后仍指向旧 URL 的 Agent 文件视为 drift，需要重新预览并写入。

### 修复

- Windows 启动路由时保留 bind 的数值 `os_error` 与封闭 `listen_refusal`。Hyper-V/WinNAT 保留端口（`WSAEACCES` / `access_denied`）显示保留段引导，而不再说「其他程序占用」，也不提供强制终止。
- `0.5.1` → `0.5.2` 在线更新后，用量页读取凭据失败不再被清成「未保存 API key」空状态；错误会保留到下次读取成功。
- Windows WebView2 上「对话生图」的模型与尺寸 `<select>` 弹出层保持可读：遮罩用 opacity 隐藏，选项颜色使用系统调色板。

---

## v0.5.2 - 2026-09-09

本次发布新增本地「对话生图」工作台：会话留在本机，Rust 经可信 loopback router 通信，webview 从不接触 API key。这是显式的产品数据面，不是路由生命周期的附属功能，也不是未发布的「禁止闲聊、仅 prompt 出图」路径。

### 新增

- 桌面「对话生图」工作台：闲聊编排后再出图（不是纯 prompt 出图）。Rust 持 API key，在不可重拨的 loopback 连接上先校验 `/version`、进程身份与 `/health`。会话与图片未加密存放在 `{data_dir}/image-workbench/`。快照带 `version` / `min_reader_version`，后续加字段旧构建仍可读，破坏性新档不会被自动清空。WebView 仍为 `core:default`，图片经 `image-asset` scheme 展示。
- 对话模型来自 `GET /v1/models`（丢掉含 `/` 的 ID），目录含 `gemini-3.8-flash` 时默认选中。生图模型由独立的 `GET /v1/models/image` 解析并按上游原样呈现，不做别名映射、过滤或白名单；默认 ID 缺失时选中目录第一项。目录整体为空时禁用提交，不编造 fallback ID。
- Router 仍是透明代理。新增契约 fixture 锁定聊天 SSE、生图二进制 / `b64_json`、带 `/` 的图片 ID 与访问日志闭合。supervisor `request_timeout` 仍只卡到响应头。

### 安全与恢复

- 工作台从不询问网关 URL 或 API key。Rust 在已通过身份校验的 loopback 连接上持有密钥；webview 只收到有界元数据与 `image-asset` URL，不接触密钥明文或不受限的文件系统。会话文件未加密存放在应用数据目录，仅在用户删除会话或卸载应用时清除。

---

## v0.5.1 - 2026-09-07

本次补丁发布修复桌面应用包验证，使 Intel（`x86_64`）macOS 构建能够正常验证与发布。

### 修复

- release 包验证不再通过扫描编译产物中的 `rustc` target triple 连续字节来确认目标身份：LLVM 会把 19 字节的 `x86_64-apple-darwin` triple 编译进 `movabs` 立即数而非连续字符串，导致扫描永远匹配不到、`v0.5.0` 的 Intel 构建验证失败；现在 `--verify-manager-handshake` 输出同时是目标 OS/架构与内嵌 rustc triple 的唯一身份来源。

---

## v0.5.0 - 2026-09-07

本次发布把 router 及其管理控制面移入桌面进程，并终止独立 CLI：新版本只发布桌面应用，所有历史 CLI release 仍可从各自 tag 下载。

### 新增

- 桌面进程内嵌 Rust router 与 manager：router 运行在独立、受监督的运行时线程上，具备请求超时、有界并发和 panic 隔离；manager 在进程内提供既有 management protocol v4。不再拉起 `mtls-router` 或 `mtls-router-manager` 子进程，包验证在发现它们时失败。
- 对 `v0.4.1` 桌面或 CLI 安装遗留的运行中 router 做一次性迁移：只有 PID、启动时间、可执行文件、安装谱系与前一 manager 身份全部校验通过才会停止目标；每代际一份记录（`legacy-migration.json`）保证重试与重启绝不会发送第二次终止信号，结果保留在脱敏的 router 诊断中。
- 无辅助进程的端口分类：兼容的历史 CLI router 仍可复用，未知占用者仍报告 `PORT_OCCUPIED`，过期记录仍 fail closed。
- 用量页新增扩展用量窗口与供应商限额：滚动窗口（`1h`、`12h`、`24h`、`7d`、`30d`）与日历窗口（今天、本周、当月）分组展示，日历窗口自北京时间 08:00 起算（UTC 日 / ISO 周 / 月边界），并按供应商列出 USD 预算（「供应商限额」标题下），界面无需本地自行推算窗口。

### 变更

- Release 清单只包含桌面包、其 checksum、updater 产物与签名、签名状态文件、`SHA256SUMS` 与 `latest.json`；打包脚本拒绝任何 CLI 二进制、安装脚本、归档或服务包装。
- router 凭据、上游 URL、版本身份、Agent model preset 与目录策略由 Rust 构建脚本编译进桌面；release 构建拒绝占位凭据与默认身份。
- 安装 package generation 提升为 `2`；旧安装记录的 sidecar 哈希读取后清除。
- 文档将 CLI router、manager、安装脚本与服务包装标记为 `v0.4.1` 之后停止维护，并描述内嵌拓扑、构建输入与 release allowlist。
- 设置页面只显示一个应用版本，不再分别列出桌面应用、管理器与路由版本，因为三者现在是同一个二进制；只有在复用历史 CLI 安装的兼容外部 router 时才单独列出其版本。更新检查失败的提示只出现一次。

### 修复

- 精确 `/version` 与 `/health` 不再套用 supervisor 的请求超时或并发上限，因此在代理饱和或健康探针偏慢时不会返回 HTTP 504。`/health` 仍始终返回 HTTP 200，降级信息放在 JSON body 中。
- supervisor 的代理等响应头时限现在是独立的隔离预算（默认 120s），不再复用 10s 上游探针超时，因此长耗时的非流式补全不会按探针 SLA 被 504。
- 用量快照 fail closed：命令层先拒绝格式非法的 RFC3339 时间戳，避免用量页在非法日期上抛出异常。

### 安全与恢复

- 其他进程记录的 router 绝不会在已验证的迁移路径之外被发信号；停止只影响本进程启动的 router，桌面还会记录自身进程身份，使历史工具的端口恢复流程将其视为受保护进程。
- 内嵌凭据绝不出现在状态文件、迁移记录、日志、诊断或协议参数中。

---

## v0.4.1 - 2026-09-06

本次发布收紧桌面控制台：首屏主要操作在窄窗口下依然可达，删除 API key 需先确认，新增浅色/深色/暖沙外观主题，并且过期的健康检查结果不再掩盖或冒充真实的上游状态。

### 新增

- 在设置页新增暖沙（Warm sand）、浅色（Light）、深色（Dark）三种外观主题；主题选择仅保存在本机浏览器本地存储，不会发送给 manager。
- 删除已保存的 API key 前新增显式确认对话框，避免误点删除凭据；key 内容始终不会被读回或展示。
- Router 页新增「最近检查」时间展示，无需打开 Logs 页即可看到当前健康结果的新鲜度。

### 变更

- 重构 Router 首屏：固定主要操作按钮使其始终可达，布局在 320px 宽度下依然可用，并将数字导航标记替换为语义化图标。
- 区分健康状态：当前检查失败展示为降级 / 上游不可用，当前未知检查展示为等待结果，超过 30 秒的结果展示为已过期——过期或待定的健康结果不再被呈现为当前的上游故障。
- 更新桌面文档，覆盖外观主题、删除确认与更精细的健康文案。

### 修复

- 过期的健康结果不再能把 manager 上报的 degraded 状态改写成过期文案；过期遮罩经过门控，真实故障保持可见。
- 浅色主题的警告文案与蓝色强调色现满足 WCAG AA 对比度；进程读数使用进程范围的标签，不再把运行中的进程描述为已过期。
- 健康检查进行期间门控 Stop 操作，避免在未确认状态上执行动作。

### 安全与恢复

- 主题与语言偏好仅保存在浏览器本地存储；删除确认完全运行于现有桌面 webview 沙箱内，不新增任何 webview 能力。

---

## v0.4.0 - 2026-09-04

本次发布让桌面 router 故障在 manager 不可达时依然可诊断：在故障面上提供一键诊断快照复制与日志包导出，并修复一处侧栏动画问题。

### 新增

- 在桌面 Router 页新增不依赖 manager 的诊断快照：控制面读取失败现在展示为状态不可用，不再复用缓存的上游健康结论；最近一次 router 轮询快照会被持久化，即使界面已提示重启，复制依然可用。
- 新增 Rust 导出的支持包（support bundle），在 Router 故障面与 Logs 页均可导出：单个 zip 包含 `mtls-router-logs/` 下全部会话日志与快照，用户无需打开数据目录即可发送证据。
- 在故障排查指南中记录快照复制与日志包导出的用法，使远程支持指引与新的 Router 页一致。

### 修复

- 修复侧栏展开动画裁切标签的问题：参与宽度过渡的标签现使用 `white-space: nowrap` + `overflow: hidden`，文字随动画被侧栏裁切滑出，不再竖排数帧后跳变；800px 媒体查询下的短标签不受影响。
- 修复支持包导出失败时误删已存在的目标路径（现仅删除 tmp zip），以及首次轮询看门狗超时虚构 `start_failed` 状态（现为不可用，直到真实状态到来）。
- 修复恢复快照携带过期 manager 诊断，以及 `degraded` 状态坍缩为 `health_stale`/`unknown` 而与 Router 页不一致的问题。

### 安全与恢复

- 支持包仅含会话日志与诊断快照——不含凭据、Agent 配置或备份；快照持久化移出轮询写锁，磁盘同步不再阻塞读取。

---

## v0.3.9 - 2026-09-02

本次发布修复两处 fail-closed 缺陷：macOS 上依赖 `window.confirm` 的桌面按钮点击无反应，以及旧版 router 来源链允许集合在发现分类与生命周期迁移门控之间可能静默漂移。

### 修复

- 将 `window.confirm` 替换为遵循现有 danger-dialog 模式的应用内 `ConfirmDialog`（焦点圈定、Escape 与遮罩取消），使 macOS 上「安装并重启」「准备卸载并退出」按钮恢复响应；macOS WKWebView 缺少 confirm 对应代理而立即返回 false，Windows 与 Linux 不受影响。
- 将协议 1/3 旧版祖先集合统一收敛到 `protocol.IsLegacyLineageVersion` 单一定义，并由发现分类与生命周期迁移门控共同引用，避免两处漂移破坏 `legacy_managed` 路由或迁移门控。

### 安全与恢复

- 确认弹窗留在桌面 webview 沙箱内，不新增任何 webview 能力；旧版来源链接受集合现在只有单一事实来源，迁移门控不会与发现分类静默分叉。

---

## v0.3.8 - 2026-09-01

本次发布将按密钥的用量窗口从 API 密钥页移入主导航中独立的「用量」页，并为按模型明细表增加模型多选筛选与按请求/Token/费用列排序，使模型增多时用量依旧可查。

### 新增

- 主导航新增独立「用量」页，加载已保存密钥的用量窗口，API 密钥页回归纯凭据管理。
- 按模型用量表新增模型多选筛选（含全部）与按请求、Token、费用列排序。

### 变更

- 用量窗口从 API 密钥页移入新的「用量」页，API 密钥页提供前往该页的入口。

### 安全与恢复

- 用量窗口仍仅经可信本地路由查询当前已保存密钥的 `GET /v1/usage`；webview 继续只收到有界的用量汇总，绝不接触密钥明文。

---

## v0.3.7 - 2026-09-01

本次发布在桌面 API 密钥页展示已保存密钥的请求、token 与费用用量而绝不暴露密钥本身，并将桌面更新源迁移到国内可直连的端点且发布后校验线上更新源。

### 新增

- 桌面 API 密钥页增加用量窗口：经可信本地路由查询当前已保存密钥的 `GET /v1/usage`，展示请求数、token、费用、可选配额与按模型明细，且不会把密钥明文回读到 webview。

### 变更

- 将内置桌面更新端点迁移到 `release.codeasier.top`，各平台 URL 指向 tag 目录；旧客户端二进制仍内嵌 GitHub 端点，需手动安装本次版本一次。

### 修复

- 将 `apikey.usage` 拆成启动、`/version` 与用量聚合三段独立预算（20s + 15s + 25s），慢聚合在 router 启动和身份校验之后仍有 25 秒。
- 缺少 `by_model` 的 `/v1/usage` 响应改为拒绝，不再伪装成空模型列表。

### 安全与恢复

- 已保存的密钥始终留在 router 管线内，webview 只能看到用量汇总；发布工作流在更新 `latest` 后必须校验公开更新源上报新版本且各平台 URL 均指向该 tag 目录，否则发布失败。

---

## v0.3.6 - 2026-08-31

本次发布以经校验的安装来源链安全迁移旧版桌面 router，用有界结构化的 manager 诊断替代自由格式的启动失败摘要，并在 router 状态被证实安全前拒绝安装更新。

### 新增

- 仅在验证安装来源链与完整进程身份后，才显式迁移旧版桌面 router；对兼容世代保留非破坏性回收，普通启动保持 fail-closed。
- 持久化稳定的安装来源链，协调不可重放的 router 替换，并在安装包失败时恢复已停止的 router。

### 变更

- 以有界结构化的启动诊断替代自由格式的 manager 启动失败摘要，并在桌面 UI 中呈现可操作的旧版 router 状态。

### 安全与恢复

- 任何旧版迁移前必须先验证安装来源链；在 router 状态被证实安全前阻止 updater 安装，并补齐普通启动的 fail-closed 缺口。

### 测试

- 新增发布衍生的协议 1/3 golden fixtures，扩展 Go、Rust、前端与工作流对迁移与拒绝路径的覆盖。

---

## v0.3.5 - 2026-08-09

本次发布改用 GitHub Releases 恢复桌面在线更新，提供可操作的 router 启动诊断，并按启动会话归组 router 输出。

### 新增

- 按启动会话归组 router 输出，并确保最新会话的范围明确，且在 router 和桌面端重启后仍可持久保留。

### 变更

- 将 stable 桌面 updater feed 和已签名 updater 产物迁移到 GitHub Releases，同时保留 `downloads.codeasier.top` 作为 CLI 安装来源和二级发布镜像。

### 修复

- 修复 `v0.3.4` 内置的 updater channel，其原始 endpoint 当前不可访问。由于 `v0.3.4` 无法通过自身 updater 获得此修复，用户必须手动安装一次 `v0.3.5`；后续 stable 版本即可正常在线更新。
- 保留当前且经过脱敏的 router 启动诊断，提供去重、可操作的失败指引，并避免显示先前尝试留下的陈旧提醒。

### 安全与恢复

- 要求 stable GitHub Release 单调推进，并调整 recovery 发布顺序，确保可下载的 GitHub 产物先就绪，再推进二级镜像。

### 测试

- 扩展 Go、前端、Rust 和工作流覆盖，验证 updater 发布、启动诊断、提醒时效性和会话级日志持久化。

---

## v0.3.3 - 2026-08-01

本次发布新增按单 Agent 安全清理 CodeasierRouter 托管设置，引入分层桌面开发工作流，统一 CodeasierRouter 品牌，并在应用关闭到托盘时保留 macOS 全屏 Space。

### 新增

- 新增独立的 cleanup 预览与写入流程，用于移除单个 Agent 中由 CodeasierRouter 托管的 provider、model 和文件凭据设置，同时保留无关用户配置、桌面端全局 API key 与历史备份。
- 新增仅限浏览器的 mock 开发模式、已有 Tauri sidecar 复用和一次性真实 Agent 配置路径，并让生产构建拒绝打包 mock 代码。

### 变更

- 在 provider 展示、model-config 导出与 schema 元数据、桌面诊断和桌面发布产物中统一使用 CodeasierRouter 名称，同时保留兼容性敏感的内部标识符。

### 修复

- macOS 关闭到托盘时先隐藏应用再隐藏窗口，使全屏窗口保留其 Space，且不改变 Windows 或 Linux 的关闭顺序。

### 安全与恢复

- Cleanup 要求可信 sidecar 所有权，使用签名 revision 绑定无 key 预览，在托管状态漂移后要求确认，通过私有事务备份和支持删除的 journal 执行恢复，并在投递结果不确定后要求重新预览。

### 测试

- 扩展 Go、前端、Rust 和工作流覆盖，验证 cleanup 所有权、revision、文件竞态、备份与回滚恢复、不确定投递、响应式交互、mock 隔离、命名一致性和原生托盘顺序。

---

## v0.3.4 - 2026-08-02

本次发布新增签名整包桌面更新，确保验证包可启动，并优化桌面布局与微交互。

### 新增

- 为全部六个桌面目标新增 stable channel 更新：启动时静默检查，设置中可手动检查；用户确认后才安装并重启经过 updater 签名的完整桌面包，其中包含 manager/router sidecar，且不改变 CLI updater 路径。

### 变更

- 优化支持视口尺寸下的桌面间距、响应式布局、设置页呈现和交互反馈。

### 修复

- 通过提供稳定的应用元数据和安全启动路径，确保仅用于验证的桌面包可以启动，且不影响正式发布流程。

### 安全与恢复

- 要求 Tauri updater 签名和来自 `downloads.codeasier.top` 的 stable SemVer feed；updater 签名与 Windows/macOS 平台签名及 notarization 相互独立。

### 测试

- 扩展前端、Rust 和工作流覆盖，验证在线更新状态、签名、产物、验证包启动、响应式交互和布局回归。

---

## v0.3.2 - 2026-07-29

本次发布恢复桌面应用关闭到托盘时符合预期的 macOS 焦点行为，并提升 Agent 配置发现过程与表单的可读性。

### 修复

- macOS 主窗口关闭到托盘时取消激活应用，让先前应用重新获得焦点；从托盘恢复或再次启动时，先重新激活应用再恢复窗口。
- 未显示编辑器时居中呈现 Agent 发现与执行状态，已有编辑器时将活动操作保留在粘性状态栏中，同时移除装饰性请求标记并增大配置字体，改善高分辨率显示器上的可读性。

### 测试

- 扩展原生托盘关闭与激活覆盖，以及 Agent 状态位置、响应式布局、标记移除和配置字体的前端回归覆盖。

---

## v0.3.1 - 2026-07-28

本次发布提升桌面端布局密度与状态辨识度，移除不可靠的 Agent CLI 安装探测，并让认证模型发现过程清晰呈现处理中状态。

### 变更

- 移除 Agent CLI 安装探测及桌面状态；protocol v4 保留兼容字段，并固定返回 `detected=true` 和 `command=""`。
- 收紧受支持 viewport 尺寸下的桌面端间距，简化功能区标题，并用交通灯指示器替换 router 状态码表盘。

### 修复

- Agent 面板初始化认证模型发现时显示处理中状态，避免面板看似处于空闲状态。

### 测试

- 更新 manager 与桌面端覆盖，验证固定的 Agent 兼容字段、模型发现进度、响应式布局密度、router 状态指示器和 occupant focus 恢复。

---

## v0.3.0 - 2026-07-28

本次发布新增桌面端 Agent 凭据持久化、Agent 状态总览和持续的单 Agent 配置面板，同时将管理契约推进到 protocol v4，并强化 router 启动及权限感知的端口冲突恢复。

### 新增

- 新增由私有桌面凭据存储支持的 API 密钥页面，用于管理一个全局 Agent API key。Webview 只能读取摘要；Rust 仅在认证发现时按需加载明文，并在写入前立即重新加载。
- 新增 Agent 总览，以独立卡片展示 Claude Code、OpenCode 和 Codex；CLI 安装状态与配置文件存在性、可写性和有效性分别呈现，同时允许在目标可写时预先生成配置。
- 新增持续的单 Agent 面板：写入成功后保持打开，保护未保存草稿，支持手动或经原生 focus 节流触发的外部状态刷新，并要求显式解决冲突，不轮询或在后台重写文件。

### 变更

- 将匹配的 router、manager、setup、release metadata 和桌面端管理契约推进到 protocol v4；仍拒绝混合 generation。
- 围绕结构化恢复 action/reason 重构端口冲突处理，提供有界 Windows Service/Linux systemd supervisor 标识、明确的人工操作引导，以及终止后的重新占用采样观察。

### 修复

- 保留经过脱敏的 router 启动前诊断，在启动被拒绝后协调桌面状态，并允许存在无关陈旧 CLI state 时正常启动。
- Windows 已知其他用户 SID 时不再降级为仅 PID 恢复；身份不可读时要求终止权限预检，并保持 supervisor 恢复不提权且安全失败。
- 保持空 preview collection 的正确类型，并序列化 router 生命周期操作，避免重叠的启动、停止和退出请求破坏桌面状态。

### 测试

- 新增桌面端回归覆盖，验证凭据生命周期与清零边界、Agent 总览无障碍、持续面板草稿、刷新冲突、flow 清理、写后 reload 和退出保护。
- 扩展原生及跨平台覆盖，验证启动诊断、陈旧发现状态、supervisor 分类、权限预检、终止证据、重新占用采样、稳定错误和 protocol-v4 产物一致性。

---

## v0.2.1 - 2026-07-24

本次发布优化桌面端导航与 Agent 展示，改进可读性和滚动行为，并在桌面端所属 router 启动失败时保留有界且经过脱敏的诊断信息。

### 新增

- 新增可折叠桌面端侧栏并持久化用户偏好，同时确保紧凑图标栏仍可访问全部功能区。

### 变更

- 压缩 Agent 选择卡片，新增 Claude Code、OpenCode 和 Codex 官方 Logo，并统一面向用户的 `OpenCode` 名称，不改变内部标识符或配置路径。

### 修复

- 增大 Agent 配置标签、提示、模型标识符和控件的尺寸，提升可读性。
- 在桌面和移动布局中保持桌面端 tab header 固定，并将滚动限制在内容区域。
- 保留 router 启动失败时有界且经过脱敏的输出，包括 Windows 立即退出和继承 handle 的场景；通过 router 状态和运行日志提供诊断信息，同时避免混入外部 CLI router 的输出。

### 测试

- 新增桌面端回归覆盖，验证侧栏折叠及偏好持久化、配置文字、控件尺寸、滚动归属和失败日志导航。
- 扩展 manager lifecycle 和 app 测试，覆盖启动输出排空、清理、脱敏、日志合并和 Windows 立即退出行为。

---

## v0.2.0 - 2026-07-23

本次发布在 manager、安装脚本和桌面应用中引入经过认证、由模型目录驱动的 Agent 配置，并提供不可变构建 preset、显式恢复流程，以及针对模型可用性、授权和敏感配置状态的 fail-closed 处理。

### 新增

- 新增经过认证的 `GET /v1/models` 发现，以及 Claude Code、opencode 和 Codex 共用且兼容全部 endpoint 的模型目录。
- 新增 protocol-v2 `agent.models`/`agent.render`、无 key 规范 model config、Agent 原生选项、脱敏 render/preview、写入时目录刷新、托管所有权状态，以及漂移/Codex-auth 批准。
- 为每个显式 Claude 选择新增可选显示名称和规范 `context: "1m"`。规范与目录身份始终使用 base model ID；仅在 Claude 渲染边界追加 `[1m]`，不推断能力，也不管理 `CLAUDE_CODE_DISABLE_1M_CONTEXT`。
- 为 manager 二进制新增不可变、无 key 的构建 preset。Protocol v2 现在会在对每个已请求 Agent section 独立执行认证校验后，返回稳定的 `preset.model_config` 和 `preset.unavailable_agents` object。
- 新增仅供 manager 使用的 `SIMPLIFY` 构建策略。未设置/空值和 ASCII 大小写 boolean 会在编译前规范化；默认 `True` 排除包含 ASCII `/` 的有效 ID，`False` 保留全部有效 ID。
- 新增需单独批准的桌面端备份并重建恢复，仅适用于严格符合条件的语法无效 Claude Code、opencode 和 Codex 配置。语法有效、目标不安全或事务恢复未解决时仍不符合条件。

### 变更

- Shell、PowerShell 和桌面端改为 key-before-discovery，对每个 Agent 使用可编辑的 `existing > preset > empty` 初始化，省略未设置可选字段，并取消静态/cache 模型 fallback。显式 `--model-config` 和桌面导入仍是完整替换。
- 精确调整自动选择行为：只有精确 ID 通过当前认证目录校验的可见构建 preset 才能初始化表单。仍禁止选择第一个模型、使用模型名称或能力 heuristic、部分修复 preset、替换模型和运行时 fallback。
- Claude 改为 managed `env` merge；opencode 改为精确选择的 provider 目录；Codex 从历史 `custom` provider 迁移到专用 `mtls-router`，并单独批准 file-backed API-key auth。
- 检测现在只描述本地结构完整性；当前授权只能由模型发现和写入时刷新证明。
- 将经过校验、去重、数量限制、排序和构建过滤的目录作为 protocol token/result、existing 与 preset 可用性、导入、预览和写入时刷新的权威依据。过滤发生在完整校验之后，因此隐藏位置的 malformed ID 仍返回 `MODEL_RESPONSE_INVALID`，全部被过滤时返回 `MODEL_CATALOG_EMPTY`，刷新时模型消失仍会安全失败。
- Rebuild 不再对 malformed 输入执行保留 merge，而是渲染纯托管文件：Claude 只保留托管 `env`，opencode 在已批准路径变为 strict JSON，Codex 同时替换 `config.toml` 和 `auth.json`。安装脚本 Agent 命令仍只支持 merge，不提供强制覆盖 fallback。

### 安全与发布

- 新增私有签名 catalog/revision state、共享操作 lock、事务 sidecar/备份、兼容性 revision pin，以及拒绝混合 protocol generation 的 release preflight。
- 明确 Agent 文件与批准的备份可能含 key，而 model config、token、sidecar、日志、诊断和 protocol result 不含 key。
- 新增可选 `AGENT_MODEL_PRESET_BASE64` release input，并提供 preflight 校验和相同的 standalone/desktop manager 注入。无效非空输入会让 manager 启动失败且不泄漏内容；空输入有效，router binary（包括 desktop router sidecar）绝不会收到 preset 数据。
- Release 构建会在编译前规范化 `SIMPLIFY`，并只向 standalone 和 desktop manager 注入同一个值。它不是 router/运行时偏好，也不会改变 proxy 路由支持。
- Rebuild 会在替换前逐字节备份完整已批准集合中的每个现有文件。成功结果只报告敏感备份路径而不显示内容；备份失败不修改目标，之后失败会执行事务 rollback，无法证明恢复完成时会禁用后续写入。

---

## v0.1.8 - 2026-07-16

本次发布改进 Windows 桌面端进程约束，确保 CodeasierRouter 启动的 router 不会在所属桌面会话结束后继续运行，也不会留下可见的控制台窗口。

### 修复

- 将 Windows 桌面端启动的 router 纳入关闭即终止的 Job Object，并在所属 manager 会话结束时停止该 router。
- 将生产环境 Windows 桌面构建标记为 GUI 应用，使启动 CodeasierRouter 时不再打开控制台窗口。

### 测试

- 新增 Windows 生命周期测试，覆盖挂起状态启动进程、Job Object 配置，以及进程约束关闭时终止 router。
- 新增 Windows GUI subsystem 的 release 包校验和 manager 会话清理测试。

---

## v0.1.7 - 2026-07-15

本次发布取代未发布的 `v0.1.6` tag。由于 fallback Intel macOS bundle sealing 失败，`v0.1.6` Release workflow 未创建 GitHub Release；该 tag 保持不变以便审计。

### 修复

- 修复 fallback macOS 打包：在 bundling 前对内嵌 router 和 manager sidecar 执行 ad-hoc 签名，再签名生成的 desktop executable，最后 seal 应用 bundle。
- fallback 签名保持显式且非递归，使包校验能够继续比较已打包 sidecar 与其已签名源文件的哈希。

### 测试

- 扩展 release workflow 断言，强制 fallback macOS 按依赖顺序签名，并继续拒绝递归 bundle 签名。

---

## v0.1.6 - 2026-07-15

本次发布简化了 CodeasierRouter 桌面界面，并强化 fallback macOS 应用打包流程，确保未签名构建在组装 DMG 前仍具备有效的 bundle 结构。

### 变更

- 简化桌面 router 页面、导航、设置入口和状态展示，降低视觉密度并突出主要 router 控制项。

### 修复

- 在创建 DMG 前对 fallback macOS 应用 bundle 执行 ad-hoc 代码签名，确保缺少 release 签名凭据时，修改后的 bundle 仍得到正确 sealing。

### 测试

- 更新桌面 UI 测试，以覆盖精简后的 router 使用体验。
- 扩展包校验和 release workflow 回归测试，覆盖 fallback macOS bundle sealing。

---

## v0.1.5 - 2026-07-15

本次发布更新了 CodeasierRouter 桌面界面，并改进 macOS 安装和托盘集成。即使 manager 进程的 PATH 中看不到受支持的 CLI 可执行文件，现在仍可配置 Agent；release 发布流程也新增受控恢复路径和更严格的产物校验。

### 新增

- 新增受控 release 恢复 workflow，可复用与失败 tag 构建匹配且已经验证的产物，无需移动或重写 release tag。
- 新增原生 macOS 托盘 template 资源，具备 Retina 尺寸和透明安全边界。

### 变更

- 重新设计桌面界面，在导航、router 控制、Agent 配置、日志和设置中采用统一的暖米色与橙色视觉体系。
- Claude Code、opencode 和 Codex 配置目标不再依赖 CLI 检测结果，同时继续将可执行文件路径保留为可选诊断信息。
- 将确定性的 release 组装逻辑提取到共享打包脚本，供正常发布和恢复发布共同使用。

### 修复

- 为 macOS DMG 添加 `Applications` 快捷方式，并新增包检查以拒绝缺失或指向错误位置的快捷方式。
- 将密集的 macOS 托盘字母图标替换为稳定的原生 template 图标，使其适配浅色和深色菜单栏渲染。
- 强化失败 release 的恢复流程，包括恢复 draft、显式指定仓库、使用正确的 GitHub 上传端点、精确校验产物清单、重新验证 tag SHA，以及防止 latest 版本降级。

### 测试

- 扩展 release workflow 和打包回归覆盖，验证恢复安全性、确定性组装和精确产物清单。
- 新增 CLI 缺失场景下的 Agent 检测/配置测试，以及 macOS 包和托盘检查。

---

## v0.1.4 - 2026-07-13

本次发布引入 CodeasierRouter，即基于 Tauri 2 的桌面控制面板和共享管理服务，同时强化 CLI router 的 TLS、流式传输、后台进程、安装和进程身份行为。Release tooling 现在会为全部六个受支持的操作系统/架构目标构建并检查原生桌面包及匹配的 router/manager 产物。

### 新增

- 新增 Tauri 2 桌面控制面板，提供当前用户 router 生命周期管理、独立进程/上游健康状态、托盘操作、默认登录时启动、有界日志、诊断、设置和中英文界面。
- 新增经过验证的架构专用 `mtls-router-manager` 和凭据注入 `mtls-router` 桌面 sidecar，提供构建期/运行时哈希与架构校验，以及 manager version/target/deployment/protocol handshake。
- 新增安全的外部 CLI router 复用、`127.0.0.1:19099` 未知占用冲突处理、stale 进程身份保护和 degraded/stale 健康显示。
- 新增 Claude Code、opencode 和 Codex 检测、结构化预览、敏感备份、原子事务写入、陈旧预览拒绝，以及共享 Go manager 提供的回滚/恢复。
- 新增双语桌面操作和故障排查指南，覆盖安装、首次启动、Agent 安全边界、卸载、凭据轮换和包验证。

### 变更

- 将 router 生命周期和 Agent 文件管理提取到 `mtls-router-manager serve`，由桌面应用和安装脚本 wrapper 共享串行 line-delimited JSON stdin/stdout protocol。
- CLI release 安装改为把 router 和 manager 作为一组匹配二进制共同 staging、验证、安装并记录 receipt。
- 移除 `MTLS_ROUTER_OPENAI_API_KEY`。交互式 setup 隐藏读取 key；自动化必须先预览，再只通过 manager stdin 发送携带临时 key 的 `agent.write`。

### 修复

- 拒绝非 HTTPS upstream URL，并将配置的最低 TLS 版本一致应用于启动探测、`/health` 和代理上游流量。
- 保持访问日志链路中的即时响应流式传输，并让代理请求处理继续使用 reverse proxy 的直接流式链路，不引入透传 request body wrapper。
- 防止 detached 子进程继承 backend 模式并递归创建进程。
- 强化 router 停止和安装事务对缺失、陈旧或不匹配的进程身份与 release 产物状态的 reconciliation。
- 新的健康快照到达后清除可恢复的桌面 router 错误提示，同时保持 sidecar 完整性失败的 fail-closed 行为。

### 安全

- 桌面/manager 状态、日志、诊断、protocol 响应、进程参数和环境变量不会有意保留 Agent API key。Agent 自有文件和显式批准的恢复备份仍是持久化边界，必须按敏感数据保护。
- 明确记录分发二进制中共享内嵌客户端私钥可被提取，必须通过完整替代 release 和服务端吊销进行轮换。
- 卸载会保留 Agent 文件、敏感备份、日志和状态。Windows 安装器集成必须移除当前用户 autostart；macOS/Linux 用户必须执行**准备卸载**、等待应用退出，再删除应用。

### 测试

- 扩展 Go、shell、React、Rust 和 workflow 覆盖，验证 TLS policy、流式传输、后台子进程状态、进程身份、manager protocol、Agent 配置事务、桌面编排、包检查和签名状态报告。

### Release 状态

- CI 和 release workflow 现在会为全部六个目标构建原生桌面包：Windows x86_64/arm64 NSIS、macOS Intel/Apple Silicon DMG，以及 Linux x86_64/arm64 AppImage。每个匹配的目标 runner 都会执行强制包检查。Release job 仅在签名凭据完整时签名 Windows/macOS 包，仅在额外 Apple 凭据完整时 notarize/staple macOS 应用，并为每个目标生成一个明确的状态文件。包检查不会安装或启动应用，因此目标 runner 上成功安装/启动的独立证据仍是 release gate。

---

## v0.1.3 - 2026-07-10

本次发布重点提升 release 安装可靠性和代理行为正确性。打包后的安装脚本默认指向可访问的下载服务器；代理移除了不再使用的流式检测预读路径；客户端请求体读取失败会正确返回 bad request；`/health` 现在会按运行时配置探测实际上游目标。

### 变更

- 简化代理请求处理，移除未使用的流式检测预读路径，同时保留反向代理直接流式转发行为。
- 调整 release 打包安装脚本默认值，使安装器默认从配置的发布服务器地址下载二进制文件。

### 修复

- 修复打包安装脚本使用下载服务器直连 IP，避免部分环境下域名不可达导致安装失败。
- 修复客户端请求体读取失败的错误分类，使其返回 `400 Bad Request`，不再误归类为上游代理失败。
- 修复 `/health` 未传入运行时探测配置的问题，使健康检查指向当前配置的上游目标。

### 测试

- 新增客户端请求体读取错误分类和 health probe 配置传递的回归覆盖。
- 保持安装脚本测试覆盖与 release 下载默认值、router health 行为同步。

---

## v0.1.2 - 2026-06-21

### 新增

- 新增拆分后的安装入口命令，分别用于 router 安装和 agent 配置。
- 新增已有 opencode JSONC 配置的交互式迁移流程。
- 新增安装流程中的 router 生命周期管理命令，支持启动、停止、重启和状态类操作。
- 新增全构建产物统一注入的构建元信息：
  - version
  - commit
  - build date
- 新增内部构建信息端点：`/internal/version`。
- 新增 router listener 管理端点：
  - `/version`
  - `/health`

### 变更

- 调整 Codex CLI 安装配置，改为使用最小化 custom provider 配置。
- 更新 opencode 安装配置，使用 `/v1` base URL，并适配 JSONC 配置格式。
- 调整 Claude 和 opencode 目标的模型 ID，去掉 `cx/` 前缀。
- 更新 README，使其与当前安装脚本默认行为一致，并补充管理端点说明。

### 修复

- 修复安装流程在仅写入配置时意外启动 router 的问题。
- 修复默认日志位置，避免将 setup 日志写入安装目录。
- 修复 Windows 下 router 启动行为。
- 修复 Windows PowerShell 脚本编码和 JSON 解析行为。
- 修复 Windows 下 Codex CLI 配置匹配和认证文件生成问题，包括无 BOM 的 `auth.json` 输出。
- 加强安装脚本中 router 生命周期命令的稳定性。

### 测试

- 更新非交互式安装参数流程的 shell 测试。
- 扩展 PowerShell JSON 处理和生命周期相关行为的安装脚本测试覆盖。

---

## v0.1.1 - 2026-06-19

### 新增

- 新增 macOS/Linux 和 Windows 一键安装脚本：
  - `setup.sh`
  - `setup.ps1`
- 安装脚本支持自动下载当前平台和 CPU 架构对应的最新 release 二进制文件。
- 新增交互式配置向导，支持配置以下本地 agent：
  - Claude Code
  - opencode
  - Codex CLI
- 修改 agent 配置前会自动备份已有配置文件。
- 新增后台运行模式：`-backend`。
- 新增日志文件参数：`-log`。
- 新增后台模式和日志路径环境变量：
  - `MTLS_BACKEND`
  - `MTLS_LOG`
- 新增跨平台后台进程启动支持：
  - Unix/macOS/Linux 使用独立进程会话
  - Windows 使用 detached process 创建方式
- 新增安装脚本测试套件。
- 新增 PowerShell 安装流程测试。
- 新增 `make test-shell`，用于运行 shell 安装脚本测试。
- 新增维护者构建和发布文档：`docs/BUILD.md`。

### 变更

- 更新 README，补充一键安装、手动下载、Windows 使用、后台模式和 agent 配置说明。
- 将详细构建和发布说明从 README 移动到 `docs/BUILD.md`。
- CI 新增 shell 安装脚本测试。
- 改进 meta flag 处理，使运行时参数可以正确透传。
- 补充 Windows release 使用方式和生产环境服务托管建议。

### 修复

- 修复 `-backend`、`-log` 等运行时参数的解析问题。
- 修复 Windows 安装向导行为，使其与 Unix 安装流程更一致。
- 修复 Windows 下 agent 配置行为。
- 收紧后台启动集成和日志文件处理。

### 测试

- 新增后台参数处理和日志行为的 Go 测试。
- 新增配置字段的 Go 测试。
- 新增 `-version`、`-help` 和运行时参数处理测试。
- 新增安装脚本测试，覆盖 clean setup、latest version detection、target selection、Claude Code、opencode、Codex CLI 和 PowerShell 流程。

---

## v0.1.0 - 2026-06-18

### 新增

- `mtls-router` 首个发布版本。
- 新增单二进制本地反向代理，用于将本地 plain HTTP 流量转发到上游 HTTPS mTLS 服务。
- 新增通过构建期 linker variables 嵌入证书和配置的能力：
  - `main.clientCertPEM`
  - `main.clientKeyPEM`
  - `main.upstreamCAPEM`
  - `main.upstreamURL`
  - `main.version`
- 新增本地 HTTP 监听，默认地址为 `127.0.0.1:19099`。
- 新增基于嵌入式客户端证书、私钥和上游 CA 的 mTLS transport。
- 启动时会先探测上游健康状态，成功后才开始接受本地流量。
- 新增请求转发到配置的上游 URL。
- 新增透明请求体流式转发。
- 新增 Server-Sent Events 响应处理，并保留适合流式传输的响应头。
- 新增对包含 `"stream": true` 的 JSON 请求的流式请求检测。
- 新增结构化访问日志。
- 新增 `SIGINT` 和 `SIGTERM` 优雅退出。
- 支持通过参数、环境变量、构建期值和默认值进行运行时配置。
- 新增本地开发构建脚本：`scripts/build.sh`。
- 本地开发构建支持自动生成占位证书文件。
- 新增 GitHub Actions CI workflow。
- 新增 GitHub Actions release workflow。
- 新增 Linux、macOS、Windows 的 amd64 和 arm64 release 交叉编译。
- 新增 Docker 支持：`Dockerfile`。
- 新增 systemd 服务单元：`systemd/mtls-router.service`。
- 新增 README、设计文档、实现计划文档和 MIT license。

### 配置

- 新增配置优先级：参数 > 环境变量 > 构建期值 > 默认值。
- 新增环境变量：
  - `MTLS_LISTEN_ADDR`
  - `MTLS_UPSTREAM_URL`
  - `MTLS_TLS_MIN`
  - `MTLS_TIMEOUT`
  - `MTLS_DEBUG`
- 新增运行时参数：
  - `-listen`
  - `-upstream`
  - `-tls-min`
  - `-timeout`
  - `-debug`
  - `-version`
  - `-help`
  - `-h`

### 测试

- 新增证书加载与校验单元测试。
- 新增配置加载与校验单元测试。
- 新增上游健康探测单元测试。
- 新增日志辅助函数单元测试。
- 新增反向代理 director、错误处理、响应修改、流式检测和 mTLS transport setup 相关单元测试。
