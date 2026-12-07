# router-core

共享 HTTP/1 流式代理、rustls/ring 和独立 supervisor，不含 Tauri/GUI。

`src/router_core/` 保留原模块布局；桌面 `router_core/mod.rs` 为重导出。

| 文件 | 职责 |
|---|---|
| `tls.rs` / `connect.rs` | 个人身份快照与新会话模式；后者使用正常平台服务端验证、无客户端证书，并固定 gateway 受众；旧模式按 generation 缓存不可变 TLS |
| `startup.rs` / `supervisor.rs` | 配置/绑定/独立 runtime、并发/首包超时、panic/退出；个人模式无证仍启动管理 |
| `proxy.rs` | 请求/响应流式、取消、无发送后重放；新会话模式发送前取票、清理后注入独立会话、保留业务 key、拒绝认证头歧义及控制面路径，并区分可信网关信号 |
| `handlers.rs` | 精确 `/version`/`/health`；代码拥有的认证代际，health 恒 HTTP 200，会话模式仅附生命周期状态和远端撤销待办标记 |
| `probe.rs` | 独立探测预算，区分可信网关证书拒绝标记与业务 key 错误 |
| `stack.rs` / `config.rs` | 锁定栈、TLS floor、配置优先级与安全 URL/监听校验 |
| `parity.rs` / `personal_tests.rs` | 冻结 Go 合同与个人模式的有意差异、热切换/停用/在途 SSE |
| `session_tests.rs` | 无客户端证书 HTTPS、双凭据/错误来源隔离、上传/SSE、无登录管理、固定 origin 与认证标记 |

个人请求在 blocking pool 读取本地快照，不访问 GitCode/控制面数据库。新请求捕获一代配置，已发流保持原连接；过期/停用不能借缓存复用。精确管理端点绕过业务饱和/超时，保持独立 health 处理。

静态合成材料模式仅用于历史对照/底层装配；本分支桌面/CLI 使用 `TlsMaterials::from_session`，`from_identity` 保留为旧 mTLS 对照。`test-support` 仅服务跨 crate 合成 TLS 测试。验证 `cargo test -p router-core --locked`，实际网关撤销/连接语义另由 Go 真实 nginx 测试覆盖。

`TlsMaterials::from_session` 已接入本分支桌面/CLI，但构建发布与生产迁移仍需独立完成。该模式管理端点无登录仍启动，探活以只读 access 查询精确 `/auth/session`，仅 HTTP 200 算认证探活成功；不因探针超时启动/遗弃 refresh。`BuildInfo::with_session_auth` 产生代码拥有的 `gitcode_oauth` 标记，`upstream_auth()` 向宿主提供封闭的预期代际；旧 `per_user_mtls` 保持独立。`/health.auth` 仅含 `status` 和可读取时的 `remote_revocation_pending`，私有状态不可读时 status 为 `unavailable`；不返回账号、token 或登录证明，认证故障与代理饱和下仍 HTTP 200。
