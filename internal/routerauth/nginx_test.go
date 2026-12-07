//go:build unix

package routerauth

import (
	"bytes"
	"context"
	"crypto/x509"
	"encoding/pem"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

func TestRealNginxDoubleCredentialsAndErrorIsolation(t *testing.T) {
	nginx, err := exec.LookPath("nginx")
	if err != nil {
		t.Skip("real nginx unavailable")
	}
	store, _, _, _ := testStore(t)
	service := NewService(store, &fakeProvider{})
	var clock atomic.Int64
	clock.Store(time.Now().Unix())
	service.sessions.now = func() time.Time { return time.Unix(clock.Load(), 0) }
	if err := service.Activate(context.Background(), "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	v, err := service.sessions.issue(context.Background(), Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"})
	if err != nil {
		t.Fatal(err)
	}
	dir, err := os.MkdirTemp("", "auth-nginx-")
	if err != nil {
		t.Fatal(err)
	}
	defer os.RemoveAll(dir)
	socket := filepath.Join(dir, "auth.sock")
	ln, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer ln.Close()
	var verifierLeak atomic.Bool
	verifier := &http.Server{Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "" || r.Header.Get("X-Api-Key") != "" || r.Header.Get("Cookie") != "" || r.URL.RawQuery != "" || r.ContentLength > 0 {
			verifierLeak.Store(true)
		}
		service.InternalHandler().ServeHTTP(w, r)
	})}
	go func() { _ = verifier.Serve(ln) }()
	defer verifier.Close()
	control := httptest.NewServer(service.Handler())
	defer control.Close()
	var calls atomic.Int32
	var modelLeak atomic.Bool
	firstUpload := make(chan struct{})
	finishStream := make(chan struct{})
	model := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls.Add(1)
		if r.Header.Get(SessionHeader) != "" || r.Header.Get("X-Codeasier-User") != "" || r.Header.Get(StatusHeader) != "" {
			modelLeak.Store(true)
		}
		w.Header().Set(StatusHeader, "session_expired")
		w.Header().Set(SessionHeader, "reserved-response-canary")
		if r.Header.Get("Authorization") != "Bearer synthetic-model-key" && r.Header.Get("X-Api-Key") != "synthetic-model-key" {
			w.WriteHeader(401)
			_, _ = io.WriteString(w, `{"error":"business_key_rejected"}`)
			return
		}
		if r.URL.Path == "/v1/backend-failure" {
			w.WriteHeader(500)
			_, _ = io.WriteString(w, `{"error":"business_failure"}`)
			return
		}
		if r.URL.Path == "/v1/upload" {
			var prefix [3]byte
			if _, err := io.ReadFull(r.Body, prefix[:]); err != nil {
				w.WriteHeader(400)
				return
			}
			close(firstUpload)
			if _, err := io.Copy(io.Discard, r.Body); err != nil {
				w.WriteHeader(400)
				return
			}
			w.WriteHeader(204)
			return
		}
		w.Header().Set("Content-Type", "text/event-stream")
		_, _ = io.WriteString(w, "data: first\n\n")
		w.(http.Flusher).Flush()
		if r.URL.Path == "/v1/stream" {
			select {
			case <-finishStream:
				_, _ = io.WriteString(w, "data: done\n\n")
			case <-r.Context().Done():
			}
			return
		}
		_, _ = io.Copy(w, r.Body)
	}))
	defer model.Close()
	tlsSource := httptest.NewTLSServer(http.NotFoundHandler())
	defer tlsSource.Close()
	cert := tlsSource.TLS.Certificates[0]
	key, err := x509.MarshalPKCS8PrivateKey(cert.PrivateKey)
	if err != nil {
		t.Fatal(err)
	}
	certPath, keyPath := filepath.Join(dir, "cert.pem"), filepath.Join(dir, "key.pem")
	if os.WriteFile(certPath, pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: cert.Certificate[0]}), 0600) != nil || os.WriteFile(keyPath, pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: key}), 0600) != nil {
		t.Fatal("synthetic TLS setup")
	}
	port, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := port.Addr().String()
	_ = port.Close()
	config, err := os.ReadFile("../../deploy/nginx/codeasier-app-auth.conf.example")
	if err != nil {
		t.Fatal(err)
	}
	replacer := strings.NewReplacer("listen 443 ssl;", "listen "+address+" ssl;", "/etc/nginx/tls/gateway-fullchain.pem", certPath, "/etc/nginx/tls/gateway-key.pem", keyPath,
		"127.0.0.1:19103", strings.TrimPrefix(control.URL, "http://"), "/run/codeasier-router-auth/verify.sock", socket, "REPLACE_WITH_VERIFIED_BACKEND:20128", strings.TrimPrefix(model.URL, "http://"), "/var/log/nginx/codeasier-auth-error.log", filepath.Join(dir, "error.log"))
	full := "daemon off; master_process off; error_log " + filepath.Join(dir, "process.log") + " crit; pid " + filepath.Join(dir, "nginx.pid") + "; events {} http { client_body_temp_path " + dir + "; proxy_temp_path " + dir + "; " + replacer.Replace(string(config)) + " }"
	path := filepath.Join(dir, "nginx.conf")
	if os.WriteFile(path, []byte(full), 0600) != nil {
		t.Fatal("nginx config")
	}
	var output bytes.Buffer
	cmd := exec.Command(nginx, "-p", dir+"/", "-c", path)
	cmd.Stdout, cmd.Stderr = &output, &output
	if err = cmd.Start(); err != nil {
		t.Fatal(err)
	}
	defer func() { _ = cmd.Process.Signal(os.Interrupt); _ = cmd.Wait() }()
	client := tlsSource.Client()
	client.Timeout = 3 * time.Second
	base := "https://" + address
	deadline := time.Now().Add(3 * time.Second)
	for {
		response, err := client.Get(base + "/auth/ready")
		if err == nil {
			_ = response.Body.Close()
			if response.StatusCode != 204 {
				t.Fatal("ready", response.StatusCode)
			}
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("nginx startup: %v", err)
		}
		time.Sleep(10 * time.Millisecond)
	}
	call := func(path, token, business string) (int, string, string) {
		t.Helper()
		r, _ := http.NewRequest("POST", base+path, strings.NewReader("streamed-payload"))
		r.Header.Set("Authorization", business)
		r.Header.Set("X-Api-Key", "synthetic-alt-key")
		r.Header.Set("Cookie", "must-not-reach-verifier")
		r.Header.Set("X-Codeasier-User", "spoofed")
		if token != "" {
			r.Header.Set(SessionHeader, token)
		}
		response, err := client.Do(r)
		if err != nil {
			t.Fatal(err)
		}
		defer response.Body.Close()
		if response.Header.Get(SessionHeader) != "" {
			t.Fatal("model response reserved header escaped")
		}
		data, err := io.ReadAll(response.Body)
		if err != nil {
			t.Fatal(err)
		}
		return response.StatusCode, response.Header.Get(StatusHeader), string(data)
	}
	for _, path := range []string{"/v1/models", "/v1/usage", "/v1/chat/completions", "/v1/images/generations", "/unknown-model-path"} {
		status, signal, _ := call(path, "", "Bearer synthetic-model-key")
		if status != 401 || signal != "login_required" {
			t.Fatal("key-only accepted", path, status, signal)
		}
	}
	if calls.Load() != 0 {
		t.Fatal("unauthorized requests reached model")
	}
	status, signal, body := call("/v1/models?key=synthetic-query-canary", v.AccessToken, "")
	if status != 401 || signal != "" || !strings.Contains(body, "business_key_rejected") {
		t.Fatal("business rejection conflated", status, signal)
	}
	status, signal, body = call("/v1/chat/completions", v.AccessToken, "Bearer synthetic-model-key")
	if status != 200 || signal != "" || !strings.Contains(body, "streamed-payload") || !strings.Contains(body, "data: first") {
		t.Fatal("double credential proxy", status, signal)
	}
	keyRequest, _ := http.NewRequest("GET", base+"/v1/models", nil)
	keyRequest.Header.Set("X-Api-Key", "synthetic-model-key")
	keyRequest.Header.Set(SessionHeader, v.AccessToken)
	keyResponse, err := client.Do(keyRequest)
	if err != nil {
		t.Fatal(err)
	}
	_ = keyResponse.Body.Close()
	if keyResponse.StatusCode != 200 {
		t.Fatal("x-api-key was not preserved")
	}
	status, signal, body = call("/v1/backend-failure", v.AccessToken, "Bearer synthetic-model-key")
	if status != 500 || signal != "" || !strings.Contains(body, "business_failure") {
		t.Fatal("business 500 remapped")
	}
	r, _ := http.NewRequest("GET", base+"/v1/stream", nil)
	r.Header.Set("Authorization", "Bearer synthetic-model-key")
	r.Header.Set(SessionHeader, v.AccessToken)
	stream, err := client.Do(r)
	if err != nil {
		t.Fatal(err)
	}
	chunk := make([]byte, len("data: first\n\n"))
	if _, err = io.ReadFull(stream.Body, chunk); err != nil || string(chunk) != "data: first\n\n" {
		t.Fatal("SSE first chunk buffered")
	}
	clock.Add(601)
	expiredStatus, expiredSignal, _ := call("/v1/models", v.AccessToken, "Bearer synthetic-model-key")
	if expiredStatus != 401 || expiredSignal != "session_expired" {
		t.Fatal("expired session admitted new request")
	}
	if err = service.sessions.Logout(context.Background(), v.RefreshToken); err != nil {
		t.Fatal(err)
	}
	close(finishStream)
	tail, err := io.ReadAll(stream.Body)
	_ = stream.Body.Close()
	if err != nil || string(tail) != "data: done\n\n" {
		t.Fatal("existing stream interrupted by expiry/logout")
	}
	v, err = service.sessions.issue(context.Background(), v.Member)
	if err != nil {
		t.Fatal(err)
	}
	reader, writer := io.Pipe()
	r, _ = http.NewRequest("POST", base+"/v1/upload", reader)
	r.Header.Set("Authorization", "Bearer synthetic-model-key")
	r.Header.Set(SessionHeader, v.AccessToken)
	uploadDone := make(chan error, 1)
	go func() {
		response, err := client.Do(r)
		if err == nil {
			_ = response.Body.Close()
			if response.StatusCode != 204 {
				err = fmt.Errorf("upload status %d", response.StatusCode)
			}
		}
		uploadDone <- err
	}()
	if _, err = writer.Write([]byte("abc")); err != nil {
		t.Fatal(err)
	}
	select {
	case <-firstUpload:
	case <-time.After(2 * time.Second):
		_ = writer.Close()
		t.Fatal("request body buffered before upstream")
	}
	_ = writer.Close()
	if err = <-uploadDone; err != nil {
		t.Fatal(err)
	}
	r, _ = http.NewRequest("POST", base+"/v1/models", nil)
	r.Header.Set("Authorization", "Bearer synthetic-model-key")
	r.Header.Add(SessionHeader, v.AccessToken)
	r.Header.Add(SessionHeader, v.AccessToken)
	ambiguous, err := client.Do(r)
	if err != nil {
		t.Fatal(err)
	}
	_ = ambiguous.Body.Close()
	if ambiguous.StatusCode == 200 {
		t.Fatal("duplicate session accepted")
	}
	for _, path := range []string{"/auth/internal/verify", "/_codeasier_verify", "/health", "/version"} {
		response, err := client.Get(base + path)
		if err != nil {
			t.Fatal(err)
		}
		_ = response.Body.Close()
		if response.StatusCode != 404 {
			t.Fatal("private route exposed", path)
		}
	}
	if verifierLeak.Load() || modelLeak.Load() {
		t.Fatal("credential boundary leak")
	}
	if err = service.sessions.Logout(context.Background(), v.RefreshToken); err != nil {
		t.Fatal(err)
	}
	status, signal, _ = call("/v1/models", v.AccessToken, "Bearer synthetic-model-key")
	if status != 401 || signal != "session_expired" {
		t.Fatal("logout accepted", status, signal)
	}
	fresh, err := service.sessions.issue(context.Background(), v.Member)
	if err != nil {
		t.Fatal(err)
	}
	if err = store.update(context.Background(), func(d *state) error { d.Credentials[v.UserID] = credential{Member: v.Member}; return nil }); err != nil {
		t.Fatal(err)
	}
	service.provider.(*fakeProvider).failure = ErrMembership
	if err = service.SetMembershipTTL(0); err != nil {
		t.Fatal(err)
	}
	status, signal, body = call("/v1/models", fresh.AccessToken, "Bearer synthetic-model-key")
	if status != 403 || signal != "membership_required" || !strings.Contains(body, "ORG_MEMBERSHIP_REQUIRED") {
		t.Fatal("membership mapping", status, signal)
	}
	_ = verifier.Close()
	status, signal, body = call("/v1/models", v.AccessToken, "Bearer synthetic-model-key")
	if status != 503 || signal != "unavailable" || !strings.Contains(body, "AUTH_UNAVAILABLE") {
		t.Fatal(fmt.Sprintf("verifier failure mapping: %d %s", status, signal))
	}
}
