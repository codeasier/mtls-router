package routerenroll

import (
	"context"

	"crypto/subtle"

	"encoding/json"
	"errors"

	"net/http"
	"net/url"

	"github.com/codeasier/mtls-router/internal/devicecode"
)

const browserCookie = "__Host-codeasier-enroll"

type browserTransaction struct {
	nativeTransaction
	Attempts                         int
	CodeOK                           bool
	BrowserHash, CSRFHash, StateHash string
	StateUsed                        bool
	AccountJSON                      string
}

func readBrowser(ctx context.Context, reader policyReader, id string) (browserTransaction, error) {
	v, err := readNative(ctx, reader, id)
	if err != nil {
		return browserTransaction{}, err
	}
	var b browserTransaction
	b.nativeTransaction = v
	err = reader.QueryRowContext(ctx, "SELECT browser_hash,csrf_hash,COALESCE(state_hash,''),state_used,account_json,code_attempts,code_ok FROM enrollment_transactions WHERE id=?", id).Scan(&b.BrowserHash, &b.CSRFHash, &b.StateHash, &b.StateUsed, &b.AccountJSON, &b.Attempts, &b.CodeOK)
	return b, err
}
func sameDigest(a, b string) bool {
	return len(a) == 64 && len(b) == 64 && subtle.ConstantTimeCompare([]byte(a), []byte(b)) == 1
}
func browserBinding(r *http.Request) string {
	value := ""
	count := 0
	for _, cookie := range r.Cookies() {
		if cookie.Name == browserCookie {
			value = cookie.Value
			count++
		}
	}
	if count != 1 || !validProof(value) {
		return ""
	}
	return value
}
func strictValues(values url.Values, allowed ...string) bool {
	set := map[string]bool{}
	for _, key := range allowed {
		set[key] = true
	}
	for key, value := range values {
		if !set[key] || len(value) != 1 {
			return false
		}
	}
	return true
}
func browserForm(w http.ResponseWriter, r *http.Request, allowed ...string) bool {
	if r.Header.Get("Origin") != EnrollOrigin || r.Header.Get("Content-Type") != "application/x-www-form-urlencoded" || r.URL.RawQuery != "" || r.ParseForm() != nil || !strictValues(r.PostForm, allowed...) {
		WriteError(w, InvalidRequest)
		return false
	}
	return true
}

func displayAccount(a Account) *devicecode.Account {
	return &devicecode.Account{Username: a.Username, ID: a.ID, Organization: a.Organization.Path + "（" + a.Organization.ID + "）"}
}
func (s *Service) validBrowser(ctx context.Context, tx *writeTx, id, cookie, csrf string) (browserTransaction, error) {
	if !validProof(id) || !validProof(cookie) {
		return browserTransaction{}, errors.New(InvalidRequest)
	}
	v, err := readBrowser(ctx, tx, id)
	if err != nil {
		return v, errors.New(InvalidRequest)
	}
	p, err := readPolicy(ctx, tx)
	if err != nil {
		return v, ErrStorage
	}
	if p.Epoch != v.Epoch || s.now().Unix() >= v.ExpiresAt || v.Status == "cancelled" || v.Status == "expired" || v.Status == "denied" || v.Status == "issued" {
		return v, errors.New(EnrollmentExpired)
	}
	if !sameDigest(v.BrowserHash, Digest([]byte(cookie))) || (csrf != "" && (!validProof(csrf) || !sameDigest(v.CSRFHash, Digest([]byte(csrf))))) {
		return v, errors.New(InvalidRequest)
	}
	return v, nil
}

func (s *Service) verifyHTTP(w http.ResponseWriter, r *http.Request) {
	query, err := url.ParseQuery(r.URL.RawQuery)
	if err != nil || !strictValues(query, "transaction") || !validProof(query.Get("transaction")) {
		WriteError(w, InvalidRequest)
		return
	}
	id := query.Get("transaction")
	cookie := browserBinding(r)
	if cookie == "" {
		cookie, err = randomProof()
		if err != nil {
			WriteError(w, ServiceUnavailable)
			return
		}
	}
	csrf, err := randomProof()
	if err != nil {
		WriteError(w, ServiceUnavailable)
		return
	}
	var page devicecode.Page
	err = s.store.transaction(r.Context(), func(tx *writeTx) error {
		v, err := readBrowser(r.Context(), tx, id)
		if err != nil {
			return errors.New(InvalidRequest)
		}
		p, err := readPolicy(r.Context(), tx)
		if err != nil {
			return ErrStorage
		}
		if p.Epoch != v.Epoch || s.now().Unix() >= v.ExpiresAt || v.Status == "cancelled" || v.Status == "expired" || v.Status == "denied" || v.Status == "issued" {
			return errors.New(EnrollmentExpired)
		}
		if v.BrowserHash != "" && !sameDigest(v.BrowserHash, Digest([]byte(cookie))) {
			return errors.New(InvalidRequest)
		}
		page = devicecode.Page{Device: v.Label, Retry: v.CodeOK, Transaction: v.ID, CSRF: csrf}
		if v.Status == "pending" || v.Status == "failed" {
			page.Action = "/enroll/native/authorize"
		} else if v.Status == "verified" {
			if !v.CodeOK {
				return errors.New(EnrollmentExpired)
			}
			var account Account
			if json.Unmarshal([]byte(v.AccountJSON), &account) != nil {
				return ErrStorage
			}
			page.Account = displayAccount(account)
			page.Action = "/enroll/native/approve"
		} else {
			return nil
		}
		_, err = tx.ExecContext(r.Context(), "UPDATE enrollment_transactions SET browser_hash=?,csrf_hash=?,version=version+1 WHERE id=?", Digest([]byte(cookie)), Digest([]byte(csrf)), id)
		return err
	})
	if err != nil {
		WriteError(w, publicCode(err))
		return
	}
	http.SetCookie(w, &http.Cookie{Name: browserCookie, Value: cookie, Path: "/", Secure: true, HttpOnly: true, SameSite: http.SameSiteLaxMode, MaxAge: int(EnrollmentTTL.Seconds())})
	page.Render(w)
}
func (s *Service) authorizeHTTP(w http.ResponseWriter, r *http.Request) {
	if !browserForm(w, r, "transaction", "csrf", "code") {
		return
	}
	id, csrf := r.PostForm.Get("transaction"), r.PostForm.Get("csrf")
	if csrf == "" {
		WriteError(w, InvalidRequest)
		return
	}
	var retry *devicecode.Page
	state, err := randomProof()
	if err != nil {
		WriteError(w, ServiceUnavailable)
		return
	}
	err = s.store.transaction(r.Context(), func(tx *writeTx) error {
		v, err := s.validBrowser(r.Context(), tx, id, browserBinding(r), csrf)
		if err != nil {
			return err
		}
		if v.Status != "pending" && v.Status != "failed" {
			return errors.New(InvalidRequest)
		}
		if !v.CodeOK && !devicecode.Matches(r.PostForm.Get("code"), v.ShortCode) {
			status, csrfHash := v.Status, Digest([]byte(state))
			retry = &devicecode.Page{Device: v.Label, Transaction: id, CSRF: state, Wrong: true, Action: "/enroll/native/authorize"}
			if v.Attempts+1 >= devicecode.MaxAttempts {
				status, csrfHash = "denied", ""
				retry = &devicecode.Page{Result: devicecode.Locked}
			}
			_, err = tx.ExecContext(r.Context(), "UPDATE enrollment_transactions SET code_attempts=code_attempts+1,status=?,csrf_hash=?,failure_code='',version=version+1 WHERE id=?", status, csrfHash, id)
			return err
		}
		_, err = tx.ExecContext(r.Context(), "UPDATE enrollment_transactions SET status='authorizing',code_ok=1,state_hash=?,state_used=0,csrf_hash='',version=version+1 WHERE id=?", Digest([]byte(state)), id)
		return err
	})
	if err != nil {
		WriteError(w, publicCode(err))
		return
	}
	if retry != nil {
		retry.Render(w)
		return
	}
	w.Header().Set("Location", s.provider.AuthorizationURL(state))
	w.WriteHeader(http.StatusSeeOther)
}

func (s *Service) callbackHTTP(w http.ResponseWriter, r *http.Request) {
	query, err := url.ParseQuery(r.URL.RawQuery)
	if err != nil || !strictValues(query, "state", "code", "error", "error_description", "client_id", "scopes", "response_type") || !validProof(query.Get("state")) || len(query.Get("code")) > 4096 || len(query.Get("error")) > 128 || len(query.Get("error_description")) > 1024 || (query.Get("client_id") != "" && query.Get("client_id") != s.provider.clientID) || (query.Get("response_type") != "" && query.Get("response_type") != "code") {
		WriteError(w, InvalidRequest)
		return
	}
	cookie := browserBinding(r)
	var claimed browserTransaction
	err = s.store.transaction(r.Context(), func(tx *writeTx) error {
		var id string
		if tx.QueryRowContext(r.Context(), "SELECT id FROM enrollment_transactions WHERE state_hash=?", Digest([]byte(query.Get("state")))).Scan(&id) != nil {
			return errors.New(InvalidRequest)
		}
		v, err := s.validBrowser(r.Context(), tx, id, cookie, "")
		if err != nil {
			return err
		}
		if v.Status != "authorizing" || v.StateUsed || !v.CodeOK {
			return errors.New(InvalidRequest)
		}
		_, err = tx.ExecContext(r.Context(), "UPDATE enrollment_transactions SET state_used=1,status='verifying',version=version+1 WHERE id=?", id)
		claimed = v
		claimed.Version++
		claimed.Status = "verifying"
		return err
	})
	if err != nil {
		WriteError(w, publicCode(err))
		return
	}
	if query.Get("error") != "" || query.Get("code") == "" {
		reason := "provider_denied"
		if query.Get("error") == "" {
			reason = "oauth_code_missing"
		}
		s.rejectBrowser(r.Context(), claimed, EnrollmentDenied, reason, 0)
		WriteError(w, EnrollmentDenied)
		return
	}
	token, err := s.provider.Exchange(r.Context(), query.Get("code"))
	if err != nil {
		code, reason, providerStatus := providerPublicFailure(err)
		s.rejectBrowser(r.Context(), claimed, code, reason, providerStatus)
		WriteError(w, code)
		return
	}
	account, err := s.provider.User(r.Context(), token.AccessToken)
	if err != nil {
		code, reason, providerStatus := providerPublicFailure(err)
		s.rejectBrowser(r.Context(), claimed, code, reason, providerStatus)
		WriteError(w, code)
		return
	}
	policy, err := readPolicy(r.Context(), s.store.db)
	if err != nil {
		WriteError(w, ServiceUnavailable)
		return
	}
	checkedVersion, err := s.memberVersion(r.Context(), claimed.Epoch, account.ID)
	if err != nil {
		WriteError(w, ServiceUnavailable)
		return
	}
	decision, err := s.provider.Membership(r.Context(), token.AccessToken, account, policy)
	if err != nil || decision.Code != "" {
		code, reason, providerStatus := ServiceUnavailable, "membership_lookup_unavailable", 0
		if err != nil {
			code, reason, providerStatus = providerPublicFailure(err)
		} else {
			code, reason, providerStatus = decision.Code, decision.Reason, decision.ProviderStatus
		}
		if err == nil && confirmedMembershipLoss(decision) {
			if s.recordMembershipLoss(r.Context(), claimed.Epoch, account.ID, checkedVersion) != nil {
				code, reason = ServiceUnavailable, "membership_loss_record_failed"
			}
		}
		s.rejectBrowser(r.Context(), claimed, code, reason, providerStatus)
		WriteError(w, code)
		return
	}
	account.Organization = decision.Organization
	csrf, err := randomProof()
	if err != nil {
		WriteError(w, ServiceUnavailable)
		return
	}
	err = s.store.transaction(r.Context(), func(tx *writeTx) error {
		v, err := s.validBrowser(r.Context(), tx, claimed.ID, cookie, "")
		if err != nil {
			return err
		}
		if v.Status != "verifying" || v.Version != claimed.Version {
			return errors.New(OperationConflict)
		}
		if err := bindOrganization(r.Context(), tx, v.Epoch, account.Organization); err != nil {
			return err
		}
		if err := s.store.saveGitCodeToken(r.Context(), tx, v.Epoch, account, token); err != nil {
			return err
		}
		encoded, err := json.Marshal(account)
		if err != nil {
			return ErrStorage
		}
		_, err = tx.ExecContext(r.Context(), "UPDATE enrollment_transactions SET status='verified',user_id=?,account_json=?,csrf_hash=?,version=version+1 WHERE id=?", account.ID, string(encoded), Digest([]byte(csrf)), v.ID)
		return err
	})
	if err != nil {
		WriteError(w, publicCode(err))
		return
	}
	devicecode.Page{Device: claimed.Label, Transaction: claimed.ID, CSRF: csrf, Action: "/enroll/native/approve", Account: displayAccount(account)}.Render(w)
}
func (s *Service) rejectBrowser(ctx context.Context, claimed browserTransaction, code, reason string, providerStatus int) {
	s.logProviderFailure(code, reason, providerStatus)
	s.finishBrowserFailure(ctx, claimed, code)
}
func (s *Service) finishBrowserFailure(ctx context.Context, claimed browserTransaction, code string) {
	_ = s.store.transaction(ctx, func(tx *writeTx) error {
		status := "failed"
		if code == EnrollmentDenied || code == MembershipRequired || code == ReauthRequired {
			status = "denied"
		}
		_, err := tx.ExecContext(ctx, "UPDATE enrollment_transactions SET status=?,failure_code=?,version=version+1 WHERE id=? AND version=? AND status='verifying'", status, code, claimed.ID, claimed.Version)
		return err
	})
}
func (s *Service) denyVerified(ctx context.Context, claimed browserTransaction, code string) error {
	return s.store.transaction(ctx, func(tx *writeTx) error {
		_, err := tx.ExecContext(ctx, "UPDATE enrollment_transactions SET status='denied',failure_code=?,version=version+1 WHERE id=? AND version=? AND status='verified'", code, claimed.ID, claimed.Version)
		return err
	})
}

func (s *Service) approveHTTP(w http.ResponseWriter, r *http.Request) {
	if !browserForm(w, r, "transaction", "csrf", "decision") {
		return
	}
	id, csrf, decision := r.PostForm.Get("transaction"), r.PostForm.Get("csrf"), r.PostForm.Get("decision")
	if csrf == "" || (decision != "approve" && decision != "deny") {
		WriteError(w, InvalidRequest)
		return
	}
	var claimed browserTransaction
	err := s.store.transaction(r.Context(), func(tx *writeTx) error {
		v, err := s.validBrowser(r.Context(), tx, id, browserBinding(r), csrf)
		if err != nil {
			return err
		}
		if v.Status != "verified" || !v.CodeOK {
			return errors.New(InvalidRequest)
		}
		claimed = v
		return nil
	})
	if err != nil {
		WriteError(w, publicCode(err))
		return
	}
	var account Account
	if json.Unmarshal([]byte(claimed.AccountJSON), &account) != nil {
		WriteError(w, ServiceUnavailable)
		return
	}
	var version int64
	var checkedVersion int64
	if decision == "approve" {
		var encrypted []byte
		if s.store.db.QueryRowContext(r.Context(), "SELECT t.version,t.ciphertext,u.version FROM gitcode_tokens t JOIN users u ON u.epoch=t.epoch AND u.user_id=t.user_id WHERE t.epoch=? AND t.user_id=?", claimed.Epoch, claimed.UserID).Scan(&version, &encrypted, &checkedVersion) != nil {
			WriteError(w, ServiceUnavailable)
			return
		}
		var token GitCodeToken
		if s.store.decrypt(encrypted, tokenAAD(claimed.Epoch, claimed.UserID, version), &token) != nil {
			WriteError(w, ServiceUnavailable)
			return
		}
		policy, err := readPolicy(r.Context(), s.store.db)
		if err != nil {
			WriteError(w, ServiceUnavailable)
			return
		}
		membership, err := s.provider.Membership(r.Context(), token.AccessToken, account, policy)
		if err != nil || membership.Code != "" {
			code, reason, providerStatus := ServiceUnavailable, "membership_lookup_unavailable", 0
			if err != nil {
				code, reason, providerStatus = providerPublicFailure(err)
			} else {
				code, reason, providerStatus = membership.Code, membership.Reason, membership.ProviderStatus
			}
			if err == nil && confirmedMembershipLoss(membership) {
				if s.recordMembershipLoss(r.Context(), claimed.Epoch, account.ID, checkedVersion) != nil {
					code, reason = ServiceUnavailable, "membership_loss_record_failed"
				} else if s.denyVerified(r.Context(), claimed, MembershipRequired) != nil {
					code, reason = ServiceUnavailable, "membership_loss_record_failed"
				}
			} else if code == MembershipRequired || code == ReauthRequired {
				if s.denyVerified(r.Context(), claimed, code) != nil {
					code, reason = ServiceUnavailable, "enrollment_failure_record_failed"
				}
			}
			s.logProviderFailure(code, reason, providerStatus)
			WriteError(w, code)
			return
		}
	}
	err = s.store.transaction(r.Context(), func(tx *writeTx) error {
		v, err := s.validBrowser(r.Context(), tx, id, browserBinding(r), csrf)
		if err != nil {
			return err
		}
		if v.Status != "verified" || v.Version != claimed.Version {
			return errors.New(OperationConflict)
		}
		if decision == "approve" {
			var current int64
			if tx.QueryRowContext(r.Context(), "SELECT version FROM gitcode_tokens WHERE epoch=? AND user_id=?", v.Epoch, v.UserID).Scan(&current) != nil || current != version {
				return errors.New(OperationConflict)
			}
		}
		status := "denied"
		if decision == "approve" {
			status = "approved"
		}
		_, err = tx.ExecContext(r.Context(), "UPDATE enrollment_transactions SET status=?,csrf_hash='',version=version+1 WHERE id=?", status, id)
		return err
	})
	if err != nil {
		WriteError(w, publicCode(err))
		return
	}
	result := devicecode.Denied
	if decision == "approve" {
		result = devicecode.Approved
	}
	devicecode.Page{Result: result}.Render(w)
}
