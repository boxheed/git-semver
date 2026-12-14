---
title: >-
    Module: src/changelog.rs
category: modules
tags: [module, changelog, markdown, conventional-commits, rust]
aliases: [src/changelog.rs, changelog module]
relationships:
  - target: "[[concepts/structured-json-and-changelog]]"
    type: implements
  - target: "[[concepts/conventional-commits]]"
    type: uses
  - target: "[[modules/commits]]"
    type: uses
  - target: "[[modules/git]]"
    type: uses
  - target: "[[modules/json]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
sources:
  - "repo:git-semver/src/changelog.rs"
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
summary: >-
    Changelog data model, Conventional Commits grouping into breaking/features/fixes, deterministic Markdown rendering, and unit tests in src/changelog.rs (230 lines).
provenance:
  extracted: 0.94
  inferred: 0.06
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T21:07:35Z
updated: 2026-12-14T21:07:35Z
---

# Module: src/changelog.rs

`src/changelog.rs` (`230` lines) implements changelog grouping and Markdown formatting for [[concepts/structured-json-and-changelog]] and [[references/wo-006-json-and-changelog]], consuming `ChangelogContext` / `RawCommit` from [[modules/git]] and `parse_commit` from [[modules/commits]] to serve `git-semver changelog` in [[modules/main]] and `render_changelog` in [[modules/json]].

## Key Ideas

### Public Data Model & Grouping
- **`ChangelogEntry`**: `#[derive(Debug, Clone, PartialEq, Eq)]` struct `{ pub hash: String, pub scope: Option<String>, pub description: String }`.
- **`Changelog`**: `#[derive(Debug, Clone, PartialEq, Eq)]` struct `{ pub from: Option<String>, pub to: String, pub breaking: Vec<ChangelogEntry>, pub features: Vec<ChangelogEntry>, pub fixes: Vec<ChangelogEntry> }`.
- **`Changelog::from_context(ctx: ChangelogContext) -> Self`**: delegates to `Changelog::from_commits(ctx.from, ctx.to, &ctx.commits)`.
- **`Changelog::from_commits(from: Option<String>, to: String, commits: &[RawCommit]) -> Self`**:
  - Preserves input order (newest-first from `git log`).
  - Parses each commit with `commits::parse_commit(&raw.message)`, skipping non-conventional commits.
  - Classifies each parsed commit into at most one vector: `breaking` if `parsed.breaking` (`!:` or valid breaking footer), else `features` if `parsed.commit_type == "feat"`, else `fixes` if `parsed.commit_type == "fix"`, ignoring other non-breaking Conventional Commit types (`chore`, `docs`, etc.).

### Deterministic Markdown Rendering
- **`Changelog::render_markdown(&self) -> String`**:
  - Iterates over `[("## Breaking Changes", &self.breaking), ("## Features", &self.features), ("## Bug Fixes", &self.fixes)]`, skipping empty sections.
  - Inserts one `\n` separator between consecutive non-empty sections, omits any top-level `# Changelog` header, and appends a trailing `\n` after each bullet.
  - Formats scoped entries as `- **{scope}:** {} ({short_hash})` and unscoped entries as `- {} ({short_hash})` using the first `7` characters of `entry.hash`.
  - Returns an empty `String` (`""`) when all three sections are empty so [[modules/main]] emits `0` bytes via `CliOutput::Raw`.
- Keeping grouping and Markdown formatting decoupled from Git subprocess calls makes the transformation pure and lets [[modules/json]] consume the exact same `Changelog` struct for `--json`. ^[inferred]

### Embedded Unit Tests
- `#[cfg(test)] mod tests` (`132` lines) covers:
  - `groups_commits_without_duplicates_and_filters_ignored`: `!:` headers, `BREAKING CHANGE:` / `BREAKING-CHANGE:` footers (including `chore` with breaking footer), scoped/unscoped `feat` and `fix`, non-bumping types, non-conventional commits with breaking footers, and full Markdown rendering.
  - `empty_sections_are_omitted_and_all_empty_is_zero_bytes`: empty string output when all entries are ignored and blank-line separation when only `Features` + `Bug Fixes` are populated.
  - `json_rendering_escapes_special_characters_in_changelog`: special characters in `from`, `scope`, and `description` rendered via `json::render_changelog`.

## Open Questions
- None currently open; `src/changelog.rs` sits at `230` lines, well below the `500`-line limit. ^[inferred]

## Related
- [[concepts/structured-json-and-changelog]] — classification and Markdown/JSON rules implemented here
- [[concepts/conventional-commits]] — commit grammar and breaking-change detection reused via `parse_commit`
- [[modules/commits]] — supplies `parse_commit` and `ParsedCommit`
- [[modules/git]] — supplies `ChangelogContext` and `RawCommit` via `src/git/changelog.rs`
- [[modules/json]] — serializes `Changelog` via `render_changelog`
- [[modules/main]] — dispatches `git-semver changelog`
- [[references/wo-006-json-and-changelog]] — work order introducing this module

## Sources
- `src/changelog.rs` (commit `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `docs/work-orders/WO-006-json-and-changelog.md`
