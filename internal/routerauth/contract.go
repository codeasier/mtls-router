package routerauth

import (
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"time"
)

const (
	Origin        = "https://gateway.codeasier.top"
	Version       = "1"
	SessionHeader = "X-Codeasier-Session"
	StatusHeader  = "X-Codeasier-Auth-Status"
	AccessTTL     = 10 * time.Minute
	RefreshTTL    = 30 * 24 * time.Hour
	MembershipTTL = 300 * time.Second
	LoginTTL      = 10 * time.Minute
	PollInterval  = 5 * time.Second
	MaxBody       = 16 * 1024
	MaxPending    = 1024
	MaxConcurrent = 32
)

var (
	ErrUnavailable    = errors.New("AUTH_UNAVAILABLE")
	ErrContinuity     = errors.New("AUTH_CONTINUITY_UNAVAILABLE")
	ErrLoginRequired  = errors.New("ROUTER_LOGIN_REQUIRED")
	ErrSessionExpired = errors.New("ROUTER_SESSION_EXPIRED")
	ErrMembership     = errors.New("ORG_MEMBERSHIP_REQUIRED")
	ErrRequest        = errors.New("AUTH_INVALID_REQUEST")
	ErrProof          = errors.New("AUTH_INVALID_PROOF")
	ErrExpired        = errors.New("AUTH_LOGIN_EXPIRED")
	ErrCancelled      = errors.New("AUTH_LOGIN_CANCELLED")
	ErrDenied         = errors.New("AUTH_LOGIN_DENIED")
	ErrSlowDown       = errors.New("AUTH_SLOW_DOWN")
)

type Member struct {
	UserID         string `json:"user_id"`
	Username       string `json:"username"`
	OrganizationID string `json:"organization_id"`
}

// Session contains native-only secrets. Never add a String or logging method.
type Session struct {
	Version          string `json:"version"`
	AccessToken      string `json:"access_token"`
	RefreshToken     string `json:"refresh_token"`
	AccessExpiresAt  int64  `json:"access_expires_at"`
	RefreshExpiresAt int64  `json:"refresh_expires_at"`
	Audience         string `json:"audience"`
	SessionID        string `json:"session_id"`
	PolicyEpoch      int64  `json:"policy_epoch"`
	Member
}

// SessionStatus is safe for native status output; it cannot carry credentials.
type SessionStatus struct {
	Version          string `json:"version"`
	Audience         string `json:"audience"`
	SessionID        string `json:"session_id"`
	PolicyEpoch      int64  `json:"policy_epoch"`
	AccessExpiresAt  int64  `json:"access_expires_at"`
	RefreshExpiresAt int64  `json:"refresh_expires_at"`
	Member
}

func digest(s string) string { v := sha256.Sum256([]byte(s)); return hex.EncodeToString(v[:]) }
func randomToken() (string, error) {
	var v [32]byte
	if _, err := rand.Read(v[:]); err != nil {
		return "", ErrUnavailable
	}
	return base64.RawURLEncoding.EncodeToString(v[:]), nil
}
func validToken(v string) bool {
	b, err := base64.RawURLEncoding.DecodeString(v)
	return err == nil && len(b) == 32 && base64.RawURLEncoding.EncodeToString(b) == v
}
