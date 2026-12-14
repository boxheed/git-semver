---
title: >-
    WO-003: Conventional Commits 1.0.0 Parser & next Subcommand
category: references
tags: [work-order, wo-003, conventional-commits, git, cli]
aliases: [WO-003]
relationships:
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[concepts/git-tag-discovery]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[modules/commits]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
sources:
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
summary: >-
    Work Order WO-003 and merge commit 1e00af54 adding src/commits.rs, modularizing src/git/, and exposing git-semver next [--repo <path>].
provenance:
  extracted: 0.96
  inferred: 0.04
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T17:39:00Z
updated: 2026-12-14T17:39:00Z
---

# WO-003: Conventional Commits 1.0.0 Parser & `next` Subcommand

Work Order `WO-003` (`feat/wo-003-conventional-commits`, building on [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], and `ADR-001`) added Conventional Commits 1.0.0 parsing in [[modules/commits]], extended [[modules/git]] for commit-range discovery, and wired `git-semver next [--repo <path>]` in [[modules/main]].

## Key Ideas

### Merged Implementation (`1e00af54`)
- Merged to `main` in commit `1e00af546cbebdc35266cfe034927e0b2667e5d0` (`2026-12-14T17:38:01Z`, verified commit `b75cc13`), touching `7` files (`+1581/-540` lines):
  - `src/commits.rs` (`266` lines) — new Conventional Commits 1.0.0 parser, breaking-footer detector, `highest_bump` aggregator, and unit tests; documented in [[modules/commits]] and [[concepts/conventional-commits]].
  - `src/git.rs` (`439` lines) split into `src/git/mod.rs` (`294` lines) + `src/git/tests.rs` (`294` lines) — adds `ReleaseContext`, `release_context`, third-level raw tag-name tie-breaking, and NUL-delimited `git log` inspection; documented in [[modules/git]] and [[concepts/git-tag-discovery]].
  - `src/main.rs` (`172` lines, `+21/-10` lines) — adds `mod commits;`, `next [--repo <path>]` dispatch and `USAGE`, and generalized `parse_repo_arg`; documented in [[modules/main]].
  - `tests/cli.rs` (`487` lines, `+298/-192` lines) — adds end-to-end integration tests for `next` (unborn/untagged/tagged progression, pre-release graduation, branch/tag name disambiguation, merged history, detached `HEAD`, bare repos, overflow, argument errors, and `--help` output).
  - `tests/acceptance/wo_003_conventional_commits.sh` (`509` lines) — black-box acceptance script validating `WO-003` scenarios inside isolated `mktemp -d` repositories.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (4s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (1 attempt).

### Explicit Non-Goals & Deferred Capabilities
- Pre-release and build flags (`--pre`, `--build`) remain deferred to `WO-004`.
- Git mutations and `tag` creation remain deferred to `WO-005`.
- `--json` output and `changelog` subcommand remain deferred to `WO-006`.

## Open Questions
- How `WO-004` will compose `--pre` / `--build` overrides with `next` bump calculation and pre-release graduation.

## Related
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 rules and `next` calculation model
- [[concepts/git-tag-discovery]] — extended tag tie-breaking and `refs/tags/<tag>..HEAD` history reading
- [[concepts/cli-architecture]] — shared `--repo` validation and modular `src/git/` layout
- [[modules/commits]] — `src/commits.rs` implementation
- [[modules/git]] — `src/git/mod.rs` and `src/git/tests.rs` implementation
- [[modules/main]] — `src/main.rs` CLI wiring for `next`
- [[references/wo-002-git-tag-discovery]] — prerequisite Git tag discovery work order

## Sources
- `docs/work-orders/WO-003-conventional-commits.md`
- `git show --stat 1e00af546cbebdc35266cfe034927e0b2667e5d0`
- `git diff HEAD~1..HEAD`
