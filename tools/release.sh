#!/usr/bin/env bash
set -euo pipefail

CALLER_PWD="$(pwd)"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Isolate all Git and git-semver invocations from ambient environment overrides.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR \
  GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/cargo-target-$(id -u)}"
CARGO_BIN="${CARGO_BIN:-cargo}"
RUSTC_BIN="${RUSTC_BIN:-rustc}"
GIT_SEMVER_BIN="${GIT_SEMVER_BIN:-}"

# Distinguish unset RUSTUP_BIN from explicitly empty RUSTUP_BIN="" (sysroot fallback).
if [[ "${RUSTUP_BIN+set}" != "set" ]]; then
  if command -v rustup >/dev/null 2>&1; then
    RUSTUP_BIN="rustup"
  else
    RUSTUP_BIN=""
  fi
fi

CANONICAL_TARGETS=(
  "x86_64-unknown-linux-gnu"
  "x86_64-unknown-linux-musl"
  "aarch64-unknown-linux-gnu"
  "aarch64-unknown-linux-musl"
  "x86_64-apple-darwin"
  "aarch64-apple-darwin"
  "x86_64-pc-windows-gnu"
  "x86_64-pc-windows-msvc"
)

STAGE_ROOT=""
cleanup() {
  if [[ -n "$STAGE_ROOT" && -d "$STAGE_ROOT" ]]; then
    rm -rf "$STAGE_ROOT"
  fi
}
trap cleanup EXIT

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Usage: tools/release.sh [OPTIONS]

Self-hosting release builder, verifier, and multi-OS packager for git-semver.

Options:
  --repo <path>        Git repository root containing Cargo.toml (default: script parent)
  --out-dir <path>     Base output directory for staged artifacts (default: <repo>/dist)
  --pre <id>           Pre-release identifier forwarded to git-semver next/tag
  --build <meta>       Build metadata forwarded to git-semver next/tag
  --prefix <str>       Tag prefix forwarded to git-semver tag (default: v; "" allowed)
  --lightweight        Create a lightweight tag instead of an annotated tag
  --allow-dirty        Allow releasing from a working tree with uncommitted changes
  --allow-local-tag    Allow local tag creation outside CI (CI=true)
  --dry-run            Plan release, print target matrix and changelog preview, and exit
  --targets <csv>      Comma-separated Rust target triples to build (must be installed)
  -h, --help           Print help information

Environment Overrides:
  CI                   Set to true in CI to allow non-dry-run tagging without --allow-local-tag
  GIT_SEMVER_BIN       Path to pre-built git-semver binary (built from repo if unset)
  CARGO_BIN            Cargo executable (default: cargo)
  RUSTC_BIN            Rustc executable (default: rustc)
  RUSTUP_BIN           Rustup executable (default: rustup if on PATH; "" forces sysroot)
  CARGO_TARGET_DIR     Cargo target directory (default: /tmp/cargo-target-$(id -u))
EOF
}

resolve_fs_path() {
  local p="$1"
  if [[ "$p" == /* ]]; then
    printf '%s\n' "$p"
  else
    printf '%s/%s\n' "$CALLER_PWD" "$p"
  fi
}

resolve_tool_path() {
  local t="$1"
  if [[ -n "$t" && "$t" == */* && "$t" != /* ]]; then
    printf '%s/%s\n' "$CALLER_PWD" "$t"
  else
    printf '%s\n' "$t"
  fi
}

require_tool() {
  local tool="$1"
  local label="$2"
  if ! command -v "$tool" >/dev/null 2>&1; then
    die "required tool '$label' ('$tool') not found"
  fi
}

array_contains() {
  local needle="$1"
  shift
  local item
  for item in "$@"; do
    if [[ "$item" == "$needle" ]]; then
      return 0
    fi
  done
  return 1
}

REPO_ARG=""
OUT_DIR_ARG=""
PRE_VAL=""
BUILD_VAL=""
PREFIX_VAL=""
LIGHTWEIGHT=false
ALLOW_DIRTY=false
ALLOW_LOCAL_TAG=false
DRY_RUN=false
TARGETS_RAW=""

seen_repo=false
seen_out_dir=false
seen_pre=false
seen_build=false
seen_prefix=false
seen_lightweight=false
seen_allow_dirty=false
seen_allow_local_tag=false
seen_dry_run=false
seen_targets=false

OPT_VAL=""
OPT_SHIFT=0
consume_opt() {
  local flag="$1" allow_empty="$2" reject_dash="$3" seen="$4" cur="$5" has_next="$6" next_val="${7:-}"
  $seen && die "duplicate '$flag' flag"
  if [[ "$cur" == "$flag"=* ]]; then
    OPT_VAL="${cur#"$flag"=}"
    OPT_SHIFT=1
  else
    [[ "$has_next" == "true" ]] || die "missing value for '$flag'"
    [[ "$reject_dash" == "true" && "$next_val" == -* ]] && die "missing value for '$flag'"
    OPT_VAL="$next_val"
    OPT_SHIFT=2
  fi
  [[ "$allow_empty" == "true" || -n "$OPT_VAL" ]] || die "value for '$flag' must not be empty"
}

while (( $# > 0 )); do
  has_next=false; (( $# >= 2 )) && has_next=true
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --repo|--repo=*)
      consume_opt "--repo" "false" "false" "$seen_repo" "$1" "$has_next" "${2:-}"
      seen_repo=true; REPO_ARG="$OPT_VAL"; shift "$OPT_SHIFT"
      ;;
    --out-dir|--out-dir=*)
      consume_opt "--out-dir" "false" "false" "$seen_out_dir" "$1" "$has_next" "${2:-}"
      seen_out_dir=true; OUT_DIR_ARG="$OPT_VAL"; shift "$OPT_SHIFT"
      ;;
    --pre|--pre=*)
      consume_opt "--pre" "false" "true" "$seen_pre" "$1" "$has_next" "${2:-}"
      seen_pre=true; PRE_VAL="$OPT_VAL"; shift "$OPT_SHIFT"
      ;;
    --build|--build=*)
      consume_opt "--build" "false" "true" "$seen_build" "$1" "$has_next" "${2:-}"
      seen_build=true; BUILD_VAL="$OPT_VAL"; shift "$OPT_SHIFT"
      ;;
    --prefix|--prefix=*)
      consume_opt "--prefix" "true" "true" "$seen_prefix" "$1" "$has_next" "${2:-}"
      seen_prefix=true; PREFIX_VAL="$OPT_VAL"; shift "$OPT_SHIFT"
      ;;
    --targets|--targets=*)
      consume_opt "--targets" "false" "true" "$seen_targets" "$1" "$has_next" "${2:-}"
      seen_targets=true; TARGETS_RAW="$OPT_VAL"; shift "$OPT_SHIFT"
      ;;
    --lightweight)
      $seen_lightweight && die "duplicate '--lightweight' flag"
      seen_lightweight=true; LIGHTWEIGHT=true; shift
      ;;
    --allow-dirty)
      $seen_allow_dirty && die "duplicate '--allow-dirty' flag"
      seen_allow_dirty=true; ALLOW_DIRTY=true; shift
      ;;
    --allow-local-tag)
      $seen_allow_local_tag && die "duplicate '--allow-local-tag' flag"
      seen_allow_local_tag=true; ALLOW_LOCAL_TAG=true; shift
      ;;
    --dry-run)
      $seen_dry_run && die "duplicate '--dry-run' flag"
      seen_dry_run=true; DRY_RUN=true; shift
      ;;
    -*)
      die "unexpected flag '$1'"
      ;;
    *)
      die "unexpected argument '$1'"
      ;;
  esac
done

REQUESTED_TARGETS=()
if $seen_targets; then
  [[ "$TARGETS_RAW" != ,* && "$TARGETS_RAW" != *, && "$TARGETS_RAW" != *,,* ]] \
    || die "value for '--targets' must not contain empty entries"
  IFS=',' read -r -a raw_target_parts <<<"$TARGETS_RAW"
  for part in "${raw_target_parts[@]}"; do
    [[ -n "${part//[[:space:]]/}" ]] || die "value for '--targets' must not contain empty entries"
    [[ "$part" != *[[:space:]]* ]] || die "invalid target triple '$part' in '--targets'"
    if (( ${#REQUESTED_TARGETS[@]} == 0 )) || ! array_contains "$part" "${REQUESTED_TARGETS[@]}"; then
      REQUESTED_TARGETS+=("$part")
    fi
  done
fi

if ! $DRY_RUN && ! $ALLOW_LOCAL_TAG && [[ "${CI:-}" != "true" ]]; then
  die "refusing to create a local release tag outside CI (CI=true); releases are published via merges to 'main' in GitHub Actions. Pass --dry-run to preview or --allow-local-tag to explicitly create a local tag."
fi

if $seen_repo; then
  REPO_ROOT="$(resolve_fs_path "$REPO_ARG")"
else
  REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
fi
[[ -d "$REPO_ROOT" ]] || die "repository path does not exist or is not a directory: $REPO_ROOT"
[[ -f "$REPO_ROOT/Cargo.toml" ]] || die "Cargo.toml not found in repository: $REPO_ROOT"
REPO_ROOT="$(cd "$REPO_ROOT" && pwd)"

if $seen_out_dir; then
  OUT_DIR="$(resolve_fs_path "$OUT_DIR_ARG")"
else
  OUT_DIR="$REPO_ROOT/dist"
fi

CARGO_BIN="$(resolve_tool_path "$CARGO_BIN")"
RUSTC_BIN="$(resolve_tool_path "$RUSTC_BIN")"
RUSTUP_BIN="$(resolve_tool_path "$RUSTUP_BIN")"
GIT_SEMVER_BIN="$(resolve_tool_path "$GIT_SEMVER_BIN")"

require_tool "jq" "jq"
require_tool "tar" "tar"
require_tool "$CARGO_BIN" "cargo"
require_tool "$RUSTC_BIN" "rustc"

if command -v sha256sum >/dev/null 2>&1; then
  SHA256_CMD=("sha256sum")
elif command -v shasum >/dev/null 2>&1; then
  SHA256_CMD=("shasum" "-a" "256")
else
  die "required SHA-256 tool not found (need sha256sum or shasum)"
fi

if [[ -z "$GIT_SEMVER_BIN" ]]; then
  "$CARGO_BIN" build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet
  GIT_SEMVER_BIN="$CARGO_TARGET_DIR/debug/git-semver"
fi
if [[ ! -x "$GIT_SEMVER_BIN" ]] && ! command -v "$GIT_SEMVER_BIN" >/dev/null 2>&1; then
  die "git-semver binary is not executable: $GIT_SEMVER_BIN"
fi

# Step 2: Pre-flight version & tag validation (read-only)
NEXT_ARGS=("next" "--repo" "$REPO_ROOT" "--json")
TAG_BASE_ARGS=("tag" "--repo" "$REPO_ROOT" "--json")

if $seen_pre; then
  NEXT_ARGS+=("--pre=$PRE_VAL")
  TAG_BASE_ARGS+=("--pre=$PRE_VAL")
fi
if $seen_build; then
  NEXT_ARGS+=("--build=$BUILD_VAL")
  TAG_BASE_ARGS+=("--build=$BUILD_VAL")
fi
if $seen_prefix; then
  TAG_BASE_ARGS+=("--prefix=$PREFIX_VAL")
fi
if $LIGHTWEIGHT; then
  TAG_BASE_ARGS+=("--lightweight")
fi
if $ALLOW_DIRTY; then
  TAG_BASE_ARGS+=("--allow-dirty")
fi

next_json="$("$GIT_SEMVER_BIN" "${NEXT_ARGS[@]}")"
CURRENT_VERSION="$(printf '%s\n' "$next_json" | jq -r '.current')"
BUMP_TYPE="$(printf '%s\n' "$next_json" | jq -r '.bump // empty')"

if [[ -z "$BUMP_TYPE" ]]; then
  die "no SemVer bump required (current version is $CURRENT_VERSION)"
fi

tag_dry_json="$("$GIT_SEMVER_BIN" "${TAG_BASE_ARGS[@]}" --dry-run)"
RELEASE_TAG="$(printf '%s\n' "$tag_dry_json" | jq -r '.tag')"
TAG_VERSION="$(printf '%s\n' "$tag_dry_json" | jq -r '.version')"
TAG_KIND="$(printf '%s\n' "$tag_dry_json" | jq -r '.kind')"

if [[ -z "$RELEASE_TAG" || "$RELEASE_TAG" == *"/"* || "$RELEASE_TAG" == *"\\"* || "$RELEASE_TAG" == *".."* ]]; then
  die "computed tag '$RELEASE_TAG' contains unsafe path characters ('/', '\\', or '..')"
fi

FINAL_OUT_DIR="$OUT_DIR/$RELEASE_TAG"
if [[ -e "$FINAL_OUT_DIR" ]]; then
  die "release directory already exists: $FINAL_OUT_DIR"
fi

# Target discovery
rustc_vv="$("$RUSTC_BIN" -vV)"
HOST_TARGET="$(awk '/^host:[[:space:]]+/ && !found { print $2; found=1 }' <<< "$rustc_vv")"
HOST_TARGET="${HOST_TARGET%$'\r'}"
[[ -n "$HOST_TARGET" ]] || die "failed to detect host target triple from '$RUSTC_BIN -vV'"

INSTALLED_TARGETS=()
if [[ -n "$RUSTUP_BIN" ]] && command -v "$RUSTUP_BIN" >/dev/null 2>&1; then
  while IFS= read -r line; do
    line="${line%$'\r'}"
    if [[ -n "$line" ]]; then
      INSTALLED_TARGETS+=("$line")
    fi
  done < <("$RUSTUP_BIN" target list --installed)
else
  sysroot="$("$RUSTC_BIN" --print sysroot)"
  rustlib_dir="$sysroot/lib/rustlib"
  if [[ -d "$rustlib_dir" ]]; then
    for entry in "$rustlib_dir"/*; do
      [[ -d "$entry" ]] || continue
      name="$(basename "$entry")"
      case "$name" in
        etc|src) continue ;;
      esac
      if [[ "$name" == *-* ]]; then
        INSTALLED_TARGETS+=("$name")
      fi
    done
  fi
fi

if (( ${#INSTALLED_TARGETS[@]} == 0 )) || ! array_contains "$HOST_TARGET" "${INSTALLED_TARGETS[@]}"; then
  INSTALLED_TARGETS+=("$HOST_TARGET")
fi

BUILD_TARGETS=()
SKIP_TARGETS=()
if $seen_targets; then
  for target in "${REQUESTED_TARGETS[@]}"; do
    if ! array_contains "$target" "${INSTALLED_TARGETS[@]}"; then
      die "requested target '$target' is not installed"
    fi
    BUILD_TARGETS+=("$target")
  done
else
  if ! array_contains "$HOST_TARGET" "${CANONICAL_TARGETS[@]}"; then
    BUILD_TARGETS+=("$HOST_TARGET")
  fi
  for target in "${CANONICAL_TARGETS[@]}"; do
    if array_contains "$target" "${INSTALLED_TARGETS[@]}"; then
      BUILD_TARGETS+=("$target")
    else
      SKIP_TARGETS+=("$target")
    fi
  done
fi

# Step 3: Generate deterministic release notes before tagging
changelog_body="$("$GIT_SEMVER_BIN" changelog --repo "$REPO_ROOT")"
if [[ -n "$changelog_body" ]]; then
  RELEASE_NOTES="# Release ${RELEASE_TAG}"$'\n\n'"${changelog_body}"
else
  RELEASE_NOTES="# Release ${RELEASE_TAG}"
fi

# Step 4: --dry-run short-circuit
if $DRY_RUN; then
  printf 'Release plan (dry-run)\n'
  printf 'Tag: %s\n' "$RELEASE_TAG"
  printf 'Version: %s (from %s, bump: %s)\n' "$TAG_VERSION" "$CURRENT_VERSION" "$BUMP_TYPE"
  printf 'Tag kind: %s\n' "$TAG_KIND"
  printf 'Output directory: %s\n' "$FINAL_OUT_DIR"
  if (( ${#BUILD_TARGETS[@]} > 0 )); then
    for target in "${BUILD_TARGETS[@]}"; do
      printf 'PLAN %s\n' "$target"
    done
  fi
  if (( ${#SKIP_TARGETS[@]} > 0 )); then
    for target in "${SKIP_TARGETS[@]}"; do
      printf 'SKIP %s (not installed)\n' "$target"
    done
  fi
  printf '\nRelease notes preview:\n%s\n' "$RELEASE_NOTES"
  exit 0
fi

# Step 5: Verification gate
(cd "$REPO_ROOT" && "$CARGO_BIN" fmt --check)
(cd "$REPO_ROOT" && "$CARGO_BIN" clippy --all-targets -- -D warnings)
(cd "$REPO_ROOT" && "$CARGO_BIN" test)

# Step 6: Build & package in isolated staging directory
STAGE_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/git-semver-release.XXXXXX")"
STAGE_DIR="$STAGE_ROOT/stage"
PACK_ROOT="$STAGE_ROOT/pack"
mkdir -p "$STAGE_DIR" "$PACK_ROOT"

printf '%s\n' "$RELEASE_NOTES" >"$STAGE_DIR/RELEASE_NOTES.md"

for target in "${BUILD_TARGETS[@]}"; do
  (cd "$REPO_ROOT" && "$CARGO_BIN" build --release --target "$target")
  if [[ "$target" == *-windows-* ]]; then
    bin_name="git-semver.exe"
  else
    bin_name="git-semver"
  fi
  built_bin="$CARGO_TARGET_DIR/$target/release/$bin_name"
  [[ -f "$built_bin" ]] || die "expected built binary not found: $built_bin"

  pkg_name="git-semver-${RELEASE_TAG}-${target}"
  pkg_dir="$PACK_ROOT/$pkg_name"
  mkdir -p "$pkg_dir"
  cp "$built_bin" "$pkg_dir/$bin_name"
  if [[ "$target" != *-windows-* ]]; then
    chmod 0755 "$pkg_dir/$bin_name"
  fi
  cp "$STAGE_DIR/RELEASE_NOTES.md" "$pkg_dir/RELEASE_NOTES.md"

  if [[ "$target" == *-windows-* ]]; then
    if command -v zip >/dev/null 2>&1; then
      (cd "$PACK_ROOT" && zip -qr "$STAGE_DIR/${pkg_name}.zip" "$pkg_name")
    else
      printf 'notice: zip unavailable; falling back to .tar.gz for %s\n' "$target" >&2
      tar -czf "$STAGE_DIR/${pkg_name}.tar.gz" -C "$PACK_ROOT" "$pkg_name"
    fi
  else
    tar -czf "$STAGE_DIR/${pkg_name}.tar.gz" -C "$PACK_ROOT" "$pkg_name"
  fi
done

(
  cd "$STAGE_DIR"
  files=()
  while IFS= read -r fname; do
    if [[ -n "$fname" ]]; then
      files+=("$fname")
    fi
  done < <(
    for entry in *; do
      if [[ -f "$entry" && "$entry" != "SHA256SUMS" ]]; then
        printf '%s\n' "$entry"
      fi
    done | LC_ALL=C sort
  )
  (( ${#files[@]} > 0 )) || die "no release artifacts found to checksum"
  "${SHA256_CMD[@]}" "${files[@]}" >SHA256SUMS
)

# Step 7: Create local Git tag only after verification and staging succeed
"$GIT_SEMVER_BIN" "${TAG_BASE_ARGS[@]}" >/dev/null

# Step 8: Finalize release output & report
mkdir -p "$OUT_DIR"
if ! mv "$STAGE_DIR" "$FINAL_OUT_DIR" 2>/dev/null; then
  mkdir -p "$FINAL_OUT_DIR"
  cp -R "$STAGE_DIR"/. "$FINAL_OUT_DIR"/
fi

printf 'Release prepared locally\n'
printf 'Tag: %s\n' "$RELEASE_TAG"
printf 'Version: %s\n' "$TAG_VERSION"
printf 'Tag kind: %s\n' "$TAG_KIND"
printf 'Artifacts: %s\n' "$FINAL_OUT_DIR"
if (( ${#BUILD_TARGETS[@]} > 0 )); then
  for target in "${BUILD_TARGETS[@]}"; do
    printf 'BUILT %s\n' "$target"
  done
fi
if (( ${#SKIP_TARGETS[@]} > 0 )); then
  for target in "${SKIP_TARGETS[@]}"; do
    printf 'SKIP %s (not installed)\n' "$target"
  done
fi
printf 'Next step (manual): inspect artifacts, then push the branch/tag with `git push` (or run `pull-outbox.sh` in factory mode).\n'
