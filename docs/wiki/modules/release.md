---
title: >-
    Module: tools/release.sh
category: modules
tags: [module, release, bash, packaging, testing]
aliases: [tools/release.sh, release script, tests/release_script.rs]
relationships:
  - target: "[[concepts/release-automation]]"
    type: implements
  - target: "[[modules/main]]"
    type: uses
  - target: "[[concepts/structured-json-and-changelog]]"
    type: uses
  - target: "[[concepts/git-tag-creation]]"
    type: uses
  - target: "[[references/wo-007-release-automation]]"
    type: derived_from
sources:
  - "repo:git-semver/tools/release.sh"
  - "repo:git-semver/docs/RELEASE.md"
  - "repo:git-semver/tests/release_script.rs"
  - "repo:git-semver/tests/acceptance/wo_007_release_automation.sh"
  - "repo:git-semver/docs/work-orders/WO-007-release-automation.md"
  - "repo:git-semver/commit/5be64b82e99ea963875a8b63ca85b1ce43466666"
summary: >-
    Self-hosting bash release script tools/release.sh (474 lines), operator guide docs/RELEASE.md, and Rust/acceptance tests (493L + 696L).
provenance:
  extracted: 0.94
  inferred: 0.06
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T21:52:56Z
updated: 2026-12-14T21:52:56Z
---

# Module: `tools/release.sh`

`tools/release.sh` (`474` lines, `0755` bash) implements [[concepts/release-automation]] for [[references/wo-007-release-automation]], orchestrating `git-semver` ([[modules/main]]), Cargo verification/release builds, cross-target discovery, archive packaging, and `SHA256SUMS` generation alongside operator documentation in `docs/RELEASE.md` (`237` lines) and automated tests in `tests/release_script.rs` (`493` lines) and `tests/acceptance/wo_007_release_automation.sh` (`696` lines).

## Key Ideas

### Environment Hygiene & Tool Resolution
- Captures `CALLER_PWD` and `SCRIPT_DIR` at startup, then `unset`s six ambient Git variables (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`) so all `git` and `git-semver` calls target `--repo` exclusively.
- Exports `CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/cargo-target-$(id -u)}"` (preventing shared `/tmp/cargo-target` lock collisions) and honors overrides `CARGO_BIN`, `RUSTC_BIN`, `GIT_SEMVER_BIN`, and `RUSTUP_BIN` (`${RUSTUP_BIN+set}` distinguishes unset from explicit `RUSTUP_BIN=""` for testing the `rustc` sysroot fallback).
- `resolve_fs_path` and `resolve_tool_path` anchor relative paths against `CALLER_PWD`, while `require_tool` validates `jq`, `tar`, `$CARGO_BIN`, `$RUSTC_BIN`, and `sha256sum` (with `shasum -a 256` fallback for macOS).
- When `GIT_SEMVER_BIN` is unset, builds `git-semver` via `"$CARGO_BIN" build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet` into `$CARGO_TARGET_DIR/debug/git-semver`.

### CLI Parsing & Pre-Flight Validation
- `consume_opt` enforces duplicate detection, `--flag <val>` / `--flag=<val>` parsing, space-separated leading-dash rejection on `--pre`, `--build`, `--prefix`, and `--targets` (`reject_leading_dash_space`), and non-empty values everywhere except `--prefix` (`--prefix ""` / `--prefix=` allowed).
- `--targets <csv>` rejects leading/trailing/consecutive commas (`a,,b`, `,a`, `a,`), whitespace-only or whitespace-containing entries, and deduplicates triples via `array_contains` while preserving order.
- Queries `next --repo "$REPO_ROOT" [--pre=...] [--build=...] --json` and `tag --repo "$REPO_ROOT" ... --dry-run --json` via `jq`, failing on `bump == null`, non-empty `RELEASE_TAG` containing `/`, `\`, or `..`, or existing `$OUT_DIR/$RELEASE_TAG`.
- Target discovery reads `rustup target list --installed` (stripping `\r`) or scans `"$("$RUSTC_BIN" --print sysroot)/lib/rustlib"` (filtering out `etc`/`src`, keeping `*-*` directories, and ensuring `HOST_TARGET` is present).

### Staging, Packaging, Checksums & Tagging
- Installs an `EXIT` trap (`cleanup`) on `STAGE_ROOT` (`mktemp -d "${TMPDIR:-/tmp}/git-semver-release.XXXXXX"`), separating `$STAGE_ROOT/stage` (final artifacts) from `$STAGE_ROOT/pack` (unpacked `git-semver-<tag>-<target>/` folders).
- Sets `chmod 0755` on Unix binaries, packs `.tar.gz` via `tar -czf`, and packs `*-windows-*` (`git-semver.exe`) via `zip -qr` (or falls back to `.tar.gz` with a `notice:` on `stderr` when `zip` is missing).
- Generates `SHA256SUMS` inside `STAGE_DIR` using `LC_ALL=C sort` over non-`SHA256SUMS` files so `(cd "$FINAL_OUT_DIR" && sha256sum -c SHA256SUMS)` succeeds.
- Invokes `"$GIT_SEMVER_BIN" "${TAG_BASE_ARGS[@]}" >/dev/null` only after `fmt`/`clippy`/`test` and staging succeed, then moves `$STAGE_DIR` to `$FINAL_OUT_DIR` (falling back to `mkdir -p` + `cp -R` when `TMPDIR` and `OUT_DIR` span filesystems).

### Integration & Acceptance Verification (`tests/release_script.rs`, `wo_007_release_automation.sh`)
- `tests/release_script.rs` (`493` lines) uses `TempDir` (process-unique RAII cleanup) and `env!("CARGO_BIN_EXE_git-semver")` in two layers:
  - `StubEnv` (mock `stub-cargo` logging invocations and `stub-rustup`): validates `--help`/`-h`, argument rejection matrix, `--dry-run` zero-side-effects, no-bump (`chore:`) and orphan-branch tag collision failures, `--allow-dirty`, `clippy`/`test`/`build` rollback safety, `GIT_DIR` ambient isolation + `RUSTUP_BIN=""` sysroot fallback + `--pre`/`--build`/`--prefix=`/`--lightweight`, uninstalled `--targets` / unsafe `--prefix` rejection, and `x86_64-pc-windows-gnu` `.zip` central-directory inspection.
  - `end_to_end_real_host_cargo_build`: runs real `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release` on an isolated temporary `git-semver` crate, verifies `SHA256SUMS`, extracts the `.tar.gz`, checks `RELEASE_NOTES.md`, and executes the packaged binary.
- `tests/acceptance/wo_007_release_automation.sh` (`696` lines) independently tests all acceptance scenarios in isolated `mktemp -d` repositories.

## Open Questions
- None currently open; `tools/release.sh` (`474` lines) and `tests/release_script.rs` (`493` lines) both sit strictly beneath the `500`-line boundary. ^[inferred]

## Related
- [[concepts/release-automation]] — self-hosting architecture, target matrix, and CI/factory workflow
- [[modules/main]] — `git-semver` binary invoked by `tools/release.sh` (`next`, `tag`, `changelog`)
- [[concepts/structured-json-and-changelog]] — JSON schemas parsed via `jq` and `changelog` Markdown formatting
- [[concepts/git-tag-creation]] — pre-flight guardrails and `--dry-run` behavior leveraged in Step 2 & Step 7
- [[references/wo-007-release-automation]] — Work Order `WO-007` specification and merge record

## Sources
- `tools/release.sh` (commit `5be64b82e99ea963875a8b63ca85b1ce43466666`)
- `docs/RELEASE.md` (commit `5be64b82e99ea963875a8b63ca85b1ce43466666`)
- `tests/release_script.rs` (commit `5be64b82e99ea963875a8b63ca85b1ce43466666`)
- `tests/acceptance/wo_007_release_automation.sh` (commit `5be64b82e99ea963875a8b63ca85b1ce43466666`)
- `docs/work-orders/WO-007-release-automation.md`
