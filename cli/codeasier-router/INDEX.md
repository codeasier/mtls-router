# codeasier-router

新 Linux amd64/arm64 Rust 客户端，复用[共享核心](../../crates/INDEX.md)。构建/运行无 GUI、Tauri、WebKit、密钥环或 Go 子进程。

| 文件 | 职责 |
|---|---|
| `src/main.rs` | 原生会话 login/no-browser、auth status、logout、前台 serve、version；旧 identity 命令仅迁移提示，固定 loopback、不抢端口 |
| `src/tests.rs` | 登录终态/generation、no-browser 参数、同目录状态更新热感知 |
| `build.rs` | 与桌面共享无证书构建策略、固定 origin 与版本/deployment/target；不读取信任/用户材料，不生成占位 CA |
| `tests/lifecycle.rs` | 真子进程无会话管理、OS/认证代际记录、SIGTERM、端口/lease 冲突、状态不泄密及损坏不重置 |

默认 XDG state `codeasier-router/`；私有 `auth/state.json` 与公有 `router-state.json` 分离，旧 `identity/` 不读、不转换、不自动删除。固定 `gateway.codeasier.top`，平台服务端验证、无客户端证书 transport 与 `gitcode_oauth/1` 标记同步；构建不再需要证书输入，尚不代表新版本发布或原生双架构验收。进程记录只在监听成功后原子发布，退出仅清理仍属于自己的记录；文件 lease 不删除。服务与交互必须同用户/目录。

`auth status` 仅本地读取安全摘要；原生 `serve` 独立维护登录/提前刷新/退出待办，同目录重新登录或退出无需重启。CLI 登录等待最多 10 分钟，只接受自己 generation 的终态；另一原生进程完成同一事务时也能返回，无会话秘密参数或输出。

`serve` 在标准错误输出带 UTC 时间戳的访问日志和认证维护失败事件。后者仅含 `timestamp`、`event`（`auth_maintenance_failed`）与 `code`，时间校验失败为 `AUTH_CLOCK_SKEW`。刷新窗口与状态兼容规则见[共享认证客户端](../../crates/router-auth/INDEX.md)。

产物仅为精确命名的两个 Linux `.tar.gz` 与 SHA-256/Sigstore 材料，不加入桌面 bundle/feed；历史 Go/manager/setup 继续冻结。使用/验签/同用户服务替换与回滚见[中文说明](../../docs/zh-CN/LINUX-CLI.md)，错误/登录/恢复见[应用层认证](../../docs/zh-CN/APPLICATION-AUTH.md)，用户 systemd 模板见[服务](../../deploy/cli/codeasier-router.service)。配置了原生双架构 CI 不等于验收已经执行。
