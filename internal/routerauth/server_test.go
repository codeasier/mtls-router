//go:build unix

package routerauth

import (
	"context"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestServeBindsProtectedSocketAndStops(t *testing.T) {
	store, _, _, _ := testStore(t)
	s := NewService(store, &fakeProvider{})
	if err := s.Activate(context.Background(), "msinsight-org", "org-1"); err != nil {
		t.Fatal(err)
	}
	// Keep the socket path short enough for macOS sockaddr_un.
	dir, err := os.MkdirTemp("", "auth-sock-")
	if err != nil {
		t.Fatal(err)
	}
	defer os.RemoveAll(dir)
	socket := filepath.Join(dir, "verify.sock")
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := listener.Addr().String()
	_ = listener.Close()
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := make(chan error, 1)
	go func() { done <- s.Serve(ctx, address, socket) }()
	client := &http.Client{Timeout: time.Second}
	deadline := time.Now().Add(3 * time.Second)
	for {
		response, err := client.Get("http://" + address + "/auth/ready")
		if err == nil {
			_ = response.Body.Close()
			if response.StatusCode != 204 {
				t.Fatal(response.StatusCode)
			}
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("service did not start")
		}
		time.Sleep(10 * time.Millisecond)
	}
	internal := &http.Client{Timeout: time.Second, Transport: &http.Transport{DialContext: func(ctx context.Context, _, _ string) (net.Conn, error) {
		return (&net.Dialer{}).DialContext(ctx, "unix", socket)
	}}}
	defer internal.CloseIdleConnections()
	response, err := internal.Get("http://localhost/auth/internal/verify")
	if err != nil {
		t.Fatal(err)
	}
	_ = response.Body.Close()
	if response.StatusCode != 401 {
		t.Fatal("internal listener not separate")
	}
	response, err = client.Get("http://" + address + "/auth/internal/verify")
	if err != nil {
		t.Fatal(err)
	}
	_ = response.Body.Close()
	if response.StatusCode != 404 {
		t.Fatal("public verifier exposed")
	}
	cancel()
	select {
	case err := <-done:
		if err != nil {
			t.Fatal(err)
		}
	case <-time.After(6 * time.Second):
		t.Fatal("shutdown blocked")
	}
	if _, err = os.Lstat(socket); !os.IsNotExist(err) {
		t.Fatal("owned socket remains")
	}
}

func TestServeDoesNotRemoveOccupiedSocketOrAcceptUnsafeListen(t *testing.T) {
	for _, address := range []string{"0.0.0.0:19103", "localhost:19103", "127.0.0.1:http", "127.0.0.1:0", "[::]:19103", "127.0.0.1:65536"} {
		if ValidateListen(address) == nil {
			t.Fatalf("unsafe listen accepted: %s", address)
		}
	}
	store, _, _, _ := testStore(t)
	service := NewService(store, nil)
	dir := t.TempDir()
	socket := filepath.Join(dir, "existing")
	if err := os.WriteFile(socket, []byte("owner-canary"), 0600); err != nil {
		t.Fatal(err)
	}
	if service.Serve(context.Background(), DefaultListen, socket) == nil {
		t.Fatal("occupied path accepted")
	}
	data, err := os.ReadFile(socket)
	if err != nil || string(data) != "owner-canary" {
		t.Fatal("occupied path modified")
	}
}
