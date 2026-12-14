---
title: >-
    WO-004: Pre-Release (--pre) & Build Metadata (--build) Support
category: references
tags: [work-order, wo-004, semver, prerelease, build-metadata, cli]
aliases: [WO-004]
relationships:
  - target: "[[concepts/semver-2-0-0-core]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[references/wo-001-semver-core-cli]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-004-prerelease-and-build.md"
  - "repo:git-semver/commit/59c994967c357f58fdd13f6ea9ff54cf9acb4239"
summary: >-
    Work Order WO-004 and merge commit 59c9949 adding --pre and --build support across bump and next, splitting src/semver.rs into src/semver/.
provenance:
  extracted: 0.96
  inferred: 0.04
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T19:53:00Z
updated: 2026-12-14T19:53:00Z
---

# WO-004: Pre-Release (`--pre`) & Build Metadata (`--build`) Support

Work Order `WO-004` (`feat/wo-004-prerelease-and-build`, building on [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], and `ADR-001`) added SemVer 2.0.0 pre-release (`--pre <id>`) and build metadata (`--build <meta>`) support across both `bump` and `next`, while splitting `src/semver.rs` into `src/semver/` to preserve the `< 500`-line file cap.

## Key Ideas

### Merged Implementation (`59c9949`)
- Merged to `main` in commit `59c994967c357f58fdd13f6ea9ff54cf9acb4239` (`2026-12-14T19:52:04Z`, verified commit `c0f00a6`), touching `8` files (`+1362/-211` lines):
  - `src/semver.rs` (`492` lines) split into `src/semver/mod.rs` (`433` lines) + `src/semver/tests.rs` (`229` lines) — exports `BumpOptions`, `parse_prerelease`, `parse_build`, and `Version::bump_with_options`, with checked `u64` pre-release counter increments and unit tests; documented in [[modules/semver]] and [[concepts/semver-2-0-0-core]].
  - `src/main.rs` (`296` lines, `+188/-64` lines) — adds `USAGE` updates, `NextArgs`/`BumpArgs`, shared `parse_flag_value` and `try_parse_bump_option`, order-independent `--pre`/`--build` parsing (space and `=` forms), up-front validation on `next`, and `bump_with_options` dispatch; documented in [[modules/main]] and [[concepts/cli-architecture]].
  - `tests/cli.rs` (`487` lines, `+2/-2` lines) — updates two superseded negative assertions (that previously rejected `--pre` on `bump` and `next`) to `--json` and `--all-tags`.
  - `tests/prerelease_cli.rs` (`432` lines) — new CLI integration test suite covering `bump` and `next` with `--pre` / `--build`, no-bump `next` preservation, flag permutations, `=`-form leading-hyphen identifiers, `u64::MAX` overflow, error paths, and `--help` / `-h` usage text.
  - `tests/acceptance/wo_001_semver_core_cli.sh` (`251` lines, `+1/-1` line) and `tests/acceptance/wo_003_conventional_commits.sh` (`509` lines, `+1/-1` line) — update superseded `--pre` negative assertions to unsupported flags.
  - `tests/acceptance/wo_004_prerelease_and_build.sh` (`425` lines) — black-box acceptance test script validating `WO-004` scenarios inside isolated `mktemp -d` Git repositories.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (4s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (`1` attempt).

### Explicit Non-Goals & Deferred Capabilities
- No Git mutations or `tag` subcommand (deferred to `WO-005`).
- No `--json` output or `changelog` subcommand (deferred to `WO-006`).
- No separate `bump pre` sub-level beyond `--pre <id>` on `major`/`minor`/`patch`.

## Open Questions
- How `WO-005` (`tag`) and `WO-006` (`--json`, `changelog`) will compose with pre-release/build options without pushing `src/main.rs` (`296` lines) past the `500`-line cap. ^[inferred]

## Related
- [[concepts/semver-2-0-0-core]] — pre-release and build metadata validation and bumping semantics
- [[concepts/cli-architecture]] — order-independent `--pre`/`--build` flag parsing and strict validation contract
- [[concepts/conventional-commits]] — `next` composition of `highest_bump` with `--pre` / `--build` and zero-bump preservation
- [[modules/semver]] — `src/semver/mod.rs` and `src/semver/tests.rs` implementation
- [[modules/main]] — `src/main.rs` CLI option parsing and wiring
- [[references/wo-001-semver-core-cli]] — baseline SemVer core and CLI specification
- [[references/wo-003-conventional-commits]] — prerequisite `next` subcommand work order

## Sources
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `git show --stat 59c994967c357f58fdd13f6ea9ff54cf9acb4239`
- `git diff HEAD~1..HEAD`
