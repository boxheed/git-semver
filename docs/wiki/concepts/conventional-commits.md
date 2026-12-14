---
title: >-
    Conventional Commits 1.0.0 & Next-Version Calculation
category: concepts
tags: [conventional-commits, semver, versioning, cli]
aliases: [Conventional Commits, next subcommand]
relationships:
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[references/wo-004-prerelease-and-build]]"
    type: derived_from
  - target: "[[references/wo-005-tag-command]]"
    type: related_to
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[modules/commits]]"
    type: related_to
  - target: "[[modules/git]]"
    type: uses
sources:
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
  - "repo:git-semver/docs/work-orders/WO-004-prerelease-and-build.md"
  - "repo:git-semver/commit/59c994967c357f58fdd13f6ea9ff54cf9acb4239"
  - "repo:git-semver/docs/work-orders/WO-005-tag-command.md"
  - "repo:git-semver/commit/723437ddbb83ad8f181d2b18e9cc0a82b2d839a7"
summary: >-
    Conventional Commits 1.0.0 header/footer parsing, breaking-change detection, highest-bump aggregation, and git-semver next calculation with --pre/--build support.
provenance:
  extracted: 0.93
  inferred: 0.07
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T17:39:00Z
updated: 2026-12-14T20:42:53Z
---

# Conventional Commits 1.0.0 & Next-Version Calculation

`git-semver` computes the next candidate release version without mutating Git state by combining [[concepts/git-tag-discovery]] ([[modules/git]]) with Conventional Commits 1.0.0 parsing and bump aggregation in [[modules/commits]], exposed via `git-semver next [--repo <path>] [--pre <id>] [--build <meta>]` in [[modules/main]].

## Key Ideas

### Conventional Commits 1.0.0 Grammar
- **Line-ending normalization:** Each `\n`-delimited line has trailing `\r` stripped before parsing header and footer blocks, accommodating CRLF commit messages.
- **Header syntax (`<type>[(<scope>)][!]: <description>`):**
  - `<type>` must begin with an ASCII letter (`[A-Za-z]`) followed by zero or more ASCII alphanumeric, `_`, or `-` characters (`[A-Za-z0-9_-]*`).
  - Optional `(<scope>)` must be non-empty, must not be whitespace-only, and must not contain `(`, `)`, `\n`, or `\r`.
  - Optional `!` immediately precedes the literal `: ` (colon + ASCII space) delimiter and marks a breaking change.
  - `<description>` after `: ` must be non-empty and not whitespace-only.
- **Malformed headers:** Inputs missing `: ` (such as `feat:no-space` or `feat:\ttab`), lacking a leading letter (`: missing type`, `123: numeric type`, `-feat: ...`), having empty/whitespace/nested scopes, or having empty descriptions are classified as non-conventional (`None`).

### Breaking Footer Detection & Bump Classification
- **Header prerequisite:** Breaking footers are evaluated *only* when the commit has a valid conventional header; non-conventional messages (such as `Merge branch 'main'` or `WIP`) never trigger a bump even if they contain `BREAKING CHANGE: ...`.
- **Trailing footer block:** Trailing blank/whitespace-only lines are trimmed from the message, and only the final paragraph separated by at least one blank/whitespace-only line is inspected.
- **Breaking footer match:** Any line in that trailing footer paragraph starting with the case-sensitive prefix `BREAKING CHANGE: ` or `BREAKING-CHANGE: ` followed by a non-empty, non-whitespace-only description triggers `BumpKind::Major`. Mentions in an earlier body paragraph, without a blank-line separator, with leading indentation, in lowercase, or without a space after `:` do not trigger a breaking bump.
- **Per-commit bump precedence:**
  - `Major`: valid conventional header with `!` *or* a matching breaking footer (applies to any valid `<type>`, including `chore`, `refactor`, or uppercase `FEAT!:`).
  - `Minor`: case-sensitive lowercase `feat` without a breaking indicator.
  - `Patch`: case-sensitive lowercase `fix` without a breaking indicator.
  - `None`: all other valid types (`chore`, `docs`, `refactor`, `perf`, `test`, `ci`, `build`, `style`, `revert`, uppercase `FEAT`/`FIX` without `!`) and non-conventional commits.

### History Range & Next-Version Semantics
- **Up-front CLI option validation:** When `--pre <id>` or `--build <meta>` is passed to `next`, [[modules/main]] validates the identifiers during argument parsing before calling `release_context`, ensuring invalid values fail non-zero even on unborn `HEAD` or zero-bump repositories.
- **Range selection:** Using [[modules/git]] (`release_context`), an unborn `HEAD` yields `0.0.0` with no commits; a valid `HEAD` with a winning reachable SemVer tag inspects `refs/tags/<winning-tag>..HEAD` (default full merge traversal, not `--first-parent` or `--no-merges`); an untagged repository inspects `HEAD`.
- **Record framing:** Git commit messages are read via `git log -z --format=%B` (NUL-terminated records) and decoded lossily with `String::from_utf8_lossy` so non-UTF-8 bytes in commit bodies do not fail execution or suppress valid ASCII headers/footers.
- **Aggregation, graduation, & `--pre`/`--build` composition:** `highest_bump` reduces commits by `Major` > `Minor` > `Patch` (short-circuiting on `Major`). When a bump is required (`Some(kind)`), `Version::bump_with_options` ([[concepts/semver-2-0-0-core]]) applies graduate-or-increment or pre-release channel progression/build-metadata rules with checked `u64` arithmetic. When `highest_bump` returns `None` (unborn `HEAD`, zero commits since tag, or only non-bumping/non-conventional commits), `next` prints `current_version` completely unchanged—preserving any pre-release or build metadata on the winning tag (or `0.0.0` if untagged/unborn) without applying `--pre` or `--build`—whereas `tag` ([[concepts/git-tag-creation]]) requires `Some(kind)` and fails with `GitError::NoBumpRequired` when `highest_bump` returns `None`.
- Evaluating commit ranges by `refs/tags/<tag_name>..HEAD` rather than `<tag_name>..HEAD` prevents Git ref-resolution ambiguity when a branch shares the winning tag's name. ^[inferred]

## Open Questions
- None currently open after `WO-005` wired `create_tag` in `src/git/tag.rs` to reuse `release_context_for_valid_head` and `commits::highest_bump`. ^[inferred]

## Related
- [[modules/commits]] — Rust implementation of Conventional Commits parsing and bump aggregation
- [[modules/git]] — `release_context` tag discovery, NUL-delimited `git log` inspection, and `create_tag`
- [[modules/main]] — `git-semver next` and `git-semver tag` CLI wiring
- [[concepts/semver-2-0-0-core]] — `BumpKind` and `Version::bump_with_options` semantics
- [[concepts/git-tag-discovery]] — winning tag selection and `refs/tags/<tag>..HEAD` disambiguation
- [[concepts/git-tag-creation]] — local tag creation consuming `highest_bump` and rejecting `None`
- [[concepts/cli-architecture]] — shared flag validation and `stdout`/`stderr` error contract
- [[references/wo-003-conventional-commits]] — Work Order `WO-003` specification and verification record
- [[references/wo-004-prerelease-and-build]] — Work Order `WO-004` adding `--pre` / `--build` support to `next`
- [[references/wo-005-tag-command]] — Work Order `WO-005` reusing `highest_bump` for `tag`

## Sources
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/work-orders/WO-005-tag-command.md`
- `src/commits.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `src/git/mod.rs`
- `src/git/tag.rs`
- `src/main.rs` (commit `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`)
- `tests/cli.rs`
- `tests/prerelease_cli.rs`
- `tests/tag_cli.rs`
- `tests/acceptance/wo_003_conventional_commits.sh`
- `tests/acceptance/wo_004_prerelease_and_build.sh`
- `tests/acceptance/wo_005_tag_command.sh`
