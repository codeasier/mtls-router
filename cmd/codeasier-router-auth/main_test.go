//go:build unix

package main

import (
	"context"
	"errors"
	"os"
	"path/filepath"
	"testing"

	"github.com/codeasier/mtls-router/internal/routerauth"
)

func TestInitFlagPrecedenceAndNoImplicitReset(t *testing.T) {
	root := t.TempDir()
	state, anchor, key := filepath.Join(root, "state"), filepath.Join(root, "checkpoint"), filepath.Join(root, "key")
	if err := os.WriteFile(key, make([]byte, 32), 0600); err != nil {
		t.Fatal(err)
	}
	env := func(k string) (string, bool) {
		if k == "MTLS_AUTH_STATE_DIR" {
			return "/invalid/env-state", true
		}
		return "", false
	}
	args := []string{"init", "--state-dir", state, "--checkpoint-dir", anchor, "--token-key-file", key}
	if err := run(context.Background(), args, env); err != nil {
		t.Fatal(err)
	}
	if err := run(context.Background(), args, env); err == nil {
		t.Fatal("second init reset state")
	}
	store, err := routerauth.OpenStore(state, anchor, key)
	if err != nil {
		t.Fatal(err)
	}
	_ = store.Close()
	if err := run(context.Background(), append(args, "unexpected"), env); !errors.Is(err, routerauth.ErrRequest) {
		t.Fatal("positional argument accepted")
	}
}

func TestServeDoesNotInitializeMissingState(t *testing.T) {
	root := t.TempDir()
	key := filepath.Join(root, "key")
	if err := os.WriteFile(key, make([]byte, 32), 0600); err != nil {
		t.Fatal(err)
	}
	args := []string{"serve", "--state-dir", filepath.Join(root, "state"), "--checkpoint-dir", filepath.Join(root, "anchor"), "--token-key-file", key}
	if err := run(context.Background(), args, func(string) (string, bool) { return "", false }); err == nil {
		t.Fatal("missing state initialized")
	}
	if _, err := os.Stat(filepath.Join(root, "state")); !os.IsNotExist(err) {
		t.Fatal("startup created state")
	}
}
