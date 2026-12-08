package routerauth

import (
	"errors"
	"log/slog"
)

const (
	EventServiceStarted         = "auth.service.started"
	EventLoginStarted           = "auth.login.started"
	EventLoginCompleted         = "auth.login.completed"
	EventLoginRejected          = "auth.login.rejected"
	EventLoginCancelled         = "auth.login.cancelled"
	EventLoginMemberRejected    = "auth.login.member_rejected"
	EventSessionRefreshed       = "auth.session.refreshed"
	EventSessionRefreshRejected = "auth.session.refresh_rejected"
	EventSessionReplayRejected  = "auth.session.replay_rejected"
	EventSessionRevoked         = "auth.session.revoked"
	EventSessionLogoutRejected  = "auth.session.logout_rejected"
	EventVerifyRejected         = "auth.verify.rejected"
	EventStoreContinuity        = "auth.store.continuity_error"
)

func eventInfo(name string, args ...any) {
	slog.Info("auth_event", append([]any{"event", name}, args...)...)
}

func eventWarn(name string, args ...any) {
	slog.Warn("auth_event", append([]any{"event", name}, args...)...)
}

func codeOf(err error) string {
	switch {
	case err == nil:
		return ""
	case errors.Is(err, ErrUnavailable):
		return ErrUnavailable.Error()
	case errors.Is(err, ErrContinuity):
		return ErrContinuity.Error()
	case errors.Is(err, ErrLoginRequired):
		return ErrLoginRequired.Error()
	case errors.Is(err, ErrSessionExpired):
		return ErrSessionExpired.Error()
	case errors.Is(err, ErrMembership):
		return ErrMembership.Error()
	case errors.Is(err, ErrRequest):
		return ErrRequest.Error()
	case errors.Is(err, ErrProof):
		return ErrProof.Error()
	case errors.Is(err, ErrExpired):
		return ErrExpired.Error()
	case errors.Is(err, ErrCancelled):
		return ErrCancelled.Error()
	case errors.Is(err, ErrDenied):
		return ErrDenied.Error()
	case errors.Is(err, ErrSlowDown):
		return ErrSlowDown.Error()
	default:
		return "AUTH_INTERNAL"
	}
}
