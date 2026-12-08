//go:build unix

package routerauth

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"net/url"
	"strings"
	"sync"
	"testing"
)

type eventRecord struct {
	level string
	msg   string
	attrs map[string]string
}

type captureHandler struct {
	mu      sync.Mutex
	records []eventRecord
}

func (h *captureHandler) Enabled(context.Context, slog.Level) bool { return true }

func (h *captureHandler) Handle(_ context.Context, r slog.Record) error {
	rec := eventRecord{level: r.Level.String(), msg: r.Message, attrs: map[string]string{}}
	r.Attrs(func(a slog.Attr) bool {
		rec.attrs[a.Key] = fmt.Sprint(a.Value.Any())
		return true
	})
	h.mu.Lock()
	h.records = append(h.records, rec)
	h.mu.Unlock()
	return nil
}

func (h *captureHandler) WithAttrs([]slog.Attr) slog.Handler { return h }
func (h *captureHandler) WithGroup(string) slog.Handler      { return h }

func captureEvents(t *testing.T) *captureHandler {
	t.Helper()
	h := &captureHandler{}
	previous := slog.Default()
	slog.SetDefault(slog.New(h))
	t.Cleanup(func() { slog.SetDefault(previous) })
	return h
}

func (h *captureHandler) snapshot() []eventRecord {
	h.mu.Lock()
	defer h.mu.Unlock()
	return append([]eventRecord(nil), h.records...)
}

func (h *captureHandler) count(name string) int {
	total := 0
	for _, rec := range h.snapshot() {
		if rec.attrs["event"] == name {
			total++
		}
	}
	return total
}

func (h *captureHandler) has(name, key, value string) bool {
	for _, rec := range h.snapshot() {
		if rec.attrs["event"] == name && rec.attrs[key] == value {
			return true
		}
	}
	return false
}

func (h *captureHandler) logged() string {
	var b strings.Builder
	for _, rec := range h.snapshot() {
		b.WriteString(rec.level)
		b.WriteByte(' ')
		b.WriteString(rec.msg)
		for key, value := range rec.attrs {
			b.WriteByte(' ')
			b.WriteString(key)
			b.WriteByte('=')
			b.WriteString(value)
		}
		b.WriteByte('\n')
	}
	return b.String()
}

func approveFixture(t *testing.T, f *browserFixture) *NativeResult {
	t.Helper()
	f.authorize(t)
	w := f.callback()
	csrf := csrfFrom(t, w)
	body := url.Values{"transaction": {f.started.Transaction}, "csrf": {csrf}, "decision": {"approve"}}.Encode()
	if w = request(f.handler, "POST", "/auth/native/approve", body, "application/x-www-form-urlencoded", f.cookie); w.Code != 200 {
		t.Fatalf("approve: %d", w.Code)
	}
	result, err := f.service.Poll(context.Background(), f.proof)
	if err != nil || result.Session == nil {
		t.Fatalf("poll: %v", err)
	}
	return &result
}

func TestAuthEventsCoverLifecycleAndRejections(t *testing.T) {
	h := captureEvents(t)
	f := newBrowserFixture(t)
	if _, err := f.service.sessions.Verify(context.Background(), ""); !errors.Is(err, ErrLoginRequired) {
		t.Fatalf("unauthenticated verify: %v", err)
	}
	if h.count(EventVerifyRejected) != 0 {
		t.Fatalf("unauthenticated traffic must not emit events: %s", h.logged())
	}
	result := approveFixture(t, f)
	if _, err := f.service.Poll(context.Background(), f.proof); !errors.Is(err, ErrExpired) {
		t.Fatalf("second redemption: %v", err)
	}
	if err := f.service.Cancel(context.Background(), f.proof); err != nil {
		t.Fatal(err)
	}
	if _, err := f.service.sessions.Verify(context.Background(), result.Session.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("revoked session still verifies: %v", err)
	}
	if h.count(EventLoginStarted) != 1 || !h.has(EventLoginStarted, "device_kind", "desktop") {
		t.Fatalf("login started event missing: %s", h.logged())
	}
	if h.count(EventLoginCompleted) != 1 || !h.has(EventLoginCompleted, "device_kind", "desktop") {
		t.Fatalf("login completed event missing: %s", h.logged())
	}
	if !h.has(EventLoginRejected, "code", ErrExpired.Error()) {
		t.Fatalf("redemption rejection missing: %s", h.logged())
	}
	if !h.has(EventSessionRevoked, "reason", "cancel_after_consume") {
		t.Fatalf("cancel revocation event missing: %s", h.logged())
	}
	if !h.has(EventVerifyRejected, "code", ErrSessionExpired.Error()) {
		t.Fatalf("verify rejection event missing: %s", h.logged())
	}
}

func TestAuthEventsRecordRefreshReplayAndLogout(t *testing.T) {
	h := captureEvents(t)
	s, _, _ := testSessions(t)
	ctx := context.Background()
	first, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if _, err = s.Refresh(ctx, first.RefreshToken); err != nil {
		t.Fatal(err)
	}
	if _, err = s.Refresh(ctx, first.RefreshToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("replay accepted: %v", err)
	}
	if err = s.Logout(ctx, first.RefreshToken); err != nil {
		t.Fatal(err)
	}
	if err = s.Logout(ctx, "not-a-token"); !errors.Is(err, ErrRequest) {
		t.Fatalf("invalid logout: %v", err)
	}
	if h.count(EventSessionRefreshed) != 1 {
		t.Fatalf("refresh event missing: %s", h.logged())
	}
	if h.count(EventSessionReplayRejected) != 1 {
		t.Fatalf("replay event missing: %s", h.logged())
	}
	if !h.has(EventSessionRevoked, "reason", "logout") {
		t.Fatalf("logout revocation event missing: %s", h.logged())
	}
	if !h.has(EventSessionLogoutRejected, "code", ErrRequest.Error()) {
		t.Fatalf("logout rejection event missing: %s", h.logged())
	}
}

func TestAuthEventsNeverCarrySecrets(t *testing.T) {
	h := captureEvents(t)
	f := newBrowserFixture(t)
	result := approveFixture(t, f)
	rotated, err := f.service.sessions.Refresh(context.Background(), result.Session.RefreshToken)
	if err != nil {
		t.Fatal(err)
	}
	if err = f.service.sessions.Logout(context.Background(), rotated.RefreshToken); err != nil {
		t.Fatal(err)
	}
	secrets := []string{
		f.started.Transaction,
		f.proof.Verifier,
		f.started.ShortCode,
		f.oauthState,
		f.csrf,
		f.cookie.Value,
		result.Session.AccessToken,
		result.Session.RefreshToken,
		rotated.AccessToken,
		rotated.RefreshToken,
		"user-1",
		"alice",
		"synthetic-code",
	}
	logged := h.logged()
	for _, secret := range secrets {
		if secret == "" {
			t.Fatal("empty secret fixture")
		}
		if strings.Contains(logged, secret) {
			t.Fatalf("event log leaked %q: %s", secret, logged)
		}
	}
}
