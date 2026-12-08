package routerauth

import (
	"context"
	"crypto/sha256"
	"encoding/base64"
	"html/template"
	"net/http"
	"net/url"
)

const authCookie = "__Host-codeasier-auth"

const authCSS = `:root{color-scheme:light dark;--ink:#302a25;--muted:#74695f;--paper:#f7f2ea;--paper-deep:#eee6dc;--surface:#fffaf4;--surface-subtle:#fbf7f1;--line:#dfd3c5;--line-strong:#cdbba9;--signal:#b94722;--signal-hover:#963719;--signal-soft:#f8e3d8;--on-signal:#fffaf4;--good:#486331;--good-soft:#e7eddf;--danger:#963c2f;--danger-hover:#70291f;--danger-soft:#f6e1dc;--shadow:0 20px 50px rgba(64,45,30,.10),0 4px 14px rgba(64,45,30,.05)}@media(prefers-color-scheme:dark){:root{--ink:#f3ebe2;--muted:#b6aa9e;--paper:#161311;--paper-deep:#1f1b17;--surface:#24201c;--surface-subtle:#1c1815;--line:#3d352d;--line-strong:#564c42;--signal:#e07a4c;--signal-hover:#f08a5c;--signal-soft:#3a241c;--on-signal:#1c1916;--good:#9bb87a;--good-soft:#24301c;--danger:#e08a7a;--danger-hover:#f0a090;--danger-soft:#3a221e;--shadow:0 24px 60px rgba(0,0,0,.45),0 4px 16px rgba(0,0,0,.28)}}*{box-sizing:border-box}html,body{margin:0;min-height:100%;font-family:"Avenir Next","PingFang SC","Hiragino Sans GB","Microsoft YaHei","Segoe UI",system-ui,sans-serif;color:var(--ink);background:radial-gradient(circle at 50% 0%,var(--signal-soft) 0%,transparent 58%),var(--paper);-webkit-font-smoothing:antialiased}body{display:flex;align-items:center;justify-content:center;padding:28px 16px}main{width:100%;max-width:480px;background:var(--surface);border:1px solid var(--line);border-radius:20px;box-shadow:var(--shadow);padding:28px;position:relative;overflow:hidden}.brand{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:20px}.brand-id{display:flex;align-items:center;gap:10px}.brand-mark{width:36px;height:36px;border-radius:10px;background:var(--signal-soft);color:var(--signal);display:inline-flex;align-items:center;justify-content:center;border:1px solid var(--line-strong);flex-shrink:0}.brand-mark svg{width:20px;height:20px}.brand-text{display:flex;flex-direction:column;gap:2px}.overline{font-size:11px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;color:var(--signal)}.subline{font-size:12px;color:var(--muted)}.badge{font-size:12px;font-weight:600;padding:4px 10px;border-radius:999px;background:var(--paper-deep);color:var(--muted);border:1px solid var(--line);white-space:nowrap}.badge-good{background:var(--good-soft);color:var(--good);border-color:transparent}.badge-danger{background:var(--danger-soft);color:var(--danger);border-color:transparent}h1{margin:0 0 6px;font-size:22px;line-height:1.3;letter-spacing:-.01em}.subtitle{margin:0 0 20px;font-size:14px;line-height:1.55;color:var(--muted)}.code-box{background:var(--surface-subtle);border:1.5px dashed var(--line-strong);border-radius:14px;padding:16px 18px;margin-bottom:18px;display:flex;align-items:center;justify-content:space-between;gap:12px}.code-label{display:flex;flex-direction:column;gap:3px;font-size:12px;color:var(--muted)}.code-label span{font-weight:600;color:var(--ink);font-size:13px}.code-value{font-family:ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,monospace;font-size:24px;font-weight:800;letter-spacing:.12em;color:var(--signal);background:var(--signal-soft);padding:6px 12px;border-radius:10px}.meta{background:var(--surface-subtle);border:1px solid var(--line);border-radius:14px;padding:6px 16px;margin-bottom:18px}.row{display:flex;align-items:baseline;justify-content:space-between;gap:12px;padding:11px 0;border-bottom:1px solid var(--line);font-size:13.5px}.row:last-child{border-bottom:none}.row-key{color:var(--muted);flex-shrink:0}.row-val{font-weight:600;color:var(--ink);text-align:right;word-break:break-word}.mono-id{font-family:ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,monospace;font-size:11.5px;font-weight:500;color:var(--muted);margin-left:4px}.notice{margin:0 0 20px;padding:12px 14px;border-radius:12px;background:var(--paper-deep);font-size:13px;line-height:1.5;color:var(--ink)}.notice-good{background:var(--good-soft);color:var(--good)}.notice-danger{background:var(--danger-soft);color:var(--danger)}.notice-sub{display:block;margin-top:3px;font-size:12px;color:var(--muted)}form{margin:0}.actions{display:flex;gap:10px}.btn{appearance:none;border-radius:11px;font-family:inherit;font-size:14px;font-weight:600;padding:12px 18px;cursor:pointer;transition:background-color .15s ease,border-color .15s ease,transform .08s ease;display:inline-flex;align-items:center;justify-content:center;gap:6px;line-height:1.2}.btn:active{transform:translateY(1px)}.btn-primary{flex:1;background:var(--signal);color:var(--on-signal);border:1px solid transparent}.btn-primary:hover{background:var(--signal-hover)}.btn-deny{background:transparent;color:var(--danger);border:1px solid var(--line-strong);min-width:108px}.btn-deny:hover{background:var(--danger-soft);border-color:var(--danger)}.foot{margin-top:18px;padding-top:14px;border-top:1px solid var(--line);display:flex;align-items:center;justify-content:space-between;gap:8px;font-size:11.5px;color:var(--muted)}`

var (
	authCSP = "default-src 'none'; style-src 'sha256-" + styleDigest(authCSS) + "'; form-action 'self' https://gitcode.com; frame-ancestors 'none'; base-uri 'none'"
	page    = template.Must(template.New("auth").Parse(`<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>CodeasierRouter 登录授权</title><style>:root{color-scheme:light dark;--ink:#302a25;--muted:#74695f;--paper:#f7f2ea;--paper-deep:#eee6dc;--surface:#fffaf4;--surface-subtle:#fbf7f1;--line:#dfd3c5;--line-strong:#cdbba9;--signal:#b94722;--signal-hover:#963719;--signal-soft:#f8e3d8;--on-signal:#fffaf4;--good:#486331;--good-soft:#e7eddf;--danger:#963c2f;--danger-hover:#70291f;--danger-soft:#f6e1dc;--shadow:0 20px 50px rgba(64,45,30,.10),0 4px 14px rgba(64,45,30,.05)}@media(prefers-color-scheme:dark){:root{--ink:#f3ebe2;--muted:#b6aa9e;--paper:#161311;--paper-deep:#1f1b17;--surface:#24201c;--surface-subtle:#1c1815;--line:#3d352d;--line-strong:#564c42;--signal:#e07a4c;--signal-hover:#f08a5c;--signal-soft:#3a241c;--on-signal:#1c1916;--good:#9bb87a;--good-soft:#24301c;--danger:#e08a7a;--danger-hover:#f0a090;--danger-soft:#3a221e;--shadow:0 24px 60px rgba(0,0,0,.45),0 4px 16px rgba(0,0,0,.28)}}*{box-sizing:border-box}html,body{margin:0;min-height:100%;font-family:"Avenir Next","PingFang SC","Hiragino Sans GB","Microsoft YaHei","Segoe UI",system-ui,sans-serif;color:var(--ink);background:radial-gradient(circle at 50% 0%,var(--signal-soft) 0%,transparent 58%),var(--paper);-webkit-font-smoothing:antialiased}body{display:flex;align-items:center;justify-content:center;padding:28px 16px}main{width:100%;max-width:480px;background:var(--surface);border:1px solid var(--line);border-radius:20px;box-shadow:var(--shadow);padding:28px;position:relative;overflow:hidden}.brand{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:20px}.brand-id{display:flex;align-items:center;gap:10px}.brand-mark{width:36px;height:36px;border-radius:10px;background:var(--signal-soft);color:var(--signal);display:inline-flex;align-items:center;justify-content:center;border:1px solid var(--line-strong);flex-shrink:0}.brand-mark svg{width:20px;height:20px}.brand-text{display:flex;flex-direction:column;gap:2px}.overline{font-size:11px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;color:var(--signal)}.subline{font-size:12px;color:var(--muted)}.badge{font-size:12px;font-weight:600;padding:4px 10px;border-radius:999px;background:var(--paper-deep);color:var(--muted);border:1px solid var(--line);white-space:nowrap}.badge-good{background:var(--good-soft);color:var(--good);border-color:transparent}.badge-danger{background:var(--danger-soft);color:var(--danger);border-color:transparent}h1{margin:0 0 6px;font-size:22px;line-height:1.3;letter-spacing:-.01em}.subtitle{margin:0 0 20px;font-size:14px;line-height:1.55;color:var(--muted)}.code-box{background:var(--surface-subtle);border:1.5px dashed var(--line-strong);border-radius:14px;padding:16px 18px;margin-bottom:18px;display:flex;align-items:center;justify-content:space-between;gap:12px}.code-label{display:flex;flex-direction:column;gap:3px;font-size:12px;color:var(--muted)}.code-label span{font-weight:600;color:var(--ink);font-size:13px}.code-value{font-family:ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,monospace;font-size:24px;font-weight:800;letter-spacing:.12em;color:var(--signal);background:var(--signal-soft);padding:6px 12px;border-radius:10px}.meta{background:var(--surface-subtle);border:1px solid var(--line);border-radius:14px;padding:6px 16px;margin-bottom:18px}.row{display:flex;align-items:baseline;justify-content:space-between;gap:12px;padding:11px 0;border-bottom:1px solid var(--line);font-size:13.5px}.row:last-child{border-bottom:none}.row-key{color:var(--muted);flex-shrink:0}.row-val{font-weight:600;color:var(--ink);text-align:right;word-break:break-word}.mono-id{font-family:ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,monospace;font-size:11.5px;font-weight:500;color:var(--muted);margin-left:4px}.notice{margin:0 0 20px;padding:12px 14px;border-radius:12px;background:var(--paper-deep);font-size:13px;line-height:1.5;color:var(--ink)}.notice-good{background:var(--good-soft);color:var(--good)}.notice-danger{background:var(--danger-soft);color:var(--danger)}.notice-sub{display:block;margin-top:3px;font-size:12px;color:var(--muted)}form{margin:0}.actions{display:flex;gap:10px}.btn{appearance:none;border-radius:11px;font-family:inherit;font-size:14px;font-weight:600;padding:12px 18px;cursor:pointer;transition:background-color .15s ease,border-color .15s ease,transform .08s ease;display:inline-flex;align-items:center;justify-content:center;gap:6px;line-height:1.2}.btn:active{transform:translateY(1px)}.btn-primary{flex:1;background:var(--signal);color:var(--on-signal);border:1px solid transparent}.btn-primary:hover{background:var(--signal-hover)}.btn-deny{background:transparent;color:var(--danger);border:1px solid var(--line-strong);min-width:108px}.btn-deny:hover{background:var(--danger-soft);border-color:var(--danger)}.foot{margin-top:18px;padding-top:14px;border-top:1px solid var(--line);display:flex;align-items:center;justify-content:space-between;gap:8px;font-size:11.5px;color:var(--muted)}</style></head><body><main><header class="brand"><div class="brand-id"><span class="brand-mark" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 4v5c0 4.5-3 8.2-7 9-4-.8-7-4.5-7-9V7l7-4z"/><path d="M9 12l2 2 4-4"/></svg></span><div class="brand-text"><span class="overline">CodeasierRouter</span><span class="subline">GitCode OAuth · 客户端登录授权</span></div></div>{{if eq .Tone "approved"}}<span class="badge badge-good">已批准 · Approved</span>{{else if eq .Tone "denied"}}<span class="badge badge-danger">已拒绝 · Denied</span>{{else if .Account}}<span class="badge badge-good">GitCode 已核验 · Step 2/2</span>{{else if .Action}}<span class="badge">待核验 · Step 1/2</span>{{else}}<span class="badge">处理中 · In Progress</span>{{end}}</header><h1>CodeasierRouter 登录授权</h1><p class="subtitle">{{if eq .Tone "approved"}}登录授权已确认，请返回客户端继续使用。{{else if eq .Tone "denied"}}已拒绝本次客户端登录请求。{{else if .Account}}请核对下方确认码、设备与 GitCode 组织身份，确认无误后批准登录。{{else if .Action}}请核对客户端显示的确认码，并前往 GitCode 验证组织成员身份。{{else}}当前登录授权正在处理中，请返回客户端查看状态。{{end}}</p><section class="code-box" aria-label="Confirmation code"><div class="code-label"><span>确认码 · Confirmation code</span>核对与客户端显示是否一致</div><strong class="code-value">{{.Short}}</strong></section><section class="meta" aria-label="Request details"><div class="row"><span class="row-key">请求设备 · Device</span><span class="row-val">{{.Device}}</span></div>{{if .Account}}<div class="row"><span class="row-key">GitCode 账号 · Account</span><span class="row-val">{{.Account.Username}}<span class="mono-id">({{.Account.UserID}})</span></span></div><div class="row"><span class="row-key">所属组织 · Organization</span><span class="row-val">{{.Account.OrganizationID}}</span></div>{{end}}</section><p class="notice{{if eq .Tone "approved"}} notice-good{{else if eq .Tone "denied"}} notice-danger{{end}}">{{.Message}}</p>{{if .Action}}<form method="post" action="{{.Action}}"><input type="hidden" name="transaction" value="{{.Transaction}}"><input type="hidden" name="csrf" value="{{.CSRF}}"><div class="actions">{{if .Account}}<button class="btn btn-primary" name="decision" value="approve">批准登录 · Approve</button><button class="btn btn-deny" name="decision" value="deny">拒绝 · Deny</button>{{else}}<button class="btn btn-primary" type="submit">前往 GitCode · Continue to GitCode</button>{{end}}</div></form>{{end}}<footer class="foot"><span>gateway.codeasier.top</span><span>登录状态仅绑定当前客户端设备</span></footer></main></body></html>`))
)

type pageData struct {
	Short, Device, Message, Action, Transaction, CSRF, Tone string
	Account                                                 *Member
}

func styleDigest(css string) string {
	sum := sha256.Sum256([]byte(css))
	return base64.StdEncoding.EncodeToString(sum[:])
}

func renderPage(w http.ResponseWriter, v pageData) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.Header().Set("Content-Security-Policy", authCSP)
	_ = page.Execute(w, v)
}
func strictValues(v url.Values, allowed ...string) bool {
	set := map[string]bool{}
	for _, k := range allowed {
		set[k] = true
	}
	for k, values := range v {
		if !set[k] || len(values) != 1 {
			return false
		}
	}
	return true
}
func browserCookie(r *http.Request) string {
	value, count := "", 0
	for _, c := range r.Cookies() {
		if c.Name == authCookie {
			value = c.Value
			count++
		}
	}
	if count != 1 || !validToken(value) {
		return ""
	}
	return value
}
func browserLogin(d *state, id, cookie, csrf string, now int64) (login, error) {
	v, err := pending(d, id, now)
	if err != nil {
		return v, err
	}
	if !validToken(cookie) || v.BrowserHash != digest(cookie) || csrf != "" && (!validToken(csrf) || v.CSRFHash != digest(csrf)) {
		return v, ErrRequest
	}
	return v, nil
}
func form(w http.ResponseWriter, r *http.Request, allowed ...string) bool {
	r.Body = http.MaxBytesReader(w, r.Body, MaxBody)
	if r.Header.Get("Origin") != Origin || r.Header.Get("Content-Type") != "application/x-www-form-urlencoded" || r.URL.RawQuery != "" || r.ParseForm() != nil || !strictValues(r.PostForm, allowed...) || !validToken(r.PostForm.Get("csrf")) {
		writeError(w, ErrRequest)
		return false
	}
	return true
}
func (s *Service) verifyBrowser(w http.ResponseWriter, r *http.Request) {
	q, err := url.ParseQuery(r.URL.RawQuery)
	if err != nil || !strictValues(q, "transaction") || !validToken(q.Get("transaction")) {
		writeError(w, ErrRequest)
		return
	}
	cookie := browserCookie(r)
	if cookie == "" {
		cookie, err = randomToken()
		if err != nil {
			writeError(w, err)
			return
		}
	}
	csrf, err := randomToken()
	if err != nil {
		writeError(w, err)
		return
	}
	var v pageData
	err = s.store.update(r.Context(), func(d *state) error {
		l, err := pending(d, q.Get("transaction"), s.now().Unix())
		if err != nil {
			return err
		}
		if l.BrowserHash != "" && l.BrowserHash != digest(cookie) {
			return ErrRequest
		}
		v = pageData{Short: l.Short, Device: l.Label, Transaction: l.ID, CSRF: csrf, Message: "仅当你本人发起本次登录时继续 / Continue only if you initiated this login."}
		if l.Status == "pending" || l.Status == "failed" {
			v.Action = "/auth/native/authorize"
		} else if l.Status == "verified" {
			v.Action = "/auth/native/approve"
			member := l.Credential.Member
			v.Account = &member
		} else {
			v.Message = "请返回客户端查看授权状态 / Return to your client."
			if l.Status == "approved" {
				v.Tone = "approved"
			} else if l.Status == "denied" {
				v.Tone = "denied"
			}
			return nil
		}
		l.BrowserHash, l.CSRFHash = digest(cookie), digest(csrf)
		l.Revision++
		d.Logins[l.ID] = l
		return nil
	})
	if err != nil {
		writeError(w, err)
		return
	}
	http.SetCookie(w, &http.Cookie{Name: authCookie, Value: cookie, Path: "/", Secure: true, HttpOnly: true, SameSite: http.SameSiteLaxMode, MaxAge: int(LoginTTL.Seconds())})
	renderPage(w, v)
}
func (s *Service) authorizeBrowser(w http.ResponseWriter, r *http.Request) {
	if !form(w, r, "transaction", "csrf") {
		return
	}
	stateToken, err := randomToken()
	if err != nil || s.provider == nil {
		writeError(w, ErrUnavailable)
		return
	}
	err = s.store.update(r.Context(), func(d *state) error {
		v, err := browserLogin(d, r.PostForm.Get("transaction"), browserCookie(r), r.PostForm.Get("csrf"), s.now().Unix())
		if err != nil {
			return err
		}
		if v.Status != "pending" && v.Status != "failed" {
			return ErrRequest
		}
		v.Status, v.StateHash, v.CSRFHash = "authorizing", digest(stateToken), ""
		v.Revision++
		d.Logins[v.ID] = v
		return nil
	})
	if err != nil {
		writeError(w, err)
		return
	}
	w.Header().Set("Location", s.provider.AuthorizationURL(stateToken))
	w.WriteHeader(303)
}
func (s *Service) callbackBrowser(w http.ResponseWriter, r *http.Request) {
	q, err := url.ParseQuery(r.URL.RawQuery)
	if err != nil || !strictValues(q, "state", "code", "error", "error_description", "client_id", "scopes", "response_type") || !validToken(q.Get("state")) || len(q.Get("code")) > 4096 || len(q.Get("error_description")) > 1024 || len(q.Get("error")) > 128 || s.provider == nil || q.Get("client_id") != "" && q.Get("client_id") != s.provider.ClientID() || q.Get("response_type") != "" && q.Get("response_type") != "code" {
		writeError(w, ErrRequest)
		return
	}
	var claimed login
	var p orgPolicy
	err = s.store.update(r.Context(), func(d *state) error {
		for id, l := range d.Logins {
			if l.StateHash == digest(q.Get("state")) && l.Status == "authorizing" {
				v, err := browserLogin(d, id, browserCookie(r), "", s.now().Unix())
				if err != nil {
					return err
				}
				v.Status, v.StateHash = "verifying", ""
				v.Revision++
				d.Logins[id] = v
				claimed = v
				p = policyOf(d)
				return nil
			}
		}
		return ErrRequest
	})
	if err != nil {
		writeError(w, err)
		return
	}
	if q.Get("error") != "" || q.Get("code") == "" {
		s.failLogin(r.Context(), claimed, "denied")
		writeError(w, ErrDenied)
		return
	}
	s.sessions.checksMu.Lock()
	defer s.sessions.checksMu.Unlock()
	s.providerMu.Lock()
	defer s.providerMu.Unlock()
	if err = s.store.view(r.Context(), func(d *state) error {
		current, err := browserLogin(d, claimed.ID, browserCookie(r), "", s.now().Unix())
		if err != nil {
			return err
		}
		if current.Status != "verifying" || current.Revision != claimed.Revision || policyOf(d) != p {
			return ErrExpired
		}
		return nil
	}); err != nil {
		writeError(w, err)
		return
	}
	c, err := s.provider.exchange(r.Context(), q.Get("code"), p)
	if err != nil {
		if err == ErrMembership {
			if e := s.rejectLoginMember(r.Context(), claimed, c.Member.UserID); e != nil {
				writeError(w, e)
				return
			}
			writeError(w, err)
			return
		}
		status := "failed"
		if err == ErrMembership {
			status = "denied"
		}
		s.failLogin(r.Context(), claimed, status)
		writeError(w, err)
		return
	}
	csrf, err := randomToken()
	if err != nil {
		writeError(w, err)
		return
	}
	err = s.store.update(r.Context(), func(d *state) error {
		v, err := browserLogin(d, claimed.ID, browserCookie(r), "", s.now().Unix())
		if err != nil {
			return err
		}
		if v.Revision != claimed.Revision || v.Status != "verifying" || policyOf(d) != p {
			return ErrExpired
		}
		if d.OrgID == "" {
			d.OrgID = c.Member.OrganizationID
		}
		if d.OrgID != c.Member.OrganizationID {
			return ErrUnavailable
		}
		v.Status, v.Credential, v.CSRFHash = "verified", c, digest(csrf)
		v.Revision++
		d.Logins[v.ID] = v
		return nil
	})
	if err != nil {
		writeError(w, err)
		return
	}
	renderPage(w, pageData{Device: claimed.Label, Short: claimed.Short, Transaction: claimed.ID, CSRF: csrf, Action: "/auth/native/approve", Account: &c.Member, Message: "核对账号、设备和确认码 / Check your account, device and code."})
}
func (s *Service) failLogin(ctx context.Context, claimed login, status string) {
	switch status {
	case "denied", "failed":
		eventWarn(EventLoginRejected, "stage", "browser", "status", status)
	default:
		eventWarn(EventLoginRejected, "stage", "browser", "status", "unknown")
	}
	_ = s.store.update(ctx, func(d *state) error {
		v := d.Logins[claimed.ID]
		if v.Revision == claimed.Revision && v.Status == "verifying" {
			v.Status = status
			v.Revision++
			d.Logins[v.ID] = v
		}
		return nil
	})
}
func (s *Service) approveBrowser(w http.ResponseWriter, r *http.Request) {
	if !form(w, r, "transaction", "csrf", "decision") {
		return
	}
	decision := r.PostForm.Get("decision")
	if decision != "approve" && decision != "deny" {
		writeError(w, ErrRequest)
		return
	}
	var claimed login
	err := s.store.update(r.Context(), func(d *state) error {
		v, err := browserLogin(d, r.PostForm.Get("transaction"), browserCookie(r), r.PostForm.Get("csrf"), s.now().Unix())
		if err != nil {
			return err
		}
		if v.Status != "verified" {
			return ErrRequest
		}
		v.Status = "approved"
		if decision == "deny" {
			v.Status = "denied"
			v.Credential = credential{}
		}
		v.CSRFHash = ""
		v.Revision++
		d.Logins[v.ID] = v
		claimed = v
		return nil
	})
	if err != nil {
		writeError(w, err)
		return
	}
	tone := "approved"
	if decision == "deny" {
		tone = "denied"
	}
	renderPage(w, pageData{Device: claimed.Label, Short: claimed.Short, Tone: tone, Message: "授权决定已保存，请返回客户端 / Decision saved. Return to your client."})
}
