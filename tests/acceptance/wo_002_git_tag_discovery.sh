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

# Helper to create an isolated git repo with local identity and disabled system hooks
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

NON_GIT_DIR="$TMP_DIR/non-git"
mkdir -p "$NON_GIT_DIR"

# 1. Help output documents current, --repo, parse, and bump
for flag in --help -h; do
  run_in_dir "help ($flag) mentions current" "$NON_GIT_DIR" 0 "current" contains "$flag"
  run_in_dir "help ($flag) mentions --repo" "$NON_GIT_DIR" 0 "--repo" contains "$flag"
  run_in_dir "help ($flag) mentions parse" "$NON_GIT_DIR" 0 "parse" contains "$flag"
  run_in_dir "help ($flag) mentions bump" "$NON_GIT_DIR" 0 "bump" contains "$flag"
done

# 2. Unborn HEAD (newly initialized repo with zero commits) -> 0.0.0
REPO_UNBORN="$TMP_DIR/repo-unborn"
init_repo "$REPO_UNBORN"
run_in_dir "unborn HEAD via --repo <path>" "$NON_GIT_DIR" 0 "0.0.0" exact current --repo "$REPO_UNBORN"
run_in_dir "unborn HEAD via --repo=<path>" "$NON_GIT_DIR" 0 "0.0.0" exact current "--repo=$REPO_UNBORN"
run_in_dir "unborn HEAD via CWD" "$REPO_UNBORN" 0 "0.0.0" exact current

# 3. Repo with commits and no tags -> 0.0.0
REPO_NO_TAGS="$TMP_DIR/repo-no-tags"
init_repo "$REPO_NO_TAGS"
commit_file "$REPO_NO_TAGS" "a.txt" "initial commit"
run_in_dir "commits with no tags" "$NON_GIT_DIR" 0 "0.0.0" exact current --repo "$REPO_NO_TAGS"

# 4. Repo with commits and only non-SemVer tags -> 0.0.0
REPO_NON_SEMVER="$TMP_DIR/repo-non-semver"
init_repo "$REPO_NON_SEMVER"
commit_file "$REPO_NON_SEMVER" "a.txt" "c1"
git -C "$REPO_NON_SEMVER" tag "release-2026"
git -C "$REPO_NON_SEMVER" tag "v1.0"
git -C "$REPO_NON_SEMVER" tag "latest"
git -C "$REPO_NON_SEMVER" tag "V1.2.3"
git -C "$REPO_NON_SEMVER" tag "vv1.2.3"
run_in_dir "only non-SemVer tags" "$NON_GIT_DIR" 0 "0.0.0" exact current --repo "$REPO_NON_SEMVER"

# 5. Lightweight tags, annotated tags, mixed v-prefixed and bare tags, non-SemVer ignored
REPO_TAGS="$TMP_DIR/repo-tags"
init_repo "$REPO_TAGS"
commit_file "$REPO_TAGS" "a.txt" "c1"
git -C "$REPO_TAGS" tag "v1.0.0"
git -C "$REPO_TAGS" tag "release-2026"
commit_file "$REPO_TAGS" "a.txt" "c2"
git -C "$REPO_TAGS" tag "1.2.0"
git -C "$REPO_TAGS" tag "V9.9.9"
commit_file "$REPO_TAGS" "a.txt" "c3"
git -C "$REPO_TAGS" tag -a "v1.3.0" -m "release 1.3.0"
git -C "$REPO_TAGS" tag "v1.0"
run_in_dir "mixed lightweight/annotated/v-prefix via --repo <path>" "$NON_GIT_DIR" 0 "1.3.0" exact current --repo "$REPO_TAGS"
run_in_dir "mixed tags via --repo=<path>" "$NON_GIT_DIR" 0 "1.3.0" exact current "--repo=$REPO_TAGS"
run_in_dir "mixed tags via default CWD" "$REPO_TAGS" 0 "1.3.0" exact current

# 6. Pre-release precedence
REPO_PRE="$TMP_DIR/repo-pre"
init_repo "$REPO_PRE"
commit_file "$REPO_PRE" "a.txt" "c1"
git -C "$REPO_PRE" tag "1.1.0"
commit_file "$REPO_PRE" "a.txt" "c2"
git -C "$REPO_PRE" tag "1.2.0-rc.1"
run_in_dir "pre-release > lower core (1.2.0-rc.1 > 1.1.0)" "$NON_GIT_DIR" 0 "1.2.0-rc.1" exact current --repo "$REPO_PRE"
git -C "$REPO_PRE" tag "1.2.0-rc.2"
git -C "$REPO_PRE" tag "1.2.0-beta.10"
run_in_dir "pre-release precedence (rc.2 > rc.1 > beta.10)" "$NON_GIT_DIR" 0 "1.2.0-rc.2" exact current --repo "$REPO_PRE"
commit_file "$REPO_PRE" "a.txt" "c3"
git -C "$REPO_PRE" tag "1.2.0"
run_in_dir "release > pre-release (1.2.0 > 1.2.0-rc.2)" "$NON_GIT_DIR" 0 "1.2.0" exact current --repo "$REPO_PRE"

# 7. Equal-precedence tags with build metadata & deterministic tie-breaking independent of tag.sort
REPO_BUILD="$TMP_DIR/repo-build"
init_repo "$REPO_BUILD"
git -C "$REPO_BUILD" config tag.sort "-refname"
commit_file "$REPO_BUILD" "a.txt" "c1"
git -C "$REPO_BUILD" tag "1.2.0"
git -C "$REPO_BUILD" tag "1.2.0+a"
git -C "$REPO_BUILD" tag "v1.2.0+b"
run_in_dir "build metadata preserved and deterministic tie-break" "$NON_GIT_DIR" 0 "1.2.0+b" exact current --repo "$REPO_BUILD"

# 8. Unreachable tags on an unmerged branch are ignored
REPO_BRANCH_ONLY="$TMP_DIR/repo-branch-only"
init_repo "$REPO_BRANCH_ONLY"
commit_file "$REPO_BRANCH_ONLY" "a.txt" "base"
BASE_ONLY_BRANCH="$(git -C "$REPO_BRANCH_ONLY" symbolic-ref --short HEAD)"
git -C "$REPO_BRANCH_ONLY" checkout -q -b "unmerged"
commit_file "$REPO_BRANCH_ONLY" "b.txt" "side commit"
git -C "$REPO_BRANCH_ONLY" tag "3.0.0"
git -C "$REPO_BRANCH_ONLY" checkout -q "$BASE_ONLY_BRANCH"
run_in_dir "only unmerged branch has tag -> 0.0.0" "$NON_GIT_DIR" 0 "0.0.0" exact current --repo "$REPO_BRANCH_ONLY"

REPO_BRANCH="$TMP_DIR/repo-branch"
init_repo "$REPO_BRANCH"
commit_file "$REPO_BRANCH" "a.txt" "base"
BASE_BRANCH="$(git -C "$REPO_BRANCH" symbolic-ref --short HEAD)"
git -C "$REPO_BRANCH" tag "1.0.0"
git -C "$REPO_BRANCH" checkout -q -b "side-feature"
commit_file "$REPO_BRANCH" "b.txt" "side commit"
git -C "$REPO_BRANCH" tag "9.9.9"
git -C "$REPO_BRANCH" checkout -q "$BASE_BRANCH"
commit_file "$REPO_BRANCH" "a.txt" "main advance"
git -C "$REPO_BRANCH" tag "1.1.0"
run_in_dir "unreachable tag on unmerged branch ignored" "$NON_GIT_DIR" 0 "1.1.0" exact current --repo "$REPO_BRANCH"

# Merge the side branch -> 9.9.9 becomes reachable
git -C "$REPO_BRANCH" merge -q --no-ff "side-feature" -m "merge side"
run_in_dir "merged branch tag becomes reachable" "$NON_GIT_DIR" 0 "9.9.9" exact current --repo "$REPO_BRANCH"

# 9. Detached HEAD at an older commit ignores newer tags
REPO_DETACHED="$TMP_DIR/repo-detached"
init_repo "$REPO_DETACHED"
commit_file "$REPO_DETACHED" "a.txt" "c1"
git -C "$REPO_DETACHED" tag "v0.5.0"
C1_SHA="$(git -C "$REPO_DETACHED" rev-parse HEAD)"
commit_file "$REPO_DETACHED" "a.txt" "c2"
git -C "$REPO_DETACHED" tag "v2.0.0"
git -C "$REPO_DETACHED" checkout -q "$C1_SHA"
run_in_dir "detached HEAD ignores newer commit tags" "$NON_GIT_DIR" 0 "0.5.0" exact current --repo "$REPO_DETACHED"

# 10. Nested subdirectory inside a Git repository
SUBDIR="$REPO_TAGS/nested/deep/dir"
mkdir -p "$SUBDIR"
run_in_dir "--repo pointing to nested subdirectory" "$NON_GIT_DIR" 0 "1.3.0" exact current --repo "$SUBDIR"
run_in_dir "CWD inside nested subdirectory" "$SUBDIR" 0 "1.3.0" exact current

# 11. Bare Git repository (empty/unborn and populated)
REPO_BARE_EMPTY="$TMP_DIR/bare-empty.git"
git init --bare -q "$REPO_BARE_EMPTY"
run_in_dir "empty bare repository -> 0.0.0" "$NON_GIT_DIR" 0 "0.0.0" exact current --repo "$REPO_BARE_EMPTY"

REPO_BARE_POP="$TMP_DIR/bare-pop.git"
git clone --bare -q "$REPO_TAGS" "$REPO_BARE_POP"
run_in_dir "populated bare repository -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact current --repo "$REPO_BARE_POP"

# 12. Error cases: invalid paths, non-git dir, invalid CLI arguments
REGULAR_FILE="$TMP_DIR/regular-file.txt"
echo "hello" > "$REGULAR_FILE"

run_in_dir "non-existent --repo path" "$NON_GIT_DIR" nonzero "" empty current --repo "$TMP_DIR/does-not-exist"
run_in_dir "--repo pointing to regular file" "$NON_GIT_DIR" nonzero "" empty current --repo "$REGULAR_FILE"
run_in_dir "--repo pointing to non-Git directory" "$NON_GIT_DIR" nonzero "" empty current --repo "$NON_GIT_DIR"
run_in_dir "CWD in non-Git directory without --repo" "$NON_GIT_DIR" nonzero "" empty current

run_in_dir "missing --repo value" "$REPO_TAGS" nonzero "" empty current --repo
run_in_dir "empty --repo= value" "$REPO_TAGS" nonzero "" empty current "--repo="
run_in_dir "empty --repo '' value" "$REPO_TAGS" nonzero "" empty current --repo ""
run_in_dir "duplicate --repo flags (--repo a --repo b)" "$NON_GIT_DIR" nonzero "" empty current --repo "$REPO_TAGS" --repo "$REPO_PRE"
run_in_dir "duplicate --repo flags (--repo=a --repo=b)" "$NON_GIT_DIR" nonzero "" empty current "--repo=$REPO_TAGS" "--repo=$REPO_PRE"
run_in_dir "duplicate --repo flags (mixed)" "$NON_GIT_DIR" nonzero "" empty current --repo "$REPO_TAGS" "--repo=$REPO_PRE"

run_in_dir "extra positional arg" "$REPO_TAGS" nonzero "" empty current extra
run_in_dir "extra positional arg with --repo" "$NON_GIT_DIR" nonzero "" empty current --repo "$REPO_TAGS" extra
run_in_dir "extra positional arg before --repo" "$NON_GIT_DIR" nonzero "" empty current extra --repo "$REPO_TAGS"

run_in_dir "unknown flag --unknown" "$REPO_TAGS" nonzero "" empty current --unknown
run_in_dir "unsupported flag --json" "$REPO_TAGS" nonzero "" empty current --json
run_in_dir "unsupported flag --all-tags" "$REPO_TAGS" nonzero "" empty current --all-tags
run_in_dir "unsupported subcommand --help" "$REPO_TAGS" nonzero "" empty current --help
run_in_dir "unsupported subcommand -h" "$REPO_TAGS" nonzero "" empty current -h

# 13. Adversarial checks
# 13a. Ambient GIT_DIR / GIT_WORK_TREE / GIT_INDEX_FILE must not override --repo or CWD
export GIT_DIR="$REPO_PRE/.git"
export GIT_WORK_TREE="$REPO_PRE"
export GIT_INDEX_FILE="$REPO_PRE/.git/index"
run_in_dir "adversarial: ambient GIT_DIR ignored with --repo" "$NON_GIT_DIR" 0 "1.3.0" exact current --repo "$REPO_TAGS"
run_in_dir "adversarial: ambient GIT_DIR ignored with CWD" "$REPO_NO_TAGS" 0 "0.0.0" exact current
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE

# 13b. Corrupt detached HEAD (all-zeros OID) must fail cleanly, not return 0.0.0
REPO_CORRUPT_HEAD="$TMP_DIR/repo-corrupt-head"
init_repo "$REPO_CORRUPT_HEAD"
commit_file "$REPO_CORRUPT_HEAD" "a.txt" "c1"
printf '0000000000000000000000000000000000000000\n' > "$REPO_CORRUPT_HEAD/.git/HEAD"
run_in_dir "adversarial: corrupt HEAD fails with diagnostic" "$NON_GIT_DIR" nonzero "" empty current --repo "$REPO_CORRUPT_HEAD"

# 13c. Repository path containing spaces & relative path navigation
REPO_SPACES="$TMP_DIR/repo with spaces"
init_repo "$REPO_SPACES"
commit_file "$REPO_SPACES" "a.txt" "c1"
git -C "$REPO_SPACES" tag "v2.4.1-rc.1+build.99"
run_in_dir "adversarial: repo path with spaces" "$NON_GIT_DIR" 0 "2.4.1-rc.1+build.99" exact current --repo "$REPO_SPACES"
run_in_dir "adversarial: relative --repo path" "$TMP_DIR" 0 "2.4.1-rc.1+build.99" exact current --repo "./repo with spaces"

# 13d. Non-UTF-8 tag name silently ignored without failing valid SemVer discovery
REPO_NON_UTF8="$TMP_DIR/repo-non-utf8"
init_repo "$REPO_NON_UTF8"
commit_file "$REPO_NON_UTF8" "a.txt" "c1"
git -C "$REPO_NON_UTF8" tag "v1.4.2"
HEAD_SHA="$(git -C "$REPO_NON_UTF8" rev-parse HEAD)"
BAD_TAG_NAME="$(printf 'bad-\xff-tag')"
printf '%s\n' "$HEAD_SHA" > "$REPO_NON_UTF8/.git/refs/tags/$BAD_TAG_NAME"
run_in_dir "adversarial: non-UTF-8 tag name silently ignored" "$NON_GIT_DIR" 0 "1.4.2" exact current --repo "$REPO_NON_UTF8"

# 13e. 0.0.0 tag with build metadata overrides default 0.0.0 fallback
REPO_ZERO_BUILD="$TMP_DIR/repo-zero-build"
init_repo "$REPO_ZERO_BUILD"
commit_file "$REPO_ZERO_BUILD" "a.txt" "c1"
git -C "$REPO_ZERO_BUILD" tag "v0.0.0+meta.1"
run_in_dir "adversarial: 0.0.0+meta.1 tag preserved over fallback" "$NON_GIT_DIR" 0 "0.0.0+meta.1" exact current --repo "$REPO_ZERO_BUILD"

echo "[acceptance] wo_002_git_tag_discovery: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
