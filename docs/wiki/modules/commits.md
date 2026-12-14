---
title: >-
    Module: src/commits.rs
category: modules
tags: [module, conventional-commits, rust, parser]
aliases: [src/commits.rs, commits module]
relationships:
  - target: "[[concepts/conventional-commits]]"
    type: implements
  - target: "[[modules/semver]]"
    type: uses
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[modules/changelog]]"
    type: related_to
sources:
  - "repo:git-semver/src/commits.rs"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
summary: >-
    Pure std-only Conventional Commits 1.0.0 parser (parse_commit, ParsedCommit), footer detector, highest_bump aggregator, and unit tests in src/commits.rs (369 lines).
provenance:
  extracted: 0.94
  inferred: 0.06
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T17:39:00Z
updated: 2026-12-14T21:07:35Z
---

# Module: src/commits.rs

`src/commits.rs` (`369` lines) implements [[concepts/conventional-commits]] for [[references/wo-003-conventional-commits]] and [[references/wo-006-json-and-changelog]], reusing `BumpKind` from [[modules/semver]] as the single source of truth for Conventional Commits parsing across `next`, `tag` ([[modules/git]]), and `changelog` ([[modules/changelog]]) in [[modules/main]].

## Key Ideas

### Public API Surface
- **`ParsedCommit<'a>`**: `#[derive(Debug, Clone, PartialEq, Eq)]` struct `{ pub commit_type: &'a str, pub scope: Option<&'a str>, pub description: &'a str, pub breaking: bool, pub bump: Option<BumpKind> }` added in `WO-006`.
- **`parse_commit(message: &str) -> Option<ParsedCommit<'_>>`**: normalizes line endings by splitting on `\n` and trimming trailing `\r`, parses the header line with `parse_header`, evaluates `has_breaking_footer` (`header.breaking || has_breaking_footer(&lines)`), and assigns `bump` (`Major` when `breaking`, `Minor` for `"feat"`, `Patch` for `"fix"`, `None` otherwise).
- **`commit_bump(message: &str) -> Option<BumpKind>`**: delegates directly to `parse_commit(message).and_then(|parsed| parsed.bump)`.
- **`highest_bump<I, S>(messages: I) -> Option<BumpKind>`** (where `I: IntoIterator<Item = S>`, `S: AsRef<str>`): folds `commit_bump` over an iterator using `bump_rank` (`Patch = 1`, `Minor = 2`, `Major = 3`) and short-circuits immediately when `BumpKind::Major` is reached.

### Header & Footer Parsing Helpers
- **`parse_header(line: &str) -> Option<Header<'_>>`**: checks that the first byte is an ASCII letter, slices `<type>` across bytes matching `is_type_rest_byte` (`is_ascii_alphanumeric() || b'_' || b'-'`), validates optional `(<scope>)` (non-empty, non-whitespace-only, free of `(`, `)`, `\n`, `\r`), detects optional `!`, and requires `: ` followed by a non-whitespace-only description (`raw_description.trim_end()`, trimmed of trailing whitespace in `WO-006`).
- **`has_breaking_footer(lines: &[&str]) -> bool`**: trims trailing whitespace-only lines (`end`), locates the last blank line (`last_blank`) in `lines[..end]`, and checks whether any line in `lines[last_blank + 1..end]` satisfies `is_breaking_footer_line` (`"BREAKING CHANGE: "` or `"BREAKING-CHANGE: "` with a non-whitespace-only description).
- Exposing `parse_commit` and `ParsedCommit` avoids duplicating Conventional Commits header/footer grammar in [[modules/changelog]] while keeping `src/commits.rs` (`369` lines) well under the `500`-line cap. ^[inferred]

### Embedded Unit Tests
- `#[cfg(test)] mod tests` (`218` lines) covers six test groups:
  - `basic_feat_fix_and_scoped_headers`: `feat`, `fix`, scoped headers (`feat(core/api)`, `fix(my scope)`, `feat(a_b-1)`), and custom non-bumping types (`feat_1-2`).
  - `breaking_exclamation_headers`: `feat!:`, `fix(api)!:`, `refactor!:`, `FEAT!:`, `chore(deps)!:`.
  - `breaking_change_footers_and_crlf`: trailing `BREAKING CHANGE:` / `BREAKING-CHANGE:` footers, multi-line continuation footers, whitespace-only separator lines, and `\r\n` normalization.
  - `non_breaking_footer_and_body_edge_cases`: earlier-paragraph breaking text, missing blank line, empty footer values, missing space or tab after `:`, lowercase/indented footers, and non-conventional commits (`Merge branch`, `WIP`) carrying breaking footers.
  - `non_bumping_and_malformed_headers` and `highest_bump_aggregation`: non-bumping types, malformed headers (`feat:no-space`, `feat:\ttab`, `: missing type`, empty/whitespace/nested/stray-paren scopes, double `!!`, leading space/dash/underscore), empty iterators, and precedence aggregation.
  - `parse_commit_extracts_fields_and_breaking_sources`: added in `WO-006` to verify `commit_type`, `scope`, trimmed `description`, `breaking`, and `bump` across scoped `feat`, `!:` breaking, footer-breaking (`feat` and `chore`), non-bumping `docs`, and non-conventional/malformed messages.

## Open Questions
- None currently open after `WO-006` exposed `ParsedCommit` and `parse_commit` for `changelog`. ^[inferred]

## Related
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 rules and next-version model
- [[concepts/structured-json-and-changelog]] — changelog classification consuming `parse_commit`
- [[modules/semver]] — supplies `BumpKind`
- [[modules/changelog]] — invokes `commits::parse_commit` for `git-semver changelog`
- [[modules/main]] — invokes `commits::highest_bump` for `git-semver next`
- [[references/wo-003-conventional-commits]] — work order introducing this module
- [[references/wo-006-json-and-changelog]] — work order exposing `ParsedCommit` and `parse_commit`

## Sources
- `src/commits.rs` (commits `1e00af546cbebdc35266cfe034927e0b2667e5d0`, `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-006-json-and-changelog.md`
