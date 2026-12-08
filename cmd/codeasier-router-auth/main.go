package main

import (
	"context"
	"flag"
	"io"
	"log/slog"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/codeasier/mtls-router/internal/routerauth"
)

func main() {
	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()
	if err := run(ctx, os.Args[1:], os.LookupEnv); err != nil {
		slog.Error("authentication service stopped", "code", err.Error())
		os.Exit(1)
	}
}
func run(ctx context.Context, args []string, env func(string) (string, bool)) error {
	if len(args) == 0 || args[0] != "serve" && args[0] != "init" {
		return routerauth.ErrRequest
	}
	command := args[0]
	fs := flag.NewFlagSet("codeasier-router-auth "+command, flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	get := func(key, fallback string) string {
		if value, exists := env(key); exists {
			return value
		}
		return fallback
	}
	var state, checkpoint, key, address, socket, clientID, secret, org, orgID string
	ttlText := get("MTLS_AUTH_MEMBERSHIP_TTL", "300s")
	fs.StringVar(&state, "state-dir", get("MTLS_AUTH_STATE_DIR", ""), "private state directory")
	fs.StringVar(&checkpoint, "checkpoint-dir", get("MTLS_AUTH_CHECKPOINT_DIR", ""), "independent private continuity directory")
	fs.StringVar(&key, "token-key-file", get("MTLS_AUTH_TOKEN_KEY_FILE", ""), "private 32-byte encryption key file")
	fs.StringVar(&address, "listen", get("MTLS_AUTH_LISTEN", routerauth.DefaultListen), "loopback control listener")
	fs.StringVar(&socket, "gateway-socket", get("MTLS_AUTH_GATEWAY_SOCKET", ""), "protected internal verification socket")
	fs.StringVar(&clientID, "client-id", get("MTLS_AUTH_CLIENT_ID", ""), "GitCode application ID")
	fs.StringVar(&secret, "client-secret-file", get("MTLS_AUTH_CLIENT_SECRET_FILE", ""), "private server-only OAuth secret file")
	fs.StringVar(&org, "org-path", get("MTLS_AUTH_ORG_PATH", get("GITCODE_ORG_PATH", "msinsight-org")), "permitted organization")
	fs.StringVar(&orgID, "org-id", get("MTLS_AUTH_ORG_ID", ""), "expected stable organization ID")
	fs.StringVar(&ttlText, "membership-ttl", ttlText, "member lease, 0s to 300s")
	if fs.Parse(args[1:]) != nil || fs.NArg() != 0 || state == "" || checkpoint == "" || key == "" {
		return routerauth.ErrRequest
	}
	if command == "init" {
		return routerauth.Initialize(state, checkpoint, key)
	}
	ttl, err := time.ParseDuration(ttlText)
	if err != nil {
		return routerauth.ErrRequest
	}
	store, err := routerauth.OpenStore(state, checkpoint, key)
	if err != nil {
		return err
	}
	defer store.Close()
	provider, err := routerauth.NewGitCodeProvider(clientID, secret)
	if err != nil {
		return err
	}
	service := routerauth.NewService(store, provider)
	if service.SetMembershipTTL(ttl) != nil {
		return routerauth.ErrRequest
	}
	if err = service.Activate(ctx, org, orgID); err != nil {
		return err
	}
	slog.Info("auth_event", "event", "auth.service.started", "listen", address, "socket", socket, "membership_ttl", ttl.String(), "org_path", org, "org_id", orgID)
	return service.Serve(ctx, address, socket)
}
