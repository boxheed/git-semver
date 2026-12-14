---
title: >-
    Module: src/json.rs
category: modules
tags: [module, json, rfc-8259, rust, formatting]
aliases: [src/json.rs, json module]
relationships:
  - target: "[[concepts/structured-json-and-changelog]]"
    type: implements
  - target: "[[modules/changelog]]"
    type: uses
  - target: "[[modules/git]]"
    type: uses
  - target: "[[modules/semver]]"
    type: uses
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
sources:
  - "repo:git-semver/src/json.rs"
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
summary: >-
    Zero-dependency RFC 8259 JSON escaping and compact single-line schema renderers for all six git-semver subcommands plus unit tests in src/json.rs (302 lines).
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

# Module: src/json.rs

`src/json.rs` (`302` lines) implements zero-dependency RFC 8259 compact JSON serialization for [[concepts/structured-json-and-changelog]] and [[references/wo-006-json-and-changelog]], formatting domain outputs from [[modules/semver]], [[modules/git]] (`TagResult`), and [[modules/changelog]] (`Changelog`) for [[modules/main]].

## Key Ideas

### Public Renderer API
- **`render_parse(version: &Version) -> String`**: serializes `{"version","major","minor","patch","prerelease","build"}` with numeric `u64` fields and `Option<&str>` (`null` when empty) for `prerelease` and `build`.
- **`render_bump(version: &Version, kind: BumpKind) -> String`**: serializes `{"version","bump","prerelease","build"}` mapping `BumpKind` to `"major"`, `"minor"`, or `"patch"`.
- **`render_current(version: &Version) -> String`**: serializes `{"version"}` using canonical `Version::to_string()`.
- **`render_next(current: &Version, next: &Version, bump: Option<BumpKind>) -> String`**: serializes `{"current","next","bump"}` (`"bump":null` when `bump` is `None`).
- **`render_tag(result: &TagResult) -> String`**: serializes `{"tag","version","dry_run","kind"}`, mapping `result.lightweight` to `"lightweight"` or `"annotated"` and escaping `result.tag`.
- **`render_changelog(changelog: &Changelog) -> String`**: serializes `{"from","to","breaking","features","fixes"}`, delegating entry arrays to `write_changelog_entries` (`{"hash","scope","description"}`).

### Escaping & Formatting Helpers
- **`write_json_string(out: &mut String, s: &str)`**: wraps `s` in double quotes and escapes `"` (`\"`), `\` (`\\`), `\u{0008}` (`\b`), `\u{000C}` (`\f`), `\n` (`\n`), `\r` (`\r`), `\t` (`\t`), and any remaining character with `(c as u32) < 0x20` as `\u{:04x}`, passing all higher Unicode scalar values through directly.
- **`write_opt_str`**, **`write_bool`**, **`format_prerelease`**, **`format_build`**, and **`bump_kind_str`**: keep schema construction compact and deterministic with fixed field order and zero allocations beyond the output `String` and `Vec` joins.
- Avoiding generic `serde` abstractions keeps `src/json.rs` (`302` lines) self-contained, zero-dependency, and straightforward to audit against RFC 8259 schemas. ^[inferred]

### Embedded Unit Tests
- `#[cfg(test)] mod tests` (`111` lines) verifies:
  - `json_string_escaping_handles_rfc8259_controls_and_unicode`: every control byte `0x00..=0x1f`, quotes, backslashes, and multi-byte/emoji UTF-8 (`é🚀`).
  - `renders_parse_bump_current_next_tag_and_changelog_schemas`: all six subcommand schemas, `u64::MAX` major version formatting, `null` vs. string fields, escaped custom tag prefixes, and escaped scopes/descriptions in `changelog`.

## Open Questions
- None currently open; `src/json.rs` sits at `302` lines with `198` lines of headroom under the `500`-line limit. ^[inferred]

## Related
- [[concepts/structured-json-and-changelog]] — JSON schemas, escaping rules, and error contract implemented here
- [[modules/main]] — invokes `json::render_*` when `--json` is passed
- [[modules/changelog]] — supplies `Changelog` and `ChangelogEntry` to `render_changelog`
- [[modules/git]] — supplies `TagResult` to `render_tag`
- [[modules/semver]] — supplies `Version` and `BumpKind`
- [[references/wo-006-json-and-changelog]] — work order introducing this module

## Sources
- `src/json.rs` (commit `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `docs/work-orders/WO-006-json-and-changelog.md`
