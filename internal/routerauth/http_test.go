//go:build unix

package routerauth

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"net/url"
	"regexp"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

type fakeProvider struct {
	checkFn     func(credential) (credential, error)
	exchanges   atomic.Int32
	failure     error
	beforeCheck func()
}

func (*fakeProvider) AuthorizationURL(s string) string {
	return "https://gitcode.com/oauth/authorize?state=" + s
}
func (*fakeProvider) ClientID() string { return "fixture-app" }
func (p *fakeProvider) exchange(context.Context, string, orgPolicy) (credential, error) {
	p.exchanges.Add(1)
	return credential{Member: Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"}}, p.failure
}
func (p *fakeProvider) check(_ context.Context, c credential, _ orgPolicy) (credential, error) {
	if p.checkFn != nil {
		return p.checkFn(c)
	}
	if p.beforeCheck != nil {
		p.beforeCheck()
	}
	return c, p.failure
}
func request(h http.Handler, method, path, body, content string, cookie *http.Cookie) *httptest.ResponseRecorder {
	r := httptest.NewRequest(method, path, strings.NewReader(body))
	r.Header.Set("Content-Type", content)
	r.Header.Set("Origin", Origin)
	if cookie != nil {
		r.AddCookie(cookie)
	}
	w := httptest.NewRecorder()
	h.ServeHTTP(w, r)
	return w
}
func csrfFrom(t *testing.T, w *httptest.ResponseRecorder) string {
	t.Helper()
	match := regexp.MustCompile(`name="csrf" value="([^"]+)"`).FindStringSubmatch(w.Body.String())
	if len(match) != 2 {
		t.Fatalf("missing CSRF, status %d", w.Code)
	}
	return match[1]
}

type browserFixture struct {
	service          *Service
	provider         *fakeProvider
	handler          http.Handler
	proof            NativeProof
	started          NativeStarted
	cookie           *http.Cookie
	csrf, oauthState string
}

func newBrowserFixture(t *testing.T) *browserFixture {
	t.Helper()
	store, _, _, _ := testStore(t)
	provider := &fakeProvider{}
	s := NewService(store, provider)
	if err := s.Activate(context.Background(), "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	verifier, _ := randomToken()
	start, err := s.Start(context.Background(), NativeStart{Version, "desktop", "Test device", challenge(verifier), "S256"})
	if err != nil {
		t.Fatal(err)
	}
	h := s.Handler()
	w := request(h, "GET", "/auth/native/verify?transaction="+start.Transaction, "", "", nil)
	if strings.Contains(w.Body.String(), start.ShortCode) {
		t.Fatal("code disclosed")
	}
	if w.Code != 200 || len(w.Result().Cookies()) != 1 {
		t.Fatalf("verify: %d", w.Code)
	}
	cookie := w.Result().Cookies()[0]
	if !cookie.Secure || !cookie.HttpOnly || cookie.Path != "/" || cookie.SameSite != http.SameSiteLaxMode {
		t.Fatal("unsafe cookie")
	}
	return &browserFixture{s, provider, h, NativeProof{start.Transaction, verifier}, start, cookie, csrfFrom(t, w), ""}
}
func (f *browserFixture) authorize(t *testing.T) {
	t.Helper()
	body := url.Values{"transaction": {f.started.Transaction}, "csrf": {f.csrf}, "code": {f.started.ShortCode}}.Encode()
	w := request(f.handler, "POST", "/auth/native/authorize", body, "application/x-www-form-urlencoded", f.cookie)
	if w.Code != 303 {
		t.Fatalf("authorize: %d", w.Code)
	}
	u, _ := url.Parse(w.Header().Get("Location"))
	f.oauthState = u.Query().Get("state")
}
func (f *browserFixture) callback() *httptest.ResponseRecorder {
	return request(f.handler, "GET", "/auth/gitcode/callback?state="+f.oauthState+"&code=synthetic-code", "", "", f.cookie)
}

func TestCodeAttempts(t *testing.T) {
	f := newBrowserFixture(t)
	submit := func(csrf, code string) *httptest.ResponseRecorder {
		body := url.Values{"transaction": {f.started.Transaction}, "csrf": {csrf}, "code": {code}}.Encode()
		return request(f.handler, "POST", "/auth/native/authorize", body, "application/x-www-form-urlencoded", f.cookie)
	}
	for i := 1; i <= 5; i++ {
		w := submit(f.csrf, "wrong")
		if w.Code != 200 || strings.Contains(w.Body.String(), f.started.ShortCode) {
			t.Fatal("wrong code response")
		}
		if submit(f.csrf, f.started.ShortCode).Code != 400 {
			t.Fatal("stale form accepted")
		}
		if i < 5 {
			f.csrf = csrfFrom(t, w)
		} else if strings.Contains(w.Body.String(), "<form") {
			t.Fatal("retry after denial")
		}
	}
	if _, err := f.service.Poll(context.Background(), f.proof); err != ErrDenied {
		t.Fatal(err)
	}
}

func TestBrowserToNativeOneTimeSession(t *testing.T) {
	f := newBrowserFixture(t)
	f.authorize(t)
	w := f.callback()
	if w.Code != 200 {
		t.Fatalf("callback: %d", w.Code)
	}
	if f.callback().Code == 200 || f.provider.exchanges.Load() != 1 {
		t.Fatal("OAuth state reusable")
	}
	csrf := csrfFrom(t, w)
	body := url.Values{"transaction": {f.started.Transaction}, "csrf": {csrf}, "decision": {"approve"}}.Encode()
	w = request(f.handler, "POST", "/auth/native/approve", body, "application/x-www-form-urlencoded", f.cookie)
	if w.Code != 200 {
		t.Fatalf("approve: %d", w.Code)
	}
	if strings.Contains(w.Body.String(), "access_token") || strings.Contains(w.Body.String(), "refresh_token") {
		t.Fatal("browser received native secrets")
	}
	result, err := f.service.Poll(context.Background(), f.proof)
	if err != nil || result.Session == nil {
		t.Fatalf("poll: %v", err)
	}
	if _, err = f.service.sessions.Verify(context.Background(), result.Session.AccessToken); err != nil {
		t.Fatal(err)
	}
	status, err := f.service.sessions.Status(context.Background(), result.Session.AccessToken)
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(status)
	if err != nil || strings.Contains(string(encoded), result.Session.AccessToken) || strings.Contains(string(encoded), result.Session.RefreshToken) || status.SessionID == "" || status.AccessExpiresAt == 0 {
		t.Fatal("status contains secrets or lacks expiry")
	}
	if _, err = f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrExpired) {
		t.Fatalf("second redemption: %v", err)
	}
	if err = f.service.Activate(context.Background(), "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	if _, err = f.service.sessions.Verify(context.Background(), result.Session.AccessToken); err != nil {
		t.Fatalf("restart policy invalidated stable config: %v", err)
	}
	if err = f.service.Cancel(context.Background(), f.proof); err != nil {
		t.Fatal(err)
	}
	if _, err = f.service.sessions.Verify(context.Background(), result.Session.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatal("cancel after consumed exchange did not revoke family")
	}
}

func TestExpiredAndNonmemberLoginDoNotIssueSessions(t *testing.T) {
	f := newBrowserFixture(t)
	f.service.now = func() time.Time { return time.Now().Add(LoginTTL + time.Second) }
	if _, err := f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrExpired) {
		t.Fatalf("expired login: %v", err)
	}
	g := newBrowserFixture(t)
	old, err := g.service.sessions.issue(context.Background(), Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	g.authorize(t)
	g.provider.failure = ErrMembership
	if w := g.callback(); w.Code != 403 {
		t.Fatalf("nonmember: %d", w.Code)
	}
	if _, err = g.service.sessions.Verify(context.Background(), old.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatal("confirmed membership loss left another device active")
	}
	if _, err = g.service.Poll(context.Background(), g.proof); !errors.Is(err, ErrDenied) {
		t.Fatal("denied login not terminal")
	}
}

func TestLateFinalCheckCannotOverrideCancellation(t *testing.T) {
	f := newBrowserFixture(t)
	f.authorize(t)
	w := f.callback()
	csrf := csrfFrom(t, w)
	body := url.Values{"transaction": {f.started.Transaction}, "csrf": {csrf}, "decision": {"approve"}}.Encode()
	if w = request(f.handler, "POST", "/auth/native/approve", body, "application/x-www-form-urlencoded", f.cookie); w.Code != 200 {
		t.Fatal(w.Code)
	}
	f.provider.beforeCheck = func() {
		if err := f.service.Cancel(context.Background(), f.proof); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrCancelled) {
		t.Fatalf("late check accepted: %v", err)
	}
}
func TestCancelledLoginAndWrongProofCannotRedeem(t *testing.T) {
	f := newBrowserFixture(t)
	f.authorize(t)
	wrong, _ := randomToken()
	if err := f.service.Cancel(context.Background(), NativeProof{f.proof.Transaction, wrong}); !errors.Is(err, ErrProof) {
		t.Fatal(err)
	}
	if err := f.service.Cancel(context.Background(), f.proof); err != nil {
		t.Fatal(err)
	}
	if f.callback().Code == 200 || f.provider.exchanges.Load() != 0 {
		t.Fatal("cancelled callback performed exchange")
	}
	if _, err := f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrCancelled) {
		t.Fatal(err)
	}
}

func TestBrowserOriginCSRFAndCookieBinding(t *testing.T) {
	f := newBrowserFixture(t)
	valid := url.Values{"transaction": {f.started.Transaction}, "csrf": {f.csrf}}
	r := httptest.NewRequest("POST", "/auth/native/authorize", strings.NewReader(valid.Encode()))
	r.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	r.Header.Set("Origin", "https://attacker.invalid")
	r.AddCookie(f.cookie)
	w := httptest.NewRecorder()
	f.handler.ServeHTTP(w, r)
	if w.Code != 400 {
		t.Fatal("cross-origin authorize")
	}
	for _, values := range []url.Values{
		{"transaction": {f.started.Transaction}},
		{"transaction": {f.started.Transaction}, "csrf": {f.csrf, f.csrf}},
		{"transaction": {f.started.Transaction}, "csrf": {f.csrf}, "redirect_uri": {"https://attacker.invalid"}},
	} {
		if w = request(f.handler, "POST", "/auth/native/authorize", values.Encode(), "application/x-www-form-urlencoded", f.cookie); w.Code != 400 {
			t.Fatal("invalid browser form")
		}
	}
	f.authorize(t)
	if w = request(f.handler, "POST", "/auth/native/authorize", valid.Encode(), "application/x-www-form-urlencoded", f.cookie); w.Code != 400 {
		t.Fatal("CSRF token reused")
	}
	wrong, _ := randomToken()
	w = request(f.handler, "GET", "/auth/gitcode/callback?state="+f.oauthState+"&code=synthetic", "", "", &http.Cookie{Name: authCookie, Value: wrong})
	if w.Code != 400 || f.provider.exchanges.Load() != 0 {
		t.Fatal("wrong browser consumed OAuth state")
	}
	if w = f.callback(); w.Code != 200 {
		t.Fatal("legitimate callback consumed by wrong browser")
	}
}
func TestStrictHTTPAndInternalBoundary(t *testing.T) {
	f := newBrowserFixture(t)
	for _, body := range []string{`{"version":"1","version":"1"}`, `{"unknown":"secret"}`, `{}`, `{} {}`, strings.Repeat("x", MaxBody+1)} {
		w := request(f.handler, "POST", "/auth/native/start", body, "application/json", nil)
		if w.Code != 400 {
			t.Fatalf("invalid JSON accepted: %d", w.Code)
		}
	}
	if w := request(f.handler, "GET", "/auth/internal/verify", "", "", nil); w.Code != 404 {
		t.Fatal("public internal endpoint")
	}
	if w := request(f.handler, "GET", "/auth/ready/", "", "", nil); w.Code != 404 {
		t.Fatal("prefix match")
	}
	for range MaxConcurrent {
		f.service.slots <- struct{}{}
	}
	if w := request(f.handler, "GET", "/auth/ready", "", "", nil); w.Code != 204 {
		t.Fatal("saturation blocked ready")
	}
	if w := request(f.handler, "GET", "/auth/session", "", "", nil); w.Code != 503 {
		t.Fatal("unbounded control requests")
	}
	for range MaxConcurrent {
		<-f.service.slots
	}
	w := request(f.service.InternalHandler(), "GET", "/auth/internal/verify", "", "", nil)
	var result map[string]string
	if json.Unmarshal(w.Body.Bytes(), &result) != nil || w.Code != 401 || w.Header().Get(StatusHeader) != "login_required" {
		t.Fatal("wrong internal error contract")
	}
	r := httptest.NewRequest("GET", "/auth/internal/verify", nil)
	r.Header.Add(SessionHeader, "one")
	r.Header.Add(SessionHeader, "two")
	w = httptest.NewRecorder()
	f.service.InternalHandler().ServeHTTP(w, r)
	if w.Code != 400 {
		t.Fatal("ambiguous header accepted")
	}
}

func TestUnboundOrganizationRemainsBoundAcrossActivate(t *testing.T) {
	s, _, _ := testSessions(t)
	ctx := context.Background()
	if err := s.Activate(ctx, "msinsight-org", ""); err != nil {
		t.Fatal(err)
	}
	v, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if err = s.Activate(ctx, "msinsight-org", ""); err != nil {
		t.Fatal(err)
	}
	if _, err = s.Verify(ctx, v.AccessToken); err != nil {
		t.Fatalf("bound org lost on restart: %v", err)
	}
}

func TestConcurrentFinalExchangeAndPollLimits(t *testing.T) {
	f := newBrowserFixture(t)
	f.authorize(t)
	w := f.callback()
	csrf := csrfFrom(t, w)
	body := url.Values{"transaction": {f.started.Transaction}, "csrf": {csrf}, "decision": {"approve"}}.Encode()
	if w = request(f.handler, "POST", "/auth/native/approve", body, "application/x-www-form-urlencoded", f.cookie); w.Code != 200 {
		t.Fatal(w.Code)
	}
	var clock atomic.Int64
	clock.Store(time.Now().Unix())
	f.service.now = func() time.Time { return time.Unix(clock.Load(), 0) }
	f.service.sessions.now = f.service.now
	entered, release := make(chan struct{}), make(chan struct{})
	var checks atomic.Int32
	f.provider.beforeCheck = func() {
		if checks.Add(1) == 1 {
			close(entered)
			<-release
		}
	}
	type outcome struct {
		result NativeResult
		err    error
	}
	results := make(chan outcome, 2)
	go func() { r, e := f.service.Poll(context.Background(), f.proof); results <- outcome{r, e} }()
	<-entered
	if _, err := f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrSlowDown) {
		close(release)
		t.Fatalf("early poll: %v", err)
	}
	clock.Add(5)
	go func() { r, e := f.service.Poll(context.Background(), f.proof); results <- outcome{r, e} }()
	deadline := time.Now().Add(time.Second)
	for {
		var next int64
		if err := f.service.store.view(context.Background(), func(d *state) error { next = d.Logins[f.proof.Transaction].NextPoll; return nil }); err != nil {
			close(release)
			t.Fatal(err)
		}
		if next >= clock.Load()+5 {
			break
		}
		if time.Now().After(deadline) {
			close(release)
			t.Fatal("second exchange not claimed")
		}
		time.Sleep(time.Millisecond)
	}
	close(release)
	succeeded := 0
	for range 2 {
		o := <-results
		if o.err == nil && o.result.Session != nil {
			succeeded++
		} else if !errors.Is(o.err, ErrExpired) {
			t.Fatalf("unexpected concurrent outcome: %v", o.err)
		}
	}
	if succeeded != 1 {
		t.Fatalf("successful final exchanges: %d", succeeded)
	}
	if checks.Load() != 1 {
		t.Fatal("consumed login replayed provider credentials")
	}
}

func TestFinalExchangePreservesProviderRotationOnLookupFailure(t *testing.T) {
	f := newBrowserFixture(t)
	f.authorize(t)
	w := f.callback()
	csrf := csrfFrom(t, w)
	body := url.Values{"transaction": {f.started.Transaction}, "csrf": {csrf}, "decision": {"approve"}}.Encode()
	if w = request(f.handler, "POST", "/auth/native/approve", body, "application/x-www-form-urlencoded", f.cookie); w.Code != 200 {
		t.Fatal(w.Code)
	}
	var clock atomic.Int64
	clock.Store(time.Now().Unix())
	f.service.now = func() time.Time { return time.Unix(clock.Load(), 0) }
	f.provider.checkFn = func(c credential) (credential, error) {
		c.Token.AccessToken = "rotated-provider-canary"
		return c, ErrUnavailable
	}
	if _, err := f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrUnavailable) {
		t.Fatal(err)
	}
	clock.Add(5)
	f.provider.checkFn = func(c credential) (credential, error) {
		if c.Token.AccessToken != "rotated-provider-canary" {
			return c, ErrRequest
		}
		return c, nil
	}
	if result, err := f.service.Poll(context.Background(), f.proof); err != nil || result.Session == nil {
		t.Fatalf("lost provider rotation: %v", err)
	}
}
