---
title: >-
    Self-Hosting Release Automation & Multi-OS Packaging
category: concepts
tags: [release, packaging, multi-os, ci, cli]
aliases: [release automation, release pipeline, multi-os packaging]
relationships:
  - target: "[[references/wo-007-release-automation]]"
    type: derived_from
  - target: "[[references/wo-008-github-main-release-action]]"
    type: derived_from
  - target: "[[references/wo-009-docs-readme-license-install]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: uses
  - target: "[[concepts/structured-json-and-changelog]]"
    type: uses
  - target: "[[concepts/git-tag-creation]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[concepts/conventional-commits]]"
    type: uses
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[modules/release]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-007-release-automation.md"
  - "repo:git-semver/commit/5be64b82e99ea963875a8b63ca85b1ce43466666"
  - "repo:git-semver/docs/work-orders/WO-008-github-main-release-action.md"
  - "repo:git-semver/commit/763a93b75043c1051fbef707e5bba142f09243ed"
  - "repo:git-semver/docs/work-orders/WO-009-docs-readme-license-install.md"
  - "repo:git-semver/commit/43792bf3d8113390b3774807988016d29d266685"
summary: >-
    Unified self-hosting release pipeline in tools/release.sh and workflows/release.yml, combining local tag guardrails, main-branch CI releases, and verified direct archive installation docs.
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

# Self-Hosting Release Automation & Multi-OS Packaging

`git-semver` automates its own local and CI releases through a unified self-hosting pipeline (`tools/release.sh` invoked by `workflows/release.yml`, documented in `docs/RELEASE.md`) across [[references/wo-007-release-automation]] and [[references/wo-008-github-main-release-action]], consuming `git-semver next --json`, `git-semver tag --dry-run --json`, `git-semver changelog`, and `git-semver tag --json` as the single source of truth without mutating `Cargo.toml` or adding crate dependencies.

## Key Ideas

### Self-Hosting & Rollback-Safe Execution Order
`tools/release.sh` executes eight sequential stages designed so failures before Step 7 create zero Git tags and zero `<out-dir>/<tag>/` artifacts:
1. **Argument, Guardrail, Tool & Binary Resolution:** Validates flags in any order, enforces the local tag guardrail (when `--dry-run` is false, `--allow-local-tag` is false, and `CI != "true"`, exits non-zero immediately with an `error:` diagnostic before running Cargo, touching `dist/`, or tagging), checks required tools (`jq`, `tar`, `cargo`, `rustc`, `sha256sum`/`shasum`), and resolves `GIT_SEMVER_BIN` (building from `<repo>/Cargo.toml` into per-UID `CARGO_TARGET_DIR` when unset).
2. **Read-Only Pre-Flight (`next` + `tag --dry-run`):** Queries `git-semver next --json` (aborting if `bump` is `null`) and `git-semver tag --dry-run --json` (reusing dirty-tree, ref-format, existing-tag, and committer-identity checks from [[concepts/git-tag-creation]]), rejects tags containing `/`, `\`, or `..` to keep staging paths flat, fails if `<out-dir>/<tag>` already exists, and resolves `BUILD_TARGETS` vs. `SKIP_TARGETS`.
3. **Pre-Tag Release Notes Generation:** Runs `git-semver changelog` *before* tagging so the range captures `<previous-winning-tag>..HEAD` (or start of history when untagged), formatting `RELEASE_NOTES.md` as `# Release <tag>\n\n<changelog>` (or `# Release <tag>` when empty).
4. **`--dry-run` Short-Circuit:** Allowed locally without `--allow-local-tag` or `CI=true`; prints tag, version, bump type, tag kind, `<out-dir>/<tag>`, `PLAN`/`SKIP` target rows, and release notes preview to `stdout`, then exits `0` before running Cargo checks or touching disk.
5. **Verification Gate:** Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` inside `<repo>` using per-UID `CARGO_TARGET_DIR`.
6. **Isolated Staging & Packaging (`mktemp -d`):** Writes `RELEASE_NOTES.md`, builds each target with `cargo build --release --target <triple>`, packages `git-semver-<tag>-<target>/` containing the binary + `RELEASE_NOTES.md` (`.tar.gz` on Unix; `.zip` on `*-windows-*` with `.tar.gz` fallback when `zip` is absent), and writes `LC_ALL=C`-sorted relative checksums into `SHA256SUMS`.
7. **Local Tag Creation:** Runs `git-semver tag --json` only after verification and staging succeed; if tagging fails, the `EXIT` trap removes the temporary staging directory.
8. **Finalize Output:** Moves staged artifacts into `<out-dir>/<tag>/` (falling back to `mkdir -p` + `cp -R` across filesystems) and prints a summary reminding the operator to inspect artifacts and push manually when running locally.

### Multi-OS Target Matrices (8-Target Local vs. 6-Target CI)
- **Canonical local matrix (`8` triples in `tools/release.sh`):**
  - Linux: `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl` (`.tar.gz`).
  - macOS: `x86_64-apple-darwin`, `aarch64-apple-darwin` (`.tar.gz`).
  - Windows: `x86_64-pc-windows-gnu`, `x86_64-pc-windows-msvc` (`.zip` with `git-semver.exe`, or `.tar.gz` fallback if `zip` is unavailable).
- **Installed target discovery (`tools/release.sh`):** Reads `rustup target list --installed` when `RUSTUP_BIN` is set and executable, or inspects `"$("$RUSTC_BIN" --print sysroot)/lib/rustlib"` (excluding `etc`/`src` and always including `HOST_TARGET` from `rustc -vV`).
- **Default vs. explicit `--targets`:** Without `--targets`, builds `HOST_TARGET` (even if non-canonical) plus all installed canonical targets and prints `SKIP <target> (not installed)` for the rest; with `--targets <csv>`, every requested target must be installed or pre-flight fails immediately.
- **GitHub Actions native/supported matrix (`6` triples in `workflows/release.yml`):** `x86_64-unknown-linux-gnu` (`ubuntu-latest`), `x86_64-unknown-linux-musl` (`ubuntu-latest` + `musl-tools`), `aarch64-unknown-linux-gnu` (`ubuntu-24.04-arm`), `x86_64-apple-darwin` (`macos-latest`), `aarch64-apple-darwin` (`macos-latest`), and `x86_64-pc-windows-msvc` (`windows-latest`).

### Factory Boundaries & Main-Branch GitHub Actions Workflow (`workflows/release.yml`)
- Because `scripts/` and `.github/` are protected paths during `/factory-build`, the executable release script lives at `tools/release.sh` and the canonical GitHub Actions workflow is authored at `workflows/release.yml` (verified by `tests/github_workflow.rs`), with `.gitignore` ignoring `dist/`. After landing via `ship-wo.sh` / `pull-outbox.sh`, the human operator copies `workflows/release.yml` to `.github/workflows/release.yml` on `main`.
- **Triggers, permissions, concurrency & injection hygiene:** `workflows/release.yml` (`name: Release`) triggers on `push` to `main` (including feature/`develop` merges) and `workflow_dispatch` (`pre`, `build`, `prefix` default `'v'`, `dry_run` default `false`), omits `push.tags` to prevent tag-push trigger loops, scopes `permissions` to `contents: write`, serializes runs with `concurrency: { group: release-main, cancel-in-progress: false }`, and passes all dynamic/input values via `env:` instead of `${{ ... }}` interpolation inside `run:` blocks.
- **Three-job CI pipeline:**
  1. `plan-and-tag` (`ubuntu-latest`): checks out full history and tags (`fetch-depth: 0`, `fetch-tags: true`), builds release `git-semver` in per-UID `CARGO_TARGET_DIR`, checks `git-semver next --json` (cleanly outputting `should_release=false` when `bump == null`), configures `github-actions[bot]`, runs `tools/release.sh --dry-run` and (when `dry_run != true`) `tools/release.sh` with `CI=true`, pushes `refs/tags/<tag>`, and uploads `dist/<tag>/RELEASE_NOTES.md` as artifact `release-notes`.
  2. `build-matrix`: gated on `should_release == 'true' && inputs.dry_run != true`, checks out `github.sha`, builds each of the 6 CI targets with `cargo build --release --locked --target`, packages the binary + `RELEASE_NOTES.md`, and uploads `dist-${{ matrix.target }}`.
  3. `publish-release` (`ubuntu-latest`): downloads all `dist-*` archives and `release-notes`, writes an `LC_ALL=C`-sorted `SHA256SUMS` over only `git-semver-*.tar.gz` and `git-semver-*.zip`, verifies `sha256sum -c SHA256SUMS`, and idempotently runs `gh release view`/`create`/`edit`/`upload --clobber` (setting `--prerelease` automatically when the SemVer version without `+build` contains `-`).
- In the factory lifecycle (`run-wo.sh` -> `ship-wo.sh` -> `pull-outbox.sh`), Work Orders land on `main` untagged; pushing `main` triggers the CI release automatically, while local operators run `tools/release.sh --dry-run` to preview or `--allow-local-tag` if an explicit local tag is desired. As of [[references/wo-009-docs-readme-license-install]], `.github/workflows/release.yml` is present on `main` alongside `workflows/release.yml` (verified by `tests/acceptance/wo_009_docs_readme_license_install.sh`).

### End-User Installation & Documentation (`README.md` & `LICENSE`)
- [[references/wo-009-docs-readme-license-install]] documents end-user release consumption in `README.md` (`103` lines) alongside verbatim Apache License, Version 2.0 `LICENSE` (`202` lines), without introducing an `install.sh` script or `curl | sh` shell pipes.
- **Direct archive + matching-line `SHA256SUMS` verification:** `README.md` instructs Linux/macOS users to download `git-semver-<tag>-<target>.tar.gz` and `SHA256SUMS` from `https://github.com/<owner>/git-semver/releases/download/<tag>/...`, verify only the downloaded archive line (`grep "  ${ARCHIVE}$" SHA256SUMS | sha256sum -c -` on Linux; `shasum -a 256 -c -` on macOS), extract `git-semver`, and install to `~/.local/bin/git-semver` or `/usr/local/bin/git-semver`, with a concise Windows `.zip`/`Get-FileHash`/`git-semver.exe` note linking to `docs/RELEASE.md` for the full target matrix.
- **Source builds & release summary:** Documents `cargo build --release --locked` / `cargo install --path .` (highlighting empty `[dependencies]` in `Cargo.toml`), all six CLI subcommands, and the `develop` -> `main` `.github/workflows/release.yml` / `tools/release.sh` flow, enforced by `tests/docs_and_readme.rs` (`179` lines) and `tests/acceptance/wo_009_docs_readme_license_install.sh` (`410` lines).

### Design Trade-offs
- Staging in `mktemp -d` outside `<repo>` and tagging *before* moving into `<out-dir>/<tag>/` prevents staging output from dirtying the working tree during `git-semver tag`, even when `--out-dir` targets a repo without `dist/` in `.gitignore`. ^[inferred]
- Running `git-semver changelog` prior to creating the new tag avoids computing `<prev-tag>..<new-tag>` manually, because `HEAD` still points at the unreleased range above the previous winning tag. ^[inferred]
- Requiring `--allow-local-tag` (or `CI=true`) for non-dry-run execution in `tools/release.sh` eliminates accidental local tag collisions with main-branch CI releases while keeping CI and local execution on one shared script. ^[inferred]

## History
- Prior to `WO-008` (`2026-12-14`, superseded by `workflows/release.yml` and `tools/release.sh --allow-local-tag`): `docs/RELEASE.md` carried a copy-ready `.github/workflows/release.yml` template triggered on `v*` tag pushes with inline `verify`/`build`/`publish` steps (`softprops/action-gh-release@v2`, `git-semver changelog --to "$TAG"`, and an 8-target CI matrix), and `tools/release.sh` allowed unflagged local tag creation without `--allow-local-tag` or `CI=true`.

## Open Questions
- Whether `workflows/release.yml` will be copied or moved into `.github/workflows/release.yml` (keeping or retiring the `workflows/release.yml` check in `tests/github_workflow.rs`) and whether opt-in tag signing will be added later. ^[inferred]

## Related
- [[modules/release]] — `tools/release.sh` implementation details and `tests/release_script.rs` test harness
- [[concepts/cli-architecture]] — zero-dependency `< 500`-line file rules and three-layer verification
- [[concepts/structured-json-and-changelog]] — `next --json`, `tag --json`, and `changelog` schemas and Markdown format
- [[concepts/git-tag-creation]] — five pre-flight safety guardrails and `--dry-run` parity
- [[concepts/git-tag-discovery]] — winning tag selection underlying `next` and `changelog`
- [[concepts/conventional-commits]] — commit bump aggregation driving `next` and `RELEASE_NOTES.md`
- [[concepts/semver-2-0-0-core]] — canonical SemVer formatting and `--pre`/`--build` semantics
- [[references/wo-007-release-automation]] — Work Order `WO-007` specification and merge summary
- [[references/wo-008-github-main-release-action]] — Work Order `WO-008` unifying `tools/release.sh` and `workflows/release.yml`
- [[references/wo-009-docs-readme-license-install]] — Work Order `WO-009` adding `README.md` (direct archive + `SHA256SUMS` install), Apache-2.0 `LICENSE`, and `tests/docs_and_readme.rs`

## Sources
- `docs/work-orders/WO-007-release-automation.md`
- `docs/work-orders/WO-008-github-main-release-action.md`
- `docs/work-orders/WO-009-docs-readme-license-install.md`
- `tools/release.sh` (commits `5be64b82e99ea963875a8b63ca85b1ce43466666`, `763a93b75043c1051fbef707e5bba142f09243ed`)
- `workflows/release.yml` (commit `763a93b75043c1051fbef707e5bba142f09243ed`)
- `.github/workflows/release.yml`
- `docs/RELEASE.md` (commits `5be64b82e99ea963875a8b63ca85b1ce43466666`, `763a93b75043c1051fbef707e5bba142f09243ed`)
- `README.md` (commit `43792bf3d8113390b3774807988016d29d266685`)
- `LICENSE` (commit `43792bf3d8113390b3774807988016d29d266685`)
- `.gitignore`
- `tests/release_script.rs`
- `tests/github_workflow.rs`
- `tests/docs_and_readme.rs`
- `tests/acceptance/wo_007_release_automation.sh`
- `tests/acceptance/wo_008_github_main_release_action.sh`
- `tests/acceptance/wo_009_docs_readme_license_install.sh`
