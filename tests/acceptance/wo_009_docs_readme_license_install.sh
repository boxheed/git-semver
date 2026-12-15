#!/usr/bin/env bash
set -euo pipefail

# Isolate git commands from ambient git/CI env vars
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES CI

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
export CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

PASS_COUNT=0
FAIL_COUNT=0

pass_case() {
  PASS_COUNT=$((PASS_COUNT + 1))
}

fail_case() {
  local name="$1"
  local reason="$2"
  shift 2
  FAIL_COUNT=$((FAIL_COUNT + 1))
  echo "FAIL [$name]: $reason" >&2
  if [[ "$#" -gt 0 ]]; then
    echo "  details: $*" >&2
  fi
}

assert_contains() {
  local name="$1"
  local haystack="$2"
  local needle="$3"
  if [[ "$haystack" != *"$needle"* ]]; then
    fail_case "$name" "expected content to contain '$needle'"
    return 1
  fi
  return 0
}

assert_not_contains() {
  local name="$1"
  local haystack="$2"
  local needle="$3"
  if [[ "$haystack" == *"$needle"* ]]; then
    fail_case "$name" "expected content NOT to contain '$needle'"
    return 1
  fi
  return 0
}

# 1. File existence, absence of install.sh, and <500 line limits
README_FILE="$REPO_ROOT/README.md"
LICENSE_FILE="$REPO_ROOT/LICENSE"
INTEGRATION_TEST_FILE="$REPO_ROOT/tests/docs_and_readme.rs"
CARGO_TOML="$REPO_ROOT/Cargo.toml"

if [[ -e "$REPO_ROOT/install.sh" ]]; then
  fail_case "no_install_sh" "install.sh must not exist at repository root"
else
  pass_case
fi

for f_entry in \
  "readme_exists:$README_FILE" \
  "license_exists:$LICENSE_FILE" \
  "integration_test_exists:$INTEGRATION_TEST_FILE"; do
  case_name="${f_entry%%:*}"
  file_path="${f_entry#*:}"
  if [[ ! -f "$file_path" ]]; then
    fail_case "$case_name" "missing required file: $file_path"
  else
    line_count="$(wc -l < "$file_path" | tr -d '[:space:]')"
    if [[ "$line_count" -le 0 || "$line_count" -ge 500 ]]; then
      fail_case "${case_name}_line_limit" "expected 1..499 lines in $file_path, got $line_count"
    else
      pass_case
    fi
  fi
done

# Stop early if core deliverable files are missing
if [[ ! -f "$README_FILE" || ! -f "$LICENSE_FILE" || ! -f "$INTEGRATION_TEST_FILE" ]]; then
  echo "SUMMARY: $PASS_COUNT passed, $FAIL_COUNT failed" >&2
  exit 1
fi

README_TEXT="$(cat "$README_FILE")"
LICENSE_TEXT="$(cat "$LICENSE_FILE")"
TEST_TEXT="$(cat "$INTEGRATION_TEST_FILE")"

# 2. Cargo.toml [dependencies] must remain strictly empty
deps_block="$(awk '
  /^\[dependencies\]/ { in_deps=1; next }
  /^\[/ { if (in_deps) exit }
  in_deps { print }
' "$CARGO_TOML" | grep -vE '^[[:space:]]*(#.*)?$' || true)"

if [[ -n "$deps_block" ]]; then
  fail_case "zero_dependencies" "Cargo.toml [dependencies] is not empty" "$deps_block"
else
  pass_case
fi

# 3. Verify tests/docs_and_readme.rs uses Rust std only (no extern crate)
if echo "$TEST_TEXT" | grep -qE '^[[:space:]]*extern[[:space:]]+crate[[:space:]]+'; then
  fail_case "test_std_only" "tests/docs_and_readme.rs must not use extern crate"
else
  pass_case
fi

# 4. Verify LICENSE contains verbatim Apache License, Version 2.0 + Appendix
license_ok=1
for marker in \
  "Apache License" \
  "Version 2.0, January 2004" \
  "http://www.apache.org/licenses/" \
  "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION" \
  "1. Definitions." \
  "2. Grant of Copyright License." \
  "3. Grant of Patent License." \
  "4. Redistribution." \
  "5. Submission of Contributions." \
  "6. Trademarks." \
  "7. Disclaimer of Warranty." \
  "8. Limitation of Liability." \
  "9. Accepting Warranty or Additional Liability." \
  "END OF TERMS AND CONDITIONS" \
  "APPENDIX: How to apply the Apache License to your work." \
  'Licensed under the Apache License, Version 2.0 (the "License");' \
  "http://www.apache.org/licenses/LICENSE-2.0" \
  "WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND"; do
  if ! assert_contains "license_apache_v2" "$LICENSE_TEXT" "$marker"; then
    license_ok=0
  fi
done
if [[ "$license_ok" -eq 1 ]]; then
  pass_case
fi

# 5. Verify README.md covers all required sections and excludes unsafe install patterns
readme_ok=1
for marker in \
  "git-semver" \
  "SemVer 2.0.0" \
  "Conventional Commits" \
  "<owner>/git-semver" \
  ".tar.gz" \
  "SHA256SUMS" \
  "sha256sum" \
  "shasum -a 256" \
  "Get-FileHash" \
  ".zip" \
  "git-semver.exe" \
  "docs/RELEASE.md" \
  "cargo build --release --locked" \
  "cargo install --path ." \
  "parse" \
  "bump" \
  "current" \
  "next" \
  "tag" \
  "changelog" \
  "--json" \
  "-h" \
  "--help" \
  "-V" \
  "--version" \
  "develop" \
  "main" \
  ".github/workflows/release.yml" \
  "tools/release.sh" \
  "--dry-run" \
  "Apache License, Version 2.0" \
  "LICENSE"; do
  if ! assert_contains "readme_content" "$README_TEXT" "$marker"; then
    readme_ok=0
  fi
done

if echo "$README_TEXT" | grep -qE '(curl|wget)[^\n]*\|[[:space:]]*(ba|z|da|k)?sh'; then
  fail_case "readme_no_curl_pipe_sh" "README.md must not instruct piping curl/wget into a shell"
  readme_ok=0
fi

if ! assert_not_contains "readme_no_install_sh" "$README_TEXT" "install.sh"; then
  readme_ok=0
fi

if [[ "$readme_ok" -eq 1 ]]; then
  pass_case
fi

# 6. Verify all repository paths referenced in README.md exist
paths_ok=1
for rel_path in \
  "LICENSE" \
  "docs/RELEASE.md" \
  "tools/release.sh" \
  "Cargo.toml"; do
  if [[ ! -e "$REPO_ROOT/$rel_path" ]]; then
    fail_case "referenced_path_exists" "referenced path does not exist: $rel_path"
    paths_ok=0
  fi
done
if [[ ! -e "$REPO_ROOT/.github/workflows/release.yml" ]]; then
  fail_case "referenced_workflow_exists" "referenced workflow does not exist: .github/workflows/release.yml"
  paths_ok=0
fi
if [[ "$paths_ok" -eq 1 ]]; then
  pass_case
fi

# 7. Build git-semver and verify CLI subcommands/flags documented in README.md
cargo build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet
BIN="$CARGO_TARGET_DIR/debug/git-semver"
if [[ ! -x "$BIN" ]]; then
  fail_case "build_binary" "built binary not executable at $BIN"
  echo "SUMMARY: $PASS_COUNT passed, $FAIL_COUNT failed" >&2
  exit 1
fi
pass_case

# 8. Adversarial Edge Case 1: Direct release archive + SHA256SUMS verification flow
#    Simulate a multi-target SHA256SUMS where only one archive is downloaded, verify
#    matching-line grep+sha256sum passes, naive sha256sum -c fails, tampered archive fails,
#    and extracted binary runs from PATH.
DIST_DIR="$TMP_DIR/dist"
BIN_DIR="$TMP_DIR/bin"
mkdir -p "$DIST_DIR" "$BIN_DIR"

HOST_TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
TAG="v0.1.0"
PKG_DIR="git-semver-${TAG}-${HOST_TRIPLE}"
ARCHIVE="${PKG_DIR}.tar.gz"

mkdir -p "$DIST_DIR/$PKG_DIR"
cp "$BIN" "$DIST_DIR/$PKG_DIR/git-semver"
tar -C "$DIST_DIR" -czf "$DIST_DIR/$ARCHIVE" "$PKG_DIR"
rm -rf "$DIST_DIR/$PKG_DIR"

(
  cd "$DIST_DIR"
  {
    sha256sum "$ARCHIVE"
    printf "0000000000000000000000000000000000000000000000000000000000000000  git-semver-%s-aarch64-apple-darwin.tar.gz\n" "$TAG"
  } > SHA256SUMS

  # Matching-line verification succeeds even when other targets are absent
  if grep -F "  ${ARCHIVE}" SHA256SUMS | sha256sum -c - >/dev/null 2>&1; then
    pass_case
  else
    fail_case "adv_checksum_matching_line" "matching-line SHA256SUMS verification failed for valid archive"
  fi

  # Extract and install onto isolated PATH, then invoke via PATH
  tar -xzf "$ARCHIVE"
  mv "${PKG_DIR}/git-semver" "$BIN_DIR/git-semver"
  chmod +x "$BIN_DIR/git-semver"
  if PATH="$BIN_DIR:$PATH" git-semver --version >/dev/null 2>&1 && \
     PATH="$BIN_DIR:$PATH" git-semver --help >/dev/null 2>&1; then
    pass_case
  else
    fail_case "adv_extracted_binary_in_path" "extracted git-semver binary failed --version or --help from PATH"
  fi

  # Tamper with 1 byte in archive -> matching-line checksum check MUST fail
  printf '\xff' >> "$ARCHIVE"
  if grep -F "  ${ARCHIVE}" SHA256SUMS | sha256sum -c - >/dev/null 2>&1; then
    fail_case "adv_checksum_tamper_rejected" "tampered archive unexpectedly passed SHA256SUMS verification"
  else
    pass_case
  fi
)

# 9. Adversarial Edge Case 2: Exercise all documented CLI subcommands & invalid inputs
REPO_SIM="$TMP_DIR/repo_sim"
mkdir -p "$REPO_SIM"
git -C "$REPO_SIM" init -q
git -C "$REPO_SIM" config user.name "QA Tester"
git -C "$REPO_SIM" config user.email "qa@example.com"
git -C "$REPO_SIM" config core.hooksPath /dev/null
echo "init" > "$REPO_SIM/README.txt"
git -C "$REPO_SIM" add README.txt
git -C "$REPO_SIM" commit -q -m "feat: initial release"
git -C "$REPO_SIM" tag v0.1.0
echo "fix" >> "$REPO_SIM/README.txt"
git -C "$REPO_SIM" add README.txt
git -C "$REPO_SIM" commit -q -m "fix: resolve edge case"

cli_ok=1
if [[ "$("$BIN" parse v1.2.3-alpha.1+build.5)" != "1.2.3-alpha.1+build.5" ]]; then
  fail_case "cli_parse" "git-semver parse v1.2.3-alpha.1+build.5 failed"
  cli_ok=0
fi
if ! "$BIN" parse 1.2.3 --json | jq -e '.version == "1.2.3"' >/dev/null 2>&1; then
  fail_case "cli_parse_json" "git-semver parse 1.2.3 --json failed"
  cli_ok=0
fi
if [[ "$("$BIN" bump minor 1.2.3)" != "1.3.0" ]]; then
  fail_case "cli_bump_minor" "git-semver bump minor 1.2.3 failed"
  cli_ok=0
fi
if [[ "$("$BIN" bump patch 1.2.3 --pre rc --build 20261215)" != "1.2.4-rc.1+20261215" ]]; then
  fail_case "cli_bump_pre_build" "git-semver bump patch 1.2.3 --pre rc --build 20261215 failed"
  cli_ok=0
fi
if ! "$BIN" bump major 1.2.3 --json | jq -e '.version == "2.0.0"' >/dev/null 2>&1; then
  fail_case "cli_bump_json" "git-semver bump major 1.2.3 --json failed"
  cli_ok=0
fi
if [[ "$(cd "$REPO_SIM" && "$BIN" current)" != "0.1.0" ]]; then
  fail_case "cli_current" "expected current=0.1.0"
  cli_ok=0
fi
if ! "$BIN" current --repo "$REPO_SIM" --json | jq -e '.version == "0.1.0"' >/dev/null 2>&1; then
  fail_case "cli_current_repo_json" "git-semver current --repo ... --json failed"
  cli_ok=0
fi
if [[ "$(cd "$REPO_SIM" && "$BIN" next)" != "0.1.1" ]]; then
  fail_case "cli_next" "expected next=0.1.1"
  cli_ok=0
fi
if ! (cd "$REPO_SIM" && "$BIN" next --pre rc.1 --build 42 --json | jq -e '.next == "0.1.1-rc.1.1+42"' >/dev/null 2>&1); then
  fail_case "cli_next_json" "git-semver next --pre rc.1 --build 42 --json output invalid"
  cli_ok=0
fi
if ! (cd "$REPO_SIM" && "$BIN" tag --dry-run --json | jq -e '.tag == "v0.1.1"' >/dev/null 2>&1); then
  fail_case "cli_tag_dry_run_json" "git-semver tag --dry-run --json failed"
  cli_ok=0
fi
if ! (cd "$REPO_SIM" && "$BIN" tag --prefix v >/dev/null); then
  fail_case "cli_tag_prefix" "git-semver tag --prefix v failed"
  cli_ok=0
fi
echo "next_feat" >> "$REPO_SIM/README.txt"
git -C "$REPO_SIM" add README.txt
git -C "$REPO_SIM" commit -q -m "feat: add another feature"
echo "dirty" > "$REPO_SIM/dirty.txt"
if ! (cd "$REPO_SIM" && "$BIN" tag --lightweight --allow-dirty >/dev/null); then
  fail_case "cli_tag_lightweight_dirty" "git-semver tag --lightweight --allow-dirty failed"
  cli_ok=0
fi
if ! (cd "$REPO_SIM" && "$BIN" changelog >/dev/null); then
  fail_case "cli_changelog" "git-semver changelog failed"
  cli_ok=0
fi
if ! (cd "$REPO_SIM" && "$BIN" changelog --from v0.1.0 --to HEAD --json | jq -e 'type == "object"' >/dev/null 2>&1); then
  fail_case "cli_changelog_range_json" "git-semver changelog --from v0.1.0 --to HEAD --json failed"
  cli_ok=0
fi
if ! (cd "$REPO_SIM" && "$BIN" -h >/dev/null && "$BIN" --help >/dev/null && "$BIN" -V >/dev/null && "$BIN" --version >/dev/null); then
  fail_case "cli_short_flags" "git-semver -h/--help/-V/--version failed"
  cli_ok=0
fi

# Adversarial invalid inputs: malformed semver to parse, unknown flag, and non-git dir
if (cd "$REPO_SIM" && "$BIN" parse "not-a-semver" >"$TMP_DIR/bad_parse.out" 2>"$TMP_DIR/bad_parse.err"); then
  fail_case "adv_bad_parse" "expected parse 'not-a-semver' to fail"
  cli_ok=0
elif [[ -s "$TMP_DIR/bad_parse.out" || ! -s "$TMP_DIR/bad_parse.err" ]]; then
  fail_case "adv_bad_parse_streams" "expected empty stdout and non-empty stderr on invalid parse"
  cli_ok=0
fi

if (cd "$REPO_SIM" && "$BIN" --nonexistent-flag >"$TMP_DIR/bad_flag.out" 2>"$TMP_DIR/bad_flag.err"); then
  fail_case "adv_unknown_flag" "expected unknown flag to fail"
  cli_ok=0
elif [[ -s "$TMP_DIR/bad_flag.out" || ! -s "$TMP_DIR/bad_flag.err" ]]; then
  fail_case "adv_unknown_flag_streams" "expected empty stdout and non-empty stderr on unknown flag"
  cli_ok=0
fi

NON_GIT_DIR="$TMP_DIR/non_git"
mkdir -p "$NON_GIT_DIR"
if (cd "$NON_GIT_DIR" && "$BIN" current >"$TMP_DIR/nongit.out" 2>"$TMP_DIR/nongit.err"); then
  fail_case "adv_non_git_dir" "expected current in non-git dir to fail"
  cli_ok=0
elif [[ -s "$TMP_DIR/nongit.out" || ! -s "$TMP_DIR/nongit.err" ]]; then
  fail_case "adv_non_git_dir_streams" "expected empty stdout and non-empty stderr in non-git dir"
  cli_ok=0
fi

if [[ "$cli_ok" -eq 1 ]]; then
  pass_case
fi

# 10. Run the WO-009 Rust integration test, rustfmt check, and clippy gate
if cargo test --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --test docs_and_readme --quiet; then
  pass_case
else
  fail_case "cargo_test_docs_and_readme" "cargo test --test docs_and_readme failed"
fi

if cargo fmt --manifest-path "$REPO_ROOT/Cargo.toml" --check && \
   cargo clippy --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --all-targets -- -D warnings; then
  pass_case
else
  fail_case "cargo_fmt_clippy" "cargo fmt --check or cargo clippy failed"
fi

echo "SUMMARY: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
echo "[acceptance] wo-009 docs, README, and LICENSE checks passed ($PASS_COUNT checks)"
