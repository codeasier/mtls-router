# Application-Layer Authentication (In Development)

The new authentication service targets `https://gateway.codeasier.top`. A Router session admits a GitCode organization member; the existing model API key continues to control model permissions, quota and billing. Both credentials are required. The existing `relay.codeasier.top` and `enroll.codeasier.top` certificate-based services remain the migration source.

The desktop and Rust Linux CLI assemblies in this development branch now use native sessions and the fixed gateway origin. Existing releases still use their current certificate-based authentication. DNS/TLS, OAuth callback registration and production gateway deployment remain pending. The planned callback is `https://gateway.codeasier.top/auth/gitcode/callback`.

The shared Rust `router-auth` library implements native login, private session storage, cross-process refresh, and resumable logout. `router-core` uses no-client-certificate HTTPS, injects the session separately from model credentials, and rejects model requests targeting the authentication control plane. Discovery, model/usage queries, and the workbench check the authentication generation selected by the native host together with deployment, management protocol, and recorded OS process identity before sending a model API key. `per_user_mtls/1` and `gitcode_oauth/1` are incompatible. Session-mode `/health` remains HTTP 200 and reports only safe lifecycle state and pending remote revocation. Desktop/CLI builds no longer read certificate/CA inputs or generate placeholder identities; updater/platform signing and CLI provenance remain protected, with real package acceptance pending. See [Build](BUILD.md). The [Linux CLI](LINUX-CLI.md) provides `login [--no-browser]`, read-only `auth status`, `logout` and foreground `serve`; old certificate commands only explain the migration.

## Desktop Sign-In

Choose **Connect GitCode account**, then **Copy code**. Paste the code in the browser, sign in with GitCode and check the account, organization and device before approving. Use only a code from your own client. After five incorrect entries, start again from the client. If the browser cannot open automatically, copy the displayed verification link. The native host completes the exchange, refreshes sessions and resumes cancellation/revocation work independently of the WebView. Reloading the interface restores a pending confirmation. **Cancel sign-in** disables that attempt locally; late results cannot activate it.

The gate distinguishes an expired/denied login, required sign-in, confirmed non-membership, temporary authentication unavailability and pending remote sign-out. **Updates and diagnostics** opens Settings without requiring authentication; Runtime logs and support-bundle export remain available. Settings also exposes account sign-out. Switching accounts or signing out does not delete the model API key or change Agent configuration; existing preview/revision and unsaved-draft protections remain in force.

Session state is private under `auth/state.json`, separate from the old `identity/` directory, which is not automatically removed or exchanged for a session. An unreadable or unknown state is not reset. A corrupt state still permits local management with degraded health, while model requests remain denied. Export diagnostics and follow controlled recovery guidance rather than overwriting private state. Offline sign-out reports local deactivation with remote revocation pending until the native cleanup succeeds. These local automated and browser-mock checks do not replace real OAuth, native-platform or production rollout acceptance.

## Upgrade and Coexistence

1. Check the version and authentication generation of the installed client. Current published personal-mTLS releases and this session-based branch are different lanes; a development build is not a released migration offer. Wait for a verified package and a gateway accepted by the operator.
2. Desktop: save or explicitly discard Agent drafts, review the whole-package update and its signature/status, and install the matching platform package. Keep application data, API keys, Agent files and `identity/`; the new native runtime uses separate `auth/`. Never edit installation metadata to force compatibility.
3. Sign in again through GitCode. A device certificate is not a Router session and is never exchanged for one. Recheck models, usage and the workbench after login. Existing Agent URLs remain unchanged if the loopback listener is unchanged; a deliberate listener change requires a fresh preview/write, not a silent rewrite.
4. Linux CLI: follow the same-user service replacement in [Linux CLI](LINUX-CLI.md). A desktop can reuse only a CLI with matching recorded OS identity, deployment, protocol and authentication generation. A v4 mTLS router is still incompatible; stop only an independently verified owned process through its supervisor.
5. Keep old downloads, the updater and the protected relay/enroll lane during the observation window. New clients use only the fixed gateway, never a user-selected origin, old certificate fallback or key-only access. The historical [mTLS migration](MTLS-MIGRATION.md) is not a network command recipe for this change.

A rollback is operator-coordinated: retain compatible new authentication state/key/checkpoint and service, or replace the complete client with a verified old release while its protected mTLS lane still exists. Do not copy `auth/` into `identity/`, restore an old session snapshot, weaken gateway checks or delete old identity material to force startup. Old identity cleanup is a separate, explicit action after migration and rollback evidence are accepted.

## Authentication Failures

| Signal | Meaning and action |
|---|---|
| `ROUTER_LOGIN_REQUIRED` | Sign in on this device; a valid model key alone is insufficient. |
| `ROUTER_SESSION_EXPIRED` | Let native maintenance refresh if possible; otherwise sign in again. The 30-day family deadline is not extended by refresh. Never replay a consumed refresh or exchange proof. |
| `ORG_MEMBERSHIP_REQUIRED` | The service confirmed a membership denial. Check the browser account and ask the organization administrator; changing the model key does not grant admission. |
| `AUTH_CLOCK_SKEW` | The gateway returned an already expired grant or an expiry beyond the expected lifetime plus 90 seconds. Check clock synchronization, then log in again. The client starts refreshing 120 seconds before access expires. `serve` writes maintenance failures to stderr with a UTC timestamp and error code (in `serve.log` if redirected). |
| `AUTH_UNAVAILABLE` | Check network, DNS, system clock and service/provider availability. If refresh cannot establish a connection, the client retains the account and retries later. An interrupted refresh with an unknown outcome requires a new login rather than replaying a potentially consumed token. Do not interpret an outage as confirmed non-membership. |
| `AUTH_LOGIN_EXPIRED` / `AUTH_LOGIN_CANCELLED` / `AUTH_LOGIN_DENIED` | This login attempt ended. Start a new attempt if intended; approval on an old browser page cannot reactivate it. |
| `AUTH_BUSY` / `AUTH_OPERATION_CONFLICT` / `AUTH_SLOW_DOWN` | Allow the active native operation/poll interval to finish; refresh status before trying again. Do not start competing login/refresh loops. |
| `AUTH_STATE_INVALID` / `AUTH_STORAGE_UNAVAILABLE` | Check the owning user, selected data directory, permissions and available disk. Preserve state; do not delete, edit or restore `auth/state.json` from an older backup. Contact the maintainer for controlled recovery. |
| `remote_revocation_pending: true` | Locally signed out, but remote revocation is not confirmed. Keep private pending state and allow native maintenance (CLI `serve` or another `logout`) to retry when online. |
| Model API-key/quota HTTP errors | Preserve the upstream business error and check the key, model permission or quota. A bare 401/403/503 is not evidence that the GitCode account was logged out. |

After a rollback to 0.6.4, a clock-related failure appears as `ROUTER_SESSION_EXPIRED`. The same fallback applies if the separate clock diagnostic is unavailable. Synchronize the system clock and sign in again. Keep the current `auth/` directory so pending revocations can finish.

The gateway's closed `X-Codeasier-Auth-Status` signal is trusted only with its matching HTTP status; model responses cannot forge it through the gateway. Once a model body has started sending, there is no automatic authentication/network replay. A stream already admitted can finish after expiry or logout; make an explicit new request only after reviewing possible partial work or charges.

`/health` HTTP 200 proves local management responded, not model admission or provider readiness; inspect its safe degraded/authentication fields. Keep `/health` and `/version` loopback-only. Settings **Updates and diagnostics** stays reachable at the sign-in gate. Export the supported diagnostic bundle, not the application directory: do not attach `auth/`, `identity/`, credentials, Agent backups or browser callback URLs. If local state is irrecoverable, stop every owned writer and preserve the restricted originals; a maintainer must arrange remote invalidation and an explicit new private state location rather than silently resetting the file. See [Desktop Troubleshooting](TROUBLESHOOTING.md).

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

Operational deployment, restore/fencing, monitoring, rollback and retirement are owned by the separate `codeasier-router-deploy-ops/monitoring` repository: `services/codeasier-router-auth/README.md` and `docs/operations/application-auth-runbook.md`. They are preparation/checklists, not evidence of deployment or a completed recovery drill. There is no public metrics or administrative revoke/reset CLI in this service; do not invent one from a readiness response.

For the existing production certificate service, see [Enrollment Operations](ENROLLMENT-OPERATIONS.md). [中文](zh-CN/APPLICATION-AUTH.md).
