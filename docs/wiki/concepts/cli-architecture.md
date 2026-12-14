---
title: >-
    Zero-Dependency Modular CLI Architecture
category: concepts
tags: [rust, cli, architecture, zero-dependencies]
aliases: [CLI Architecture, zero-dependency-rust-cli]
relationships:
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[references/wo-004-prerelease-and-build]]"
    type: derived_from
  - target: "[[references/wo-005-tag-command]]"
    type: derived_from
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[concepts/git-tag-creation]]"
    type: uses
  - target: "[[concepts/conventional-commits]]"
    type: uses
  - target: "[[concepts/structured-json-and-changelog]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/commits]]"
    type: related_to
  - target: "[[modules/json]]"
    type: related_to
  - target: "[[modules/changelog]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
  - "repo:git-semver/docs/work-orders/WO-004-prerelease-and-build.md"
  - "repo:git-semver/commit/59c994967c357f58fdd13f6ea9ff54cf9acb4239"
  - "repo:git-semver/docs/work-orders/WO-005-tag-command.md"
  - "repo:git-semver/commit/723437ddbb83ad8f181d2b18e9cc0a82b2d839a7"
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
summary: >-
    Zero-dependency Rust 2021 modular layout separating a thin CLI entrypoint (src/main.rs) from SemVer, Git, Commits, Changelog, and JSON modules under 500 lines.
provenance:
  extracted: 0.92
  inferred: 0.08
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T21:07:35Z
---

# Zero-Dependency Modular CLI Architecture

`git-semver` follows a zero-dependency, modular Rust 2021 architecture defined in ADR-001 and realized across [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], [[references/wo-004-prerelease-and-build]], [[references/wo-005-tag-command]], and [[references/wo-006-json-and-changelog]], isolating domain, serialization, and subprocess modules ([[concepts/semver-2-0-0-core]], [[concepts/git-tag-discovery]], [[concepts/git-tag-creation]], [[concepts/conventional-commits]], [[concepts/structured-json-and-changelog]]) from the thin CLI layer in [[modules/main]].

## Key Ideas

### Zero External Dependencies (`std`-Only)
- `Cargo.toml` defines package and binary `git-semver` (`0.1.0`, Rust edition `2021`) with `[dependencies]` strictly empty (`Cargo.lock` records only the single `git-semver` package).
- All CLI parsing, SemVer parsing/formatting, Conventional Commits parsing, RFC 8259 JSON escaping/serialization ([[modules/json]]), Markdown changelog rendering ([[modules/changelog]]), and Git subprocess invocations (`std::process::Command` in [[modules/git]], clearing ambient `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`) rely exclusively on Rust `std`, eliminating supply-chain bloat and keeping offline builds fast.

### Thin Entrypoint & `< 500` Line Module Boundary
- `src/main.rs` ([[modules/main]], `497` lines) owns only argument collection, flag/subcommand dispatch, `CliOutput` (`Line`/`Raw`) vs. `stderr` output formatting, and `ExitCode` mapping.
- Core logic lives in focused sibling modules under `src/`—`src/semver/` ([[modules/semver]], `src/semver/mod.rs` at `433` lines + `src/semver/tests.rs` at `229` lines), `src/commits.rs` ([[modules/commits]], `369` lines), `src/changelog.rs` ([[modules/changelog]], `230` lines), `src/json.rs` ([[modules/json]], `302` lines), and `src/git/` ([[modules/git]], `src/git/mod.rs` at `350` lines, `src/git/tag.rs` at `139` lines, `src/git/changelog.rs` at `115` lines, `src/git/tests.rs` at `294` lines, `src/git/tag_tests.rs` at `310` lines, and `src/git/changelog_tests.rs` at `176` lines)—keeping every source file strictly below `500` lines.
- Partitioning black-box CLI integration tests across `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), `tests/tag_cli.rs` (`475` lines), and `tests/changelog_cli.rs` (`468` lines) keeps every test file and source module below the `500`-line ceiling. ^[inferred]

### Scriptable I/O & Strict CLI Validation Contract
- **Supported commands:** `--help` / `-h`, `--version` / `-V` (`git-semver <CARGO_PKG_VERSION>`), `current [--repo <path>] [--json]`, `next [--repo <path>] [--pre <id>] [--build <meta>] [--json]`, `tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] [--json]`, `changelog [--repo <path>] [--from <ref>] [--to <ref>] [--json]`, `parse <version> [--json]`, and `bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] [--json]` (flags in any position relative to ordered positionals).
- **Shared flag parsing (`FlagSpec`, `parse_flag_value`, `parse_opt_flag`, `parse_ref_flag`, `parse_bool_flag`, & `try_parse_bump_option`):** `current`, `next`, `tag`, `changelog`, `parse`, and `bump` share flag extraction in `src/main.rs`. Space-separated `--pre <val>`, `--build <val>`, `--prefix <val>`, `--from <val>`, and `--to <val>` reject values starting with `-` as missing values, while `parse_ref_flag` additionally rejects any `--from` or `--to` value starting with `-` (even via `=`) or containing `\0` to prevent `git` option injection. Only `--prefix` permits empty values (`--prefix ""` / `--prefix=""`) to produce bare SemVer tags; boolean flags (`--lightweight`, `--allow-dirty`, `--dry-run`, `--json`) reject `=` forms (`--dry-run=true`, `--json=true`) and duplicates.
- **Up-front option validation:** `next` and `tag` validate `--pre`/`--build` before touching Git, and `changelog` validates `--from`/`--to` syntax before running `git`.
- **Clean stream separation:** Valid invocations emit canonical SemVer, tag name, compact `\n`-terminated JSON (`--json`), or Markdown changelog (`0` bytes via `CliOutput::Raw` when empty) to `stdout` with empty `stderr` and exit `0`; invalid invocations always emit `0` bytes to `stdout`, print `error: <message>` to `stderr`, and exit non-zero (never emitting JSON error objects).
- **Fail-closed argument validation:** Missing commands, unknown subcommands, non-UTF-8 arguments, missing or extra positionals, duplicate/empty value flags, duplicate boolean flags, and unexpected flags (including subcommand `--help`/`-h`, `--xml`, `--all-tags`, `--json=true`, `--force`, `--sign`) all fail deterministically. Legacy `--json` rejection assertions in `tests/cli.rs`, `tests/prerelease_cli.rs`, `tests/tag_cli.rs`, and `tests/acceptance/wo_001`–`wo_005` were updated in `WO-006` to test `--xml` so unknown-flag coverage remains intact.

### Three-Layer Verification & Per-UID Builds
- **Unit tests** (`src/semver/tests.rs`, `src/commits.rs`, `src/changelog.rs`, `src/json.rs`, `src/git/tests.rs`, `src/git/tag_tests.rs`, `src/git/changelog_tests.rs`): validate SemVer parsing/precedence/bumping, Conventional Commits parsing/aggregation, changelog grouping/rendering, RFC 8259 JSON escaping/schemas, read-only Git discovery/range resolution, and local tag pre-flight checks/creation.
- **Rust integration tests** (`tests/cli.rs`, `tests/prerelease_cli.rs`, `tests/tag_cli.rs`, `tests/changelog_cli.rs`): execute the compiled `git-semver` binary via `env!("CARGO_BIN_EXE_git-semver")` across valid/invalid CLI matrices, `--json` schemas, `changelog` ranges, flag permutations, and `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` pollution checks.
- **Black-box acceptance tests** (`tests/acceptance/wo_001_semver_core_cli.sh` at `251` lines; `tests/acceptance/wo_002_git_tag_discovery.sh` at `339` lines; `tests/acceptance/wo_003_conventional_commits.sh` at `509` lines; `tests/acceptance/wo_004_prerelease_and_build.sh` at `425` lines; `tests/acceptance/wo_005_tag_command.sh` at `654` lines; `tests/acceptance/wo_006_json_and_changelog.sh` at `648` lines): run the built binary inside isolated `mktemp -d` Git repositories without mutating the workspace clone.
- `./scripts/verify.sh` enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Open Questions
- `src/main.rs` is at `497` lines after `WO-006`; any future CLI additions beyond the core feature set would require extracting argument parsers into a `src/cli.rs` or `src/args.rs` module to stay under `500` lines. ^[inferred]

## Related
- [[modules/main]] — thin CLI entrypoint implementation
- [[modules/semver]] — pure SemVer 2.0.0 domain module
- [[modules/git]] — Git repository inspection, tag discovery, commit-range, changelog context, and local tag-creation module
- [[modules/commits]] — Conventional Commits 1.0.0 parser and bump aggregator
- [[modules/changelog]] — changelog grouping and Markdown rendering module
- [[modules/json]] — zero-dependency RFC 8259 JSON serialization module
- [[concepts/semver-2-0-0-core]] — SemVer 2.0.0 rules enforced behind the CLI
- [[concepts/git-tag-discovery]] — Git tag discovery and tie-breaking semantics
- [[concepts/git-tag-creation]] — pre-flight safety guardrails and deterministic local tag creation
- [[concepts/conventional-commits]] — Conventional Commits parsing and `next` version calculation
- [[concepts/structured-json-and-changelog]] — `--json` output schemas and `changelog` subcommand model
- [[references/wo-001-semver-core-cli]] — WO-001 scope and initial CLI baseline
- [[references/wo-002-git-tag-discovery]] — WO-002 scope adding `current`
- [[references/wo-003-conventional-commits]] — WO-003 scope adding `next` and `src/commits.rs`
- [[references/wo-004-prerelease-and-build]] — WO-004 scope adding `--pre`/`--build` and splitting `src/semver/`
- [[references/wo-005-tag-command]] — WO-005 scope adding `tag`, `FlagSpec`, and `src/git/tag.rs`
- [[references/wo-006-json-and-changelog]] — WO-006 scope adding `--json` and `changelog`

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/work-orders/WO-005-tag-command.md`
- `docs/work-orders/WO-006-json-and-changelog.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `Cargo.toml`
- `Cargo.lock`
- `src/main.rs`
- `src/semver/mod.rs`
- `src/semver/tests.rs`
- `src/commits.rs`
- `src/changelog.rs`
- `src/json.rs`
- `src/git/mod.rs`
- `src/git/tests.rs`
- `src/git/tag.rs`
- `src/git/tag_tests.rs`
- `src/git/changelog.rs`
- `src/git/changelog_tests.rs`
- `tests/cli.rs`
- `tests/prerelease_cli.rs`
- `tests/tag_cli.rs`
- `tests/changelog_cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `tests/acceptance/wo_003_conventional_commits.sh`
- `tests/acceptance/wo_004_prerelease_and_build.sh`
- `tests/acceptance/wo_005_tag_command.sh`
- `tests/acceptance/wo_006_json_and_changelog.sh`
- `scripts/verify.sh`
