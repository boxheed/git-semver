---
title: >-
    Module: src/semver/
category: modules
tags: [module, semver, rust, core]
aliases: [src/semver/mod.rs, src/semver.rs, semver module]
relationships:
  - target: "[[concepts/semver-2-0-0-core]]"
    type: implements
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[references/wo-004-prerelease-and-build]]"
    type: derived_from
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/src/semver/mod.rs"
  - "repo:git-semver/src/semver/tests.rs"
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
  - "repo:git-semver/docs/work-orders/WO-004-prerelease-and-build.md"
  - "repo:git-semver/commit/59c994967c357f58fdd13f6ea9ff54cf9acb4239"
summary: >-
    Core SemVer 2.0.0 data model, strict parser, precedence traits, pre-release/build bump_with_options, and unit tests in src/semver/mod.rs (433 lines) and src/semver/tests.rs (229 lines).
provenance:
  extracted: 0.89
  inferred: 0.11
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T19:53:00Z
---

# Module: src/semver/

`src/semver/mod.rs` (`433` lines) and `src/semver/tests.rs` (`229` lines) form the pure `std`-only domain module implementing [[concepts/semver-2-0-0-core]] for [[references/wo-001-semver-core-cli]] and [[references/wo-004-prerelease-and-build]], consumed by [[modules/main]], [[modules/git]], and [[modules/commits]].

## Key Ideas

### Public API Surface
- **`Version`**: struct with public fields `major: u64`, `minor: u64`, `patch: u64`, `pre: Vec<PrereleaseId>`, and `build: Vec<String>`.
  - `Version::parse(input: &str) -> Result<Self, SemVerError>` (also exposed via `FromStr`).
  - `Version::is_prerelease(&self) -> bool`.
  - `Version::eq_exact(&self, other: &Self) -> bool` — compares build metadata in addition to precedence fields; annotated `#[allow(dead_code)]` because the CLI and [[modules/git]] do not invoke it directly while preserving the core API required by ADR-001.
  - `Version::bump(&self, kind: BumpKind) -> Result<Self, SemVerError>` — delegates to `self.bump_with_options(kind, &BumpOptions::default())` and carries `#[allow(dead_code)]` now that CLI callers invoke `bump_with_options` directly.
  - `Version::bump_with_options(&self, kind: BumpKind, options: &BumpOptions) -> Result<Self, SemVerError>` — validates `options.pre` and `options.build`, checks target-matching pre-release (`Patch`: `is_prerelease()`; `Minor`: `is_prerelease() && patch == 0`; `Major`: `is_prerelease() && minor == 0 && patch == 0`), preserves core on match or increments via checked `u64` arithmetic, advances `[...id_tokens, Numeric(n)]` via `checked_add(1)` (returning `SemVerError::BumpOverflow("pre-release")` on `u64::MAX`) or resets to `<id>.1`, clears prior build metadata, and attaches `options.build` if provided.
  - Implements `PartialEq`, `Eq`, `Hash`, `Ord`, `PartialOrd` (all ignoring `build`), `Display` (canonical format without `v`), and `FromStr`.
- **`BumpOptions`**: `#[derive(Debug, Clone, Default, PartialEq, Eq)]` struct `{ pub pre: Option<Vec<PrereleaseId>>, pub build: Option<Vec<String>> }`.
- **`PrereleaseId`**: `Numeric(u64) | AlphaNumeric(String)` implementing `Display`, `Hash`, `Eq`, `Ord`, and `PartialOrd` (`Numeric < AlphaNumeric`).
- **`BumpKind`**: `Major | Minor | Patch` (`Copy`) with `FromStr` accepting strictly lowercase `"major"`, `"minor"`, or `"patch"`.
- **`parse_prerelease(&str) -> Result<Vec<PrereleaseId>, SemVerError>`** and **`parse_build(&str) -> Result<Vec<String>, SemVerError>`**: promoted to `pub` in `WO-004` so [[modules/main]] validates `--pre` and `--build` CLI flags using the exact SemVer 2.0.0 grammar.
- **`SemVerError`**: 11-variant `Error`/`Display` enum (`EmptyInput`, `Whitespace`, `InvalidPrefix`, `InvalidCore`, `LeadingZero`, `InvalidCharacter`, `EmptySection`, `EmptyIdentifier`, `NumericOverflow`, `InvalidBumpKind`, `BumpOverflow`).

### Parsing & Validation Helpers
- `Version::parse` rejects empty input, surrounding whitespace (`input.trim() != input`), leading `'V'`, and double `'v'` prefixes before splitting `'+'` (`parse_build`) and then `'-'` (`parse_prerelease`), followed by `parse_core`.
- Shared private helpers (`is_valid_ident_char`, `parse_u64_strict`, `split_ident_tokens`) centralize ASCII digit/character checks, leading-zero rejection, `u64` overflow detection, and empty-token validation across core, pre-release, and build sections. ^[inferred]

### Modular Split & Unit Tests (`src/semver/tests.rs`)
- In `WO-004` (`59c9949`), `src/semver.rs` (`492` lines) was split into `src/semver/mod.rs` (`433` lines) and `src/semver/tests.rs` (`229` lines) so both files remain strictly below the `500`-line limit.
- `src/semver/tests.rs` covers valid/canonical parsing (`parse_valid_versions_and_display_canonical`), invalid syntax/overflow rejections (`parse_rejects_invalid_versions`), SemVer precedence/hashing/`eq_exact` (`precedence_ordering_and_build_metadata_equality`), standard/pre-release/overflow bumps (`bump_standard_prerelease_and_overflow`), `bump_with_options` channel/build matrix (`bump_with_options_prerelease_and_build_cases`), and `u64::MAX` pre-release/core overflow plus `parse_prerelease`/`parse_build` validation (`bump_with_options_overflow_and_identifier_validation`).

## History
- Prior to `WO-004` (`59c9949`), the module lived in a single `src/semver.rs` (`492` lines) containing only `Version::bump` and embedded `#[cfg(test)] mod tests` (valid `2026-12-14` at `44b6b606`).

## Open Questions
- None currently open after `WO-004` resolved the `< 500`-line split and `--pre` / `--build` API design. ^[inferred]

## Related
- [[concepts/semver-2-0-0-core]] — specification and invariants implemented by this module
- [[modules/main]] — CLI caller of `Version::parse`, `BumpKind`, `BumpOptions`, `parse_prerelease`, `parse_build`, and `Version::bump_with_options`
- [[modules/git]] — consumes `Version::parse`, `Ord`, and `Display` for tag discovery
- [[modules/commits]] — consumes `BumpKind`
- [[references/wo-001-semver-core-cli]] — work order introducing this module
- [[references/wo-004-prerelease-and-build]] — work order adding `--pre`/`--build` support and splitting `src/semver/`

## Sources
- `src/semver/mod.rs` (commit `59c994967c357f58fdd13f6ea9ff54cf9acb4239`)
- `src/semver/tests.rs` (commit `59c994967c357f58fdd13f6ea9ff54cf9acb4239`)
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
