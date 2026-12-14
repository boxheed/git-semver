#!/usr/bin/env bash
set -euo pipefail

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

# Create an isolated temporary Git repository for execution
TMP_GIT_REPO="$TMP_DIR/repo"
mkdir -p "$TMP_GIT_REPO"
git -C "$TMP_GIT_REPO" init -q

PASS_COUNT=0
FAIL_COUNT=0

run_case() {
  local name="$1"
  local expected_exit="$2"   # "0" or "nonzero"
  local expected_stdout="$3" # exact string when exact_mode=exact, or substring when exact_mode=contains
  local exact_mode="$4"      # exact | contains | empty
  shift 4

  local out_file="$TMP_DIR/stdout.txt"
  local err_file="$TMP_DIR/stderr.txt"
  local rc=0

  (
    cd "$TMP_GIT_REPO"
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
    case "$exact_mode" in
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
        if [[ -n "$actual_out" ]]; then
          ok=0
          reason="expected empty stdout, got '$actual_out'"
        fi
        ;;
      *)
        echo "Internal error: unknown mode $exact_mode" >&2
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
    echo "  args: $*" >&2
    echo "  stdout: $(cat "$out_file")" >&2
    echo "  stderr: $(cat "$err_file")" >&2
  fi
}

# 1. Help flags
for flag in --help -h; do
  run_case "help ($flag) mentions parse" 0 "parse" contains "$flag"
  run_case "help ($flag) mentions bump" 0 "bump" contains "$flag"
done

# 2. Version flags
for flag in --version -V; do
  run_case "version ($flag)" 0 "git-semver 0.1.0" exact "$flag"
done

# 3. Valid parse cases
run_case "parse 0.0.0" 0 "0.0.0" exact parse "0.0.0"
run_case "parse 1.2.3" 0 "1.2.3" exact parse "1.2.3"
run_case "parse v1.2.3" 0 "1.2.3" exact parse "v1.2.3"
run_case "parse v1.2.3-alpha.1+build.001" 0 "1.2.3-alpha.1+build.001" exact parse "v1.2.3-alpha.1+build.001"
run_case "parse 1.0.0-01a" 0 "1.0.0-01a" exact parse "1.0.0-01a"
run_case "parse 1.0.0-0-1" 0 "1.0.0-0-1" exact parse "1.0.0-0-1"
run_case "parse 1.0.0-0" 0 "1.0.0-0" exact parse "1.0.0-0"
run_case "parse 1.0.0+001" 0 "1.0.0+001" exact parse "1.0.0+001"
run_case "parse u64::MAX core and numeric pre" 0 "18446744073709551615.18446744073709551615.18446744073709551615-18446744073709551615" exact parse "18446744073709551615.18446744073709551615.18446744073709551615-18446744073709551615"
run_case "parse hyphens in pre and build" 0 "1.0.0-alpha-1.beta+exp-1.007" exact parse "1.0.0-alpha-1.beta+exp-1.007"

# 4. Invalid parse cases
invalid_versions=(
  "01.2.3"
  "1.02.3"
  "1.2.03"
  "v01.2.3"
  "1.0.0-01"
  "1.0.0-alpha.01"
  "1.2"
  "1"
  "1.2.3.4"
  "V1.2.3"
  "vv1.2.3"
  "v"
  " 1.2.3"
  "1.2.3 "
  "1.0.0-"
  "1.0.0+"
  "1.0.0-+build"
  "1.0.0-alpha+"
  "1.0.0-a..b"
  "1.0.0-.a"
  "1.0.0-a."
  "1.0.0+a..b"
  "1.0.0+.a"
  "1.0.0+a."
  "1.0.0-alpha_1"
  "1.0.0+build\$1"
  "1.0.0+a+b"
  "+1.2.3"
  "-1.2.3"
  "1.+2.3"
  "1.2.-3"
  "18446744073709551616.0.0"
  "0.18446744073709551616.0"
  "0.0.18446744073709551616"
  "1.0.0-18446744073709551616"
  ""
)

for bad in "${invalid_versions[@]}"; do
  run_case "parse invalid '$bad'" nonzero "" empty parse "$bad"
done

# 5. Valid bump cases
run_case "bump patch 1.2.3" 0 "1.2.4" exact bump patch "1.2.3"
run_case "bump minor 1.2.3" 0 "1.3.0" exact bump minor "1.2.3"
run_case "bump major 1.2.3" 0 "2.0.0" exact bump major "1.2.3"
run_case "bump patch v0.1.0+build.5" 0 "0.1.1" exact bump patch "v0.1.0+build.5"
run_case "bump minor v1.2.3+build.9" 0 "1.3.0" exact bump minor "v1.2.3+build.9"
run_case "bump major v1.2.3+build.9" 0 "2.0.0" exact bump major "v1.2.3+build.9"

# Pre-release graduation vs increment
run_case "bump patch 1.2.3-alpha.1+b1" 0 "1.2.3" exact bump patch "1.2.3-alpha.1+b1"
run_case "bump patch 1.2.0-rc.1" 0 "1.2.0" exact bump patch "1.2.0-rc.1"
run_case "bump patch 1.0.0-0" 0 "1.0.0" exact bump patch "1.0.0-0"
run_case "bump minor 1.2.0-alpha.1" 0 "1.2.0" exact bump minor "1.2.0-alpha.1"
run_case "bump minor 1.2.3-alpha.1" 0 "1.3.0" exact bump minor "1.2.3-alpha.1"
run_case "bump minor 0.0.0-rc.1+build" 0 "0.0.0" exact bump minor "0.0.0-rc.1+build"
run_case "bump major 2.0.0-rc.1" 0 "2.0.0" exact bump major "2.0.0-rc.1"
run_case "bump major 1.2.3-alpha.1" 0 "2.0.0" exact bump major "1.2.3-alpha.1"
run_case "bump major 1.0.1-alpha.1" 0 "2.0.0" exact bump major "1.0.1-alpha.1"
run_case "bump major 1.1.0-alpha.1" 0 "2.0.0" exact bump major "1.1.0-alpha.1"
run_case "bump major 0.0.0-alpha.1" 0 "0.0.0" exact bump major "0.0.0-alpha.1"

# Adversarial: graduating u64::MAX pre-release must NOT overflow
run_case "bump patch graduate u64::MAX" 0 "1.2.18446744073709551615" exact bump patch "1.2.18446744073709551615-alpha.1"
run_case "bump minor graduate u64::MAX" 0 "1.18446744073709551615.0" exact bump minor "1.18446744073709551615.0-alpha.1"
run_case "bump major graduate u64::MAX" 0 "18446744073709551615.0.0" exact bump major "18446744073709551615.0.0-alpha.1"

# 6. Invalid bump cases (type, version, overflow)
run_case "bump invalid type premajor" nonzero "" empty bump premajor "1.2.3"
run_case "bump invalid type PATCH" nonzero "" empty bump PATCH "1.2.3"
run_case "bump invalid type empty" nonzero "" empty bump "" "1.2.3"
run_case "bump invalid version 01.2.3" nonzero "" empty bump patch "01.2.3"
run_case "bump invalid version empty" nonzero "" empty bump patch ""
run_case "bump major overflow" nonzero "" empty bump major "18446744073709551615.0.0"
run_case "bump minor overflow" nonzero "" empty bump minor "1.18446744073709551615.0"
run_case "bump patch overflow" nonzero "" empty bump patch "1.2.18446744073709551615"
run_case "bump major pre overflow" nonzero "" empty bump major "18446744073709551615.0.1-pre"
run_case "bump minor pre overflow" nonzero "" empty bump minor "1.18446744073709551615.1-pre"

# 7. CLI argument validation errors
run_case "no args" nonzero "" empty
run_case "unknown subcommand" nonzero "" empty unknown
run_case "parse missing arg" nonzero "" empty parse
run_case "bump missing all args" nonzero "" empty bump
run_case "bump missing version arg" nonzero "" empty bump patch
run_case "parse extra arg" nonzero "" empty parse "1.2.3" "4.5.6"
run_case "bump extra arg" nonzero "" empty bump patch "1.2.3" extra
run_case "unexpected flag --unknown" nonzero "" empty --unknown
run_case "unexpected flag -v lowercase" nonzero "" empty -v
run_case "parse unexpected flag --json" nonzero "" empty parse --json "1.2.3"
run_case "bump unexpected flag --format=json" nonzero "" empty bump patch "1.2.3" --format=json
run_case "help with extra arg" nonzero "" empty --help extra
run_case "version with extra arg" nonzero "" empty --version extra

# 8. Also verify running outside a git repository works cleanly
OUTSIDE_DIR="$TMP_DIR/non-git"
mkdir -p "$OUTSIDE_DIR"
out_non_git="$(cd "$OUTSIDE_DIR" && "$BIN" parse v1.2.3)"
if [[ "$out_non_git" != "1.2.3" ]]; then
  echo "FAIL [non-git dir]: expected '1.2.3', got '$out_non_git'" >&2
  FAIL_COUNT=$((FAIL_COUNT + 1))
else
  PASS_COUNT=$((PASS_COUNT + 1))
fi

echo "[acceptance] wo_001_semver_core_cli: $PASS_COUNT passed, $FAIL_COUNT failed"
if [[ "$FAIL_COUNT" -ne 0 ]]; then
  exit 1
fi
