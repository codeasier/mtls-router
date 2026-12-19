# Linux CLI

[中文](zh-CN/LINUX-CLI.md) · [Application authentication](APPLICATION-AUTH.md)

`codeasier-router` is the new headless Rust client for Linux amd64/arm64. It
shares native sessions and streaming transport with the desktop, needs no
Tauri/WebKit, display or keyring, and has no API-key/token/private-key argument.
The historical Go `mtls-router`, manager and setup scripts remain frozen; their
archives are not replacements for this client.

This development branch uses GitCode organization sessions plus the original
model API key at the fixed `https://gateway.codeasier.top`, with normal server
certificate verification and no client certificate. Existing published versions
still use personal mTLS; signed-package, real OAuth and native Linux acceptance
remain pending. Download examples do not imply that a session-based release exists.

The new build requires no certificate/CA input or placeholder identity. Release
version/deployment and fixed gateway/protocol checks remain enforced; CLI archives
still contain only the executable, with independent provenance verification.

## Download and verify

Choose a published version and architecture. The release supplies exactly one
`CodeasierRouter-cli-linux-<arch>.tar.gz` and a `.tar.gz.sigstore.json`
provenance bundle per architecture, covered by `SHA256SUMS`. Producer `.sha256`
sidecars are preflight-only and are not published. The archive contains
only `codeasier-router`. CLI provenance uses GitHub OIDC/Sigstore; the desktop
retains its separate Tauri updater signature and five-platform feed.

In a download directory, using a recent GitHub CLI:

```sh
version=vX.Y.Z
arch=amd64
gh release download "$version" --repo codeasier/mtls-router --pattern "CodeasierRouter-cli-linux-$arch.*" --pattern SHA256SUMS
awk -v name="CodeasierRouter-cli-linux-$arch.tar.gz" '$2 == name || $2 == name ".sigstore.json" { print }' SHA256SUMS >cli-checksums.txt
test "$(wc -l <cli-checksums.txt)" -eq 2
sha256sum -c cli-checksums.txt
sha=$(gh api "repos/codeasier/mtls-router/commits/$version" --jq .sha)
gh attestation verify "CodeasierRouter-cli-linux-$arch.tar.gz" --repo codeasier/mtls-router --signer-workflow codeasier/mtls-router/.github/workflows/release.yml --source-ref "refs/tags/$version" --source-digest "$sha" --bundle "CodeasierRouter-cli-linux-$arch.tar.gz.sigstore.json" --deny-self-hosted-runners
tar -xzf "CodeasierRouter-cli-linux-$arch.tar.gz"
```

Do not execute an unverified archive or replace repository/workflow identity with
values supplied by a mirror. Install the verified binary at `~/.local/bin/codeasier-router`.
`--version` prints public build/protocol metadata and requires no certificate.

## Log in without handling certificates

```sh
codeasier-router login --no-browser
codeasier-router auth status
codeasier-router serve
```

Open the printed **public HTTPS link** on a phone or another device. Enter the
printed `short_code`, sign in with GitCode, check the account, organization and device, then approve.
The original Linux process privately generates the transaction verifier and
exchanges approval for its session. No verifier or session token is copied through
the browser, printed, or accepted as an argument. No callback listener is needed.
Without `--no-browser`, a GUI session may launch `xdg-open`; headless sessions
still print the link. Model API keys and Agent configuration stay independent.
`MTLS_ROUTER_NO_BROWSER=true` is the environment twin; an explicit boolean flag
such as `--no-browser=false` takes precedence and affects login only.

Default state is `${XDG_STATE_HOME:-$HOME/.local/state}/codeasier-router/`.
`--data-dir` / `MTLS_ROUTER_DATA_DIR` explicitly select another private directory;
`--listen` / `MTLS_ROUTER_LISTEN` select `127.0.0.1:<port>` (default `19099`).
Flags take precedence. Login, status, logout and the service must use the **same
user and directory**. The desktop discovers CLI processes only at its expected
XDG state location, with matching OS identity, deployment and authentication
generation; an arbitrary HTTP-advertised state path is not trusted.

The private `auth/state.json` contains sessions and pending proofs. Do not copy it
into logs/support bundles. Old `identity/` is neither used, converted nor removed.
The separate `router-state.json`
contains only process/public protocol metadata and is removed only by its owner.

## Session status, recovery and logout

`auth status` is local and read-only: it prints lifecycle/account metadata,
expiry times, a safe error code and `remote_revocation_pending`, never session
tokens or private proofs. The retired `identity status` and `identity renew`
commands only print `CLI_AUTH_MIGRATION_REQUIRED` with the new command names;
they do not open old storage or contact the certificate service.

Access lasts 10 minutes; refresh rotates within a fixed 30-day family lifetime.
`serve` maintains the shared session with bounded backoff and reads the same
private directory on each operation. Re-login and logout from another process
take effect without restarting the service; already admitted SSE can finish.
A lost exchange/refresh response or interrupted rotation requires a new login,
not a replay of the old proof or token. Unreadable or unknown state fails closed
without resetting it; management stays available for diagnosis.

`logout` first disables the local session, then attempts remote revocation.
Offline revocation remains `remote_revocation_pending: true`, stored
privately for retry by `serve` or another logout. It does not remove an API key or
rewrite Agent files. Local sign-out is not confirmation of remote revocation.

Without a usable session, `/version` and `/health` remain available on
loopback (`/health` HTTP 200); model calls return a closed authentication error.
Port conflicts fail without selecting another port or terminating its owner.
`serve` stays in the foreground and handles SIGTERM with bounded shutdown.

## User systemd service and replacement

Use the [user unit](../deploy/cli/codeasier-router.service), not a system service
with a different account. Its explicit state directory is `~/.local/state/codeasier-router`;
adjust both the unit and interactive commands together for a custom XDG location.

```sh
codeasier-router --data-dir "$HOME/.local/state/codeasier-router" login --no-browser
systemctl --user daemon-reload
systemctl --user enable --now codeasier-router.service
```

Place the unit at `~/.config/systemd/user/codeasier-router.service` before these
commands. Do not pass a background flag. For an update, stop this owned user
service, verify the new archive/signature, replace its binary, then restart the
same unit; preserve `auth/`, old `identity/` and all existing Agent/API-key files. Review any
old Go service explicitly before stopping it. The new CLI never kills an unknown
port occupant or reuses a shared embedded credential.

### Replacement and rollback checklist

1. Record the installed binary's `--version` metadata, verified archive digest,
   owning user/unit, effective data directory and loopback listener. Preserve the
   previous verified executable outside the new archive; do not archive private
   session/Agent files as a support attachment.
2. Stop only the verified owned service before replacing its executable. For the
   sample unit, use `systemctl --user stop codeasier-router.service` as that user;
   check that its process/listener ended. Do not delete a writer lock or kill an
   unknown listener. Verify/install the replacement using the download procedure.
3. Run `--version` and same-directory `auth status`, then `login --no-browser`
   if required. Start the same unit with `systemctl --user start codeasier-router.service`.
   Confirm local management, safe session status and an explicit model call from
   the existing Agent. Do not put a model key in shell arguments for a smoke test.
4. Keep a long-lived service running while testing same-directory re-login and
   logout; it must observe the new state without replacement. Offline logout is
   pending until remote confirmation, not proof of global sign-out. See the
   [authentication failure matrix](APPLICATION-AUTH.md).
5. Roll back only with a verified compatible binary and coordinated service-side
   state. To return to an old personal-mTLS client, its protected relay/enroll lane
   and original `identity/` must still be usable. Never overwrite new `auth/` with
   a backup, convert it to identity files, bypass authentication or rebuild frozen
   Go assets. Retire old storage only after a separate explicit decision.

The sample unit is a **user** unit: `%h` is the user manager's home, not a way to
select another account. It pins a directory instead of inheriting an interactive
shell's XDG override. Provision user-manager availability/startup policy separately
on a headless host; this guide does not enable lingering or a privileged service.
The unit template is kept in the repository, not added to the single-executable
release archive.

Native Linux amd64/arm64 workflows run without GUI packages. Configured workflows
are not evidence of a completed target run; real no-browser approval, live
re-login, upgrade and service replacement still require target-runner acceptance.
