//go:build unix

package routerauth

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestProtocolFixture(t *testing.T) {
	data, err := os.ReadFile("../../testdata/router-auth-v1/protocol.json")
	if err != nil {
		t.Fatal(err)
	}
	var f struct {
		Version       string      `json:"version"`
		Origin        string      `json:"origin"`
		SessionHeader string      `json:"session_header"`
		StatusHeader  string      `json:"status_header"`
		Access        int64       `json:"access_ttl_seconds"`
		Refresh       int64       `json:"refresh_ttl_seconds"`
		Lease         int64       `json:"membership_ttl_seconds"`
		Login         int64       `json:"login_ttl_seconds"`
		Poll          int64       `json:"poll_interval_seconds"`
		Start         NativeStart `json:"native_start"`
		Session       Session     `json:"session"`
	}
	if json.Unmarshal(data, &f) != nil || f.Version != Version || f.Origin != Origin || f.SessionHeader != SessionHeader || f.StatusHeader != StatusHeader || f.Access != int64(AccessTTL.Seconds()) || f.Refresh != int64(RefreshTTL.Seconds()) || f.Lease != int64(MembershipTTL.Seconds()) || f.Login != int64(LoginTTL.Seconds()) || f.Poll != int64(PollInterval.Seconds()) || !validToken(f.Session.AccessToken) || !validToken(f.Session.RefreshToken) || !validToken(f.Start.Challenge) {
		t.Fatal("fixture drift")
	}
}

func TestDatabaseRollbackAndCrashFailClosed(t *testing.T) {
	s, directory, authority, key := testStore(t)
	before, err := os.ReadFile(filepath.Join(directory, "auth.sqlite3"))
	if err != nil {
		t.Fatal(err)
	}
	if err = s.update(context.Background(), func(d *state) error { d.Epoch++; return nil }); err != nil {
		t.Fatal(err)
	}
	if err = s.Close(); err != nil {
		t.Fatal(err)
	}
	if err = os.WriteFile(filepath.Join(directory, "auth.sqlite3"), before, 0600); err != nil {
		t.Fatal(err)
	}
	if _, err = OpenStore(directory, authority, key); !errors.Is(err, ErrContinuity) {
		t.Fatalf("old database accepted: %v", err)
	}

	s2, dir2, anchor2, key2 := testStore(t)
	s2.afterCheckpoint = func() error { return errors.New("injected crash") }
	if err = s2.update(context.Background(), func(d *state) error { d.Epoch++; return nil }); err == nil {
		t.Fatal("crash not injected")
	}
	if err = s2.view(context.Background(), func(*state) error { return nil }); !errors.Is(err, ErrContinuity) {
		t.Fatalf("in-process mismatch: %v", err)
	}
	if err = s2.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err = OpenStore(dir2, anchor2, key2); !errors.Is(err, ErrContinuity) {
		t.Fatalf("crash reopened: %v", err)
	}
}

func TestStoreRejectsUnknownSchemaSymlinkAndReset(t *testing.T) {
	s, directory, authority, key := testStore(t)
	if err := Initialize(directory, authority, key); err == nil {
		t.Fatal("initialized existing state")
	}
	if _, err := s.db.Exec("PRAGMA user_version=99"); err != nil {
		t.Fatal(err)
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := OpenStore(directory, authority, key); err == nil {
		t.Fatal("future schema reset")
	}
	other := filepath.Join(t.TempDir(), "key-link")
	if err := os.Symlink(key, other); err != nil {
		t.Fatal(err)
	}
	if _, err := OpenStore(directory, authority, other); err == nil {
		t.Fatal("symlink key accepted")
	}
}

func TestStoredProviderAndRouterSecretsAreNotPlaintext(t *testing.T) {
	s, directory, authority, _ := testStore(t)
	canary := "provider-token-canary-not-a-real-key"
	if err := s.update(context.Background(), func(d *state) error {
		c := credential{}
		c.Token.AccessToken = canary
		d.Credentials["user"] = c
		return nil
	}); err != nil {
		t.Fatal(err)
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}
	for _, dir := range []string{directory, authority} {
		entries, err := os.ReadDir(dir)
		if err != nil {
			t.Fatal(err)
		}
		for _, entry := range entries {
			if !entry.IsDir() {
				data, err := os.ReadFile(filepath.Join(dir, entry.Name()))
				if err != nil {
					t.Fatal(err)
				}
				if bytes.Contains(data, []byte(canary)) {
					t.Fatal("plaintext provider token")
				}
			}
		}
	}
}

func TestAbsoluteFamilyLifetimeAndZeroLease(t *testing.T) {
	s, _, now := testSessions(t)
	ctx := context.Background()
	v, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if s.SetMembershipTTL(-time.Second) == nil || s.SetMembershipTTL(301*time.Second) == nil {
		t.Fatal("invalid lease accepted")
	}
	if err = s.SetMembershipTTL(0); err != nil {
		t.Fatal(err)
	}
	s.check = func(context.Context, string) (Member, error) { return Member{}, ErrUnavailable }
	if _, err = s.Verify(ctx, v.AccessToken); !errors.Is(err, ErrUnavailable) {
		t.Fatal("zero lease reused cached membership")
	}
	*now = now.Add(RefreshTTL)
	if _, err = s.Refresh(ctx, v.RefreshToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("family expiry: %v", err)
	}
}

func TestLogoutDuringMemberCheckCannotReviveSession(t *testing.T) {
	s, _, now := testSessions(t)
	ctx := context.Background()
	v, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	*now = now.Add(MembershipTTL)
	s.check = func(context.Context, string) (Member, error) {
		if err := s.Logout(ctx, v.RefreshToken); err != nil {
			t.Fatal(err)
		}
		return v.Member, nil
	}
	if _, err = s.Verify(ctx, v.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("late check revived logout: %v", err)
	}
}

func TestRestartDoesNotExtendMemberLease(t *testing.T) {
	store, directory, authority, key := testStore(t)
	manager := NewSessions(store, nil)
	now := time.Unix(1800000000, 0)
	manager.now = func() time.Time { return now }
	ctx := context.Background()
	if err := manager.Activate(ctx, "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	v, err := manager.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if err = store.Close(); err != nil {
		t.Fatal(err)
	}
	reopened, err := OpenStore(directory, authority, key)
	if err != nil {
		t.Fatal(err)
	}
	defer reopened.Close()
	manager = NewSessions(reopened, nil)
	now = now.Add(MembershipTTL)
	manager.now = func() time.Time { return now }
	if err = manager.Activate(ctx, "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	if _, err = manager.Verify(ctx, v.AccessToken); !errors.Is(err, ErrUnavailable) {
		t.Fatalf("restart extended lease: %v", err)
	}
}
