package routerauth

import (
	"context"
	"crypto/sha256"
	"encoding/base64"
	"errors"
	"strings"
	"unicode"
)

type login struct {
	FamilyID                                  string
	ID, Challenge, Kind, Label, Short, Status string
	Epoch, Expires, NextPoll, Revision        int64
	BrowserHash, CSRFHash, StateHash          string
	Credential                                credential
}
type NativeStart struct {
	Version         string `json:"version"`
	DeviceKind      string `json:"device_kind"`
	DeviceLabel     string `json:"device_label"`
	Challenge       string `json:"challenge"`
	ChallengeMethod string `json:"challenge_method"`
}
type NativeStarted struct {
	Version         string `json:"version"`
	Transaction     string `json:"transaction"`
	VerificationURI string `json:"verification_uri"`
	ShortCode       string `json:"short_code"`
	ExpiresIn       int64  `json:"expires_in"`
	Interval        int64  `json:"interval"`
}
type NativeProof struct {
	Transaction string `json:"transaction"`
	Verifier    string `json:"verifier"`
}
type NativeResult struct {
	Status   string   `json:"status"`
	Interval int64    `json:"interval,omitempty"`
	Session  *Session `json:"session,omitempty"`
}

func challenge(proof string) string {
	d := sha256.Sum256([]byte(proof))
	return base64.RawURLEncoding.EncodeToString(d[:])
}
func pending(d *state, id string, now int64) (login, error) {
	v, ok := d.Logins[id]
	if !ok {
		return v, ErrProof
	}
	if now >= v.Expires || v.Epoch != d.Epoch {
		return v, ErrExpired
	}
	switch v.Status {
	case "cancelled":
		return v, ErrCancelled
	case "denied":
		return v, ErrDenied
	case "consumed":
		return v, ErrExpired
	}
	return v, nil
}
func proven(d *state, p NativeProof, now int64) (login, error) {
	v, ok := d.Logins[p.Transaction]
	if !validToken(p.Transaction) || !validToken(p.Verifier) || !ok || challenge(p.Verifier) != v.Challenge {
		return v, ErrProof
	}
	return pending(d, p.Transaction, now)
}
func (s *Service) Start(ctx context.Context, r NativeStart) (NativeStarted, error) {
	if r.Version != Version || (r.DeviceKind != "desktop" && r.DeviceKind != "cli") || r.DeviceLabel == "" || len(r.DeviceLabel) > 128 || strings.IndexFunc(r.DeviceLabel, unicode.IsControl) >= 0 || r.ChallengeMethod != "S256" || !validToken(r.Challenge) {
		eventWarn(EventLoginRejected, "stage", "start", "code", codeOf(ErrRequest))
		return NativeStarted{}, ErrRequest
	}
	s.startMu.Lock()
	now := s.now()
	s.startBudget = min(10, s.startBudget+max(0, now.Sub(s.startTime).Seconds()))
	s.startTime = now
	allowed := s.startBudget >= 1
	if allowed {
		s.startBudget--
	}
	s.startMu.Unlock()
	if !allowed {
		eventWarn(EventLoginRejected, "stage", "start", "code", codeOf(ErrSlowDown))
		return NativeStarted{}, ErrSlowDown
	}
	id, err := randomToken()
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "start", "code", codeOf(err))
		return NativeStarted{}, err
	}
	short, err := randomToken()
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "start", "code", codeOf(err))
		return NativeStarted{}, err
	}
	short = strings.ToUpper(short[:4] + "-" + short[4:8])
	err = s.store.update(ctx, func(d *state) error {
		for id, v := range d.Logins {
			if now.Unix() >= v.Expires {
				delete(d.Logins, id)
			}
		}
		if d.Epoch < 1 || len(d.Logins) >= MaxPending {
			return ErrUnavailable
		}
		d.Logins[id] = login{ID: id, Challenge: r.Challenge, Kind: r.DeviceKind, Label: r.DeviceLabel, Short: short, Status: "pending", Epoch: d.Epoch, Expires: now.Add(LoginTTL).Unix(), Revision: 1}
		return nil
	})
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "start", "code", codeOf(err))
	} else {
		eventInfo(EventLoginStarted, "device_kind", r.DeviceKind)
	}
	return NativeStarted{Version, id, Origin + "/auth/native/verify?transaction=" + id, short, int64(LoginTTL.Seconds()), int64(PollInterval.Seconds())}, err
}
func (s *Service) Cancel(ctx context.Context, p NativeProof) error {
	var revoked bool
	err := s.store.update(ctx, func(d *state) error {
		previous, ok := d.Logins[p.Transaction]
		if ok && validToken(p.Transaction) && validToken(p.Verifier) && challenge(p.Verifier) == previous.Challenge && previous.Status == "consumed" && s.now().Unix() < previous.Expires {
			if f, ok := d.Families[previous.FamilyID]; ok {
				f.Revoked = true
				d.Families[f.ID] = f
			}
			previous.Status = "cancelled"
			previous.Revision++
			d.Logins[previous.ID] = previous
			revoked = true
			return nil
		}
		v, err := proven(d, p, s.now().Unix())
		if errors.Is(err, ErrCancelled) {
			return nil
		}
		if err != nil {
			return err
		}
		v.Status = "cancelled"
		v.Revision++
		v.Credential = credential{}
		d.Logins[v.ID] = v
		return nil
	})
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "cancel", "code", codeOf(err))
		return err
	}
	if revoked {
		eventWarn(EventSessionRevoked, "reason", "cancel_after_consume")
		return nil
	}
	eventInfo(EventLoginCancelled)
	return nil
}
func (s *Service) Poll(ctx context.Context, p NativeProof) (NativeResult, error) {
	var claimed login
	err := s.store.update(ctx, func(d *state) error {
		v, err := proven(d, p, s.now().Unix())
		if err != nil {
			return err
		}
		if s.now().Unix() < v.NextPoll {
			return ErrSlowDown
		}
		v.NextPoll = s.now().Add(PollInterval).Unix()
		d.Logins[v.ID] = v
		claimed = v
		return nil
	})
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "poll", "code", codeOf(err))
		return NativeResult{}, err
	}
	if claimed.Status != "approved" {
		return NativeResult{Status: "pending", Interval: 5}, nil
	}
	s.sessions.checksMu.Lock()
	defer s.sessions.checksMu.Unlock()
	s.providerMu.Lock()
	defer s.providerMu.Unlock()
	var policy orgPolicy
	if err = s.store.view(ctx, func(d *state) error {
		current, err := proven(d, p, s.now().Unix())
		if err != nil {
			return err
		}
		if current.Status != "approved" || current.Revision != claimed.Revision {
			return ErrExpired
		}
		policy = policyOf(d)
		return nil
	}); err != nil {
		eventWarn(EventLoginRejected, "stage", "poll_state", "code", codeOf(err))
		return NativeResult{}, err
	}
	if policy.Epoch != claimed.Epoch || s.provider == nil {
		eventWarn(EventLoginRejected, "stage", "policy", "code", codeOf(ErrExpired))
		return NativeResult{}, ErrExpired
	}
	c, err := s.provider.check(ctx, claimed.Credential, policy)
	if err != nil {
		membership := errors.Is(err, ErrMembership)
		if membership {
			if e := s.rejectLoginMember(ctx, claimed, claimed.Credential.Member.UserID); e != nil {
				return NativeResult{}, e
			}
		} else if c.Token != claimed.Credential.Token {
			// Provider refresh may commit before membership lookup fails. Keep the
			// rotated token without granting a session or replaying its predecessor.
			if e := s.store.update(ctx, func(d *state) error {
				current, e := proven(d, p, s.now().Unix())
				if e != nil {
					return e
				}
				if current.Status != "approved" || current.Revision != claimed.Revision || policyOf(d) != policy {
					return ErrExpired
				}
				current.Credential = c
				current.Revision++
				d.Logins[current.ID] = current
				return nil
			}); e != nil {
				eventWarn(EventLoginRejected, "stage", "provider_state", "code", codeOf(e))
				return NativeResult{}, e
			}
		}
		if !membership {
			eventWarn(EventLoginRejected, "stage", "provider", "code", codeOf(err))
		}
		return NativeResult{}, err
	}
	v, err := s.sessions.issueWith(ctx, c.Member, func(d *state, familyID string) error {
		current, err := proven(d, p, s.now().Unix())
		if err != nil {
			return err
		}
		if current.Status != "approved" || current.Revision != claimed.Revision || policyOf(d) != policy {
			return ErrExpired
		}
		current.Status = "consumed"
		current.FamilyID = familyID
		current.Revision++
		current.Credential = credential{}
		d.Logins[current.ID] = current
		c.Revision = d.Credentials[c.Member.UserID].Revision + 1
		d.Credentials[c.Member.UserID] = c
		return nil
	})
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "issue", "code", codeOf(err))
		return NativeResult{}, err
	}
	eventInfo(EventLoginCompleted, "device_kind", claimed.Kind)
	return NativeResult{Status: "authenticated", Session: &v}, nil
}

func (s *Service) rejectLoginMember(ctx context.Context, claimed login, user string) error {
	err := s.store.update(ctx, func(d *state) error {
		v, err := pending(d, claimed.ID, s.now().Unix())
		if err != nil {
			return err
		}
		if v.Revision != claimed.Revision || v.Status != claimed.Status {
			return ErrExpired
		}
		if user != "" {
			revokeMember(d, v.Epoch, user)
		}
		v.Status = "denied"
		v.Revision++
		v.Credential = credential{}
		d.Logins[v.ID] = v
		return nil
	})
	if err != nil {
		eventWarn(EventLoginRejected, "stage", "member", "code", codeOf(err))
		return err
	}
	eventWarn(EventLoginMemberRejected)
	return nil
}
