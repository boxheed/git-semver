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

commit_file_msg_file() {
  local dir="$1"
  local file="$2"
  local msg_file="$3"
  printf 'change-%s\n' "$RANDOM" >> "$dir/$file"
  git -C "$dir" add "$file"
  git -C "$dir" commit -q --cleanup=verbatim -F "$msg_file"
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

NON_GIT_DIR="$TMP_DIR/non-git"
mkdir -p "$NON_GIT_DIR"

# 1. Help output documents next, current, --repo, parse, and bump
for flag in --help -h; do
  run_in_dir "help ($flag) mentions next" "$NON_GIT_DIR" 0 "next" contains "$flag"
  run_in_dir "help ($flag) mentions current" "$NON_GIT_DIR" 0 "current" contains "$flag"
  run_in_dir "help ($flag) mentions --repo" "$NON_GIT_DIR" 0 "--repo" contains "$flag"
  run_in_dir "help ($flag) mentions parse" "$NON_GIT_DIR" 0 "parse" contains "$flag"
  run_in_dir "help ($flag) mentions bump" "$NON_GIT_DIR" 0 "bump" contains "$flag"
done

# 2. Unborn HEAD (newly initialized repo with zero commits) -> 0.0.0
REPO_UNBORN="$TMP_DIR/repo-unborn"
init_repo "$REPO_UNBORN"
run_in_dir "unborn HEAD via --repo <path>" "$NON_GIT_DIR" 0 "0.0.0" exact next --repo "$REPO_UNBORN"
run_in_dir "unborn HEAD via --repo=<path>" "$NON_GIT_DIR" 0 "0.0.0" exact next "--repo=$REPO_UNBORN"
run_in_dir "unborn HEAD via CWD" "$REPO_UNBORN" 0 "0.0.0" exact next

# 3. Untagged repository with commits
REPO_UNTAGGED="$TMP_DIR/repo-untagged"
init_repo "$REPO_UNTAGGED"
commit_file "$REPO_UNTAGGED" "a.txt" "docs: initial readme"
commit_file "$REPO_UNTAGGED" "a.txt" "chore: setup repo"
commit_file "$REPO_UNTAGGED" "a.txt" "Merge branch 'main'"
run_in_dir "untagged non-bumping commits -> 0.0.0" "$NON_GIT_DIR" 0 "0.0.0" exact next --repo "$REPO_UNTAGGED"
run_in_dir "untagged non-bumping via CWD -> 0.0.0" "$REPO_UNTAGGED" 0 "0.0.0" exact next

commit_file "$REPO_UNTAGGED" "a.txt" "fix: handle edge case"
run_in_dir "untagged fix -> 0.0.1" "$NON_GIT_DIR" 0 "0.0.1" exact next --repo "$REPO_UNTAGGED"

commit_file "$REPO_UNTAGGED" "a.txt" "feat: add parser"
run_in_dir "untagged feat -> 0.1.0" "$NON_GIT_DIR" 0 "0.1.0" exact next --repo "$REPO_UNTAGGED"

commit_file "$REPO_UNTAGGED" "a.txt" "refactor!: redesign cli"
run_in_dir "untagged refactor! -> 1.0.0" "$NON_GIT_DIR" 0 "1.0.0" exact next --repo "$REPO_UNTAGGED"

REPO_UNTAGGED_FOOTER="$TMP_DIR/repo-untagged-footer"
init_repo "$REPO_UNTAGGED_FOOTER"
printf 'chore: drop legacy\n\nBREAKING CHANGE: removed old flag\n' > "$TMP_DIR/msg1.txt"
commit_file_msg_file "$REPO_UNTAGGED_FOOTER" "a.txt" "$TMP_DIR/msg1.txt"
run_in_dir "untagged BREAKING CHANGE footer -> 1.0.0" "$NON_GIT_DIR" 0 "1.0.0" exact next --repo "$REPO_UNTAGGED_FOOTER"

REPO_UNTAGGED_HYPHEN="$TMP_DIR/repo-untagged-hyphen"
init_repo "$REPO_UNTAGGED_HYPHEN"
printf 'chore: drop legacy\n\nBREAKING-CHANGE: removed old flag\n' > "$TMP_DIR/msg2.txt"
commit_file_msg_file "$REPO_UNTAGGED_HYPHEN" "a.txt" "$TMP_DIR/msg2.txt"
run_in_dir "untagged BREAKING-CHANGE footer -> 1.0.0" "$NON_GIT_DIR" 0 "1.0.0" exact next --repo "$REPO_UNTAGGED_HYPHEN"

# 4. Tagged repository (v1.2.3) with no commits since tag -> 1.2.3
REPO_TAGGED="$TMP_DIR/repo-tagged"
init_repo "$REPO_TAGGED"
commit_file "$REPO_TAGGED" "a.txt" "feat: initial"
git -C "$REPO_TAGGED" tag "v1.2.3"
run_in_dir "tagged no commits since tag -> 1.2.3" "$NON_GIT_DIR" 0 "1.2.3" exact next --repo "$REPO_TAGGED"
run_in_dir "tagged no commits via --repo= -> 1.2.3" "$NON_GIT_DIR" 0 "1.2.3" exact next "--repo=$REPO_TAGGED"
run_in_dir "tagged no commits via CWD -> 1.2.3" "$REPO_TAGGED" 0 "1.2.3" exact next

# 5. Tagged repository with only non-bumping and malformed commits -> 1.2.3
NON_BUMPING_MSGS=(
  "chore: update deps"
  "docs: expand readme"
  "refactor: simplify loop"
  "perf: cache lookup"
  "test: add unit cases"
  "ci: pin runner"
  "build: tune profile"
  "style: run rustfmt"
  "revert: undo change"
  "FEAT: uppercase feat without bang"
  "FIX: uppercase fix without bang"
  "Merge branch 'feature/foo'"
  "WIP"
  "feat:no-space"
  ": missing type"
  "feat(): empty scope"
  "feat(   ): whitespace scope"
  "feat(a(b)): nested parens"
  "feat:   "
  "123: numeric type"
  "_feat: leading underscore"
  "-feat: leading hyphen"
  "feat!(scope): bang before scope"
)
for msg in "${NON_BUMPING_MSGS[@]}"; do
  commit_file "$REPO_TAGGED" "a.txt" "$msg"
done
run_in_dir "tagged only non-bumping & malformed commits -> 1.2.3" "$NON_GIT_DIR" 0 "1.2.3" exact next --repo "$REPO_TAGGED"

# 6. Non-breaking footer edge cases after v1.2.3 -> still 1.2.3
printf 'Not conventional\n\nBREAKING CHANGE: ignored on non-conventional\n' > "$TMP_DIR/nb1.txt"
commit_file_msg_file "$REPO_TAGGED" "a.txt" "$TMP_DIR/nb1.txt"

printf 'docs: clarify\n\nBREAKING CHANGE: only in earlier paragraph\n\nStill regular docs body\n' > "$TMP_DIR/nb2.txt"
commit_file_msg_file "$REPO_TAGGED" "a.txt" "$TMP_DIR/nb2.txt"

printf 'docs: missing blank line\nBREAKING CHANGE: right below header\n' > "$TMP_DIR/nb3.txt"
commit_file_msg_file "$REPO_TAGGED" "a.txt" "$TMP_DIR/nb3.txt"

printf 'docs: empty breaking value\n\nBREAKING CHANGE:   \n' > "$TMP_DIR/nb4.txt"
commit_file_msg_file "$REPO_TAGGED" "a.txt" "$TMP_DIR/nb4.txt"

printf 'docs: missing space after colon\n\nBREAKING CHANGE:no-space\n' > "$TMP_DIR/nb5.txt"
commit_file_msg_file "$REPO_TAGGED" "a.txt" "$TMP_DIR/nb5.txt"

printf 'docs: lowercase breaking\n\nbreaking change: lowercase\n' > "$TMP_DIR/nb6.txt"
commit_file_msg_file "$REPO_TAGGED" "a.txt" "$TMP_DIR/nb6.txt"

run_in_dir "tagged non-breaking footer edge cases -> 1.2.3" "$NON_GIT_DIR" 0 "1.2.3" exact next --repo "$REPO_TAGGED"

# 7. Tagged bumping progression: fix -> 1.2.4, feat -> 1.3.0, breaking -> 2.0.0
commit_file "$REPO_TAGGED" "a.txt" "fix(parser): handle empty scope"
run_in_dir "tagged fix(parser) -> 1.2.4" "$NON_GIT_DIR" 0 "1.2.4" exact next --repo "$REPO_TAGGED"

commit_file "$REPO_TAGGED" "a.txt" "feat(cli): add next subcommand"
run_in_dir "tagged feat alongside fix -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact next --repo "$REPO_TAGGED"

# Test breaking via feat!:, fix(api)!:, refactor!:, FEAT!:, BREAKING CHANGE:, BREAKING-CHANGE:
REPO_BRK1="$TMP_DIR/repo-brk1"
init_repo "$REPO_BRK1"
commit_file "$REPO_BRK1" "a.txt" "init"
git -C "$REPO_BRK1" tag "v1.2.3"
commit_file "$REPO_BRK1" "a.txt" "fix: a"
commit_file "$REPO_BRK1" "a.txt" "feat: b"
commit_file "$REPO_BRK1" "a.txt" "feat!: drop v1"
run_in_dir "tagged feat!: alongside feat/fix -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_BRK1"

REPO_BRK2="$TMP_DIR/repo-brk2"
init_repo "$REPO_BRK2"
commit_file "$REPO_BRK2" "a.txt" "init"
git -C "$REPO_BRK2" tag "v1.2.3"
commit_file "$REPO_BRK2" "a.txt" "fix(api)!: change return type"
run_in_dir "tagged fix(api)!: -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_BRK2"

REPO_BRK3="$TMP_DIR/repo-brk3"
init_repo "$REPO_BRK3"
commit_file "$REPO_BRK3" "a.txt" "init"
git -C "$REPO_BRK3" tag "v1.2.3"
commit_file "$REPO_BRK3" "a.txt" "FEAT!: uppercase type with bang"
run_in_dir "tagged FEAT!: -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_BRK3"

REPO_BRK4="$TMP_DIR/repo-brk4"
init_repo "$REPO_BRK4"
commit_file "$REPO_BRK4" "a.txt" "init"
git -C "$REPO_BRK4" tag "v1.2.3"
commit_file "$REPO_BRK4" "a.txt" "feat: minor feature"
commit_file "$REPO_BRK4" "a.txt" "fix: patch fix"
printf 'chore: breaking trailer with extra trailers and trailing blanks\n\nBody paragraph.\n\nSigned-off-by: QA\nBREAKING CHANGE: removed endpoint\nRefs: WO-003\n\n\n' > "$TMP_DIR/brk4.txt"
commit_file_msg_file "$REPO_BRK4" "a.txt" "$TMP_DIR/brk4.txt"
run_in_dir "tagged BREAKING CHANGE trailing footer with trailers & blanks -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_BRK4"

# 8. Build metadata preserved when unchanged, stripped when bumped
REPO_META="$TMP_DIR/repo-meta"
init_repo "$REPO_META"
commit_file "$REPO_META" "a.txt" "init"
git -C "$REPO_META" tag "v1.2.3+build.42"
commit_file "$REPO_META" "a.txt" "docs: update"
run_in_dir "build metadata preserved when no bump -> 1.2.3+build.42" "$NON_GIT_DIR" 0 "1.2.3+build.42" exact next --repo "$REPO_META"
commit_file "$REPO_META" "a.txt" "fix: patch"
run_in_dir "build metadata stripped when bumped -> 1.2.4" "$NON_GIT_DIR" 0 "1.2.4" exact next --repo "$REPO_META"

# 9. Pre-release tag graduation
REPO_PRE_ZERO="$TMP_DIR/repo-pre-zero"
init_repo "$REPO_PRE_ZERO"
commit_file "$REPO_PRE_ZERO" "a.txt" "init"
git -C "$REPO_PRE_ZERO" tag "v1.2.0-rc.1"
run_in_dir "prerelease 1.2.0-rc.1 no commits -> 1.2.0-rc.1" "$NON_GIT_DIR" 0 "1.2.0-rc.1" exact next --repo "$REPO_PRE_ZERO"
commit_file "$REPO_PRE_ZERO" "a.txt" "docs: notes"
run_in_dir "prerelease 1.2.0-rc.1 docs -> 1.2.0-rc.1" "$NON_GIT_DIR" 0 "1.2.0-rc.1" exact next --repo "$REPO_PRE_ZERO"
commit_file "$REPO_PRE_ZERO" "a.txt" "fix: bug"
run_in_dir "prerelease 1.2.0-rc.1 fix -> 1.2.0" "$NON_GIT_DIR" 0 "1.2.0" exact next --repo "$REPO_PRE_ZERO"
commit_file "$REPO_PRE_ZERO" "a.txt" "feat: new"
run_in_dir "prerelease 1.2.0-rc.1 feat -> 1.2.0" "$NON_GIT_DIR" 0 "1.2.0" exact next --repo "$REPO_PRE_ZERO"
commit_file "$REPO_PRE_ZERO" "a.txt" "feat!: break"
run_in_dir "prerelease 1.2.0-rc.1 feat! -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_PRE_ZERO"

REPO_PRE_PATCH="$TMP_DIR/repo-pre-patch"
init_repo "$REPO_PRE_PATCH"
commit_file "$REPO_PRE_PATCH" "a.txt" "init"
git -C "$REPO_PRE_PATCH" tag "v1.2.3-rc.1"
commit_file "$REPO_PRE_PATCH" "a.txt" "fix: bug"
run_in_dir "prerelease 1.2.3-rc.1 fix -> 1.2.3" "$NON_GIT_DIR" 0 "1.2.3" exact next --repo "$REPO_PRE_PATCH"
commit_file "$REPO_PRE_PATCH" "a.txt" "feat: new"
run_in_dir "prerelease 1.2.3-rc.1 feat -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact next --repo "$REPO_PRE_PATCH"
commit_file "$REPO_PRE_PATCH" "a.txt" "fix!: break"
run_in_dir "prerelease 1.2.3-rc.1 fix! -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_PRE_PATCH"

# 10. Ref ambiguity (branch sharing winning tag's name) & merged feature branch commits
REPO_AMBIG="$TMP_DIR/repo-ambig"
init_repo "$REPO_AMBIG"
commit_file "$REPO_AMBIG" "a.txt" "init"
git -C "$REPO_AMBIG" tag -a "v1.2.0" -m "release 1.2.0"
BASE_BR="$(git -C "$REPO_AMBIG" symbolic-ref --short HEAD)"
# Create a branch with the exact same name as the winning tag pointing to a newer commit
git -C "$REPO_AMBIG" branch "v1.2.0"
git -C "$REPO_AMBIG" checkout -q -b "feature/side"
commit_file "$REPO_AMBIG" "b.txt" "feat: side branch feature"
git -C "$REPO_AMBIG" checkout -q "$BASE_BR"
commit_file "$REPO_AMBIG" "a.txt" "docs: main branch docs"
# Move branch v1.2.0 to current main HEAD so branch v1.2.0 != tag v1.2.0
git -C "$REPO_AMBIG" branch -f "v1.2.0" HEAD
git -C "$REPO_AMBIG" merge -q --no-ff "feature/side" -m "Merge branch 'feature/side'"
run_in_dir "branch sharing winning tag name & merged feature commits -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact next --repo "$REPO_AMBIG"

# 11. Tie-breaking identical canonical tags on different commits (v1.2.0 > 1.2.0)
REPO_TIE="$TMP_DIR/repo-tie"
init_repo "$REPO_TIE"
git -C "$REPO_TIE" config tag.sort "refname"
commit_file "$REPO_TIE" "a.txt" "c1"
git -C "$REPO_TIE" tag "v1.2.0"
commit_file "$REPO_TIE" "a.txt" "feat: c2"
git -C "$REPO_TIE" tag "1.2.0"
# v1.2.0 wins lexicographically over 1.2.0 regardless of tag.sort, so feat: c2 is after v1.2.0 -> 1.3.0
run_in_dir "tie-break v1.2.0 > 1.2.0 on different commits -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact next --repo "$REPO_TIE"

# 12. Detached HEAD at an older commit ignores newer commits and tags
REPO_DETACHED="$TMP_DIR/repo-detached"
init_repo "$REPO_DETACHED"
commit_file "$REPO_DETACHED" "a.txt" "init"
git -C "$REPO_DETACHED" tag "v0.5.0"
commit_file "$REPO_DETACHED" "a.txt" "fix: bug before detach"
DETACH_SHA="$(git -C "$REPO_DETACHED" rev-parse HEAD)"
commit_file "$REPO_DETACHED" "a.txt" "feat!: newer breaking"
git -C "$REPO_DETACHED" tag "v2.0.0"
git -C "$REPO_DETACHED" checkout -q "$DETACH_SHA"
run_in_dir "detached HEAD at older commit ignores newer commits/tags -> 0.5.1" "$NON_GIT_DIR" 0 "0.5.1" exact next --repo "$REPO_DETACHED"

# 13. Nested subdirectory & Bare Git repository (empty and populated)
SUBDIR="$REPO_TAGGED/nested/deep/dir"
mkdir -p "$SUBDIR"
run_in_dir "--repo pointing to nested subdirectory -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact next --repo "$SUBDIR"
run_in_dir "CWD inside nested subdirectory -> 1.3.0" "$SUBDIR" 0 "1.3.0" exact next

REPO_BARE_EMPTY="$TMP_DIR/bare-empty.git"
git init --bare -q "$REPO_BARE_EMPTY"
run_in_dir "empty bare repository -> 0.0.0" "$NON_GIT_DIR" 0 "0.0.0" exact next --repo "$REPO_BARE_EMPTY"

REPO_BARE_POP="$TMP_DIR/bare-pop.git"
git clone --bare -q "$REPO_TAGGED" "$REPO_BARE_POP"
run_in_dir "populated bare repository -> 1.3.0" "$NON_GIT_DIR" 0 "1.3.0" exact next --repo "$REPO_BARE_POP"

# 14. Error cases: invalid paths, non-git dir, corrupt HEAD, invalid CLI args, overflow
REGULAR_FILE="$TMP_DIR/regular-file.txt"
echo "hello" > "$REGULAR_FILE"

run_in_dir "non-existent --repo path" "$NON_GIT_DIR" nonzero "" empty next --repo "$TMP_DIR/does-not-exist"
run_in_dir "--repo pointing to regular file" "$NON_GIT_DIR" nonzero "" empty next --repo "$REGULAR_FILE"
run_in_dir "--repo pointing to non-Git directory" "$NON_GIT_DIR" nonzero "" empty next --repo "$NON_GIT_DIR"
run_in_dir "CWD in non-Git directory without --repo" "$NON_GIT_DIR" nonzero "" empty next

REPO_CORRUPT_HEAD="$TMP_DIR/repo-corrupt-head"
init_repo "$REPO_CORRUPT_HEAD"
commit_file "$REPO_CORRUPT_HEAD" "a.txt" "feat: c1"
printf '0000000000000000000000000000000000000000\n' > "$REPO_CORRUPT_HEAD/.git/HEAD"
run_in_dir "corrupt detached HEAD fails" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_CORRUPT_HEAD"

run_in_dir "missing --repo value" "$REPO_TAGGED" nonzero "" empty next --repo
run_in_dir "empty --repo= value" "$REPO_TAGGED" nonzero "" empty next "--repo="
run_in_dir "empty --repo '' value" "$REPO_TAGGED" nonzero "" empty next --repo ""
run_in_dir "duplicate --repo flags (--repo a --repo b)" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_TAGGED" --repo "$REPO_UNBORN"
run_in_dir "duplicate --repo flags (--repo=a --repo=b)" "$NON_GIT_DIR" nonzero "" empty next "--repo=$REPO_TAGGED" "--repo=$REPO_UNBORN"
run_in_dir "duplicate --repo flags (mixed)" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_TAGGED" "--repo=$REPO_UNBORN"

run_in_dir "extra positional arg" "$REPO_TAGGED" nonzero "" empty next extra
run_in_dir "extra positional arg with --repo" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_TAGGED" extra
run_in_dir "extra positional arg before --repo" "$NON_GIT_DIR" nonzero "" empty next extra --repo "$REPO_TAGGED"

run_in_dir "unknown flag --unknown" "$REPO_TAGGED" nonzero "" empty next --unknown
run_in_dir "unsupported flag --format=json" "$REPO_TAGGED" nonzero "" empty next --format=json
run_in_dir "unsupported flag --json" "$REPO_TAGGED" nonzero "" empty next --json
run_in_dir "unsupported flag --help" "$REPO_TAGGED" nonzero "" empty next --help
run_in_dir "unsupported flag -h" "$REPO_TAGGED" nonzero "" empty next -h

# Overflow cases
REPO_OVF_PATCH="$TMP_DIR/repo-ovf-patch"
init_repo "$REPO_OVF_PATCH"
commit_file "$REPO_OVF_PATCH" "a.txt" "init"
git -C "$REPO_OVF_PATCH" tag "0.0.18446744073709551615"
commit_file "$REPO_OVF_PATCH" "a.txt" "fix: overflow patch"
run_in_dir "patch overflow fails" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_OVF_PATCH"

REPO_OVF_MAJOR="$TMP_DIR/repo-ovf-major"
init_repo "$REPO_OVF_MAJOR"
commit_file "$REPO_OVF_MAJOR" "a.txt" "init"
git -C "$REPO_OVF_MAJOR" tag "18446744073709551615.0.0"
commit_file "$REPO_OVF_MAJOR" "a.txt" "feat!: overflow major"
run_in_dir "major overflow fails" "$NON_GIT_DIR" nonzero "" empty next --repo "$REPO_OVF_MAJOR"

# 15. Adversarial checks
# 15a. CRLF line endings in commit body and BREAKING-CHANGE footer
REPO_CRLF="$TMP_DIR/repo-crlf"
init_repo "$REPO_CRLF"
commit_file "$REPO_CRLF" "a.txt" "init"
git -C "$REPO_CRLF" tag "v1.0.0"
printf 'chore: crlf commit\r\n\r\nBREAKING-CHANGE: crlf footer\r\n' > "$TMP_DIR/crlf.txt"
commit_file_msg_file "$REPO_CRLF" "a.txt" "$TMP_DIR/crlf.txt"
run_in_dir "adversarial: CRLF BREAKING-CHANGE footer -> 2.0.0" "$NON_GIT_DIR" 0 "2.0.0" exact next --repo "$REPO_CRLF"

# 15b. Non-UTF-8 bytes in commit message description/body & non-UTF-8 tag name
REPO_NON_UTF8="$TMP_DIR/repo-non-utf8"
init_repo "$REPO_NON_UTF8"
commit_file "$REPO_NON_UTF8" "a.txt" "init"
git -C "$REPO_NON_UTF8" tag "v1.4.2"
HEAD_SHA="$(git -C "$REPO_NON_UTF8" rev-parse HEAD)"
BAD_TAG_NAME="$(printf 'bad-\xff-tag')"
printf '%s\n' "$HEAD_SHA" > "$REPO_NON_UTF8/.git/refs/tags/$BAD_TAG_NAME"
printf 'feat(core): support raw \xff bytes\n\nBody with \xfe\xff bytes.\n' > "$TMP_DIR/non_utf8_msg.txt"
git -C "$REPO_NON_UTF8" config i18n.commitEncoding "latin1"
commit_file_msg_file "$REPO_NON_UTF8" "a.txt" "$TMP_DIR/non_utf8_msg.txt"
run_in_dir "adversarial: non-UTF-8 commit & tag ignored/lossy -> 1.5.0" "$NON_GIT_DIR" 0 "1.5.0" exact next --repo "$REPO_NON_UTF8"

# 15c. Ambient GIT_DIR / GIT_WORK_TREE / GIT_INDEX_FILE must not override --repo or CWD
export GIT_DIR="$REPO_TAGGED/.git"
export GIT_WORK_TREE="$REPO_TAGGED"
export GIT_INDEX_FILE="$REPO_TAGGED/.git/index"
run_in_dir "adversarial: ambient GIT_DIR ignored with --repo" "$NON_GIT_DIR" 0 "1.0.0" exact next --repo "$REPO_UNTAGGED_HYPHEN"
run_in_dir "adversarial: ambient GIT_DIR ignored with CWD" "$REPO_UNBORN" 0 "0.0.0" exact next
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE

# 15d. Pre-release u64::MAX graduation does NOT overflow, and minor bump resets u64::MAX patch without overflow
REPO_MAX_PRE="$TMP_DIR/repo-max-pre"
init_repo "$REPO_MAX_PRE"
commit_file "$REPO_MAX_PRE" "a.txt" "init"
git -C "$REPO_MAX_PRE" tag "0.0.18446744073709551615-rc.1"
commit_file "$REPO_MAX_PRE" "a.txt" "fix: graduate max patch prerelease"
run_in_dir "adversarial: graduate u64::MAX patch prerelease -> 0.0.18446744073709551615" "$NON_GIT_DIR" 0 "0.0.18446744073709551615" exact next --repo "$REPO_MAX_PRE"

REPO_MAX_MINOR_RESET="$TMP_DIR/repo-max-minor-reset"
init_repo "$REPO_MAX_MINOR_RESET"
commit_file "$REPO_MAX_MINOR_RESET" "a.txt" "init"
git -C "$REPO_MAX_MINOR_RESET" tag "0.0.18446744073709551615"
commit_file "$REPO_MAX_MINOR_RESET" "a.txt" "feat: minor bump resets max patch"
run_in_dir "adversarial: feat on 0.0.u64::MAX resets patch -> 0.1.0" "$NON_GIT_DIR" 0 "0.1.0" exact next --repo "$REPO_MAX_MINOR_RESET"

# 15e. Repo path with spaces & relative --repo path
REPO_SPACES="$TMP_DIR/repo with spaces"
init_repo "$REPO_SPACES"
commit_file "$REPO_SPACES" "a.txt" "init"
git -C "$REPO_SPACES" tag "v2.4.1"
commit_file "$REPO_SPACES" "a.txt" "feat(ui/v2): add dark mode"
run_in_dir "adversarial: repo path with spaces" "$NON_GIT_DIR" 0 "2.5.0" exact next --repo "$REPO_SPACES"
run_in_dir "adversarial: relative --repo path" "$TMP_DIR" 0 "2.5.0" exact next --repo "./repo with spaces"

# 15f. Custom type with digits/underscores/hyphens and breaking bang, colons in description, and 0.0.0+meta preservation
REPO_CUSTOM_TYPE="$TMP_DIR/repo-custom-type"
init_repo "$REPO_CUSTOM_TYPE"
commit_file "$REPO_CUSTOM_TYPE" "a.txt" "init"
git -C "$REPO_CUSTOM_TYPE" tag "v0.0.0+meta.1"
commit_file "$REPO_CUSTOM_TYPE" "a.txt" "custom_type-1: non-bumping"
run_in_dir "adversarial: custom type + 0.0.0+meta preserved -> 0.0.0+meta.1" "$NON_GIT_DIR" 0 "0.0.0+meta.1" exact next --repo "$REPO_CUSTOM_TYPE"
commit_file "$REPO_CUSTOM_TYPE" "a.txt" "feat(scope): handle a:b and !: tokens"
run_in_dir "adversarial: colons and !: inside description -> 0.1.0" "$NON_GIT_DIR" 0 "0.1.0" exact next --repo "$REPO_CUSTOM_TYPE"
commit_file "$REPO_CUSTOM_TYPE" "a.txt" "ci_2-test!: breaking custom type"
run_in_dir "adversarial: custom type with digits/underscore/hyphen and ! -> 1.0.0" "$NON_GIT_DIR" 0 "1.0.0" exact next --repo "$REPO_CUSTOM_TYPE"

echo "[acceptance] wo_003_conventional_commits: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
