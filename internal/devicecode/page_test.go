package devicecode

import (
	"net/http/httptest"
	"strings"
	"testing"
)

func TestRenderPageHeadersAndBranding(t *testing.T) {
	w := httptest.NewRecorder()
	Page{
		Device:      "CodeasierRouter Linux",
		Action:      "/auth/native/authorize",
		Transaction: "tx",
		CSRF:        "csrf",
	}.Render(w)
	if got := w.Header().Get("Content-Type"); got != "text/html; charset=utf-8" {
		t.Fatalf("unexpected content type %q", got)
	}
	if got := w.Header().Get("Cache-Control"); got != "no-store" {
		t.Fatalf("unexpected cache control %q", got)
	}
	if w.Header().Get("Content-Security-Policy") != csp || !strings.Contains(w.Body.String(), "<style>"+css+"</style>") {
		t.Fatal("unexpected CSP or style")
	}
	body := w.Body.String()
	for _, want := range []string{
		`name="code" required`,
		"CodeasierRouter Linux",
		`action="/auth/native/authorize"`,
		`name="transaction"`,
		`value="tx"`,
		`name="csrf"`,
		`value="csrf"`,
	} {
		if !strings.Contains(body, want) {
			t.Fatalf("page missing %q", want)
		}
	}
	if strings.Contains(body, "<script") || strings.Contains(body, "src=") || strings.Contains(body, "<link") {
		t.Fatal("page must not reference scripts or external resources")
	}
}

func TestRenderPageStates(t *testing.T) {
	member := Account{ID: "u1", Username: "alice", Organization: "org1"}
	w := httptest.NewRecorder()
	Page{
		Device:      "dev",
		Action:      "/auth/native/approve",
		Transaction: "tx",
		CSRF:        "csrf",
		Account:     &member,
	}.Render(w)
	body := w.Body.String()
	for _, want := range []string{
		"alice",
		"u1",
		"org1",
		`name="decision" value="approve"`,
		`name="decision" value="deny"`,
		"确认授权",
	} {
		if !strings.Contains(body, want) {
			t.Fatalf("step 2 page missing %q", want)
		}
	}
	for _, tone := range []string{Approved, Denied, Locked} {
		w = httptest.NewRecorder()
		Page{Result: tone}.Render(w)
		body = w.Body.String()
		if !strings.Contains(body, tone) {
			t.Fatalf("tone %q badge missing", tone)
		}
		if strings.Contains(body, "<form") {
			t.Fatalf("result page must not render a form for tone %q", tone)
		}
	}
}

func TestRenderPageEscapesDeviceLabel(t *testing.T) {
	w := httptest.NewRecorder()
	Page{Device: "<script>alert(1)</script>", Action: "/auth/native/authorize"}.Render(w)
	if strings.Contains(w.Body.String(), "<script>alert(1)</script>") {
		t.Fatal("device label must be escaped")
	}
}
