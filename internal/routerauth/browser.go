package routerauth

import (
	"context"
	"html/template"
	"net/http"
	"net/url"
)

const authCookie = "__Host-codeasier-auth"

var page = template.Must(template.New("auth").Parse(`<!doctype html><html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>CodeasierRouter 登录授权</title><main><h1>CodeasierRouter · 登录授权</h1><p>核对客户端确认码 / Check the code on your device</p><h2>{{.Short}}</h2><p>设备 / Device: {{.Device}}</p>{{if .Account}}<p>GitCode: {{.Account.Username}} ({{.Account.UserID}})</p><p>组织 / Organization: {{.Account.OrganizationID}}</p>{{end}}<p>{{.Message}}</p>{{if .Action}}<form method="post" action="{{.Action}}"><input type="hidden" name="transaction" value="{{.Transaction}}"><input type="hidden" name="csrf" value="{{.CSRF}}">{{if .Account}}<button name="decision" value="approve">批准登录 / Approve</button> <button name="decision" value="deny">拒绝 / Deny</button>{{else}}<button>前往 GitCode / Continue to GitCode</button>{{end}}</form>{{end}}</main></html>`))

type pageData struct {
	Short, Device, Message, Action, Transaction, CSRF string
	Account                                           *Member
}

func renderPage(w http.ResponseWriter, v pageData) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.Header().Set("Content-Security-Policy", "default-src 'none'; form-action 'self' https://gitcode.com; frame-ancestors 'none'; base-uri 'none'")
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
	renderPage(w, pageData{Device: claimed.Label, Short: claimed.Short, Message: "授权决定已保存，请返回客户端 / Decision saved. Return to your client."})
}
