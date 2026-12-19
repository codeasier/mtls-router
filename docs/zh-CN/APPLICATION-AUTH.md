# 应用层认证（开发中）

新认证服务目标为 `https://gateway.codeasier.top`。Router 会话负责 GitCode 组织成员准入，原有模型 API key 继续负责模型权限、额度与计费，两类凭据必须同时有效。现有 `relay.codeasier.top` 与 `enroll.codeasier.top` 证书服务仍是迁移源。

本开发分支的桌面与 Rust Linux CLI 装配已切换为原生会话与固定 gateway origin。现有发布版本仍使用原有证书认证；DNS/TLS、OAuth 回调登记与生产网关部署尚待完成。新回调计划为 `https://gateway.codeasier.top/auth/gitcode/callback`。

共享 Rust `router-auth` 库实现原生登录、私有会话存储、跨进程刷新与可恢复退出。`router-core` 使用无客户端证书的 HTTPS，将会话与模型凭据分开注入，并拒绝模型请求进入认证控制面。discovery、模型/用量查询及工作台在发送模型 API key 前，联合检查原生宿主选择的认证代际、deployment、管理协议与记录的 OS 进程身份；`per_user_mtls/1` 与 `gitcode_oauth/1` 不兼容。会话模式 `/health` 保持 HTTP 200，仅报告无秘密生命周期状态和远端撤销待办。桌面/CLI 构建不再读取证书/CA 输入或生成占位身份，保留 updater/平台签名与 CLI provenance 保护，真实安装包验收仍待完成，见[构建说明](BUILD.md)。[Linux CLI](LINUX-CLI.md) 提供 `login [--no-browser]`、只读 `auth status`、`logout` 与前台 `serve`，旧证书命令仅输出迁移提示。

## 桌面登录

选择「连接 GitCode 账号」，点击「复制授权码」，在浏览器中粘贴并登录 GitCode，核对账号、组织和设备后批准。只输入自己客户端显示的授权码。输错 5 次后需从客户端重新发起。无法自动打开浏览器时，复制显示的验证链接。原生宿主独立于 WebView 完成兑换、刷新及取消/撤销待办恢复，界面重载后可恢复未完成的确认。「取消登录」先本地停用本次事务，迟到结果不能使其重新生效。

门控区分登录过期/被拒绝、需重登、确认非成员、认证暂不可用与远端退出待完成。「更新与诊断」可在未认证时打开设置，运行日志和支持包导出仍可使用；设置中也可退出账号。切换账号或退出不会删除模型 API key，也不会修改 Agent 配置；既有 preview/revision 与未保存草稿保护保持有效。

会话私有状态位于 `auth/state.json`，独立于旧 `identity/`，不会自动删除旧目录或将证书兑换成会话。不可读或未知状态不自动重置；损坏状态下仍可使用本地管理端点并显示健康降级，模型请求则被拒绝。应先导出诊断，再按受控恢复指南处理，避免覆盖私有状态。离线退出明确显示本地停用、远端撤销待完成，直到原生清理成功。本地自动化与浏览器 mock 验证不替代真实 OAuth、原生平台或生产迁移验收。

## 升级与并存

1. 核对已安装客户端版本与认证代际。当前已发布个人 mTLS 版本与本会话分支属于不同通道，开发构建不等于已有迁移 release；等待已验证安装包及运维已验收网关。
2. 桌面先保存或明确放弃 Agent 草稿，审阅整包更新与签名/状态，安装匹配平台的完整包。保留应用数据、API key、Agent 文件和 `identity/`，新原生运行时使用独立 `auth/`；不要编辑安装元数据强行兼容。
3. 重新通过 GitCode 登录。设备证书不是 Router 会话，不会兑换成会话。登录后复查 models、usage 和工作台。loopback listener 不变时 Agent URL 不变；主动改监听后须重新 preview/write，不能静默重写。
4. Linux CLI 按 [Linux CLI](LINUX-CLI.md) 同用户服务替换流程操作。桌面仅复用记录的 OS 身份、deployment、协议与认证代际均匹配的 CLI；同为 v4 的 mTLS router 仍不兼容。只通过 supervisor 停止独立核实且属于自己的进程。
5. 观察窗口保留旧版下载、updater 及受保护 relay/enroll 通道。新客户端仅使用固定 gateway，不接受用户任选 origin，不回退旧证书或仅 key；历史 [mTLS 迁移](MTLS-MIGRATION.md)不是本次网络命令手册。

回滚由运维协调：保留兼容的新认证状态/密钥/checkpoint 与服务，或在受保护旧 mTLS 通道仍存在时受控安装已验证完整旧客户端。不要把 `auth/` 复制到 `identity/`、恢复旧会话快照、削弱网关鉴权或删除旧身份材料来强行启动。旧身份清理须在迁移和回滚证据验收后另行明确执行。

## 认证故障

| 信号 | 含义与操作 |
|---|---|
| `ROUTER_LOGIN_REQUIRED` | 在当前设备登录；单有有效模型 key 不足以准入。 |
| `ROUTER_SESSION_EXPIRED` | 原生维护可刷新时等待其完成，否则重新登录；刷新不延长 30 天家族期限，禁止重放已消费 refresh 或兑换证明。 |
| `ORG_MEMBERSHIP_REQUIRED` | 服务已确认成员资格拒绝；核对浏览器账号并联系组织管理员，换模型 key 不能取得准入。 |
| `AUTH_CLOCK_SKEW` | 网关返回的访问凭据已过期，或到期时间超出预期有效期加 90 秒。请检查时钟同步后重新登录。客户端在访问凭据到期前 120 秒开始刷新。`serve` 将认证维护失败的 UTC 时间戳和错误码写入标准错误（重定向到 `serve.log` 时可在其中查看）。 |
| `AUTH_UNAVAILABLE` | 检查网络、DNS、系统时钟及服务/提供商可用性。刷新无法建立连接时客户端保留账号并稍后重试；刷新中断且结果未知时须重新登录，不能重放可能已消费的 token。不要把故障当作已确认退组。 |
| `AUTH_LOGIN_EXPIRED` / `AUTH_LOGIN_CANCELLED` / `AUTH_LOGIN_DENIED` | 本次登录已终止；确有意图时发起新事务，旧浏览器页面批准不能使其复活。 |
| `AUTH_BUSY` / `AUTH_OPERATION_CONFLICT` / `AUTH_SLOW_DOWN` | 等待正在进行的原生操作/轮询间隔，刷新状态后再尝试，避免并发登录/刷新循环。 |
| `AUTH_STATE_INVALID` / `AUTH_STORAGE_UNAVAILABLE` | 检查所属用户、数据目录、权限和磁盘；保留状态，不删除、编辑或从旧备份恢复 `auth/state.json`，联系维护者受控恢复。 |
| `remote_revocation_pending: true` | 本地已退出，远端撤销未确认；保留私有待办，联网后由原生维护（CLI `serve` 或再次 `logout`）重试。 |
| 模型 API key/额度 HTTP 错误 | 保留业务错误，检查 key、模型权限或额度；仅凭 401/403/503 不代表 GitCode 账号退出。 |

回滚至 0.6.4 后，时钟校验失败显示为 `ROUTER_SESSION_EXPIRED`；独立的时钟诊断标记不可用时也会这样显示。请同步系统时间后重新登录，保留当前 `auth/` 目录以便完成待处理的撤销任务。

网关闭集 `X-Codeasier-Auth-Status` 仅在对应 HTTP 状态匹配时受信，模型响应不能经网关伪造该信号。模型正文开始发送后不会因认证/网络失败自动重放；已准入流可跨过期或退出完成，人工重试前先核对可能的部分执行及计费。

`/health` HTTP 200 只证明本地管理响应，不证明模型准入或提供商就绪，应读取安全的降级/认证字段；`/health`、`/version` 仍仅 loopback 可达。门控保留「更新与诊断」。只导出受支持诊断包，不打包应用目录；不要附上 `auth/`、`identity/`、凭据、Agent 备份或浏览器回调 URL。状态确实无法恢复时，先停止所有自有写进程并私有保留原件，由维护者安排远端失效和显式新私有状态位置，不能静默重置文件。另见[桌面故障排查](TROUBLESHOOTING.md)。

## 服务准备

新增服务入口为 `cmd/codeasier-router-auth`，在 Unix 服务宿主上前台运行，不加载签发私钥、设备证书或模型 API key。`init` 显式创建新实例，`serve` 要求已存在且有效的状态，二者均不会静默重置旧数据。

运行前须准备：

- 私有状态目录与独立检查点目录，均由服务账户所有、权限 0700；两者不得互相包含。
- 预先配置的 32 字节加密密钥，保存在权限 0600 的常规文件中；内容不得进入参数或环境变量。
- 权限 0600 常规文件中的服务端 OAuth secret，以及已登记的 GitCode 应用 ID/回调。默认允许组织为 `msinsight-org`，可配置预期稳定组织 ID。
- 受保护 Unix socket 目录，由服务账户所有，组/其他用户不可写；配置专用网关组与遍历权限。服务以 0660 创建 socket，内部验证接口不得公开暴露。

`init` 与 `serve` 接受 `--state-dir`、`--checkpoint-dir`、`--token-key-file`；`serve` 另接受 `--listen`（默认 `127.0.0.1:19103`）、`--gateway-socket`、`--client-id`、`--client-secret-file`、`--org-path`、`--org-id` 与 `--membership-ttl`（默认 `300s`，整数秒，范围 `0s` 至 `300s`）。每个 flag 都有 `MTLS_AUTH_` 大写下划线 env 孪生项，例如 `MTLS_AUTH_STATE_DIR`，flag 优先于 env。组织路径未设置时依次回退到 `GITCODE_ORG_PATH`、`msinsight-org`；显式空路径无效。

access 有效期 10 分钟，refresh 每次使用都轮换，同一家族共享 30 天绝对期限；已消费 refresh 被重用时撤销家族。服务端确认退出后立即禁止新请求；离线客户端必须显示远端撤销待完成。可信成员结果最多复用 300 秒，租约到期且提供商不可用时返回认证不可用，不给予无限宽限。

公共 HTTP handler 只暴露精确 `/auth/*` 端点；`/auth/internal/verify` 仅挂载到受保护 Unix listener。就绪端点为 `/auth/ready`，就绪不代表 GitCode 在线或真实登录已通过验收。服务不代理模型正文或 SSE。

## 连续性与恢复

数据库保存加密状态快照，每次数据库提交前先持久化独立检查点。状态缺失、错配、回滚，或检查点与数据库提交之间发生崩溃时，均关闭准入。startup 不会修复或认可不一致状态。

检查点须独立备份，不得把它与旧数据库一起恢复成同一份旧备份。该机制不防御服务账户恶意同时回滚两个备份域。迁移或恢复服务前先 fence 旧写主；无法证明连续性时，在新目录初始化新实例并要求全员重新登录，不通过关闭认证恢复可用性。

初始实现串行写入加密快照，上限 8 MiB，最多 10000 个未过期会话家族和 1024 个登录事务。这些是实现限制，不是生产容量测量结果。原生客户端、真实网关、OAuth 组织验证、升级路径与平台安装包须另行验收后才能生产上线。

日志、诊断与备份不得泄露 access/refresh、OAuth code/state、原生 verifier、模型 API key 或服务端 secret；数据库与密钥备份属于敏感材料，须私有保管。

部署、恢复/fencing、监控、回滚及退役归属独立运维仓 `codeasier-router-deploy-ops/monitoring` 的 `services/codeasier-router-auth/README.md` 与 `docs/operations/application-auth-runbook.md`。这些是准备流程/清单，不代表已部署或已演练；服务没有公开 metrics 或管理员 revoke/reset CLI，不能从 readiness 臆造这些能力。

现有生产证书服务见[领证运维](ENROLLMENT-OPERATIONS.md)。[English](../APPLICATION-AUTH.md)。
