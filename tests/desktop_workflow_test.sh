#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CI="$ROOT/.github/workflows/ci.yml"
RELEASE="$ROOT/.github/workflows/release.yml"
RELEASE_PACKAGE="$ROOT/scripts/package-release.sh"
PACKAGE="$ROOT/desktop/package.json"
LOCK="$ROOT/desktop/package-lock.json"
BUILD_RS="$ROOT/desktop/src-tauri/build.rs"
PREPARE="$ROOT/desktop/scripts/prepare-version.sh"
CREATE_DMG="$ROOT/desktop/scripts/create-macos-dmg.sh"
CREATE_MACOS_UPDATER="$ROOT/desktop/scripts/create-macos-updater.sh"
PREPARE_UPDATER="$ROOT/desktop/scripts/prepare-updater-config.sh"
CONFIG="$ROOT/desktop/src-tauri/tauri.conf.json"
HOOKS="$ROOT/desktop/src-tauri/windows/uninstall-hooks.nsh"

fail() { printf 'FAIL: %s\n' "$1" >&2; exit 1; }
contains() { grep -Fq -- "$2" "$1" || fail "$(basename "$1") missing: $2"; }

contains "$ROOT/desktop/src-tauri/Cargo.toml" 'description = "Desktop control panel for CodeasierRouter"'
contains "$ROOT/desktop/src-tauri/Cargo.toml" 'authors = ["CodeasierRouter contributors"]'
contains "$ROOT/desktop/src-tauri/tauri.conf.json" '"productName": "CodeasierRouter"'
contains "$ROOT/desktop/src-tauri/src/lib.rs" 'CodeasierRouter: removing malformed credential file'
contains "$ROOT/desktop/src-tauri/src/lib.rs" 'error while building CodeasierRouter desktop'
contains "$ROOT/crates/router-contract/src/manager_diagnostics.rs" 'CodeasierRouter manager: {}'
contains "$ROOT/desktop/src-tauri/src/manager_diagnostics.rs" 'pub use router_contract::manager_diagnostics::*;'
contains "$ROOT/Cargo.toml" 'default-members = ["crates/router-contract", "crates/router-identity", "crates/router-auth", "crates/router-core"]'
contains "$ROOT/.github/workflows/ci.yml" "- 'crates/**'"
contains "$ROOT/desktop/scripts/prepare-version.sh" '"../Cargo.lock"'
contains "$ROOT/desktop/src-tauri/src/tray.rs" 'CodeasierRouter: cannot deliver draft quit confirmation request'

node - "$PACKAGE" "$LOCK" <<'NODE' || fail 'desktop package and lockfile metadata is inconsistent'
const fs = require('node:fs');

const [packagePath, lockPath] = process.argv.slice(2);
const packageJSON = JSON.parse(fs.readFileSync(packagePath, 'utf8'));
const lockJSON = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
const expected = {
  '@emnapi/core': '1.11.2',
  '@emnapi/runtime': '1.11.2',
};

if (packageJSON.packageManager !== 'npm@11.6.2') {
  throw new Error('package.json must declare npm@11.6.2');
}
for (const [name, version] of Object.entries(expected)) {
  if (packageJSON.devDependencies?.[name] !== version) {
    throw new Error(`${name} is not an exact package.json devDependency`);
  }
  if (lockJSON.packages?.['']?.devDependencies?.[name] !== version) {
    throw new Error(`${name} is missing from root lockfile metadata`);
  }
  if (lockJSON.packages?.[`node_modules/${name}`]?.version !== version) {
    throw new Error(`${name} is missing its exact top-level lockfile record`);
  }
}
NODE

for command in 'npm run static:check' 'npm run typecheck' 'npm test' 'npm run build' \
  'cargo fmt --manifest-path desktop/src-tauri/Cargo.toml --all -- --check' \
  'cargo test --manifest-path desktop/src-tauri/Cargo.toml --locked'; do
  contains "$CI" "$command"
done

# Layered local desktop debug commands (#153).
node - "$PACKAGE" <<'NODE' || fail 'desktop package.json missing layered dev scripts'
const fs = require('node:fs');
const pkg = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const required = {
  'dev:mock': 'node ./scripts/dev-mock.mjs',
  'dev:tauri:reuse': 'node ./scripts/dev-tauri-reuse.mjs',
  'dev:agent': 'node ./scripts/dev-agent.mjs',
};
for (const [name, value] of Object.entries(required)) {
  if (pkg.scripts?.[name] !== value) {
    throw new Error(`package.json scripts.${name} must be exactly ${value}`);
  }
}
if (pkg.scripts?.tauri !== 'tauri') {
  throw new Error('package.json scripts.tauri must run Tauri directly; the router and manager are embedded');
}
if (pkg.scripts?.['sidecars:build'] !== undefined) {
  throw new Error('package.json must not expose a sidecar build; new desktop versions ship no Go sidecars');
}
NODE
[[ ! -e "$ROOT/desktop/scripts/build-sidecars.sh" ]] || fail 'desktop sidecar build script must not exist'
[[ ! -e "$ROOT/desktop/src-tauri/binaries" ]] || fail 'desktop sidecar binaries directory must not exist'
[[ ! -e "$ROOT/desktop/src-tauri/src/sidecar.rs" ]] || fail 'desktop sidecar hash validation module must not exist'
node - "$CONFIG" <<'NODE' || fail 'tauri.conf.json must not declare external binaries'
const config = require(process.argv[2]);
if (config.bundle?.externalBin !== undefined) process.exit(1);
NODE
if grep -Fq 'tauri-plugin-shell' "$ROOT/desktop/src-tauri/Cargo.toml"; then
  fail 'desktop must not depend on the shell plugin used to spawn sidecars'
fi
contains "$ROOT/desktop/scripts/dev-tauri-reuse.mjs" 'no Go sidecars'
contains "$ROOT/desktop/scripts/dev-tauri-reuse.mjs" 'VITE_MOCK: "false"'
contains "$ROOT/desktop/scripts/dev-tauri-reuse.mjs" 'shell: process.platform === "win32"'
contains "$ROOT/desktop/scripts/dev-mock.mjs" 'VITE_MOCK: "true"'
contains "$ROOT/desktop/scripts/dev-mock.mjs" 'shell: process.platform === "win32"'
contains "$ROOT/desktop/scripts/dev-agent.mjs" 'MTLS_ROUTER_DESKTOP_DATA_DIR:'
contains "$ROOT/desktop/scripts/dev-agent.mjs" 'CLAUDE_CONFIG_DIR:'
contains "$ROOT/desktop/scripts/dev-agent.mjs" 'OPENCODE_CONFIG:'
contains "$ROOT/desktop/scripts/dev-agent.mjs" 'CODEX_HOME:'
contains "$ROOT/desktop/scripts/dev-agent.mjs" 'VITE_MOCK: "false"'
contains "$ROOT/desktop/scripts/dev-agent.mjs" 'dev-tauri-reuse.mjs'
contains "$ROOT/desktop/scripts/verify-production-no-mock.mjs" '__MTLS_BROWSER_MOCK__'
contains "$ROOT/desktop/src/dev/resolveDesktopApi.ts" 'env.DEV === true && env.PROD !== true && env.VITE_MOCK === "true"'
contains "$ROOT/desktop/src/main.tsx" 'import.meta.env.DEV'
contains "$ROOT/desktop/src/main.tsx" 'import.meta.env.PROD'
contains "$ROOT/desktop/src/main.tsx" 'import.meta.env.VITE_MOCK !== "true"'
contains "$ROOT/desktop/src/main.tsx" 'await import("./dev/mockDesktopApi")'
contains "$ROOT/docs/BUILD.md" 'npm run dev:mock'
contains "$ROOT/docs/zh-CN/BUILD.md" 'npm run dev:mock'
contains "$ROOT/desktop/INDEX.md" 'npm run dev:mock'

node --input-type=module - \
  "$ROOT/desktop/scripts/dev-agent.mjs" \
  "$ROOT/desktop/scripts/dev-tauri-reuse.mjs" <<'NODE' || fail 'desktop dev isolation wrappers are unsafe'
import { rmSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [agentPath, reusePath] = process.argv.slice(2);
const { createAgentEnvironment } = await import(pathToFileURL(agentPath));
const { reuseEnvironment } = await import(pathToFileURL(reusePath));
const hostile = {
  ...process.env,
  VITE_MOCK: 'true',
  MTLS_ROUTER_DESKTOP_DATA_DIR: '/daily/desktop',
  CLAUDE_CONFIG_DIR: '/daily/claude',
  OPENCODE_CONFIG: '/daily/opencode.json',
  CODEX_HOME: '/daily/codex',
};
const isolated = createAgentEnvironment(hostile);
try {
  for (const name of [
    'MTLS_ROUTER_DESKTOP_DATA_DIR',
    'CLAUDE_CONFIG_DIR',
    'OPENCODE_CONFIG',
    'CODEX_HOME',
  ]) {
    const relative = path.relative(isolated.stateRoot, isolated.env[name]);
    if (relative.startsWith('..') || path.isAbsolute(relative)) {
      throw new Error(`${name} escaped the disposable root`);
    }
  }
  if (isolated.env.VITE_MOCK !== 'false') {
    throw new Error('dev:agent must disable browser mock mode');
  }
  if (reuseEnvironment(hostile).VITE_MOCK !== 'false') {
    throw new Error('dev:tauri:reuse must disable browser mock mode');
  }
} finally {
  if (isolated.temporary) {
    rmSync(isolated.stateRoot, { recursive: true, force: true });
  }
}

const reuseDefaults = reuseEnvironment({});
if (Object.hasOwn(reuseDefaults, 'VERSION')) {
  throw new Error('dev:tauri:reuse must let the desktop package supply the default version');
}
if (reuseEnvironment({ VERSION: '9.8.7' }).VERSION !== '9.8.7') {
  throw new Error('dev:tauri:reuse must preserve an explicit version');
}

const agentDefaults = createAgentEnvironment({});
const agentExplicit = createAgentEnvironment({ VERSION: '9.8.7' });
try {
  if (Object.hasOwn(agentDefaults.env, 'VERSION')) {
    throw new Error('dev:agent must let the desktop package supply the default version');
  }
  if (agentExplicit.env.VERSION !== '9.8.7') {
    throw new Error('dev:agent must preserve an explicit version');
  }
} finally {
  for (const agent of [agentDefaults, agentExplicit]) {
    if (agent.temporary) {
      rmSync(agent.stateRoot, { recursive: true, force: true });
    }
  }
}
NODE
contains "$CI" 'sudo apt-get install -y libappindicator3-dev librsvg2-dev libwebkit2gtk-4.1-dev xdg-utils'
contains "$RELEASE" 'sudo apt-get install -y libappindicator3-dev librsvg2-dev libwebkit2gtk-4.1-dev xdg-utils'
contains "$CI" 'npm exec tauri -- build --target ${{ matrix.target }} --bundles ${{ matrix.bundles }} --no-sign --ci'
contains "$CI" './desktop/scripts/verify-package.sh ${{ matrix.target }}'
for metadata in 'VERSION: 0.1.0' 'DEPLOYMENT_ID: dev' "MANAGEMENT_PROTOCOL_VERSION: '4'"; do
  contains "$CI" "$metadata"
done
contains "$RELEASE" "MANAGEMENT_PROTOCOL_VERSION: '4'"
contains "$RELEASE" "printf 'VERSION=%s\\n' \"\$version\" >>\"\$GITHUB_ENV\""
contains "$ROOT/desktop/scripts/verify-package.sh" '"$packaged_desktop" --verify-manager-handshake'
contains "$ROOT/desktop/src-tauri/src/main.rs" '"--verify-manager-handshake"'
contains "$ROOT/desktop/src-tauri/src/main.rs" 'verify_manager_handshake()'
contains "$ROOT/desktop/scripts/verify-package.sh" '"$packaged_desktop" --verify-app-startup'
contains "$ROOT/desktop/src-tauri/src/main.rs" '"--verify-app-startup"'
contains "$ROOT/desktop/src-tauri/src/main.rs" 'verify_app_startup()'
contains "$ROOT/scripts/client-build.rs" 'unsupported management protocol'
contains "$BUILD_RS" 'RELEASE_BUILD'
contains "$ROOT/scripts/client-build.rs" 'fixed session gateway origin is required'
contains "$ROOT/scripts/client-build.rs" 'release DEPLOYMENT_ID must be non-default'
contains "$ROOT/scripts/client-build.rs" 'release VERSION must be non-default'
contains "$BUILD_RS" 'client_build::validate'
contains "$ROOT/desktop/scripts/verify-package.sh" 'scripts/verify-client-artifact.py'
contains "$ROOT/desktop/src-tauri/src/runtime.rs" 'router_auth::ORIGIN'
contains "$ROOT/desktop/src-tauri/src/runtime.rs" 'TlsMaterials::from_session'
contains "$ROOT/desktop/src-tauri/src/runtime.rs" '.with_session_auth()'
contains "$ROOT/desktop/scripts/verify-package.sh" 'node -p "require('\''./package.json'\'').version"'
contains "$PREPARE" 'const root = process.cwd();'
contains "$ROOT/desktop/scripts/verify-package.sh" 'expected_protocol="${MANAGEMENT_PROTOCOL_VERSION:-4}"'
contains "$ROOT/desktop/scripts/verify-package.sh" 'desktop PE subsystem is not IMAGE_SUBSYSTEM_WINDOWS_GUI'
contains "$ROOT/desktop/scripts/verify-package.sh" 'package must not contain CLI artifact'
contains "$ROOT/desktop/scripts/verify-package.sh" 'for forbidden in "mtls-router$extension" "mtls-router-manager$extension"; do'
contains "$ROOT/desktop/scripts/verify-package.sh" 'embedded manager handshake mismatch'
contains "$ROOT/desktop/scripts/verify-package.sh" 'triple=$target'
contains "$ROOT/desktop/src-tauri/src/main.rs" 'env!("MTLS_TARGET_TRIPLE")'
if grep -Fq 'bytes.includes(Buffer.from(target))' "$ROOT/desktop/scripts/verify-package.sh"; then
  fail 'package verification must not byte-scan the rustc target triple'
fi
if grep -Fq 'src-tauri/binaries' "$ROOT/desktop/scripts/verify-package.sh"; then
  fail 'package verification must not read sidecar sources'
fi
for script in "$ROOT/desktop/scripts/verify-package.sh" "$PREPARE"; do
  if grep -Fq '$desktop_dir/package.json' "$script"; then
    fail "$(basename "$script") must not pass a Git Bash path to Node"
  fi
done
if grep -Fq 'DESKTOP_DIR="$desktop_dir"' "$PREPARE"; then
  fail 'prepare-version.sh must not pass a Git Bash path to Node'
fi

prepare_work="$(mktemp -d)"
trap 'rm -rf "$prepare_work"' EXIT
mkdir -p "$prepare_work/desktop/scripts" "$prepare_work/desktop/src-tauri" "$prepare_work/bin"
cp "$PREPARE" "$prepare_work/desktop/scripts/prepare-version.sh"
for file in package.json package-lock.json src-tauri/tauri.conf.json; do
  printf '%s\n' '{"version":"0.1.0","packages":{"":{"version":"0.1.0"}}}' >"$prepare_work/desktop/$file"
done
printf '%s\r\n' '[package]' 'name = "mtls-router-desktop"' 'version = "0.1.0"' >"$prepare_work/desktop/src-tauri/Cargo.toml"
printf '%s\r\n' '[[package]]' 'name = "mtls-router-desktop"' 'version = "0.1.0"' >"$prepare_work/Cargo.lock"
printf '%s\n' '#!/usr/bin/env bash' 'exit 0' >"$prepare_work/bin/npm"
chmod +x "$prepare_work/bin/npm"
PATH="$prepare_work/bin:$PATH" bash "$prepare_work/desktop/scripts/prepare-version.sh" 9.8.7 || \
  fail 'prepare-version.sh must update CRLF Cargo metadata'
node - "$prepare_work/desktop/src-tauri/Cargo.toml" "$prepare_work/Cargo.lock" <<'NODE' || \
  fail 'prepare-version.sh changed CRLF Cargo metadata incorrectly'
const fs = require('node:fs');

for (const file of process.argv.slice(2)) {
  const content = fs.readFileSync(file, 'utf8');
  if (!content.includes('version = "9.8.7"')) throw new Error(`${file} version was not updated`);
  if (!content.includes('\r\n')) throw new Error(`${file} lost CRLF line endings`);
  if (content.replace(/\r\n/g, '').includes('\n')) throw new Error(`${file} contains mixed line endings`);
}
NODE

if grep -Eq 'CLIENT_AUTH_CA_PEM|UPSTREAM_CA_PEM|CLIENT_CERT_PEM|CLIENT_KEY_PEM|ROUTER_TRUST_DIR|public.trust|placeholder_root' "$BUILD_RS" "$ROOT/cli/codeasier-router/build.rs" "$ROOT/scripts/client-build.rs" "$RELEASE"; then
  fail 'session client builds must not read or generate certificate trust/identity material'
fi
if grep -Fq 'openssl' "$BUILD_RS"; then
  fail 'build.rs must not shell out to openssl for placeholder credentials'
fi

job_block() {
  local workflow=$1
  local job=$2
  awk -v job="$job" '
    $0 == "  " job ":" { capture=1; start=NR }
    capture && NR > start && $0 ~ /^  [A-Za-z0-9_-]+:/ { exit }
    capture { print }
  ' "$workflow"
}

filter_paths() {
  local block=$1
  local filter=$2

  printf '%s\n' "$block" | awk -v filter="$filter" '
    $0 == "            " filter ":" { capture=1; next }
    capture && $0 !~ /^              / { exit }
    capture {
      line=$0
      sub(/^[[:space:]]+/, "", line)
      if (line == "" || line ~ /^#/) next
      if (line !~ /^- /) {
        print "__INVALID__ " line
        next
      }
      sub(/^- /, "", line)
      sub(/[[:space:]]+#.*$/, "", line)
      if (line ~ /^'\''.*'\''$/ || line ~ /^\".*\"$/) {
        line=substr(line, 2, length(line)-2)
      }
      print line
    }
  '
}

matrix_rows() {
  local block=$1
  shift

  printf '%s\n' "$block" | awk -v keys="$*" '
    BEGIN { key_count=split(keys, selected, " ") }
    function trim(value) {
      sub(/^[[:space:]]+/, "", value)
      sub(/[[:space:]]+$/, "", value)
      return value
    }
    function record(line,   colon,key,value) {
      colon=index(line, ":")
      if (!colon) {
        invalid="__INVALID__ " line
        return
      }
      key=trim(substr(line, 1, colon-1))
      value=trim(substr(line, colon+1))
      sub(/[[:space:]]+#.*$/, "", value)
      value=trim(value)
      if (value ~ /^'\''.*'\''$/ || value ~ /^\".*\"$/) {
        value=substr(value, 2, length(value)-2)
      }
      if (key in row) invalid="__DUPLICATE__ " key
      row[key]=value
    }
    function flush(   i,value,tuple) {
      if (!in_row) return
      if (invalid != "") {
        print invalid
      } else {
        tuple=""
        for (i=1; i<=key_count; i++) {
          value=(selected[i] in row) ? row[selected[i]] : "<missing>"
          tuple=tuple (i == 1 ? "" : "|") value
        }
        print tuple
      }
      delete row
      invalid=""
      in_row=0
    }
    $0 == "        include:" {
      if (capture) print "__INVALID__ duplicate include"
      capture=1
      next
    }
    capture && $0 ~ /^    [A-Za-z0-9_-]+:/ {
      flush()
      capture=0
      next
    }
    capture {
      line=$0
      sub(/^[[:space:]]+/, "", line)
      if (line == "" || line ~ /^#/) next
      if (line ~ /^- /) {
        flush()
        in_row=1
        sub(/^- /, "", line)
        record(line)
      } else if (in_row) {
        record(line)
      } else {
        print "__INVALID__ " line
      }
    }
    END { flush() }
  '
}

assert_exact_lines() {
  local label=$1
  local actual=$2
  local expected
  shift 2

  expected="$(printf '%s\n' "$@")"
  if [[ "$actual" != "$expected" ]]; then
    printf 'Expected %s:\n%s\nActual:\n%s\n' "$label" "$expected" "$actual" >&2
    fail "$label changed unexpectedly"
  fi
}

assert_npm_job() {
  local label=$1
  local block=$2
  local setup_line activation_line ci_line activation_block

  [[ "$(printf '%s\n' "$block" | awk '/uses: actions\/setup-node@/{n++} END{print n+0}')" -eq 1 ]] || \
    fail "$label must set up Node exactly once"
  [[ "$(printf '%s\n' "$block" | awk '/name: Use declared npm version/{n++} END{print n+0}')" -eq 1 ]] || \
    fail "$label must activate npm exactly once"
  [[ "$(printf '%s\n' "$block" | awk '/^[[:space:]]+- run: npm ci$/{n++} END{print n+0}')" -eq 1 ]] || \
    fail "$label must run npm ci exactly once"

  setup_line="$(printf '%s\n' "$block" | awk '/uses: actions\/setup-node@/{print NR; exit}')"
  activation_line="$(printf '%s\n' "$block" | awk '/name: Use declared npm version/{print NR; exit}')"
  ci_line="$(printf '%s\n' "$block" | awk '/^[[:space:]]+- run: npm ci$/{print NR; exit}')"
  [[ "$setup_line" -lt "$activation_line" && "$activation_line" -lt "$ci_line" ]] || \
    fail "$label npm activation must be after setup-node and before npm ci"

  activation_block="$(printf '%s\n' "$block" | awk '
    /- name: Use declared npm version$/ { capture=1; seen=0 }
    capture && seen && /^[[:space:]]+- name:/ { exit }
    capture { print; seen=1 }
  ')"
  [[ "$activation_block" == *'packageManager'* ]] || \
    fail "$label npm activation must derive its version from packageManager"
  [[ "$activation_block" == *'npm install --global "npm@${npm_version}"'* ]] || \
    fail "$label npm activation must install the declared version exactly"
  [[ "$activation_block" == *'test "$(npm --version)" = "$npm_version"'* ]] || \
    fail "$label npm activation must verify its exact version"

  if [[ "$label" == frontend ]]; then
    [[ "$block" == *'working-directory: desktop'* ]] || \
      fail 'frontend npm activation must run in the desktop context'
  else
    [[ "$activation_block" == *'working-directory: desktop'* ]] || \
      fail "$label npm activation must set working-directory: desktop"
  fi
}

ci_scope_block="$(job_block "$CI" scope)"
ci_go_block="$(job_block "$CI" go-shell)"
ci_frontend_block="$(job_block "$CI" frontend)"
ci_rust_block="$(job_block "$CI" rust)"
ci_package_block="$(job_block "$CI" desktop-package)"
release_prepare_block="$(job_block "$RELEASE" prepare)"
release_build_block="$(job_block "$RELEASE" build)"
release_desktop_block="$(job_block "$RELEASE" desktop)"

workflow_step() {
  local workflow=$1
  local name=$2

  awk -v name="$name" '
    $0 == "      - name: " name { capture=1; seen=0 }
    capture && seen && /^      - name:/ { exit }
    capture { print; seen=1 }
  ' "$workflow"
}

[[ -f "$CREATE_DMG" ]] || fail 'controlled macOS DMG helper is missing'
contains "$CREATE_DMG" 'set -euo pipefail'
contains "$CREATE_DMG" 'rm -rf "$dmg_dir"'
contains "$CREATE_DMG" 'mkdir -p "$dmg_dir"'
contains "$CREATE_DMG" 'CodeasierRouter_${version}.dmg'
contains "$CREATE_DMG" 'staging="$(mktemp -d "${TMPDIR:-/tmp}/mtls-router-dmg.XXXXXX")"'
contains "$CREATE_DMG" 'trap cleanup EXIT'
contains "$CREATE_DMG" 'cp -R "$app" "$staging/CodeasierRouter.app"'
contains "$CREATE_DMG" 'ln -s /Applications "$staging/Applications"'
contains "$CREATE_DMG" 'hdiutil create -volname CodeasierRouter -srcfolder "$staging" -ov -format UDZO "$dmg"'
contains "$ROOT/desktop/scripts/verify-package.sh" '[[ -L "$applications_link" ]]'
contains "$ROOT/desktop/scripts/verify-package.sh" '[[ "$(readlink "$applications_link")" == /Applications ]]'

unsigned_macos_block="$(workflow_step "$RELEASE" 'Build unsigned macOS package')"
signed_macos_block="$(workflow_step "$RELEASE" 'Create signed macOS package')"
unsigned_windows_block="$(workflow_step "$RELEASE" 'Build unsigned Windows package')"
[[ "$unsigned_windows_block" == *'npm exec tauri -- build --target ${{ matrix.target }} --bundles ${{ matrix.bundles }} --config "$env:TAURI_UPDATER_CONFIG" --no-sign --ci'* ]] || \
  fail 'unsigned Windows packaging must read the updater config from the PowerShell environment'
for block in "$unsigned_macos_block" "$signed_macos_block"; do
  [[ "$block" == *'./scripts/create-macos-dmg.sh ${{ matrix.target }} "$VERSION"'* ]] || \
    fail 'each macOS package path must use the controlled DMG helper'
done
[[ "$unsigned_macos_block" == *'npm exec tauri -- build --target ${{ matrix.target }} --bundles app --config "$TAURI_UPDATER_CONFIG" --no-sign --ci'* ]] || \
  fail 'unsigned macOS packaging must ask Tauri for an app bundle'
[[ "$unsigned_macos_block" == *'codesign --force --sign - "$app/Contents/MacOS/mtls-router-desktop"'* ]] || \
  fail 'fallback macOS packaging must ad-hoc sign the desktop executable before sealing the bundle'
[[ "$unsigned_macos_block" == *'npm exec tauri -- build --target ${{ matrix.target }} --bundles app --config "$TAURI_UPDATER_CONFIG" --no-sign --ci'*'codesign --force --sign - "$app/Contents/MacOS/mtls-router-desktop"'*'codesign --force --sign - "$app"'*'./scripts/create-macos-dmg.sh ${{ matrix.target }} "$VERSION"'*'./scripts/create-macos-updater.sh ${{ matrix.target }}'* ]] || \
  fail 'fallback macOS executable and app bundle must be signed in dependency order before DMG creation'
if [[ "$unsigned_macos_block" == *'codesign --force --deep'* ]]; then
  fail 'fallback macOS bundle signing must not recursively re-sign nested content'
fi
if grep -Fq 'src-tauri/binaries' "$RELEASE" "$CI"; then
  fail 'workflows must not reference sidecar binaries'
fi
if grep -Eq 'build-sidecars|sidecar signing|pre-sign sidecars' "$RELEASE" "$CI"; then
  fail 'workflows must not build or sign Go sidecars'
fi
if grep -q '^  build:$' "$RELEASE"; then
  fail 'release must not build CLI artifacts for new versions'
fi
if grep -Eq '(^|[[:space:]])go build|mtls-router-cli-|cli-matrix' "$RELEASE"; then
  fail 'release must not produce or collect CLI binaries'
fi
[[ "$release_desktop_block" == *"RELEASE_BUILD: '1'"* ]] || \
  fail 'release desktop build must enforce release credential and identity guards in build.rs'
[[ "$release_desktop_block" == *'test "$UPSTREAM_URL" = https://gateway.codeasier.top'* ]] || \
  fail 'release desktop build must require the fixed session gateway'
if [[ "$unsigned_macos_block" == *'--bundles dmg'* ]]; then
  fail 'unsigned macOS packaging must not ask Tauri to create a DMG'
fi
if grep -Fq 'hdiutil create' "$RELEASE"; then
  fail 'release workflow must delegate DMG creation to the controlled helper'
fi

trigger_block="$(awk '
  /^on:$/ { capture=1 }
  capture && /^permissions:$/ { exit }
  capture { print }
' "$CI")"
[[ "$trigger_block" == *'  push:'* ]] || fail 'CI must run on pushes'
[[ "$trigger_block" == *'  pull_request:'* ]] || fail 'CI must run on pull requests'
[[ "$(printf '%s\n' "$trigger_block" | grep -Fc '    branches: [main]')" -eq 2 ]] || \
  fail 'CI push and pull-request triggers must both target main'
if printf '%s\n' "$trigger_block" | grep -Eq '^[[:space:]]+paths(-ignore)?:'; then
  fail 'CI must use job conditions instead of workflow path filters'
fi

permissions_block="$(awk '
  /^permissions:$/ { capture=1; next }
  capture && /^[^[:space:]]/ { exit }
  capture {
    line=$0
    sub(/^[[:space:]]+/, "", line)
    if (line == "" || line ~ /^#/) next
    sub(/[[:space:]]+#.*$/, "", line)
    print line
  }
' "$CI")"
assert_exact_lines 'workflow permissions' "$permissions_block" 'contents: read'

scope_permissions_block="$(printf '%s\n' "$ci_scope_block" | awk '
  $0 == "    permissions:" { capture=1; next }
  capture && $0 ~ /^    [A-Za-z0-9_-]+:/ { exit }
  capture {
    line=$0
    sub(/^[[:space:]]+/, "", line)
    if (line == "" || line ~ /^#/) next
    sub(/[[:space:]]+#.*$/, "", line)
    print line
  }
')"
assert_exact_lines 'scope permissions' "$scope_permissions_block" \
  'contents: read' 'pull-requests: read'
[[ "$(awk '/^[[:space:]]+pull-requests:/{n++} END{print n+0}' "$CI")" -eq 1 ]] || \
  fail 'pull-request permission must be declared only on scope'

concurrency_block="$(awk '
  /^concurrency:$/ { capture=1; next }
  capture && /^[^[:space:]]/ { exit }
  capture {
    line=$0
    sub(/^[[:space:]]+/, "", line)
    if (line == "" || line ~ /^#/) next
    sub(/[[:space:]]+#.*$/, "", line)
    print line
  }
' "$CI")"
assert_exact_lines 'CI concurrency' "$concurrency_block" \
  'group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}' \
  'cancel-in-progress: true'

paths_filter_uses="$(printf '%s\n' "$ci_scope_block" | awk '
  /^[[:space:]]+- uses: dorny\/paths-filter@/ {
    line=$0
    sub(/^[[:space:]]+- uses: /, "", line)
    sub(/[[:space:]]+#.*$/, "", line)
    print line
  }
')"
[[ "$paths_filter_uses" == 'dorny/paths-filter@7b450fff21473bca461d4b92ce414b9d0420d706' ]] || \
  fail 'scope job must pin dorny/paths-filter to the approved v4.0.2 commit'
[[ "$(printf '%s\n' "$ci_scope_block" | awk \
  '$0 == "      - uses: dorny/paths-filter@7b450fff21473bca461d4b92ce414b9d0420d706 # v4.0.2" {n++} END {print n+0}')" -eq 1 ]] || \
  fail 'scope job paths-filter pin must retain its inline v4.0.2 comment'
[[ "$ci_scope_block" == *'id: filter'* ]] || fail 'scope job path filter must have id filter'
[[ "$ci_scope_block" == *'uses: actions/checkout@v4'* ]] || fail 'scope job must check out the repository'
[[ "$ci_scope_block" == *'run: make test-workflows'* ]] || fail 'scope job must run workflow assertions'
if printf '%s\n' "$ci_scope_block" | grep -Eq '^    if:'; then
  fail 'scope job must run for every workflow event'
fi

for output in ci go frontend rust package; do
  [[ "$ci_scope_block" == *"$output: \${{ steps.filter.outputs.$output }}"* ]] || \
    fail "scope job missing $output output"
done

assert_filter_paths() {
  local label=$1
  local block=$2
  shift 2

  assert_exact_lines "$label filter paths" "$(filter_paths "$block" "$label")" "$@"
}

assert_filter_paths ci "$ci_scope_block" \
  '.github/workflows/ci.yml' 'Makefile'
assert_filter_paths go "$ci_scope_block" \
  '*.go' 'cmd/**/*.go' 'internal/**/*.go' 'go.mod' 'go.sum' 'setup.sh' \
  'setup.ps1' 'scripts/**' 'tests/setup_*.sh' 'Dockerfile' 'systemd/**' \
  'deploy/**' 'testdata/router-mtls-v1/**' 'testdata/router-auth-v1/**'
assert_filter_paths frontend "$ci_scope_block" \
  'desktop/src/**' 'desktop/package.json' 'desktop/package-lock.json' \
  'desktop/.npmrc' 'desktop/.prettierignore' 'desktop/index.html' \
  'desktop/app-icon.svg' 'desktop/src-tauri/tauri.conf.json' \
  'desktop/src-tauri/capabilities/default.json' 'desktop/eslint.config.js' \
  'desktop/tsconfig.json' 'desktop/vite.config.ts'
assert_filter_paths rust "$ci_scope_block" \
  'Cargo.toml' 'Cargo.lock' 'crates/**' 'cli/**' 'testdata/**' 'scripts/client-build.rs' \
  'desktop/src-tauri/**' 'internal/manager/**' 'internal/routerenroll/**' 'internal/routerauth/**' 'cmd/codeasier-router-enroll/**' 'cmd/codeasier-router-auth/**' 'deploy/nginx/**' 'go.mod' 'go.sum'
assert_filter_paths package "$ci_scope_block" \
  'scripts/client-build.rs' 'scripts/verify-client-artifact.py' \
  'Cargo.toml' 'Cargo.lock' 'crates/**' 'cli/**' \
  'desktop/**'

for entry in \
  "go-shell|$ci_go_block" \
  "frontend|$ci_frontend_block" \
  "rust|$ci_rust_block" \
  "desktop-package|$ci_package_block"; do
  label="${entry%%|*}"
  block="${entry#*|}"
  [[ "$block" == *'needs: scope'* ]] || fail "$label must depend on scope"
done

[[ "$ci_go_block" == *"if: needs.scope.outputs.go == 'true' || needs.scope.outputs.ci == 'true'"* ]] || \
  fail 'go-shell condition must allow relevant PR and main push changes'
[[ "$ci_frontend_block" == *"if: github.event_name == 'pull_request' && (needs.scope.outputs.frontend == 'true' || needs.scope.outputs.ci == 'true')"* ]] || \
  fail 'frontend must be limited to relevant pull requests'
[[ "$ci_rust_block" == *"if: github.event_name == 'pull_request' && (needs.scope.outputs.rust == 'true' || needs.scope.outputs.ci == 'true')"* ]] || \
  fail 'rust must be limited to relevant pull requests'
[[ "$ci_package_block" == *"if: github.event_name == 'pull_request' && (needs.scope.outputs.package == 'true' || needs.scope.outputs.ci == 'true')"* ]] || \
  fail 'desktop-package must be limited to relevant pull requests'

if grep -Fq '  workflow-static:' "$CI"; then
  fail 'standalone workflow-static job must be folded into scope'
fi

assert_exact_lines 'Rust matrix rows (os|runner)' \
  "$(matrix_rows "$ci_rust_block" os runner)" \
  'Linux|ubuntu-24.04' \
  'macOS|macos-15' \
  'Windows|windows-2025' \
  'Windows ARM64|windows-11-arm'

native_occupant_block="$(workflow_step "$CI" 'Run native occupant tests')"
[[ "$native_occupant_block" == *'run: go test ./internal/manager/occupant -count=1'* ]] || \
  fail 'native occupant step must run the uncached occupant package tests'
if [[ "$native_occupant_block" == *'if:'* ]]; then
  fail 'native occupant tests must run on every Rust matrix runner'
fi
setup_go_line="$(printf '%s\n' "$ci_rust_block" | awk '/uses: actions\/setup-go@/{print NR; exit}')"
native_occupant_line="$(printf '%s\n' "$ci_rust_block" | awk '/name: Run native occupant tests/{print NR; exit}')"
rust_test_line="$(printf '%s\n' "$ci_rust_block" | awk '/name: Run Rust tests/{print NR; exit}')"
[[ -n "$setup_go_line" && -n "$native_occupant_line" && -n "$rust_test_line" && \
  "$setup_go_line" -lt "$native_occupant_line" && "$native_occupant_line" -lt "$rust_test_line" ]] || \
  fail 'native occupant tests must run after setup-go and before Rust tests'

assert_exact_lines 'CI package matrix rows (runner|target|bundles)' \
  "$(matrix_rows "$ci_package_block" runner target bundles)" \
  'windows-2025|x86_64-pc-windows-msvc|nsis' \
  'ubuntu-24.04-arm|aarch64-unknown-linux-gnu|appimage'

for input in \
  '      target:' \
  '        type: choice' \
  '        default: all'; do
  contains "$RELEASE" "$input"
done
if grep -Fq '      upstream_url:' "$RELEASE"; then fail 'session release must not permit origin overrides'; fi
for target in all windows-amd64 darwin-amd64 darwin-arm64 linux-amd64 linux-arm64; do
  [[ "$(grep -Fxc "          - $target" "$RELEASE")" -eq 1 ]] || \
    fail "release dispatch choices must contain $target exactly once"
done
if grep -Fq 'windows-arm64' "$RELEASE"; then
  fail 'release workflow must not build or dispatch Windows arm64 desktop packages'
fi
for row in \
  '{"name":"windows-amd64","runner":"windows-2025","target":"x86_64-pc-windows-msvc","os":"windows","arch":"amd64","bundles":"nsis"}' \
  '{"name":"darwin-amd64","runner":"macos-15-intel","target":"x86_64-apple-darwin","os":"darwin","arch":"amd64","bundles":"dmg"}' \
  '{"name":"darwin-arm64","runner":"macos-15","target":"aarch64-apple-darwin","os":"darwin","arch":"arm64","bundles":"dmg"}' \
  '{"name":"linux-amd64","runner":"ubuntu-24.04","target":"x86_64-unknown-linux-gnu","os":"linux","arch":"amd64","bundles":"appimage"}' \
  '{"name":"linux-arm64","runner":"ubuntu-24.04-arm","target":"aarch64-unknown-linux-gnu","os":"linux","arch":"arm64","bundles":"appimage"}'; do
  [[ "$release_prepare_block" == *"$row"* ]] || fail "release prepare matrix missing desktop row: $row"
done
[[ -z "$release_build_block" ]] || fail 'release must not contain a CLI build job'
[[ "$release_desktop_block" == *'needs: prepare'* ]] || fail 'release desktop build must depend on matrix preparation'
[[ "$release_desktop_block" == *'matrix: ${{ fromJSON(needs.prepare.outputs.desktop-matrix) }}'* ]] || \
  fail 'release desktop build must consume the prepared matrix'
release_native_occupant_block="$(workflow_step "$RELEASE" 'Run native occupant tests')"
[[ "$release_desktop_block" == *'name: Run native occupant tests'* ]] || \
  fail 'native occupant tests must belong to the release desktop target matrix'
[[ "$release_native_occupant_block" == *'run: go test ./internal/manager/occupant -count=1'* ]] || \
  fail 'release desktop runners must run the uncached native occupant package tests'
if [[ "$release_native_occupant_block" == *'if:'* ]]; then
  fail 'release native occupant tests must run on every selected desktop target runner'
fi
[[ "$release_prepare_block" == *'simplify: ${{ steps.simplify.outputs.simplify }}'* ]] || \
  fail 'release prepare must expose normalized SIMPLIFY'
[[ "$(grep -Fxc '      simplify: ${{ steps.simplify.outputs.simplify }}' "$RELEASE")" -eq 1 ]] || \
  fail 'release prepare output key must exactly match the simplify step output key'
[[ "$(grep -Fxc '        id: simplify' "$RELEASE")" -eq 1 ]] || \
  fail 'release simplify normalizer step must use the matching simplify id'
[[ "$(grep -Fxc '          printf '\''simplify=%s\n'\'' "$normalized" >>"$GITHUB_OUTPUT"' "$RELEASE")" -eq 1 ]] || \
  fail 'release simplify step must write the exact normalized output bridge'
[[ "$(grep -Fc 'SIMPLIFY: ${{ vars.SIMPLIFY }}' "$RELEASE")" -eq 1 ]] || \
  fail 'release must read the SIMPLIFY repository variable exactly once'
[[ "$release_prepare_block" == *'normalized="$(bash ./scripts/normalize-simplify.sh)"'* ]] || \
  fail 'release prepare must normalize SIMPLIFY through the shared helper'
normalize_line="$(printf '%s\n' "$release_prepare_block" | awk '/name: Normalize simplify setting/{print NR; exit}')"
preset_preflight_line="$(printf '%s\n' "$release_prepare_block" | awk '/name: Preflight Agent model preset/{print NR; exit}')"
[[ -n "$normalize_line" && -n "$preset_preflight_line" && "$normalize_line" -lt "$preset_preflight_line" ]] || \
  fail 'release must normalize SIMPLIFY before preset preflight'
[[ "$release_desktop_block" == *'SIMPLIFY: ${{ needs.prepare.outputs.simplify }}'* ]] || \
  fail 'release desktop build must pass prepared SIMPLIFY to the embedded manager build'
[[ "$(grep -Fc 'SIMPLIFY: ${{ needs.prepare.outputs.simplify }}' "$RELEASE")" -eq 1 ]] || \
  fail 'the desktop is the only release producer consuming prepared SIMPLIFY'
[[ "$release_prepare_block" == *'SELECTED_TARGET: ${{ github.event_name == '\''workflow_dispatch'\'' && inputs.target || '\''all'\'' }}'* ]] || \
  fail 'tag builds must force the complete target matrix'
[[ "$(grep -Fc 'UPSTREAM_URL: https://gateway.codeasier.top' "$RELEASE")" -eq 2 ]] || \
  fail 'desktop and CLI producers must use the fixed session gateway'

[[ "$(awk '/^[[:space:]]+- run: npm ci$/{n++} END{print n+0}' "$CI")" -eq 2 ]] || \
  fail 'CI must contain exactly two npm ci commands'
[[ "$(awk '/^[[:space:]]+- run: npm ci$/{n++} END{print n+0}' "$RELEASE")" -eq 1 ]] || \
  fail 'release must contain exactly one npm ci command'
assert_npm_job frontend "$ci_frontend_block"
assert_npm_job desktop-package "$ci_package_block"
assert_npm_job release-desktop "$release_desktop_block"
[[ "$ci_package_block" == *'xauth xvfb'* ]] || fail 'CI package job must install Xvfb for startup verification'
[[ "$release_desktop_block" == *'xauth xvfb'* ]] || fail 'release desktop job must install Xvfb for startup verification'

for metadata in 'VERSION: 0.1.0' 'DEPLOYMENT_ID: dev' "MANAGEMENT_PROTOCOL_VERSION: '4'"; do
  [[ "$ci_package_block" == *"$metadata"* ]] || fail "desktop-package job missing inherited $metadata"
done
if [[ "$(printf '%s' "$ci_package_block" | grep -Fc 'VERSION: 0.1.0')" -ne 1 ]]; then
  fail 'CI desktop VERSION must be defined once at package job scope'
fi

for metadata in 'DEPLOYMENT_ID: ${{ vars.DEPLOYMENT_ID }}' "MANAGEMENT_PROTOCOL_VERSION: '4'"; do
  [[ "$release_desktop_block" == *"$metadata"* ]] || fail "release desktop job missing inherited $metadata"
done
[[ "$release_desktop_block" == *"printf 'VERSION=%s\\n' \"\$version\" >>\"\$GITHUB_ENV\""* ]] || \
  fail 'release desktop version is not propagated to later build and verification steps'

pull_request_block="$(awk '/^  pull_request:/{capture=1} capture{print} /^jobs:/{exit}' "$CI")"
[[ "$pull_request_block" == *'pull_request:'* ]] || fail 'CI is not enabled for pull requests'
if grep -Eq 'softprops/action-gh-release|ssh-deploy|appleboy/ssh-action' "$CI"; then
  fail 'pull-request CI contains publishing actions'
fi

contains "$CONFIG" '"createUpdaterArtifacts": false'
node - "$CONFIG" <<'NODE' || fail 'base updater configuration must be valid when updates are disabled'
const config = require(process.argv[2]);
if (config.plugins?.updater?.pubkey !== '') process.exit(1);
if (!Array.isArray(config.plugins?.updater?.endpoints) || config.plugins.updater.endpoints.length !== 0) process.exit(1);
NODE
contains "$CONFIG" '"installMode": "currentUser"'
contains "$CONFIG" '"installerHooks": "./windows/uninstall-hooks.nsh"'
contains "$HOOKS" 'DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "mtls-router-desktop"'
contains "$HOOKS" 'DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "mtls-router-desktop"'
node - "$HOOKS" <<'NODE' || fail 'Windows uninstall cleanup must require explicit consent and retain external data'
const fs = require('fs');
const hooks = fs.readFileSync(process.argv[2], 'utf8');
const body = hooks.match(/!macro NSIS_HOOK_POSTUNINSTALL([\s\S]*?)!macroend/)?.[1];
if (!body || !/\$DeleteAppDataCheckboxState = 1\s+\$\{AndIf\} \$UpdateMode <> 1\s+SetShellVarContext current\s+RMDir \/r "\$APPDATA\\com\.codeasier\.mtls-router"\s+\$\{EndIf\}/.test(body)) process.exit(1);
const removals = hooks.split('\n').filter(line => /^\s*(?:RMDir|Delete)\s/i.test(line));
if (removals.length !== 1 || removals[0].trim() !== 'RMDir /r "$APPDATA\\com.codeasier.mtls-router"') process.exit(1);
NODE

contains "$RELEASE" 'Create signed macOS package'
contains "$RELEASE" 'Build signed Windows package'
contains "$ROOT/desktop/scripts/verify-package.sh" 'codesign --verify --deep --strict --verbose=2 "$app"'
contains "$RELEASE" 'status="ad-hoc signed (not trusted by Gatekeeper)"'
contains "$RELEASE" 'status="unsigned (credentials unavailable)"'
contains "$RELEASE" 'status="signed (notarization credentials unavailable)"'
contains "$RELEASE" 'status="signed and notarized"'
contains "$RELEASE" 'status="signed"'
contains "$RELEASE" 'status="unsigned (credentials unavailable)"'
contains "$RELEASE" 'needs: [prepare, desktop, cli]'
contains "$RELEASE" './scripts/package-release.sh'
contains "$RELEASE_PACKAGE" '(cd desktop-packages && sha256sum -c CodeasierRouter-*.sha256)'

if grep -Eqi 'dmg.*(uninstall hook|delete hook)|appimage.*(uninstall hook|delete hook)' "$RELEASE" "$CONFIG"; then
  fail 'DMG/AppImage configuration claims an unavailable uninstall hook'
fi
[[ -x "$PREPARE_UPDATER" && -x "$CREATE_MACOS_UPDATER" ]] || fail 'release updater helpers must be executable'
disabled_updater_config="$prepare_work/updater-disabled.json"
ONLINE_UPDATE=false bash "$PREPARE_UPDATER" "$disabled_updater_config"
node - "$disabled_updater_config" <<'NODE' || fail 'disabled updater overlay must only disable artifacts'
const config = require(process.argv[2]);
if (config.bundle?.createUpdaterArtifacts !== false || config.plugins !== undefined) process.exit(1);
NODE
fixture_updater_key='fixture updater public key'
fixture_updater_fingerprint="$(node -e 'const crypto=require("node:crypto"); process.stdout.write(crypto.createHash("sha256").update(process.argv[1]).digest("hex"))' "$fixture_updater_key")"
stable_updater_config="$prepare_work/updater-stable.json"
ONLINE_UPDATE=true GITHUB_REF=refs/tags/v1.2.3 \
  TAURI_UPDATER_PUBKEY="$fixture_updater_key" \
  TAURI_UPDATER_PUBKEY_SHA256="$fixture_updater_fingerprint" \
  TAURI_SIGNING_PRIVATE_KEY=fixture TAURI_SIGNING_PRIVATE_KEY_PASSWORD=fixture \
  UPDATER_ENDPOINT=https://updates.example.test/latest.json \
  bash "$PREPARE_UPDATER" "$stable_updater_config"
node - "$stable_updater_config" "$fixture_updater_key" <<'NODE' || fail 'stable updater overlay must retain its key and HTTPS endpoint'
const config = require(process.argv[2]);
if (config.bundle?.createUpdaterArtifacts !== true) process.exit(1);
if (config.plugins?.updater?.pubkey !== process.argv[3]) process.exit(1);
if (JSON.stringify(config.plugins?.updater?.endpoints) !== JSON.stringify(['https://updates.example.test/latest.json'])) process.exit(1);
NODE
validation_updater_config="$prepare_work/updater-validation.json"
ONLINE_UPDATE=true GITHUB_REF=refs/heads/feat/app-auth VALIDATION_ONLINE_UPDATE=true \
  TAURI_UPDATER_PUBKEY="$fixture_updater_key" \
  TAURI_UPDATER_PUBKEY_SHA256="$fixture_updater_fingerprint" \
  TAURI_SIGNING_PRIVATE_KEY=fixture TAURI_SIGNING_PRIVATE_KEY_PASSWORD=fixture \
  UPDATER_ENDPOINT=https://updates.example.test/latest.json \
  bash "$PREPARE_UPDATER" "$validation_updater_config"
node - "$validation_updater_config" <<'NODE' || fail 'validation updater overlay must enable artifacts'
const config = require(process.argv[2]);
if (config.bundle?.createUpdaterArtifacts !== true) process.exit(1);
NODE
if ONLINE_UPDATE=true GITHUB_REF=refs/heads/feat/app-auth \
  TAURI_UPDATER_PUBKEY="$fixture_updater_key" \
  TAURI_UPDATER_PUBKEY_SHA256="$fixture_updater_fingerprint" \
  TAURI_SIGNING_PRIVATE_KEY=fixture TAURI_SIGNING_PRIVATE_KEY_PASSWORD=fixture \
  UPDATER_ENDPOINT=https://updates.example.test/latest.json \
  bash "$PREPARE_UPDATER" "$prepare_work/updater-rejected.json" 2>"$prepare_work/updater-rejected.log"; then
  fail 'non-tag online update must fail without the validation opt-in'
fi
grep -Fq 'online updates require a stable vX.Y.Z tag' "$prepare_work/updater-rejected.log" ||
  fail 'non-tag rejection failed for an unrelated reason'
contains "$RELEASE" 'VALIDATION_ONLINE_UPDATE'
contains "$RELEASE" "if: startsWith(github.ref, 'refs/tags/')"
contains "$PREPARE_UPDATER" 'createUpdaterArtifacts: process.env.ENABLED === "true"'
contains "$PREPARE_UPDATER" 'TAURI_UPDATER_PUBKEY'
contains "$PREPARE_UPDATER" 'TAURI_UPDATER_PUBKEY_SHA256'
contains "$PREPARE_UPDATER" 'does not match the pinned fingerprint'
contains "$PREPARE_UPDATER" '^refs/tags/v[0-9]+\.[0-9]+\.[0-9]+$'
contains "$CREATE_MACOS_UPDATER" 'npm exec tauri -- signer sign "$archive"'
contains "$ROOT/desktop/scripts/verify-package.sh" 'CodeasierRouter-$os-$arch.app.tar.gz'
contains "$ROOT/desktop/scripts/verify-package.sh" '--example verify_updater_signature'
for secret in TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD TAURI_UPDATER_PUBKEY; do
  contains "$RELEASE" "$secret: "'${{ secrets.'"$secret"' }}'
done
contains "$RELEASE" 'UPDATER_ENDPOINT: https://release.codeasier.top/latest.json'
contains "$RELEASE" 'prerelease: ${{ needs.prepare.outputs.online-update != '\''true'\'' }}'
contains "$RELEASE" 'make_latest: ${{ needs.prepare.outputs.online-update == '\''true'\'' }}'
contains "$RELEASE" 'TAURI_UPDATER_PUBKEY_SHA256: ${{ vars.TAURI_UPDATER_PUBKEY_SHA256 }}'
contains "$RELEASE" 'npm exec tauri -- signer sign "$package"'
contains "$RELEASE" 'if: needs.prepare.outputs.online-update == '\''true'\'''
contains "$RELEASE_PACKAGE" '"linux-x86_64": "CodeasierRouter-linux-amd64.AppImage"'
contains "$RELEASE_PACKAGE" '"linux-aarch64": "CodeasierRouter-linux-arm64.AppImage"'
contains "$RELEASE_PACKAGE" '"windows-x86_64": "CodeasierRouter-windows-amd64.exe"'
contains "$RELEASE_PACKAGE" '"darwin-x86_64": "CodeasierRouter-darwin-amd64.app.tar.gz"'
contains "$RELEASE_PACKAGE" '"darwin-aarch64": "CodeasierRouter-darwin-arm64.app.tar.gz"'
contains "$RELEASE_PACKAGE" '(release / "latest.json").write_text'
if grep -Eq 'BEGIN (OPENSSH |RSA |EC )?PRIVATE KEY|untrusted comment: minisign public key' "$RELEASE" "$PREPARE_UPDATER" "$CREATE_MACOS_UPDATER"; then
  fail 'updater implementation contains embedded key material'
fi

printf 'PASS: desktop CI and release workflow configuration\n'
