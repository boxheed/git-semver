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
  mkdir -p "$(dirname "$dir/$file")"
  echo "$msg" >> "$dir/$file"
  git -C "$dir" add "$file"
  git -C "$dir" commit -q -m "$msg"
}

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
      if [[ "$actual_err" != error:* ]] && [[ "$actual_err" != *"error:"* ]]; then
        ok=0
        reason="expected 'error: ...' diagnostic on stderr, got '$actual_err'"
      fi
    fi
  fi

  if [[ "$ok" -eq 1 ]]; then
    pass_case
  else
    fail_case "$name" "$reason" "args=[$*] stdout=[$actual_out] stderr=[$actual_err]"
  fi
}

assert_annotated_tag() {
  local name="$1"
  local repo="$2"
  local tag="$3"
  local expected_target="$4"

  local ref="refs/tags/$tag"
  local obj_type=""
  obj_type="$(git -C "$repo" cat-file -t "$ref" 2>/dev/null || true)"
  if [[ "$obj_type" != "tag" ]]; then
    fail_case "$name (tag type)" "expected annotated tag type 'tag', got '$obj_type'"
    return
  fi

  local target=""
  target="$(git -C "$repo" rev-parse "${ref}^{commit}" 2>/dev/null || true)"
  if [[ "$target" != "$expected_target" ]]; then
    fail_case "$name (target)" "expected target '$expected_target', got '$target'"
    return
  fi

  local msg=""
  msg="$(git -C "$repo" for-each-ref --format='%(contents)' "$ref")"
  if [[ "$msg" != "Release $tag" ]]; then
    fail_case "$name (message)" "expected tag message 'Release $tag', got '$msg'"
    return
  fi

  local raw_tag=""
  raw_tag="$(git -C "$repo" cat-file tag "$ref")"
  if [[ "$raw_tag" == *"-----BEGIN PGP SIGNATURE-----"* ]] || [[ "$raw_tag" == *"-----BEGIN SSH SIGNATURE-----"* ]]; then
    fail_case "$name (unsigned)" "expected unsigned tag, found signature"
    return
  fi

  pass_case
}

assert_lightweight_tag() {
  local name="$1"
  local repo="$2"
  local tag="$3"
  local expected_target="$4"

  local ref="refs/tags/$tag"
  local obj_type=""
  obj_type="$(git -C "$repo" cat-file -t "$ref" 2>/dev/null || true)"
  if [[ "$obj_type" != "commit" ]]; then
    fail_case "$name (lightweight type)" "expected lightweight tag type 'commit', got '$obj_type'"
    return
  fi

  local target=""
  target="$(git -C "$repo" rev-parse "$ref" 2>/dev/null || true)"
  if [[ "$target" != "$expected_target" ]]; then
    fail_case "$name (lightweight target)" "expected target '$expected_target', got '$target'"
    return
  fi

  pass_case
}

assert_refs_snapshot() {
  local name="$1"
  local repo="$2"
  local expected_refs="$3"
  local actual_refs=""
  actual_refs="$(git -C "$repo" show-ref 2>/dev/null || true)"
  if [[ "$actual_refs" == "$expected_refs" ]]; then
    pass_case
  else
    fail_case "$name (no mutation)" "refs changed! expected='$expected_refs' actual='$actual_refs'"
  fi
}

# ==============================================================================
# 1. --help and -h documentation
# ==============================================================================
for flag in --help -h; do
  for token in current next tag parse bump --repo --pre --build --prefix --lightweight --allow-dirty --dry-run; do
    run_in_dir "help ($flag) documents $token" "$TMP_DIR" 0 "$token" contains "$flag"
  done
  help_out="$("$BIN" "$flag")"
  if echo "$help_out" | grep -E "^[[:space:]]*(git-semver[[:space:]]+)?tag\b.*--repo.*--pre.*--build.*--prefix.*--lightweight.*--allow-dirty.*--dry-run" >/dev/null; then
    pass_case
  else
    fail_case "help ($flag) tag line lists all flags" "tag usage line missing expected options" "$help_out"
  fi
done

# ==============================================================================
# 2. Default annotated tag creation (CWD, --repo, untagged, tagged, detached HEAD,
#    ambient GIT_* pollution, tag.gpgsign / tag.forceSignAnnotated)
# ==============================================================================
REPO_BASIC="$TMP_DIR/repo_basic"
init_repo "$REPO_BASIC"
commit_file "$REPO_BASIC" "a.txt" "feat: initial feature"
HEAD_SHA="$(git -C "$REPO_BASIC" rev-parse HEAD)"

# Dry-run followed by real tag from CWD
run_in_dir "untagged dry-run from CWD" "$REPO_BASIC" 0 "v0.1.0" exact tag --dry-run
assert_refs_snapshot "untagged dry-run creates no tag" "$REPO_BASIC" "$(git -C "$REPO_BASIC" show-ref)"

run_in_dir "untagged annotated tag from CWD" "$REPO_BASIC" 0 "v0.1.0" exact tag
assert_annotated_tag "untagged annotated tag verify" "$REPO_BASIC" "v0.1.0" "$HEAD_SHA"

# Next fix commit tagged via --repo from outside repo
commit_file "$REPO_BASIC" "b.txt" "fix: patch issue"
HEAD_SHA2="$(git -C "$REPO_BASIC" rev-parse HEAD)"
run_in_dir "annotated tag via --repo" "$TMP_DIR" 0 "v0.1.1" exact tag --repo "$REPO_BASIC"
assert_annotated_tag "annotated tag via --repo verify" "$REPO_BASIC" "v0.1.1" "$HEAD_SHA2"

# Detached HEAD with ambient GIT_DIR/GIT_WORK_TREE/GIT_INDEX_FILE pollution + gpgsign=true
REPO_POLLUTE="$TMP_DIR/repo_pollute"
init_repo "$REPO_POLLUTE"
commit_file "$REPO_POLLUTE" "x.txt" "chore: decoy repo"

FAKE_GPG="$TMP_DIR/fake-gpg.sh"
GPG_MARKER="$TMP_DIR/gpg_was_called"
cat > "$FAKE_GPG" <<EOF
#!/usr/bin/env bash
touch "$GPG_MARKER"
exit 1
EOF
chmod +x "$FAKE_GPG"

git -C "$REPO_BASIC" checkout -q --detach HEAD
commit_file "$REPO_BASIC" "c.txt" "feat!: breaking change"
HEAD_DETACHED="$(git -C "$REPO_BASIC" rev-parse HEAD)"
git -C "$REPO_BASIC" config tag.gpgsign true
git -C "$REPO_BASIC" config tag.forceSignAnnotated true
git -C "$REPO_BASIC" config gpg.program "$FAKE_GPG"

(
  export GIT_DIR="$REPO_POLLUTE/.git"
  export GIT_WORK_TREE="$REPO_POLLUTE"
  export GIT_INDEX_FILE="$TMP_DIR/nonexistent_index"
  run_in_dir "detached HEAD + ambient GIT_* + gpgsign" "$REPO_BASIC" 0 "v1.0.0" exact tag
)
assert_annotated_tag "detached HEAD + gpgsign verify" "$REPO_BASIC" "v1.0.0" "$HEAD_DETACHED"
if [[ -e "$GPG_MARKER" ]]; then
  fail_case "gpgsign ignored on annotated tag" "gpg.program was invoked unexpectedly"
else
  pass_case
fi

# ==============================================================================
# 3. Lightweight tag creation (--lightweight, even with tag.gpgsign=true)
# ==============================================================================
REPO_LW="$TMP_DIR/repo_lightweight"
init_repo "$REPO_LW"
commit_file "$REPO_LW" "a.txt" "feat: base"
git -C "$REPO_LW" tag -a -m "Release v1.0.0" v1.0.0
commit_file "$REPO_LW" "b.txt" "fix: hotfix"
LW_HEAD="$(git -C "$REPO_LW" rev-parse HEAD)"
git -C "$REPO_LW" config tag.gpgsign true
git -C "$REPO_LW" config tag.forceSignAnnotated true
git -C "$REPO_LW" config gpg.program "$FAKE_GPG"

run_in_dir "lightweight tag with gpgsign=true" "$TMP_DIR" 0 "v1.0.1" exact tag --lightweight --repo="$REPO_LW"
assert_lightweight_tag "lightweight tag verify" "$REPO_LW" "v1.0.1" "$LW_HEAD"
if [[ -e "$GPG_MARKER" ]]; then
  fail_case "gpgsign ignored on lightweight tag" "gpg.program was invoked unexpectedly"
else
  pass_case
fi

# ==============================================================================
# 4. Custom and empty --prefix (space-separated, =, hierarchical, bare)
# ==============================================================================
REPO_PREFIX="$TMP_DIR/repo_prefix"
init_repo "$REPO_PREFIX"
commit_file "$REPO_PREFIX" "a.txt" "feat: one"
P_HEAD1="$(git -C "$REPO_PREFIX" rev-parse HEAD)"
run_in_dir "custom --prefix space form" "$REPO_PREFIX" 0 "release-0.1.0" exact tag --prefix release-
assert_annotated_tag "custom --prefix space verify" "$REPO_PREFIX" "release-0.1.0" "$P_HEAD1"

commit_file "$REPO_PREFIX" "b.txt" "feat: two"
P_HEAD2="$(git -C "$REPO_PREFIX" rev-parse HEAD)"
run_in_dir "custom --prefix= hierarchical" "$REPO_PREFIX" 0 "rel/0.1.0" exact tag --prefix=rel/
assert_annotated_tag "custom --prefix= hierarchical verify" "$REPO_PREFIX" "rel/0.1.0" "$P_HEAD2"

# Note: non-v tags above don't match v* / bare SemVer tag discovery? Wait: WO-002 discovers v-prefixed and bare SemVer tags.
# Let's use a fresh repo for bare SemVer prefix tests so version discovery is clean.
REPO_BARE_PREFIX="$TMP_DIR/repo_bare_prefix"
init_repo "$REPO_BARE_PREFIX"
commit_file "$REPO_BARE_PREFIX" "a.txt" "feat: initial"
BP_HEAD1="$(git -C "$REPO_BARE_PREFIX" rev-parse HEAD)"
run_in_dir "empty --prefix space form" "$REPO_BARE_PREFIX" 0 "0.1.0" exact tag --prefix ""
assert_annotated_tag "empty --prefix space verify" "$REPO_BARE_PREFIX" "0.1.0" "$BP_HEAD1"

commit_file "$REPO_BARE_PREFIX" "b.txt" "fix: patch"
BP_HEAD2="$(git -C "$REPO_BARE_PREFIX" rev-parse HEAD)"
run_in_dir "empty --prefix= form" "$REPO_BARE_PREFIX" 0 "0.1.1" exact tag --prefix=""
assert_annotated_tag "empty --prefix= verify" "$REPO_BARE_PREFIX" "0.1.1" "$BP_HEAD2"

# ==============================================================================
# 5. --pre and --build combinations matching `next` (arbitrary flag ordering)
# ==============================================================================
REPO_PRE="$TMP_DIR/repo_pre"
init_repo "$REPO_PRE"
commit_file "$REPO_PRE" "a.txt" "feat: start"
git -C "$REPO_PRE" tag -a -m "Release v1.2.3" v1.2.3

# Normal -> pre-release
commit_file "$REPO_PRE" "b.txt" "feat: new feature"
EXPECTED_NEXT="$("$BIN" next --repo "$REPO_PRE" --pre alpha)"
run_in_dir "tag normal->pre matches next (v$EXPECTED_NEXT)" "$TMP_DIR" 0 "v$EXPECTED_NEXT" exact tag --pre alpha --repo "$REPO_PRE"
assert_annotated_tag "tag normal->pre verify" "$REPO_PRE" "v$EXPECTED_NEXT" "$(git -C "$REPO_PRE" rev-parse HEAD)"

# Same-channel pre-release increment
commit_file "$REPO_PRE" "c.txt" "fix: bug"
EXPECTED_NEXT="$("$BIN" next --repo "$REPO_PRE" --pre=alpha)"
run_in_dir "tag same-channel pre (v$EXPECTED_NEXT)" "$TMP_DIR" 0 "v$EXPECTED_NEXT" exact tag --pre=alpha --repo="$REPO_PRE"
assert_annotated_tag "tag same-channel verify" "$REPO_PRE" "v$EXPECTED_NEXT" "$(git -C "$REPO_PRE" rev-parse HEAD)"

# Channel switch
commit_file "$REPO_PRE" "d.txt" "fix: another"
EXPECTED_NEXT="$("$BIN" next --repo "$REPO_PRE" --pre beta)"
run_in_dir "tag channel switch (v$EXPECTED_NEXT)" "$TMP_DIR" 0 "v$EXPECTED_NEXT" exact tag --repo "$REPO_PRE" --pre beta
assert_annotated_tag "tag channel switch verify" "$REPO_PRE" "v$EXPECTED_NEXT" "$(git -C "$REPO_PRE" rev-parse HEAD)"

# Graduation to stable release
commit_file "$REPO_PRE" "e.txt" "fix: finalize"
EXPECTED_NEXT="$("$BIN" next --repo "$REPO_PRE")"
run_in_dir "tag graduate to stable (v$EXPECTED_NEXT)" "$TMP_DIR" 0 "v$EXPECTED_NEXT" exact tag --repo "$REPO_PRE"
assert_annotated_tag "tag graduate verify" "$REPO_PRE" "v$EXPECTED_NEXT" "$(git -C "$REPO_PRE" rev-parse HEAD)"

# Build metadata attachment + arbitrary flag ordering + --lightweight + --prefix
commit_file "$REPO_PRE" "f.txt" "fix: build meta"
EXPECTED_NEXT="$("$BIN" next --repo "$REPO_PRE" --pre rc --build 20261214.1)"
run_in_dir "tag arbitrary flag order + pre + build" "$TMP_DIR" 0 "rel-$EXPECTED_NEXT" exact \
  tag --build=20261214.1 --lightweight --prefix rel- --pre rc --repo "$REPO_PRE"
assert_lightweight_tag "tag pre+build+prefix+lightweight verify" "$REPO_PRE" "rel-$EXPECTED_NEXT" "$(git -C "$REPO_PRE" rev-parse HEAD)"

# ==============================================================================
# 6. --dry-run without Git committer identity + pre-flight failure parity
# ==============================================================================
REPO_NO_ID="$TMP_DIR/repo_no_identity"
mkdir -p "$REPO_NO_ID"
git -C "$REPO_NO_ID" init -q
git -C "$REPO_NO_ID" config core.hooksPath /dev/null
echo "feat: init" > "$REPO_NO_ID/a.txt"
git -C "$REPO_NO_ID" add a.txt
GIT_AUTHOR_NAME="Init" GIT_AUTHOR_EMAIL="init@example.com" \
GIT_COMMITTER_NAME="Init" GIT_COMMITTER_EMAIL="init@example.com" \
  git -C "$REPO_NO_ID" commit -q -m "feat: init"

SNAP_NO_ID="$(git -C "$REPO_NO_ID" show-ref)"
(
  export GIT_CONFIG_GLOBAL=/dev/null
  export GIT_CONFIG_NOSYSTEM=1
  unset GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL EMAIL
  run_in_dir "dry-run succeeds with unset Git identity" "$REPO_NO_ID" 0 "v0.1.0" exact tag --dry-run
  assert_refs_snapshot "dry-run without identity leaves no refs" "$REPO_NO_ID" "$SNAP_NO_ID"

  # Real annotated tag fails cleanly when identity is unset
  run_in_dir "real annotated tag fails with unset Git identity" "$REPO_NO_ID" nonzero "" empty tag
  assert_refs_snapshot "real annotated tag failure leaves no refs" "$REPO_NO_ID" "$SNAP_NO_ID"
)

# ==============================================================================
# 7. Dirty working tree protection, .gitignore, showUntrackedFiles=no, --allow-dirty
# ==============================================================================
REPO_DIRTY="$TMP_DIR/repo_dirty"
init_repo "$REPO_DIRTY"
echo "*.log" > "$REPO_DIRTY/.gitignore"
git -C "$REPO_DIRTY" add .gitignore
git -C "$REPO_DIRTY" commit -q -m "chore: ignore logs"
commit_file "$REPO_DIRTY" "tracked.txt" "feat: tracked"
DIRTY_SNAP="$(git -C "$REPO_DIRTY" show-ref)"

# 7a. Ignored file alone must NOT block tagging
echo "ignored" > "$REPO_DIRTY/debug.log"
run_in_dir "ignored file does not block dry-run" "$REPO_DIRTY" 0 "v0.1.0" exact tag --dry-run
rm "$REPO_DIRTY/debug.log"

# 7b. Modified tracked file blocks real and dry-run
echo "modified" >> "$REPO_DIRTY/tracked.txt"
run_in_dir "modified tracked blocks tag" "$REPO_DIRTY" nonzero "" empty tag
assert_refs_snapshot "modified tracked no mutation" "$REPO_DIRTY" "$DIRTY_SNAP"
run_in_dir "modified tracked blocks dry-run" "$REPO_DIRTY" nonzero "" empty tag --dry-run
git -C "$REPO_DIRTY" checkout -q -- tracked.txt

# 7c. Staged new file blocks real and dry-run
echo "staged" > "$REPO_DIRTY/staged.txt"
git -C "$REPO_DIRTY" add staged.txt
run_in_dir "staged change blocks tag" "$REPO_DIRTY" nonzero "" empty tag
assert_refs_snapshot "staged change no mutation" "$REPO_DIRTY" "$DIRTY_SNAP"
run_in_dir "staged change blocks dry-run" "$REPO_DIRTY" nonzero "" empty tag --dry-run
git -C "$REPO_DIRTY" reset -q HEAD -- staged.txt
rm "$REPO_DIRTY/staged.txt"

# 7d. Untracked file blocks even when status.showUntrackedFiles=no (and filename with space)
git -C "$REPO_DIRTY" config status.showUntrackedFiles no
echo "untracked" > "$REPO_DIRTY/untracked file.txt"
run_in_dir "untracked blocks even with showUntrackedFiles=no" "$REPO_DIRTY" nonzero "" empty tag
assert_refs_snapshot "untracked no mutation" "$REPO_DIRTY" "$DIRTY_SNAP"
run_in_dir "untracked blocks dry-run with showUntrackedFiles=no" "$REPO_DIRTY" nonzero "" empty tag --dry-run

# 7e. Adversarial: dirty file at repo root blocks when --repo points to subdirectory
mkdir -p "$REPO_DIRTY/sub/dir"
run_in_dir "dirty root blocks --repo subdirectory" "$TMP_DIR" nonzero "" empty tag --repo "$REPO_DIRTY/sub/dir"

# 7f. --allow-dirty succeeds on dirty working tree (also with modified tracked)
echo "modified" >> "$REPO_DIRTY/tracked.txt"
run_in_dir "--allow-dirty succeeds on dirty tree (dry-run)" "$REPO_DIRTY" 0 "v0.1.0" exact tag --allow-dirty --dry-run
assert_refs_snapshot "--allow-dirty dry-run creates no tag" "$REPO_DIRTY" "$DIRTY_SNAP"
run_in_dir "--allow-dirty succeeds on dirty tree" "$REPO_DIRTY" 0 "v0.1.0" exact tag --allow-dirty
assert_annotated_tag "--allow-dirty verify" "$REPO_DIRTY" "v0.1.0" "$(git -C "$REPO_DIRTY" rev-parse HEAD)"

# ==============================================================================
# 8. Bare repository and --repo <repo>/.git skip cleanliness check
# ==============================================================================
REPO_SRC="$TMP_DIR/repo_src_for_bare"
init_repo "$REPO_SRC"
commit_file "$REPO_SRC" "a.txt" "feat: bare feature"
BARE_HEAD="$(git -C "$REPO_SRC" rev-parse HEAD)"

REPO_BARE="$TMP_DIR/repo_bare.git"
git clone -q --bare "$REPO_SRC" "$REPO_BARE"
git -C "$REPO_BARE" config user.name "QA Bare"
git -C "$REPO_BARE" config user.email "bare@example.com"

run_in_dir "bare repo via --repo without --allow-dirty" "$TMP_DIR" 0 "v0.1.0" exact tag --repo "$REPO_BARE"
assert_annotated_tag "bare repo tag verify" "$REPO_BARE" "v0.1.0" "$BARE_HEAD"

# Second bare repo tested from inside the bare repo CWD
REPO_BARE2="$TMP_DIR/repo_bare2.git"
git clone -q --bare "$REPO_SRC" "$REPO_BARE2"
git -C "$REPO_BARE2" config user.name "QA Bare2"
git -C "$REPO_BARE2" config user.email "bare2@example.com"
run_in_dir "bare repo from CWD without --allow-dirty" "$REPO_BARE2" 0 "v0.1.0" exact tag
assert_annotated_tag "bare repo CWD tag verify" "$REPO_BARE2" "v0.1.0" "$BARE_HEAD"

# --repo <repo>/.git skips cleanliness check even if worktree has untracked file
echo "dirty" > "$REPO_SRC/untracked.txt"
run_in_dir "--repo <repo>/.git skips worktree check" "$TMP_DIR" 0 "v0.1.0" exact tag --repo "$REPO_SRC/.git"
assert_annotated_tag "--repo <repo>/.git tag verify" "$REPO_SRC" "v0.1.0" "$BARE_HEAD"

# ==============================================================================
# 9. Failure cases & zero-mutation guarantees
# ==============================================================================
# 9a. Missing path, file path, non-Git dir, unborn HEAD
run_in_dir "missing --repo path" "$TMP_DIR" nonzero "" empty tag --repo "$TMP_DIR/does_not_exist"
echo "not a dir" > "$TMP_DIR/regular_file"
run_in_dir "file path as --repo" "$TMP_DIR" nonzero "" empty tag --repo "$TMP_DIR/regular_file"
mkdir -p "$TMP_DIR/non_git_dir"
run_in_dir "non-Git dir as --repo" "$TMP_DIR" nonzero "" empty tag --repo "$TMP_DIR/non_git_dir"

REPO_UNBORN="$TMP_DIR/repo_unborn"
init_repo "$REPO_UNBORN"
run_in_dir "unborn HEAD fails" "$REPO_UNBORN" nonzero "" empty tag
run_in_dir "unborn HEAD fails on dry-run" "$REPO_UNBORN" nonzero "" empty tag --dry-run

# 9b. No bumping commits since latest reachable SemVer tag (0 commits and non-bumping commits)
REPO_NOBUMP="$TMP_DIR/repo_nobump"
init_repo "$REPO_NOBUMP"
commit_file "$REPO_NOBUMP" "a.txt" "feat: v1"
git -C "$REPO_NOBUMP" tag -a -m "Release v1.0.0" v1.0.0
NOBUMP_SNAP="$(git -C "$REPO_NOBUMP" show-ref)"

run_in_dir "zero commits since tag fails" "$REPO_NOBUMP" nonzero "" empty tag
assert_refs_snapshot "zero commits since tag no mutation" "$REPO_NOBUMP" "$NOBUMP_SNAP"
run_in_dir "zero commits since tag fails on dry-run" "$REPO_NOBUMP" nonzero "" empty tag --dry-run

commit_file "$REPO_NOBUMP" "b.txt" "chore: update docs"
commit_file "$REPO_NOBUMP" "c.txt" "random non-conventional message"
NOBUMP_SNAP2="$(git -C "$REPO_NOBUMP" show-ref)"
run_in_dir "only non-bumping commits fails" "$REPO_NOBUMP" nonzero "" empty tag
assert_refs_snapshot "non-bumping commits no mutation" "$REPO_NOBUMP" "$NOBUMP_SNAP2"
run_in_dir "only non-bumping commits fails on dry-run" "$REPO_NOBUMP" nonzero "" empty tag --dry-run

# 9c. Existing tag collision (unreachable AND reachable) — existing tag unchanged
REPO_EXISTS="$TMP_DIR/repo_exists"
init_repo "$REPO_EXISTS"
commit_file "$REPO_EXISTS" "a.txt" "feat: base"
git -C "$REPO_EXISTS" tag -a -m "Release v1.0.0" v1.0.0

# Create unreachable tag v1.1.0 on a side branch
git -C "$REPO_EXISTS" checkout -q -b side
commit_file "$REPO_EXISTS" "side.txt" "fix: side"
SIDE_SHA="$(git -C "$REPO_EXISTS" rev-parse HEAD)"
git -C "$REPO_EXISTS" tag -a -m "Existing unreachable" v1.1.0 "$SIDE_SHA"
UNREACH_OID="$(git -C "$REPO_EXISTS" rev-parse refs/tags/v1.1.0)"

# Switch back to main branch and add feat -> next is v1.1.0
git -C "$REPO_EXISTS" checkout -q -
commit_file "$REPO_EXISTS" "main.txt" "feat: conflict"

# Also create reachable custom-prefixed tag release-1.1.0 on HEAD~1
git -C "$REPO_EXISTS" tag -a -m "Existing reachable" release-1.1.0 HEAD~1
REACH_OID="$(git -C "$REPO_EXISTS" rev-parse refs/tags/release-1.1.0)"
EXISTS_SNAP="$(git -C "$REPO_EXISTS" show-ref)"

run_in_dir "existing unreachable tag fails" "$REPO_EXISTS" nonzero "" empty tag
run_in_dir "existing unreachable tag fails on dry-run" "$REPO_EXISTS" nonzero "" empty tag --dry-run
run_in_dir "existing reachable custom tag fails" "$REPO_EXISTS" nonzero "" empty tag --prefix release-
run_in_dir "existing reachable custom tag fails on dry-run" "$REPO_EXISTS" nonzero "" empty tag --prefix release- --dry-run
assert_refs_snapshot "existing tag collision leaves all refs unchanged" "$REPO_EXISTS" "$EXISTS_SNAP"

if [[ "$(git -C "$REPO_EXISTS" rev-parse refs/tags/v1.1.0)" == "$UNREACH_OID" ]] && \
   [[ "$(git -C "$REPO_EXISTS" rev-parse refs/tags/release-1.1.0)" == "$REACH_OID" ]]; then
  pass_case
else
  fail_case "existing tag OIDs preserved" "tag OIDs were modified on collision"
fi

# Adversarial: branch with same name as target tag does NOT block tag creation
git -C "$REPO_EXISTS" branch v1.1.0-rc.1
run_in_dir "branch sharing tag name does not block tag" "$REPO_EXISTS" 0 "v1.1.0-rc.1" exact tag --pre rc
assert_annotated_tag "branch sharing tag name verify" "$REPO_EXISTS" "v1.1.0-rc.1" "$(git -C "$REPO_EXISTS" rev-parse HEAD)"

# 9d. Invalid tag names via --prefix (consistent in real & dry-run)
REPO_INV_PFX="$TMP_DIR/repo_inv_pfx"
init_repo "$REPO_INV_PFX"
commit_file "$REPO_INV_PFX" "a.txt" "feat: something"
INV_PFX_SNAP="$(git -C "$REPO_INV_PFX" show-ref)"

for bad_pfx in "v " "v.." "-rel-" "v~1" "v:" "v//" "-"; do
  run_in_dir "invalid prefix '$bad_pfx' fails" "$REPO_INV_PFX" nonzero "" empty tag "--prefix=$bad_pfx"
  run_in_dir "invalid prefix '$bad_pfx' dry-run fails" "$REPO_INV_PFX" nonzero "" empty tag "--prefix=$bad_pfx" --dry-run
done
assert_refs_snapshot "invalid prefix leaves no refs" "$REPO_INV_PFX" "$INV_PFX_SNAP"

# 9e. u64::MAX core and pre-release counter overflow
REPO_OVF="$TMP_DIR/repo_overflow"
init_repo "$REPO_OVF"
commit_file "$REPO_OVF" "a.txt" "feat!: max core"
git -C "$REPO_OVF" tag "v18446744073709551615.0.0"
commit_file "$REPO_OVF" "b.txt" "feat!: overflow major"
run_in_dir "u64::MAX core overflow fails" "$REPO_OVF" nonzero "" empty tag

REPO_PRE_OVF="$TMP_DIR/repo_pre_overflow"
init_repo "$REPO_PRE_OVF"
commit_file "$REPO_PRE_OVF" "a.txt" "fix: max pre"
git -C "$REPO_PRE_OVF" tag "v1.0.0-alpha.18446744073709551615"
commit_file "$REPO_PRE_OVF" "b.txt" "fix: overflow pre"
run_in_dir "u64::MAX pre-release counter overflow fails" "$REPO_PRE_OVF" nonzero "" empty tag --pre alpha

# 9f. Invalid CLI invocations (up-front validation, duplicates, leading '-', etc.)
# Missing values
run_in_dir "missing --repo value" "$REPO_BASIC" nonzero "" empty tag --repo
run_in_dir "missing --pre value" "$REPO_BASIC" nonzero "" empty tag --pre
run_in_dir "missing --build value" "$REPO_BASIC" nonzero "" empty tag --build
run_in_dir "missing --prefix value" "$REPO_BASIC" nonzero "" empty tag --prefix

# Empty values for --repo, --pre, --build
run_in_dir "empty --repo space" "$REPO_BASIC" nonzero "" empty tag --repo ""
run_in_dir "empty --repo=" "$REPO_BASIC" nonzero "" empty tag --repo=
run_in_dir "empty --pre space" "$REPO_BASIC" nonzero "" empty tag --pre ""
run_in_dir "empty --pre=" "$REPO_BASIC" nonzero "" empty tag --pre=
run_in_dir "empty --build space" "$REPO_BASIC" nonzero "" empty tag --build ""
run_in_dir "empty --build=" "$REPO_BASIC" nonzero "" empty tag --build=

# Space-separated value starting with '-' after --prefix/--pre/--build
run_in_dir "leading '-' after --prefix" "$REPO_BASIC" nonzero "" empty tag --prefix --dry-run
run_in_dir "leading '-h' after --prefix" "$REPO_BASIC" nonzero "" empty tag --prefix -h
run_in_dir "leading '-' after --pre" "$REPO_BASIC" nonzero "" empty tag --pre --dry-run
run_in_dir "leading '-' after --build" "$REPO_BASIC" nonzero "" empty tag --build --repo .

# Up-front --pre / --build validation even on unborn HEAD and no-bump repos
run_in_dir "invalid --pre on unborn HEAD" "$REPO_UNBORN" nonzero "" empty tag --pre "bad..id"
run_in_dir "invalid --pre leading zero on no-bump" "$REPO_NOBUMP" nonzero "" empty tag --pre "01"
run_in_dir "invalid --build on unborn HEAD" "$REPO_UNBORN" nonzero "" empty tag --build "bad_meta"

# Duplicate flags across space and = forms
run_in_dir "duplicate --repo" "$TMP_DIR" nonzero "" empty tag --repo "$REPO_BASIC" --repo="$REPO_BASIC"
run_in_dir "duplicate --pre" "$REPO_BASIC" nonzero "" empty tag --pre a --pre=b
run_in_dir "duplicate --build" "$REPO_BASIC" nonzero "" empty tag --build x --build=y
run_in_dir "duplicate --prefix" "$REPO_BASIC" nonzero "" empty tag --prefix v --prefix=r-
run_in_dir "duplicate --dry-run" "$REPO_BASIC" nonzero "" empty tag --dry-run --dry-run
run_in_dir "duplicate --lightweight" "$REPO_BASIC" nonzero "" empty tag --lightweight --lightweight
run_in_dir "duplicate --allow-dirty" "$REPO_BASIC" nonzero "" empty tag --allow-dirty --allow-dirty

# Boolean flags with = values
run_in_dir "--dry-run=true rejected" "$REPO_BASIC" nonzero "" empty tag --dry-run=true
run_in_dir "--lightweight=false rejected" "$REPO_BASIC" nonzero "" empty tag --lightweight=false
run_in_dir "--allow-dirty=1 rejected" "$REPO_BASIC" nonzero "" empty tag --allow-dirty=1

# Extra positionals and unknown/unsupported flags
run_in_dir "extra positional arg rejected" "$REPO_BASIC" nonzero "" empty tag extra
run_in_dir "tag --help rejected" "$REPO_BASIC" nonzero "" empty tag --help
run_in_dir "tag -h rejected" "$REPO_BASIC" nonzero "" empty tag -h
run_in_dir "tag --force rejected" "$REPO_BASIC" nonzero "" empty tag --force
run_in_dir "tag -f rejected" "$REPO_BASIC" nonzero "" empty tag -f
run_in_dir "tag --sign rejected" "$REPO_BASIC" nonzero "" empty tag --sign
run_in_dir "tag -s rejected" "$REPO_BASIC" nonzero "" empty tag -s
run_in_dir "tag --message rejected" "$REPO_BASIC" nonzero "" empty tag --message foo
run_in_dir "tag --json rejected" "$REPO_BASIC" nonzero "" empty tag --json
run_in_dir "next --dry-run rejected" "$REPO_BASIC" nonzero "" empty next --dry-run
run_in_dir "next --prefix rejected" "$REPO_BASIC" nonzero "" empty next --prefix v
run_in_dir "current --allow-dirty rejected" "$REPO_BASIC" nonzero "" empty current --allow-dirty

# Adversarial: non-SemVer tag present does not break tagging on untagged SemVer history
REPO_NONSEMVER="$TMP_DIR/repo_nonsemver_tag"
init_repo "$REPO_NONSEMVER"
commit_file "$REPO_NONSEMVER" "a.txt" "fix: small fix"
git -C "$REPO_NONSEMVER" tag "latest"
run_in_dir "non-SemVer tag ignored, creates v0.0.1" "$REPO_NONSEMVER" 0 "v0.0.1" exact tag
assert_annotated_tag "non-SemVer tag ignored verify" "$REPO_NONSEMVER" "v0.0.1" "$(git -C "$REPO_NONSEMVER" rev-parse HEAD)"

echo "[acceptance] wo_005_tag_command: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
