package routerauth

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strings"
	"time"
)

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}
func writeError(w http.ResponseWriter, err error) {
	status, code, signal := http.StatusServiceUnavailable, ErrUnavailable.Error(), "unavailable"
	switch {
	case errors.Is(err, ErrLoginRequired):
		status, code, signal = 401, ErrLoginRequired.Error(), "login_required"
	case errors.Is(err, ErrSessionExpired):
		status, code, signal = 401, ErrSessionExpired.Error(), "session_expired"
	case errors.Is(err, ErrMembership):
		status, code, signal = 403, ErrMembership.Error(), "membership_required"
	case errors.Is(err, ErrSlowDown):
		status, code, signal = 429, ErrSlowDown.Error(), ""
		w.Header().Set("Retry-After", "5")
	default:
		for _, allowed := range []error{ErrRequest, ErrProof, ErrExpired, ErrCancelled, ErrDenied} {
			if errors.Is(err, allowed) {
				status, code, signal = 400, allowed.Error(), ""
				break
			}
		}
	}
	if signal != "" {
		w.Header().Set(StatusHeader, signal)
	}
	writeJSON(w, status, map[string]string{"code": code, "error": code})
}
func uniqueJSON(d *json.Decoder, depth int) error {
	if depth > 16 {
		return ErrRequest
	}
	token, err := d.Token()
	if err != nil {
		return err
	}
	if delim, ok := token.(json.Delim); ok {
		switch delim {
		case '{':
			seen := map[string]bool{}
			for d.More() {
				key, err := d.Token()
				if err != nil {
					return err
				}
				name, ok := key.(string)
				name = strings.ToLower(name)
				if !ok || seen[name] {
					return ErrRequest
				}
				seen[name] = true
				if err = uniqueJSON(d, depth+1); err != nil {
					return err
				}
			}
			last, err := d.Token()
			if err != nil || last != json.Delim('}') {
				return ErrRequest
			}
		case '[':
			for d.More() {
				if err := uniqueJSON(d, depth+1); err != nil {
					return err
				}
			}
			last, err := d.Token()
			if err != nil || last != json.Delim(']') {
				return ErrRequest
			}
		default:
			return ErrRequest
		}
	}
	return nil
}
func readJSON(w http.ResponseWriter, r *http.Request, v any) bool {
	if r.URL.RawQuery != "" || r.Header.Get("Content-Type") != "application/json" {
		writeError(w, ErrRequest)
		return false
	}
	body, err := io.ReadAll(http.MaxBytesReader(w, r.Body, MaxBody))
	if err != nil {
		writeError(w, ErrRequest)
		return false
	}
	defer clear(body)
	d := json.NewDecoder(strings.NewReader(string(body)))
	if uniqueJSON(d, 0) != nil || d.Decode(new(any)) != io.EOF || decode(body, v) != nil {
		writeError(w, ErrRequest)
		return false
	}
	return true
}
func bearer(r *http.Request) string {
	values := r.Header.Values("Authorization")
	if len(values) == 0 {
		return ""
	}
	if len(values) != 1 || !strings.HasPrefix(values[0], "Bearer ") {
		return "invalid"
	}
	v := strings.TrimPrefix(values[0], "Bearer ")
	if !validToken(v) {
		return "invalid"
	}
	return v
}

// Handler deliberately does not mount the internal verification endpoint.
func (s *Service) Handler() http.Handler {
	methods := map[string]string{
		"/auth/ready": "GET", "/auth/native/start": "POST", "/auth/native/poll": "POST", "/auth/native/cancel": "POST",
		"/auth/native/verify": "GET", "/auth/native/authorize": "POST", "/auth/gitcode/callback": "GET", "/auth/native/approve": "POST",
		"/auth/session": "GET", "/auth/session/refresh": "POST", "/auth/session/logout": "POST",
	}
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", "no-store")
		w.Header().Set("Referrer-Policy", "same-origin")
		w.Header().Set("X-Content-Type-Options", "nosniff")
		method, ok := methods[r.URL.Path]
		if !ok || r.URL.EscapedPath() != r.URL.Path {
			http.NotFound(w, r)
			return
		}
		if r.Method != method {
			w.Header().Set("Allow", method)
			w.WriteHeader(405)
			return
		}
		if r.URL.Path == "/auth/ready" {
			if r.URL.RawQuery != "" {
				writeError(w, ErrRequest)
				return
			}
			if s.store.view(r.Context(), func(d *state) error {
				if d.Epoch < 1 {
					return ErrUnavailable
				}
				return nil
			}) != nil {
				writeError(w, ErrUnavailable)
				return
			}
			w.WriteHeader(204)
			return
		}
		select {
		case s.slots <- struct{}{}:
			defer func() { <-s.slots }()
		default:
			writeError(w, ErrUnavailable)
			return
		}
		ctx, cancel := context.WithTimeout(r.Context(), 20*time.Second)
		defer cancel()
		r = r.WithContext(ctx)
		switch r.URL.Path {
		case "/auth/native/start":
			var v NativeStart
			if !readJSON(w, r, &v) {
				return
			}
			result, err := s.Start(ctx, v)
			if err != nil {
				writeError(w, err)
				return
			}
			writeJSON(w, 201, result)
		case "/auth/native/poll":
			var v NativeProof
			if !readJSON(w, r, &v) {
				return
			}
			result, err := s.Poll(ctx, v)
			if err != nil {
				writeError(w, err)
				return
			}
			writeJSON(w, 200, result)
		case "/auth/native/cancel":
			var v NativeProof
			if !readJSON(w, r, &v) {
				return
			}
			if err := s.Cancel(ctx, v); err != nil {
				writeError(w, err)
				return
			}
			w.WriteHeader(204)
		case "/auth/session/refresh", "/auth/session/logout":
			var v struct {
				RefreshToken string `json:"refresh_token"`
			}
			if !readJSON(w, r, &v) {
				return
			}
			if r.URL.Path == "/auth/session/logout" {
				if err := s.sessions.Logout(ctx, v.RefreshToken); err != nil {
					writeError(w, err)
					return
				}
				w.WriteHeader(204)
				return
			}
			result, err := s.sessions.Refresh(ctx, v.RefreshToken)
			if err != nil {
				writeError(w, err)
				return
			}
			writeJSON(w, 200, result)
		case "/auth/session":
			if r.URL.RawQuery != "" {
				writeError(w, ErrRequest)
				return
			}
			member, err := s.sessions.Status(ctx, bearer(r))
			if err != nil {
				writeError(w, err)
				return
			}
			writeJSON(w, 200, member)
		case "/auth/native/verify":
			s.verifyBrowser(w, r)
		case "/auth/native/authorize":
			s.authorizeBrowser(w, r)
		case "/auth/gitcode/callback":
			s.callbackBrowser(w, r)
		case "/auth/native/approve":
			s.approveBrowser(w, r)
		}
	})
}

// InternalHandler belongs on a protected Unix listener, never the public mux.
func (s *Service) InternalHandler() http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/auth/internal/verify" || r.URL.EscapedPath() != r.URL.Path {
			http.NotFound(w, r)
			return
		}
		if r.Method != "GET" {
			w.WriteHeader(405)
			return
		}
		if r.URL.RawQuery != "" || len(r.Header.Values(SessionHeader)) > 1 || r.ContentLength > 0 || len(r.TransferEncoding) != 0 {
			writeError(w, ErrRequest)
			return
		}
		select {
		case s.slots <- struct{}{}:
			defer func() { <-s.slots }()
		default:
			writeError(w, ErrUnavailable)
			return
		}
		ctx, cancel := context.WithTimeout(r.Context(), 20*time.Second)
		defer cancel()
		_, err := s.sessions.Verify(ctx, r.Header.Get(SessionHeader))
		if err != nil {
			writeError(w, err)
			return
		}
		w.Header().Set("Cache-Control", "no-store")
		w.WriteHeader(204)
	})
}
