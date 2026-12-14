#!/usr/bin/env bash
set -euo pipefail

# Isolate test setup git commands and release script from any ambient git/CI env vars
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES CI

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
export CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"

RELEASE_SH="$REPO_ROOT/tools/release.sh"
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

for req in jq tar sha256sum rustc cargo; do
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
    println!("packaged-git-semver-ok");
}
EOF
}

commit_all() {
  local dir="$1"
  local msg="$2"
  git -C "$dir" add -A
  git -C "$dir" commit -q -m "$msg"
}

commit_touch() {
  local dir="$1"
  local file="$2"
  local msg="$3"
  mkdir -p "$(dirname "$dir/$file")"
  printf '%s\n' "$msg" >> "$dir/$file"
  git -C "$dir" add "$file"
  git -C "$dir" commit -q -m "$msg"
}

# Create a configurable stub cargo script in $1
make_stub_cargo() {
  local path="$1"
  local fail_subcmd="${2:-}"
  local log_file="${3:-/dev/null}"
  cat > "$path" <<EOF
#!/usr/bin/env bash
set -euo pipefail
subcmd="\${1:-}"
printf '%s\n' "\$*" >> "$log_file"
if [[ -n "$fail_subcmd" && "\$subcmd" == "$fail_subcmd" ]]; then
  echo "stub cargo simulated failure on \$subcmd" >&2
  exit 42
fi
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

# Create a stub rustup script reporting installed targets ($2+)
make_stub_rustup() {
  local path="$1"
  shift
  local targets="$*"
  cat > "$path" <<EOF
#!/usr/bin/env bash
set -euo pipefail
if [[ "\${1:-}" == "target" && "\${2:-}" == "list" && "\${3:-}" == "--installed" ]]; then
  for t in $targets; do
    printf '%s\n' "\$t"
  done
  exit 0
fi
exit 1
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
    return 0
  fi
  local err_txt
  err_txt="$(cat "$err_file")"
  if [[ "$err_txt" != *"error:"* ]]; then
    fail_case "$name" "expected stderr to contain 'error:'" "stderr=$err_txt"
    return 0
  fi
  pass_case
}

run_expect_nonzero() {
  local name="$1"
  shift
  local out_file="$TMP_DIR/cmd.out"
  local err_file="$TMP_DIR/cmd.err"
  local rc=0
  "$@" >"$out_file" 2>"$err_file" || rc=$?
  if [[ "$rc" -eq 0 ]]; then
    fail_case "$name" "expected non-zero exit code, got 0" "stdout=$(cat "$out_file")"
    return 0
  fi
  pass_case
}

# ==============================================================================
# 1. Static checks: script existence, permissions, syntax, line limits, docs, gitignore
# ==============================================================================
if [[ ! -f "$RELEASE_SH" || ! -x "$RELEASE_SH" ]]; then
  fail_case "release-sh-executable" "tools/release.sh missing or not executable"
else
  pass_case
fi

if bash -n "$RELEASE_SH"; then
  pass_case
else
  fail_case "release-sh-syntax" "bash -n failed on tools/release.sh"
fi

if [[ "$(wc -l < "$RELEASE_SH")" -lt 500 ]]; then
  pass_case
else
  fail_case "release-sh-lines" "tools/release.sh is >= 500 lines"
fi

# Verify all src/ and tests/ files are < 500 lines
line_limit_ok=1
while IFS= read -r -d '' f; do
  lines="$(wc -l < "$f")"
  if [[ "$lines" -ge 500 ]]; then
    fail_case "line-limit:$f" "expected < 500 lines, got $lines"
    line_limit_ok=0
  fi
done < <(find "$REPO_ROOT/src" "$REPO_ROOT/tests" -maxdepth 3 -type f -name '*.rs' -print0)
if [[ "$line_limit_ok" -eq 1 ]]; then
  pass_case
fi

# Verify .gitignore ignores dist/
if git -C "$REPO_ROOT" check-ignore -q dist/; then
  pass_case
else
  fail_case "gitignore-dist" "dist/ is not ignored by .gitignore"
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

# Verify docs/RELEASE.md exists, < 500 lines, and covers required sections
if [[ ! -f "$RELEASE_DOC" ]]; then
  fail_case "docs-release-exists" "docs/RELEASE.md is missing"
else
  if [[ "$(wc -l < "$RELEASE_DOC")" -lt 500 ]]; then
    pass_case
  else
    fail_case "docs-release-lines" "docs/RELEASE.md is >= 500 lines"
  fi
  doc_txt="$(cat "$RELEASE_DOC")"
  doc_ok=1
  for required_doc_item in \
    "tools/release.sh" \
    "SHA256SUMS" \
    "sha256sum -c" \
    "shasum -a 256 -c" \
    ".github/workflows/release.yml" \
    "x86_64-unknown-linux-gnu" \
    "x86_64-unknown-linux-musl" \
    "aarch64-unknown-linux-gnu" \
    "aarch64-unknown-linux-musl" \
    "x86_64-apple-darwin" \
    "aarch64-apple-darwin" \
    "x86_64-pc-windows-gnu" \
    "x86_64-pc-windows-msvc" \
    "run-wo.sh" \
    "ship-wo.sh" \
    "pull-outbox.sh"; do
    if ! assert_contains "docs-release:$required_doc_item" "$doc_txt" "$required_doc_item"; then
      doc_ok=0
    fi
  done
  if [[ "$doc_ok" -eq 1 ]]; then
    pass_case
  fi
fi

# ==============================================================================
# 2. --help / -h & CLI Argument Validation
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
      for opt in "--repo" "--out-dir" "--pre" "--build" "--prefix" "--lightweight" "--allow-dirty" "--dry-run" "--targets"; do
        if ! assert_contains "help:$help_flag:$opt" "$help_txt" "$opt"; then
          help_ok=0
        fi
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

run_expect_fail "arg-unknown-flag" "$RELEASE_SH" --repo "$VAL_REPO" --unknown-flag
run_expect_fail "arg-positional" "$RELEASE_SH" --repo "$VAL_REPO" extra-positional
run_expect_fail "arg-duplicate-dry-run" "$RELEASE_SH" --repo "$VAL_REPO" --dry-run --dry-run
run_expect_fail "arg-duplicate-pre" "$RELEASE_SH" --repo "$VAL_REPO" --pre a --pre b
run_expect_fail "arg-missing-val-repo" "$RELEASE_SH" --repo
run_expect_fail "arg-missing-val-targets" "$RELEASE_SH" --repo "$VAL_REPO" --targets
run_expect_fail "arg-empty-repo" "$RELEASE_SH" --repo ""
run_expect_fail "arg-empty-out-dir" "$RELEASE_SH" --repo "$VAL_REPO" --out-dir ""
run_expect_fail "arg-empty-pre" "$RELEASE_SH" --repo "$VAL_REPO" --pre ""
run_expect_fail "arg-empty-build" "$RELEASE_SH" --repo "$VAL_REPO" --build ""
run_expect_fail "arg-empty-targets" "$RELEASE_SH" --repo "$VAL_REPO" --targets ""
run_expect_fail "arg-trailing-comma-targets" "$RELEASE_SH" --repo "$VAL_REPO" --targets "${HOST_TRIPLE},"
run_expect_fail "arg-leading-comma-targets" "$RELEASE_SH" --repo "$VAL_REPO" --targets ",${HOST_TRIPLE}"
run_expect_fail "arg-nonexistent-repo" "$RELEASE_SH" --allow-local-tag --repo "$TMP_DIR/does-not-exist"

NO_CARGO_REPO="$TMP_DIR/no-cargo-repo"
mkdir -p "$NO_CARGO_REPO"
git -C "$NO_CARGO_REPO" init -q
run_expect_fail "arg-repo-no-cargo-toml" "$RELEASE_SH" --allow-local-tag --repo "$NO_CARGO_REPO"

# Adversarial: unsafe --prefix values containing /, \, or ..
run_expect_fail "unsafe-prefix-slash" env GIT_SEMVER_BIN="$BIN" "$RELEASE_SH" --allow-local-tag --repo "$VAL_REPO" --prefix "release/"
run_expect_fail "unsafe-prefix-backslash" env GIT_SEMVER_BIN="$BIN" "$RELEASE_SH" --allow-local-tag --repo "$VAL_REPO" --prefix 'v\1'
run_expect_fail "unsafe-prefix-dotdot" env GIT_SEMVER_BIN="$BIN" "$RELEASE_SH" --allow-local-tag --repo "$VAL_REPO" --prefix "..v"

if [[ -n "$(git -C "$VAL_REPO" tag -l)" || -d "$VAL_REPO/dist" ]]; then
  fail_case "arg-validation-no-side-effects" "argument/prefix validation created tags or dist/"
else
  pass_case
fi

# ==============================================================================
# 3. --dry-run mode & Adversarial ambient GIT_* environment hygiene
# ==============================================================================
NOOP_CARGO="$TMP_DIR/cargo-must-not-run"
make_stub_cargo "$NOOP_CARGO" "fmt" "$TMP_DIR/dry-run-cargo.log"
cat > "$NOOP_CARGO" <<'EOF'
#!/usr/bin/env bash
echo "ERROR: cargo should not be invoked during --dry-run ($*)" >&2
exit 99
EOF
chmod +x "$NOOP_CARGO"

DRY_OUT="$TMP_DIR/dry.out"
DRY_ERR="$TMP_DIR/dry.err"
if GIT_DIR="/bogus/gitdir" \
   GIT_WORK_TREE="/bogus/worktree" \
   GIT_INDEX_FILE="/bogus/index" \
   GIT_SEMVER_BIN="$BIN" \
   CARGO_BIN="$NOOP_CARGO" \
   RUSTUP_BIN="" \
   "$RELEASE_SH" --repo "$VAL_REPO" --dry-run >"$DRY_OUT" 2>"$DRY_ERR"; then
  dry_txt="$(cat "$DRY_OUT")"
  dry_ok=1
  assert_contains "dry-run:tag" "$dry_txt" "v0.1.0" || dry_ok=0
  assert_contains "dry-run:kind" "$dry_txt" "annotated" || dry_ok=0
  assert_contains "dry-run:plan-host" "$dry_txt" "PLAN $HOST_TRIPLE" || dry_ok=0
  assert_contains "dry-run:skip-cross" "$dry_txt" "SKIP " || dry_ok=0
  assert_contains "dry-run:changelog" "$dry_txt" "initial feature" || dry_ok=0
  if [[ -n "$(git -C "$VAL_REPO" tag -l)" || -d "$VAL_REPO/dist" ]]; then
    fail_case "dry-run:no-side-effects" "dry-run created tags or dist/"
    dry_ok=0
  fi
  if [[ "$dry_ok" -eq 1 ]]; then
    pass_case
  fi
else
  fail_case "dry-run:exec" "dry-run failed" "stderr=$(cat "$DRY_ERR")"
fi

# Adversarial: --flag=value syntax including empty --prefix= and unset CARGO_TARGET_DIR
EQ_OUT="$TMP_DIR/eq-dry.out"
EQ_ERR="$TMP_DIR/eq-dry.err"
if env -u CARGO_TARGET_DIR GIT_SEMVER_BIN="$BIN" CARGO_BIN="$NOOP_CARGO" RUSTUP_BIN="" \
  "$RELEASE_SH" --repo="$VAL_REPO" --out-dir="$TMP_DIR/eq-out" --prefix= --dry-run >"$EQ_OUT" 2>"$EQ_ERR"; then
  eq_txt="$(cat "$EQ_OUT")"
  if assert_contains "dry-run-eq:bare-tag" "$eq_txt" "0.1.0" && assert_not_contains "dry-run-eq:no-v-tag" "$eq_txt" "v0.1.0"; then
    if [[ ! -d "$TMP_DIR/eq-out" ]]; then
      pass_case
    else
      fail_case "dry-run-eq:no-dir" "dry-run created out-dir"
    fi
  fi
else
  fail_case "dry-run-eq:exec" "--flag=value syntax failed" "stderr=$(cat "$EQ_ERR")"
fi

# ==============================================================================
# 4. Pre-flight failures: no-bump, existing tag, existing out-dir, dirty tree, uninstalled target
# ==============================================================================
NO_BUMP_REPO="$TMP_DIR/no-bump-repo"
init_cargo_git_repo "$NO_BUMP_REPO"
commit_all "$NO_BUMP_REPO" "chore: initial chores only"
run_expect_fail "no-bump-chore-only" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$NOOP_CARGO" "$RELEASE_SH" --allow-local-tag --repo "$NO_BUMP_REPO"
if [[ -n "$(git -C "$NO_BUMP_REPO" tag -l)" || -d "$NO_BUMP_REPO/dist" ]]; then
  fail_case "no-bump-no-side-effects" "created tag or dist/"
else
  pass_case
fi

# Existing tag at HEAD -> no bump (or existing tag)
EXISTING_TAG_REPO="$TMP_DIR/existing-tag-repo"
init_cargo_git_repo "$EXISTING_TAG_REPO"
commit_all "$EXISTING_TAG_REPO" "feat: v0.1.0 work"
git -C "$EXISTING_TAG_REPO" tag -a "v0.1.0" -m "Release v0.1.0"
run_expect_fail "already-tagged-head" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$NOOP_CARGO" "$RELEASE_SH" --allow-local-tag --repo "$EXISTING_TAG_REPO"

# Tag exists for computed next version (e.g., tag v0.2.0 already exists elsewhere or on HEAD)
commit_touch "$EXISTING_TAG_REPO" "a.txt" "feat: next feature"
git -C "$EXISTING_TAG_REPO" tag -a "v0.2.0" -m "Pre-existing v0.2.0"
run_expect_fail "existing-next-tag" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$NOOP_CARGO" "$RELEASE_SH" --allow-local-tag --repo "$EXISTING_TAG_REPO"
if [[ -d "$EXISTING_TAG_REPO/dist" ]]; then
  fail_case "existing-tag-no-dist" "dist/ created on existing tag failure"
else
  pass_case
fi

# Pre-existing <out-dir>/<tag>
PREEXIST_OUT="$TMP_DIR/preexist-out"
mkdir -p "$PREEXIST_OUT/v0.1.0"
run_expect_fail "preexisting-out-dir" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$NOOP_CARGO" "$RELEASE_SH" --allow-local-tag --repo "$VAL_REPO" --out-dir "$PREEXIST_OUT"
if [[ -n "$(git -C "$VAL_REPO" tag -l)" ]]; then
  fail_case "preexisting-out-no-tag" "tag created when out-dir/tag already existed"
else
  pass_case
fi

# Uninstalled explicit --targets fails before verification/build/tagging
run_expect_fail "uninstalled-target" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$NOOP_CARGO" RUSTUP_BIN="" "$RELEASE_SH" --allow-local-tag --repo "$VAL_REPO" --targets "aarch64-apple-darwin"
if [[ -n "$(git -C "$VAL_REPO" tag -l)" || -d "$VAL_REPO/dist" ]]; then
  fail_case "uninstalled-target-no-side-effects" "created tag or dist/"
else
  pass_case
fi

# Dirty working tree without --allow-dirty vs with --allow-dirty
DIRTY_REPO="$TMP_DIR/dirty-repo"
init_cargo_git_repo "$DIRTY_REPO"
commit_all "$DIRTY_REPO" "feat: dirty test base"
echo "// dirty" >> "$DIRTY_REPO/src/main.rs"
echo "untracked" > "$DIRTY_REPO/UNTRACKED.txt"

STUB_CARGO_OK="$TMP_DIR/stub-cargo-ok"
make_stub_cargo "$STUB_CARGO_OK" "" "$TMP_DIR/stub-ok.log"

run_expect_fail "dirty-without-allow-dirty" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO_OK" "$RELEASE_SH" --allow-local-tag --repo "$DIRTY_REPO"
if [[ -n "$(git -C "$DIRTY_REPO" tag -l)" || -d "$DIRTY_REPO/dist" ]]; then
  fail_case "dirty-no-side-effects" "created tag or dist/ when dirty"
else
  pass_case
fi

if GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO_OK" RUSTUP_BIN="" "$RELEASE_SH" --allow-local-tag --repo "$DIRTY_REPO" --allow-dirty >"$TMP_DIR/dirty-ok.out" 2>"$TMP_DIR/dirty-ok.err"; then
  if [[ "$(git -C "$DIRTY_REPO" tag -l)" == "v0.1.0" && -f "$DIRTY_REPO/dist/v0.1.0/SHA256SUMS" ]]; then
    pass_case
  else
    fail_case "dirty-with-allow-dirty" "expected tag v0.1.0 and dist/v0.1.0/SHA256SUMS"
  fi
else
  fail_case "dirty-with-allow-dirty" "failed with --allow-dirty" "stderr=$(cat "$TMP_DIR/dirty-ok.err")"
fi

# ==============================================================================
# 5. Rollback safety on cargo fmt / clippy / test / build failure
# ==============================================================================
for fail_stage in fmt clippy test build; do
  RB_REPO="$TMP_DIR/rb-$fail_stage"
  init_cargo_git_repo "$RB_REPO"
  commit_all "$RB_REPO" "feat: rollback test $fail_stage"
  STUB_FAIL="$TMP_DIR/stub-fail-$fail_stage"
  make_stub_cargo "$STUB_FAIL" "$fail_stage"
  run_expect_nonzero "rollback-$fail_stage" env GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_FAIL" RUSTUP_BIN="" "$RELEASE_SH" --allow-local-tag --repo "$RB_REPO"
  if [[ -n "$(git -C "$RB_REPO" tag -l)" || -d "$RB_REPO/dist/v0.1.0" ]]; then
    fail_case "rollback-$fail_stage:clean" "left tag or dist/v0.1.0 behind on $fail_stage failure"
  else
    pass_case
  fi
done

# ==============================================================================
# 6. Flag forwarding (--pre, --build, --prefix "", --lightweight, --out-dir with spaces) + sysroot fallback
# ==============================================================================
FWD_REPO="$TMP_DIR/fwd-repo"
init_cargo_git_repo "$FWD_REPO"
commit_all "$FWD_REPO" "feat: initial release"
commit_touch "$FWD_REPO" "notes.txt" "fix: handle edge case"

SPACE_OUT="$TMP_DIR/out dir with spaces"
EXPECTED_TAG="$( "$BIN" next --repo "$FWD_REPO" --pre rc.1 --build sha.99 --json | jq -r '.next' )"

if GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO_OK" RUSTUP_BIN="" \
  "$RELEASE_SH" --allow-local-tag --repo "$FWD_REPO" --out-dir "$SPACE_OUT" --pre rc.1 --build sha.99 --prefix "" --lightweight >"$TMP_DIR/fwd.out" 2>"$TMP_DIR/fwd.err"; then
  fwd_ok=1
  if [[ "$(git -C "$FWD_REPO" tag -l)" != "$EXPECTED_TAG" ]]; then
    fail_case "fwd:tag-name" "expected tag '$EXPECTED_TAG', got '$(git -C "$FWD_REPO" tag -l)'"
    fwd_ok=0
  fi
  if [[ "$(git -C "$FWD_REPO" cat-file -t "$EXPECTED_TAG")" != "commit" ]]; then
    fail_case "fwd:lightweight-kind" "expected lightweight tag (commit object)"
    fwd_ok=0
  fi
  stage_dir="$SPACE_OUT/$EXPECTED_TAG"
  tarball="$stage_dir/git-semver-${EXPECTED_TAG}-${HOST_TRIPLE}.tar.gz"
  if [[ ! -f "$stage_dir/RELEASE_NOTES.md" || ! -f "$tarball" || ! -f "$stage_dir/SHA256SUMS" ]]; then
    fail_case "fwd:artifacts" "missing expected artifacts in $stage_dir"
    fwd_ok=0
  else
    if ! (cd "$stage_dir" && sha256sum -c SHA256SUMS >/dev/null); then
      fail_case "fwd:sha256sum" "sha256sum -c SHA256SUMS failed"
      fwd_ok=0
    fi
    # Check LC_ALL=C sorting of SHA256SUMS filenames
    actual_order="$(awk '{print $2}' "$stage_dir/SHA256SUMS")"
    sorted_order="$(printf '%s\n' "$actual_order" | LC_ALL=C sort)"
    if [[ "$actual_order" != "$sorted_order" ]]; then
      fail_case "fwd:sha256-order" "SHA256SUMS not sorted in LC_ALL=C order"
      fwd_ok=0
    fi
    notes_txt="$(cat "$stage_dir/RELEASE_NOTES.md")"
    assert_contains "fwd:notes-header" "$notes_txt" "# Release $EXPECTED_TAG" || fwd_ok=0
    assert_contains "fwd:notes-feat" "$notes_txt" "initial release" || fwd_ok=0
    assert_contains "fwd:notes-fix" "$notes_txt" "handle edge case" || fwd_ok=0
  fi
  if [[ "$fwd_ok" -eq 1 ]]; then
    pass_case
  fi
else
  fail_case "fwd:exec" "flag forwarding release failed" "stderr=$(cat "$TMP_DIR/fwd.err")"
fi

# ==============================================================================
# 7. Windows target packaging (.zip when zip exists, and .tar.gz fallback without zip)
# ==============================================================================
WIN_REPO="$TMP_DIR/win-repo"
init_cargo_git_repo "$WIN_REPO"
commit_all "$WIN_REPO" "feat: windows packaging test"
STUB_RUSTUP="$TMP_DIR/stub-rustup"
make_stub_rustup "$STUB_RUSTUP" "$HOST_TRIPLE" "x86_64-pc-windows-gnu"

if GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO_OK" RUSTUP_BIN="$STUB_RUSTUP" \
  "$RELEASE_SH" --allow-local-tag --repo "$WIN_REPO" --targets "x86_64-pc-windows-gnu" >"$TMP_DIR/win.out" 2>"$TMP_DIR/win.err"; then
  win_stage="$WIN_REPO/dist/v0.1.0"
  win_zip="$win_stage/git-semver-v0.1.0-x86_64-pc-windows-gnu.zip"
  if [[ ! -f "$win_zip" ]]; then
    fail_case "win-zip:exists" "expected $win_zip to exist"
  elif ! (cd "$win_stage" && sha256sum -c SHA256SUMS >/dev/null); then
    fail_case "win-zip:sha256" "sha256sum -c SHA256SUMS failed for Windows zip"
  elif ! grep -qF "git-semver-v0.1.0-x86_64-pc-windows-gnu.zip" "$win_stage/SHA256SUMS"; then
    fail_case "win-zip:sums-entry" "SHA256SUMS missing zip entry"
  elif ! grep -aF "git-semver-v0.1.0-x86_64-pc-windows-gnu/git-semver.exe" "$win_zip" >/dev/null || \
       ! grep -aF "git-semver-v0.1.0-x86_64-pc-windows-gnu/RELEASE_NOTES.md" "$win_zip" >/dev/null; then
    fail_case "win-zip:contents" "zip missing git-semver.exe or RELEASE_NOTES.md"
  else
    pass_case
  fi
else
  fail_case "win-zip:exec" "Windows target release failed" "stderr=$(cat "$TMP_DIR/win.err")"
fi

# Adversarial: Windows target fallback to .tar.gz when zip is unavailable on PATH
NO_ZIP_BIN="$TMP_DIR/no-zip-bin"
mkdir -p "$NO_ZIP_BIN"
for cmd in bash sh env dirname basename mkdir mktemp rm mv cp cat sed awk grep sort tr wc tail head touch chmod id jq tar gzip sha256sum git rustc cargo; do
  if cmd_path="$(command -v "$cmd" 2>/dev/null)"; then
    ln -sf "$cmd_path" "$NO_ZIP_BIN/$cmd"
  fi
done
WIN_FALLBACK_REPO="$TMP_DIR/win-fallback-repo"
init_cargo_git_repo "$WIN_FALLBACK_REPO"
commit_all "$WIN_FALLBACK_REPO" "feat: windows tar fallback"

if PATH="$NO_ZIP_BIN" GIT_SEMVER_BIN="$BIN" CARGO_BIN="$STUB_CARGO_OK" RUSTUP_BIN="$STUB_RUSTUP" \
  "$RELEASE_SH" --allow-local-tag --repo "$WIN_FALLBACK_REPO" --targets "x86_64-pc-windows-gnu" >"$TMP_DIR/win-fb.out" 2>"$TMP_DIR/win-fb.err"; then
  fb_stage="$WIN_FALLBACK_REPO/dist/v0.1.0"
  fb_tgz="$fb_stage/git-semver-v0.1.0-x86_64-pc-windows-gnu.tar.gz"
  if [[ -f "$fb_tgz" && -s "$TMP_DIR/win-fb.err" ]] && (cd "$fb_stage" && sha256sum -c SHA256SUMS >/dev/null); then
    pass_case
  else
    fail_case "win-zip-fallback" "expected .tar.gz fallback with notice on stderr and valid SHA256SUMS"
  fi
else
  fail_case "win-zip-fallback:exec" "Windows fallback release failed" "stderr=$(cat "$TMP_DIR/win-fb.err")"
fi

# ==============================================================================
# 8. Real end-to-end host build, no git push to remote, & packaged binary execution
# ==============================================================================
E2E_REMOTE="$TMP_DIR/e2e-remote.git"
git init --bare -q "$E2E_REMOTE"

E2E_REPO="$TMP_DIR/e2e-repo"
init_cargo_git_repo "$E2E_REPO" "0.1.0"
cargo generate-lockfile --manifest-path "$E2E_REPO/Cargo.toml" --quiet
commit_all "$E2E_REPO" "feat: real host release build"
git -C "$E2E_REPO" remote add origin "$E2E_REMOTE"
cargo_toml_before="$(cat "$E2E_REPO/Cargo.toml")"

if GIT_SEMVER_BIN="$BIN" RUSTUP_BIN="" "$RELEASE_SH" --allow-local-tag --repo "$E2E_REPO" >"$TMP_DIR/e2e.out" 2>"$TMP_DIR/e2e.err"; then
  e2e_ok=1
  if [[ "$(cat "$E2E_REPO/Cargo.toml")" != "$cargo_toml_before" ]]; then
    fail_case "e2e:cargo-toml-unchanged" "Cargo.toml was modified by release.sh"
    e2e_ok=0
  fi
  if [[ "$(git -C "$E2E_REPO" tag -l)" != "v0.1.0" ]]; then
    fail_case "e2e:tag" "expected tag v0.1.0"
    e2e_ok=0
  fi
  if [[ "$(git -C "$E2E_REPO" cat-file -t v0.1.0)" != "tag" ]]; then
    fail_case "e2e:annotated-tag" "expected annotated tag"
    e2e_ok=0
  fi
  e2e_stage="$E2E_REPO/dist/v0.1.0"
  e2e_tgz="$e2e_stage/git-semver-v0.1.0-${HOST_TRIPLE}.tar.gz"
  if [[ ! -f "$e2e_stage/RELEASE_NOTES.md" || ! -f "$e2e_tgz" || ! -f "$e2e_stage/SHA256SUMS" ]]; then
    fail_case "e2e:artifacts" "missing expected staged artifacts"
    e2e_ok=0
  else
    if ! (cd "$e2e_stage" && sha256sum -c SHA256SUMS >/dev/null); then
      fail_case "e2e:sha256sum" "sha256sum -c failed"
      e2e_ok=0
    fi
    extract_dir="$TMP_DIR/e2e-extract"
    mkdir -p "$extract_dir"
    tar -xzf "$e2e_tgz" -C "$extract_dir"
    packaged_bin="$extract_dir/git-semver-v0.1.0-${HOST_TRIPLE}/git-semver"
    packaged_notes="$extract_dir/git-semver-v0.1.0-${HOST_TRIPLE}/RELEASE_NOTES.md"
    if [[ ! -x "$packaged_bin" || ! -f "$packaged_notes" ]]; then
      fail_case "e2e:tar-contents" "extracted tarball missing executable binary or RELEASE_NOTES.md"
      e2e_ok=0
    else
      bin_out="$("$packaged_bin")"
      if [[ "$bin_out" != "packaged-git-semver-ok" ]]; then
        fail_case "e2e:run-packaged-bin" "unexpected packaged binary output: $bin_out"
        e2e_ok=0
      fi
    fi
  fi
  e2e_stdout="$(cat "$TMP_DIR/e2e.out")"
  assert_contains "e2e:skip-notice" "$e2e_stdout" "SKIP " || e2e_ok=0
  if [[ -n "$(git -C "$E2E_REMOTE" tag -l)" ]]; then
    fail_case "e2e:no-git-push" "expected remote origin to remain untagged"
    e2e_ok=0
  fi
  if [[ "$e2e_ok" -eq 1 ]]; then
    pass_case
  fi
else
  fail_case "e2e:exec" "real host e2e release failed" "stderr=$(cat "$TMP_DIR/e2e.err")"
fi

if [[ "$FAIL_COUNT" -ne 0 ]]; then
  echo "WO-007 QA failed: $PASS_COUNT passed, $FAIL_COUNT failed" >&2
  exit 1
fi

echo "[acceptance] WO-007 release automation: $PASS_COUNT checks passed"
