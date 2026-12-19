package devicecode

import (
	"crypto/sha256"
	"encoding/base64"
	"html/template"
	"net/http"
)

type Account struct{ Username, ID, Organization string }
type Page struct {
	Device, Action, Transaction, CSRF, Result string
	Account                                   *Account
	Retry, Wrong                              bool
}

const Locked = "授权码错误次数过多，请在客户端重新发起。"
const Approved = "已批准，请返回客户端。"
const Denied = "已拒绝本次授权。"

func (p Page) Render(w http.ResponseWriter) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.Header().Set("Content-Security-Policy", csp)
	_ = page.Execute(w, p)
}

const css = `:root{color-scheme:light dark;--paper:#f7f2ea;--surface:#fffaf4;--ink:#302a25;--muted:#706255;--line:#cdbba9;--accent:#b94722;--on:#fff}
@media(prefers-color-scheme:dark){:root{--paper:#161311;--surface:#24201c;--ink:#f3ebe2;--muted:#c3b6ac;--line:#756558;--accent:#f08a5c;--on:#1c1916}}
*{box-sizing:border-box}body{margin:0;min-height:100vh;min-height:100dvh;display:grid;place-items:center;padding:16px;background:var(--paper);color:var(--ink);font:16px/1.6 'PingFang SC','Microsoft YaHei',sans-serif}
main{width:min(100%,390px);min-width:0;background:var(--surface);padding:clamp(20px,6vw,32px);border-radius:16px;box-shadow:0 12px 40px #402d1e14;overflow-wrap:anywhere}
h1{font-size:22px;margin:0 0 16px}p{margin:8px 0;color:var(--muted);font-size:14px}b{color:var(--ink)}label{font-size:15px}
input,button{border:1px solid var(--line);border-radius:9px;background:transparent;color:inherit;font:inherit;padding:11px}
input{width:100%;margin-top:10px;text-align:center;font:600 22px Menlo,monospace;letter-spacing:.12em;text-transform:uppercase}
div{display:flex;gap:12px;margin-top:20px}button{cursor:pointer;padding-inline:20px}button:first-child{flex:1;background:var(--accent);color:var(--on);border-color:transparent;font-weight:600}
:focus-visible{outline:2px solid var(--accent);outline-offset:3px}[role=alert]{color:var(--accent)}`

var hash = sha256.Sum256([]byte(css))
var csp = "default-src 'none'; style-src 'sha256-" + base64.StdEncoding.EncodeToString(hash[:]) + "'; form-action 'self' https://gitcode.com; frame-ancestors 'none'; base-uri 'none'"
var page = template.Must(template.New("device").Parse(`<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>CodeasierRouter 授权</title><style>` + css + `</style></head>
<body><main>{{if .Action}}<form method="post" action="{{.Action}}">
<input type="hidden" name="transaction" value="{{.Transaction}}"><input type="hidden" name="csrf" value="{{.CSRF}}">
{{if .Account}}<h1>确认授权</h1><p>账号：<b>{{.Account.Username}}</b>（{{.Account.ID}}）</p><p>组织：<b>{{.Account.Organization}}</b></p>
{{else}}<h1>登录 CodeasierRouter</h1>{{if .Retry}}<p>请重新连接 GitCode。</p>{{else}}
<label for="code">请输入自己客户端显示的授权码</label>
<input id="code" name="code" required autofocus autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="32" placeholder="XXXX-XXXX">
{{if .Wrong}}<p role="alert">授权码不正确，请重新输入。</p>{{end}}{{end}}{{end}}
<p>设备：<b>{{.Device}}</b></p><div>{{if .Account}}<button name="decision" value="approve">批准</button><button name="decision" value="deny">拒绝</button>{{else}}<button type="submit">前往 GitCode</button>{{end}}</div></form>
{{else if .Result}}{{.Result}}{{else}}处理中，请返回客户端。{{end}}</main></body></html>`))
