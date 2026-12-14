---
title: >-
    Module: src/semver.rs
category: modules
tags: [module, semver, rust, core]
aliases: [src/semver.rs, semver module]
relationships:
  - target: "[[concepts/semver-2-0-0-core]]"
    type: implements
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/src/semver.rs"
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
summary: >-
    Core SemVer 2.0.0 data model, strict parser, precedence traits, checked u64 bumping, and unit test suite in src/semver.rs (492 lines).
provenance:
  extracted: 0.85
  inferred: 0.15
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T00:01:18Z
---

# Module: src/semver.rs

`src/semver.rs` (`492` lines) is the pure `std`-only domain module implementing [[concepts/semver-2-0-0-core]] for [[references/wo-001-semver-core-cli]], consumed by [[modules/main]].

## Key Ideas

### Public API Surface
- **`Version`**: struct with public fields `major: u64`, `minor: u64`, `patch: u64`, `pre: Vec<PrereleaseId>`, and `build: Vec<String>`.
  - `Version::parse(input: &str) -> Result<Self, SemVerError>` (also exposed via `FromStr`).
  - `Version::is_prerelease(&self) -> bool`.
  - `Version::eq_exact(&self, other: &Self) -> bool` — compares build metadata in addition to precedence fields; annotated `#[allow(dead_code)]` in WO-001 because the CLI does not yet invoke it directly while preserving the core API required by ADR-001.
  - `Version::bump(&self, kind: BumpKind) -> Result<Self, SemVerError>` — clears `pre` and `build`, applies graduate-or-increment semantics, and checks `u64` overflow.
  - Implements `PartialEq`, `Eq`, `Hash`, `Ord`, `PartialOrd` (all ignoring `build`), `Display` (canonical format without `v`), and `FromStr`.
- **`PrereleaseId`**: `Numeric(u64) | AlphaNumeric(String)` implementing `Display`, `Hash`, `Eq`, `Ord`, and `PartialOrd` (`Numeric < AlphaNumeric`).
- **`BumpKind`**: `Major | Minor | Patch` (`Copy`) with `FromStr` accepting strictly lowercase `"major"`, `"minor"`, or `"patch"`.
- **`SemVerError`**: 11-variant `Error`/`Display` enum (`EmptyInput`, `Whitespace`, `InvalidPrefix`, `InvalidCore`, `LeadingZero`, `InvalidCharacter`, `EmptySection`, `EmptyIdentifier`, `NumericOverflow`, `InvalidBumpKind`, `BumpOverflow`).

### Parsing & Validation Helpers
- `Version::parse` rejects empty input, surrounding whitespace (`input.trim() != input`), leading `'V'`, and double `'v'` prefixes before splitting `'+'` (`parse_build`) and then `'-'` (`parse_prerelease`), followed by `parse_core`.
- Shared private helpers (`is_valid_ident_char`, `parse_u64_strict`, `split_ident_tokens`) centralize ASCII digit/character checks, leading-zero rejection, `u64` overflow detection, and empty-token validation across core, pre-release, and build sections. ^[inferred]

### Embedded Unit Tests & Size Headroom
- `#[cfg(test)] mod tests` covers valid/canonical parsing (`parse_valid_versions_and_display_canonical`), invalid syntax/overflow rejections (`parse_rejects_invalid_versions`), SemVer precedence/hashing/`eq_exact` (`precedence_ordering_and_build_metadata_equality`), and standard/pre-release/overflow bumps (`bump_standard_prerelease_and_overflow`).
- At `492` lines, the file sits 8 lines below the repository's `500`-line limit; adding new SemVer features in later work orders will likely require moving tests to `tests/` or splitting helpers into a submodule. ^[inferred]

## Open Questions
- Whether `eq_exact` or `Ord` sorting over `Version` will be directly exercised by Git tag resolution in WO-002 (eliminating the `#[allow(dead_code)]` annotation).

## Related
- [[concepts/semver-2-0-0-core]] — specification and invariants implemented by this module
- [[modules/main]] — CLI caller of `Version::parse`, `BumpKind`, and `Version::bump`
- [[references/wo-001-semver-core-cli]] — work order introducing this file

## Sources
- `src/semver.rs` (commit `44b6b6063c35a3214a08b6a60632098d682f644a`)
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
