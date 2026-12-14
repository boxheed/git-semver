#!/usr/bin/env bash
set -euo pipefail

# Isolate test setup git commands from any ambient git env vars
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
export CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"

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

if ! command -v jq >/dev/null 2>&1; then
  echo "FAIL: jq is required for JSON acceptance validation" >&2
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
  printf '%s\n' "$msg" >> "$dir/$file"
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

# Verify a file contains a single compact JSON object terminated by exactly one '\n'
check_compact_json_file() {
  local name="$1"
  local out_file="$2"

  local byte_count
  byte_count="$(wc -c < "$out_file")"
  if [[ "$byte_count" -eq 0 ]]; then
    fail_case "$name (non-empty)" "expected JSON output, got 0 bytes"
    return 1
  fi

  local line_count
  line_count="$(wc -l < "$out_file")"
  if [[ "$line_count" -ne 1 ]]; then
    fail_case "$name (single line)" "expected 1 newline-terminated line, got $line_count lines" "content=$(cat "$out_file")"
    return 1
  fi

  # Ensure last byte is '\n'
  local last_hex
  last_hex="$(tail -c 1 "$out_file" | od -An -tx1 | tr -d ' \n')"
  if [[ "$last_hex" != "0a" ]]; then
    fail_case "$name (trailing newline)" "expected trailing 0x0a, got '$last_hex'"
    return 1
  fi

  # Validate RFC 8259 JSON object with jq
  if ! jq -e 'type == "object"' "$out_file" >/dev/null 2>&1; then
    fail_case "$name (valid JSON object)" "jq failed to parse JSON object" "content=$(cat "$out_file")"
    return 1
  fi

  # Ensure compact encoding (matches jq -c . byte-for-byte)
  local actual_line compacted
  actual_line="$(cat "$out_file")"
  compacted="$(jq -c . "$out_file")"
  if [[ "$actual_line" != "$compacted" ]]; then
    fail_case "$name (compact JSON)" "JSON output is not compact" "actual='$actual_line' compact='$compacted'"
    return 1
  fi

  return 0
}

run_in_dir() {
  local name="$1"
  local workdir="$2"
  local expected_exit="$3"    # "0" or "nonzero"
  local expected_stdout="$4"  # exact string | substring | empty
  local mode="$5"             # exact | contains | empty | json_exact | json_jq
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
    case "$mode" in
      exact)
        if [[ "$actual_out" != "$expected_stdout" ]]; then
          ok=0
          reason="expected stdout '$expected_stdout', got '$actual_out'"
        fi
        ;;
      contains)
        if [[ "$actual_out" != *"$expected_stdout"* ]]; then
          ok=0
          reason="expected stdout to contain '$expected_stdout', got '$actual_out'"
        fi
        ;;
      empty)
        if [[ "$(wc -c < "$out_file")" -ne 0 ]]; then
          ok=0
          reason="expected 0 bytes stdout, got $(wc -c < "$out_file") bytes: '$actual_out'"
        fi
        ;;
      json_exact)
        if ! check_compact_json_file "$name" "$out_file"; then
          return
        fi
        if [[ "$actual_out" != "$expected_stdout" ]]; then
          ok=0
          reason="expected JSON '$expected_stdout', got '$actual_out'"
        fi
        ;;
      json_jq)
        if ! check_compact_json_file "$name" "$out_file"; then
          return
        fi
        if ! jq -e "$expected_stdout" "$out_file" >/dev/null 2>&1; then
          ok=0
          reason="jq assertion failed: $expected_stdout"
        fi
        ;;
      *)
        echo "Internal error: unknown mode $mode" >&2
        exit 2
        ;;
    esac
  fi

  if [[ "$ok" -eq 1 ]]; then
    pass_case
  else
    fail_case "$name" "$reason" "workdir=$workdir args=[$*] stdout=[$actual_out] stderr=[$actual_err]"
  fi
}

NON_GIT_DIR="$TMP_DIR/non-git"
mkdir -p "$NON_GIT_DIR"

# ==============================================================================
# 1. --help, -h, and --version / -V
# ==============================================================================
for flag in --help -h; do
  help_out="$("$BIN" "$flag")"
  run_in_dir "help ($flag) exits 0" "$NON_GIT_DIR" 0 "changelog" contains "$flag"
  for token in "--json" "--from" "--to" "--repo" "current" "next" "tag" "parse" "bump" "changelog"; do
    run_in_dir "help ($flag) mentions $token" "$NON_GIT_DIR" 0 "$token" contains "$flag"
  done
  for sub in current next tag changelog parse bump; do
    if echo "$help_out" | grep -E "^[[:space:]]*(git-semver[[:space:]]+)?$sub\b.*--json" >/dev/null; then
      pass_case
    else
      fail_case "help ($flag) documents --json on $sub" "missing --json on $sub usage line" "$help_out"
    fi
  done
  if echo "$help_out" | grep -E "^[[:space:]]*(git-semver[[:space:]]+)?changelog\b.*--repo.*--from.*--to.*--json" >/dev/null; then
    pass_case
  else
    fail_case "help ($flag) changelog line documents all flags" "missing flags on changelog usage line" "$help_out"
  fi
done

run_in_dir "--version preserved" "$NON_GIT_DIR" 0 "git-semver 0.1.0" exact --version
run_in_dir "-V preserved" "$NON_GIT_DIR" 0 "git-semver 0.1.0" exact -V

# ==============================================================================
# 2. `parse --json`
# ==============================================================================
run_in_dir "parse 1.2.3 --json" "$NON_GIT_DIR" 0 \
  '{"version":"1.2.3","major":1,"minor":2,"patch":3,"prerelease":null,"build":null}' \
  json_exact parse 1.2.3 --json

run_in_dir "parse --json v1.2.3-alpha.1+build.42" "$NON_GIT_DIR" 0 \
  '{"version":"1.2.3-alpha.1+build.42","major":1,"minor":2,"patch":3,"prerelease":"alpha.1","build":"build.42"}' \
  json_exact parse --json v1.2.3-alpha.1+build.42

run_in_dir "parse 1.0.0-0 --json (prerelease only)" "$NON_GIT_DIR" 0 \
  '{"version":"1.0.0-0","major":1,"minor":0,"patch":0,"prerelease":"0","build":null}' \
  json_exact parse 1.0.0-0 --json

run_in_dir "parse 1.0.0+001 --json (build only)" "$NON_GIT_DIR" 0 \
  '{"version":"1.0.0+001","major":1,"minor":0,"patch":0,"prerelease":null,"build":"001"}' \
  json_exact parse 1.0.0+001 --json

run_in_dir "parse u64::MAX --json" "$NON_GIT_DIR" 0 \
  '{"version":"18446744073709551615.0.0","major":18446744073709551615,"minor":0,"patch":0,"prerelease":null,"build":null}' \
  json_exact parse 18446744073709551615.0.0 --json

# ==============================================================================
# 3. `bump --json` (flag permutations, pre-release, build, graduation)
# ==============================================================================
run_in_dir "bump minor 1.2.3 --json" "$NON_GIT_DIR" 0 \
  '{"version":"1.3.0","bump":"minor","prerelease":null,"build":null}' \
  json_exact bump minor 1.2.3 --json

run_in_dir "bump --json major v1.2.3-alpha.1+old --pre rc --build build.7" "$NON_GIT_DIR" 0 \
  '{"version":"2.0.0-rc.1+build.7","bump":"major","prerelease":"rc.1","build":"build.7"}' \
  json_exact bump --json major v1.2.3-alpha.1+old --pre rc --build build.7

run_in_dir "bump patch --pre=rc 1.2.4-rc.1 --json --build=001" "$NON_GIT_DIR" 0 \
  '{"version":"1.2.4-rc.2+001","bump":"patch","prerelease":"rc.2","build":"001"}' \
  json_exact bump patch --pre=rc 1.2.4-rc.1 --json --build=001

run_in_dir "bump patch 1.2.3-rc.1 --json (graduate)" "$NON_GIT_DIR" 0 \
  '{"version":"1.2.3","bump":"patch","prerelease":null,"build":null}' \
  json_exact bump patch 1.2.3-rc.1 --json

# ==============================================================================
# 4. `current --json` and `next --json`
# ==============================================================================
REPO_UNBORN="$TMP_DIR/repo_unborn"
init_repo "$REPO_UNBORN"
run_in_dir "current unborn --json" "$NON_GIT_DIR" 0 '{"version":"0.0.0"}' json_exact current --repo "$REPO_UNBORN" --json
run_in_dir "current unborn --json from CWD" "$REPO_UNBORN" 0 '{"version":"0.0.0"}' json_exact current --json
run_in_dir "next unborn --json (with --pre --build ignored on no bump)" "$NON_GIT_DIR" 0 \
  '{"current":"0.0.0","next":"0.0.0","bump":null}' \
  json_exact next --json --repo "$REPO_UNBORN" --pre rc --build 1

REPO_HIST="$TMP_DIR/repo_hist"
init_repo "$REPO_HIST"
commit_file "$REPO_HIST" "a.txt" "chore: initial"
run_in_dir "current untagged --json" "$NON_GIT_DIR" 0 '{"version":"0.0.0"}' json_exact current --repo="$REPO_HIST" --json
run_in_dir "next untagged no-bump --json" "$NON_GIT_DIR" 0 \
  '{"current":"0.0.0","next":"0.0.0","bump":null}' \
  json_exact next --repo "$REPO_HIST" --json

commit_file "$REPO_HIST" "a.txt" "fix: bug one"
run_in_dir "next untagged patch --json" "$NON_GIT_DIR" 0 \
  '{"current":"0.0.0","next":"0.0.1","bump":"patch"}' \
  json_exact next --repo "$REPO_HIST" --json

git -C "$REPO_HIST" tag -a -m "Release v1.2.3" v1.2.3
run_in_dir "current tagged --json" "$NON_GIT_DIR" 0 '{"version":"1.2.3"}' json_exact current --json --repo "$REPO_HIST"
run_in_dir "next tagged no commits --json" "$NON_GIT_DIR" 0 \
  '{"current":"1.2.3","next":"1.2.3","bump":null}' \
  json_exact next --repo "$REPO_HIST" --pre rc --build b1 --json

commit_file "$REPO_HIST" "a.txt" "feat: new feature"
run_in_dir "next tagged minor --pre --build --json" "$NON_GIT_DIR" 0 \
  '{"current":"1.2.3","next":"1.3.0-rc.1+b1","bump":"minor"}' \
  json_exact next --pre rc --json --repo "$REPO_HIST" --build b1

commit_file "$REPO_HIST" "a.txt" "feat!: break api"
run_in_dir "next tagged major --json" "$NON_GIT_DIR" 0 \
  '{"current":"1.2.3","next":"2.0.0","bump":"major"}' \
  json_exact next --repo "$REPO_HIST" --json

# ==============================================================================
# 5. `tag --json` (dry-run, annotated, lightweight, bare prefix, quote-escaped prefix, allow-dirty)
# ==============================================================================
REPO_TAG="$TMP_DIR/repo_tag"
init_repo "$REPO_TAG"
commit_file "$REPO_TAG" "a.txt" "feat: initial"
SNAP_TAG_BEFORE="$(git -C "$REPO_TAG" show-ref)"

run_in_dir "tag --dry-run --json" "$REPO_TAG" 0 \
  '{"tag":"v0.1.0","version":"0.1.0","dry_run":true,"kind":"annotated"}' \
  json_exact tag --dry-run --json
if [[ "$(git -C "$REPO_TAG" show-ref)" == "$SNAP_TAG_BEFORE" ]]; then
  pass_case
else
  fail_case "tag --dry-run --json zero mutation" "refs modified during dry-run"
fi

run_in_dir "tag annotated --json" "$TMP_DIR" 0 \
  '{"tag":"v0.1.0","version":"0.1.0","dry_run":false,"kind":"annotated"}' \
  json_exact tag --repo "$REPO_TAG" --json
if [[ "$(git -C "$REPO_TAG" cat-file -t refs/tags/v0.1.0)" == "tag" ]]; then
  pass_case
else
  fail_case "tag annotated --json creates annotated tag" "expected annotated tag"
fi

commit_file "$REPO_TAG" "a.txt" "fix: small fix"
run_in_dir "tag --lightweight --pre --build --json" "$REPO_TAG" 0 \
  '{"tag":"v0.1.1-rc.1+b1","version":"0.1.1-rc.1+b1","dry_run":false,"kind":"lightweight"}' \
  json_exact tag --json --lightweight --pre rc --build b1
if [[ "$(git -C "$REPO_TAG" cat-file -t refs/tags/v0.1.1-rc.1+b1)" == "commit" ]]; then
  pass_case
else
  fail_case "tag --lightweight --json creates lightweight tag" "expected commit ref"
fi

# Bare prefix "" and custom prefix containing double quotes
REPO_TAG_PFX="$TMP_DIR/repo_tag_pfx"
init_repo "$REPO_TAG_PFX"
commit_file "$REPO_TAG_PFX" "a.txt" "feat: one"
run_in_dir "tag --prefix '' --json" "$REPO_TAG_PFX" 0 \
  '{"tag":"0.1.0","version":"0.1.0","dry_run":false,"kind":"annotated"}' \
  json_exact tag --prefix "" --json

commit_file "$REPO_TAG_PFX" "b.txt" "feat: two"
run_in_dir "tag custom prefix with quotes --json" "$REPO_TAG_PFX" 0 \
  '{"tag":"rel-\"q\"-0.2.0","version":"0.2.0","dry_run":false,"kind":"annotated"}' \
  json_exact tag --prefix 'rel-"q"-' --json

# Dirty tree allowed with --allow-dirty --json (rel-"q"-0.2.0 is non-SemVer tag, so 0.1.0 + feat + fix -> 0.2.0)
echo "dirty" > "$REPO_TAG_PFX/untracked.txt"
commit_file "$REPO_TAG_PFX" "c.txt" "fix: patch"
run_in_dir "tag --allow-dirty --json" "$REPO_TAG_PFX" 0 \
  '{"tag":"v0.2.0","version":"0.2.0","dry_run":false,"kind":"annotated"}' \
  json_exact tag --allow-dirty --json

# ==============================================================================
# 6. `changelog` Markdown & `--json`
# ==============================================================================
# 6a. Unborn HEAD
run_in_dir "changelog unborn HEAD default Markdown -> 0 bytes" "$NON_GIT_DIR" 0 "" empty changelog --repo "$REPO_UNBORN"
run_in_dir "changelog unborn HEAD CWD Markdown -> 0 bytes" "$REPO_UNBORN" 0 "" empty changelog
run_in_dir "changelog unborn HEAD --json" "$NON_GIT_DIR" 0 \
  '{"from":null,"to":"HEAD","breaking":[],"features":[],"fixes":[]}' \
  json_exact changelog --repo "$REPO_UNBORN" --json

# 6b. Untagged repo, all 3 sections, order preservation, scoped/unscoped, footer breaking, ignored commits
REPO_CL="$TMP_DIR/repo_cl"
init_repo "$REPO_CL"
commit_file "$REPO_CL" "f.txt" "docs: ignored readme"
commit_file "$REPO_CL" "f.txt" "Non-conventional message

BREAKING CHANGE: ignored because not conventional"
run_in_dir "changelog only ignored commits -> 0 bytes" "$REPO_CL" 0 "" empty changelog
run_in_dir "changelog only ignored commits --json" "$REPO_CL" 0 \
  '{"from":null,"to":"HEAD","breaking":[],"features":[],"fixes":[]}' \
  json_exact changelog --json

commit_file "$REPO_CL" "f.txt" "fix: first bug"
H_FIX1="$(git -C "$REPO_CL" rev-parse HEAD)"
commit_file "$REPO_CL" "f.txt" "feat(auth): add login"
H_FEAT1="$(git -C "$REPO_CL" rev-parse HEAD)"
commit_file "$REPO_CL" "f.txt" "fix(ui): fix alignment"
H_FIX2="$(git -C "$REPO_CL" rev-parse HEAD)"
commit_file "$REPO_CL" "f.txt" "feat!: drop v0 protocol"
H_BRK1="$(git -C "$REPO_CL" rev-parse HEAD)"
printf 'fix(db): migrate schema\n\nBody text.\n\nBREAKING CHANGE: requires fresh migration\n' > "$TMP_DIR/brk_footer.txt"
commit_file_msg_file "$REPO_CL" "f.txt" "$TMP_DIR/brk_footer.txt"
H_BRK2="$(git -C "$REPO_CL" rev-parse HEAD)"
printf 'chore: drop old cli flag\n\nBREAKING-CHANGE: removed --legacy\n' > "$TMP_DIR/brk_hyphen.txt"
commit_file_msg_file "$REPO_CL" "f.txt" "$TMP_DIR/brk_hyphen.txt"
H_BRK3="$(git -C "$REPO_CL" rev-parse HEAD)"
commit_file "$REPO_CL" "f.txt" "feat: add export"
H_FEAT2="$(git -C "$REPO_CL" rev-parse HEAD)"
commit_file "$REPO_CL" "f.txt" "chore: bump deps"

EXPECTED_CL_MD="$(cat <<EOF
## Breaking Changes
- drop old cli flag (${H_BRK3:0:7})
- **db:** migrate schema (${H_BRK2:0:7})
- drop v0 protocol (${H_BRK1:0:7})

## Features
- add export (${H_FEAT2:0:7})
- **auth:** add login (${H_FEAT1:0:7})

## Bug Fixes
- **ui:** fix alignment (${H_FIX2:0:7})
- first bug (${H_FIX1:0:7})
EOF
)"
run_in_dir "changelog untagged all 3 sections Markdown" "$NON_GIT_DIR" 0 "$EXPECTED_CL_MD" exact changelog --repo "$REPO_CL"

# Verify JSON schema & exact arrays (and no duplication of breaking feat/fix into features/fixes)
run_in_dir "changelog untagged all 3 sections --json" "$NON_GIT_DIR" 0 \
  "keys_unsorted == [\"from\",\"to\",\"breaking\",\"features\",\"fixes\"] and
   .from == null and .to == \"HEAD\" and
   (.breaking | length) == 3 and
   .breaking[0] == {\"hash\":\"$H_BRK3\",\"scope\":null,\"description\":\"drop old cli flag\"} and
   .breaking[1] == {\"hash\":\"$H_BRK2\",\"scope\":\"db\",\"description\":\"migrate schema\"} and
   .breaking[2] == {\"hash\":\"$H_BRK1\",\"scope\":null,\"description\":\"drop v0 protocol\"} and
   (.features | length) == 2 and
   .features[0] == {\"hash\":\"$H_FEAT2\",\"scope\":null,\"description\":\"add export\"} and
   .features[1] == {\"hash\":\"$H_FEAT1\",\"scope\":\"auth\",\"description\":\"add login\"} and
   (.fixes | length) == 2 and
   .fixes[0] == {\"hash\":\"$H_FIX2\",\"scope\":\"ui\",\"description\":\"fix alignment\"} and
   .fixes[1] == {\"hash\":\"$H_FIX1\",\"scope\":null,\"description\":\"first bug\"}" \
  json_jq changelog --repo="$REPO_CL" --json

# 6c. Tagging v1.0.0 -> empty changelog on HEAD -> new commits -> auto-discovered --from=v1.0.0
git -C "$REPO_CL" tag -a -m "Release v1.0.0" v1.0.0
run_in_dir "changelog at tag HEAD -> 0 bytes" "$REPO_CL" 0 "" empty changelog
run_in_dir "changelog at tag HEAD --json" "$REPO_CL" 0 \
  '{"from":"v1.0.0","to":"HEAD","breaking":[],"features":[],"fixes":[]}' \
  json_exact changelog --json

commit_file "$REPO_CL" "f.txt" "feat(api): add v2 endpoint"
H_V2_FEAT="$(git -C "$REPO_CL" rev-parse HEAD)"
commit_file "$REPO_CL" "f.txt" "docs: clarify api"

EXPECTED_ONLY_FEAT="$(cat <<EOF
## Features
- **api:** add v2 endpoint (${H_V2_FEAT:0:7})
EOF
)"
run_in_dir "changelog only Features section (no extra blank lines)" "$NON_GIT_DIR" 0 "$EXPECTED_ONLY_FEAT" exact changelog --repo "$REPO_CL"

# Ambient GIT_* env vars must be ignored by changelog
(
  export GIT_DIR="$REPO_HIST/.git"
  export GIT_WORK_TREE="$REPO_HIST"
  export GIT_INDEX_FILE="$TMP_DIR/bogus_index"
  run_in_dir "changelog CWD ignores ambient GIT_*" "$REPO_CL" 0 "$EXPECTED_ONLY_FEAT" exact changelog
  run_in_dir "changelog --repo ignores ambient GIT_*" "$NON_GIT_DIR" 0 "$EXPECTED_ONLY_FEAT" exact changelog --repo "$REPO_CL"
)

# 6d. Explicit --from and --to ranges, and --to <older-ref> discovering tag reachable from --to
git -C "$REPO_CL" tag -a -m "Release v1.1.0" v1.1.0
commit_file "$REPO_CL" "f.txt" "fix(core): post 1.1.0 fix"
H_POST_110="$(git -C "$REPO_CL" rev-parse HEAD)"

# With --to v1.1.0 and --from omitted, winning tag reachable from v1.1.0 is v1.1.0 itself?
# Wait: git tag --merged v1.1.0 includes v1.1.0! So v1.1.0..v1.1.0 is empty, whereas --to v1.1.0~1 discovers v1.0.0!
run_in_dir "changelog --to v1.1.0~1 discovers v1.0.0" "$REPO_CL" 0 "$EXPECTED_ONLY_FEAT" exact changelog --to v1.1.0~1
run_in_dir "changelog --to v1.1.0~1 --json" "$REPO_CL" 0 \
  ".from == \"v1.0.0\" and .to == \"v1.1.0~1\" and (.features | length) == 1 and .features[0].hash == \"$H_V2_FEAT\"" \
  json_jq changelog --to=v1.1.0~1 --json

# Explicit --from v1.0.0 --to HEAD includes both v1.1.0 feat and post-1.1.0 fix
EXPECTED_RANGE="$(cat <<EOF
## Features
- **api:** add v2 endpoint (${H_V2_FEAT:0:7})

## Bug Fixes
- **core:** post 1.1.0 fix (${H_POST_110:0:7})
EOF
)"
run_in_dir "changelog explicit --from v1.0.0 --to HEAD" "$NON_GIT_DIR" 0 "$EXPECTED_RANGE" exact changelog --repo "$REPO_CL" --from v1.0.0 --to HEAD
run_in_dir "changelog explicit --from=v1.0.0 --to=HEAD --json" "$NON_GIT_DIR" 0 \
  ".from == \"v1.0.0\" and .to == \"HEAD\" and (.breaking | length) == 0 and (.features | length) == 1 and (.fixes | length) == 1" \
  json_jq changelog --json --to=HEAD --repo "$REPO_CL" --from=v1.0.0

# Equal --from and --to -> empty range
run_in_dir "changelog --from HEAD --to HEAD -> 0 bytes" "$REPO_CL" 0 "" empty changelog --from HEAD --to HEAD

# ==============================================================================
# 7. Adversarial edge-case checks
# ==============================================================================
# 7a. Special characters & control chars in commit subject: quotes, backslashes, \t, \b, \f, \x01, Unicode
REPO_ESC="$TMP_DIR/repo_esc"
init_repo "$REPO_ESC"
printf 'feat(scope"\\1): msg with "quotes" \\ slash\t\b\f\001 and café 🚀\n' > "$TMP_DIR/esc_msg.txt"
commit_file_msg_file "$REPO_ESC" "a.txt" "$TMP_DIR/esc_msg.txt"
H_ESC="$(git -C "$REPO_ESC" rev-parse HEAD)"

EXPECTED_ESC_JSON="$(printf '{"from":null,"to":"HEAD","breaking":[],"features":[{"hash":"%s","scope":"scope\\"\\\\1","description":"msg with \\"quotes\\" \\\\ slash\\t\\b\\f\\u0001 and café 🚀"}],"fixes":[]}' "$H_ESC")"
run_in_dir "adversarial: JSON escaping of quotes, backslash, tab, BS, FF, 0x01, UTF-8" "$REPO_ESC" 0 \
  "$EXPECTED_ESC_JSON" json_exact changelog --json

# 7b. Non-UTF-8 commit message decoded lossily without failing
REPO_NON_UTF8="$TMP_DIR/repo_non_utf8"
init_repo "$REPO_NON_UTF8"
printf 'fix(io): handle raw \xff\xfe bytes\n' > "$TMP_DIR/latin1.txt"
git -C "$REPO_NON_UTF8" config i18n.commitEncoding "latin1"
commit_file_msg_file "$REPO_NON_UTF8" "a.txt" "$TMP_DIR/latin1.txt"
H_NONUTF8="$(git -C "$REPO_NON_UTF8" rev-parse HEAD)"
run_in_dir "adversarial: non-UTF-8 commit Markdown succeeds" "$REPO_NON_UTF8" 0 "## Bug Fixes" contains changelog
run_in_dir "adversarial: non-UTF-8 commit --json valid UTF-8 JSON" "$REPO_NON_UTF8" 0 \
  "(.fixes | length) == 1 and .fixes[0].hash == \"$H_NONUTF8\" and .fixes[0].scope == \"io\"" \
  json_jq changelog --json

# 7c. Branch with exact same name as winning SemVer tag does not hijack auto-discovered --from
REPO_AMBIG="$TMP_DIR/repo_ambig"
init_repo "$REPO_AMBIG"
commit_file "$REPO_AMBIG" "a.txt" "feat: initial"
git -C "$REPO_AMBIG" tag -a -m "Release v1.0.0" v1.0.0
commit_file "$REPO_AMBIG" "a.txt" "fix: fix after tag"
H_AFTER_AMBIG="$(git -C "$REPO_AMBIG" rev-parse HEAD)"
# Create a branch named v1.0.0 at HEAD (newer than tag v1.0.0)
git -C "$REPO_AMBIG" branch v1.0.0 HEAD
run_in_dir "adversarial: branch sharing tag name does not hide post-tag commits" "$REPO_AMBIG" 0 \
  "## Bug Fixes
- fix after tag (${H_AFTER_AMBIG:0:7})" exact changelog

# ==============================================================================
# 8. Error cases (0-byte stdout, 'error: ...' stderr, non-zero exit)
# ==============================================================================
# --json=... and duplicate --json across all subcommands
run_in_dir "parse --json=true rejected" "$NON_GIT_DIR" nonzero "" empty parse 1.2.3 --json=true
run_in_dir "parse duplicate --json rejected" "$NON_GIT_DIR" nonzero "" empty parse --json 1.2.3 --json
run_in_dir "bump --json=false rejected" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --json=false
run_in_dir "bump duplicate --json rejected" "$NON_GIT_DIR" nonzero "" empty bump --json patch 1.2.3 --json
run_in_dir "current --json= rejected" "$REPO_HIST" nonzero "" empty current --json=
run_in_dir "current duplicate --json rejected" "$REPO_HIST" nonzero "" empty current --json --json
run_in_dir "next --json=1 rejected" "$REPO_HIST" nonzero "" empty next --json=1
run_in_dir "next duplicate --json rejected" "$REPO_HIST" nonzero "" empty next --json --json
run_in_dir "tag --json=true rejected" "$REPO_HIST" nonzero "" empty tag --json=true
run_in_dir "tag duplicate --json rejected" "$REPO_HIST" nonzero "" empty tag --json --json
run_in_dir "changelog --json=true rejected" "$REPO_CL" nonzero "" empty changelog --json=true
run_in_dir "changelog duplicate --json rejected" "$REPO_CL" nonzero "" empty changelog --json --json

# Invalid inputs with --json must emit 0 bytes stdout (no JSON error objects)
run_in_dir "parse invalid SemVer --json" "$NON_GIT_DIR" nonzero "" empty parse 01.2.3 --json
run_in_dir "bump invalid --pre --json" "$NON_GIT_DIR" nonzero "" empty bump patch 1.2.3 --pre 01 --json
run_in_dir "next invalid --build --json" "$REPO_UNBORN" nonzero "" empty next --build bad_meta --json
run_in_dir "current non-git --json" "$NON_GIT_DIR" nonzero "" empty current --json
run_in_dir "tag --json on unborn HEAD" "$REPO_UNBORN" nonzero "" empty tag --json
REPO_NO_BUMP="$TMP_DIR/repo_no_bump"
init_repo "$REPO_NO_BUMP"
commit_file "$REPO_NO_BUMP" "a.txt" "feat: v1"
git -C "$REPO_NO_BUMP" tag -a -m "Release v1.0.0" v1.0.0
commit_file "$REPO_NO_BUMP" "b.txt" "docs: no bump"
run_in_dir "tag --json on no-bump repo" "$REPO_NO_BUMP" nonzero "" empty tag --repo "$REPO_NO_BUMP" --json

# Create dirty file in REPO_CL after commit so next is bumping, test dirty failure with --json
commit_file "$REPO_CL" "dirty_test.txt" "fix: pending tag"
echo "dirty" > "$REPO_CL/untracked.txt"
run_in_dir "tag --json on dirty tree" "$REPO_CL" nonzero "" empty tag --json
rm "$REPO_CL/untracked.txt"
git -C "$REPO_CL" reset -q --hard HEAD~1
REPO_EXIST_TAG="$TMP_DIR/repo_exist_tag"
init_repo "$REPO_EXIST_TAG"
commit_file "$REPO_EXIST_TAG" "a.txt" "feat: base"
git -C "$REPO_EXIST_TAG" tag v1.0.0
commit_file "$REPO_EXIST_TAG" "b.txt" "feat: next"
# Put unreachable v1.1.0 on a side branch so v1.0.0 is still winning reachable tag and next is 1.1.0
git -C "$REPO_EXIST_TAG" checkout -q -b side HEAD~1
commit_file "$REPO_EXIST_TAG" "s.txt" "fix: side"
git -C "$REPO_EXIST_TAG" tag v1.1.0
git -C "$REPO_EXIST_TAG" checkout -q -
git -C "$REPO_EXIST_TAG" tag rel-1.1.0 HEAD~1
run_in_dir "tag --json existing unreachable tag fails" "$REPO_EXIST_TAG" nonzero "" empty tag --json
run_in_dir "tag --json existing reachable custom tag fails" "$REPO_EXIST_TAG" nonzero "" empty tag --prefix rel- --json

# changelog CLI validation & ref errors
run_in_dir "changelog --help rejected" "$REPO_CL" nonzero "" empty changelog --help
run_in_dir "changelog -h rejected" "$REPO_CL" nonzero "" empty changelog -h
run_in_dir "parse --help rejected" "$NON_GIT_DIR" nonzero "" empty parse --help 1.2.3
run_in_dir "parse -h rejected" "$NON_GIT_DIR" nonzero "" empty parse -h 1.2.3
run_in_dir "changelog extra positional" "$REPO_CL" nonzero "" empty changelog extra
run_in_dir "changelog unknown flag" "$REPO_CL" nonzero "" empty changelog --unknown
run_in_dir "changelog non-git dir" "$NON_GIT_DIR" nonzero "" empty changelog
run_in_dir "changelog missing --repo val" "$REPO_CL" nonzero "" empty changelog --repo
run_in_dir "changelog empty --repo val" "$REPO_CL" nonzero "" empty changelog --repo ""
run_in_dir "changelog empty --repo= val" "$REPO_CL" nonzero "" empty changelog --repo=
run_in_dir "changelog missing --from val" "$REPO_CL" nonzero "" empty changelog --from
run_in_dir "changelog empty --from val" "$REPO_CL" nonzero "" empty changelog --from ""
run_in_dir "changelog empty --from= val" "$REPO_CL" nonzero "" empty changelog --from=
run_in_dir "changelog missing --to val" "$REPO_CL" nonzero "" empty changelog --to
run_in_dir "changelog empty --to val" "$REPO_CL" nonzero "" empty changelog --to ""
run_in_dir "changelog empty --to= val" "$REPO_CL" nonzero "" empty changelog --to=
run_in_dir "changelog duplicate --repo" "$NON_GIT_DIR" nonzero "" empty changelog --repo "$REPO_CL" --repo="$REPO_CL"
run_in_dir "changelog duplicate --from" "$REPO_CL" nonzero "" empty changelog --from v1.0.0 --from=v1.1.0
run_in_dir "changelog duplicate --to" "$REPO_CL" nonzero "" empty changelog --to HEAD --to=HEAD
run_in_dir "changelog --from followed by --json" "$REPO_CL" nonzero "" empty changelog --from --json
run_in_dir "changelog --to followed by --repo" "$REPO_CL" nonzero "" empty changelog --to --repo .
run_in_dir "changelog --from=-bad option injection" "$REPO_CL" nonzero "" empty changelog --from=-bad
run_in_dir "changelog --to=--all option injection" "$REPO_CL" nonzero "" empty changelog --to=--all
run_in_dir "changelog nonexistent --from" "$REPO_CL" nonzero "" empty changelog --from does-not-exist
run_in_dir "changelog nonexistent --to" "$REPO_CL" nonzero "" empty changelog --to does-not-exist
run_in_dir "changelog explicit --to HEAD on unborn repo" "$REPO_UNBORN" nonzero "" empty changelog --to HEAD

# Adversarial: corrupt detached HEAD fails cleanly on changelog
REPO_CORRUPT="$TMP_DIR/repo_corrupt"
init_repo "$REPO_CORRUPT"
commit_file "$REPO_CORRUPT" "a.txt" "feat: c1"
printf '0000000000000000000000000000000000000000\n' > "$REPO_CORRUPT/.git/HEAD"
run_in_dir "adversarial: changelog corrupt HEAD fails" "$NON_GIT_DIR" nonzero "" empty changelog --repo "$REPO_CORRUPT"

echo "[acceptance] wo_006_json_and_changelog: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
