# Changelog

[中文](zh-CN/CHANGELOG.md)

## v0.6.5 - 2026-12-20

This release requires entering the client authorization code in the browser for GitCode sign-in and device enrollment, so a forwarded approval link alone cannot approve a device. Session refresh now tolerates a slow client clock without discarding a rotated session, clock-skew failures stay diagnosable, and the Router page distinguishes a missing, denied or unavailable GitCode session from an upstream outage.

### Added

- GitCode sign-in and device enrollment approval pages no longer display the authorization code; the browser asks for the code shown by the client, so visiting or forwarding an approval link alone cannot approve a device. Both flows use focused Simplified Chinese forms, generate eight-character codes without ambiguous characters, verify them server-side, and end the attempt after five incorrect entries. The desktop adds **Copy code** beside a pending code, and the Linux CLI prints `short_code` for entry on the browser page.
- Router health results include the secret-free authentication lifecycle (`status` and `remote_revocation_pending`) so a degraded router can be told apart from an upstream outage.

### Fixed

- A slow client clock no longer discards a freshly rotated session: login and refresh replies accept up to 90 seconds of clock skew, the client starts refreshing 120 seconds before access expires so maintenance has two ticks of lead, and a grant capped by the 30-day family deadline is used until it expires instead of being refreshed again. A reply that is already expired or exceeds the expected lifetime plus 90 seconds returns `AUTH_CLOCK_SKEW` without replaying a possibly consumed refresh token.
- `AUTH_CLOCK_SKEW` is shown as its own diagnostic while the stored schema stays readable by v0.6.4: the terminal snapshot keeps `SessionExpired` and a separate generation-matched marker carries the clock diagnostic only when no active or pending session exists. Rolling back to 0.6.4 shows `ROUTER_SESSION_EXPIRED`.
- The Router page no longer reports a missing, expired or rejected GitCode session as an upstream outage: a correlated degraded router keeps its self-reported health and authentication phase, reports **Not authenticated**, **Access denied** or **Auth unavailable** with the process still shown as running and a link to Settings, and carries only the lifecycle phase and remote-revocation flag, never account or token material. An endpoint that never answers stays unknown, and stale results or unrecognized phases keep the existing copy.
- The Linux CLI `serve` command writes authentication maintenance failures with a UTC timestamp and error code to stderr, and access-log records include a UTC timestamp.

### Upgrade notes

- 0.6.4 → 0.6.5: install the whole-package update. The account session, model API key, and Agent files are preserved.
- Sign-in, enrollment, and reauthentication now require entering the code shown by the client on the browser page. After five incorrect entries, start a new attempt from the client.
- If you roll back to 0.6.4, a clock-related failure appears as `ROUTER_SESSION_EXPIRED`; synchronize the system clock and sign in again without deleting `auth/`.
- Historical Go CLI, manager, setup packages, and releases remain frozen and are not rebuilt or republished.

---

## v0.6.4 - 2026-12-13

This release makes Claude role mapping protocol-aware and capability-ranked in the desktop Agent wizard, defaults large catalog contexts to 1M, and unifies the console around one theme system while separating router controls from diagnostics. Claude selections, bulk model selection, and the write preview now state explicitly which models are eligible, what is selected, and why a write is blocked.

### Added

- Claude role mapping considers only selected models that explicitly accept `anthropic-messages`, including translated input protocols; an absent input list falls back to native protocols, and an empty or malformed list grants no access. Eligible models are ranked by `capability_score`: the highest score fills the default and FABLE, while OPUS, SONNET, and HAIKU take the following scores and repeat the lowest eligible ranked model when fewer distinct models are available. Existing or manually chosen roles and an explicitly disabled FABLE are preserved until **Reassign Claude roles by capability** is chosen; that action reapplies the current ranking without affecting other Agents. An eligible model without a score must be excluded from Claude ranking or assigned explicitly, and a model without a compatible protocol cannot be assigned. Claude's model controls list only compatible models.
- A newly selected Claude model defaults to 1M when the catalog context window is greater than 1,000,000 and to Standard otherwise; inherited roles use the primary model's mode. A stored or manually changed mode is preserved, and catalog size is not treated as proof of runtime 1M support.
- The model picker adds protocol filters, an unknown-protocol filter, and an input-modality filter, shows the recommended protocol on each row, and lets the header checkbox select or clear the filtered rows. **Clear selection** removes every pick, including models hidden by a filter; filtering the preview by Agent only changes the review view and no longer narrows the write scope, and the confirmation panel lists every Agent that will be updated.
- The top bar and Settings share one Warm sand, Light, and Dark theme switcher backed by the same device-local preference. Navigation and the router dashboard are restructured, and router start/stop controls are separated from diagnostics.

### Changed

- Claude previews bind the selected models and a trusted protocol and score snapshot. A catalog that changed or cannot be verified at write time rejects the write and requires a refreshed preview; the manager never trusts protocol or score values supplied by the webview.
- The Agent workspace uses a compact single-page layout and a cool palette, with the Claude default, roles, compatibility, and scores grouped for scanning. Theme labels stay visible in the macOS appearance selector.
- When the catalog check cannot confirm router state, it says editing can continue but the catalog must be verified before writing.

### Fixed

- A blocked write preview now lists its reasons next to the action — catalog checking or conflict, an invalid draft, unresolved dsh fields, or Claude models and roles that still need a decision — instead of leaving the button disabled without explanation.
- Agent write responses keep `error_code` absent when a target has none and map known codes to stable names, so a successful write is no longer rejected by the desktop response contract.
- Claude role guidance stays on the Claude tab, scored models prefill new roles even when other scores are missing, and accepted input protocols now qualify translated routes during ranking and write validation without guessing support.

### Upgrade notes

- 0.6.3 → 0.6.4: install the whole-package update. The account session, model API key, and Agent files are preserved.
- Existing Claude roles stay unchanged until you choose **Reassign Claude roles by capability**. A Claude write requires every role to reference a selected model that explicitly supports Anthropic Messages; models with unknown scores must be excluded or assigned manually.
- The 1M default is derived from the catalog context window only. Change the mode if the runtime rejects it; a rejection does not rewrite configuration or fall back to another model.
- Historical Go CLI, manager, setup packages, and releases remain frozen and are not rebuilt or republished.

---

## v0.6.3 - 2026-12-10

This release makes Agent configuration model-first: choose models from the router catalog, then the Agents that should receive them, and write every selected Agent in one transaction. Catalog details now fill each Agent's capability fields, a read-only catalog check reports router-side drift before a write fails, dsh becomes a fourth managed target with routes derived from each model's recommended protocol, and managed provider ids move to `cRouter` with legacy `mtls-router` blocks migrated in the same write. Authentication refresh survives clock skew and connect failures without replaying a possibly consumed token, and the gateway allows larger model request bodies without loosening the authentication endpoints.

### Added

- Model-first Agent wizard: select any number of catalog models and one primary model, then the Agents that should receive them, configure each Agent's native fields, preview, and write them together. The primary model fills Codex's single slot, Claude's `primary`, and OpenCode's `default_model`; the remaining models populate OpenCode `models` and the dsh route. Changing the Agent selection re-binds discovery to those Agents and removes models the new catalog no longer offers with a notice.
- Capability fields are derived from catalog details for every Agent: OpenCode limits, modalities, reasoning, and tool calls; Claude context and max output; Codex context window; and dsh route models. Derivation only fills undefined fields, each field says whether it came from the catalog, was set by hand, or is not provided, and a catalog refresh or primary-model change never reverts a value the user typed.
- dsh as a fourth Agent target, managed only by the in-process Rust manager: choose installed profiles, one credential reference, and the models. The manager derives one route per catalog-recommended protocol (`cRouterChat`, `cRouterResp`, `cRouterMsg`, `cRouterGemini`) with the matching dsh protocol and base URL, writes a provider entry into every selected profile's `cordis.patch.yml`, and adds one reference to `$DSH_HOME/.credentials.yaml`. Other routes, entries, comments, records, and references stay untouched, and at most 11 profiles can be selected.
- A read-only router catalog check runs once when the flow is ready and can be repeated: it lists capability changes, configured models the router removed, and models the router added. The catalog baseline is recorded inside the Agent write transaction, so it commits and rolls back with the files. Adopting a router value is an ordinary draft edit that still requires preview and write. Probe failures are non-blocking and read as "cannot confirm" or "cannot determine".

### Changed

- Managed provider ids are now `cRouter`. OpenCode writes one block per catalog-recommended protocol (`cRouterChat`, `cRouterResp`, `cRouterMsg`, `cRouterGemini`), each with its own npm package and base URL; Codex uses `model_providers.cRouter`. Legacy `provider.mtls-router` or `model_providers.mtls-router`, older `cRouter` and longer protocol ids, and a managed `mtls-router/<id>` root model reference are migrated away inside the same write transaction, and cleanup recognises both current and legacy ids. Route keys from earlier dsh writes, including `codeasier-router`, are migrated away in that write too. The frozen Go implementation still writes `mtls-router`.
- Agent configuration is a single page that stays in place through preview, write, and result, with an explicit next action on each editable step. Steps are compact text marked with `aria-current`, the catalog check is a single status bar, and long capability chip lists wrap instead of stretching the model rows.
- Import and export apply to the selected Agent set, and one `agent.write` transaction covers every selected Agent.

### Fixed

- Selecting more than one Agent no longer leaves preview doing nothing: validation now checks that the document has a section for exactly the selected shared Agents, validates each selected section, and reports the reason when the document is rejected.
- A refresh response is accepted within a 30-second clock-skew margin, so a client clock slightly behind the server no longer discards an otherwise valid access or refresh window.
- A refresh that cannot establish a connection keeps the session and retries later because no token was sent; an interrupted refresh with an unknown result requires signing in again instead of replaying a possibly consumed token.
- A late session-expired response is ignored once the session has moved on, so it cannot mark the current session for refresh.
- The gateway example bounds model request bodies at 64 MiB and limits the 16 KiB cap to authentication endpoints, so larger model requests pass while the authentication surface keeps the stricter limit.

### Upgrade notes

- 0.6.2 → 0.6.3: install the whole-package update. The account session, model API key, and Agent files are preserved.
- The next Agent write migrates managed `mtls-router` and older `cRouter*` ids to the current `cRouter` ids in the same transaction; existing previews become stale and must be regenerated.
- dsh appears only when its home and at least one installed profile are detected. Its routes, protocols, and base URLs are derived from the catalog; dsh has no v1 import/export or rebuild path, and cleanup removes only managed routes and credential references.
- Historical Go CLI, manager, setup packages, and releases remain frozen and are not rebuilt or republished.

---

## v0.6.2 - 2026-12-09

This release moves the desktop application and the Linux CLI from a personal-device client certificate to a GitCode organization session, while the model API key remains a separate credential. A device signs in once through the fixed gateway; sessions refresh automatically, membership is rechecked periodically, and signing out revokes the device session once the service is reachable. Existing API keys, Agent configuration and old identity material are preserved. Account, membership and availability failures now report distinct actions, and the desktop account panel moves into Settings.

### Added

- Desktop GitCode sign-in: choose **Connect GitCode account**, compare the account, organization, device and short code in the browser, then approve. Cancelling ends that attempt locally so a late result cannot activate it, and reloading the interface restores a pending confirmation. The native host completes and refreshes the session independently of the WebView. Settings adds an **Account & authentication** block with connect, refresh and sign-out actions plus account and expiry details. Signing out or switching accounts does not delete the model API key, Agent files or existing preview/revision state.
- Authentication failures are distinct and actionable: required sign-in, expired session, confirmed non-membership (`ORG_MEMBERSHIP_REQUIRED`), temporary service unavailability (`AUTH_UNAVAILABLE`), cancelled, denied or expired login, and pending remote revocation. A model API-key or quota error does not sign the GitCode account out.
- Session lifecycle: access tokens last 10 minutes; refresh tokens rotate on every use within a 30-day absolute family, and replaying a consumed token revokes the family. Organization membership is rechecked with a lease of at most 300 seconds. `/health` remains HTTP 200 and reports only safe lifecycle and pending-revocation state; `/version` reports `gitcode_oauth/1`, which is not compatible with `per_user_mtls/1`.
- The Linux CLI adds `login [--no-browser]`, read-only `auth status`, `logout` and a session-aware foreground `serve`. The retired `identity status` and `identity renew` commands return `CLI_AUTH_MIGRATION_REQUIRED` and do not read or convert old state. A re-login or logout from another process takes effect without restarting `serve`, and already admitted streams may finish.
- `codeasier-router-auth` gateway service: GitCode OAuth login transactions with browser approval and CSRF protection, hashed access and refresh tokens with rotation and replay revocation, organization membership leases, an internal verifier mounted only on a protected Unix socket, and encrypted SQLite state with an external checkpoint. `init` and `serve` fail closed on missing, mismatched or rolled-back state, and only an explicit `init` creates a new instance.
- Before forwarding a model API key, the router verifies the authentication generation, deployment, management protocol and recorded OS process identity, and it rejects model requests addressed to the authentication control plane.

### Changed

- Desktop authentication is no longer a global modal or part of the run log page; the account panel lives in Settings and the other pages remain usable while signed out. Model requests still require a session and return `ROUTER_LOGIN_REQUIRED` when it is missing.
- Session material is private under `auth/state.json` and separate from the old `identity/` directory, which is neither read, converted nor deleted. Support bundles exclude both private directories.
- Client builds no longer read certificate or CA inputs, generate placeholder identities or embed a client key. The shared build script enforces the fixed gateway, management protocol 4 and a non-default release identity; release verification rejects CLI executables inside desktop packages and checks the closed client metadata.
- Release validation dispatches can produce updater-signed artifacts without publishing, while publication and stable-channel advancement still require an exact stable `vX.Y.Z` tag. The artifact scan now names a rejected entry and exempts bundled ELF shared libraries while still scanning client executables.

### Fixed

- Windows update install failures record the failed step and the numeric OS error before router recovery, and a failed installer handle is closed before its temporary directory is removed, so recovery cannot hide the original fault.
- The browser approval page uses the enrollment visual language and allows only a digest-pinned stylesheet under its CSP; routes, CSRF and decision fields are unchanged.

### Upgrade notes

- 0.6.1 → 0.6.2: after the whole-package update, open Settings and connect a GitCode account that belongs to the required organization. The model API key and Agent configuration are preserved, and updates, diagnostics and local management remain available while signed out.
- Keep the old `identity/` directory and the existing personal-mTLS relay/enroll lane during the observation window. Do not copy `auth/` into `identity/`, restore a session snapshot, or force a v4 `per_user_mtls/1` router to be reused.
- The Linux CLI keeps `auth/` and the old `identity/` side by side; replace the binary through the verified service procedure and sign in again. Historical Go CLI, manager and setup packages remain frozen and are not republished.

---

## v0.6.1 - 2026-10-27

This patch release makes desktop updates auditable before and after install. Settings keeps a bundled release history and the stable update feed now carries each version's changelog, while a bounded local application log records update and router failures for support. Enrollment now separates GitCode authorization problems from service outages instead of reporting every failure as a network or server problem.

### Added

- Settings adds **Release history** beside Check for updates. It lists every version bundled with this build and renders that changelog as Markdown; a GitHub mark opens the public releases page. The stable update feed now publishes each version's bilingual changelog as `notes`, and an available update shows those notes in the selected language before install and again in the confirmation dialog. An update without notes can still be installed, and Settings says the changes could not be reviewed.
- The desktop writes a bounded, redacted application event log at `mtls-router-logs/app.log` (JSON Lines, rotated at 5 MiB to `app.log.1` and `app.log.2`). It records startup, quit, update checks and install failures, router start and stop, settings changes, and failed desktop commands; fields are a closed allowlist and never include API keys, tokens, private keys, certificates, request or response bodies, or file contents. Nothing is uploaded. The Logs page shows these events and filters them by component and level, and **Export support bundle** includes them.

### Fixed

- GitCode enrollment reports the actual failure: a missing `all_user`/`read_groups` scope or expired authorization asks for reauthorization, a confirmed non-member account reports `ORG_MEMBERSHIP_REQUIRED`, an unreachable service reports `IDENTITY_NETWORK_UNAVAILABLE`, and a provider outage or unconfirmed membership lookup reports `CERT_SERVICE_UNAVAILABLE` as a server problem. Only an explicit inactive membership revokes the device, invalid or unauthorized enroll-app credentials stay a service error instead of sending the user through reauthorization, and the message no longer names the default organization.
- The Logs page keeps install evidence visible: identity status is recorded only when its phase changes, a late response is ignored after the source or component changes, and `update.succeeded` is persisted before the deferred quit.
- Parallel desktop test runs no longer share the process-wide application-log sink or the process-wide simplify default, so updater and model-catalog tests are deterministic.

---

## v0.6.0 - 2026-10-25

This release replaces the shared client certificate and private key with a personal device identity issued through GitCode authorization. The desktop and the new Linux CLI now reach the model path at the fixed `relay.codeasier.top` origin over per-device mTLS and the original API key. The upgrade is breaking: each installation signs in once to obtain a certificate; saved API keys and Agent files are preserved. Existing 0.5.x clients can keep using the legacy shared entry while the migration completes.

### Added

- Personal-device enrollment at `enroll.codeasier.top`: one-click GitCode authorization shows the account, organization, device, and a one-time short code before approval. The private key and CSR stay on the device; the browser only handles public links and confirmation. Certificates renew before expiry, and the device can be signed out or revoked. Model requests do not consult GitCode or the enrollment service.
- Desktop identity experience: a full-screen sign-in gate replaces the old certificate banner; connection, renewal, and disconnect states are shown in Chinese and English, and support bundles exclude private identity material.
- New headless Linux client `codeasier-router` (`login [--no-browser]`, `identity status/renew`, `logout`, `serve`, `--version`) for Linux amd64/arm64. It needs no GUI or keyring and accepts no token, private key, or API key as an argument or environment variable. Release archives carry GitHub OIDC/Sigstore provenance.
- `codeasier-router-enroll` control plane: single-writer SQLite/AES-GCM state, a restricted clientAuth issuing CA, append-only journal with replay, device/certificate/enrollment ledger, CRL publication, and per-gateway load acknowledgement. It is deployed separately from client releases.
- Release assets now include two Linux CLI archives alongside the desktop installers, with exact allowlists and provenance checks.

### Changed

- Desktop packages no longer embed a shared client certificate or private key. Each installation creates a private device identity at runtime; the certificate generation advances to generation 3, and older installations migrate only after full identity verification. API keys and Agent files remain independent of the identity.
- Model traffic is fixed at build time to `https://relay.codeasier.top`; the client cannot be pointed at another upstream. The legacy shared entry remains available to 0.5.x clients during the migration.
- The Usage page reads the jump2 relay `recorded_usage` response and sends an explicit UTC `start`/`end` window; rolling and calendar periods (including the Beijing 08:00 boundaries) match the selection. Provider limits use full-width bars with two-decimal amounts and percentages.
- New desktop releases publish five installers (Windows x86_64, macOS Intel/Apple Silicon DMG, Linux x86_64/arm64); Windows arm64 is no longer built or shipped. Sidecar `*.sha256` files stay in the workflow as aggregation preflight and are not attached to GitHub Releases. macOS `.app.tar.gz` updater archives remain on `release.codeasier.top`; the complete checksum inventory stays on the mirror.

### Fixed

- Usage on macOS and Windows no longer reports an unrecognized response against the jump2 relay; the page and period selection work for all rolling and calendar windows. The model filter no longer clips, and the usage card keeps its height when the filter is cleared.
- TLS failures are classified by cause: local server-certificate validation and transport errors are reported as upstream failures, while a TLS 1.3 post-handshake client-certificate rejection returns `403 CLIENT_CERT_REJECTED` instead of a generic `502`.
- Windows native security and recovery: private DACLs for credentials, Agent transaction material, and sensitive backups; SCM/SID-aware occupant inspection; and updater preflight that lets a latched desktop-owned `start_failed` proceed without stopping a missing router, while stale or unverifiable states stay fail-closed. Settings shows the stable install error code.
- Enrollment fixes: accept existing root CRLs without an AKI, accept GitCode callback extras and the `all_user` scope, keep the same-origin referrer policy for browser forms, and write gateway-load acknowledgements to stdout.
- Release packaging fixtures no longer inherit the runner's `GITHUB_REF`, so the release assertions run the same way on every runner.
- Diagnostic snapshots and support bundles keep the latched startup `last_error` as closed `stage`/`code` plus optional `os_error`/`listen_refusal`, and may include a redacted recorded-state identity (PID, start identity, executable basename) from a successfully parsed `desktop-state.json`.
- A leftover desktop state file whose PID now belongs to a different complete live process is removed without signaling when the configured listen port is idle, so a later start can bind. Unreadable, incomplete, still-associated, or generic stale records still fail closed.

### Upgrade notes

- 0.5.x → 0.6.0: after the update, sign in with a GitCode account that belongs to the required organization. The first launch shows the authorization gate; the API key and Agent configuration are preserved.
- Windows arm64 is no longer published. Existing arm64 installations stay on 0.5.3 and can continue to use the legacy shared entry; reinstall the x86_64 build to move to 0.6.0.
- The new Linux client is separate from the historical Go CLI. Historical Go releases remain downloadable from their tags; 0.6.0 does not re-publish or replace them.

---

## v0.5.3 - 2026-09-10

This patch release lets a Windows install persist an operator-chosen loopback port when `19099` is reserved, and keeps Usage and Chat images from hiding the real failure.

### Added

- When Windows start fails with `listen_failed` / `listen_refusal=access_denied` and the configured loopback address has no occupant, the Router page accepts an explicit `127.0.0.1:<port>` override (`1–65535`). The application never picks a port itself. The saved override in `{data_dir}/listen-override.json` is this installation’s only listener on the next launch; it does not try `19099` first. Reset returns to `127.0.0.1:19099`. LAN binds, `0.0.0.0`, `localhost`, and `[::1]` are rejected. A corrupt or incompatible override file fails closed (`LISTEN_OVERRIDE_INVALID`); the Router page can delete it and restart even when the manager did not start. After an override, existing Agent files that still name the old URL are drift and need a new preview/write.

### Fixed

- Windows router start now keeps the numeric bind `os_error` and a closed `listen_refusal` token. A Hyper-V/WinNAT reserved port (`WSAEACCES` / `access_denied`) shows reserved-range guidance instead of “another program is using the port”, and does not offer force-terminate.
- After a `0.5.1` → `0.5.2` online update, a failing credential read on the Usage page no longer clears into the “no API key saved” empty state; the error stays until a successful read.
- Windows WebView2 Chat images model and size `<select>` popups stay readable: the overlay is hidden with opacity, and option colors use the system palette.

---

## v0.5.2 - 2026-09-09

This release adds a local Chat images workbench: conversations stay on the device, Rust talks to the trusted loopback router, and the webview never receives the API key. It is an explicit product surface, not a router-lifecycle extra, and not the unpublished prompt-only “image conversations” path.

### Added

- Desktop **Chat images** workbench: chat-then-imagine (not prompt-only). Rust holds the API key on a non-redialable loopback connection after `/version`, process identity, and `/health`. Conversations and images live unencrypted under `{data_dir}/image-workbench/`. The snapshot uses `version` / `min_reader_version` so later additive fields can be ignored by this build and breaking files are not wiped. WebView stays at `core:default` and displays images through the `image-asset` scheme.
- Chat models come from `GET /v1/models` (IDs containing `/` are dropped) and default to `gemini-3.8-flash` when that ID is present. Image models come from a separate `GET /v1/models/image` parser and are presented verbatim with no aliasing, filtering, or hidden allowlist; a missing image default selects the first catalog entry. An empty catalog disables submit instead of inventing a fallback ID.
- Router remains a transparent proxy. New contract fixtures lock SSE chat, binary / `b64_json` generation, slash image IDs, and access-log closure. Supervisor `request_timeout` still applies only through response headers.

### Security and recovery

- The workbench never asks for a gateway URL or API key. Rust holds the key on the already-authenticated loopback connection; the webview receives bounded metadata and `image-asset` URLs, not key material or unrestricted filesystem access. Session files are unencrypted under the application data directory and are removed only when the user deletes a conversation or uninstalls the app.

---

## v0.5.1 - 2026-09-07

This patch release fixes desktop package verification so Intel (`x86_64`) macOS builds can be validated and published.

### Fixed

- Release package verification no longer confirms target identity by byte-scanning the compiled binary for the `rustc` target triple. LLVM can fold the 19-byte `x86_64-apple-darwin` triple into `movabs` immediates instead of a contiguous string, so the scan never matched and the `v0.5.0` Intel build failed verification; the `--verify-manager-handshake` output is now the source of truth for both the target OS/arch and the embedded rustc triple.

---

## v0.5.0 - 2026-09-07

This release moves the router and its management control plane into the desktop process and ends the standalone CLI: new versions ship the desktop application only, while every historical CLI release stays downloadable from its tag.

### Added

- Embedded Rust router and manager inside the desktop process: the router runs on a dedicated supervised runtime thread with request timeouts, bounded concurrency, and panic containment; the manager serves the existing management protocol v4 in-process. No `mtls-router` or `mtls-router-manager` child process is spawned, and the package verifier fails if one is bundled.
- One-time migration of a router left running by a `v0.4.1` desktop or CLI installation: the target is stopped only after PID, start time, executable, installation lineage, and previous-manager identity all verify; a per-generation record (`legacy-migration.json`) guarantees that retries and relaunches can never send a second termination signal, and the outcome is kept in redacted router diagnostics.
- Port classification without a helper process: compatible historical CLI routers are still reused, unknown occupants still report `PORT_OCCUPIED`, and stale records still fail closed.
- Extended usage windows and provider limits on the Usage page: rolling periods (`1h`, `12h`, `24h`, `7d`, `30d`) and calendar periods (`today`, `this week`, `this month`) are grouped separately, calendar windows start at 08:00 Beijing time (UTC day / ISO week / month boundaries), and per-provider USD budgets render under a "Provider limits" heading without the interface computing windows locally.

### Changed

- Release manifests contain only desktop packages, their checksums, updater artifacts and signatures, signing-status files, `SHA256SUMS`, and `latest.json`; the release packaging script rejects any CLI binary, setup script, archive, or service wrapper.
- Router credentials, upstream URL, version identity, Agent model preset, and catalog policy are compiled into the desktop by its Rust build script; release builds refuse placeholder credentials and default identities.
- The installation package generation advanced to `2`; the recorded sidecar hashes of older installations are read and cleared.
- Documentation marks the CLI router, manager, setup scripts, and service wrappers as end of life after `v0.4.1` and describes the embedded topology, build inputs, and release allowlist.
- Settings shows one application version instead of separate desktop, manager, and router versions, because all three are now the same binary; a router version is listed separately only while a compatible external router from a historical CLI installation is being reused. A failed update check is reported once.

### Fixed

- Exact `/version` and `/health` no longer share the supervisor request timeout or concurrency cap, so they cannot return HTTP 504 when proxied traffic is saturated or a health probe is slow. `/health` still returns HTTP 200 with degradation in the JSON body.
- The supervisor's proxy header-wait deadline is a separate isolation budget (default 120s) from the 10s upstream probe timeout, so long non-streaming completions are not treated as the probe SLA.
- Usage snapshots fail closed: the command layer rejects malformed RFC3339 timestamps before the Usage page can throw on an invalid date.

### Security and recovery

- A router recorded by another process is never signaled outside the verified migration path; Stop only affects the router this process started, and the desktop records its own process identity so legacy tooling's port-recovery flow treats it as protected.
- Embedded credentials never appear in state files, migration records, logs, diagnostics, or protocol parameters.

---

## v0.4.1 - 2026-09-06

This release tightens the desktop console: primary controls stay reachable on a narrow first screen, API key deletion asks for confirmation, warm/light/dark appearance themes arrive, and stale health results can no longer mask or masquerade as real upstream states.

### Added

- Added Warm sand, Light, and Dark appearance themes in Settings; the choice is saved only in local browser storage on the device and is not sent to the manager.
- Added an explicit confirmation dialog before deleting a saved API key, so the credential is not removed by a stray click; the key contents are never read back or displayed.
- Added a "Last checked" readout on the Router page so the age of the displayed health result is visible without opening Logs.

### Changed

- Reworked the Router first screen: primary controls are pinned so actions stay reachable, the layout stays usable down to 320px, and numbered navigation markers were replaced with semantic icons.
- Distinguished health states: a current failed check reads degraded / upstream unavailable, a current unknown check reads awaiting a result, and a result older than 30 seconds reads out of date — stale or pending health is no longer presented as a current upstream failure.
- Updated the desktop documentation to cover the appearance themes, delete confirmation, and the refined health copy.

### Fixed

- An expired health result can no longer rewrite a manager-reported degraded state into stale copy; the stale overlay is gated so real failures stay visible.
- Light-theme warning copy and the blue accent now meet WCAG AA contrast, and process readouts keep process-scoped labels instead of describing a running process as expired.
- The Stop control is gated while a health check is in flight, preventing actions against an unconfirmed state.

### Security and recovery

- Theme and language preferences stay in local browser storage only; the delete confirmation runs entirely inside the existing desktop webview sandbox and grants no new capabilities.

---

## v0.4.0 - 2026-09-04

This release makes desktop router failures diagnosable even when the manager is unreachable, with one-click diagnostic snapshot copy and log-bundle export on the failure surface, plus a sidebar animation fix.

### Added

- Added a manager-independent diagnostic snapshot on the desktop Router page: control-plane read failures now render as status unavailable instead of reusing cached upstream health, and the last router poll snapshot is persisted so copy still works after the UI suggests a restart.
- Added support-bundle export from Rust, available on the Router failure surface and the Logs page: a single zip containing all session logs under `mtls-router-logs/` plus the snapshot, so users can send evidence without opening the data directory.
- Documented the snapshot copy and log-bundle export in the troubleshooting guide so remote support instructions match the new Router page.

### Fixed

- Fixed the sidebar expand animation clipping labels: labels participating in the width transition now use `white-space: nowrap` + `overflow: hidden`, so text is clipped out with the animation instead of wrapping vertically for a few frames; short labels under the 800px media query are unaffected.
- Fixed a failed support-bundle export deleting a pre-existing destination path (only the tmp zip is removed) and a first-poll watchdog timeout inventing a `start_failed` status (now unavailable until real status exists).
- Fixed recovered snapshots carrying stale manager diagnostics and `degraded` state collapsing into `health_stale`/`unknown` instead of matching the Router page.

### Security and recovery

- The support bundle contains only session logs and the diagnostic snapshot — no credentials, Agent configs, or backups; snapshot persistence moved off the poll write lock so readers are never blocked by disk sync.

---

## v0.3.9 - 2026-09-02

This release fixes two fail-closed defects: desktop buttons that relied on `window.confirm` became unresponsive on macOS, and the legacy router lineage allowlist could silently drift between discovery classification and lifecycle migration gating.

### Fixed

- Replaced `window.confirm` with an in-app `ConfirmDialog` following the existing danger-dialog pattern (focus trap, Escape and overlay cancel), so "Install and restart" and "Prepare uninstall and exit" respond again on macOS, where WKWebView lacks the confirm delegate and returned `false` immediately; Windows and Linux were unaffected.
- Defined the protocol 1/3 legacy ancestor set once in `protocol.IsLegacyLineageVersion` and referenced it from both discovery classification and lifecycle migration gating, so the two can no longer drift apart and break `legacy_managed` routing or migration gating.

### Security and recovery

- The confirmation dialog stays inside the desktop webview sandbox and grants no new webview capabilities; legacy lineage acceptance now has a single source of truth, so migration gating cannot silently diverge from discovery classification.

---

## v0.3.8 - 2026-09-01

This release moves the per-key usage window from the API Keys page into its own main-navigation Usage page, with a filterable, sortable per-model table so usage stays reviewable as the model list grows.

### Added

- Added a dedicated Usage page in the main navigation that loads the usage window for the saved API key, so the API Keys page returns to pure credential management.
- Added multi-model filtering (including select-all) and sorting by request, token, and cost columns to the per-model usage table.

### Changed

- Moved the usage window out of the API Keys page into the new Usage page; the API Keys page now offers an entry point to it.

### Security and recovery

- The usage window still queries `GET /v1/usage` through the trusted local router for the saved key only; the webview continues to receive only bounded summaries, never the key plaintext.

---

## v0.3.7 - 2026-09-01

This release shows request, token, and cost usage for the saved API key on the desktop API Keys page without ever exposing the key, and moves the desktop updater feed to a domestically reachable endpoint with post-publication verification.

### Added

- Added an API key usage window on the desktop API Keys page. It queries `GET /v1/usage` through the trusted local router for the saved key only and shows requests, tokens, cost, optional quota, and per-model rows without reading the key back into the webview.

### Changed

- Moved the embedded desktop updater endpoint to `release.codeasier.top` with per-platform URLs under the tag directory, because the GitHub releases endpoint times out for users whose direct connection to github.com is blocked; existing clients must manually install this release once.

### Fixed

- Split `apikey.usage` into independent start, `/version`, and usage budgets (20s + 15s + 25s) so a slow aggregate still has 25s after router startup and identity checks.
- Rejected `/v1/usage` bodies that omit `by_model` instead of treating the missing field as an empty model list.

### Security and recovery

- Kept the saved API key inside the router pipeline — the webview only sees usage summaries — and made the release workflow fail unless the public updater feed reports the new version with every platform URL under the tag directory.

---

## v0.3.6 - 2026-08-31

This release safely migrates legacy desktop routers with verified installation lineage, replaces free-form startup failure summaries with bounded structured manager diagnostics, and refuses updater installation until router state is proven safe.

### Added

- Explicitly migrated legacy desktop routers only after verifying installation lineage and complete process identities, preserving non-destructive reclaim for compatible generations and keeping ordinary start fail-closed.
- Persisted stable installation lineage, coordinated non-replayable router replacement, and restored a stopped router when package installation fails.

### Changed

- Replaced free-form manager startup failure summaries with bounded structured bootstrap diagnostics that surface actionable legacy router state in the desktop UI.

### Security and recovery

- Required verified installation lineage before any legacy migration, blocked updater installation until router state is proven safe, and closed fail-closed gaps in ordinary starts.

### Tests

- Expanded Go, Rust, frontend, and workflow coverage with release-derived protocol 1/3 golden fixtures for verified migration and rejection paths.

---

## v0.3.5 - 2026-08-09

This release restores desktop online updates through GitHub Releases, presents actionable router startup diagnostics, and groups router output by launch session.

### Added

- Grouped router output by launch session and kept the latest session scoped and durable across router and desktop restarts.

### Changed

- Moved the stable desktop updater feed and signed updater artifacts to GitHub Releases while retaining `downloads.codeasier.top` as the CLI setup source and a secondary release mirror.

### Fixed

- Repaired the updater channel embedded in `v0.3.4`, whose original endpoint is unreachable. Because `v0.3.4` cannot receive this repair through its own updater, users must manually install `v0.3.5` once; later stable releases can update normally.
- Preserved current, sanitized router startup diagnostics and presented deduplicated, actionable failure guidance without stale alerts from earlier attempts.

### Security and recovery

- Required stable GitHub releases to advance monotonically and ordered recovery publication so downloadable GitHub assets exist before the secondary mirror advances.

### Tests

- Expanded Go, frontend, Rust, and workflow coverage for updater publication, startup diagnostics, alert freshness, and session-scoped log persistence.

---

## v0.3.3 - 2026-08-01

This release adds safe per-Agent cleanup of CodeasierRouter-managed settings, introduces layered desktop development workflows, unifies CodeasierRouter branding, and preserves the macOS fullscreen Space when closing the app to the tray.

### Added

- Added independent cleanup preview and write flows for removing one Agent's CodeasierRouter-managed provider, model, and file-backed authentication settings while preserving unrelated user configuration, the desktop global API key, and historical backups.
- Added browser-only mock development, reuse of existing Tauri sidecars, and disposable real-Agent configuration paths, with production builds rejecting bundled mock code.

### Changed

- Standardized the CodeasierRouter name across provider presentation, model-config exports and schema metadata, desktop diagnostics, and desktop release artifacts while preserving compatibility-sensitive internal identifiers.

### Fixed

- Hid the macOS application before hiding its window during close-to-tray so fullscreen windows keep their Space, without changing the Windows or Linux close sequence.

### Security and recovery

- Required trusted sidecar ownership for cleanup, bound key-free previews to signed revisions, required confirmation after managed-state drift, used private transactional backups with delete-capable journal recovery, and required a fresh preview after ambiguous delivery.

### Tests

- Expanded Go, frontend, Rust, and workflow coverage for cleanup ownership, revisions, file races, backup and rollback recovery, ambiguous delivery, responsive interaction, mock isolation, naming consistency, and native tray ordering.

---

## v0.3.4 - 2026-08-02

This release adds signed whole-package desktop updates, keeps validation packages launchable, and polishes the desktop layout and micro-interactions.

### Added

- Added stable-channel desktop updates for all six desktop targets, with a silent startup check, a manual Settings check, and user-confirmed signed whole-package installation and restart that includes the manager and router sidecars without changing the CLI updater path.

### Changed

- Refined desktop spacing, responsive layout, settings presentation, and interaction feedback across supported viewport sizes.

### Fixed

- Kept validation-only desktop packages launchable by providing stable application metadata and a safe startup path outside production releases.

### Security and recovery

- Required Tauri updater signatures and a stable SemVer feed from `downloads.codeasier.top`; updater signing remains independent from Windows/macOS platform signing and notarization.

### Tests

- Expanded frontend, Rust, and workflow coverage for online update state, signing, artifacts, validation-package startup, responsive interaction, and layout regressions.

---

## v0.3.2 - 2026-07-29

This release restores expected macOS focus behavior when closing the desktop app to the tray and improves Agent configuration discovery and form readability.

### Fixed

- Deactivated the macOS application when the main window closes to the tray so the previous app regains focus, then reactivated it before restoring the window from the tray or a second launch.
- Centered Agent discovery and execution status when no editor is visible, kept active editor operations in the sticky status rail, removed decorative request badges, and increased configuration typography for high-resolution displays.

### Tests

- Expanded native tray close and activation coverage plus frontend regression coverage for Agent status placement, responsive layout, badge removal, and configuration typography.

---

## v0.3.1 - 2026-07-28

This release improves desktop layout density and status clarity, removes unreliable Agent CLI installation probing, and makes authenticated model discovery visibly responsive.

### Changed

- Removed Agent CLI installation probing and its desktop status; protocol v4 keeps the compatibility fields and returns fixed `detected=true` and `command=""` values.
- Tightened desktop spacing across supported viewport sizes, simplified section headers, and replaced the router status code dial with a traffic-light indicator.

### Fixed

- Displayed an in-progress state while an Agent panel initializes authenticated model discovery instead of leaving the panel apparently idle.

### Tests

- Updated manager and desktop coverage for fixed Agent compatibility fields, model discovery progress, responsive layout density, router status indicators, and occupant focus restoration.

---

## v0.3.0 - 2026-07-28

This release introduces persistent desktop Agent credentials, an Agent status overview, and durable single-Agent configuration panels. It also advances the management contract to protocol v4 and hardens router startup and privilege-aware port-conflict recovery.

### Added

- Added an API Keys page backed by a private desktop credential store for one global Agent API key. The webview can read only a summary; Rust loads the plaintext on demand for authenticated discovery and reloads it immediately before writes.
- Added an Agent overview with separate Claude Code, OpenCode, and Codex cards that report CLI installation independently from configuration existence, writability, and validity, while still allowing writable preinstallation configuration.
- Added persistent single-Agent panels that stay open after successful writes, protect unsaved drafts, refresh external state on demand or throttled native focus, and require explicit conflict resolution without polling or background file rewrites.

### Changed

- Advanced the matched router, manager, setup, release metadata, and desktop management contract to protocol v4; mixed generations remain rejected.
- Reworked port-conflict handling around structured recovery actions and reasons, bounded Windows Service/Linux systemd supervisor identifiers, explicit manual guidance, and sampled post-termination observation for reoccupation.

### Fixed

- Preserved sanitized pre-launch router diagnostics, reconciled desktop status after rejected starts, and allowed startup when unrelated stale CLI state exists.
- Rejected known different-user Windows SIDs instead of degrading them to PID-only recovery, required terminate-access preflight when identity is unreadable, and kept supervised recovery non-elevating and fail-closed.
- Kept empty preview collections correctly typed and serialized router lifecycle operations so overlapping start, stop, and quit requests cannot corrupt desktop state.

### Tests

- Added desktop regression coverage for credential lifecycle and zeroization boundaries, Agent overview accessibility, persistent panel drafts, refresh conflicts, flow cleanup, write reloads, and guarded exits.
- Expanded native and cross-platform coverage for startup diagnostics, stale discovery state, supervisor classification, permission preflight, termination evidence, reoccupation sampling, stable errors, and protocol-v4 artifact consistency.

---

## v0.2.1 - 2026-07-24

This release refines desktop navigation and Agent presentation, improves readability and scrolling, and preserves bounded, sanitized diagnostics when a desktop-owned router fails during startup.

### Added

- Added a collapsible desktop sidebar with a persisted preference while keeping every section accessible from the compact icon rail.

### Changed

- Compacted Agent selection cards, added official Claude Code, OpenCode, and Codex logos, and standardized the user-visible `OpenCode` name without changing internal identifiers or configuration paths.

### Fixed

- Increased Agent configuration label, hint, model identifier, and control sizing for better readability.
- Kept the desktop tab header fixed while constraining scrolling to the content pane across desktop and mobile layouts.
- Preserved bounded, sanitized output from failed router startups, including immediate Windows exits and inherited-handle cases, and exposed the diagnostics through router status and runtime logs without mixing external CLI router output.

### Tests

- Added desktop regression coverage for sidebar collapse and persistence, configuration typography, control sizing, scroll ownership, and failure-log navigation.
- Expanded manager lifecycle and app coverage for startup output draining, cleanup, sanitization, log merging, and Windows immediate-exit behavior.

---

## v0.2.0 - 2026-07-23

This release introduces authenticated, catalog-driven Agent configuration across the manager, setup scripts, and desktop app, with immutable build presets, explicit recovery workflows, and fail-closed handling of model availability, authorization, and sensitive configuration state.

### Added

- Added authenticated `GET /v1/models` discovery and one common all-endpoint-compatible catalog for Claude Code, opencode, and Codex.
- Added protocol-v2 `agent.models`/`agent.render`, canonical key-free model config, Agent-native options, redacted render/preview, write-time catalog refresh, managed ownership state, and drift/Codex-auth approvals.
- Added optional Claude display names and canonical `context: "1m"` for every explicit selection. Canonical and catalog identity remains the base model ID; `[1m]` is appended only at the Claude rendering boundary, without capability inference or management of `CLAUDE_CODE_DISABLE_1M_CONTEXT`.
- Added immutable key-free build presets to manager binaries. Protocol v2 now returns stable `preset.model_config` and `preset.unavailable_agents` objects after independent authenticated validation of each requested Agent section.
- Added manager-only `SIMPLIFY` build policy. Unset/empty and ASCII-case booleans normalize before compilation, default `True` excludes valid IDs containing ASCII `/`, and `False` retains every valid ID.
- Added separately approved desktop backup-and-rebuild recovery for narrowly eligible syntax-invalid Claude Code, opencode, and Codex configurations. Valid syntax, unsafe targets, and unresolved transaction recovery remain ineligible.

### Changed

- Moved Shell, PowerShell, and desktop configuration to key-before-discovery with per-Agent `existing > preset > empty` editable initialization, omission of unset optional fields, and no static/cached model fallback. Explicit `--model-config` and desktop imports remain complete replacements.
- Refined automatic-selection behavior: only a visible build preset whose exact IDs pass the current authenticated catalog may initialize a form. First-model selection, model-name or capability heuristics, partial preset repair, substitution, and runtime fallback remain prohibited.
- Migrated Claude to managed `env` merge, opencode to the exact selected provider catalog, and Codex from the historical `custom` provider to dedicated `mtls-router` plus separately approved file-backed API-key auth.
- Detection now describes local structural completeness only; current authorization is established only by discovery and write-time refresh.
- Made the validated, deduplicated, bounded, sorted, and build-filtered catalog authoritative for protocol tokens/results, existing and preset availability, import, preview, and write-time refresh. Filtering happens after complete validation, so malformed hidden IDs remain `MODEL_RESPONSE_INVALID`, all-filtered catalogs return `MODEL_CATALOG_EMPTY`, and refresh disappearance remains fail-closed.
- Rebuild now renders managed-only files rather than preservation-merging malformed input: Claude keeps only managed `env`, opencode becomes strict JSON at the approved path, and Codex replaces both `config.toml` and `auth.json`. Setup-script Agent commands remain merge-only, with no force-overwrite fallback.

### Security and release

- Added private signed catalog/revision state, shared operation locking, transactional sidecar/backups, compatibility revision pins, and release preflight rejection for mixed protocol generations.
- Documented that Agent and approved backup files may contain keys while model config, tokens, sidecar, logs, diagnostics, and protocol results do not.
- Added optional `AGENT_MODEL_PRESET_BASE64` release input with preflight validation and identical standalone/desktop manager injection. Invalid nonempty input fails manager startup without content leakage; empty input is valid, and router binaries, including desktop router sidecars, never receive preset data.
- Release builds normalize `SIMPLIFY` before compilation and inject the same value into standalone and desktop managers only. It is not a router/runtime preference and does not change proxy route support.
- Rebuild backs up every existing file in the complete approved set byte-for-byte before replacement. Successful results report sensitive backup paths without contents; backup failure changes no target, later failure rolls back transactionally, and unproven recovery disables further writes.

---

## v0.1.8 - 2026-07-16

This release improves Windows desktop process containment so routers started by CodeasierRouter do not outlive their owning desktop session or leave visible console windows.

### Fixed

- Contained Windows desktop-started routers in kill-on-close Job Objects and stopped owned routers when their manager session ends.
- Marked production Windows desktop builds as GUI applications so launching CodeasierRouter no longer opens a console window.

### Tests

- Added Windows lifecycle coverage for suspended process launch, Job Object configuration, and router termination when containment closes.
- Added release package verification for the Windows GUI subsystem and manager-session cleanup coverage.

---

## v0.1.7 - 2026-07-15

This release supersedes the unpublished `v0.1.6` tag. The `v0.1.6` Release workflow did not publish a GitHub Release because fallback Intel macOS bundle sealing failed; its tag remains unchanged for auditability.

### Fixed

- Fixed fallback macOS packaging by ad-hoc signing the embedded router and manager sidecars before bundling, then signing the generated desktop executable before sealing the application bundle.
- Kept fallback signing explicit and non-recursive so package verification can continue comparing packaged sidecar hashes with their signed source files.

### Tests

- Expanded release workflow assertions to enforce dependency-ordered fallback macOS signing and continue rejecting recursive bundle signing.

---

## v0.1.6 - 2026-07-15

This release simplifies the CodeasierRouter desktop interface and hardens fallback macOS application packaging so unsigned builds remain structurally valid before DMG assembly.

### Changed

- Simplified the desktop router page, navigation, settings entry, and status presentation to reduce visual density and keep primary router controls prominent.

### Fixed

- Added ad-hoc code signing for fallback macOS application bundles before DMG creation, ensuring modified bundles are sealed even when release signing credentials are unavailable.

### Tests

- Updated desktop UI coverage for the simplified router experience.
- Expanded package verification and release workflow regression coverage for fallback macOS bundle sealing.

---

## v0.1.5 - 2026-07-15

This release refreshes the CodeasierRouter desktop interface and improves macOS installation and tray integration. Agent configuration is now available even when supported CLI executables are not visible on the manager process PATH, and release publication gains a controlled recovery path with stricter artifact validation.

### Added

- Added a controlled release-recovery workflow that reuses validated artifacts from a matching failed tag build without moving or rewriting the release tag.
- Added a native macOS tray template asset with Retina dimensions and transparent safe bounds.

### Changed

- Reworked the desktop interface with a warm beige and orange visual system across navigation, router controls, Agent configuration, logs, and settings.
- Made Claude Code, opencode, and Codex configuration targets available independently of CLI discovery while retaining executable paths as optional diagnostics.
- Extracted deterministic release assembly into a shared packaging script used by normal and recovery publication.

### Fixed

- Added an `Applications` shortcut to macOS DMGs and package checks that reject missing or incorrect shortcuts.
- Replaced the dense macOS tray monogram with a stable native template icon that follows light and dark menu-bar rendering.
- Hardened failed-release recovery with draft resumption, explicit repository targeting, the correct GitHub upload endpoint, exact asset-manifest verification, tag-SHA revalidation, and latest-version downgrade protection.

### Tests

- Expanded release workflow and packaging regression coverage for recovery safety, deterministic assembly, and exact artifact manifests.
- Added Agent detection/configuration tests for missing CLIs and macOS package/tray checks.

---

## v0.1.4 - 2026-07-13

This release introduces CodeasierRouter, a Tauri 2 desktop control panel and shared management service, while hardening the CLI router's TLS, streaming, background-process, installation, and process-identity behavior. Release tooling now builds and inspects native desktop packages and matched router/manager artifacts across all six supported OS/architecture targets.

### Added

- Added a Tauri 2 desktop control panel for current-user router lifecycle, separate process/upstream health, tray operation, default launch-at-login, bounded logs, diagnostics, settings, and Chinese/English UI.
- Added verified architecture-specific `mtls-router-manager` and credential-injected `mtls-router` desktop sidecars with build-time/runtime hash and architecture checks plus manager version/target/deployment/protocol handshake.
- Added safe external CLI-router reuse, strict unknown-port conflict behavior on `127.0.0.1:19099`, stale identity protection, and degraded/stale health presentation.
- Added Claude Code, opencode, and Codex detection, structured preview, sensitive backups, atomic transactional writes, stale-preview rejection, and rollback/recovery through the shared Go manager.
- Added bilingual desktop operation and troubleshooting guides, including install, first launch, Agent safety boundaries, uninstall, credential rotation, and package verification.

### Changed

- Extracted router lifecycle and Agent file management into `mtls-router-manager serve`, a sequential line-delimited JSON stdin/stdout protocol shared by the desktop and setup wrappers.
- Changed CLI release installation to stage, verify, install, and receipt-track the router and manager as one matched pair.
- Removed `MTLS_ROUTER_OPENAI_API_KEY`. Interactive setup reads the key without echo; automation must preview and send `agent.write` with the transient key only through manager stdin.

### Fixed

- Rejected non-HTTPS upstream URLs and applied the configured minimum TLS version consistently to startup probes, `/health`, and proxied upstream traffic.
- Preserved immediate response streaming through access logging and kept proxy request handling on the reverse proxy's direct streaming pipeline without pass-through body wrappers.
- Prevented detached child processes from inheriting backend mode and recursively spawning.
- Hardened router stop and install reconciliation against missing, stale, or mismatched process identity and release artifact state.
- Cleared recoverable desktop router error alerts after a newer healthy snapshot while keeping sidecar integrity failures fail-closed.

### Security

- Desktop/manager state, logs, diagnostics, protocol responses, process arguments, and environment variables do not intentionally retain Agent API keys. Agent-owned files and explicitly approved recovery backups remain the persistence boundary and must be protected as sensitive data.
- Documented that the router's shared embedded client private key is extractable from distributed binaries and must be rotated through a complete replacement release plus server-side revocation.
- Uninstall preserves Agent files, sensitive backups, logs, and state. Windows installer integration must remove current-user autostart; macOS/Linux users must run **Prepare for uninstall**, wait for exit, then delete the application.

### Tests

- Expanded Go, shell, React, Rust, and workflow coverage for TLS policy, streaming, background child state, process identity, manager protocol, Agent configuration transactions, desktop orchestration, package verification, and signing-status reporting.

### Release status

- CI and release workflows now build native desktop packages for all six targets: Windows x86_64/arm64 NSIS, macOS Intel/Apple Silicon DMG, and Linux x86_64/arm64 AppImage. Each matching target runner performs mandatory package inspection. Release jobs sign Windows/macOS packages only when signing credentials are complete, notarize/staple macOS applications only when the additional Apple credentials are complete, and emit one explicit status file per target. Package inspection does not install or launch the application, so separate successful target-runner install/launch evidence remains a release gate.

---

## v0.1.3 - 2026-07-10

This release focuses on release-install reliability and proxy correctness. Packaged setup scripts now point at the reachable download server by default, the proxy no longer carries unused stream-detection plumbing, client request-body failures are reported as bad requests, and `/health` now probes the configured upstream runtime target.

### Changed

- Simplified proxy request handling by removing the unused stream-detection pre-read path while preserving direct reverse-proxy streaming behavior.
- Updated release-packaged setup defaults so installers download binaries from the configured release server address.

### Fixed

- Fixed packaged setup scripts to use the direct download server IP, avoiding hostname reachability issues in affected environments.
- Fixed client request-body read failures so they return `400 Bad Request` instead of being classified as upstream proxy failures.
- Fixed `/health` so runtime probe options are passed through and the handler checks the configured upstream target.

### Tests

- Added regression coverage for client body read error classification and health probe option propagation.
- Kept setup script coverage aligned with release download defaults and router health behavior.

---

## v0.1.2 - 2026-06-21

### Added

- Added split setup entry points for router and agent configuration commands.
- Added interactive migration for existing opencode JSONC configuration.
- Added router lifecycle commands to the setup flow for start, stop, restart, and status-style management.
- Added build metadata embedding across all build targets:
  - version
  - commit
  - build date
- Added internal build metadata endpoint at `/internal/version`.
- Added router listener management endpoints:
  - `/version`
  - `/health`

### Changed

- Updated Codex CLI setup to use minimal custom provider configuration.
- Updated opencode setup to use the `/v1` base URL and JSONC-based configuration handling.
- Updated model IDs to drop the `cx/` prefix for Claude and opencode targets.
- Updated README to match current setup script defaults and document the management endpoints.

### Fixed

- Fixed setup so config-writing steps do not unexpectedly start the router.
- Fixed setup logging so logs stay out of the install directory by default.
- Fixed Windows router startup behavior.
- Fixed Windows PowerShell script encoding and JSON parsing behavior.
- Fixed Windows Codex CLI config matching and auth file generation, including BOM-free `auth.json` output.
- Hardened router lifecycle command behavior in setup scripts.

### Tests

- Updated shell tests for the non-interactive setup flag flow.
- Extended setup coverage for PowerShell JSON handling and lifecycle-related behavior.

---

## v0.1.1 - 2026-06-19

### Added

- Added one-click setup scripts for macOS/Linux and Windows:
  - `setup.sh`
  - `setup.ps1`
- Added automatic latest release binary download in setup scripts.
- Added interactive setup wizard for configuring supported local agents:
  - Claude Code
  - opencode
  - Codex CLI
- Added automatic backup of existing agent configuration files before modification.
- Added background runtime mode with `-backend`.
- Added log file support with `-log`.
- Added environment variable support for background mode and log path:
  - `MTLS_BACKEND`
  - `MTLS_LOG`
- Added cross-platform detached process support for background mode:
  - Unix/macOS/Linux process session handling
  - Windows detached process creation
- Added setup script test suite.
- Added PowerShell setup flow tests.
- Added `make test-shell` for running shell-based setup tests.
- Added maintainer build and release documentation in `docs/BUILD.md`.

### Changed

- Updated README with one-click setup, manual binary download, Windows usage, background mode, and agent configuration instructions.
- Moved detailed build and release instructions from README into `docs/BUILD.md`.
- Updated CI to run shell setup tests.
- Improved meta flag handling so runtime flags can pass through correctly.
- Clarified Windows release usage and production service guidance.

### Fixed

- Fixed parsing behavior for runtime flags such as `-backend` and `-log`.
- Fixed Windows setup wizard behavior to better match the Unix setup flow.
- Fixed Windows setup agent configuration behavior.
- Tightened background startup integration and log file handling.

### Tests

- Added Go tests for background argument handling and log behavior.
- Added Go tests for new configuration fields.
- Added tests for `-version`, `-help`, and runtime flag handling.
- Added setup tests covering clean setup, latest version detection, target selection, Claude Code, opencode, Codex CLI, and PowerShell flows.

---

## v0.1.0 - 2026-06-18

### Added

- Initial release of `mtls-router`.
- Added single-binary local reverse proxy for routing plain local HTTP traffic to an upstream HTTPS mTLS endpoint.
- Added embedded certificate support through build-time linker variables:
  - `main.clientCertPEM`
  - `main.clientKeyPEM`
  - `main.upstreamCAPEM`
  - `main.upstreamURL`
  - `main.version`
- Added local HTTP listener with default address `127.0.0.1:19099`.
- Added upstream mTLS transport using embedded client certificate, private key, and upstream CA.
- Added startup health probe against the upstream before accepting local traffic.
- Added request forwarding to the configured upstream URL.
- Added transparent request body streaming.
- Added Server-Sent Events response handling with streaming-safe headers.
- Added stream request detection for JSON requests containing `"stream": true`.
- Added structured access logging.
- Added graceful shutdown on `SIGINT` and `SIGTERM`.
- Added runtime configuration via flags, environment variables, build-time values, and defaults.
- Added local development build script: `scripts/build.sh`.
- Added placeholder certificate generation for local development builds.
- Added GitHub Actions CI workflow.
- Added GitHub Actions release workflow.
- Added release cross-compilation for Linux, macOS, and Windows on amd64 and arm64.
- Added Docker support with `Dockerfile`.
- Added systemd service unit: `systemd/mtls-router.service`.
- Added README, design specification, implementation plans, and MIT license.

### Configuration

- Added configuration precedence: flag > environment variable > build-time value > default.
- Added environment variables:
  - `MTLS_LISTEN_ADDR`
  - `MTLS_UPSTREAM_URL`
  - `MTLS_TLS_MIN`
  - `MTLS_TIMEOUT`
  - `MTLS_DEBUG`
- Added runtime flags:
  - `-listen`
  - `-upstream`
  - `-tls-min`
  - `-timeout`
  - `-debug`
  - `-version`
  - `-help`
  - `-h`

### Tests

- Added unit tests for certificate loading and validation.
- Added unit tests for configuration loading and validation.
- Added unit tests for upstream health probing.
- Added unit tests for logging helpers.
- Added unit tests for reverse proxy director behavior, error handling, response modification, streaming detection, and mTLS transport setup.
