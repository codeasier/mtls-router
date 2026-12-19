# internal/devicecode

- `code.go`：`Generate` 生成八位随机授权码，旧领证客户端仅使用兼容子集。`Matches` 校验输入，`MaxAttempts` 为每个事务的错误上限，计数由调用方原子持久化。
- `page.go`：`Page.Render` 提供登录、领证共用的中文表单和结果页；页面模型不接收授权码。禁止脚本和外部资源，内联样式使用摘要，响应不缓存。
- 只依赖标准库；浏览器绑定、CSRF、成员校验和批准仍归各服务负责。
