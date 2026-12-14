#!/usr/bin/env bash
set -euo pipefail

# Isolate test setup git commands from any ambient git env vars (e.g. GIT_INDEX_FILE)
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
export CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

# Build the binary using the per-UID target directory
cargo build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet
BIN="$CARGO_TARGET_DIR/debug/git-semver"

if [[ ! -x "$BIN" ]]; then
  echo "FAIL: built binary not found or not executable at $BIN" >&2
  exit 1
fi

PASS_COUNT=0
FAIL_COUNT=0

init_repo() {
  local dir="$1"
  mkdir -p "$dir"
  git -C "$dir" init -q
  git -C "$dir" config user.name "QA Tester"
  git -C "$dir" config user.email "qa@example.com"
  git -C "$dir" config core.hooksPath /dev/null
}

commit_file() {
  local dir="$1"
  local file="$2"
  local msg="$3"
  echo "$msg" >> "$dir/$file"
  git -C "$dir" add "$file"
  git -C "$dir" commit -q -m "$msg"
}

run_in_dir() {
  local name="$1"
  local workdir="$2"
  local expected_exit="$3"    # "0" or "nonzero"
  local expected_stdout="$4"  # exact string | substring | empty
  local mode="$5"             # exact | contains | empty
  shift 5

  local out_file="$TMP_DIR/stdout.txt"
  local err_file="$TMP_DIR/stderr.txt"
  local rc=0

  (
    cd "$workdir"
    "$BIN" "$@"
  ) >"$out_file" 2>"$err_file" || rc=$?

  local ok=1
  local reason=""

  if [[ "$expected_exit" == "0" ]]; then
    if [[ "$rc" -ne 0 ]]; then
      ok=0
      reason="expected exit 0, got $rc"
    fi
  else
    if [[ "$rc" -eq 0 ]]; then
      ok=0
      reason="expected non-zero exit, got 0"
    fi
  fi

  local actual_out actual_err
  actual_out="$(cat "$out_file")"
  actual_err="$(cat "$err_file")"

  if [[ "$ok" -eq 1 ]]; then
    case "$mode" in
      exact)
        if [[ "$actual_out" != "$expected_stdout" ]]; then
          ok=0
          reason="expected stdout '$expected_stdout', got '$actual_out'"
        elif [[ "$(wc -l < "$out_file")" -ne 1 ]]; then
          ok=0
          reason="expected single-line stdout terminated by newline, got $(wc -l < "$out_file") lines"
        fi
        ;;
      contains)
        if [[ "$actual_out" != *"$expected_stdout"* ]]; then
          ok=0
          reason="expected stdout to contain '$expected_stdout', got '$actual_out'"
        fi
        ;;
      empty)
        if [[ -n "$actual_out" ]]; then
          ok=0
          reason="expected empty stdout, got '$actual_out'"
        fi
        ;;
      *)
        echo "Internal error: unknown mode $mode" >&2
        exit 2
        ;;
    esac
  fi

  if [[ "$ok" -eq 1 ]]; then
    if [[ "$expected_exit" == "0" ]]; then
      if [[ -n "$actual_err" ]]; then
        ok=0
        reason="expected empty stderr on success, got '$actual_err'"
      fi
    else
      if [[ -z "$actual_err" ]]; then
        ok=0
        reason="expected non-empty stderr on failure, got empty"
      elif [[ "$actual_err" != error:* ]]; then
        ok=0
        reason="expected stderr to start with 'error:', got '$actual_err'"
      fi
    fi
  fi

  if [[ "$ok" -eq 1 ]]; then
    PASS_COUNT=$((PASS_COUNT + 1))
  else
    FAIL_COUNT=$((FAIL_COUNT + 1))
    echo "FAIL [$name]: $reason" >&2
    echo "  workdir: $workdir" >&2
    echo "  args: $*" >&2
    echo "  stdout: $actual_out" >&2
    echo "  stderr: $actual_err" >&2
  fi
}

check_help_line() {
  local flag="$1"
  local subcmd="$2"
  local out_file="$TMP_DIR/help_${subcmd}.txt"
  local err_file="$TMP_DIR/help_err_${subcmd}.txt"
  local rc=0
  (
    cd "$NON_GIT_DIR"
    "$BIN" "$flag"
  ) >"$out_file" 2>"$err_file" || rc=$?

  if [[ "$rc" -ne 0 || -n "$(cat "$err_file")" ]]; then
    FAIL_COUNT=$((FAIL_COUNT + 1))
    echo "FAIL [help ($flag) exit/stderr for $subcmd]: rc=$rc stderr='$(cat "$err_file")'" >&2
    return
  fi

  if grep -E "^[[:space:]]*(git-semver[[:space:]]+)?$subcmd\b.*\[--pre <id>\].*\[--build <meta>\]" "$out_file" >/dev/null || \
     grep -E "^[[:space:]]*(git-semver[[:space:]]+)?$subcmd\b.*\[--build <meta>\].*\[--pre <id>\]" "$out_file" >/dev/null; then
    PASS_COUNT=$((PASS_COUNT + 1))
  else
    FAIL_COUNT=$((FAIL_COUNT + 1))
    echo "FAIL [help ($flag) documents --pre and --build on $subcmd]:" >&2
    cat "$out_file" >&2
  fi
}

NON_GIT_DIR="$TMP_DIR/non-git"
mkdir -p "$NON_GIT_DIR"

# 1. Help output documents [--pre <id>] and [--build <meta>] on both bump and next
for flag in --help -h; do
  check_help_line "$flag" "bump"
  check_help_line "$flag" "next"
done

# 2. `bump` with --pre and/or --build
# 2a. Normal release + --pre (space, =, flag order, v-prefix, numeric id, multi-token)
run_in_dir "bump patch 1.2.3 --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch 1.2.3 --pre rc
run_in_dir "bump minor 1.2.3 --pre=beta" "$NON_GIT_DIR" 0 "1.3.0-beta.1" exact bump minor 1.2.3 --pre=beta
run_in_dir "bump major v1.2.3+old --pre alpha.beta" "$NON_GIT_DIR" 0 "2.0.0-alpha.beta.1" exact bump major v1.2.3+old --pre alpha.beta
run_in_dir "bump --pre rc patch 1.2.3" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump --pre rc patch 1.2.3
run_in_dir "bump patch --pre rc 1.2.3" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch --pre rc 1.2.3
run_in_dir "bump patch 1.2.3 --pre 0" "$NON_GIT_DIR" 0 "1.2.4-0.1" exact bump patch 1.2.3 --pre 0

# 2b. Same-channel pre-release increment
run_in_dir "bump patch 1.2.4-rc.1 --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.2" exact bump patch 1.2.4-rc.1 --pre rc
run_in_dir "bump patch 1.2.4-rc.0 --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch 1.2.4-rc.0 --pre rc
run_in_dir "bump minor 1.2.0-rc.1 --pre rc" "$NON_GIT_DIR" 0 "1.2.0-rc.2" exact bump minor 1.2.0-rc.1 --pre rc
run_in_dir "bump major 2.0.0-rc.1 --pre rc" "$NON_GIT_DIR" 0 "2.0.0-rc.2" exact bump major 2.0.0-rc.1 --pre rc
run_in_dir "bump patch 1.2.4-alpha.beta.1 --pre alpha.beta" "$NON_GIT_DIR" 0 "1.2.4-alpha.beta.2" exact bump patch 1.2.4-alpha.beta.1 --pre alpha.beta
run_in_dir "bump patch 0.0.0-alpha.1 --pre alpha" "$NON_GIT_DIR" 0 "0.0.0-alpha.2" exact bump patch 0.0.0-alpha.1 --pre alpha
run_in_dir "bump minor 0.0.0-alpha.1 --pre alpha" "$NON_GIT_DIR" 0 "0.0.0-alpha.2" exact bump minor 0.0.0-alpha.1 --pre alpha
run_in_dir "bump major 0.0.0-alpha.1 --pre alpha" "$NON_GIT_DIR" 0 "0.0.0-alpha.2" exact bump major 0.0.0-alpha.1 --pre alpha

# 2c. Bare-channel advance
run_in_dir "bump patch 1.2.4-rc --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch 1.2.4-rc --pre rc
run_in_dir "bump patch 1.2.4-alpha.beta --pre alpha.beta" "$NON_GIT_DIR" 0 "1.2.4-alpha.beta.1" exact bump patch 1.2.4-alpha.beta --pre alpha.beta

# 2d. Channel switch and non-matching suffix reset
run_in_dir "bump patch 1.2.4-alpha.2 --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch 1.2.4-alpha.2 --pre rc
run_in_dir "bump patch 1.2.4-rc.1.2 --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch 1.2.4-rc.1.2 --pre rc
run_in_dir "bump patch 1.2.4-rc.beta --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact bump patch 1.2.4-rc.beta --pre rc

# 2e. Higher-bump reset
run_in_dir "bump minor 1.2.3-rc.1 --pre rc" "$NON_GIT_DIR" 0 "1.3.0-rc.1" exact bump minor 1.2.3-rc.1 --pre rc
run_in_dir "bump major 1.2.0-rc.1 --pre rc" "$NON_GIT_DIR" 0 "2.0.0-rc.1" exact bump major 1.2.0-rc.1 --pre rc
run_in_dir "bump major 1.0.1-rc.1 --pre rc" "$NON_GIT_DIR" 0 "2.0.0-rc.1" exact bump major 1.0.1-rc.1 --pre rc

# 2f. Build metadata only (graduating/incrementing + stripping old build)
run_in_dir "bump patch 1.2.3+old --build 001" "$NON_GIT_DIR" 0 "1.2.4+001" exact bump patch 1.2.3+old --build 001
run_in_dir "bump patch 1.2.3-rc.1+old --build=sha.001" "$NON_GIT_DIR" 0 "1.2.3+sha.001" exact bump patch 1.2.3-rc.1+old --build=sha.001
run_in_dir "bump minor 1.2.0-rc.1+old --build 001" "$NON_GIT_DIR" 0 "1.2.0+001" exact bump minor 1.2.0-rc.1+old --build 001
run_in_dir "bump major 2.0.0-rc.1+old --build 001" "$NON_GIT_DIR" 0 "2.0.0+001" exact bump major 2.0.0-rc.1+old --build 001

# 2g. Combined --pre and --build
run_in_dir "bump patch 1.2.4-rc.1+old --pre rc --build sha.01" "$NON_GIT_DIR" 0 "1.2.4-rc.2+sha.01" exact bump patch 1.2.4-rc.1+old --pre rc --build sha.01
run_in_dir "bump --build=20261214.001 minor 1.2.3 --pre=rc" "$NON_GIT_DIR" 0 "1.3.0-rc.1+20261214.001" exact bump --build=20261214.001 minor 1.2.3 --pre=rc
run_in_dir "bump patch 1.2.4-rc.1+old --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.2" exact bump patch 1.2.4-rc.1+old --pre rc
run_in_dir "bump patch --build 001 v1.2.3 --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1+001" exact bump patch --build 001 v1.2.3 --pre rc

# 2h. Leading-hyphen identifiers via `=` form
run_in_dir "bump patch 1.2.3 --pre=- --build=-1" "$NON_GIT_DIR" 0 "1.2.4--.1+-1" exact bump patch 1.2.3 --pre=- --build=-1
run_in_dir "bump patch 1.2.4--.1 --pre=-" "$NON_GIT_DIR" 0 "1.2.4--.2" exact bump patch 1.2.4--.1 --pre=-

# 3. `next` with --pre and/or --build
# 3a. Untagged repo with bumping commits
REPO_UNTAGGED="$TMP_DIR/repo-untagged"
init_repo "$REPO_UNTAGGED"
commit_file "$REPO_UNTAGGED" "a.txt" "fix: initial fix"
run_in_dir "next untagged fix + --pre alpha" "$NON_GIT_DIR" 0 "0.0.1-alpha.1" exact next --repo "$REPO_UNTAGGED" --pre alpha
run_in_dir "next untagged fix + flag permutation" "$REPO_UNTAGGED" 0 "0.0.1-alpha.1+001" exact next --build=001 --pre alpha

commit_file "$REPO_UNTAGGED" "a.txt" "feat: add capability"
run_in_dir "next untagged feat + --pre rc --build 001" "$NON_GIT_DIR" 0 "0.1.0-rc.1+001" exact next --pre rc --repo="$REPO_UNTAGGED" --build 001

commit_file "$REPO_UNTAGGED" "a.txt" "feat!: breaking change"
run_in_dir "next untagged feat! + --build sha.1" "$NON_GIT_DIR" 0 "1.0.0+sha.1" exact next --build sha.1 --repo "$REPO_UNTAGGED"

# 3b. Tagged normal release v1.2.3 with commits since tag
REPO_TAGGED_FIX="$TMP_DIR/repo-tagged-fix"
init_repo "$REPO_TAGGED_FIX"
commit_file "$REPO_TAGGED_FIX" "a.txt" "init"
git -C "$REPO_TAGGED_FIX" tag "v1.2.3"
commit_file "$REPO_TAGGED_FIX" "a.txt" "fix: patch bug"
run_in_dir "next v1.2.3 + fix + --pre rc" "$NON_GIT_DIR" 0 "1.2.4-rc.1" exact next --repo "$REPO_TAGGED_FIX" --pre rc

REPO_TAGGED_FEAT="$TMP_DIR/repo-tagged-feat"
init_repo "$REPO_TAGGED_FEAT"
commit_file "$REPO_TAGGED_FEAT" "a.txt" "init"
git -C "$REPO_TAGGED_FEAT" tag "v1.2.3"
commit_file "$REPO_TAGGED_FEAT" "a.txt" "feat: new feature"
run_in_dir "next v1.2.3 + feat + --pre beta --build 001" "$NON_GIT_DIR" 0 "1.3.0-beta.1+001" exact next --pre=beta --build=001 --repo="$REPO_TAGGED_FEAT"

REPO_TAGGED_BRK="$TMP_DIR/repo-tagged-brk"
init_repo "$REPO_TAGGED_BRK"
commit_file "$REPO_TAGGED_BRK" "a.txt" "init"
git -C "$REPO_TAGGED_BRK" tag "v1.2.3"
commit_file "$REPO_TAGGED_BRK" "a.txt" "refactor!: drop old api"
run_in_dir "next v1.2.3 + breaking + --pre rc" "$NON_GIT_DIR" 0 "2.0.0-rc.1" exact next --repo "$REPO_TAGGED_BRK" --pre rc

# 3c. Tagged pre-release v1.2.0-rc.1+old with commits since tag
REPO_PRE="$TMP_DIR/repo-pre"
init_repo "$REPO_PRE"
commit_file "$REPO_PRE" "a.txt" "init"
git -C "$REPO_PRE" tag "v1.2.0-rc.1+old"
commit_file "$REPO_PRE" "a.txt" "fix: bug"
run_in_dir "next v1.2.0-rc.1+old + fix + --pre rc" "$NON_GIT_DIR" 0 "1.2.0-rc.2" exact next --repo "$REPO_PRE" --pre rc

commit_file "$REPO_PRE" "a.txt" "feat: feature"
run_in_dir "next v1.2.0-rc.1+old + feat + --pre rc --build new.1" "$NON_GIT_DIR" 0 "1.2.0-rc.2+new.1" exact next --repo "$REPO_PRE" --pre rc --build new.1
run_in_dir "next v1.2.0-rc.1+old + feat + --pre beta" "$NON_GIT_DIR" 0 "1.2.0-beta.1" exact next --repo "$REPO_PRE" --pre beta
run_in_dir "next v1.2.0-rc.1+old + feat + --build 001 (no --pre)" "$NON_GIT_DIR" 0 "1.2.0+001" exact next --repo "$REPO_PRE" --build 001

commit_file "$REPO_PRE" "a.txt" "feat!: break"
run_in_dir "next v1.2.0-rc.1+old + feat! + --pre rc" "$NON_GIT_DIR" 0 "2.0.0-rc.1" exact next --repo "$REPO_PRE" --pre rc

# 3d. No-bump cases (`None`): current canonical version returned unchanged
REPO_UNBORN="$TMP_DIR/repo-unborn"
init_repo "$REPO_UNBORN"
run_in_dir "next unborn HEAD + --pre --build -> 0.0.0" "$NON_GIT_DIR" 0 "0.0.0" exact next --repo "$REPO_UNBORN" --pre rc --build sha.1

REPO_NO_COMMITS="$TMP_DIR/repo-no-commits"
init_repo "$REPO_NO_COMMITS"
commit_file "$REPO_NO_COMMITS" "a.txt" "feat: init"
git -C "$REPO_NO_COMMITS" tag "v1.2.3+old"
run_in_dir "next zero commits since v1.2.3+old + --pre --build -> 1.2.3+old" "$NON_GIT_DIR" 0 "1.2.3+old" exact next --repo "$REPO_NO_COMMITS" --pre rc --build sha.1

commit_file "$REPO_NO_COMMITS" "a.txt" "docs: update readme"
commit_file "$REPO_NO_COMMITS" "a.txt" "chore: tidy"
run_in_dir "next only docs/chore after v1.2.3+old + --pre --build -> 1.2.3+old" "$NON_GIT_DIR" 0 "1.2.3+old" exact next --repo "$REPO_NO_COMMITS" --pre rc --build sha.1

REPO_PRE_NOBUMP="$TMP_DIR/repo-pre-nobump"
init_repo "$REPO_PRE_NOBUMP"
commit_file "$REPO_PRE_NOBUMP" "a.txt" "init"
git -C "$REPO_PRE_NOBUMP" tag "v1.2.0-rc.1+old"
commit_file "$REPO_PRE_NOBUMP" "a.txt" "docs: notes"
commit_file "$REPO_PRE_NOBUMP" "a.txt" "chore: clean"
run_in_dir "next only docs/chore after v1.2.0-rc.1+old + --pre --build -> 1.2.0-rc.1+old" "$NON_GIT_DIR" 0 "1.2.0-rc.1+old" exact next --repo "$REPO_PRE_NOBUMP" --pre rc --build sha.1

# 4. Strict argument validation & error cases
# 4a. Missing or empty flag values
run_in_dir "bump missing --pre value" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre
run_in_dir "bump empty --pre= value" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre=
run_in_dir "bump empty --pre '' value" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre ""
run_in_dir "bump missing --build value" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --build
run_in_dir "bump empty --build= value" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --build=
run_in_dir "bump empty --build '' value" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --build ""

run_in_dir "next missing --pre value" "$REPO_UNBORN" nonzero "" empty next --pre
run_in_dir "next empty --pre= value" "$REPO_UNBORN" nonzero "" empty next --pre=
run_in_dir "next empty --pre '' value" "$REPO_UNBORN" nonzero "" empty next --pre ""
run_in_dir "next missing --build value" "$REPO_UNBORN" nonzero "" empty next --build
run_in_dir "next empty --build= value" "$REPO_UNBORN" nonzero "" empty next --build=
run_in_dir "next empty --build '' value" "$REPO_UNBORN" nonzero "" empty next --build ""

# 4b. Space-separated --pre / --build followed by token starting with '-'
run_in_dir "bump --pre followed by --build" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre --build
run_in_dir "bump --pre followed by -h" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre -h
run_in_dir "bump --build followed by -1" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --build -1
run_in_dir "next --build followed by --repo" "$REPO_UNBORN" nonzero "" empty next --build --repo .
run_in_dir "next --pre followed by -alpha" "$REPO_UNBORN" nonzero "" empty next --pre -alpha

# 4c. Duplicate flags across space and '=' forms
run_in_dir "bump duplicate --pre space" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre a --pre b
run_in_dir "bump duplicate --pre =" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre=a --pre=b
run_in_dir "bump duplicate --pre mixed" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre a --pre=b
run_in_dir "bump duplicate --build mixed" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --build a --build=b
run_in_dir "next duplicate --pre mixed" "$REPO_UNBORN" nonzero "" empty next --pre a --pre=b
run_in_dir "next duplicate --build space" "$REPO_UNBORN" nonzero "" empty next --build a --build b
run_in_dir "next duplicate --repo mixed" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_UNBORN" "--repo=$REPO_NO_COMMITS"

# 4d. Invalid SemVer identifiers in --pre and --build (including up-front validation on unborn/no-bump repo)
invalid_pre_ids=(
  "01"
  "rc.01"
  ".rc"
  "rc."
  "a..b"
  "rc_1"
  "rc+1"
  " rc"
  "rc "
  "18446744073709551616"
  "α"
)
for bad_pre in "${invalid_pre_ids[@]}"; do
  run_in_dir "bump invalid --pre '$bad_pre'" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 "--pre=$bad_pre"
  run_in_dir "next invalid --pre '$bad_pre' on unborn repo" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_UNBORN" "--pre=$bad_pre"
  run_in_dir "next invalid --pre '$bad_pre' on no-bump repo" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_NO_COMMITS" "--pre=$bad_pre"
done

invalid_build_ids=(
  ".1"
  "1."
  "a..b"
  "build_1"
  "a+b"
  "build\$1"
  " 001"
  "001 "
  "α"
)
for bad_build in "${invalid_build_ids[@]}"; do
  run_in_dir "bump invalid --build '$bad_build'" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 "--build=$bad_build"
  run_in_dir "next invalid --build '$bad_build' on unborn repo" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_UNBORN" "--build=$bad_build"
  run_in_dir "next invalid --build '$bad_build' on no-bump repo" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_NO_COMMITS" "--build=$bad_build"
done

# 4e. Overflow handling (pre-release counter u64::MAX and core u64::MAX with --pre)
run_in_dir "bump pre counter u64::MAX overflow" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.4-rc.18446744073709551615 --pre rc
run_in_dir "bump core u64::MAX overflow with --pre (patch)" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.18446744073709551615 --pre rc
run_in_dir "bump core u64::MAX overflow with --pre (major)" "$NON_GIT_DIR" nonzero "" empty bump major 18446744073709551615.0.1-rc.1 --pre rc

REPO_OVF_PRE="$TMP_DIR/repo-ovf-pre"
init_repo "$REPO_OVF_PRE"
commit_file "$REPO_OVF_PRE" "a.txt" "init"
git -C "$REPO_OVF_PRE" tag "v1.2.4-rc.18446744073709551615"
commit_file "$REPO_OVF_PRE" "a.txt" "fix: increment overflowing pre counter"
run_in_dir "next pre counter u64::MAX overflow" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_OVF_PRE" --pre rc

# 4f. Missing/extra positional args and unknown/unsupported flags
run_in_dir "bump --pre rc patch (missing version)" "$NON_GIT_DIR" nonzero "" empty bump --pre rc patch
run_in_dir "bump --pre rc (missing kind and version)" "$NON_GIT_DIR" nonzero "" empty bump --pre rc
run_in_dir "bump extra positional arg with --pre" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 extra --pre rc
run_in_dir "next extra positional arg with --pre" "$REPO_TAGGED_FIX" nonzero "" empty next --pre rc extra
run_in_dir "bump --help rejected" "$NON_GIT_DIR" nonzero "" empty bump --help
run_in_dir "bump -h rejected" "$NON_GIT_DIR" nonzero "" empty bump -h
run_in_dir "bump --repo rejected" "$NON_GIT_DIR" nonzero "" empty bump --repo "$REPO_TAGGED_FIX" patch 1.2.3
run_in_dir "next --help rejected" "$REPO_TAGGED_FIX" nonzero "" empty next --help
run_in_dir "next -h rejected" "$REPO_TAGGED_FIX" nonzero "" empty next -h
run_in_dir "next --json rejected" "$REPO_TAGGED_FIX" nonzero "" empty next --json
run_in_dir "current --pre rejected" "$REPO_TAGGED_FIX" nonzero "" empty current --pre rc
run_in_dir "current --build rejected" "$REPO_TAGGED_FIX" nonzero "" empty current --build 001
run_in_dir "parse --pre rejected" "$NON_GIT_DIR" nonzero "" empty parse --pre rc 1.2.3
run_in_dir "parse --build rejected" "$NON_GIT_DIR" nonzero "" empty parse --build 001 1.2.3

# 5. Adversarial edge-case checks
# 5a. Positional argument order must remain <kind> <version> even when flags float
run_in_dir "adversarial: bump swapped positional args with --pre" "$NON_GIT_DIR" nonzero "" empty bump 1.2.3 patch --pre rc

# 5b. Non-overflowing u64::MAX core with same-core pre increment, and channel switch away from u64::MAX pre counter
run_in_dir "adversarial: bump major u64::MAX.0.0-rc.1 --pre rc" "$NON_GIT_DIR" 0 "18446744073709551615.0.0-rc.2" exact bump major 18446744073709551615.0.0-rc.1 --pre rc
run_in_dir "adversarial: channel switch away from u64::MAX pre counter succeeds" "$NON_GIT_DIR" 0 "1.2.4-beta.1" exact bump patch 1.2.4-rc.18446744073709551615 --pre beta

# 5c. Numeric-looking alphanumeric pre-release IDs ('01a') vs numeric '0' vs invalid '00'
run_in_dir "adversarial: bump --pre 01a (valid alphanumeric)" "$NON_GIT_DIR" 0 "1.2.4-01a.1" exact bump patch 1.2.3 --pre 01a
run_in_dir "adversarial: bump 1.2.4-0.1 --pre 0 (increment numeric channel 0)" "$NON_GIT_DIR" 0 "1.2.4-0.2" exact bump patch 1.2.4-0.1 --pre 0
run_in_dir "adversarial: bump --pre 00 rejected (leading zero)" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre 00

# 5d. next on v1.2.4-rc.u64::MAX with only non-bumping commit must NOT overflow
REPO_NO_OVF_PRE="$TMP_DIR/repo-no-ovf-pre"
init_repo "$REPO_NO_OVF_PRE"
commit_file "$REPO_NO_OVF_PRE" "a.txt" "init"
git -C "$REPO_NO_OVF_PRE" tag "v1.2.4-rc.18446744073709551615"
commit_file "$REPO_NO_OVF_PRE" "a.txt" "docs: no bump"
run_in_dir "adversarial: next no-bump on u64::MAX pre tag does not overflow" "$NON_GIT_DIR" 0 "1.2.4-rc.18446744073709551615" exact next --repo "$REPO_NO_OVF_PRE" --pre rc

# 5e. Leading-hyphen identifiers in `=` form on `next`
run_in_dir "adversarial: next --pre=- --build=-1 on tagged fix" "$NON_GIT_DIR" 0 "1.2.4--.1+-1" exact next --repo "$REPO_TAGGED_FIX" --pre=- --build=-1

echo "[acceptance] wo_004_prerelease_and_build: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
