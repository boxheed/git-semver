---
title: >-
    WO-002: Read-Only Git Tag Discovery & current Subcommand
category: references
tags: [work-order, wo-002, git, cli]
aliases: [WO-002]
relationships:
  - target: "[[concepts/git-tag-discovery]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
sources:
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
summary: >-
    Work Order WO-002 and merge commit 8dd3a7f adding src/git.rs and the read-only git-semver current [--repo <path>] subcommand.
provenance:
  extracted: 0.95
  inferred: 0.05
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:29:27Z
updated: 2026-12-14T00:29:27Z
---

# WO-002: Read-Only Git Tag Discovery & `current` Subcommand

Work Order `WO-002` (`feat/wo-002-git-tag-discovery`, building on [[references/wo-001-semver-core-cli]] and `ADR-001`) added read-only Git tag discovery in [[modules/git]] and exposed it via `git-semver current [--repo <path>]` in [[modules/main]].

## Key Ideas

### Merged Implementation (`8dd3a7f5`)
- Merged to `main` in commit `8dd3a7f57cfe5c9b655b41e887dd5acad5749303` (`2026-12-14T00:29:12Z`, verified commit `4e0c41e`), modifying `4` files (`+1039/-4` lines):
  - `src/git.rs` (`439` lines) — new module documented in [[modules/git]] and [[concepts/git-tag-discovery]].
  - `src/main.rs` (`161` lines, `+42` lines) — adds `mod git;`, `parse_current_repo`, `current` subcommand dispatch, and updated `USAGE`; documented in [[modules/main]].
  - `tests/cli.rs` (`381` lines, `+223/-4` lines) — adds black-box integration tests for `current` CWD default, `--repo <path>` / `--repo=<path>`, ambient `GIT_DIR` isolation, bare repos, detached `HEAD`, and validation errors.
  - `tests/acceptance/wo_002_git_tag_discovery.sh` (`339` lines) — black-box acceptance script testing `WO-002` scenarios against isolated `mktemp -d` repositories.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (3s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (1 attempt).

### Explicit Non-Goals & Deferred Capabilities
- Conventional Commits parsing and the `next` subcommand remain deferred to `WO-003`.
- Git mutations and tag creation remain deferred to `WO-005`.
- `--json`, `--prefix`, and `--all-tags` flags remain excluded (and are explicitly rejected as unexpected flags on `current`).

## Open Questions
- How `WO-003` will resolve the tagged commit SHA alongside the winning SemVer tag to compute commit ranges (`<tag>..HEAD`).

## Related
- [[concepts/git-tag-discovery]] — read-only tag resolution and tie-breaking model
- [[concepts/cli-architecture]] — zero-dependency CLI contract extended with `current`
- [[modules/git]] — `src/git.rs` implementation details
- [[modules/main]] — `src/main.rs` CLI wiring for `current`
- [[references/wo-001-semver-core-cli]] — prerequisite SemVer core and minimal CLI work order

## Sources
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `git show --stat 8dd3a7f57cfe5c9b655b41e887dd5acad5749303`
- `git diff HEAD~1..HEAD`
