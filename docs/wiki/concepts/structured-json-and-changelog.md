---
title: >-
    Structured --json Output & Changelog Generation
category: concepts
tags: [json, changelog, rfc-8259, conventional-commits, cli]
aliases: [changelog subcommand, JSON output, structured-json-and-changelog]
relationships:
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
  - target: "[[references/wo-007-release-automation]]"
    type: related_to
  - target: "[[references/wo-008-github-main-release-action]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: extends
  - target: "[[concepts/conventional-commits]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[concepts/git-tag-creation]]"
    type: uses
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/release-automation]]"
    type: related_to
  - target: "[[modules/json]]"
    type: related_to
  - target: "[[modules/changelog]]"
    type: related_to
  - target: "[[modules/git]]"
    type: uses
  - target: "[[modules/commits]]"
    type: uses
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[modules/release]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
  - "repo:git-semver/docs/work-orders/WO-007-release-automation.md"
  - "repo:git-semver/commit/5be64b82e99ea963875a8b63ca85b1ce43466666"
  - "repo:git-semver/docs/work-orders/WO-008-github-main-release-action.md"
  - "repo:git-semver/commit/763a93b75043c1051fbef707e5bba142f09243ed"
summary: >-
    Zero-dependency RFC 8259 --json schemas across all six git-semver subcommands plus Conventional Commits changelog range resolution and Markdown/JSON rendering.
provenance:
  extracted: 0.93
  inferred: 0.07
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T21:07:35Z
updated: 2026-12-14T23:02:07Z
---

# Structured `--json` Output & Changelog Generation

`git-semver` provides machine-readable `--json` output across all six subcommands (`parse`, `bump`, `current`, `next`, `tag`, and `changelog`) and generates release notes via `git-semver changelog`, implemented in [[modules/json]] and [[modules/changelog]] with range inspection in [[modules/git]] (`src/git/changelog.rs`) and shared parsing in [[modules/commits]] for [[references/wo-006-json-and-changelog]].

## Key Ideas

### Zero-Dependency RFC 8259 Serialization & Error Contract
- **Compact deterministic objects:** Every valid `--json` invocation prints a single compact JSON object terminated by one `\n` to `stdout`, emits empty `stderr`, and exits `0`, preserving fixed field order across runs without external crates.
- **Full control-character & Unicode escaping:** String serialization in [[modules/json]] escapes `"` (`\"`), `\` (`\\`), `\u{0008}` (`\b`), `\u{000C}` (`\f`), `\n` (`\n`), `\r` (`\r`), `\t` (`\t`), and remaining ASCII control characters `U+0000..=U+001F` as lowercase `\u00xx`, while passing valid non-control UTF-8 characters through verbatim.
- **No JSON error payloads:** On any failure (invalid flags, invalid SemVer or `--pre`/`--build` identifiers, invalid `--from`/`--to` refs, dirty tree, no bump, existing tag, or non-Git repo), `git-semver` emits `0` bytes to `stdout`, prints `error: ...` to `stderr`, and exits non-zero.
- **Boolean flag strictness:** `--json` is accepted in any flag/argument position across all subcommands, while `--json=...` (such as `--json=true`) and duplicate `--json` flags are rejected.

### Subcommand `--json` Output Schemas
- **`parse <version> --json`:** `{"version":<str>,"major":<u64>,"minor":<u64>,"patch":<u64>,"prerelease":<str|null>,"build":<str|null>}` (`version` omits leading `v`; `prerelease` omits `-`; `build` omits `+`).
- **`bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] --json`:** `{"version":<str>,"bump":"major"|"minor"|"patch","prerelease":<str|null>,"build":<str|null>}`.
- **`current [--repo <path>] --json`:** `{"version":<str>}` (`"0.0.0"` on untagged or unborn-`HEAD` repositories).
- **`next [--repo <path>] [--pre <id>] [--build <meta>] --json`:** `{"current":<str>,"next":<str>,"bump":"major"|"minor"|"patch"|null}` (`"next"` equals `"current"` when `"bump"` is `null`).
- **`tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] --json`:** `{"tag":<str>,"version":<str>,"dry_run":<bool>,"kind":"annotated"|"lightweight"}`, preserving all five pre-flight guardrails from [[concepts/git-tag-creation]].
- **`changelog [--repo <path>] [--from <ref>] [--to <ref>] --json`:** `{"from":<str|null>,"to":<str>,"breaking":[...],"features":[...],"fixes":[...]}`, where each entry is `{"hash":<40-char-sha>,"scope":<str|null>,"description":<str>}`.

### `changelog` Range Resolution & Classification
- **Ref validation & option-injection defense:** [[modules/main]] and [[modules/git]] (`src/git/changelog.rs`) reject empty values, space-separated values starting with `-`, any `--from`/`--to` value starting with `-` (even via `=`), and NUL bytes before invoking `git`, while clearing `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`.
- **Unborn `HEAD`, `--to`, and `--from` resolution:**
  - Unborn `HEAD` with neither `--from` nor `--to` succeeds with `from: null`, `to: "HEAD"`, and empty sections (`0` bytes in Markdown mode; empty arrays in JSON).
  - `--to` defaults to `"HEAD"` and resolves via `git rev-parse --verify --quiet <to>^{commit}` (failing on explicit `--to HEAD` in an unborn repo or nonexistent refs).
  - Explicit `--from <ref>` resolves via `rev-parse --verify --quiet <from>^{commit}`, preserves the user string in `"from"`, and traverses `<from_oid>..<to_oid>`.
  - Omitted `--from` invokes `discover_highest_tag_from(repo, &to_oid)` ([[concepts/git-tag-discovery]]); if a reachable SemVer tag exists, `"from"` records the raw tag name and traverses `refs/tags/<tag>..<to_oid>`, otherwise `"from"` is `null` and traversal runs over `<to_oid>` from the start of history.
- **Record framing & lossy decoding:** `git log --format=%H%x1f%B%x00 <rev_spec> --` pairs 40-character hashes with full messages; the parser splits on `0x00`, strips `\r\n` or `\n` emitted by `git log` after each NUL terminator, splits on the first `0x1f`, and decodes lossily via `String::from_utf8_lossy`.
- **Single-bucket grouping (`Changelog::from_commits`):** Reuses `commits::parse_commit` ([[concepts/conventional-commits]]) so each commit lands in at most one section in reverse-chronological `git log` order:
  1. `breaking` (`## Breaking Changes`): any valid Conventional Commit with `!:` or a trailing `BREAKING CHANGE: ` / `BREAKING-CHANGE: ` footer (including non-`feat`/`fix` types like `chore`), using the header description.
  2. `features` (`## Features`): non-breaking `feat` commits.
  3. `fixes` (`## Bug Fixes`): non-breaking `fix` commits.
  4. Ignored: non-breaking `chore`, `docs`, `refactor`, etc., and non-conventional commits (even with `BREAKING CHANGE:` footers).
- **Markdown rendering:** Emits only non-empty sections in fixed order (`## Breaking Changes`, `## Features`, `## Bug Fixes`), separated by one blank line (`\n\n`) with no `# Changelog` title, formatting bullets as `- **<scope>:** <description> (<7-char-hash>)` or `- <description> (<7-char-hash>)`, and emitting `0` bytes (`CliOutput::Raw`) when all sections are empty.
- Reusing `discover_highest_tag_from` and `commits::parse_commit` guarantees `changelog` shares identical tag-precedence and breaking-change semantics with `current`, `next`, and `tag`. ^[inferred]

### Self-Hosting Release Automation Consumers (`WO-007` & `WO-008`)
- `tools/release.sh` and `workflows/release.yml` ([[modules/release]], [[concepts/release-automation]]) consume these contracts directly via `jq` and Markdown composition:
  - `workflows/release.yml`'s `plan-and-tag` job queries `git-semver next --json` first (checking `.bump` and `.next`, cleanly skipping with `should_release=false` when `bump == null`) before invoking `tools/release.sh --dry-run` and `tools/release.sh` with `CI=true`.
  - `tools/release.sh` queries `next --repo ... --json` (reading `.current` and `.bump`, failing if `bump` is `null`) and `tag --repo ... --dry-run --json` / `tag --repo ... --json` (reading `.tag`, `.version`, and `.kind`).
  - `tools/release.sh` invokes `changelog --repo ...` *before* local tag creation so `<previous-winning-tag>..HEAD` populates `RELEASE_NOTES.md` (`# Release <tag>\n\n<changelog>` when non-empty, or `# Release <tag>` when empty), which `plan-and-tag` uploads as `release-notes` for `build-matrix` and `publish-release`.

## History
- Prior to `WO-008` (`2026-12-14`, replaced by `workflows/release.yml` delegating `RELEASE_NOTES.md` generation to `tools/release.sh`): the copy-ready GitHub Actions workflow template in `docs/RELEASE.md` invoked `git-semver changelog --to "$TAG"` inline after `v*` tag push.

## Open Questions
- None currently open for `WO-006`; template customization, commit URLs, and writing `CHANGELOG.md` directly remain explicit non-goals. ^[inferred]

## Related
- [[modules/json]] — RFC 8259 string escaping and per-subcommand JSON renderers
- [[modules/changelog]] — `Changelog` / `ChangelogEntry` grouping and Markdown formatter
- [[modules/git]] — `src/git/changelog.rs` range resolution, `discover_highest_tag_from`, and `TagResult`
- [[modules/commits]] — `ParsedCommit` and `parse_commit` shared by `next`, `tag`, and `changelog`
- [[modules/main]] — `changelog` argument parsing, `CliOutput::Raw`, and `--json` dispatch
- [[modules/release]] — self-hosting `tools/release.sh` consumer of `next --json`, `tag --json`, and `changelog`
- [[concepts/cli-architecture]] — zero-dependency CLI contract and validation rules
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 grammar and breaking-change detection
- [[concepts/git-tag-discovery]] — winning SemVer tag selection relative to `--to`
- [[concepts/git-tag-creation]] — `TagResult` returned by `create_tag` for `tag --json`
- [[concepts/release-automation]] — self-hosting release pipeline and `RELEASE_NOTES.md` generation
- [[references/wo-006-json-and-changelog]] — Work Order `WO-006` specification and merge summary
- [[references/wo-007-release-automation]] — Work Order `WO-007` self-hosting release script and CI template
- [[references/wo-008-github-main-release-action]] — Work Order `WO-008` unifying `next --json` gating and `tools/release.sh` notes generation in `workflows/release.yml`

## Sources
- `docs/work-orders/WO-006-json-and-changelog.md`
- `docs/work-orders/WO-007-release-automation.md`
- `docs/work-orders/WO-008-github-main-release-action.md`
- `src/json.rs` (commit `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `src/changelog.rs` (commit `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `src/git/changelog.rs`
- `src/commits.rs`
- `src/main.rs`
- `tools/release.sh`
- `workflows/release.yml`
- `docs/RELEASE.md`
- `tests/changelog_cli.rs`
- `tests/acceptance/wo_006_json_and_changelog.sh`
