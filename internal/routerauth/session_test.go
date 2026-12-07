//go:build unix

package routerauth

import (
	"context"
	"errors"
	"os"
	"path/filepath"
	"sync"
	"testing"
	"time"
)

func testStore(t *testing.T) (*Store, string, string, string) {
	t.Helper()
	root := t.TempDir()
	state, authority, key := filepath.Join(root, "state"), filepath.Join(root, "authority"), filepath.Join(root, "key")
	if err := os.WriteFile(key, make([]byte, 32), 0600); err != nil {
		t.Fatal(err)
	}
	if err := Initialize(state, authority, key); err != nil {
		t.Fatal(err)
	}
	s, err := OpenStore(state, authority, key)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = s.Close() })
	return s, state, authority, key
}

func testSessions(t *testing.T) (*Sessions, *Store, *time.Time) {
	t.Helper()
	s, _, _, _ := testStore(t)
	now := time.Unix(1800000000, 0)
	sessions := NewSessions(s, func(context.Context, string) (Member, error) {
		return Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"}, nil
	})
	sessions.now = func() time.Time { return now }
	if err := sessions.Activate(context.Background(), "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	return sessions, s, &now
}

func TestSessionRotationRevocationAndAbsoluteExpiry(t *testing.T) {
	s, _, now := testSessions(t)
	ctx := context.Background()
	first, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if first.AccessExpiresAt != now.Add(10*time.Minute).Unix() || first.RefreshExpiresAt != now.Add(30*24*time.Hour).Unix() {
		t.Fatal("incorrect lifetimes")
	}
	if _, err = s.Verify(ctx, first.AccessToken); err != nil {
		t.Fatal(err)
	}
	*now = now.Add(11 * time.Minute)
	if _, err = s.Verify(ctx, first.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("expired: %v", err)
	}
	second, err := s.Refresh(ctx, first.RefreshToken)
	if err != nil {
		t.Fatal(err)
	}
	if second.RefreshToken == first.RefreshToken || second.RefreshExpiresAt != first.RefreshExpiresAt {
		t.Fatal("rotation extended family")
	}
	if _, err = s.Refresh(ctx, first.RefreshToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("replay: %v", err)
	}
	if _, err = s.Verify(ctx, second.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("replay did not revoke family: %v", err)
	}
	third, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if err = s.Logout(ctx, third.RefreshToken); err != nil {
		t.Fatal(err)
	}
	if err = s.Logout(ctx, third.RefreshToken); err != nil {
		t.Fatal(err)
	}
	if _, err = s.Verify(ctx, third.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("logout: %v", err)
	}
}

func TestMembershipLeaseAndPolicyChange(t *testing.T) {
	s, _, now := testSessions(t)
	ctx := context.Background()
	v, err := s.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	s.check = func(context.Context, string) (Member, error) { return Member{}, ErrUnavailable }
	*now = now.Add(299 * time.Second)
	if _, err = s.Verify(ctx, v.AccessToken); err != nil {
		t.Fatal(err)
	}
	*now = now.Add(time.Second)
	if _, err = s.Verify(ctx, v.AccessToken); !errors.Is(err, ErrUnavailable) {
		t.Fatalf("stale lease allowed: %v", err)
	}
	s.check = func(context.Context, string) (Member, error) { return Member{}, ErrMembership }
	if _, err = s.Verify(ctx, v.AccessToken); !errors.Is(err, ErrMembership) {
		t.Fatalf("nonmember: %v", err)
	}
	if err = s.Activate(ctx, "other-org", "org-2"); err != nil {
		t.Fatal(err)
	}
	if _, err = s.Verify(ctx, v.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("old epoch: %v", err)
	}
}

func TestConcurrentRefreshDoesNotLeaveReplayUsable(t *testing.T) {
	s, _, _ := testSessions(t)
	v, err := s.issue(context.Background(), Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	var wg sync.WaitGroup
	results := make(chan Session, 2)
	for range 2 {
		wg.Go(func() {
			if r, err := s.Refresh(context.Background(), v.RefreshToken); err == nil {
				results <- r
			}
		})
	}
	wg.Wait()
	close(results)
	count := 0
	for r := range results {
		count++
		if _, err = s.Verify(context.Background(), r.AccessToken); !errors.Is(err, ErrSessionExpired) {
			t.Fatalf("replayed family remains live: %v", err)
		}
	}
	if count != 1 {
		t.Fatalf("successful rotations: %d", count)
	}
}

func TestStoreContinuityWrongKeyAndSingleWriter(t *testing.T) {
	s, directory, authority, key := testStore(t)
	if _, err := OpenStore(directory, authority, key); err == nil {
		t.Fatal("second writer")
	}
	if _, err := OpenStore(filepath.Join(t.TempDir(), "other"), authority, key); err == nil {
		t.Fatal("authority reused by another directory")
	}
	ctx := context.Background()
	before, err := os.ReadFile(filepath.Join(authority, "head.json"))
	if err != nil {
		t.Fatal(err)
	}
	if err = s.update(ctx, func(d *state) error { d.Epoch++; return nil }); err != nil {
		t.Fatal(err)
	}
	if err = s.Close(); err != nil {
		t.Fatal(err)
	}
	if err = os.WriteFile(filepath.Join(authority, "head.json"), before, 0600); err != nil {
		t.Fatal(err)
	}
	if _, err = OpenStore(directory, authority, key); !errors.Is(err, ErrContinuity) {
		t.Fatalf("rolled back authority: %v", err)
	}
}

func TestStoreSecretsNotPlainAndRestartPreservesRevocation(t *testing.T) {
	s, directory, authority, key := testStore(t)
	manager := NewSessions(s, nil)
	ctx := context.Background()
	if err := manager.Activate(ctx, "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	v, err := manager.issue(ctx, Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	if err = manager.Logout(ctx, v.RefreshToken); err != nil {
		t.Fatal(err)
	}
	if err = s.Close(); err != nil {
		t.Fatal(err)
	}
	s2, err := OpenStore(directory, authority, key)
	if err != nil {
		t.Fatal(err)
	}
	defer s2.Close()
	if _, err = NewSessions(s2, nil).Verify(ctx, v.AccessToken); !errors.Is(err, ErrSessionExpired) {
		t.Fatalf("revocation lost: %v", err)
	}
	if err = s2.Close(); err != nil {
		t.Fatal(err)
	}
	if err = os.WriteFile(key, []byte("01234567890123456789012345678901"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err = OpenStore(directory, authority, key); err == nil {
		t.Fatal("wrong key accepted")
	}
}
