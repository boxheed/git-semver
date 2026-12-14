---
title: >-
    WO-008: Unified Self-Hosting Release Pipeline & GitHub Actions Main-Branch Release Workflow
category: references
tags: [work-order, wo-008, release, ci, github-actions, packaging]
aliases: [WO-008]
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
  - target: "[[references/wo-007-release-automation]]"
    type: extends
sources:
  - "repo:git-semver/docs/work-orders/WO-008-github-main-release-action.md"
  - "repo:git-semver/commit/763a93b75043c1051fbef707e5bba142f09243ed"
summary: >-
    Work Order WO-008 and merge commit 763a93b unifying tools/release.sh with workflows/release.yml on main, adding --allow-local-tag guardrails and CI tests.
provenance:
  extracted: 0.96
  inferred: 0.04
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T23:02:07Z
updated: 2026-12-14T23:02:07Z
---

# WO-008: Unified Self-Hosting Release Pipeline & GitHub Actions Main-Branch Release Workflow

Work Order `WO-008` (`feat/wo-008-github-main-release-action`, extending [[references/wo-007-release-automation]] and `ADR-001`) unified local and GitHub Actions release automation around a single self-hosting pipeline (`tools/release.sh` invoked by `workflows/release.yml`) triggered on pushes/merges to `main` and `workflow_dispatch`, while adding a local `--allow-local-tag` / `CI=true` guardrail to prevent accidental local tags from colliding with CI releases.

## Key Ideas

### Merged Implementation (`763a93b`)
- Merged to `main` in commit `763a93b75043c1051fbef707e5bba142f09243ed` (`2026-12-14T23:02:00Z`, verified commit `096f151`), modifying or adding `7` files (`+1467/-301` lines) with zero changes to `src/`, `Cargo.toml`, or `Cargo.lock`:
  - `tools/release.sh` (`+12` lines, now `486` lines, `0755` executable) — adds `--allow-local-tag` (help text, duplicate-flag rejection) and a pre-pre-flight guardrail rejecting non-dry-run local runs when `CI != "true"` and `--allow-local-tag` is unset before touching Cargo, `dist/`, or Git tags; documented in [[modules/release]] and [[concepts/release-automation]].
  - `workflows/release.yml` (`321` lines, new) — three-job GitHub Actions workflow (`plan-and-tag`, 6-target `build-matrix`, `publish-release`) triggered on `push` to `main` and `workflow_dispatch` (`pre`, `build`, `prefix` default `'v'`, `dry_run` default `false`), with `permissions: contents: write`, `concurrency` (`group: release-main`, `cancel-in-progress: false`), and `env:`-bound variables inside all `run:` blocks to prevent shell injection.
  - `docs/RELEASE.md` (`133` lines, updated) — replaces the older `v*` tag-push inline YAML template with documentation for the unified `tools/release.sh` + `workflows/release.yml` pipeline, `--allow-local-tag` / `CI=true` guardrails, 8-target local matrix, `bump == null` skipping, `workflow_dispatch` inputs, post-`ship-wo.sh` activation on `main`, and `run-wo.sh`/`ship-wo.sh`/`pull-outbox.sh` integration.
  - `tests/release_script.rs` (`489` lines, updated) — clears ambient `CI` in `run_release()` by default for deterministic execution under GitHub Actions (`CI=true`), adds `local_guardrail_blocks_unflagged_release_and_allows_ci_or_flag`, and updates non-dry-run tests to pass `--allow-local-tag` (`StubEnv::run_local`) or `CI=true`.
  - `tests/github_workflow.rs` (`319` lines, new, `std`-only) — deterministic verification suite validating `workflows/release.yml` structure, triggers, no tag-push trigger, permissions, concurrency, shell-injection hygiene, `plan-and-tag`, 6-target `build-matrix`, `publish-release` (`LC_ALL=C` `SHA256SUMS` + `gh release`), `bash -n tools/release.sh`, and `docs/RELEASE.md` coverage.
  - `tests/acceptance/wo_007_release_automation.sh` (`696` lines, updated) — unsets ambient `CI` at startup and passes `--allow-local-tag` to non-dry-run invocations per the evolved contract.
  - `tests/acceptance/wo_008_github_main_release_action.sh` (`622` lines, new) — isolated `mktemp -d` black-box acceptance suite validating the local guardrail, `--dry-run`, `--allow-local-tag`, `CI=true`, workflow YAML structure, and `docs/RELEASE.md`.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (8s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (`1` attempt, `Factory-Timestamp: 2026-12-14T22:58:31Z`).

### Explicit Non-Goals & Boundary Constraints
- **Protected `.github/` boundary:** Because `.github/` is protected during `/factory-build`, the workflow lives at `workflows/release.yml` in the repository and is copied/moved to `.github/workflows/release.yml` on `main` by the human operator after `ship-wo.sh` / `pull-outbox.sh`.
- **No duplicate release logic or tag loops:** `workflows/release.yml` delegates verification, `RELEASE_NOTES.md` generation, staging, and local tag creation to `tools/release.sh` (`CI=true`) rather than duplicating them inline, and omits `push.tags` triggers so pushing `refs/tags/<tag>` never re-triggers the workflow.
- **Zero external dependencies & `< 500`-line limit:** All modified/new non-acceptance files remain strictly under `500` lines, `[dependencies]` in `Cargo.toml` stays empty, and tests require no network access or GitHub credentials.

## Open Questions
- Whether `workflows/release.yml` will be copied (`cp`) or moved (`git mv`) when activated into `.github/workflows/release.yml`—`docs/RELEASE.md` notes that `tests/github_workflow.rs` expects `workflows/release.yml` to remain present unless the test is updated alongside a move. ^[inferred]

## Related
- [[concepts/release-automation]] — unified self-hosting local and GitHub Actions release pipeline
- [[modules/release]] — `tools/release.sh`, `workflows/release.yml`, `docs/RELEASE.md`, and release/workflow test suites
- [[concepts/cli-architecture]] — `< 500`-line module boundary, zero external dependencies, and protected factory paths
- [[concepts/structured-json-and-changelog]] — `next --json`, `tag --json`, and `changelog` contracts consumed by `plan-and-tag` and `tools/release.sh`
- [[concepts/git-tag-creation]] — five pre-flight safety guardrails and `--dry-run` parity invoked under `CI=true` / `--allow-local-tag`
- [[references/wo-007-release-automation]] — prior Work Order establishing `tools/release.sh` and `docs/RELEASE.md`

## Sources
- `docs/work-orders/WO-008-github-main-release-action.md`
- `git show --stat 763a93b75043c1051fbef707e5bba142f09243ed`
- `git diff HEAD~1..HEAD`
