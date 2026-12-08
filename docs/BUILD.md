# Build and Release

[中文](zh-CN/BUILD.md)

This document covers the Tauri desktop, shared Rust/headless CLI and frozen Go compatibility suite. Release workflows define five native desktop targets (Windows x86_64, macOS Intel/Apple Silicon, Linux x86_64/arm64) plus two native Linux CLI producers. CI spot-checks Windows x86_64 NSIS and Linux arm64 AppImage packages. Stable `vX.Y.Z` tags retain the five-platform signed desktop updater feed; CLI provenance and downloads are separate. Platform signing, initialization-only package inspection and real target installation/launch/update evidence retain their distinct roles.

> **Historical Go CLI is frozen.** New releases reject old `mtls-router*`, manager/setup/service assets and never overwrite old tags. Only the two explicitly named `CodeasierRouter-cli-linux-<arch>.tar.gz` Rust archives and their checksum/provenance material are admitted alongside desktop assets. See [Linux CLI](LINUX-CLI.md).

## Toolchains and lockfiles

- Go: `go.mod` requires Go `1.26.2`. Go is needed for the frozen compatibility tests (`go test ./...`, the uncached native occupant tests) and for the historical `scripts/build.sh`; the desktop build itself does not invoke Go.
- Node.js: `desktop/package.json` requires Node.js `>=22.12.0` and declares `npm@11.6.2`; use `npm ci` with `desktop/package-lock.json`.
- Rust: CI uses current stable; the locked `time` dependency requires at least Rust 1.88 even though package metadata retains its older declared floor. Use root `Cargo.lock` with `--locked` and root `target/`. Default members are GUI-independent shared crates; `cargo test --workspace --locked` includes desktop and CLI.
- Tauri: JavaScript and Rust Tauri dependencies are exact-version pinned in `desktop/package.json` and `desktop/src-tauri/Cargo.toml` and resolved by their lockfiles. Do not pass `--ignore-version-mismatches` during release builds.

Desktop packages need Tauri 2 OS/WebView and native packaging prerequisites. The headless CLI does not. Development builds generate public placeholder CA certificates only; no client key/pair is embedded and OpenSSL is not a client-build dependency. Use native target runners for installation/launch evidence.

## Go checks and builds (frozen CLI reference)

Run the repository checks from the repository root:

```bash
test -z "$(gofmt -l .)"
go test ./...
go vet ./...
make test-shell
```

Build both Go programs for local development:

```bash
go build -trimpath -o mtls-router .
go build -trimpath -o mtls-router-manager ./cmd/mtls-router-manager
```

The repository builds accept the manager-only build environment variable
`SIMPLIFY`. `scripts/build.sh` (historical CLI) and `desktop/src-tauri/build.rs`
(embedded manager) normalize it before invoking any compiler: unset, empty, or
any ASCII-case spelling of `true` becomes enabled; any ASCII-case spelling of
`false` becomes disabled. Whitespace, numbers, non-ASCII lookalikes, and every
other value fail with `invalid SIMPLIFY value` before compilation. In the Go
build the normalized value is linked only into
`github.com/codeasier/mtls-router/internal/manager/modelcatalog.Simplify`; in
the desktop it is compiled into the embedded manager as `MTLS_SIMPLIFY`. The
router never receives it. Enabled is the default and excludes valid model IDs
containing ASCII `/` from the manager catalog; disabled retains every valid ID.
This is an immutable manager build policy, not a runtime setting, configuration
preference, router option, or participant in runtime configuration precedence.

A direct manager build can explicitly disable the filter:

```bash
go build -trimpath \
  -ldflags "-X 'github.com/codeasier/mtls-router/internal/manager/modelcatalog.Simplify=False'" \
  -o mtls-router-manager ./cmd/mtls-router-manager
```

When building directly, omit this `-X` assignment to use the code default
`True`. Do not link an empty value: assigning an empty string to
`github.com/codeasier/mtls-router/internal/manager/modelcatalog.Simplify` with
`-X` overwrites the code default, and the manager exits at startup with `invalid
embedded simplify value` before protocol serving or Agent transaction recovery.

The manager accepts one optional build-time Agent model preset from
`AGENT_MODEL_PRESET_BASE64`. The value must be strict standard Base64 of a
key-free canonical version-1 model-config document containing at least one Agent
section. `scripts/build.sh` injects it only into
`github.com/codeasier/mtls-router/internal/manager/preset.Encoded` in the
historical manager binary; `desktop/src-tauri/build.rs` compiles it into the
embedded manager as `MTLS_AGENT_MODEL_PRESET_BASE64`. The router never receives
the value. Unset or empty means no preset. A malformed nonempty value makes the
Go manager fail startup and makes the desktop's embedded manager report
`MANAGER_INIT_FAILED` before serving any Agent method, without printing the
encoded or decoded content.

`mtls-router-manager` has one command, `serve`. It reads one line-delimited JSON request at a time from stdin, processes requests sequentially, writes only protocol responses to stdout, and exits cleanly on stdin EOF. Diagnostics belong on stderr or in logs. Never add API keys to manager arguments or environment variables.

Agent configuration uses management protocol v4. Release tests validate generated Claude JSON, opencode JSON, and Codex TOML/auth output through repository parser and snapshot coverage. The exact current stable Agent/schema inputs used by those tests, including source URL, revision, digest, and retrieval date, are pinned in [`internal/manager/agent/testdata/compatibility.json`](../internal/manager/agent/testdata/compatibility.json). Updating a pin requires reviewing the upstream schema, updating renderer/schema tests where necessary, and keeping English/Chinese Agent documentation aligned.

## Local placeholder router

For local router development, run:

```bash
./scripts/build.sh
```

If none of these files exists, the script generates all three placeholders:

- `secrets/client.pem`
- `secrets/client.key`
- `secrets/upstream-ca.pem`

A partial set is rejected. The generated placeholder binary is expected to fail fast until built with real upstream configuration and certificate material. Never publish placeholder binaries.

## Production metadata and credentials

The router does not read certificates at runtime. Link these router-only values into `main`:

- `main.clientCertPEM`
- `main.clientKeyPEM`
- `main.upstreamCAPEM`
- `main.upstreamURL`

Link these shared metadata variables into both the router and manager:

- `github.com/codeasier/mtls-router/internal/version.Version`
- `github.com/codeasier/mtls-router/internal/version.Commit`
- `github.com/codeasier/mtls-router/internal/version.BuildDate`
- `github.com/codeasier/mtls-router/internal/version.DeploymentID`

`internal/version.ManagementProtocolVersion` is the code-owned protocol ID and is currently `4`; it is not an `-X` linker variable. `DeploymentID` is a non-sensitive identifier for the fixed service environment. A production build must use the same non-empty, non-`dev`, non-`unknown` deployment ID and protocol ID in router, manager, and desktop. External-router reuse is intentionally disabled for default development identities.

Example router build:

```bash
go build -trimpath \
  -ldflags "-s -w \
    -X 'main.clientCertPEM=$(cat secrets/client.pem)' \
    -X 'main.clientKeyPEM=$(cat secrets/client.key)' \
    -X 'main.upstreamCAPEM=$(cat secrets/upstream-ca.pem)' \
    -X 'main.upstreamURL=https://router.example.com' \
    -X 'github.com/codeasier/mtls-router/internal/version.Version=v0.2.0' \
    -X 'github.com/codeasier/mtls-router/internal/version.Commit=$(git rev-parse --short=12 HEAD)' \
    -X 'github.com/codeasier/mtls-router/internal/version.BuildDate=$(date -u +%Y-%m-%dT%H:%M:%SZ)' \
    -X 'github.com/codeasier/mtls-router/internal/version.DeploymentID=production-service'" \
  -o mtls-router .
```

The preceding Go linker example is historical only. Its shared private key, and keys in older shared-credential desktop packages, are extractable and require legacy ingress retirement. This development branch builds desktop/CLI session clients without certificate or private-key inputs; use the metadata inputs below. Existing releases and their protected ingress remain the migration source.

## Desktop checks

Install locked Node dependencies and run the complete desktop verification from `desktop/`:

```bash
npm ci
npm run verify
```

No sidecar preparation, certificate or personal secret is needed. A fresh development checkout builds without generating placeholder trust or identity. Runtime HTTPS uses normal platform roots and hostname verification; login uses the fixed gateway. Real OAuth and native-package acceptance are separate from local checks.

The individual pinned commands are:

```bash
npm run static:check
npm run typecheck
npm test
npm run build
npm run rust:format
npm run rust:test
```

`npm run rust:test` expands to `cargo test --manifest-path src-tauri/Cargo.toml --locked`. Use `cargo build --manifest-path src-tauri/Cargo.toml --locked` for an unbundled Rust build.

## Embedded router and manager

The desktop executable contains the session router (`crates/router-core`) and the management control plane (`desktop/src-tauri/src/manager_core`). Tauri `bundle.externalBin` is empty and the shell plugin is not a dependency: the normal path never spawns a Go child process, and `desktop/scripts/verify-package.sh` fails if a package contains `mtls-router` or `mtls-router-manager`.

`desktop/src-tauri/build.rs` supplies everything the Go linker used to inject:

| Input | Source | Compiled as |
|---|---|---|
| Model/control origin | fixed `https://gateway.codeasier.top`; a supplied `UPSTREAM_URL` must match | `MTLS_UPSTREAM_URL`; runtime assembly also fixes `router_auth::ORIGIN` |
| Version, deployment ID, protocol | `VERSION` (default: crate version), `DEPLOYMENT_ID` (default `dev`), `MANAGEMENT_PROTOCOL_VERSION` (must be `4`) | `MTLS_MANAGER_VERSION`, `MTLS_DEPLOYMENT_ID`, `MTLS_MANAGEMENT_PROTOCOL_VERSION` |
| Commit and build date | `COMMIT` / `BUILD_DATE`, else `git rev-parse --short HEAD` and the current UTC time | `MTLS_ROUTER_COMMIT`, `MTLS_ROUTER_BUILD_DATE` |
| Agent model preset, catalog policy | `AGENT_MODEL_PRESET_BASE64`, `SIMPLIFY` | `MTLS_AGENT_MODEL_PRESET_BASE64`, `MTLS_SIMPLIFY` |

`scripts/client-build.rs` is shared with the CLI build. It validates protocol 4, the fixed gateway and non-default release version/deployment. Builds neither read `trust/`, `secrets/`, retired CA variables nor user identity, and generate no placeholder CA or identity. Invalid origin/protocol/release identity and invalid desktop `SIMPLIFY` fail closed. Runtime `auth/` and old `identity/` remain private and excluded from support packages. `tests/setup_client_build_test.sh` exercises both build scripts with absent and poisoned legacy inputs, plus release-identity/origin rejection; its desktop driver stubs Tauri codegen, while workspace checks compile the real build script.

`scripts/verify-client-artifact.py` checks extracted desktop contents and the sole CLI executable for retired trust/credential filenames, private-key PEM payloads and serialized native token/proof fields. It reports only fixed errors. This is an additional content check, not a substitute for controlled build inputs, signatures or native acceptance.

The manager reports its target as an OS/architecture label derived from the Rust target triple. Package verification accepts exactly the five published desktop targets; Windows arm64 is not a package target.

| Target | Rust/Tauri target triple | Manager target label |
|---|---|---|
| Windows x86_64 | `x86_64-pc-windows-msvc` | `windows/amd64` |
| macOS Intel | `x86_64-apple-darwin` | `darwin/amd64` |
| macOS Apple Silicon | `aarch64-apple-darwin` | `darwin/arm64` |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `linux/amd64` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `linux/arm64` |

At runtime the desktop constructs the embedded manager in-process, verifies that `manager.info` reports the compiled target, version, deployment ID, and protocol, and only then serves the desktop command API. The router runs on a dedicated supervisor thread with its own Tokio runtime, request and shutdown timeouts, a concurrency cap, and panic containment; a router failure degrades status without taking the control plane down. Router access logs are written to `<data-dir>/mtls-router-logs/<date>/<time>.log` and contain only method, path, status, bytes, and latency.

### Layered local desktop development

Choose the shortest loop for the change type. None of these commands bypass the manager handshake, credential isolation, preview/revision checks, or Agent transactional writes.

| Change type | Command | Notes |
| --- | --- | --- |
| React/UI only | `cd desktop && npm run dev:mock` | Vite + HMR only. Injects an in-memory `DesktopApi` through the existing `App` boundary. Never reads or writes real credentials or Agent config files. Optional scenarios: `?mockScenario=success\|protocol-error\|preview-stale\|write-fail` (or `window.__MTLS_MOCK_SCENARIO__`). Production builds cannot enable mock mode (`DEV && VITE_MOCK=true` only). |
| React UI + local 19099 | `cd desktop && npm run dev:mock:live` | Same mock shell, but the image workbench proxies catalog/chat/generation to a router already listening on `127.0.0.1:19099`. Start that router yourself. Open `http://localhost:1420/` (not `127.0.0.1:1420`; Vite binds localhost only). Vite injects a key from the desktop `credentials.json` or `WORKBENCH_API_KEY`; you can also paste one on the API key page. This path does not use the Tauri trusted channel and is stripped from production builds. |
| Rust/Tauri | `cd desktop && npm run dev:tauri:reuse` | Runs `tauri dev` with the embedded router and manager, pinning `VITE_MOCK=false` and the development identity. There is nothing to prepare first. |
| Real Agent path against disposable dirs | `cd desktop && npm run dev:agent` | Explicitly overrides `MTLS_ROUTER_DESKTOP_DATA_DIR`, `CLAUDE_CONFIG_DIR`, `OPENCODE_CONFIG`, and `CODEX_HOME` to a disposable root (or `MTLS_ROUTER_DEV_AGENT_ROOT`), then wraps reuse. Does **not** isolate the fixed router port `127.0.0.1:19099`; avoid a concurrent daily router instance. |
| Build identity, preset or policy | set the metadata inputs above, then `npm run tauri -- dev` | Changes to `scripts/client-build.rs` or declared environment inputs rerun the build; sessions stay runtime-only. |
| Installer / release layout | `make desktop-package-current` | Full package path. |

A full local launch with explicit development identity:

```bash
cd desktop
DEPLOYMENT_ID=dev VERSION=dev MANAGEMENT_PROTOCOL_VERSION=4 npm run tauri -- dev
```

For a native bundle build, set release metadata explicitly:

```bash
DEPLOYMENT_ID=production-service \
VERSION=v0.2.0 \
MANAGEMENT_PROTOCOL_VERSION=4 \
npm run tauri -- build --target aarch64-apple-darwin
```

Use the target triple for the runner from the table. `npm run tauri -- build` runs the frontend production build and Tauri bundling; `bundle.targets` is currently `all`. The intended initial deliverables are current-user Windows installers, macOS applications/DMGs, and Linux AppImages, but a package is not releasable merely because Tauri emitted it.

## Signing and notarization

The release workflow implements conditional platform signing and status verification:

- Windows packages remain unsigned when either `WINDOWS_CERTIFICATE` or `WINDOWS_CERTIFICATE_PASSWORD` is unavailable. When both are present, the workflow signs the desktop executable and NSIS installer, validates both with Authenticode, and fails if the installer contains a CLI router or manager executable.
- macOS packages remain unsigned when either `APPLE_CERTIFICATE` or `APPLE_CERTIFICATE_PASSWORD` is unavailable. When both are present, the workflow signs the application executable, application bundle, and DMG, then verifies the signatures.
- A signed macOS application is notarized and stapled only when `APPLE_ID`, `APPLE_PASSWORD`, and `APPLE_TEAM_ID` are also all present. The workflow validates Gatekeeper assessment and the stapled ticket when these steps run.
- Linux package signing is not configured.
- Every desktop target emits `signing-status-<os>-<arch>.txt`, explicitly reporting unsigned, signed, or signed-and-notarized status and why a stronger status was unavailable.
- Never infer status from a successful Tauri build, filename, CI job name, or presence of a certificate variable.

Local packages are unsigned unless a separate verified signing process signs them. CI intentionally uses `--no-sign` for package validation, while the release workflow selects signed or unsigned branches according to credential availability and records the result. Production distribution must remain blocked where organizational policy requires signing/notarization and the corresponding status file does not prove it.

### Updater signing and channel

Tauri updater signing and operating-system platform signing serve different trust boundaries and neither replaces the other:

- The Tauri updater signature proves that an online-update artifact was signed by the private key corresponding to the public key embedded in the installed application. Tauri requires this signature before installation on Windows, macOS, and Linux.
- Windows Authenticode and macOS code signing/notarization establish publisher and platform trust for downloaded and installed software. They remain required wherever distribution policy requires them, even when the Tauri updater signature is valid. Linux currently has no configured platform package signature, but its online updater artifact still requires the Tauri signature.

Online updates are produced only for an exact stable `vX.Y.Z` tag. Validation dispatches, prerelease tags, and other refs keep `createUpdaterArtifacts` disabled and do not advance the channel. Stable builds embed the endpoint `https://release.codeasier.top/latest.json`, and the `latest.json` generated for each release points every platform URL at `https://release.codeasier.top/mtls-router/<tag>/`. Release assembly publishes a five-platform `latest.json` (no Windows arm64; `notes` is that tag's bilingual changelog and `pub_date` is the changelog date at midnight UTC), each platform's updater artifact and `.sig`, and also mirrors the complete tag directory to `downloads.codeasier.top` with an atomically advanced `latest` symlink as a secondary distribution point; the updater feed and artifact downloads are served from `release.codeasier.top`. Windows and Linux reuse the final NSIS/AppImage package as the updater artifact; macOS updater downloads use a signed `CodeasierRouter-darwin-<arch>.app.tar.gz` that is mirrored but not attached to the GitHub Release (GitHub lists only the DMGs). Every updater asset, signature, and `latest.json` is covered by `SHA256SUMS`. Sidecar `*.sha256` files are producer preflight only and are not published; GitHub asset digests cover the attached files.

Generate the updater keypair once on a trusted, non-recorded operator workstation from `desktop/`. The command prompts for the password and contains no key or password value:

```bash
npm exec tauri -- signer generate -w /secure/offline/CodeasierRouter-updater.key
```

Do not pass `--password`, put the password or private key in an environment variable, enable verbose shell tracing, record the terminal, or paste generated key material into a command, log, issue, or repository file. Protect and back up the generated private-key file and its password separately; preserve the generated companion public key for configuration. Losing the private key prevents publishing updates trusted by installed applications. Rotating the public key also requires an explicit migration or manual-reinstall plan because existing applications trust the public key embedded when they were built.

In the repository's GitHub **Settings > Secrets and variables > Actions** UI, create these repository Secrets through the protected operator process, pasting values only into the secret-value fields:

- `TAURI_SIGNING_PRIVATE_KEY`: complete generated private-key contents.
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password entered at generation.
- `TAURI_UPDATER_PUBKEY`: complete generated companion public-key contents. The public key is not confidential, but this workflow deliberately sources it from the protected Secrets interface and stable release preflight requires it.

Also create repository variable `TAURI_UPDATER_PUBKEY_SHA256` with the canonical public-key fingerprint printed by `node ./scripts/updater-public-key-fingerprint.mjs /secure/offline/CodeasierRouter-updater.key.pub`. This non-secret pin makes an accidental public-key replacement fail before building. Changing it is a deliberate key-rotation event and still requires the migration plan described above.

Do not use command-line secret setters for the three Secrets: command arguments, shell interpolation, redirected ad hoc files, debug output, and captured CI logs are not approved secret transport. A stable release fails before packaging if any updater key input, the pinned fingerprint, or the HTTPS endpoint is absent or inconsistent. Each native package check also verifies the generated updater signature against the embedded public key before uploading artifacts; updater configuration is written to a private runner-temporary config and key contents must never be printed.

## Package verification

The release workflow invokes `desktop/scripts/verify-package.sh` for each of the five packages on a native matching runner; CI does the same for its Windows x86_64 and Linux arm64 spot checks. The script rejects a host/target mismatch; unpacks the NSIS, DMG, or AppImage; checks package/version identity; fails if the package contains a `mtls-router` or `mtls-router-manager` executable; checks the desktop executable's format and architecture; checks executable permissions on macOS/Linux; constructs the packaged Tauri application to initialize its registered plugins without entering the event loop; and runs the embedded manager handshake, requiring the compiled version, deployment ID, protocol, manager target, and rustc target triple from handshake stdout. Headless Linux verification runs the initialization smoke under Xvfb. The release workflow then verifies each generated `.sha256` during aggregation preflight before publication; those sidecar files are not attached to the GitHub Release.

That automated inspection does not install the package or exercise a normal GUI launch, setup hook, event loop, first-launch behavior, or updater network path. Before publication, retain the workflow inspection outputs and separate evidence from every matching target runner for the full release checklist:

1. Confirm package and executable architecture match the target.
2. Inspect package contents for exactly one desktop executable, no CLI router or manager binary, and no raw PEM/key files.
3. Confirm executable permissions on macOS/Linux and current-user installation/launch without elevation.
4. Confirm the package's `SHA256SUMS` entry matches the downloaded bytes. For GitHub assets, the release digest may be used as a second check.
5. Run `manager.info` through the desktop and request router `/version` from the running embedded router; require matching version, non-default deployment ID, and management protocol `4` across desktop, embedded manager, embedded router, and release artifact metadata. Reject every mixed protocol combination before key-bearing Agent requests.
6. Verify Windows signature status or macOS code signature, notarization, and stapling with native platform tools; explicitly record absent status.
7. Install and launch, validate first launch, second-instance activation, embedded manager failure behavior, tray/close/quit, default autostart, external reuse, legacy router migration from a `v0.4.1` desktop or CLI installation, unknown port conflict, Agent preview/write/rollback, logs, and uninstall preparation/cleanup.
8. Confirm Windows uninstall removes current-user autostart. Confirm macOS/Linux **Prepare for uninstall** removes autostart and exits before deletion.
9. Confirm uninstall does not remove or rewrite Agent files, sensitive backups, logs, or state.
10. Scan source, logs, diagnostics, package contents outside the router, and published checksums for accidental API keys or credential files.
11. On every real Windows x86_64, macOS Intel/Apple Silicon, and Linux x86_64/arm64 target, install the previous stable package in a supported writable location and update it to the candidate through a controlled real feed. Confirm the startup and manual checks, explicit confirmation, signature verification, download/install/restart, candidate desktop/manager/router versions, router ownership behavior, and recovery from a deliberately unsupported or non-writable installation location. Mock UI, package inspection, and a fresh candidate install do not satisfy this previous-to-next test.

Do not advance the stable update channel if any target lacks package inspection, signing status, successful install/launch evidence, or the previous-to-next real-platform update evidence. Workflow configuration, an uploaded artifact, a local Tauri build, mock updater behavior, and package inspection alone are not runtime evidence.

## Native port-recovery acceptance

The CI and release target runners execute `go test ./internal/manager/occupant -count=1` natively on Windows, macOS, and Linux. The Windows helper is a child of the test process under the same account and integrity level; it proves same-privilege native inspection, non-destructive terminate-access preflight, exact helper termination, and port release only. It is not cross-privilege, other-user, Service, PPL, root, restricted-procfs, systemd, or launchd proof. CI must not elevate itself or create platform services for these tests.

Retain the following manual evidence from controlled, disposable hosts before release. Record the inspection JSON with confirmation tokens redacted, the rendered action, and the final status or observation. A blocked inspection must omit both `confirmation_token` and `expires_at`; a forceable inspection must include both.

### Windows manual matrix

| Case | Controlled setup | Required evidence |
| --- | --- | --- |
| Same-account high integrity | Bind the port from a process launched elevated under the desktop user's account; run the desktop normally. | `manual_stop_required` / `insufficient_privilege`, no token or force action; stopping it from the matching high-integrity context releases the port. |
| Other user | Bind from a second local account in an interactive session. | `manual_stop_required` / `different_user`, no token, no PID-only downgrade, and no disclosed process metadata. |
| One Service | Run one disposable Windows Service whose service process owns the listener. | `manual_stop_required` / `service_managed`, `windows_service` / `system`, the exact service name, no token, and a safely quoted `sc.exe` command for manual use in Administrator PowerShell only, not `cmd.exe`. |
| Shared service host | Host two disposable Services in the exact listener process. | All service names are sorted and shown; no token or process-force action is offered, and guidance stops Services rather than the shared host PID. |
| Unreadable SID or process identity | Use an approved disposable same-session fixture that withholds the SID or complete process identity while retaining an exact unique listener PID and terminate access. | `windows_pid_only`, token and expiry present only after terminate-access preflight; a known different SID instead remains `manual_stop_required` / `different_user`. Success proves the termination request succeeded and the original listener PID disappeared from the port, not independent full-process exit. |
| SCM auto recovery | Configure delayed SCM recovery for the disposable listener Service, then terminate it from an authorized external test console. | The Service is blocked before termination; after SCM restarts it, the conflict appears again with the same Service diagnostic. Do not count this externally induced restart as app release-observation proof because the app correctly issued no force token. |
| PPL or System | Use an approved disposable protected-process fixture, or a System-owned listener, without weakening host protections. | No token or force action. Accept `insufficient_privilege` when terminate-access preflight is denied; accept `identity_unavailable` or `protected_process` when another identity/protection boundary blocks recovery. Record which boundary produced the result. |

### Linux manual matrix

| Case | Controlled setup | Required evidence |
| --- | --- | --- |
| User service | Bind from a disposable `systemd --user` `.service`. | `manual_stop_required` / `service_managed`, `systemd_user` / `user`, exact unit name, no token, and user-service stop guidance. |
| System service | Bind from a disposable system `.service`. | `manual_stop_required` / `service_managed`, `systemd_system` / `system`, exact unit name, no token, and system-service stop guidance. |
| `Restart=on-failure` | Add a delayed restart policy to the disposable unit and kill it from an authorized external console. | The unit is blocked before the kill and the conflict returns after restart with the same unit diagnostic. This external kill is not app release-observation proof because a classified unit is never forceable. |
| Root owner | Bind from an ordinary root-owned process that is not the managed router. | `manual_stop_required` / `different_user`, no token or force action. |
| Restricted procfs | Mount or configure a disposable environment so listener identity files are unreadable to the desktop user. | `unavailable` / `identity_unavailable`, no token, and no partial identity is treated as forceable. |
| Custom slice | Place a system unit below valid custom `.slice` ancestors, such as `codeasier.slice/router.slice`. | The exact `.service` is still classified as `systemd_system`; valid custom slice ancestry does not hide supervision. |
| Delegated service cgroup | Move a child below the owning `.service` cgroup while retaining valid delegated descendants. | The owning unit is still classified with the correct user/system scope; delegated children do not become ordinary forceable processes. |

### macOS manual matrix

| Case | Controlled setup | Required evidence |
| --- | --- | --- |
| Current user | Bind from an ordinary current-user process with no supervisor. | `force_terminate`, token and expiry present, verified original process identity absent and initial release, followed by `released` after sampled checks over about 10 seconds detect no reoccupation. |
| Other user | Bind from a second local account. | `manual_stop_required` / `different_user`, no token or force action, and no disclosed process metadata. |
| launchd `KeepAlive` | Bind from a disposable current-user launch agent configured for delayed restart. | The ordinary same-user process is forceable without a guessed launchd label; after verified process absence and initial release, a replacement PID seen by a sampled check produces `reoccupied` during the observation window. |

## Release workflow

`.github/workflows/release.yml` has five native desktop producers and two native headless Linux CLI producers. Validation dispatch selects desktop targets and also produces the CLI archives; origins stay fixed and validation does not advance the updater channel. Stable tags wait for all producers, verify desktop updater pairs and CLI provenance, then assemble the complete mirror set and the GitHub-facing subset. GitHub keeps the five desktop installers (macOS DMGs only), the two CLI archives/provenance bundles, status/feed and applicable updater signatures; macOS `.app.tar.gz` updater archives/signatures remain mirror-only. Producer `.sha256` sidecars are preflight inputs only; public checksums use `SHA256SUMS`, with GitHub's manifest listing attached files only. `latest.json` has only five desktop platforms. Old Go/setup/service assets and Windows arm64 desktop packages remain forbidden; historical releases are never overwritten.

Production session-client builds require non-default `VERSION`/`DEPLOYMENT_ID` and `RELEASE_BUILD=1`, with protocol 4 and the fixed gateway. Retired `CLIENT_AUTH_CA_PEM`/`UPSTREAM_CA_PEM` variables are not consumed; no client/issuing key, OAuth secret, certificate or placeholder is a client build input. Stable desktop updater publication retains `TAURI_SIGNING_PRIVATE_KEY`, its password, `TAURI_UPDATER_PUBKEY` and pinned `TAURI_UPDATER_PUBKEY_SHA256`; platform signing remains independent. Desktop-only `AGENT_MODEL_PRESET_BASE64` and `SIMPLIFY` retain their existing key-free validation and normalization. CLI signing uses `actions/attest-build-provenance`: publication verifies archive checksum/content and the Sigstore bundle against repository, Release workflow, source ref/SHA and hosted runner identity. Recovery uses the verified original tag SHA/ref, not the recovery workflow's current main SHA. Existing repository variables are not deleted by this code change; old releases/services remain independently managed.

All producers emit schema `1`, protocol `4` metadata. Normal/recovery assembly requires exactly the five desktop and two explicitly enumerated CLI producers, with no duplicates/mixed protocol. Desktop and CLI asset lanes/counts are checked independently; a CLI archive contains only its executable.

Set release inputs with `gh`:

```bash
gh variable set DEPLOYMENT_ID --repo codeasier/mtls-router --body "production-service"
gh variable set SIMPLIFY --repo codeasier/mtls-router --body "False"
```

Omit or clear the `SIMPLIFY` repository variable for the default `True` policy.
It is not a user preference and cannot be changed after the managers are built.

Set `AGENT_MODEL_PRESET_BASE64` only through the protected repository-variable
process after producing strict standard Base64 from the reviewed key-free
canonical document. Do not place API keys, URLs, provider identities, headers,
catalog responses, or arbitrary Agent settings in a preset.

Configure the optional Windows signing and Apple signing/notarization secrets only through the repository's protected secret-management process. Do not put credential values in documentation, commands that persist in shell history, or repository files.

Run a validation-only Windows amd64 build with `gh`:

```bash
gh workflow run release.yml \
  --repo codeasier/mtls-router \
  --ref main \
  -f version=0.2.0-windows-test.1 \
  -f target=windows-amd64
```

The selected target produces `CodeasierRouter-desktop-windows-amd64`, alongside the separate Linux CLI artifacts. Omit `target` for all desktop targets. No upstream override or client-secret workflow input is accepted. See [Linux CLI](LINUX-CLI.md) for archive verification and [migration](MTLS-MIGRATION.md) for actual rollout gates.

Publish the desktop release by pushing a version tag only after the required target-platform launch evidence has been reviewed:

```bash
git tag v0.2.0
git push origin v0.2.0
```
