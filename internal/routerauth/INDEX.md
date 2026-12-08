# internal/routerauth

应用层双凭据方案的新会话控制面。固定新 origin `https://gateway.codeasier.top`，不打开领证数据库、不加载证书/签发者、不代理模型正文、不接收业务 API key。当前为独立开发实现，生产客户端尚未切换。

| 文件 | 职责与关键导出 |
|---|---|
| `contract.go` | 固定协议、会话 DTO、期限、封闭错误与随机 token |
| `store.go` | `Initialize` / `OpenStore`，独立 SQLite 加密快照与外置 checkpoint；单主、原子更新、错误 schema/key 拒绝 |
| `private_unix.go` / `private_other.go` | 私有权限、双目录 OS 锁、原子/fsync 检查点；非 Unix 服务端拒绝 |
| `session.go` | `Sessions`，access/refresh、绝对期限、重放家族撤销、退出、成员租约与 epoch |
| `provider.go` | `NewGitCodeProvider` / `NewService`，复用 `routerenroll` 提供商校验；网络不持存储锁，提交时再验策略/版本 |
| `native.go` / `browser.go` | 原生 S256 交接、浏览器 state/cookie/CSRF、设备批准、一次性交换、取消与迟到保护 |
| `http.go` | 精确公共 Handler 与独立 InternalHandler；严格有界 JSON/form、限流、无秘密错误与 ready 豁免 |
| `server.go` | loopback HTTP + 保护的 Unix socket 同时绑定、有限超时与退出 |
| `events.go` | 闭集运行事件名、`eventInfo`/`eventWarn` 与 `codeOf` 封闭错误码映射 |
| `*_test.go` | 生命周期、竞态、恢复拒绝、浏览器交接、权限与共享合成 fixture |
| `nginx_test.go` | 真实 HTTPS nginx/Unix verifier，双凭据、业务错误、请求上传/SSE 流式与备用精确路径拒绝；缺 nginx 显式 skip |
| `rust_interop_test.go` | 显式驱动 [router-auth](../../crates/router-auth/INDEX.md) 的真实 HTTPS 登录/刷新/退出，合成成员在测试适配器内批准，不代表真实 OAuth 验收 |

## 不变量与依赖

- 业务 API key 与 Router 会话分离；token 摘要在加密状态内，GitCode token 只在原生服务端加密快照内。会话结果只交原生客户端。
- access 600 秒、refresh 家族 30 天绝对期限、登录事务 600 秒、默认成员租约 300 秒（可配置为整数 0–300 秒）。退出撤销影响新请求，已有流由数据面自行维持。
- checkpoint 必须位于数据库目录之外的独立备份域。checkpoint 先持久化，SQLite 后提交；崩溃或恢复不一致时关闭准入，不自动修补、不复活旧状态。恢复需 fence 后新实例初始化并全员重登。
- SQLite 当前存储单行 AES-GCM 状态快照（schema 1），写入按单主锁串行；上限 8 MiB、10000 个未过期家族、1024 个登录事务，不能据此推断生产容量。无变更的鉴权只读。
- `Initialize` 仅新实例显式执行，startup 不自动创建/覆盖缺失数据库或 checkpoint。数据/authority 目录互不包含，二者均持 OS 写主锁；不能将二者同时回滚。此机制不防御服务账户恶意同时改写两个备份域。
- 服务端仅 Unix；目录/文件为 0700/0600，socket 父目录须当前服务账户所有且不可组/其他用户写；socket 0660，网关组由运维配置。
- `Handler` 不挂内部鉴权路径，`InternalHandler` 只能装配到受保护 Unix listener。控制面 32 槽、ready 豁免、start burst 10/每秒 1、poll 每 5 秒。
- 浏览器授权页与领证页共用同一套品牌化模板与内联样式；CSP 以 `style-src 'sha256-<authCSS 摘要>'` 放行内联样式，其余仍为 `default-src 'none'`、`form-action 'self' https://gitcode.com`、`frame-ancestors 'none'`、`base-uri 'none'`，响应恒 `Cache-Control: no-store`。表单仍只提交 `transaction`、`csrf` 与 `decision=approve|deny`。
- 依赖现有标准库、`modernc.org/sqlite`、`golang.org/x/sys/unix` 和 `routerenroll` 的无证书 GitCode 适配；不改旧领证回调默认行为。
- 运行事件是闭集 `auth.*`：`auth.service.started`、`auth.login.started|completed|rejected|cancelled|member_rejected`、`auth.session.refreshed|refresh_rejected|replay_rejected|revoked|logout_rejected`、`auth.verify.rejected`、`auth.store.continuity_error`。统一 `slog` 消息 `auth_event` 并带 `event=` 字段；`code` 只取封闭协议错误码，未知错误记 `AUTH_INTERNAL`，不把任意上游文本写入日志。
- 事件属性只含 `event`、`stage`、`code`、`status`、`reason`、`device_kind` 与启动期的 `listen`/`socket`/`membership_ttl`/`org_path`/`org_id`；不含会话、access/refresh token、登录事务、verifier、短码、OAuth code/state、Cookie、CSRF 或成员身份。`events_test.go` 对完整浏览器登录 + 刷新 + 退出流程断言上述秘密与身份均不出现在任何事件属性中。
- 未携带会话的鉴权（`token == ""`）不记事件，避免未认证流量淹没认证日志；该类 401 由网关有界访问日志分类。

验证：`go test -race ./internal/routerauth ./internal/routerenroll`；共享合同见 [protocol.json](../../testdata/router-auth-v1/protocol.json)，隔离网关模板见 [nginx](../../deploy/nginx/codeasier-app-auth.conf.example)。独立命令入口为 `cmd/codeasier-router-auth`，用户说明见[中文](../../docs/zh-CN/APPLICATION-AUTH.md) / [English](../../docs/APPLICATION-AUTH.md)。
