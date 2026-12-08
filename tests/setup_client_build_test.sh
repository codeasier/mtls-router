#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { printf 'FAIL: %s\n' "$1" >&2; exit 1; }

mkdir -p "$work/scripts" "$work/cli/codeasier-router" "$work/desktop/src-tauri"
cp "$ROOT/scripts/client-build.rs" "$work/scripts/"
cp "$ROOT/cli/codeasier-router/build.rs" "$work/cli/codeasier-router/"
# Exercise the desktop build policy without packaging or invoking Tauri codegen.
python3 - "$ROOT/desktop/src-tauri/build.rs" "$work/desktop/src-tauri/build.rs" <<'PY'
import sys
from pathlib import Path
Path(sys.argv[2]).write_text(Path(sys.argv[1]).read_text() + '\nmod tauri_build { pub fn build() {} }\n')
PY
rustc --edition=2021 --test "$work/scripts/client-build.rs" -o "$work/policy-test"
"$work/policy-test"
for lane in cli/codeasier-router desktop/src-tauri; do
  CARGO_PKG_VERSION=0.1.0 rustc --edition=2021 "$work/$lane/build.rs" -o "$work/build-driver"
  base=(env -u CLIENT_AUTH_CA_PEM -u UPSTREAM_CA_PEM CARGO_MANIFEST_DIR="$work/$lane" TARGET=x86_64-unknown-linux-gnu
    OUT_DIR="$work/no-generated-trust" RELEASE_BUILD=1 VERSION=1.2.3
    DEPLOYMENT_ID=fixture-deployment MANAGEMENT_PROTOCOL_VERSION=4
    UPSTREAM_URL=https://gateway.codeasier.top SIMPLIFY=true AGENT_MODEL_PRESET_BASE64=)
  output="$("${base[@]}" "$work/build-driver" 2>&1)" || fail "certificate-free $lane build policy failed"
  # Poison old inputs and paths: the new builds must not inspect or embed them.
  mkdir -p "$work/trust/client-auth-ca.pem" "$work/trust/upstream-ca.pem" "$work/secrets"
  output+="$("${base[@]}" CLIENT_AUTH_CA_PEM=retired-ca-canary UPSTREAM_CA_PEM=retired-root-canary CLIENT_KEY_PEM=retired-key-canary "$work/build-driver" 2>&1)" || fail "retired inputs affected $lane"
  [[ "$output" != *canary* && "$output" != *ROUTER_TRUST_DIR* ]] || fail "legacy material escaped $lane build policy"
  [[ ! -e "$work/no-generated-trust" ]] || fail 'build policy generated trust material'
  for override in VERSION=dev DEPLOYMENT_ID=unknown MANAGEMENT_PROTOCOL_VERSION=3 UPSTREAM_URL=https://relay.codeasier.top; do
    if "${base[@]}" "$override" "$work/build-driver" >"$work/rejected" 2>&1; then
      fail "$lane accepted invalid release identity/origin"
    fi
  done
done

python3 - "$ROOT/scripts/verify-client-artifact.py" "$work" <<'PY'
import json, subprocess, sys
from pathlib import Path
scanner, root = Path(sys.argv[1]), Path(sys.argv[2]) / 'artifact'
root.mkdir()
binary = root / 'codeasier-router'
def check(allowed):
    result = subprocess.run([sys.executable, str(scanner), str(root)], capture_output=True)
    assert (result.returncode == 0) == allowed, result.stderr
    assert b'CANARY' not in result.stdout + result.stderr
binary.write_bytes(b'normal native program; literal -----BEGIN PRIVATE KEY----- parser')
check(True)
for payload in [b'-----BEGIN PRIVATE KEY-----\n' + b'A' * 64 + b'\n-----END PRIVATE KEY-----',
                b'-----BEGIN RSA PRIVATE KEY-----\n' + b'A' * 64,
                json.dumps({'refresh_token':'A' * 43}).encode()]:
    binary.write_bytes(payload)
    check(False)
binary.write_bytes(b'normal program')
for relative in ['client-auth-ca.pem', 'upstream-ca.pem', 'auth/state.json', 'identity/state.json', 'secrets/CANARY']:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text('CANARY')
    check(False)
    path.unlink()
    if path.parent != root:
        path.parent.rmdir()
check(True)
# Bundled ELF shared objects may embed upstream test keys (GnuTLS does);
# only their name-based rules apply. Client executables stay fully scanned.
elf = b'\x7fELF' + b'\x00' * 12 + (3).to_bytes(2, 'little') + b'\x00' * 64
key_block = b'-----BEGIN PRIVATE KEY-----\n' + b'A' * 64 + b'\n-----END PRIVATE KEY-----\n'
shared = root / 'libgnutls.so.30'
shared.write_bytes(elf + key_block)
check(True)
shared.unlink()
binary.write_bytes(elf + key_block)
check(False)
binary.write_bytes(b'normal program')
# Diagnostic report mode lists relative paths only and still fails.
(root / 'secrets').mkdir()
(root / 'secrets' / 'CANARY').write_text('CANARY')
report = subprocess.run([sys.executable, str(scanner), '--report-paths', str(root)], capture_output=True)
assert report.returncode != 0, report.stderr
assert b'client artifact contains private runtime state: secrets' in report.stdout, report.stdout
assert str(root).encode() not in report.stdout, report.stdout
(root / 'secrets' / 'CANARY').unlink()
(root / 'secrets').rmdir()
clean = subprocess.run([sys.executable, str(scanner), '--report-paths', str(root)], capture_output=True)
assert clean.returncode == 0 and clean.stdout == b'', clean
PY
printf 'PASS: certificate-free client build policy and artifact rejection\n'
