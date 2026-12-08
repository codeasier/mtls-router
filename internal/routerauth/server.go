package routerauth

import (
	"context"
	"errors"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"time"
)

const DefaultListen = "127.0.0.1:19103"

func ValidateListen(address string) error {
	host, port, err := net.SplitHostPort(address)
	ip := net.ParseIP(host)
	portNumber, portErr := strconv.Atoi(port)
	if err != nil || ip == nil || !ip.IsLoopback() || portErr != nil || portNumber < 1 || portNumber > 65535 {
		return ErrRequest
	}
	return nil
}
func httpServer(handler http.Handler) *http.Server {
	return &http.Server{Handler: handler, ReadHeaderTimeout: 5 * time.Second, ReadTimeout: 10 * time.Second, WriteTimeout: 25 * time.Second, IdleTimeout: 30 * time.Second, MaxHeaderBytes: MaxBody}
}

// Serve binds both listeners before accepting traffic. The Unix socket directory
// is provisioned with a restricted gateway group. No existing path is removed.
func (s *Service) Serve(ctx context.Context, address, socket string) error {
	if ValidateListen(address) != nil || !filepath.IsAbs(socket) || validateSocketDirectory(filepath.Dir(socket)) != nil {
		return ErrRequest
	}
	if _, err := os.Lstat(socket); !errors.Is(err, os.ErrNotExist) {
		return ErrUnavailable
	}
	public, err := net.Listen("tcp", address)
	if err != nil {
		return ErrUnavailable
	}
	defer public.Close()
	internal, err := net.Listen("unix", socket)
	if err != nil {
		return ErrUnavailable
	}
	defer internal.Close()
	if os.Chmod(socket, 0660) != nil {
		return ErrUnavailable
	}
	servers := []*http.Server{httpServer(s.Handler()), httpServer(s.InternalHandler())}
	done := make(chan error, 2)
	go func() { done <- servers[0].Serve(public) }()
	go func() { done <- servers[1].Serve(internal) }()
	var failure error
	select {
	case <-ctx.Done():
	case failure = <-done:
	}
	shutdown, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	for _, server := range servers {
		if server.Shutdown(shutdown) != nil {
			_ = server.Close()
		}
	}
	if failure != nil && !errors.Is(failure, http.ErrServerClosed) {
		return ErrUnavailable
	}
	return nil
}
