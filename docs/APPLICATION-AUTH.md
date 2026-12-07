# Application-Layer Authentication (In Development)

The new authentication service targets `https://gateway.codeasier.top`. A Router session admits a GitCode organization member; the existing model API key continues to control model permissions, quota and billing. Both credentials are required. The existing `relay.codeasier.top` and `enroll.codeasier.top` certificate-based services remain the migration source.

This service implementation does not switch existing desktop or CLI clients, provision DNS/TLS, register an OAuth callback, or change a production gateway. Existing releases continue to use their current authentication. The planned callback is `https://gateway.codeasier.top/auth/gitcode/callback`.

The shared Rust `router-auth` library now implements native login, private session storage, cross-process refresh, and resumable logout. `router-core` exposes a no-client-certificate HTTPS session mode, injects the session separately from model credentials, and rejects model requests targeting the authentication control plane. Discovery, model/usage queries, and the workbench now check the authentication generation selected by the native host together with deployment, management protocol, and recorded OS process identity before sending a model API key. `per_user_mtls/1` and `gitcode_oauth/1` are incompatible. Session-mode `/health` remains HTTP 200 and reports only safe lifecycle state and pending remote revocation. Desktop/CLI production assembly and release migration remain separate work.

## Service Setup

The new server executable is `cmd/codeasier-router-auth`. It runs in the foreground on a Unix service host; it does not load an issuing key, device certificate, or model API key. The `init` subcommand explicitly creates a new instance, and `serve` requires existing valid state. Neither silently resets existing data.

Provision these inputs before running the service:

- A private state directory and an independent checkpoint directory, both owned by the service account with mode 0700; neither directory may contain the other.
- An externally provisioned 32-byte encryption key in a regular 0600 file. Do not put its contents in arguments or environment variables.
- A server-only OAuth secret in a regular 0600 file and the registered GitCode application ID/callback. The default permitted organization is `msinsight-org`; an expected stable organization ID may be configured.
- A protected Unix socket directory, owned by the service account and not group/other writable. Set its group and traversal permissions for the dedicated gateway group; the service creates the socket with mode 0660. The internal verifier must never be exposed publicly.

`init` and `serve` accept `--state-dir`, `--checkpoint-dir`, and `--token-key-file`. `serve` also accepts `--listen` (default `127.0.0.1:19103`), `--gateway-socket`, `--client-id`, `--client-secret-file`, `--org-path`, `--org-id`, and `--membership-ttl` (default `300s`, integer seconds from `0s` to `300s`). Every flag has an `MTLS_AUTH_` environment twin using uppercase underscores, for example `MTLS_AUTH_STATE_DIR`. Flags take precedence over environment values. An absent organization path falls back to `GITCODE_ORG_PATH`, then `msinsight-org`; an explicitly empty path is invalid.

Access tokens last 10 minutes. Refresh tokens rotate on every use and share a 30-day absolute family lifetime. Reusing a consumed refresh token revokes the family. Confirmed logout blocks new requests immediately; an offline client must report pending remote revocation. A valid membership result may be reused for at most 300 seconds. Once its lease expires, an unavailable provider produces an authentication-unavailable response, not an unlimited grace period.

The public HTTP handler exposes exact `/auth/*` endpoints. `/auth/internal/verify` is mounted only on the protected Unix listener. Readiness is `/auth/ready`; readiness does not prove GitCode is online or that real user login has been accepted. The service does not proxy model bodies or SSE.

## Continuity and Recovery

The database contains an encrypted state snapshot. An external checkpoint is persisted before each database commit. Missing, mismatched or rolled-back state fails closed, including a crash between the checkpoint and database commit. Startup does not repair or bless inconsistent state.

Back up the checkpoint independently and never restore it together with an older database as if they were one backup. This does not defend against the service account maliciously rolling back both backup domains. Fence the previous writer before moving or recovering a service. If continuity cannot be proven, initialize a new instance in new directories and require every client to log in again. Do not disable authentication to recover availability.

The initial implementation serializes encrypted snapshots and limits them to 8 MiB, with at most 10,000 unexpired session families and 1,024 login transactions. These are implementation bounds, not measured production capacity. Native clients, a real gateway, OAuth organization checks, upgrade paths, and platform packages require separate acceptance before production rollout.

Logs, diagnostics and backups must not expose access/refresh tokens, OAuth codes/state, native verifiers, model API keys, or server secrets. Database/key backups are sensitive and require private handling.

For the existing production certificate service, see [Enrollment Operations](ENROLLMENT-OPERATIONS.md). [中文](zh-CN/APPLICATION-AUTH.md).
