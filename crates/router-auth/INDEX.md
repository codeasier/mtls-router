# router-auth

桌面与 Linux CLI 共用的应用层会话客户端，不依赖 GUI、密钥环或模型 API key。固定 origin 为 `https://gateway.codeasier.top`；桌面与 CLI 已接入原生会话与 HTTPS 装配，尚未代表生产发布或网关部署。

| 文件 | 职责与关键导出 |
|---|---|
| `src/lib.rs` | 固定 origin/protocol、封闭 `AuthError` 与导出 |
| `src/wire.rs` | Go/Rust 会话 DTO、受众/身份/期限校验、S256 登录 DTO；含凭据类型不实现 Debug，亦不公开给 IPC |
| `src/store.rs` | `AuthStore`，独立 `auth/` 状态、generation、私有原子文件、状态/登录/刷新/清理分锁、持久刷新/兑换意图与有界待办；`for_runtime` 延后状态读取，`open` 立即验证，所有实际读写均校验 |
| `src/client.rs` | `NativeClient`，正常公信 HTTPS、不跟随重定向/隐式重试、登录/轮询/刷新/退出；`recover` 在操作锁下识别中断事务，`maintain`/`run_maintenance` 驱动原生恢复/轮询/刷新/清理及有界退避；无秘密 `AuthSummary` 和不可序列化 `AccessGrant` |
| `src/tests.rs` | 真实跨进程写入/单次刷新、离线退出、迟到结果、丢响应/写失败、未知 schema、秘密出口与真实 Go HTTPS driver |

## 不变量

- 登录和刷新响应的有效期上限允许 90 秒时钟偏差，已过期的访问凭据仍拒绝。提前 120 秒刷新；访问凭据已覆盖家族绝对期限时不重复定时轮换，刷新不延长家族期限。
- 时间校验失败返回 `AUTH_CLOCK_SKEW`。为兼容 0.6.4，schema 1 落盘为 `SessionExpired`，私有 `auth/clock-skew.generation` 仅记录代际。仅同代、无活跃或待登录会话的过期状态可显示该诊断；标记缺失或不可读不影响认证事务。

- 私有状态位于用户数据目录下 `auth/state.json`，与旧 `identity/`、`credentials.json` 分离；复用 [router-identity](../router-identity/INDEX.md) 的权限/文件锁/原子替换，不读取证书或 API key。
- access/refresh/verifier 使用 `Zeroizing`；秘密 DTO 不公开、不 Debug、不经 IPC。状态锁不跨网络等待；刷新与登录各自跨进程串行，退出先本地停用且不等待刷新网络锁。
- 刷新/最终兑换前先持久化进行中标记；进程退出或响应丢失后不重用旧 refresh/兑换证明重取票，转需重登和有界取消/撤销待办。迟到结果仅进入远端撤销，不覆盖新 generation。
- 待办各上限 32；开始新操作前保留迟到响应空间，不丢弃仍有效的撤销凭据。未知/损坏 schema、受众错配、权限错误不自动清空。
- `current_grant` 是只读探活接口，不触发刷新；模型请求使用 `access_token`，发送正文前得到完整代际快照，旧响应反馈不能覆盖新代际。
- 活跃刷新对 UI 显示 `refreshing` 而非强制重登；宿主启动/维护通过 `recover` 取得操作锁后再判断标记是否已中断，不抢占其他进程正在进行的刷新。
- 原生维护不依赖 WebView 状态轮询或模型请求；兑换失败/未知结果不会由下一轮维护重放，取消后不会恢复登录。状态损坏不自动重置，运行时仍允许启动本地管理监听，业务取票失败关闭准入。
- 正常编译只有固定生产 origin；HTTPS 解析/合成根与临时端口仅在 `cfg(test)` 内。生产 TLS 使用平台服务端证书验证，无客户端证书、专用 client-auth CA 或跳过校验。

验证：`cargo test -p router-auth --locked`。共享 [protocol.json](../../testdata/router-auth-v1/protocol.json) 同时由 Go 消费。真实 HTTPS driver 默认 ignored，必须由 `MTLS_TEST_RUST_AUTH=1 go test ./internal/routerauth -run TestRustNativeSessionInterop -count=1 -v` 显式驱动，不以 skipped 代替互操作验收。
