#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORKFLOW="$ROOT/.github/workflows/release.yml"
RECOVERY="$ROOT/.github/workflows/recover-release.yml"
PACKAGE_SCRIPT="$ROOT/scripts/package-release.sh"
PROTOCOL_CHECK="$ROOT/scripts/check-release-protocol.sh"
COMPATIBILITY="$ROOT/internal/manager/agent/testdata/compatibility.json"

fail() { printf 'FAIL: %s\n' "$1" >&2; exit 1; }
contains() { grep -Fq -- "$1" "$WORKFLOW" || grep -Fq -- "$1" "$PACKAGE_SCRIPT" || fail "release implementation missing: $1"; }
package_contains() { grep -Fq -- "$1" "$PACKAGE_SCRIPT" || fail "package script missing: $1"; }

[[ "$(grep -c '^  release:$' "$WORKFLOW")" -eq 1 ]] || fail "expected one aggregation/release job"
[[ "$(grep -c 'softprops/action-gh-release@' "$WORKFLOW")" -eq 1 ]] || fail "release must be published once"
[[ "$(grep -c 'easingthemes/ssh-deploy@' "$WORKFLOW")" -eq 1 ]] || fail "staged outputs must be mirrored once"
contains 'needs: [prepare, desktop, cli]'
contains 'actions/download-artifact@v4'
contains 'merge-multiple: true'
# Historical Go lifecycle artifacts remain frozen; only the exact Rust CLI lane
# is admitted alongside the five desktop targets.
for forbidden in 'needs: [prepare, build, desktop]' 'pattern: mtls-router-cli-*' './cmd/mtls-router-manager' \
  'cli-matrix'; do
  if grep -Fq -- "$forbidden" "$WORKFLOW" "$RECOVERY"; then
    fail "new releases must not build or publish CLI artifacts: $forbidden"
  fi
done
if grep -Eq '(^|[[:space:]])go build' "$WORKFLOW" "$RECOVERY"; then fail 'frozen Go CLI must not be rebuilt'; fi
for forbidden in 'cp setup.sh stage/' 'cp setup.ps1 stage/' 'packages/$package.tar.gz' 'packages/$package.zip' 'cp binaries/'; do
  if grep -Fq -- "$forbidden" "$PACKAGE_SCRIPT"; then
    fail "package script must not stage CLI lifecycle artifacts: $forbidden"
  fi
done
package_contains 'allowed_asset()'
package_contains 'forbidden_asset()'
package_contains 'mtls-router*|setup.sh|setup.ps1|*.zip|*.tar.gz|*.service|Dockerfile|*.nsh) return 0 ;;'
package_contains 'CLI lifecycle artifact must not be published'
package_contains 'artifact is not on the release allowlist'
package_contains 'unexpected release file'
package_contains 'test "$(find release -maxdepth 1 -type f -name '\''mtls-router*'\'' | wc -l)" -eq 0'
contains 'test "$UPSTREAM_URL" = https://gateway.codeasier.top'
contains "RELEASE_BUILD: '1'"
contains 'files: github-release/*'
contains 'SOURCE: release/'
contains 'TARGET: /home/codeasier/downloads/${{ github.event.repository.name }}/${{ github.ref_name }}/'
contains 'ARGS: -avz --delete'
package_contains 'expected_desktop_assets=5'
package_contains 'if [[ "$online_update" == true ]]; then expected_desktop_assets=12; fi'
package_contains 'test "$(find release -maxdepth 1 -type f -name '\''signing-status-*'\'' | wc -l)" -eq 5'
package_contains 'expected_release_files=15'
package_contains 'expected_release_files=23'
package_contains 'expected_github_files=15'
package_contains 'expected_github_files=19'
package_contains 'expected_github_checksums=9'
package_contains 'expected_github_checksums=13'
package_contains $'awk \'!/\\.app\\.tar\\.gz/\' release/SHA256SUMS >github-release/SHA256SUMS'
package_contains 'Windows arm64 artifacts are not published'
contains './scripts/package-release.sh'
package_contains './scripts/check-release-protocol.sh protocol-metadata'
[[ -x "$PROTOCOL_CHECK" ]] || fail 'release protocol preflight is missing or not executable'
grep -Fq '"cli-linux-amd64","cli-linux-arm64"' "$PROTOCOL_CHECK" || fail 'release protocol preflight must enumerate only the two new CLI producers'
[[ "$(grep -Fc 'release-metadata-' "$WORKFLOW")" -ge 2 ]] || fail 'release producers/aggregation do not carry protocol metadata'
grep -Fq 'mv desktop-packages/release-metadata-*.json protocol-metadata/' "$RECOVERY" || fail 'recovery release does not collect desktop protocol metadata'
grep -Fq 'mv desktop-packages/release-metadata-*.json protocol-metadata/' "$WORKFLOW" || fail 'release does not collect desktop protocol metadata'
[[ "$(grep -Fc 'mtls-router-desktop.exe' "$WORKFLOW")" -ge 1 ]] || fail 'signed Windows validation must inspect the desktop executable'
grep -Fq 'signed package must not contain CLI artifact' "$WORKFLOW" || fail 'signed Windows validation must reject packaged CLI binaries'

jq -e '
  .manifest_version == 1 and .retrieved == "2026-07-18" and
  ([.claude_code, .opencode, .codex] | all(
    (.tested_version | type == "string" and length > 0) and
    (.source | startswith("https://")) and
    (.revision | type == "string" and length > 0) and
    (.sha256 | test("^[0-9a-f]{64}$")) and
    (.integrity | startswith("sha512-"))
  )) and
  (.opencode.schema_source | startswith("https://")) and
  (.opencode.schema_revision | length > 0) and
  (.opencode.schema_sha256 | test("^[0-9a-f]{64}$")) and
  (.codex.config_revision | test("^[0-9a-f]{40}$")) and
  (.codex.config_source_archive_sha256 | test("^[0-9a-f]{64}$"))
' "$COMPATIBILITY" >/dev/null || fail 'Agent compatibility manifest pins are incomplete'

protocol_tmp="$(mktemp -d)"
trap 'rm -rf "$protocol_tmp"' EXIT
mkdir -p "$protocol_tmp/bin"
cat >"$protocol_tmp/bin/gh" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${FAKE_GH_ATTEST_FAILURE:-0}" == 1 ]]; then exit 1; fi
[[ "$1" == attestation && "$2" == verify ]]
archive=$3; shift 3
bundle=''
repo_ok=0; workflow_ok=0; digest_ok=0; ref_ok=0; runner_ok=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --repo) [[ "$2" == codeasier/mtls-router ]]; repo_ok=1; shift 2 ;;
    --signer-workflow) [[ "$2" == codeasier/mtls-router/.github/workflows/release.yml ]]; workflow_ok=1; shift 2 ;;
    --source-digest) [[ "$2" == 1111111111111111111111111111111111111111 ]]; digest_ok=1; shift 2 ;;
    --source-ref) [[ "$2" == refs/tags/v1.2.3* ]]; ref_ok=1; shift 2 ;;
    --bundle) bundle=$2; shift 2 ;;
    --deny-self-hosted-runners) runner_ok=1; shift ;;
    *) exit 1 ;;
  esac
done
[[ "$repo_ok$workflow_ok$digest_ok$ref_ok$runner_ok" == 11111 ]]
python3 - "$archive" "$bundle" <<'PY'
import hashlib,json,sys
from pathlib import Path
artifact,bundle=map(Path,sys.argv[1:])
value=json.loads(bundle.read_text())
assert value["synthetic"] is True
assert value["sha256"] == hashlib.sha256(artifact.read_bytes()).hexdigest()
PY
SH
chmod +x "$protocol_tmp/bin/gh"
export PATH="$protocol_tmp/bin:$PATH"
export GITHUB_REPOSITORY=codeasier/mtls-router
export CLI_SOURCE_SHA=1111111111111111111111111111111111111111
# CI exports GITHUB_REF=refs/heads/main; package-release.sh would use it as the
# CLI source ref. These fixtures emulate tag builds, and the gh stub only
# accepts refs/tags/v1.2.3*, so let RELEASE_TAG pick the ref.
unset GITHUB_REF
for os_arch in linux-amd64 linux-arm64 darwin-amd64 darwin-arm64 windows-amd64; do
  printf '{"schema_version":1,"producer":"desktop-%s","management_protocol_version":"4"}\n' "$os_arch" >"$protocol_tmp/release-metadata-desktop-$os_arch.json"
done
for arch in amd64 arm64; do
  printf '{"schema_version":1,"producer":"cli-linux-%s","management_protocol_version":"4"}\n' "$arch" >"$protocol_tmp/release-metadata-cli-linux-$arch.json"
done
"$PROTOCOL_CHECK" "$protocol_tmp" || fail 'matching desktop protocol-v4 metadata was rejected'
jq '.management_protocol_version = "3"' "$protocol_tmp/release-metadata-desktop-linux-amd64.json" >"$protocol_tmp/deliberate-protocol-v3-mismatch.json"
mv "$protocol_tmp/deliberate-protocol-v3-mismatch.json" "$protocol_tmp/release-metadata-desktop-linux-amd64.json"
if "$PROTOCOL_CHECK" "$protocol_tmp" >/dev/null 2>&1; then
  fail 'deliberate mixed protocol-v3/v4 release metadata was accepted'
fi
printf '{"schema_version":1,"producer":"desktop-linux-amd64","management_protocol_version":"4"}\n' >"$protocol_tmp/release-metadata-desktop-linux-amd64.json"
printf '{"schema_version":1,"producer":"cli-windows-amd64","management_protocol_version":"4"}\n' >"$protocol_tmp/release-metadata-cli-linux-amd64.json"
if "$PROTOCOL_CHECK" "$protocol_tmp" >/dev/null 2>&1; then
  fail 'unapproved CLI producer metadata was accepted'
fi
printf '{"schema_version":1,"producer":"cli-linux-amd64","management_protocol_version":"4"}\n' >"$protocol_tmp/release-metadata-cli-linux-amd64.json"

package_tmp="$protocol_tmp/package-fixture"
mkdir -p "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata"
cp "$PACKAGE_SCRIPT" "$PROTOCOL_CHECK" "$ROOT/scripts/extract-release-notes.py" "$ROOT/scripts/verify-client-artifact.py" "$package_tmp/scripts/"
mkdir -p "$package_tmp/docs/zh-CN"
cat >"$package_tmp/docs/CHANGELOG.md" <<'EOF'
## v1.2.3 - 2026-01-02

English fixture note.

### Added

- Show the changelog before install.
EOF
cat >"$package_tmp/docs/zh-CN/CHANGELOG.md" <<'EOF'
## v1.2.3 - 2026-01-02

中文夹具说明。

### 新增

- 安装前展示更新日志。
EOF
for os_arch in linux-amd64 linux-arm64 darwin-amd64 darwin-arm64 windows-amd64; do
  printf '{"schema_version":1,"producer":"desktop-%s","management_protocol_version":"4"}\n' "$os_arch" >"$package_tmp/protocol-metadata/release-metadata-desktop-$os_arch.json"
done
for arch in amd64 arm64; do
  printf '{"schema_version":1,"producer":"cli-linux-%s","management_protocol_version":"4"}\n' "$arch" >"$package_tmp/protocol-metadata/release-metadata-cli-linux-$arch.json"
  mkdir -p "$protocol_tmp/cli-stage-$arch"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$protocol_tmp/cli-stage-$arch/codeasier-router"
  chmod +x "$protocol_tmp/cli-stage-$arch/codeasier-router"
  archive="CodeasierRouter-cli-linux-$arch.tar.gz"
  COPYFILE_DISABLE=1 tar -C "$protocol_tmp/cli-stage-$arch" -czf "$package_tmp/cli-packages/$archive" codeasier-router
  (cd "$package_tmp/cli-packages" && sha256sum "$archive" >"CodeasierRouter-cli-linux-$arch.sha256")
  printf '{"synthetic":true,"sha256":"%s"}\n' "$(sha256sum "$package_tmp/cli-packages/$archive" | cut -d' ' -f1)" >"$package_tmp/cli-packages/$archive.sigstore.json"
done
for os_arch in linux-amd64 linux-arm64 windows-amd64 darwin-amd64 darwin-arm64; do
  os=${os_arch%-*}
  arch=${os_arch#*-}
  case "$os" in darwin) suffix=dmg ;; linux) suffix=AppImage ;; windows) suffix=exe ;; esac
  package="CodeasierRouter-$os-$arch.$suffix"
  printf 'desktop package %s\n' "$os_arch" >"$package_tmp/desktop-packages/$package"
  (cd "$package_tmp/desktop-packages" && sha256sum "$package" >"CodeasierRouter-$os-$arch.sha256")
  printf 'signed\n' >"$package_tmp/desktop-packages/signing-status-$os-$arch.txt"
  if [[ "$os" == darwin ]]; then
    updater="CodeasierRouter-$os-$arch.app.tar.gz"
    printf 'desktop updater %s\n' "$os_arch" >"$package_tmp/desktop-packages/$updater"
  else
    updater="$package"
  fi
  printf 'trusted updater signature %s\n' "$os_arch" >"$package_tmp/desktop-packages/$updater.sig"
done
(cd "$package_tmp" && RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 SOURCE_DATE_EPOCH=0 ./scripts/package-release.sh) || \
  fail 'stable updater release fixture failed to package'
[[ "$(find "$package_tmp/release" -maxdepth 1 -type f | wc -l | tr -d ' ')" -eq 23 ]] || \
  fail 'stable updater release fixture has the wrong exact asset count'
[[ "$(find "$package_tmp/github-release" -maxdepth 1 -type f | wc -l | tr -d ' ')" -eq 19 ]] || \
  fail 'stable GitHub subset has the wrong exact asset count'
[[ "$(find "$package_tmp/release" -maxdepth 1 -type f -name 'CodeasierRouter-*.sha256' | wc -l | tr -d ' ')" -eq 0 ]] || \
  fail 'stable release fixture published sidecar checksum files'
[[ "$(find "$package_tmp/github-release" -maxdepth 1 -type f -name 'CodeasierRouter-darwin-*.app.tar.gz' | wc -l | tr -d ' ')" -eq 0 ]] || \
  fail 'GitHub subset published a macOS updater archive'
[[ "$(find "$package_tmp/release" -maxdepth 1 -type f -name 'CodeasierRouter-darwin-*.app.tar.gz' | wc -l | tr -d ' ')" -eq 2 ]] || \
  fail 'mirror set is missing macOS updater archives'
[[ "$(find "$package_tmp/release" -maxdepth 1 -type f -name 'mtls-router*' | wc -l | tr -d ' ')" -eq 0 ]] || \
  fail 'stable release fixture published a CLI artifact'
[[ ! -e "$package_tmp/release/setup.sh" && ! -e "$package_tmp/release/setup.ps1" ]] || \
  fail 'stable release fixture published setup scripts'
jq -e '
  .version == "1.2.3" and
  .pub_date == "2026-01-02T00:00:00Z" and
  (.notes | startswith("简体中文\n") and contains("中文夹具说明") and contains("\nEnglish\n") and contains("English fixture note")) and
  (.notes | contains("Older release") | not) and
  (.platforms | length) == 5 and
  (.platforms | has("windows-aarch64") | not) and
  .platforms["darwin-aarch64"].url == "https://release.codeasier.top/mtls-router/v1.2.3/CodeasierRouter-darwin-arm64.app.tar.gz" and
  .platforms["linux-x86_64"].url == "https://release.codeasier.top/mtls-router/v1.2.3/CodeasierRouter-linux-amd64.AppImage" and
  .platforms["windows-x86_64"].url == "https://release.codeasier.top/mtls-router/v1.2.3/CodeasierRouter-windows-amd64.exe"
' "$package_tmp/release/latest.json" >/dev/null || fail 'stable updater latest.json is invalid'
python3 "$ROOT/scripts/extract-release-notes.py" 0.5.3 \
  "$ROOT/docs/CHANGELOG.md" "$ROOT/docs/zh-CN/CHANGELOG.md" | jq -e '
  .pub_date == "2026-09-10T00:00:00Z" and
  (.notes | contains("回环端口") and contains("loopback") and (contains("Chat images workbench") | not))
' >/dev/null || fail 'v0.5.3 changelog did not become updater notes'
missing_notes="$protocol_tmp/missing-notes"
mkdir -p "$missing_notes"
cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$package_tmp/docs" "$missing_notes/"
rm "$missing_notes/docs/zh-CN/CHANGELOG.md"
if (cd "$missing_notes" && RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 SOURCE_DATE_EPOCH=0 ./scripts/package-release.sh >/dev/null 2>&1); then
  fail 'stable release without the Chinese changelog was accepted'
fi
(cd "$package_tmp/release" && sha256sum -c SHA256SUMS >/dev/null) || fail 'stable updater release checksums are invalid'
(cd "$package_tmp/github-release" && sha256sum -c SHA256SUMS >/dev/null) || \
  fail 'stable GitHub SHA256SUMS does not match attached files'
[[ "$(awk '$1 ~ /^[0-9a-f]{64}$/ { print $2 }' "$package_tmp/release/SHA256SUMS" | sort -u | wc -l | tr -d ' ')" -eq 17 ]] || \
  fail 'stable mirror SHA256SUMS has the wrong entry count'
[[ "$(awk '$1 ~ /^[0-9a-f]{64}$/ { print $2 }' "$package_tmp/github-release/SHA256SUMS" | sort -u | wc -l | tr -d ' ')" -eq 13 ]] || \
  fail 'stable GitHub SHA256SUMS has the wrong entry count'
! grep -q '\.app\.tar\.gz' "$package_tmp/github-release/SHA256SUMS" || \
  fail 'GitHub SHA256SUMS lists a mirror-only macOS updater file'
mirror_linux_hash="$(awk '$2 == "CodeasierRouter-linux-amd64.AppImage" { print $1 }' "$package_tmp/release/SHA256SUMS")"
github_linux_hash="$(awk '$2 == "CodeasierRouter-linux-amd64.AppImage" { print $1 }' "$package_tmp/github-release/SHA256SUMS")"
[[ -n "$mirror_linux_hash" && "$mirror_linux_hash" == "$github_linux_hash" ]] || \
  fail 'GitHub SHA256SUMS must reuse the mirror checksum for attached files'

signature_tmp="$protocol_tmp/invalid-cli-signature"
mkdir -p "$signature_tmp"
cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$signature_tmp/"
if (cd "$signature_tmp" && FAKE_GH_ATTEST_FAILURE=1 RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 ./scripts/package-release.sh >/dev/null 2>&1); then
  fail 'CLI signature verification failure was ignored'
fi

extra_tmp="$protocol_tmp/extra-cli-content"
mkdir -p "$extra_tmp"
cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$extra_tmp/"
printf 'not a private key; unexpected payload\n' >"$protocol_tmp/cli-stage-amd64/private.key"
COPYFILE_DISABLE=1 tar -C "$protocol_tmp/cli-stage-amd64" -czf "$extra_tmp/cli-packages/CodeasierRouter-cli-linux-amd64.tar.gz" codeasier-router private.key
(cd "$extra_tmp/cli-packages" && sha256sum CodeasierRouter-cli-linux-amd64.tar.gz >CodeasierRouter-cli-linux-amd64.sha256)
printf '{"synthetic":true,"sha256":"%s"}\n' "$(sha256sum "$extra_tmp/cli-packages/CodeasierRouter-cli-linux-amd64.tar.gz" | cut -d' ' -f1)" >"$extra_tmp/cli-packages/CodeasierRouter-cli-linux-amd64.tar.gz.sigstore.json"
if (cd "$extra_tmp" && RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 ./scripts/package-release.sh >/dev/null 2>&1); then
  fail 'CLI archive with extra identity-like content was accepted'
fi

private_tmp="$protocol_tmp/embedded-cli-key"
mkdir -p "$private_tmp"
cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$package_tmp/docs" "$private_tmp/"
python3 - "$private_tmp/cli-packages" <<'PY'
import hashlib, io, json, sys, tarfile
from pathlib import Path
root = Path(sys.argv[1])
name = 'CodeasierRouter-cli-linux-amd64.tar.gz'
payload = b'-----BEGIN PRIVATE KEY-----\n' + b'A' * 64 + b'\n-----END PRIVATE KEY-----\n'
with tarfile.open(root / name, 'w:gz') as archive:
    item = tarfile.TarInfo('codeasier-router')
    item.size, item.mode = len(payload), 0o755
    archive.addfile(item, io.BytesIO(payload))
digest = hashlib.sha256((root / name).read_bytes()).hexdigest()
(root / 'CodeasierRouter-cli-linux-amd64.sha256').write_text(f'{digest}  {name}\n')
(root / f'{name}.sigstore.json').write_text(json.dumps({'synthetic':True,'sha256':digest}))
PY
if (cd "$private_tmp" && RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 ./scripts/package-release.sh >rejection.log 2>&1); then
  fail 'single-executable CLI archive with an embedded key was accepted'
fi
grep -Fq 'client artifact contains a private key' "$private_tmp/rejection.log" || fail 'embedded-key fixture failed for an unrelated reason'

# A stray CLI binary or setup script among the desktop artifacts must fail
# packaging instead of being published alongside the desktop.
for stray in mtls-router-linux-amd64 setup.sh mtls-router-windows-amd64.zip; do
  stray_tmp="$protocol_tmp/stray-$stray"
  mkdir -p "$stray_tmp"
  cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$stray_tmp/"
  rm -rf "$stray_tmp/release"
  printf 'stray %s\n' "$stray" >"$stray_tmp/desktop-packages/$stray"
  if (cd "$stray_tmp" && RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 SOURCE_DATE_EPOCH=0 ./scripts/package-release.sh >/dev/null 2>&1); then
    fail "package script published a CLI lifecycle artifact: $stray"
  fi
done
prerelease_tmp="$protocol_tmp/prerelease"
mkdir -p "$prerelease_tmp"
cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$prerelease_tmp/"
rm -f "$prerelease_tmp"/desktop-packages/*.sig "$prerelease_tmp"/desktop-packages/*.app.tar.gz
(cd "$prerelease_tmp" && RELEASE_TAG=v1.2.3-rc.1 SOURCE_DATE_EPOCH=0 ./scripts/package-release.sh) || \
  fail 'pre-release fixture failed to package without updater artifacts'
[[ "$(find "$prerelease_tmp/release" -maxdepth 1 -type f | wc -l | tr -d ' ')" -eq 15 ]] || \
  fail 'pre-release fixture has the wrong exact asset count'
[[ "$(find "$prerelease_tmp/github-release" -maxdepth 1 -type f | wc -l | tr -d ' ')" -eq 15 ]] || \
  fail 'pre-release GitHub subset has the wrong exact asset count'

windows_arm_tmp="$protocol_tmp/windows-arm64"
mkdir -p "$windows_arm_tmp"
cp -R "$package_tmp/scripts" "$package_tmp/desktop-packages" "$package_tmp/cli-packages" "$package_tmp/protocol-metadata" "$windows_arm_tmp/"
rm -rf "$windows_arm_tmp/release" "$windows_arm_tmp/github-release"
printf 'retired windows arm64\n' >"$windows_arm_tmp/desktop-packages/CodeasierRouter-windows-arm64.exe"
(cd "$windows_arm_tmp/desktop-packages" && sha256sum CodeasierRouter-windows-arm64.exe >CodeasierRouter-windows-arm64.sha256)
if (cd "$windows_arm_tmp" && RELEASE_TAG=v1.2.3 DESKTOP_DOWNLOAD_BASE_URL=https://release.codeasier.top/mtls-router/v1.2.3 SOURCE_DATE_EPOCH=0 ./scripts/package-release.sh >/dev/null 2>&1); then
  fail 'package script published a retired Windows arm64 artifact'
fi

[[ "$(grep -Fc 'version="${GITHUB_REF_NAME#v}"' "$WORKFLOW")" -eq 1 ]] || \
  fail 'the desktop job must derive tag versions without the v prefix'
[[ "$(grep -Fc 'version="$DISPATCH_VERSION"' "$WORKFLOW")" -eq 1 ]] || \
  fail 'the desktop job must use the dispatch version for validation builds'
if grep -Fq 'Version=${GITHUB_REF_NAME}' "$WORKFLOW"; then
  fail 'release builds must not use the branch name as their validation version'
fi
[[ "$(grep -Fc 'desktop/release-artifacts/CodeasierRouter-windows-${{ matrix.arch }}.exe' "$WORKFLOW")" -eq 2 ]] || \
  fail 'Windows signing checks must use the normalized desktop package name'
if grep -Fq 'desktop/release-artifacts/mtls-router-desktop-windows-' "$WORKFLOW"; then
  fail 'Windows signing checks contain the obsolete desktop package name'
fi

desktop_upload_template="$(awk '
  /^[[:space:]]+name: / && /matrix\.os/ && /matrix\.arch/ {
    sub(/^[[:space:]]+name: /, "")
    print
    exit
  }
' "$WORKFLOW")"
[[ "$desktop_upload_template" == 'CodeasierRouter-desktop-${{ matrix.os }}-${{ matrix.arch }}' ]] || \
  fail "desktop upload name template changed: $desktop_upload_template"

desktop_download_glob="$(awk '
  /^      - name: Download all desktop packages$/ { capture=1; next }
  capture && /^      - name:/ { exit }
  capture && /^[[:space:]]+pattern: / {
    sub(/^[[:space:]]+pattern: /, "")
    print
    exit
  }
' "$WORKFLOW")"
[[ "$desktop_download_glob" == 'CodeasierRouter-desktop-*' ]] || \
  fail "desktop aggregation glob is not CodeasierRouter-desktop-*: $desktop_download_glob"

for os_arch in windows-amd64 darwin-amd64 darwin-arm64 linux-amd64 linux-arm64; do
  os=${os_arch%-*}
  arch=${os_arch#*-}
  grep -Fq "{\"name\":\"$os_arch\"" "$WORKFLOW" || fail "release matrix is missing target: $os_arch"
  producer_name="$(printf '%s\n' "$desktop_upload_template" | awk -v os="$os" -v arch="$arch" '{
    gsub(/\$\{\{ matrix\.os \}\}/, os)
    gsub(/\$\{\{ matrix\.arch \}\}/, arch)
    print
  }')"
  expected_name="CodeasierRouter-desktop-${os}-${arch}"
  [[ "$producer_name" == "$expected_name" ]] || \
    fail "desktop upload template produced $producer_name, expected $expected_name"
  case "$producer_name" in
    $desktop_download_glob) ;;
    *) fail "desktop producer $producer_name does not match $desktop_download_glob" ;;
  esac
  grep -Fq "CodeasierRouter-desktop-${os}-${arch}" "$RECOVERY" || \
    fail "recovery workflow is missing CodeasierRouter desktop artifact $os-$arch"
done
grep -Fq 'pattern: CodeasierRouter-desktop-*' "$RECOVERY" || \
  fail 'recovery workflow does not download CodeasierRouter desktop artifacts'
[[ "$(grep -Fc 'matrix: ${{ fromJSON(needs.prepare.outputs.' "$WORKFLOW")" -eq 1 ]] || \
  fail 'the desktop producer job must consume the prepared dynamic matrix'
grep -Fq 'SELECTED_TARGET: ${{ github.event_name == '\''workflow_dispatch'\'' && inputs.target || '\''all'\'' }}' "$WORKFLOW" || \
  fail 'tag releases must select all build targets'
[[ "$(grep -Fc 'UPSTREAM_URL: https://gateway.codeasier.top' "$WORKFLOW")" -eq 2 ]] || \
  fail 'desktop and CLI builds must use the same fixed session gateway'

if grep -Fq 'http://' "$WORKFLOW"; then
  fail "workflow contains a plaintext HTTP URL"
fi
if awk '/^  desktop:/{build=1} /^  release:/{build=0} build && /softprops\/action-gh-release|ssh-action|ssh-deploy/' "$WORKFLOW" | grep -q .; then
  fail "matrix build performs publishing"
fi

[[ -f "$PACKAGE_SCRIPT" ]] || fail 'shared release packaging script is missing'

[[ -f "$RECOVERY" ]] || fail 'release recovery workflow is missing'
for value in \
  'release_tag:' \
  'source_run_id:' \
  'actions: read' \
  'contents: write' \
  'group: release-publication' \
  'persist-credentials: false' \
  'workflow_id == ".github/workflows/release.yml"' \
  'event == "push"' \
  'head_branch == release_tag' \
  'head_sha == tag_sha' \
  'conclusion == "failure"' \
  'if release["draft"]:' \
  'releases?per_page=100" --slurp' \
  'run-id: ${{ inputs.source_run_id }}' \
  'github-token: ${{ github.token }}' \
  './scripts/package-release.sh' \
  'gh release create "$RELEASE_TAG" --repo "$GITHUB_REPOSITORY"' \
  'https://uploads.github.com/repos/$GITHUB_REPOSITORY' \
  'releases/$release_id/assets?name=$(basename "$asset")' \
  'releases/assets/$asset_id' \
  'cmp expected-assets.txt actual-assets.txt' \
  'if [[ "$release_is_draft" == true ]]' \
  'test "$release_is_draft" = false' \
  'RELEASE_ID: ${{ steps.prepare-release.outputs.release_id }}' \
  'SOURCE: release/' \
  's#^github-release/##' \
  'for asset in github-release/*; do' \
  'name: recovered-release-${{ inputs.release_tag }}' \
  $'path: |\n            release\n            github-release' \
  '      - name: Download assembled release' \
  '          path: .' \
  'Validate recovered updater assets' \
  '(cd release && sha256sum -c SHA256SUMS)' \
  'Update latest symlink' \
  '-F draft=false -F make_latest=true'; do
  grep -Fq -- "$value" "$RECOVERY" || fail "recovery workflow missing: $value"
done
for value in \
  'RELEASE_TAG: ${{ inputs.release_tag }}' \
  'release/latest.json' \
  'test ! -e "$base/latest" || test -L "$base/latest"' \
  'current="$(basename "$(readlink "$base/latest")")"' \
  'sort -V | tail -n1' \
  'mv -Tf "$base/latest.tmp" "$base/latest"'; do
  grep -Fq -- "$value" "$RECOVERY" || fail "recovery updater handling missing: $value"
done
for value in \
  'RELEASE_TAG: ${{ github.ref_name }}' \
  'if: needs.prepare.outputs.online-update == '\''true'\''' \
  'Validate stable GitHub channel advancement' \
  'current_latest="$(gh api "repos/$GITHUB_REPOSITORY/releases/latest" --jq '\''.tag_name'\''' \
  'test ! -e "$base/latest" || test -L "$base/latest"' \
  'current="$(basename "$(readlink "$base/latest")")"' \
  'sort -V | tail -n1' \
  'mv -Tf "$base/latest.tmp" "$base/latest"'; do
  grep -Fq -- "$value" "$WORKFLOW" || fail "release updater publication missing: $value"
done
for feed_file in "$WORKFLOW" "$RECOVERY"; do
  for value in \
    'Verify public updater feed' \
    'curl -fsSL https://release.codeasier.top/latest.json' \
    '.version == $version and'; do
    grep -Fq -- "$value" "$feed_file" || fail "public updater feed verification missing in $feed_file: $value"
  done
done
release_symlink_line="$(grep -nF '      - name: Update latest symlink' "$WORKFLOW" | cut -d: -f1)"
release_feed_line="$(grep -nF '      - name: Verify public updater feed' "$WORKFLOW" | cut -d: -f1)"
[[ -n "$release_symlink_line" && -n "$release_feed_line" && "$release_symlink_line" -lt "$release_feed_line" ]] || \
  fail 'release workflow must verify the public updater feed after advancing the mirror latest symlink'
recovery_symlink_line="$(grep -nF '      - name: Update latest symlink' "$RECOVERY" | cut -d: -f1)"
recovery_feed_line="$(grep -nF '      - name: Verify public updater feed' "$RECOVERY" | cut -d: -f1)"
[[ -n "$recovery_symlink_line" && -n "$recovery_feed_line" && "$recovery_symlink_line" -lt "$recovery_feed_line" ]] || \
  fail 'recovery workflow must verify the public updater feed after advancing the mirror latest symlink'
for target in linux-x86_64 linux-aarch64 windows-x86_64 darwin-x86_64 darwin-aarch64; do
  grep -Fq -- "\"$target\"" "$PACKAGE_SCRIPT" || fail "latest feed is missing target $target"
done
if grep -Fq -- '"windows-aarch64"' "$PACKAGE_SCRIPT" "$WORKFLOW" "$RECOVERY"; then
  fail 'new releases must not publish Windows arm64 updater or desktop targets'
fi
contains 'DESKTOP_DOWNLOAD_BASE_URL: https://release.codeasier.top/${{ github.event.repository.name }}/${{ github.ref_name }}'
package_contains 'DESKTOP_DOWNLOAD_BASE_URL:?DESKTOP_DOWNLOAD_BASE_URL is required for stable releases'
package_contains 'DESKTOP_DOWNLOAD_BASE_URL="$DESKTOP_DOWNLOAD_BASE_URL"'
[[ "$(grep -Fc 'DESKTOP_DOWNLOAD_BASE_URL: https://release.codeasier.top/${{ github.event.repository.name }}/${{ inputs.release_tag }}' "$RECOVERY")" -eq 2 ]] || \
  fail 'recovery workflow must pass the release.codeasier.top desktop download base in both package and validate steps'
recovery_publish_line="$(grep -nF '      - name: Publish draft Release' "$RECOVERY" | cut -d: -f1)"
recovery_symlink_line="$(grep -nF '      - name: Update latest symlink' "$RECOVERY" | cut -d: -f1)"
[[ -n "$recovery_publish_line" && -n "$recovery_symlink_line" && "$recovery_publish_line" -lt "$recovery_symlink_line" ]] || \
  fail 'recovery workflow must publish GitHub assets before advancing the mirror latest symlink'
if grep -Fq -- '--hostname uploads.github.com' "$RECOVERY"; then
  fail 'gh api must use the full uploads.github.com URL'
fi

printf 'PASS: release packaging workflow\n'
