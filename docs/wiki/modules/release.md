---
title: >-
    Module: tools/release.sh & workflows/release.yml
category: modules
tags: [module, release, bash, ci, github-actions, packaging, testing]
aliases: [tools/release.sh, workflows/release.yml, release script, tests/release_script.rs, tests/github_workflow.rs]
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
  - target: "[[references/wo-008-github-main-release-action]]"
    type: derived_from
  - target: "[[references/wo-009-docs-readme-license-install]]"
    type: related_to
sources:
  - "repo:git-semver/tools/release.sh"
  - "repo:git-semver/workflows/release.yml"
  - "repo:git-semver/docs/RELEASE.md"
  - "repo:git-semver/README.md"
  - "repo:git-semver/LICENSE"
  - "repo:git-semver/tests/release_script.rs"
  - "repo:git-semver/tests/github_workflow.rs"
  - "repo:git-semver/tests/docs_and_readme.rs"
  - "repo:git-semver/tests/acceptance/wo_007_release_automation.sh"
  - "repo:git-semver/tests/acceptance/wo_008_github_main_release_action.sh"
  - "repo:git-semver/tests/acceptance/wo_009_docs_readme_license_install.sh"
  - "repo:git-semver/docs/work-orders/WO-007-release-automation.md"
  - "repo:git-semver/commit/5be64b82e99ea963875a8b63ca85b1ce43466666"
  - "repo:git-semver/docs/work-orders/WO-008-github-main-release-action.md"
  - "repo:git-semver/commit/763a93b75043c1051fbef707e5bba142f09243ed"
  - "repo:git-semver/docs/work-orders/WO-009-docs-readme-license-install.md"
  - "repo:git-semver/commit/43792bf3d8113390b3774807988016d29d266685"
summary: >-
    Self-hosting release script tools/release.sh (486 lines), workflows/release.yml (321 lines), docs/RELEASE.md (133 lines), README.md (103 lines), Apache-2.0 LICENSE, and tests.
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
updated: 2026-12-15T08:42:45Z
---

# Module: `tools/release.sh` & `workflows/release.yml`

`tools/release.sh` (`486` lines, `0755` bash) and `workflows/release.yml` (`321` lines) implement [[concepts/release-automation]] across [[references/wo-007-release-automation]] and [[references/wo-008-github-main-release-action]], orchestrating `git-semver` ([[modules/main]]), Cargo verification/release builds, cross-target discovery, archive packaging, `SHA256SUMS` generation, and GitHub Release publishing alongside operator documentation in `docs/RELEASE.md` (`133` lines) and automated tests in `tests/release_script.rs` (`489` lines), `tests/github_workflow.rs` (`319` lines), `tests/acceptance/wo_007_release_automation.sh` (`696` lines), and `tests/acceptance/wo_008_github_main_release_action.sh` (`622` lines).

## Key Ideas

### Environment Hygiene & Tool Resolution
- Captures `CALLER_PWD` and `SCRIPT_DIR` at startup, then `unset`s six ambient Git variables (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`) so all `git` and `git-semver` calls target `--repo` exclusively.
- Exports `CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/cargo-target-$(id -u)}"` (preventing shared `/tmp/cargo-target` lock collisions) and honors overrides `CARGO_BIN`, `RUSTC_BIN`, `GIT_SEMVER_BIN`, and `RUSTUP_BIN` (`${RUSTUP_BIN+set}` distinguishes unset from explicit `RUSTUP_BIN=""` for testing the `rustc` sysroot fallback).
- `resolve_fs_path` and `resolve_tool_path` anchor relative paths against `CALLER_PWD`, while `require_tool` validates `jq`, `tar`, `$CARGO_BIN`, `$RUSTC_BIN`, and `sha256sum` (with `shasum -a 256` fallback for macOS).
- When `GIT_SEMVER_BIN` is unset, builds `git-semver` via `"$CARGO_BIN" build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet` into `$CARGO_TARGET_DIR/debug/git-semver`.

### CLI Parsing, Local Guardrail & Pre-Flight Validation
- `consume_opt` enforces duplicate detection, `--flag <val>` / `--flag=<val>` parsing, space-separated leading-dash rejection on `--pre`, `--build`, `--prefix`, and `--targets` (`reject_leading_dash_space`), and non-empty values everywhere except `--prefix` (`--prefix ""` / `--prefix=` allowed).
- `WO-008` adds `--allow-local-tag` (documented in `-h`/`--help`, rejecting duplicates with `error: duplicate '--allow-local-tag' flag`) and evaluates `! $DRY_RUN && ! $ALLOW_LOCAL_TAG && [[ "${CI:-}" != "true" ]]` immediately after target parsing—failing non-zero with `error:` and zero Cargo/Git/disk side effects unless `--dry-run`, `--allow-local-tag`, or `CI=true` is active.
- `--targets <csv>` rejects leading/trailing/consecutive commas (`a,,b`, `,a`, `a,`), whitespace-only or whitespace-containing entries, and deduplicates triples via `array_contains` while preserving order.
- Queries `next --repo "$REPO_ROOT" [--pre=...] [--build=...] --json` and `tag --repo "$REPO_ROOT" ... --dry-run --json` via `jq`, failing on `bump == null`, non-empty `RELEASE_TAG` containing `/`, `\`, or `..`, or existing `$OUT_DIR/$RELEASE_TAG`.
- Target discovery reads `rustup target list --installed` (stripping `\r`) or scans `"$("$RUSTC_BIN" --print sysroot)/lib/rustlib"` (filtering out `etc`/`src`, keeping `*-*` directories, and ensuring `HOST_TARGET` is present).

### Staging, Packaging, Checksums & Tagging
- Installs an `EXIT` trap (`cleanup`) on `STAGE_ROOT` (`mktemp -d "${TMPDIR:-/tmp}/git-semver-release.XXXXXX"`), separating `$STAGE_ROOT/stage` (final artifacts) from `$STAGE_ROOT/pack` (unpacked `git-semver-<tag>-<target>/` folders).
- Sets `chmod 0755` on Unix binaries, packs `.tar.gz` via `tar -czf`, and packs `*-windows-*` (`git-semver.exe`) via `zip -qr` (or falls back to `.tar.gz` with a `notice:` on `stderr` when `zip` is missing).
- Generates `SHA256SUMS` inside `STAGE_DIR` using `LC_ALL=C sort` over non-`SHA256SUMS` files so `(cd "$FINAL_OUT_DIR" && sha256sum -c SHA256SUMS)` succeeds.
- Invokes `"$GIT_SEMVER_BIN" "${TAG_BASE_ARGS[@]}" >/dev/null` only after `fmt`/`clippy`/`test` and staging succeed, then moves `$STAGE_DIR` to `$FINAL_OUT_DIR` (falling back to `mkdir -p` + `cp -R` when `TMPDIR` and `OUT_DIR` span filesystems).

### GitHub Actions Main-Branch Workflow (`workflows/release.yml`)
- **Triggers & safety controls:** Triggers on `push.branches: [main]` and `workflow_dispatch` (`pre`, `build`, `prefix` default `'v'`, `dry_run` default `false`), uses `permissions: contents: write` and `concurrency: { group: release-main, cancel-in-progress: false }`, and passes all `inputs.*`, `needs.*`, `matrix.*`, and `runner.temp` references through `env:` blocks instead of inline `${{ ... }}` interpolation in `run:` scripts.
- **`plan-and-tag` (`ubuntu-latest`):** Uses `actions/checkout@v4` (`fetch-depth: 0`, `fetch-tags: true`), `dtolnay/rust-toolchain@stable` (`components: rustfmt, clippy`), and `cargo build --release --locked` with `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`. Queries `git-semver next --json`; exits `0` cleanly with `should_release=false` when `bump == null`; otherwise configures `github-actions[bot]`, runs `tools/release.sh --dry-run` (cross-checking `Tag:`/`Version:` against `.next` and setting `prerelease=true` when `VERSION%%+*` contains `-`), executes `tools/release.sh` (`CI=true`) and `git push origin "refs/tags/${TAG}"` when `dry_run != true`, and uploads `dist/<tag>/RELEASE_NOTES.md` as `release-notes`.
- **`build-matrix` & `publish-release`:** `build-matrix` builds 6 targets (`x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl` + `musl-tools`, `aarch64-unknown-linux-gnu` on `ubuntu-24.04-arm`, `x86_64-apple-darwin` & `aarch64-apple-darwin` on `macos-latest`, `x86_64-pc-windows-msvc` on `windows-latest` using PowerShell `Compress-Archive`) at `github.sha` and uploads `dist-${{ matrix.target }}`. `publish-release` downloads all `dist-*` and `release-notes` artifacts, writes `LC_ALL=C`-sorted `SHA256SUMS` over release archives only, runs `sha256sum -c SHA256SUMS`, and idempotently invokes `gh release view`/`edit`/`upload --clobber`/`create`.

### Integration, Documentation & Acceptance Verification (`tests/release_script.rs`, `tests/github_workflow.rs`, `tests/docs_and_readme.rs`, `wo_007`–`wo_009`)
- `tests/release_script.rs` (`489` lines) strips ambient `CI` (`cmd.env_remove("CI")`) in `run_release()` by default so tests stay deterministic inside GitHub Actions (`CI=true`), uses `TempDir` and `env!("CARGO_BIN_EXE_git-semver")`, exercises the local guardrail (`local_guardrail_blocks_unflagged_release_and_allows_ci_or_flag` via `StubEnv::run_local` and `CI=true`), and retains all `WO-007` `StubEnv` + `end_to_end_real_host_cargo_build` coverage.
- `tests/github_workflow.rs` (`319` lines, `std`-only) validates `< 500`-line bounds, no tab indentation, `bash -n tools/release.sh`, workflow triggers/permissions/concurrency, zero `${{` inside `run:` blocks, all three job contracts, and `docs/RELEASE.md` activation coverage.
- `tests/docs_and_readme.rs` (`179` lines, `std`-only) and `tests/acceptance/wo_009_docs_readme_license_install.sh` (`410` lines) verify `README.md` (`103` lines) and verbatim Apache-2.0 `LICENSE` (`202` lines) remain under `500` lines, enforce the absence of `install.sh` and `| sh`/`| bash` pipes, validate direct archive + matching-line `SHA256SUMS` verification (`grep "  ${ARCHIVE}$" SHA256SUMS | sha256sum -c -` / `shasum -a 256 -c -`, Windows `.zip`/`Get-FileHash`), `cargo` build instructions, CLI subcommand examples, `.github/workflows/release.yml` + `tools/release.sh --dry-run`/`--allow-local-tag` release documentation linking `docs/RELEASE.md`, and empty `[dependencies]` in `Cargo.toml`.
- `tests/acceptance/wo_007_release_automation.sh` (`696` lines, unsetting ambient `CI` and passing `--allow-local-tag` on non-dry-run cases) and `tests/acceptance/wo_008_github_main_release_action.sh` (`622` lines) independently test all acceptance scenarios in isolated `mktemp -d` repositories.

## Open Questions
- None currently open; `tools/release.sh` (`486` lines), `workflows/release.yml` (`321` lines), `tests/release_script.rs` (`489` lines), and `tests/github_workflow.rs` (`319` lines) all sit strictly beneath the `500`-line boundary. ^[inferred]

## Related
- [[concepts/release-automation]] — self-hosting architecture, target matrix, and CI/factory workflow
- [[modules/main]] — `git-semver` binary invoked by `tools/release.sh` (`next`, `tag`, `changelog`)
- [[concepts/structured-json-and-changelog]] — JSON schemas parsed via `jq` and `changelog` Markdown formatting
- [[concepts/git-tag-creation]] — pre-flight guardrails and `--dry-run` behavior leveraged in Step 2 & Step 7
- [[references/wo-007-release-automation]] — Work Order `WO-007` specification and merge record
- [[references/wo-008-github-main-release-action]] — Work Order `WO-008` specification and merge record
- [[references/wo-009-docs-readme-license-install]] — Work Order `WO-009` adding `README.md`, Apache-2.0 `LICENSE`, and `tests/docs_and_readme.rs`

## Sources
- `tools/release.sh` (commits `5be64b82e99ea963875a8b63ca85b1ce43466666`, `763a93b75043c1051fbef707e5bba142f09243ed`)
- `workflows/release.yml` (commit `763a93b75043c1051fbef707e5bba142f09243ed`)
- `.github/workflows/release.yml`
- `docs/RELEASE.md` (commits `5be64b82e99ea963875a8b63ca85b1ce43466666`, `763a93b75043c1051fbef707e5bba142f09243ed`)
- `README.md` (commit `43792bf3d8113390b3774807988016d29d266685`)
- `LICENSE` (commit `43792bf3d8113390b3774807988016d29d266685`)
- `tests/release_script.rs` (commits `5be64b82e99ea963875a8b63ca85b1ce43466666`, `763a93b75043c1051fbef707e5bba142f09243ed`)
- `tests/github_workflow.rs` (commit `763a93b75043c1051fbef707e5bba142f09243ed`)
- `tests/docs_and_readme.rs` (commit `43792bf3d8113390b3774807988016d29d266685`)
- `tests/acceptance/wo_007_release_automation.sh` (commits `5be64b82e99ea963875a8b63ca85b1ce43466666`, `763a93b75043c1051fbef707e5bba142f09243ed`)
- `tests/acceptance/wo_008_github_main_release_action.sh` (commit `763a93b75043c1051fbef707e5bba142f09243ed`)
- `tests/acceptance/wo_009_docs_readme_license_install.sh` (commit `43792bf3d8113390b3774807988016d29d266685`)
- `docs/work-orders/WO-007-release-automation.md`
- `docs/work-orders/WO-008-github-main-release-action.md`
- `docs/work-orders/WO-009-docs-readme-license-install.md`
