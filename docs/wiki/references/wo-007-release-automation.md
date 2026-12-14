---
title: >-
    WO-007: Self-Hosting Release Automation & Multi-OS Packaging
category: references
tags: [work-order, wo-007, release, packaging, multi-os, ci]
aliases: [WO-007]
relationships:
  - target: "[[concepts/release-automation]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/structured-json-and-changelog]]"
    type: related_to
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
  - target: "[[modules/release]]"
    type: related_to
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
sources:
  - "repo:git-semver/docs/work-orders/WO-007-release-automation.md"
  - "repo:git-semver/commit/5be64b82e99ea963875a8b63ca85b1ce43466666"
summary: >-
    Work Order WO-007 and merge commit 5be64b8 adding self-hosting release script tools/release.sh, multi-OS matrix and CI docs, and release tests.
provenance:
  extracted: 0.96
  inferred: 0.04
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T21:52:56Z
updated: 2026-12-14T23:02:07Z
---

# WO-007: Self-Hosting Release Automation & Multi-OS Packaging

Work Order `WO-007` (`feat/wo-007-release-automation`, building on [[references/wo-001-semver-core-cli]] through [[references/wo-006-json-and-changelog]] and `ADR-001`) added a self-hosting release build, verification, and multi-OS packaging pipeline in `tools/release.sh` that uses `git-semver` itself (`next`, `changelog`, `tag`) as the single source of truth for version calculation, release notes generation, local tag creation, and deterministic staging under `dist/<tag>/`.

## Key Ideas

### Merged Implementation (`5be64b8`)
- Merged to `main` in commit `5be64b82e99ea963875a8b63ca85b1ce43466666` (`2026-12-14T21:52:28Z`, verified commit `e8c4882`), adding `5` files / `1901` insertions with zero changes to `src/` or `Cargo.toml`:
  - `tools/release.sh` (`474` lines, `0755` executable) — self-hosting bash release orchestrator covering CLI validation, ambient Git env hygiene, `git-semver next --json` / `tag --dry-run --json` pre-flight, `git-semver changelog` notes generation, `--dry-run` short-circuit, `cargo fmt`/`clippy`/`test` verification gate, 8-target cross-OS discovery (`rustup` or `rustc --print sysroot` fallback), `mktemp -d` packaging (`.tar.gz` / `.zip`), `LC_ALL=C` `SHA256SUMS`, post-staging `git-semver tag --json`, and cross-filesystem move to `<out-dir>/<tag>/`; documented in [[modules/release]] and [[concepts/release-automation]].
  - `docs/RELEASE.md` (`237` lines, new) — operator guide covering self-hosting order, `tools/release.sh` flags and env overrides, the 8-target cross-OS matrix, `SHA256SUMS` verification, a copy-ready `.github/workflows/release.yml` template, and factory workflow integration (`run-wo.sh`, `ship-wo.sh`, `pull-outbox.sh`).
  - `.gitignore` (`+1` line) — adds `dist/` so staged release artifacts never dirty the working tree.
  - `tests/release_script.rs` (`493` lines, new) — black-box Rust integration tests exercising `tools/release.sh` via `env!("CARGO_BIN_EXE_git-semver")` with both a fast deterministic `StubEnv` harness (`stub-cargo` / `stub-rustup`) and an `end_to_end_real_host_cargo_build` test compiling, staging, verifying `SHA256SUMS`, extracting, and running the packaged binary.
  - `tests/acceptance/wo_007_release_automation.sh` (`696` lines, new) — black-box acceptance test suite in isolated `mktemp -d` Git repositories.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (8s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (`1` attempt, `Factory-Timestamp: 2026-12-14T21:44:24Z`).

### Explicit Non-Goals & Boundary Constraints
- Protected factory paths (`scripts/`, `.github/`, `AGENTS.md`, etc.) remained untouched during `/factory-build`, placing the release script at `tools/release.sh` and the GitHub Actions workflow as a copyable template in `docs/RELEASE.md`.
- Zero external crate dependencies (`[dependencies]` in `Cargo.toml` stays empty); `Cargo.toml` version is never mutated during releases (Git tags remain authoritative).
- No automatic `git push`, credential handling, remote API calls, or mutations to `/outbox` or `.worktrees/`.

## Open Questions
- None currently open; cross-compilation linkers/Docker images (`cross`) for non-host targets remain documented in the CI workflow template rather than pre-installed locally. ^[inferred]

## Related
- [[concepts/release-automation]] — self-hosting execution order, target matrix, and factory workflow model
- [[concepts/cli-architecture]] — zero-dependency `< 500`-line file boundary and verification layers
- [[concepts/structured-json-and-changelog]] — `next --json`, `tag --json`, and `changelog` Markdown contracts consumed here
- [[concepts/git-tag-creation]] — five pre-flight guardrails and `--dry-run` parity reused before local tagging
- [[modules/release]] — `tools/release.sh` implementation and `tests/release_script.rs` harness
- [[references/wo-006-json-and-changelog]] — prerequisite Work Order delivering `--json` and `changelog`
- [[references/wo-008-github-main-release-action]] — follow-up Work Order unifying `tools/release.sh` with `workflows/release.yml` and adding `--allow-local-tag` (requiring `tests/acceptance/wo_007_release_automation.sh` to unset `CI` and pass `--allow-local-tag`)

## Sources
- `docs/work-orders/WO-007-release-automation.md`
- `git show --stat 5be64b82e99ea963875a8b63ca85b1ce43466666`
- `git diff HEAD~1..HEAD`
