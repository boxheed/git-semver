---
title: >-
    WO-009: README, Apache-2.0 License & Direct Archive Installation Docs
category: references
tags: [work-order, wo-009, readme, license, install, docs]
aliases: [WO-009]
relationships:
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/release-automation]]"
    type: related_to
  - target: "[[modules/release]]"
    type: related_to
  - target: "[[references/wo-008-github-main-release-action]]"
    type: derived_from
sources:
  - "repo:git-semver/docs/work-orders/WO-009-docs-readme-license-install.md"
  - "repo:git-semver/commit/43792bf3d8113390b3774807988016d29d266685"
summary: >-
    Work Order WO-009 and merge commit 43792bf adding README.md (direct archive + SHA256SUMS install, CLI usage, releases), verbatim Apache-2.0 LICENSE, and docs tests.
provenance:
  extracted: 0.97
  inferred: 0.03
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-15
tier: supporting
valid_from: 2026-12-15
created: 2026-12-15T08:42:45Z
updated: 2026-12-15T08:42:45Z
---

# WO-009: README, Apache-2.0 License & Direct Archive Installation Docs

Work Order `WO-009` (`feat/wo-009-docs-readme-license-install`, building on [[references/wo-001-semver-core-cli]] through [[references/wo-008-github-main-release-action]] and `ADR-001`) added end-user repository documentation (`README.md`), the verbatim Apache License, Version 2.0 (`LICENSE`), and deterministic `std`-only verification suites (`tests/docs_and_readme.rs` and `tests/acceptance/wo_009_docs_readme_license_install.sh`) without adding crate dependencies, an `install.sh` script, or changes to `src/`, `Cargo.toml`, `Cargo.lock`, or `tools/release.sh`.

## Key Ideas

### Merged Implementation (`43792bf`)
- Merged to `main` in commit `43792bf3d8113390b3774807988016d29d266685` (`2026-12-15T08:41:13Z`, verified commit `2f7bc22`), adding `4` files (`+894` lines) with zero deletions and zero modifications to `src/`, `Cargo.toml`, `Cargo.lock`, `tools/release.sh`, or protected paths:
  - `README.md` (`103` lines, strictly `< 500` lines) — documents `git-semver` overview (`std`-only, `stdout`/`stderr` contract), direct release archive installation (`https://github.com/<owner>/git-semver/releases/download/<tag>/...` with matching-line `grep "  ${ARCHIVE}$" SHA256SUMS | sha256sum -c -` on Linux, `shasum -a 256 -c -` on macOS, extraction into `~/.local/bin/git-semver` or `/usr/local/bin/git-semver`, and a one-line Windows `.zip`/`Get-FileHash`/`git-semver.exe` note linking to `docs/RELEASE.md`), `cargo build --release --locked` / `cargo install --path .` source builds noting empty `[dependencies]` in `Cargo.toml`, runnable CLI usage examples across all six subcommands (`parse`, `bump`, `current`, `next`, `tag`, `changelog`, plus `--json`, `--pre`, `--build`, `--prefix`, `--lightweight`, `--allow-dirty`, `--dry-run`, `-h`/`--help`, and `-V`/`--version`), release automation summary (`develop` -> `main`, `.github/workflows/release.yml`, `tools/release.sh --dry-run` / `--allow-local-tag`, linking `docs/RELEASE.md`), and Apache-2.0 license notice.
  - `LICENSE` (`202` lines, strictly `< 500` lines) — verbatim standard Apache License, Version 2.0 (January 2004, `http://www.apache.org/licenses/`), including Sections 1–9, `END OF TERMS AND CONDITIONS`, and the standard appendix boilerplate.
  - `tests/docs_and_readme.rs` (`179` lines, strictly `< 500` lines, Rust `std`-only) — verifies `README.md`, `LICENSE`, `tests/docs_and_readme.rs`, and `docs/RELEASE.md` exist and remain under `500` lines, `install.sh` does not exist at the repository root, `LICENSE` contains all verbatim Apache-2.0 sections and appendix markers, `README.md` documents direct archive + `SHA256SUMS` verification, `cargo` source builds, all six CLI subcommands/flags, release workflow, and Apache-2.0 notice while excluding `install.sh` and `| sh`/`| bash` pipes, and `Cargo.toml` keeps `[dependencies]`, `[dev-dependencies]`, and `[build-dependencies]` strictly empty.
  - `tests/acceptance/wo_009_docs_readme_license_install.sh` (`410` lines) — isolated `mktemp -d` black-box acceptance suite verifying file existence, `< 500`-line limits, absence of `install.sh`, empty `Cargo.toml` `[dependencies]`, `std`-only test code, verbatim `LICENSE`, `README.md` content and unsafe-install exclusions, existence of all referenced repository paths (including `.github/workflows/release.yml`, which is now present on `main` after `WO-008`), simulated matching-line `SHA256SUMS` verification with single-byte tamper rejection and `PATH` execution, all six CLI subcommands plus invalid-input stream separation, `cargo test --test docs_and_readme`, `cargo fmt --check`, and `cargo clippy`.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (10s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (`1` attempt, `Factory-Timestamp: 2026-12-15T08:39:16Z`).

### Explicit Non-Goals & Security/Size Constraints
- **No `install.sh` or `curl | sh` pipes:** Rejected a custom installer script in favor of explicit, inspectable `curl -fsSLO` archive + `SHA256SUMS` matching-line verification commands directly in `README.md`.
- **Zero dependencies & `< 500`-line limit:** Kept `[dependencies]` in `Cargo.toml` empty and kept `README.md` (`103` lines), `LICENSE` (`202` lines), and `tests/docs_and_readme.rs` (`179` lines) well under `500` lines.
- **Matching-line `SHA256SUMS` verification:** Because multi-target releases publish one `SHA256SUMS` listing every OS/architecture archive, filtering to `"  ${ARCHIVE}$"` before piping to `sha256sum -c -` / `shasum -a 256 -c -` avoids false failures on missing non-host archives without relying on GNU-only `--ignore-missing`. ^[inferred]

## Open Questions
- None currently open; `<owner>/git-semver` remains a deliberate repository-owner placeholder in `README.md` until bound to a specific GitHub organization/user fork.

## Related
- [[concepts/cli-architecture]] — zero-dependency `< 500`-line boundaries, verification layers, and documented CLI surface
- [[concepts/release-automation]] — direct archive + `SHA256SUMS` consumption of `tools/release.sh` and `.github/workflows/release.yml` outputs
- [[modules/release]] — `tools/release.sh`, `workflows/release.yml`, `docs/RELEASE.md`, and end-user installation contract
- [[references/wo-008-github-main-release-action]] — prior Work Order establishing the main-branch release workflow referenced by `README.md`

## Sources
- `docs/work-orders/WO-009-docs-readme-license-install.md`
- `git show --stat 43792bf3d8113390b3774807988016d29d266685`
- `git diff HEAD~1..HEAD`
