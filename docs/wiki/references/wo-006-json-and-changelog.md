---
title: >-
    WO-006: Structured --json Output & changelog Subcommand
category: references
tags: [work-order, wo-006, json, changelog, cli]
aliases: [WO-006]
relationships:
  - target: "[[concepts/structured-json-and-changelog]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[concepts/git-tag-discovery]]"
    type: related_to
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
  - target: "[[modules/json]]"
    type: related_to
  - target: "[[modules/changelog]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/commits]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-005-tag-command]]"
    type: derived_from
sources:
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
summary: >-
    Work Order WO-006 and merge commit 4661860 adding RFC 8259 --json output across all six subcommands and the changelog subcommand.
provenance:
  extracted: 0.96
  inferred: 0.04
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T21:07:35Z
updated: 2026-12-14T21:07:35Z
---

# WO-006: Structured `--json` Output & `changelog` Subcommand

Work Order `WO-006` (`feat/wo-006-json-and-changelog`, building on [[references/wo-001-semver-core-cli]] through [[references/wo-005-tag-command]] and `ADR-001`) completed the core `git-semver` CLI feature set by adding zero-dependency RFC 8259 `--json` output across all six subcommands (`parse`, `bump`, `current`, `next`, `tag`, `changelog`) and introducing `git-semver changelog [--repo <path>] [--from <ref>] [--to <ref>] [--json]`.

## Key Ideas

### Merged Implementation (`4661860`)
- Merged to `main` in commit `4661860d0242a6c9482e1623061cad66b0fe4cbc` (`2026-12-14T21:07:29Z`, verified commit `fcf623d`), touching `19` files (`+2366/-151` lines):
  - `src/json.rs` (`302` lines, new) — RFC 8259 string escaping and compact JSON renderers (`render_parse`, `render_bump`, `render_current`, `render_next`, `render_tag`, `render_changelog`) plus unit tests; documented in [[modules/json]] and [[concepts/structured-json-and-changelog]].
  - `src/changelog.rs` (`230` lines, new) — `Changelog`, `ChangelogEntry`, single-bucket Conventional Commit grouping, and deterministic Markdown formatting plus unit tests; documented in [[modules/changelog]] and [[concepts/structured-json-and-changelog]].
  - `src/commits.rs` (`369` lines, `+111/-8` lines) — extracts `ParsedCommit<'a>` and `pub fn parse_commit`, trims trailing whitespace on header descriptions, delegates `commit_bump` to `parse_commit`, and adds unit tests; documented in [[modules/commits]] and [[concepts/conventional-commits]].
  - `src/git/changelog.rs` (`115` lines, new) and `src/git/changelog_tests.rs` (`176` lines, new) — ref validation (`validate_ref_arg`, `resolve_commit_oid`), `%H\x1f%B\x00` record parsing (`parse_changelog_log_records`), and `changelog_context` range resolution with unit tests; documented in [[modules/git]] and [[concepts/git-tag-discovery]].
  - `src/git/mod.rs` (`350` lines, `+22/-7` lines) and `src/git/tag.rs` (`139` lines, `+23/-7` lines) — adds `GitError::InvalidRef(String)`, exposes `discover_highest_tag_from`, declares `mod changelog;` and `mod changelog_tests;`, and updates `create_tag` to return `TagResult` (`src/git/tag_tests.rs` updated to `310` lines, `+31/-12` lines); documented in [[modules/git]] and [[concepts/git-tag-creation]].
  - `src/main.rs` (`497` lines, `+231/-108` lines) — updates `USAGE`, adds `CliOutput::{Line, Raw}`, `FROM_FLAG`, `TO_FLAG`, `parse_opt_flag`, `parse_ref_flag`, `ChangelogArgs`, `parse_changelog_args`, and `--json` support across all six subcommands; documented in [[modules/main]] and [[concepts/cli-architecture]].
  - `tests/changelog_cli.rs` (`468` lines, new) — black-box CLI integration tests covering `--json` across all subcommands, `changelog` Markdown/JSON outputs, range discovery, non-UTF-8 commits, JSON escaping, and error contracts; legacy `--json` rejection assertions in `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), `tests/tag_cli.rs` (`475` lines), and `tests/acceptance/wo_001_*.sh`–`wo_005_*.sh` were updated to `--xml`.
  - `tests/acceptance/wo_006_json_and_changelog.sh` (`648` lines, new) — black-box acceptance test suite using isolated `mktemp -d` repositories and `jq` schema validation.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (6s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (`1` attempt).

### Explicit Non-Goals
- No external JSON, Markdown, or CLI crates (`[dependencies]` in `Cargo.toml` remains empty).
- No remote Git operations (`git push`), tag deletion/overwrites, or GPG/SSH signing.
- No custom changelog templates, config files, commit links/URLs, or automatic `CHANGELOG.md` file writing (`stdout` only).

## Open Questions
- None currently open; `src/main.rs` reached `497` lines (3 lines below the `500`-line boundary), so any future CLI expansion would require extracting argument parsing from `src/main.rs`. ^[inferred]

## Related
- [[concepts/structured-json-and-changelog]] — JSON schemas, escaping rules, and changelog classification semantics
- [[concepts/cli-architecture]] — shared `FlagSpec`, `CliOutput`, and error-handling contract
- [[concepts/conventional-commits]] — `parse_commit` shared single source of truth
- [[concepts/git-tag-discovery]] — `discover_highest_tag_from` relative to `--to`
- [[concepts/git-tag-creation]] — `TagResult` returned by `create_tag`
- [[modules/json]] — `src/json.rs` implementation
- [[modules/changelog]] — `src/changelog.rs` implementation
- [[modules/git]] — `src/git/changelog.rs`, `src/git/mod.rs`, and `src/git/tag.rs`
- [[modules/commits]] — `ParsedCommit` and `parse_commit`
- [[modules/main]] — `src/main.rs` CLI wiring
- [[references/wo-005-tag-command]] — prerequisite `tag` Work Order

## Sources
- `docs/work-orders/WO-006-json-and-changelog.md`
- `git show --stat 4661860d0242a6c9482e1623061cad66b0fe4cbc`
- `git diff HEAD~1..HEAD`
