package routerauth

import (
	"context"

	"net/http"
	"net/url"

	"github.com/codeasier/mtls-router/internal/devicecode"
)

const authCookie = "__Host-codeasier-auth"

func displayMember(m Member) *devicecode.Account {
	return &devicecode.Account{Username: m.Username, ID: m.UserID, Organization: m.OrganizationID}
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
	var v devicecode.Page
	err = s.store.update(r.Context(), func(d *state) error {
		l, err := pending(d, q.Get("transaction"), s.now().Unix())
		if err != nil {
			return err
		}
		if l.BrowserHash != "" && l.BrowserHash != digest(cookie) {
			return ErrRequest
		}
		v = devicecode.Page{Device: l.Label, Transaction: l.ID, CSRF: csrf}
		switch l.Status {
		case "pending", "failed":
			v.Action = "/auth/native/authorize"
			v.Retry = l.CodeOK
		case "verified":
			if !l.CodeOK {
				return ErrExpired
			}
			v.Action = "/auth/native/approve"
			v.Account = displayMember(l.Credential.Member)
		default:
			if l.Status == "approved" {
				v.Result = devicecode.Approved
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
	v.Render(w)
}
func (s *Service) authorizeBrowser(w http.ResponseWriter, r *http.Request) {
	if !form(w, r, "transaction", "csrf", "code") {
		return
	}
	stateToken, err := randomToken()
	if err != nil || s.provider == nil {
		writeError(w, ErrUnavailable)
		return
	}
	var retry *devicecode.Page
	err = s.store.update(r.Context(), func(d *state) error {
		v, err := browserLogin(d, r.PostForm.Get("transaction"), browserCookie(r), r.PostForm.Get("csrf"), s.now().Unix())
		if err != nil {
			return err
		}
		if v.Status != "pending" && v.Status != "failed" {
			return ErrRequest
		}
		if !v.CodeOK && !devicecode.Matches(r.PostForm.Get("code"), v.Short) {
			// Commit the failure before returning the form. This nonce is never used as OAuth state.
			v.Attempts++
			v.CSRFHash = digest(stateToken)
			retry = &devicecode.Page{Device: v.Label, Transaction: v.ID, CSRF: stateToken, Wrong: true, Action: "/auth/native/authorize"}
			if v.Attempts >= devicecode.MaxAttempts {
				v.Status, v.CSRFHash = "denied", ""
				retry = &devicecode.Page{Result: devicecode.Locked}
			}
			v.Revision++
			d.Logins[v.ID] = v
			return nil
		}
		v.CodeOK = true
		v.Status, v.StateHash, v.CSRFHash = "authorizing", digest(stateToken), ""
		v.Revision++
		d.Logins[v.ID] = v
		return nil
	})
	if err != nil {
		writeError(w, err)
		return
	}
	if retry != nil {
		retry.Render(w)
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
			if l.CodeOK && l.StateHash == digest(q.Get("state")) && l.Status == "authorizing" {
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
	devicecode.Page{Device: claimed.Label, Transaction: claimed.ID, CSRF: csrf, Action: "/auth/native/approve", Account: displayMember(c.Member)}.Render(w)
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
	err := s.store.update(r.Context(), func(d *state) error {
		v, err := browserLogin(d, r.PostForm.Get("transaction"), browserCookie(r), r.PostForm.Get("csrf"), s.now().Unix())
		if err != nil {
			return err
		}
		if v.Status != "verified" || !v.CodeOK {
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
		return nil
	})
	if err != nil {
		writeError(w, err)
		return
	}
	result := devicecode.Approved
	if decision == "deny" {
		result = devicecode.Denied
	}
	devicecode.Page{Result: result}.Render(w)
}
