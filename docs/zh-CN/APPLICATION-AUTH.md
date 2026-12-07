# 应用层认证（开发中）

新认证服务目标为 `https://gateway.codeasier.top`。Router 会话负责 GitCode 组织成员准入，原有模型 API key 继续负责模型权限、额度与计费，两类凭据必须同时有效。现有 `relay.codeasier.top` 与 `enroll.codeasier.top` 证书服务仍是迁移源。

本开发分支的桌面与 Rust Linux CLI 装配已切换为原生会话与固定 gateway origin。现有发布版本仍使用原有证书认证；DNS/TLS、OAuth 回调登记与生产网关部署尚待完成。新回调计划为 `https://gateway.codeasier.top/auth/gitcode/callback`。

共享 Rust `router-auth` 库实现原生登录、私有会话存储、跨进程刷新与可恢复退出。`router-core` 使用无客户端证书的 HTTPS，将会话与模型凭据分开注入，并拒绝模型请求进入认证控制面。discovery、模型/用量查询及工作台在发送模型 API key 前，联合检查原生宿主选择的认证代际、deployment、管理协议与记录的 OS 进程身份；`per_user_mtls/1` 与 `gitcode_oauth/1` 不兼容。会话模式 `/health` 保持 HTTP 200，仅报告无秘密生命周期状态和远端撤销待办。桌面/CLI 构建不再读取证书/CA 输入或生成占位身份，保留 updater/平台签名与 CLI provenance 保护，真实安装包验收仍待完成，见[构建说明](BUILD.md)。[Linux CLI](LINUX-CLI.md) 提供 `login [--no-browser]`、只读 `auth status`、`logout` 与前台 `serve`，旧证书命令仅输出迁移提示。

## 桌面登录

选择「连接 GitCode 账号」，在浏览器核对界面显示的短码并批准登录；无法自动打开浏览器时，复制显示的验证链接。原生宿主独立于 WebView 完成兑换、刷新及取消/撤销待办恢复，界面重载后可恢复未完成的确认。「取消登录」先本地停用本次事务，迟到结果不能使其重新生效。

门控区分登录过期/被拒绝、需重登、确认非成员、认证暂不可用与远端退出待完成。「更新与诊断」可在未认证时打开设置，运行日志和支持包导出仍可使用；设置中也可退出账号。切换账号或退出不会删除模型 API key，也不会修改 Agent 配置；既有 preview/revision 与未保存草稿保护保持有效。

会话私有状态位于 `auth/state.json`，独立于旧 `identity/`，不会自动删除旧目录或将证书兑换成会话。不可读或未知状态不自动重置；损坏状态下仍可使用本地管理端点并显示健康降级，模型请求则被拒绝。应先导出诊断，再按受控恢复指南处理，避免覆盖私有状态。离线退出明确显示本地停用、远端撤销待完成，直到原生清理成功。本地自动化与浏览器 mock 验证不替代真实 OAuth、原生平台或生产迁移验收。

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

现有生产证书服务见[领证运维](ENROLLMENT-OPERATIONS.md)。[English](../APPLICATION-AUTH.md)。
