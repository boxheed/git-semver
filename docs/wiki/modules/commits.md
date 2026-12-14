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
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/src/commits.rs"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
summary: >-
    Pure std-only Conventional Commits 1.0.0 parser, breaking-change footer detector, highest-bump aggregator, and unit test suite in src/commits.rs (266 lines).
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
updated: 2026-12-14T17:39:00Z
---

# Module: src/commits.rs

`src/commits.rs` (`266` lines) implements [[concepts/conventional-commits]] for [[references/wo-003-conventional-commits]], reusing `BumpKind` from [[modules/semver]] to classify and aggregate commit messages for `git-semver next` in [[modules/main]].

## Key Ideas

### Public API Surface
- **`commit_bump(message: &str) -> Option<BumpKind>`**: normalizes line endings by splitting on `\n` and trimming trailing `\r`, parses the header line with `parse_header`, evaluates `has_breaking_footer` when `!` is absent, and returns `Some(Major)` for breaking changes, `Some(Minor)` for exact `"feat"`, `Some(Patch)` for exact `"fix"`, or `None` otherwise.
- **`highest_bump<I, S>(messages: I) -> Option<BumpKind>`** (where `I: IntoIterator<Item = S>`, `S: AsRef<str>`): folds `commit_bump` over an iterator using `bump_rank` (`Patch = 1`, `Minor = 2`, `Major = 3`) and short-circuits immediately when `BumpKind::Major` is reached.

### Header & Footer Parsing Helpers
- **`parse_header(line: &str) -> Option<Header<'_>>`**: checks that the first byte is an ASCII letter, slices `<type>` across bytes matching `is_type_rest_byte` (`is_ascii_alphanumeric() || b'_' || b'-'`), validates optional `(<scope>)` (non-empty, non-whitespace-only, free of `(`, `)`, `\n`, `\r`), detects optional `!`, and requires `: ` followed by a non-whitespace-only description.
- **`has_breaking_footer(lines: &[&str]) -> bool`**: trims trailing whitespace-only lines (`end`), locates the last blank line (`last_blank`) in `lines[..end]`, and checks whether any line in `lines[last_blank + 1..end]` satisfies `is_breaking_footer_line` (`"BREAKING CHANGE: "` or `"BREAKING-CHANGE: "` with a non-whitespace-only description).
- Keeping `src/commits.rs` pure and decoupled from Git subprocess calls keeps parsing unit-testable in isolation and preserves ~234 lines of headroom under the `500`-line module cap. ^[inferred]

### Embedded Unit Tests
- `#[cfg(test)] mod tests` (`147` lines) covers five test groups:
  - `basic_feat_fix_and_scoped_headers`: `feat`, `fix`, scoped headers (`feat(core/api)`, `fix(my scope)`, `feat(a_b-1)`), and custom non-bumping types (`feat_1-2`).
  - `breaking_exclamation_headers`: `feat!:`, `fix(api)!:`, `refactor!:`, `FEAT!:`, `chore(deps)!:`.
  - `breaking_change_footers_and_crlf`: trailing `BREAKING CHANGE:` / `BREAKING-CHANGE:` footers, multi-line continuation footers, whitespace-only separator lines, and `\r\n` normalization.
  - `non_breaking_footer_and_body_edge_cases`: earlier-paragraph breaking text, missing blank line, empty footer values, missing space or tab after `:`, lowercase/indented footers, and non-conventional commits (`Merge branch`, `WIP`) carrying breaking footers.
  - `non_bumping_and_malformed_headers` and `highest_bump_aggregation`: non-bumping types, malformed headers (`feat:no-space`, `feat:\ttab`, `: missing type`, empty/whitespace/nested/stray-paren scopes, double `!!`, leading space/dash/underscore), empty iterators, and precedence aggregation.

## Open Questions
- Whether `WO-006` (`changelog`) will extend `Header` visibility or return parsed commit metadata (`commit_type`, `scope`, `description`, `breaking`) alongside `commit_bump`.

## Related
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 rules and next-version model
- [[modules/semver]] — supplies `BumpKind`
- [[modules/main]] — invokes `commits::highest_bump` for `git-semver next`
- [[references/wo-003-conventional-commits]] — work order introducing this module

## Sources
- `src/commits.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `docs/work-orders/WO-003-conventional-commits.md`
