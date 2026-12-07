//go:build unix

package routerauth

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/json"
	"encoding/pem"
	"math/big"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"
)

func TestRustNativeSessionInterop(t *testing.T) {
	if os.Getenv("MTLS_TEST_RUST_AUTH") != "1" {
		t.Skip("set MTLS_TEST_RUST_AUTH=1 to run the Rust HTTPS driver")
	}
	if _, err := exec.LookPath("cargo"); err != nil {
		t.Fatal("cargo required for explicitly requested Rust interoperability")
	}
	store, _, _, _ := testStore(t)
	service := NewService(store, &fakeProvider{})
	if err := service.Activate(context.Background(), "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	public := service.Handler()
	var starts, refreshes, logouts atomic.Int32
	handler := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/test/model" {
			if _, err := service.sessions.Verify(r.Context(), r.Header.Get(SessionHeader)); err != nil {
				writeError(w, err)
				return
			}
			if r.Header.Get("Authorization") != "Bearer synthetic-model-key" {
				w.WriteHeader(401)
				return
			}
			w.WriteHeader(204)
			return
		}
		if r.URL.Path == "/auth/session/refresh" {
			refreshes.Add(1)
		}
		if r.URL.Path == "/auth/session/logout" {
			logouts.Add(1)
		}
		if r.URL.Path != "/auth/native/start" {
			public.ServeHTTP(w, r)
			return
		}
		// The Go browser flow has separate tests. This test-only adapter approves
		// a synthetic member so the native driver exercises the actual wire DTOs.
		starts.Add(1)
		response := httptest.NewRecorder()
		public.ServeHTTP(response, r)
		if response.Code == 201 {
			var started NativeStarted
			if json.Unmarshal(response.Body.Bytes(), &started) != nil {
				w.WriteHeader(500)
				return
			}
			if err := store.update(r.Context(), func(d *state) error {
				v := d.Logins[started.Transaction]
				v.Status = "approved"
				v.Revision++
				v.Credential = credential{Member: Member{UserID: "user-1", Username: "alice", OrganizationID: "org-1"}}
				d.Logins[v.ID] = v
				return nil
			}); err != nil {
				w.WriteHeader(500)
				return
			}
		}
		for name, values := range response.Header() {
			w.Header()[name] = values
		}
		w.WriteHeader(response.Code)
		_, _ = w.Write(response.Body.Bytes())
	})
	certificate, ca := authInteropTLS(t)
	server := httptest.NewUnstartedServer(handler)
	server.TLS = &tls.Config{Certificates: []tls.Certificate{certificate}, MinVersion: tls.VersionTLS12}
	server.StartTLS()
	defer server.Close()
	root := t.TempDir()
	caFile := filepath.Join(root, "public-ca.pem")
	if err := os.WriteFile(caFile, ca, 0600); err != nil {
		t.Fatal(err)
	}
	_, port, err := net.SplitHostPort(server.Listener.Addr().String())
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, "cargo", "test", "-p", "router-auth", "--locked", "--", "--ignored", "--exact", "tests::external_https_session_client")
	cmd.Dir = filepath.Join("..", "..")
	cmd.Env = append(os.Environ(), "MTLS_TEST_AUTH_STATE_DIR="+filepath.Join(root, "native"), "MTLS_TEST_AUTH_CA_FILE="+caFile, "MTLS_TEST_AUTH_PORT="+port)
	output, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("Rust HTTPS driver failed: %v\n%s", err, output)
	}
	if starts.Load() != 1 || refreshes.Load() != 1 || logouts.Load() != 1 {
		t.Fatalf("wrong native lifecycle counts: start=%d refresh=%d logout=%d", starts.Load(), refreshes.Load(), logouts.Load())
	}
}

func authInteropTLS(t *testing.T) (tls.Certificate, []byte) {
	t.Helper()
	now := time.Now()
	rootKey, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	root := &x509.Certificate{SerialNumber: big.NewInt(1), Subject: pkix.Name{CommonName: "synthetic auth root"}, NotBefore: now.Add(-time.Hour), NotAfter: now.Add(24 * time.Hour), IsCA: true, BasicConstraintsValid: true, KeyUsage: x509.KeyUsageCertSign | x509.KeyUsageDigitalSignature}
	rootDER, err := x509.CreateCertificate(rand.Reader, root, root, &rootKey.PublicKey, rootKey)
	if err != nil {
		t.Fatal(err)
	}
	leafKey, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	leaf := &x509.Certificate{SerialNumber: big.NewInt(2), DNSNames: []string{"gateway.codeasier.top"}, NotBefore: now.Add(-time.Hour), NotAfter: now.Add(12 * time.Hour), KeyUsage: x509.KeyUsageDigitalSignature, ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth}}
	leafDER, err := x509.CreateCertificate(rand.Reader, leaf, root, &leafKey.PublicKey, rootKey)
	if err != nil {
		t.Fatal(err)
	}
	keyDER, err := x509.MarshalPKCS8PrivateKey(leafKey)
	if err != nil {
		t.Fatal(err)
	}
	cert, err := tls.X509KeyPair(pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: leafDER}), pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: keyDER}))
	if err != nil {
		t.Fatal(err)
	}
	return cert, pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: rootDER})
}
