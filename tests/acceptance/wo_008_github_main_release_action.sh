#!/usr/bin/env bash
set -euo pipefail

# Isolate test setup git commands and release script from any ambient git/CI env vars
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES CI

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
export CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"

RELEASE_SH="$REPO_ROOT/tools/release.sh"
if [[ -f "$REPO_ROOT/.github/workflows/release.yml" ]]; then
  WORKFLOW_YML="$REPO_ROOT/.github/workflows/release.yml"
else
  WORKFLOW_YML="$REPO_ROOT/workflows/release.yml"
fi
RELEASE_DOC="$REPO_ROOT/docs/RELEASE.md"

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

cargo build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet
BIN="$CARGO_TARGET_DIR/debug/git-semver"

if [[ ! -x "$BIN" ]]; then
  echo "FAIL: built binary not found or not executable at $BIN" >&2
  exit 1
fi

for req in jq tar sha256sum rustc cargo awk; do
  if ! command -v "$req" >/dev/null 2>&1; then
    echo "FAIL: required tool '$req' is missing" >&2
    exit 1
  fi
done

HOST_TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
if [[ -z "$HOST_TRIPLE" ]]; then
  echo "FAIL: could not determine host triple from rustc -vV" >&2
  exit 1
fi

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
    fail_case "$name" "expected output to contain '$needle'" "actual=$haystack"
    return 1
  fi
  return 0
}

assert_not_contains() {
  local name="$1"
  local haystack="$2"
  local needle="$3"
  if [[ "$haystack" == *"$needle"* ]]; then
    fail_case "$name" "expected output NOT to contain '$needle'" "actual=$haystack"
    return 1
  fi
  return 0
}

init_cargo_git_repo() {
  local dir="$1"
  local version="${2:-0.1.0}"
  mkdir -p "$dir/src"
  git -C "$dir" init -q
  git -C "$dir" config user.name "QA Tester"
  git -C "$dir" config user.email "qa@example.com"
  git -C "$dir" config core.hooksPath /dev/null

  cat > "$dir/Cargo.toml" <<EOF
[package]
name = "git-semver"
version = "$version"
edition = "2021"
EOF

  cat > "$dir/src/main.rs" <<'EOF'
fn main() {
    println!("wo008-packaged-ok");
}
EOF
}

commit_all() {
  local dir="$1"
  local msg="$2"
  git -C "$dir" add -A
  git -C "$dir" commit -q -m "$msg"
}

make_stub_cargo() {
  local path="$1"
  local log_file="$2"
  cat > "$path" <<EOF
#!/usr/bin/env bash
set -euo pipefail
subcmd="\${1:-}"
printf '%s\n' "\$*" >> "$log_file"
case "\$subcmd" in
  fmt|clippy|test)
    exit 0
    ;;
  build)
    target="$HOST_TRIPLE"
    prev=""
    for arg in "\$@"; do
      if [[ "\$prev" == "--target" ]]; then
        target="\$arg"
        break
      fi
      prev="\$arg"
    done
    out_dir="\${CARGO_TARGET_DIR:?}/\$target/release"
    mkdir -p "\$out_dir"
    if [[ "\$target" == *-windows-* ]]; then
      printf '#!/usr/bin/env sh\necho "stub-win-bin"\n' > "\$out_dir/git-semver.exe"
      chmod +x "\$out_dir/git-semver.exe"
    else
      printf '#!/usr/bin/env sh\necho "stub-unix-bin"\n' > "\$out_dir/git-semver"
      chmod +x "\$out_dir/git-semver"
    fi
    exit 0
    ;;
  *)
    echo "unexpected stub cargo subcommand: \$*" >&2
    exit 99
    ;;
esac
EOF
  chmod +x "$path"
}

make_forbid_cargo() {
  local path="$1"
  local log_file="$2"
  cat > "$path" <<EOF
#!/usr/bin/env bash
printf '%s\n' "\$*" >> "$log_file"
echo "ERROR: cargo must not be invoked (\$*)" >&2
exit 99
EOF
  chmod +x "$path"
}

run_expect_fail() {
  local name="$1"
  shift
  local out_file="$TMP_DIR/cmd.out"
  local err_file="$TMP_DIR/cmd.err"
  local rc=0
  "$@" >"$out_file" 2>"$err_file" || rc=$?
  if [[ "$rc" -eq 0 ]]; then
    fail_case "$name" "expected non-zero exit code, got 0" "stdout=$(cat "$out_file")"
    return 1
  fi
  local err_txt
  err_txt="$(cat "$err_file")"
  if [[ "$err_txt" != *"error:"* ]]; then
    fail_case "$name" "expected stderr to contain 'error:'" "stderr=$err_txt"
    return 1
  fi
  return 0
}

# ==============================================================================
# 1. Static checks: line limits (<500), syntax, zero dependencies, file presence
# ==============================================================================
for req_file in \
  "$RELEASE_SH" \
  "$WORKFLOW_YML" \
  "$RELEASE_DOC" \
  "$REPO_ROOT/tests/release_script.rs" \
  "$REPO_ROOT/tests/github_workflow.rs"; do
  if [[ ! -f "$req_file" || ! -s "$req_file" ]]; then
    fail_case "exists:$req_file" "missing or empty file"
  else
    lines="$(wc -l < "$req_file")"
    if [[ "$lines" -lt 500 ]]; then
      pass_case
    else
      fail_case "line-limit:$req_file" "expected < 500 lines, got $lines"
    fi
  fi
done

if [[ -x "$RELEASE_SH" ]] && bash -n "$RELEASE_SH"; then
  pass_case
else
  fail_case "release-sh-exec-syntax" "tools/release.sh is not executable or failed bash -n"
fi

# Verify no tab indentation in workflows/release.yml
if grep -q $'\t' "$WORKFLOW_YML"; then
  fail_case "workflow-no-tabs" "workflows/release.yml contains tab characters"
else
  pass_case
fi

# Verify Cargo.toml [dependencies] remains empty
deps_content="$(awk '
  /^\[dependencies\]/ { in_deps=1; next }
  /^\[/ { in_deps=0 }
  in_deps && $0 !~ /^[[:space:]]*(#|$)/ { print }
' "$REPO_ROOT/Cargo.toml")"
if [[ -z "$deps_content" ]]; then
  pass_case
else
  fail_case "zero-deps" "expected empty [dependencies] in Cargo.toml, found: $deps_content"
fi

# ==============================================================================
# 2. tools/release.sh --help/-h and --allow-local-tag CLI validation
# ==============================================================================
for help_flag in "--help" "-h"; do
  out_h="$TMP_DIR/help.out"
  err_h="$TMP_DIR/help.err"
  if "$RELEASE_SH" "$help_flag" >"$out_h" 2>"$err_h"; then
    if [[ -s "$err_h" ]]; then
      fail_case "help:$help_flag:stderr" "expected empty stderr" "stderr=$(cat "$err_h")"
    else
      help_txt="$(cat "$out_h")"
      help_ok=1
      for opt in "--repo" "--out-dir" "--pre" "--build" "--prefix" "--lightweight" "--allow-dirty" "--dry-run" "--allow-local-tag" "--targets"; do
        assert_contains "help:$help_flag:$opt" "$help_txt" "$opt" || help_ok=0
      done
      if [[ "$help_ok" -eq 1 ]]; then
        pass_case
      fi
    fi
  else
    fail_case "help:$help_flag:exit" "expected exit 0"
  fi
done

VAL_REPO="$TMP_DIR/val-repo"
init_cargo_git_repo "$VAL_REPO"
commit_all "$VAL_REPO" "feat: initial feature"

if run_expect_fail "dup-allow-local-tag" "$RELEASE_SH" --repo "$VAL_REPO" --allow-local-tag --allow-local-tag; then
  if assert_contains "dup-allow-local-tag:msg" "$(cat "$TMP_DIR/cmd.err")" "duplicate '--allow-local-tag' flag"; then
    pass_case
  fi
fi

# Adversarial: duplicate --allow-local-tag alongside --dry-run must still fail
if run_expect_fail "adv-dup-allow-local-tag-with-dry-run" "$RELEASE_SH" --repo "$VAL_REPO" --dry-run --allow-local-tag --allow-local-tag; then
  pass_case
fi

# Adversarial: --allow-local-tag=true is invalid for a boolean flag
if run_expect_fail "adv-allow-local-tag-equals" "$RELEASE_SH" --repo "$VAL_REPO" --allow-local-tag=true; then
  pass_case
fi

# ==============================================================================
# 3. Local guardrail enforcement & bypass (--dry-run, --allow-local-tag, CI=true)
# ==============================================================================
FORBID_CARGO="$TMP_DIR/forbid-cargo"
FORBID_LOG="$TMP_DIR/forbid-cargo.log"
make_forbid_cargo "$FORBID_CARGO" "$FORBID_LOG"

GUARD_REPO="$TMP_DIR/guard-repo"
init_cargo_git_repo "$GUARD_REPO"
commit_all "$GUARD_REPO" "feat: bump worthy feature"

# 3a. Local non-dry-run without CI=true and without --allow-local-tag must fail cleanly
if run_expect_fail "guardrail-local-blocked" env -u CI GIT_SEMVER_BIN="$BIN" CARGO_BIN="$FORBID_CARGO" RUSTUP_BIN="" "$RELEASE_SH" --repo "$GUARD_REPO"; then
  err_txt="$(cat "$TMP_DIR/cmd.err")"
  guard_ok=1
  if [[ "$err_txt" != error:* ]]; then
    fail_case "guardrail-local:prefix" "expected stderr to start with 'error:'" "stderr=$err_txt"
    guard_ok=0
  fi
  assert_contains "guardrail-local:main" "$err_txt" "main" || guard_ok=0
  assert_contains "guardrail-local:dry-run" "$err_txt" "--dry-run" || guard_ok=0
  assert_contains "guardrail-local:allow-local-tag" "$err_txt" "--allow-local-tag" || guard_ok=0
  if [[ -n "$(git -C "$GUARD_REPO" tag -l)" || -d "$GUARD_REPO/dist" || -s "$FORBID_LOG" ]]; then
    fail_case "guardrail-local:no-side-effects" "created tag, dist/, or invoked cargo"
    guard_ok=0
  fi
  if [[ "$guard_ok" -eq 1 ]]; then
    pass_case
  fi
fi

# 3b. Adversarial: non-"true" CI values (CI=false, CI=1, CI="") must still be blocked by guardrail
for ci_val in "false" "1" ""; do
  : > "$FORBID_LOG"
  if run_expect_fail "adv-guardrail-ci-${ci_val:-empty}" env CI="$ci_val" GIT_SEMVER_BIN="$BIN" CARGO_BIN="$FORBID_CARGO" RUSTUP_BIN="" "$RELEASE_SH" --repo "$GUARD_REPO"; then
    if [[ -n "$(git -C "$GUARD_REPO" tag -l)" || -d "$GUARD_REPO/dist" || -s "$FORBID_LOG" ]]; then
      fail_case "adv-guardrail-ci-${ci_val:-empty}:no-side-effects" "created tag, dist/, or invoked cargo"
    else
      pass_case
    fi
  fi
done

# 3c. Local --dry-run succeeds without CI=true and without --allow-local-tag
: > "$FORBID_LOG"
if env -u CI GIT_SEMVER_BIN="$BIN" CARGO_BIN="$FORBID_CARGO" RUSTUP_BIN="" \
  "$RELEASE_SH" --repo "$GUARD_REPO" --dry-run >"$TMP_DIR/dry.out" 2>"$TMP_DIR/dry.err"; then
  dry_txt="$(cat "$TMP_DIR/dry.out")"
  dry_ok=1
  assert_contains "dry-run:tag" "$dry_txt" "Tag: v0.1.0" || dry_ok=0
  assert_contains "dry-run:version" "$dry_txt" "Version: 0.1.0" || dry_ok=0
  assert_contains "dry-run:plan" "$dry_txt" "PLAN $HOST_TRIPLE" || dry_ok=0
  assert_contains "dry-run:changelog" "$dry_txt" "bump worthy feature" || dry_ok=0
  if [[ -n "$(git -C "$GUARD_REPO" tag -l)" || -d "$GUARD_REPO/dist" || -s "$FORBID_LOG" ]]; then
    fail_case "dry-run:no-side-effects" "dry-run created tags, dist/, or invoked cargo"
    dry_ok=0
  fi
  if [[ "$dry_ok" -eq 1 ]]; then
    pass_case
  fi
else
  fail_case "dry-run:exec" "local --dry-run failed" "stderr=$(cat "$TMP_DIR/dry.err")"
fi

# 3d. Adversarial: --allow-local-tag + --dry-run in both flag orders behaves as dry-run
for combo in "--allow-local-tag --dry-run" "--dry-run --allow-local-tag"; do
  : > "$FORBID_LOG"
  # shellcheck disable=SC2086
  if env -u CI GIT_SEMVER_BIN="$BIN" CARGO_BIN="$FORBID_CARGO" RUSTUP_BIN="" \
    "$RELEASE_SH" --repo "$GUARD_REPO" $combo >"$TMP_DIR/combo.out" 2>"$TMP_DIR/combo.err"; then
    if [[ -n "$(git -C "$GUARD_REPO" tag -l)" || -d "$GUARD_REPO/dist" || -s "$FORBID_LOG" ]]; then
      fail_case "adv-combo:$combo:side-effects" "created tag, dist/, or invoked cargo"
    elif assert_contains "adv-combo:$combo:plan" "$(cat "$TMP_DIR/combo.out")" "PLAN $HOST_TRIPLE"; then
      pass_case
    fi
  else
    fail_case "adv-combo:$combo:exec" "failed unexpectedly" "stderr=$(cat "$TMP_DIR/combo.err")"
  fi
done

# 3e. Local release with --allow-local-tag succeeds and creates artifacts + tag
STUB_CARGO="$TMP_DIR/stub-cargo"
STUB_LOG="$TMP_DIR/stub-cargo.log"
make_stub_cargo "$STUB_CARGO" "$STUB_LOG"

LOCAL_TAG_REPO="$TMP_DIR/local-tag-repo"
init_cargo_git_repo "$LOCAL_TAG_REPO"
commit_all "$LOCAL_TAG_REPO" "feat: local tag release"

if env -u CI GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO" RUSTUP_BIN="" \
  "$RELEASE_SH" --repo "$LOCAL_TAG_REPO" --allow-local-tag >"$TMP_DIR/local-tag.out" 2>"$TMP_DIR/local-tag.err"; then
  stage_dir="$LOCAL_TAG_REPO/dist/v0.1.0"
  if [[ "$(git -C "$LOCAL_TAG_REPO" tag -l)" == "v0.1.0" ]] && \
     [[ -f "$stage_dir/RELEASE_NOTES.md" ]] && \
     [[ -f "$stage_dir/git-semver-v0.1.0-${HOST_TRIPLE}.tar.gz" ]] && \
     [[ -f "$stage_dir/SHA256SUMS" ]] && \
     (cd "$stage_dir" && sha256sum -c SHA256SUMS >/dev/null); then
    pass_case
  else
    fail_case "allow-local-tag:artifacts" "missing expected tag or verified artifacts"
  fi
else
  fail_case "allow-local-tag:exec" "failed with --allow-local-tag" "stderr=$(cat "$TMP_DIR/local-tag.err")"
fi

# 3f. CI=true without --allow-local-tag succeeds and creates artifacts + tag
CI_REPO="$TMP_DIR/ci-repo"
init_cargo_git_repo "$CI_REPO"
commit_all "$CI_REPO" "feat: ci release"

if env CI=true GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO" RUSTUP_BIN="" \
  "$RELEASE_SH" --repo "$CI_REPO" >"$TMP_DIR/ci.out" 2>"$TMP_DIR/ci.err"; then
  stage_dir="$CI_REPO/dist/v0.1.0"
  if [[ "$(git -C "$CI_REPO" tag -l)" == "v0.1.0" ]] && \
     [[ -f "$stage_dir/RELEASE_NOTES.md" ]] && \
     [[ -f "$stage_dir/git-semver-v0.1.0-${HOST_TRIPLE}.tar.gz" ]] && \
     [[ -f "$stage_dir/SHA256SUMS" ]] && \
     (cd "$stage_dir" && sha256sum -c SHA256SUMS >/dev/null); then
    pass_case
  else
    fail_case "ci-true:artifacts" "missing expected tag or verified artifacts"
  fi
else
  fail_case "ci-true:exec" "failed with CI=true" "stderr=$(cat "$TMP_DIR/ci.err")"
fi

# 3g. CI=true with workflow_dispatch style flags (--prefix="", --pre rc.1, --build sha.123)
CI_DISP_REPO="$TMP_DIR/ci-disp-repo"
init_cargo_git_repo "$CI_DISP_REPO"
commit_all "$CI_DISP_REPO" "feat: prerelease dispatch"
exp_tag="$("$BIN" next --repo "$CI_DISP_REPO" --pre "rc.1" --build "sha.123" --json | jq -r '.next')"

if env CI=true GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO" RUSTUP_BIN="" \
  "$RELEASE_SH" --repo "$CI_DISP_REPO" --pre "rc.1" --build "sha.123" --prefix="" >"$TMP_DIR/ci-disp.out" 2>"$TMP_DIR/ci-disp.err"; then
  stage_dir="$CI_DISP_REPO/dist/$exp_tag"
  if [[ "$(git -C "$CI_DISP_REPO" tag -l)" == "$exp_tag" ]] && \
     [[ -f "$stage_dir/RELEASE_NOTES.md" ]] && \
     [[ -f "$stage_dir/git-semver-${exp_tag}-${HOST_TRIPLE}.tar.gz" ]] && \
     (cd "$stage_dir" && sha256sum -c SHA256SUMS >/dev/null); then
    pass_case
  else
    fail_case "ci-dispatch-flags:artifacts" "expected tag $exp_tag and verified artifacts (got tags='$(git -C "$CI_DISP_REPO" tag -l)')"
  fi
else
  fail_case "ci-dispatch-flags:exec" "failed with dispatch flags" "stderr=$(cat "$TMP_DIR/ci-disp.err")"
fi

# 3h. CI=true together with --allow-local-tag succeeds cleanly
CI_BOTH_REPO="$TMP_DIR/ci-both-repo"
init_cargo_git_repo "$CI_BOTH_REPO"
commit_all "$CI_BOTH_REPO" "feat: ci and allow-local-tag together"

if env CI=true GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO" RUSTUP_BIN="" \
  "$RELEASE_SH" --repo "$CI_BOTH_REPO" --allow-local-tag >"$TMP_DIR/ci-both.out" 2>"$TMP_DIR/ci-both.err"; then
  if [[ "$(git -C "$CI_BOTH_REPO" tag -l)" == "v0.1.0" ]] && \
     (cd "$CI_BOTH_REPO/dist/v0.1.0" && sha256sum -c SHA256SUMS >/dev/null); then
    pass_case
  else
    fail_case "ci-and-allow-local-tag:artifacts" "expected tag v0.1.0 and valid SHA256SUMS"
  fi
else
  fail_case "ci-and-allow-local-tag:exec" "failed with both CI=true and --allow-local-tag" "stderr=$(cat "$TMP_DIR/ci-both.err")"
fi

# ==============================================================================
# 4. workflows/release.yml structural, trigger, job, and shell-injection checks
# ==============================================================================
wf_txt="$(cat "$WORKFLOW_YML")"
wf_ok=1

for req_wf in \
  "name: Release" \
  "push:" \
  "main" \
  "workflow_dispatch:" \
  "contents: write" \
  "group: release-main" \
  "cancel-in-progress: false" \
  "plan-and-tag:" \
  "build-matrix:" \
  "publish-release:" \
  "ubuntu-latest" \
  "ubuntu-24.04-arm" \
  "macos-latest" \
  "windows-latest" \
  "x86_64-unknown-linux-gnu" \
  "x86_64-unknown-linux-musl" \
  "aarch64-unknown-linux-gnu" \
  "x86_64-apple-darwin" \
  "aarch64-apple-darwin" \
  "x86_64-pc-windows-msvc" \
  "musl-tools" \
  "actions/checkout@v4" \
  "fetch-depth: 0" \
  "fetch-tags: true" \
  "dtolnay/rust-toolchain@stable" \
  "rustfmt" \
  "clippy" \
  "cargo build --release --locked" \
  "next" \
  "--json" \
  "jq" \
  "github-actions[bot]" \
  "41898282+github-actions[bot]@users.noreply.github.com" \
  "tools/release.sh" \
  "--dry-run" \
  "refs/tags/" \
  "actions/upload-artifact@v4" \
  "actions/download-artifact@v4" \
  "release-notes" \
  "RELEASE_NOTES.md" \
  "should_release" \
  "inputs.dry_run != true" \
  "fail-fast: false" \
  "github.sha" \
  "Compress-Archive" \
  "merge-multiple: true" \
  "LC_ALL=C" \
  "SHA256SUMS" \
  "sha256sum -c SHA256SUMS" \
  "GH_TOKEN" \
  "GH_REPO" \
  "gh release view" \
  "gh release edit" \
  "gh release upload" \
  "--clobber" \
  "gh release create" \
  "--notes-file" \
  "--prerelease"; do
  assert_contains "workflow:$req_wf" "$wf_txt" "$req_wf" || wf_ok=0
done

# Verify workflow_dispatch inputs and plan-and-tag outputs/skip behavior
for extra_wf in \
  "default: 'v'" \
  "type: boolean" \
  "default: false" \
  "should_release=false" \
  "should_release=true" \
  "GITHUB_OUTPUT" \
  "GITHUB_STEP_SUMMARY" \
  "CARGO_TARGET_DIR" \
  "/tmp/cargo-target-\$(id -u)" \
  "git-semver-*.tar.gz" \
  "git-semver-*.zip"; do
  assert_contains "workflow:$extra_wf" "$wf_txt" "$extra_wf" || wf_ok=0
done

# Ensure no tag-push trigger loop under `on:`
if awk '
  /^on:/ { in_on=1; next }
  in_on && /^[^[:space:]#]/ { in_on=0 }
  in_on && /^[[:space:]]+tags:/ { found=1 }
  END { exit(found ? 0 : 1) }
' "$WORKFLOW_YML"; then
  fail_case "workflow:no-tag-trigger" "workflows/release.yml must not trigger on tag pushes"
  wf_ok=0
fi

# Shell-injection hygiene: no ${{ inputs.* }}, ${{ matrix.* }}, ${{ needs.* }}, or ${{ github.event.* }} inside any run: block
inj_hits="$(awk '
  function indent_of(s) {
    match(s, /^[[:space:]]*/)
    return RLENGTH
  }
  {
    line = $0
    if (line ~ /^[[:space:]]*(#|$)/) next
    ind = indent_of(line)
    if (in_run && ind <= run_ind) {
      in_run = 0
    }
    if (!in_run && line ~ /^[[:space:]]*(-[[:space:]]*)?run:[[:space:]]*\|?[[:space:]]*$/) {
      in_run = 1
      run_ind = ind
      next
    }
    if (!in_run && line ~ /^[[:space:]]*(-[[:space:]]*)?run:[[:space:]]+[^|]/) {
      if (line ~ /\$\{\{[[:space:]]*(inputs|matrix|needs|github\.event)\./) {
        printf "%d: %s\n", NR, line
      }
      next
    }
    if (in_run) {
      if (line ~ /\$\{\{[[:space:]]*(inputs|matrix|needs|github\.event)\./) {
        printf "%d: %s\n", NR, line
      }
    }
  }
' "$WORKFLOW_YML")"
if [[ -n "$inj_hits" ]]; then
  fail_case "workflow:shell-injection" "found direct \${{ ... }} interpolation in run: block" "$inj_hits"
  wf_ok=0
fi

if [[ "$wf_ok" -eq 1 ]]; then
  pass_case
fi

# ==============================================================================
# 5. docs/RELEASE.md verification for WO-008 content
# ==============================================================================
doc_txt="$(cat "$RELEASE_DOC")"
doc_ok=1
for req_doc in \
  "tools/release.sh" \
  "--allow-local-tag" \
  "--dry-run" \
  "CI=true" \
  "workflows/release.yml" \
  ".github/workflows/release.yml" \
  "develop" \
  "main" \
  "bump == null" \
  "workflow_dispatch" \
  "dry_run" \
  "SHA256SUMS" \
  "sha256sum -c" \
  "shasum -a 256 -c" \
  "run-wo.sh" \
  "ship-wo.sh" \
  "pull-outbox.sh" \
  "git push"; do
  assert_contains "docs:$req_doc" "$doc_txt" "$req_doc" || doc_ok=0
done
if [[ "$doc_ok" -eq 1 ]]; then
  pass_case
fi

# ==============================================================================
# 6. CLI integration sanity: git-semver next --json returns bump: null on chores
# ==============================================================================
CHORE_REPO="$TMP_DIR/chore-repo"
init_cargo_git_repo "$CHORE_REPO"
commit_all "$CHORE_REPO" "chore: non-releasing maintenance"
next_json="$("$BIN" next --repo "$CHORE_REPO" --json)"
if [[ "$(printf '%s' "$next_json" | jq -r '.bump')" == "null" ]]; then
  pass_case
else
  fail_case "next-json-null-bump" "expected .bump == null for chore commit" "json=$next_json"
fi

if [[ "$FAIL_COUNT" -ne 0 ]]; then
  echo "WO-008 QA failed: $PASS_COUNT passed, $FAIL_COUNT failed" >&2
  exit 1
fi

echo "[acceptance] WO-008 github main release action: $PASS_COUNT checks passed"
