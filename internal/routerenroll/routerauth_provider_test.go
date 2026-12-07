//go:build unix

package routerenroll

import (
	"net/url"
	"os"
	"path/filepath"
	"testing"
)

func TestRouterAuthProviderHasFixedIndependentCallback(t *testing.T) {
	secret := filepath.Join(t.TempDir(), "secret")
	if err := os.WriteFile(secret, []byte("synthetic-oauth-secret-canary"), 0600); err != nil {
		t.Fatal(err)
	}
	g, err := NewRouterAuthGitCode("fixture-app", secret)
	if err != nil {
		t.Fatal(err)
	}
	u, err := url.Parse(g.AuthorizationURL("synthetic-state"))
	if err != nil || u.Scheme+"://"+u.Host+u.Path != authorizeURL || u.Query().Get("redirect_uri") != "https://gateway.codeasier.top/auth/gitcode/callback" || u.Query().Get("scope") != gitcodeScope {
		t.Fatal("new provider callback mismatch")
	}
	legacy := &GitCode{clientID: "fixture-app"}
	u, _ = url.Parse(legacy.AuthorizationURL("synthetic-state"))
	if u.Query().Get("redirect_uri") != EnrollOrigin+"/enroll/gitcode/callback" {
		t.Fatal("legacy callback changed")
	}
	if _, err = NewRouterAuthGitCode("invalid/id", secret); err == nil {
		t.Fatal("invalid client ID")
	}
}
