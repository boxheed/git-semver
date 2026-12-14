---
title: >-
    Self-Hosting Release Automation & Multi-OS Packaging
category: concepts
tags: [release, packaging, multi-os, ci, cli]
aliases: [release automation, release pipeline, multi-os packaging]
relationships:
  - target: "[[references/wo-007-release-automation]]"
    type: derived_from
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
summary: >-
    Rollback-safe self-hosting release orchestration in tools/release.sh using git-semver itself, an 8-target multi-OS matrix, and CI workflow templates.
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

# Self-Hosting Release Automation & Multi-OS Packaging

`git-semver` automates its own local releases through `tools/release.sh` ([[modules/release]]) and `docs/RELEASE.md` for [[references/wo-007-release-automation]], consuming `git-semver next --json`, `git-semver tag --dry-run --json`, `git-semver changelog`, and `git-semver tag --json` as the single source of truth without mutating `Cargo.toml` or adding crate dependencies.

## Key Ideas

### Self-Hosting & Rollback-Safe Execution Order
`tools/release.sh` executes eight sequential stages designed so failures before Step 7 create zero Git tags and zero `<out-dir>/<tag>/` artifacts:
1. **Argument, Tool & Binary Resolution:** Validates flags in any order, checks required tools (`jq`, `tar`, `cargo`, `rustc`, `sha256sum`/`shasum`), and resolves `GIT_SEMVER_BIN` (building from `<repo>/Cargo.toml` into per-UID `CARGO_TARGET_DIR` when unset).
2. **Read-Only Pre-Flight (`next` + `tag --dry-run`):** Queries `git-semver next --json` (aborting if `bump` is `null`) and `git-semver tag --dry-run --json` (reusing dirty-tree, ref-format, existing-tag, and committer-identity checks from [[concepts/git-tag-creation]]), rejects tags containing `/`, `\`, or `..` to keep staging paths flat, fails if `<out-dir>/<tag>` already exists, and resolves `BUILD_TARGETS` vs. `SKIP_TARGETS`.
3. **Pre-Tag Release Notes Generation:** Runs `git-semver changelog` *before* tagging so the range captures `<previous-winning-tag>..HEAD` (or start of history when untagged), formatting `RELEASE_NOTES.md` as `# Release <tag>\n\n<changelog>` (or `# Release <tag>` when empty).
4. **`--dry-run` Short-Circuit:** Prints tag, version, bump type, tag kind, `<out-dir>/<tag>`, `PLAN`/`SKIP` target rows, and release notes preview to `stdout`, then exits `0` before running Cargo checks or touching disk.
5. **Verification Gate:** Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` inside `<repo>` using per-UID `CARGO_TARGET_DIR`.
6. **Isolated Staging & Packaging (`mktemp -d`):** Writes `RELEASE_NOTES.md`, builds each target with `cargo build --release --target <triple>`, packages `git-semver-<tag>-<target>/` containing the binary + `RELEASE_NOTES.md` (`.tar.gz` on Unix; `.zip` on `*-windows-*` with `.tar.gz` fallback when `zip` is absent), and writes `LC_ALL=C`-sorted relative checksums into `SHA256SUMS`.
7. **Local Tag Creation:** Runs `git-semver tag --json` only after verification and staging succeed; if tagging fails, the `EXIT` trap removes the temporary staging directory.
8. **Finalize Output:** Moves staged artifacts into `<out-dir>/<tag>/` (falling back to `mkdir -p` + `cp -R` across filesystems) and prints a summary reminding the operator to push manually.

### Multi-OS 8-Target Matrix & Discovery
- **Canonical matrix (`8` triples):**
  - Linux: `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl` (`.tar.gz`).
  - macOS: `x86_64-apple-darwin`, `aarch64-apple-darwin` (`.tar.gz`).
  - Windows: `x86_64-pc-windows-gnu`, `x86_64-pc-windows-msvc` (`.zip` with `git-semver.exe`, or `.tar.gz` fallback if `zip` is unavailable).
- **Installed target discovery:** Reads `rustup target list --installed` when `RUSTUP_BIN` is set and executable, or inspects `"$("$RUSTC_BIN" --print sysroot)/lib/rustlib"` (excluding `etc`/`src` and always including `HOST_TARGET` from `rustc -vV`).
- **Default vs. explicit `--targets`:** Without `--targets`, builds `HOST_TARGET` (even if non-canonical) plus all installed canonical targets and prints `SKIP <target> (not installed)` for the rest; with `--targets <csv>`, every requested target must be installed or pre-flight fails immediately.

### Factory Boundaries & CI Release Integration
- Because `scripts/` and `.github/` are protected paths during `/factory-build`, the executable release script lives at `tools/release.sh` and `.gitignore` ignores `dist/`, while `docs/RELEASE.md` provides a copy-ready `.github/workflows/release.yml` template triggered on `v*` tag pushes.
- The CI template separates `verify` (`ubuntu-latest`), `build` (8-target matrix using `musl-tools`, `gcc-aarch64-linux-gnu`, `cross`, macOS, and Windows runners, running `git-semver changelog --to "$TAG"`), and `publish` (combining `RELEASE_NOTES.md`, `LC_ALL=C` `SHA256SUMS`, and `softprops/action-gh-release@v2`).
- In the factory lifecycle (`run-wo.sh` -> `ship-wo.sh` -> `pull-outbox.sh`), Work Orders land on `main` untagged; a human operator inspects `tools/release.sh --dry-run`, runs `tools/release.sh`, verifies `SHA256SUMS`, and manually executes `git push origin <tag>` to trigger CI publishing.

### Design Trade-offs
- Staging in `mktemp -d` outside `<repo>` and tagging *before* moving into `<out-dir>/<tag>/` prevents staging output from dirtying the working tree during `git-semver tag`, even when `--out-dir` targets a repo without `dist/` in `.gitignore`. ^[inferred]
- Running `git-semver changelog` prior to creating the new tag avoids computing `<prev-tag>..<new-tag>` manually, because `HEAD` still points at the unreleased range above the previous winning tag. ^[inferred]

## Open Questions
- Whether future releases will promote `docs/RELEASE.md`'s workflow template into `.github/workflows/release.yml` outside `/factory-build` or add opt-in tag signing. ^[inferred]

## Related
- [[modules/release]] — `tools/release.sh` implementation details and `tests/release_script.rs` test harness
- [[concepts/cli-architecture]] — zero-dependency `< 500`-line file rules and three-layer verification
- [[concepts/structured-json-and-changelog]] — `next --json`, `tag --json`, and `changelog` schemas and Markdown format
- [[concepts/git-tag-creation]] — five pre-flight safety guardrails and `--dry-run` parity
- [[concepts/git-tag-discovery]] — winning tag selection underlying `next` and `changelog`
- [[concepts/conventional-commits]] — commit bump aggregation driving `next` and `RELEASE_NOTES.md`
- [[concepts/semver-2-0-0-core]] — canonical SemVer formatting and `--pre`/`--build` semantics
- [[references/wo-007-release-automation]] — Work Order `WO-007` specification and merge summary

## Sources
- `docs/work-orders/WO-007-release-automation.md`
- `tools/release.sh` (commit `5be64b82e99ea963875a8b63ca85b1ce43466666`)
- `docs/RELEASE.md` (commit `5be64b82e99ea963875a8b63ca85b1ce43466666`)
- `.gitignore`
- `tests/release_script.rs`
- `tests/acceptance/wo_007_release_automation.sh`
