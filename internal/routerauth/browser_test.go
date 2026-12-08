package routerauth

import (
	"net/http/httptest"
	"strings"
	"testing"
)

func TestRenderPageHeadersAndBranding(t *testing.T) {
	w := httptest.NewRecorder()
	renderPage(w, pageData{
		Short:       "ABCD-EFGH",
		Device:      "CodeasierRouter Linux",
		Message:     "message",
		Action:      "/auth/native/authorize",
		Transaction: "tx",
		CSRF:        "csrf",
	})
	if got := w.Header().Get("Content-Type"); got != "text/html; charset=utf-8" {
		t.Fatalf("unexpected content type %q", got)
	}
	if got := w.Header().Get("Cache-Control"); got != "no-store" {
		t.Fatalf("unexpected cache control %q", got)
	}
	csp := w.Header().Get("Content-Security-Policy")
	if csp != authCSP || !strings.Contains(csp, "style-src 'sha256-"+styleDigest(authCSS)+"'") {
		t.Fatalf("unexpected CSP %q", csp)
	}
	body := w.Body.String()
	for _, want := range []string{
		`class="brand"`,
		`class="code-box"`,
		`class="code-value"`,
		"ABCD-EFGH",
		"CodeasierRouter Linux",
		`action="/auth/native/authorize"`,
		`name="transaction"`,
		`value="tx"`,
		`name="csrf"`,
		`value="csrf"`,
		"待核验 · Step 1/2",
		"gateway.codeasier.top",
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
	member := Member{UserID: "u1", Username: "alice", OrganizationID: "org1"}
	w := httptest.NewRecorder()
	renderPage(w, pageData{
		Short:       "ABCD-EFGH",
		Device:      "dev",
		Message:     "check",
		Action:      "/auth/native/approve",
		Transaction: "tx",
		CSRF:        "csrf",
		Account:     &member,
	})
	body := w.Body.String()
	for _, want := range []string{
		"alice",
		"u1",
		"org1",
		`name="decision" value="approve"`,
		`name="decision" value="deny"`,
		"GitCode 已核验 · Step 2/2",
	} {
		if !strings.Contains(body, want) {
			t.Fatalf("step 2 page missing %q", want)
		}
	}
	for tone, badge := range map[string]string{"approved": "已批准 · Approved", "denied": "已拒绝 · Denied"} {
		w = httptest.NewRecorder()
		renderPage(w, pageData{Short: "ABCD-EFGH", Device: "dev", Message: "done", Tone: tone})
		body = w.Body.String()
		if !strings.Contains(body, badge) {
			t.Fatalf("tone %q badge missing", tone)
		}
		if strings.Contains(body, "<form") {
			t.Fatalf("result page must not render a form for tone %q", tone)
		}
	}
}

func TestRenderPageEscapesDeviceLabel(t *testing.T) {
	w := httptest.NewRecorder()
	renderPage(w, pageData{Short: "ABCD-EFGH", Device: "<script>alert(1)</script>", Message: "m"})
	if strings.Contains(w.Body.String(), "<script>alert(1)</script>") {
		t.Fatal("device label must be escaped")
	}
}
