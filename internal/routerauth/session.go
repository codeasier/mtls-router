package routerauth

import (
	"context"
	"errors"
	"regexp"
	"sync"
	"time"
)

var identifier = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`)

type MembershipCheck func(context.Context, string) (Member, error)
type Sessions struct {
	store    *Store
	check    MembershipCheck
	now      func() time.Time
	checksMu sync.Mutex
	leaseTTL time.Duration
}

func NewSessions(store *Store, check MembershipCheck) *Sessions {
	return &Sessions{store: store, check: check, now: time.Now, leaseTTL: MembershipTTL}
}

// SetMembershipTTL is configured before serving requests, never by callers.
func (s *Sessions) SetMembershipTTL(ttl time.Duration) error {
	if ttl < 0 || ttl > MembershipTTL || ttl%time.Second != 0 {
		return ErrRequest
	}
	s.leaseTTL = ttl
	return nil
}
func (s *Sessions) Activate(ctx context.Context, path, id string) error {
	if !identifier.MatchString(path) || id != "" && !identifier.MatchString(id) {
		return ErrRequest
	}
	return s.store.update(ctx, func(d *state) error {
		if d.OrgPath != path || d.ExpectedOrgID != id {
			d.Epoch++
			d.OrgPath, d.OrgID = path, id
			d.ExpectedOrgID = id
			d.Members = map[string]lease{}
		}
		return nil
	})
}

func (s *Sessions) issue(ctx context.Context, member Member) (Session, error) {
	return s.issueWith(ctx, member, nil)
}
func (s *Sessions) issueWith(ctx context.Context, member Member, consume func(*state, string) error) (Session, error) {
	id, err := randomToken()
	if err != nil {
		return Session{}, err
	}
	v, err := s.tokens()
	if err != nil {
		return Session{}, err
	}
	now := s.now().Unix()
	err = s.store.update(ctx, func(d *state) error {
		if consume != nil {
			if err := consume(d, id); err != nil {
				return err
			}
		}
		if d.Epoch < 1 || !identifier.MatchString(member.UserID) || !identifier.MatchString(member.OrganizationID) || member.Username == "" || len(member.Username) > 256 {
			return ErrMembership
		}
		if d.OrgID == "" {
			d.OrgID = member.OrganizationID
		}
		if d.OrgID != member.OrganizationID {
			return ErrUnavailable
		}
		prune(d, now)
		if len(d.Families) >= 10000 {
			return ErrUnavailable
		}
		f := family{ID: id, Epoch: d.Epoch, Member: member, Expires: now + int64(RefreshTTL.Seconds())}
		d.Families[id] = f
		d.Members[member.UserID] = lease{Member: member, Verified: now}
		s.attach(d, &v, f, now)
		return nil
	})
	return v, err
}
func (s *Sessions) tokens() (Session, error) {
	a, err := randomToken()
	if err != nil {
		return Session{}, err
	}
	r, err := randomToken()
	if err != nil {
		return Session{}, err
	}
	return Session{Version: Version, AccessToken: a, RefreshToken: r, Audience: Origin}, nil
}
func (s *Sessions) attach(d *state, v *Session, f family, now int64) {
	v.SessionID, v.PolicyEpoch, v.Member, v.RefreshExpiresAt = f.ID, f.Epoch, f.Member, f.Expires
	v.AccessExpiresAt = min(now+int64(AccessTTL.Seconds()), f.Expires)
	d.Access[digest(v.AccessToken)] = access{Family: f.ID, Expires: v.AccessExpiresAt}
	d.Refresh[digest(v.RefreshToken)] = refresh{Family: f.ID}
}
func active(d *state, id string, now int64) (family, error) {
	f, ok := d.Families[id]
	if !ok || f.Revoked || f.Epoch != d.Epoch || now >= f.Expires {
		return f, ErrSessionExpired
	}
	return f, nil
}
func prune(d *state, now int64) {
	for id, f := range d.Families {
		if f.Expires <= now || f.Epoch != d.Epoch {
			delete(d.Families, id)
		}
	}
	for key, a := range d.Access {
		if _, ok := d.Families[a.Family]; !ok || a.Expires <= now {
			delete(d.Access, key)
		}
	}
	for key, r := range d.Refresh {
		if _, ok := d.Families[r.Family]; !ok {
			delete(d.Refresh, key)
		}
	}
}
func (s *Sessions) checked(ctx context.Context, id string, force bool) (family, error) {
	// Serialize provider rechecks without holding the storage lock. Every result
	// is checked against the live epoch/family again before being committed.
	s.checksMu.Lock()
	defer s.checksMu.Unlock()
	var f family
	var cached bool
	err := s.store.view(ctx, func(d *state) error {
		var err error
		f, err = active(d, id, s.now().Unix())
		if err != nil {
			return err
		}
		l, ok := d.Members[f.Member.UserID]
		cached = !force && ok && l.Member == f.Member && s.now().Unix() >= l.Verified && s.now().Unix()-l.Verified < int64(s.leaseTTL.Seconds())
		return nil
	})
	if err != nil || cached {
		return f, err
	}
	if s.check == nil {
		return family{}, ErrUnavailable
	}
	verifiedAt := s.now().Unix()
	m, checkErr := s.check(ctx, f.Member.UserID)
	if checkErr != nil && !errors.Is(checkErr, ErrMembership) {
		return family{}, ErrUnavailable
	}
	if checkErr == nil && (m.UserID != f.Member.UserID || m.OrganizationID != f.Member.OrganizationID) {
		return family{}, ErrUnavailable
	}
	err = s.store.update(ctx, func(d *state) error {
		current, err := active(d, id, s.now().Unix())
		if err != nil {
			return err
		}
		if current.Epoch != f.Epoch || current.Member != f.Member {
			return ErrSessionExpired
		}
		if errors.Is(checkErr, ErrMembership) {
			for key, other := range d.Families {
				if other.Epoch == f.Epoch && other.Member.UserID == f.Member.UserID {
					other.Revoked = true
					d.Families[key] = other
				}
			}
			delete(d.Members, f.Member.UserID)
		} else {
			d.Members[f.Member.UserID] = lease{Member: f.Member, Verified: verifiedAt}
		}
		return nil
	})
	if err != nil {
		return family{}, err
	}
	if checkErr != nil {
		return family{}, checkErr
	}
	return f, nil
}

func revokeMember(d *state, epoch int64, user string) {
	for id, f := range d.Families {
		if f.Epoch == epoch && f.Member.UserID == user {
			f.Revoked = true
			d.Families[id] = f
		}
	}
	delete(d.Members, user)
}
func (s *Sessions) Verify(ctx context.Context, token string) (Member, error) {
	if token == "" {
		return Member{}, ErrLoginRequired
	}
	if !validToken(token) {
		eventWarn(EventVerifyRejected, "code", codeOf(ErrSessionExpired))
		return Member{}, ErrSessionExpired
	}
	var a access
	err := s.store.view(ctx, func(d *state) error {
		var ok bool
		a, ok = d.Access[digest(token)]
		if !ok || s.now().Unix() >= a.Expires {
			return ErrSessionExpired
		}
		_, err := active(d, a.Family, s.now().Unix())
		return err
	})
	if err != nil {
		eventWarn(EventVerifyRejected, "code", codeOf(err))
		return Member{}, err
	}
	f, err := s.checked(ctx, a.Family, false)
	if err != nil {
		eventWarn(EventVerifyRejected, "code", codeOf(err))
		return Member{}, err
	}
	// A logout/policy change during the network request must win.
	err = s.store.view(ctx, func(d *state) error {
		_, err := active(d, a.Family, s.now().Unix())
		if s.now().Unix() >= a.Expires {
			return ErrSessionExpired
		}
		return err
	})
	if err != nil {
		eventWarn(EventVerifyRejected, "code", codeOf(err))
	}
	return f.Member, err
}

func (s *Sessions) Status(ctx context.Context, token string) (SessionStatus, error) {
	if _, err := s.Verify(ctx, token); err != nil {
		return SessionStatus{}, err
	}
	var status SessionStatus
	err := s.store.view(ctx, func(d *state) error {
		a, ok := d.Access[digest(token)]
		if !ok || s.now().Unix() >= a.Expires {
			return ErrSessionExpired
		}
		f, err := active(d, a.Family, s.now().Unix())
		if err != nil {
			return err
		}
		status = SessionStatus{Version: Version, Audience: Origin, SessionID: f.ID, PolicyEpoch: f.Epoch, AccessExpiresAt: a.Expires, RefreshExpiresAt: f.Expires, Member: f.Member}
		return nil
	})
	return status, err
}
func (s *Sessions) Refresh(ctx context.Context, token string) (Session, error) {
	if !validToken(token) {
		eventWarn(EventSessionRefreshRejected, "code", codeOf(ErrSessionExpired))
		return Session{}, ErrSessionExpired
	}
	var old refresh
	var replay bool
	err := s.store.view(ctx, func(d *state) error {
		var ok bool
		old, ok = d.Refresh[digest(token)]
		if !ok {
			return ErrSessionExpired
		}
		replay = old.Used
		_, err := active(d, old.Family, s.now().Unix())
		return err
	})
	if err != nil {
		eventWarn(EventSessionRefreshRejected, "code", codeOf(err))
		return Session{}, err
	}
	if replay {
		err := s.rejectReplay(ctx, old.Family)
		eventWarn(EventSessionReplayRejected, "code", codeOf(err))
		return Session{}, err
	}
	if _, err = s.checked(ctx, old.Family, true); err != nil {
		eventWarn(EventSessionRefreshRejected, "code", codeOf(err))
		return Session{}, err
	}
	v, err := s.tokens()
	if err != nil {
		eventWarn(EventSessionRefreshRejected, "code", codeOf(err))
		return Session{}, err
	}
	replay = false
	err = s.store.update(ctx, func(d *state) error {
		r, ok := d.Refresh[digest(token)]
		if !ok {
			return ErrSessionExpired
		}
		f, err := active(d, r.Family, s.now().Unix())
		if err != nil {
			return err
		}
		if r.Used {
			f.Revoked = true
			d.Families[f.ID] = f
			replay = true
			return nil
		}
		r.Used = true
		d.Refresh[digest(token)] = r
		prune(d, s.now().Unix())
		s.attach(d, &v, f, s.now().Unix())
		return nil
	})
	switch {
	case err == nil && replay:
		eventWarn(EventSessionReplayRejected, "code", codeOf(ErrSessionExpired))
		err = ErrSessionExpired
	case err != nil:
		eventWarn(EventSessionRefreshRejected, "code", codeOf(err))
	default:
		eventInfo(EventSessionRefreshed)
	}
	return v, err
}
func (s *Sessions) rejectReplay(ctx context.Context, id string) error {
	err := s.store.update(ctx, func(d *state) error {
		if f, ok := d.Families[id]; ok {
			f.Revoked = true
			d.Families[id] = f
		}
		return nil
	})
	if err != nil {
		return err
	}
	return ErrSessionExpired
}
func (s *Sessions) Logout(ctx context.Context, token string) error {
	if !validToken(token) {
		eventWarn(EventSessionLogoutRejected, "code", codeOf(ErrRequest))
		return ErrRequest
	}
	err := s.store.update(ctx, func(d *state) error {
		if r, ok := d.Refresh[digest(token)]; ok {
			if f, ok := d.Families[r.Family]; ok {
				f.Revoked = true
				d.Families[f.ID] = f
			}
		}
		return nil
	})
	if err != nil {
		eventWarn(EventSessionLogoutRejected, "code", codeOf(err))
		return err
	}
	eventInfo(EventSessionRevoked, "reason", "logout")
	return nil
}
