---
title: >-
    WO-005: Tag Subcommand & Safe Local Git Tag Creation
category: references
tags: [work-order, wo-005, git, tagging, cli]
aliases: [WO-005]
relationships:
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
  - target: "[[concepts/git-tag-discovery]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[concepts/semver-2-0-0-core]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-004-prerelease-and-build]]"
    type: derived_from
  - target: "[[references/wo-003-conventional-commits]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-005-tag-command.md"
  - "repo:git-semver/commit/723437ddbb83ad8f181d2b18e9cc0a82b2d839a7"
summary: >-
    Work Order WO-005 and merge commit 723437d adding the git-semver tag subcommand with 5 pre-flight safety guardrails, annotated/lightweight creation, and --dry-run.
provenance:
  extracted: 0.96
  inferred: 0.04
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T20:42:53Z
updated: 2026-12-14T20:42:53Z
---

# WO-005: `tag` Subcommand & Safe Local Git Tag Creation

Work Order `WO-005` (`feat/wo-005-tag-command`, building on [[references/wo-001-semver-core-cli]] through [[references/wo-004-prerelease-and-build]] and `ADR-001`) added the `tag` CLI subcommand and safe local Git tag creation to `git-semver`, supporting annotated (default) and `--lightweight` local tags with pre-flight safety checks, custom/empty `--prefix`, `--pre`/`--build` options, `--allow-dirty`, and `--dry-run`.

## Key Ideas

### Merged Implementation (`723437d`)
- Merged to `main` in commit `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7` (`2026-12-14T20:42:20Z`, verified commit `f2c0c40`), touching `6` files (`+1716/-54` lines):
  - `src/git/mod.rs` (`335` lines, `+49/-14` lines) — declares `mod tag;` and `#[cfg(test)] mod tag_tests;`, re-exports `create_tag` and `TagOptions`, expands `GitError` with 6 variants (`UnbornHead`, `NoBumpRequired`, `DirtyWorkingTree`, `InvalidTagName`, `TagAlreadyExists`, `SemVer`), and factors out `release_context_for_valid_head`; documented in [[modules/git]] and [[concepts/git-tag-discovery]].
  - `src/git/tag.rs` (`123` lines) — new submodule implementing `TagOptions`, pre-flight safety validation (`is_inside_work_tree`, `ensure_clean_work_tree`, `validate_tag_name`, `ensure_tag_does_not_exist`), `--dry-run`, and unsigned annotated/lightweight `git tag` execution; documented in [[concepts/git-tag-creation]] and [[modules/git]].
  - `src/git/tag_tests.rs` (`291` lines) — unit tests covering prefix formatting and tag-name validation, `tag.gpgsign` overrides, working-tree cleanliness (including `.gitignore` and `status.showUntrackedFiles=no`), bare and `.git` repos, `--dry-run` zero-mutation guarantees, and pre-flight failures.
  - `src/main.rs` (`374` lines, `+124/-40` lines) — updates `USAGE`, introduces `FlagSpec` (`REPO_FLAG`, `PRE_FLAG`, `BUILD_FLAG`, `PREFIX_FLAG`), `parse_bool_flag`, `TagArgs`, `parse_tag_args`, and the `tag` dispatch arm calling `git::create_tag`; documented in [[modules/main]] and [[concepts/cli-architecture]].
  - `tests/tag_cli.rs` (`475` lines) — new CLI integration test suite exercising `--help`/`-h`, annotated/lightweight creation, detached `HEAD`, ambient env isolation, `tag.gpgsign` resilience, `--prefix` variants, `--pre`/`--build` parity with `next`, `--dry-run` and missing committer identity, dirty-tree protection and `--allow-dirty`, bare/`.git` repos, failure modes with zero mutations, and strict CLI flag validation.
  - `tests/acceptance/wo_005_tag_command.sh` (`654` lines) — black-box acceptance script validating `WO-005` scenarios inside isolated `mktemp -d` Git repositories.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (5s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (`1` attempt).

### Explicit Non-Goals & Deferred Capabilities
- No `git push` or remote repository mutations (local tags only).
- No `--force` flag or overwriting existing tags.
- No GPG/SSH tag signing (`-s`) or custom `--message` templates (annotated tags are always unsigned with message `Release <tag>`).
- No `--json` output or `changelog` subcommand (deferred to `WO-006`).

## Open Questions
- How `WO-006` (`--json` output and `changelog` subcommand) will extend `src/main.rs` (currently `374` of `500` lines) without crossing the `500`-line file cap. ^[inferred]

## Related
- [[concepts/git-tag-creation]] — pre-flight safety invariants, tag-name validation, and deterministic `--no-sign` tagging model
- [[concepts/git-tag-discovery]] — shared repository validation and reachable-tag discovery reused by `tag`
- [[concepts/cli-architecture]] — `FlagSpec`-based flag parsing and `tag` CLI validation contract
- [[concepts/conventional-commits]] — commit bump aggregation (`highest_bump`) required before tagging
- [[concepts/semver-2-0-0-core]] — `Version::bump_with_options` target calculation
- [[modules/git]] — `src/git/mod.rs`, `src/git/tag.rs`, and `src/git/tag_tests.rs` implementation
- [[modules/main]] — `src/main.rs` `tag` argument parsing and dispatch
- [[references/wo-004-prerelease-and-build]] — prerequisite `--pre`/`--build` support

## Sources
- `docs/work-orders/WO-005-tag-command.md`
- `git show --stat 723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`
- `git diff HEAD~1..HEAD`
