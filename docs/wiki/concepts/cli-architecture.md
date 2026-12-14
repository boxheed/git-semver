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
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[concepts/git-tag-creation]]"
    type: uses
  - target: "[[concepts/conventional-commits]]"
    type: uses
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/commits]]"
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
summary: >-
    Zero-dependency Rust 2021 modular layout separating a thin CLI entrypoint (src/main.rs) from SemVer, Git, and Conventional Commits modules under a strict 500-line cap.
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
updated: 2026-12-14T20:42:53Z
---

# Zero-Dependency Modular CLI Architecture

`git-semver` follows a zero-dependency, modular Rust 2021 architecture defined in ADR-001 and realized across [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], [[references/wo-004-prerelease-and-build]], and [[references/wo-005-tag-command]], isolating domain and subprocess modules ([[concepts/semver-2-0-0-core]], [[concepts/git-tag-discovery]], [[concepts/git-tag-creation]], [[concepts/conventional-commits]]) from the thin CLI layer in [[modules/main]].

## Key Ideas

### Zero External Dependencies (`std`-Only)
- `Cargo.toml` defines package and binary `git-semver` (`0.1.0`, Rust edition `2021`) with `[dependencies]` strictly empty (`Cargo.lock` records only the single `git-semver` package).
- All CLI parsing, SemVer parsing/formatting, Conventional Commits parsing, and Git subprocess invocations (`std::process::Command` in [[modules/git]], clearing ambient `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`) rely exclusively on Rust `std`, eliminating supply-chain bloat and keeping offline builds fast.

### Thin Entrypoint & `< 500` Line Module Boundary
- `src/main.rs` ([[modules/main]], `374` lines) owns only argument collection, flag/subcommand dispatch, `stdout`/`stderr` output formatting, and `ExitCode` mapping.
- Core logic lives in focused sibling modules under `src/`—`src/semver/` ([[modules/semver]], split in `WO-004` from `492`-line `src/semver.rs` into `src/semver/mod.rs` at `433` lines + `src/semver/tests.rs` at `229` lines), `src/commits.rs` ([[modules/commits]], `266` lines), and `src/git/` ([[modules/git]], split in `WO-003` from `439`-line `src/git.rs` into `src/git/mod.rs` + `src/git/tests.rs`, and extended in `WO-005` to `src/git/mod.rs` at `335` lines, `src/git/tag.rs` at `123` lines, `src/git/tests.rs` at `294` lines, and `src/git/tag_tests.rs` at `291` lines)—keeping every source file strictly below `500` lines.
- Keeping black-box CLI integration tests partitioned across `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), and `tests/tag_cli.rs` (`475` lines) keeps every test file and source module well below the `500`-line ceiling. ^[inferred]

### Scriptable I/O & Strict CLI Validation Contract
- **Supported commands:** `--help` / `-h`, `--version` / `-V` (`git-semver <CARGO_PKG_VERSION>`), `current [--repo <path>]` (space or `=` form), `next [--repo <path>] [--pre <id>] [--build <meta>]` (flags in any order, space or `=` forms), `tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run]` (flags in any order), `parse <version>`, and `bump <major|minor|patch> <version> [--pre <id>] [--build <meta>]` (flags in any position relative to ordered positionals).
- **Shared flag parsing (`FlagSpec`, `parse_flag_value`, `parse_bool_flag`, & `try_parse_bump_option`):** `current`, `next`, `tag`, and `bump` share flag extraction in `src/main.rs`. Space-separated `--pre <val>`, `--build <val>`, and `--prefix <val>` reject values starting with `-` as missing values (preventing `--pre --build`, `--prefix --dry-run`, or `--prefix -h` from silently swallowing subsequent flags), while unambiguous `=` forms (`--pre=-`, `--build=-1`, `--prefix=-rel-`) pass CLI parsing (`--prefix=-rel-` is subsequently rejected by tag-name validation). Only `--prefix` permits empty values (`--prefix ""` / `--prefix=""`) to produce bare SemVer tags; boolean flags (`--lightweight`, `--allow-dirty`, `--dry-run`) take no value and reject `=` forms (`--dry-run=true`) as unexpected flags.
- **Up-front option validation:** Both `next` and `tag` validate `--pre` and `--build` before touching Git so invalid identifiers fail deterministically even on unborn `HEAD` or zero-bump repositories.
- **Clean stream separation:** Valid invocations write canonical SemVer output (without leading `v` for `parse`, `bump`, `current`, `next`) or the created/dry-run `<tag>` (including `<prefix>`, default `v`) to `stdout` with empty `stderr` and exit `0` (`ExitCode::SUCCESS`); invalid invocations write `error: <message>` to `stderr` with empty `stdout` and exit non-zero (`ExitCode::FAILURE`).
- **Fail-closed argument validation:** Missing commands, unknown subcommands, non-UTF-8 arguments, missing or extra positional arguments, duplicate/empty `--repo`, `--pre`, or `--build` flags across space and `=` forms, duplicate boolean flags or `--prefix` flags, and unexpected flags (including `current --help`, `current --pre rc`, `next --help`, `next -h`, `tag --help`, `tag -h`, `tag --force`, `tag --sign`, `next --dry-run`, `next --prefix v`, `bump --help`, `bump --repo .`, `parse --build 001 1.2.3`, and deferred flags like `--json`, `--all-tags`) all fail deterministically. Checking flag prefixes before parsing positional values prevents flag typos from emitting misleading SemVer parse errors. ^[inferred]

### Three-Layer Verification & Per-UID Builds
- **Unit tests** (`src/semver/tests.rs`, `src/commits.rs`, `src/git/tests.rs`, `src/git/tag_tests.rs`): validate SemVer parsing/precedence/bumping, Conventional Commits header/footer parsing and aggregation, read-only Git discovery/log parsing, and local tag pre-flight checks/creation against isolated temporary directories.
- **Rust integration tests** (`tests/cli.rs`, `tests/prerelease_cli.rs`, `tests/tag_cli.rs`): execute the compiled `git-semver` binary via `env!("CARGO_BIN_EXE_git-semver")` across valid/invalid CLI matrices, flag permutations, working-directory defaults, and `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` environment pollution checks.
- **Black-box acceptance tests** (`tests/acceptance/wo_001_semver_core_cli.sh` at `251` lines; `tests/acceptance/wo_002_git_tag_discovery.sh` at `339` lines; `tests/acceptance/wo_003_conventional_commits.sh` at `509` lines; `tests/acceptance/wo_004_prerelease_and_build.sh` at `425` lines; `tests/acceptance/wo_005_tag_command.sh` at `654` lines): run the built binary inside isolated `mktemp -d` Git repositories without mutating the workspace clone.
- `./scripts/verify.sh` enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Open Questions
- How upcoming capabilities (`--json` output and `changelog` subcommand in `WO-006`) will extend `src/main.rs` (`374` lines) while keeping every file under `500` lines.

## Related
- [[modules/main]] — thin CLI entrypoint implementation
- [[modules/semver]] — pure SemVer 2.0.0 domain module
- [[modules/git]] — Git repository inspection, tag discovery, commit-range, and local tag-creation module
- [[modules/commits]] — Conventional Commits 1.0.0 parser and bump aggregator
- [[concepts/semver-2-0-0-core]] — SemVer 2.0.0 rules enforced behind the CLI
- [[concepts/git-tag-discovery]] — Git tag discovery and tie-breaking semantics
- [[concepts/git-tag-creation]] — pre-flight safety guardrails and deterministic local tag creation
- [[concepts/conventional-commits]] — Conventional Commits parsing and `next` version calculation
- [[references/wo-001-semver-core-cli]] — WO-001 scope and initial CLI baseline
- [[references/wo-002-git-tag-discovery]] — WO-002 scope adding `current`
- [[references/wo-003-conventional-commits]] — WO-003 scope adding `next` and `src/commits.rs`
- [[references/wo-004-prerelease-and-build]] — WO-004 scope adding `--pre`/`--build` and splitting `src/semver/`
- [[references/wo-005-tag-command]] — WO-005 scope adding `tag`, `FlagSpec`, and `src/git/tag.rs`

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/work-orders/WO-005-tag-command.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `Cargo.toml`
- `Cargo.lock`
- `src/main.rs`
- `src/semver/mod.rs`
- `src/semver/tests.rs`
- `src/commits.rs`
- `src/git/mod.rs`
- `src/git/tests.rs`
- `src/git/tag.rs`
- `src/git/tag_tests.rs`
- `tests/cli.rs`
- `tests/prerelease_cli.rs`
- `tests/tag_cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `tests/acceptance/wo_003_conventional_commits.sh`
- `tests/acceptance/wo_004_prerelease_and_build.sh`
- `tests/acceptance/wo_005_tag_command.sh`
- `scripts/verify.sh`
