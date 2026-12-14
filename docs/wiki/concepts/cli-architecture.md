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
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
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
summary: >-
    Zero-dependency Rust 2021 modular layout separating a thin CLI entrypoint (src/main.rs) from SemVer, Git, and Conventional Commits modules under a strict 500-line cap.
provenance:
  extracted: 0.91
  inferred: 0.09
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T19:53:00Z
---

# Zero-Dependency Modular CLI Architecture

`git-semver` follows a zero-dependency, modular Rust 2021 architecture defined in ADR-001 and realized across [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], and [[references/wo-004-prerelease-and-build]], isolating domain and subprocess modules ([[concepts/semver-2-0-0-core]], [[concepts/git-tag-discovery]], [[concepts/conventional-commits]]) from the thin CLI layer in [[modules/main]].

## Key Ideas

### Zero External Dependencies (`std`-Only)
- `Cargo.toml` defines package and binary `git-semver` (`0.1.0`, Rust edition `2021`) with `[dependencies]` strictly empty (`Cargo.lock` records only the single `git-semver` package).
- All CLI parsing, SemVer parsing/formatting, Conventional Commits parsing, and Git subprocess invocations (`std::process::Command` in [[modules/git]], clearing ambient `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`) rely exclusively on Rust `std`, eliminating supply-chain bloat and keeping offline builds fast.

### Thin Entrypoint & `< 500` Line Module Boundary
- `src/main.rs` ([[modules/main]], `296` lines) owns only argument collection, flag/subcommand dispatch, `stdout`/`stderr` output formatting, and `ExitCode` mapping.
- Core logic lives in focused sibling modules under `src/`—`src/semver/` ([[modules/semver]], split in `WO-004` from `492`-line `src/semver.rs` into `src/semver/mod.rs` at `433` lines + `src/semver/tests.rs` at `229` lines), `src/commits.rs` ([[modules/commits]], `266` lines), and `src/git/` ([[modules/git]], split in `WO-003` from `439`-line `src/git.rs` into `src/git/mod.rs` at `294` lines + `src/git/tests.rs` at `294` lines)—keeping every source file strictly below `500` lines.
- Keeping black-box CLI integration tests partitioned across `tests/cli.rs` (`487` lines) and `tests/prerelease_cli.rs` (`432` lines) keeps every test file and source module well below the `500`-line ceiling. ^[inferred]

### Scriptable I/O & Strict CLI Validation Contract
- **Supported commands:** `--help` / `-h`, `--version` / `-V` (`git-semver <CARGO_PKG_VERSION>`), `current [--repo <path>]` (space or `=` form), `next [--repo <path>] [--pre <id>] [--build <meta>]` (flags in any order, space or `=` forms), `parse <version>`, and `bump <major|minor|patch> <version> [--pre <id>] [--build <meta>]` (flags in any position relative to ordered positionals).
- **Shared flag parsing (`parse_flag_value` & `try_parse_bump_option`):** `current`, `next`, and `bump` share flag-value extraction in `src/main.rs`. Space-separated `--pre <val>` / `--build <val>` reject values starting with `-` as missing values (preventing `--pre --build` or `--pre -h` from being misparsed as identifiers), while unambiguous `=` forms (`--pre=-`, `--build=-1`) permit leading-hyphen SemVer identifiers.
- **Up-front option validation:** `next` validates `--pre` and `--build` before invoking `git::release_context` so invalid identifiers fail deterministically even on unborn `HEAD` or zero-bump repositories.
- **Clean stream separation:** Valid invocations write canonical output (without leading `v`) to `stdout` with empty `stderr` and exit `0` (`ExitCode::SUCCESS`); invalid invocations write `error: <message>` to `stderr` with empty `stdout` and exit non-zero (`ExitCode::FAILURE`).
- **Fail-closed argument validation:** Missing commands, unknown subcommands, non-UTF-8 arguments, missing or extra positional arguments, duplicate/empty `--repo`, `--pre`, or `--build` flags across space and `=` forms, and unexpected flags (including `current --help`, `current --pre rc`, `next --help`, `next -h`, `bump --help`, `bump --repo .`, `parse --build 001 1.2.3`, and deferred flags like `--json`, `--all-tags`) all fail deterministically. Checking flag prefixes before parsing positional values prevents flag typos from emitting misleading SemVer parse errors. ^[inferred]

### Three-Layer Verification & Per-UID Builds
- **Unit tests** (`src/semver/tests.rs`, `src/commits.rs`, `src/git/tests.rs`): validate SemVer parsing/precedence/bumping, Conventional Commits header/footer parsing and aggregation, and read-only Git discovery/log parsing against isolated temporary directories.
- **Rust integration tests** (`tests/cli.rs`, `tests/prerelease_cli.rs`): execute the compiled `git-semver` binary via `env!("CARGO_BIN_EXE_git-semver")` across valid/invalid CLI matrices, flag permutations, working-directory defaults, and `GIT_DIR` environment pollution checks.
- **Black-box acceptance tests** (`tests/acceptance/wo_001_semver_core_cli.sh` at `251` lines; `tests/acceptance/wo_002_git_tag_discovery.sh` at `339` lines; `tests/acceptance/wo_003_conventional_commits.sh` at `509` lines; `tests/acceptance/wo_004_prerelease_and_build.sh` at `425` lines): run the built binary inside isolated `mktemp -d` Git repositories without mutating the workspace clone.
- `./scripts/verify.sh` enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Open Questions
- How upcoming capabilities (Git `tag` creation in `WO-005`, `--json`/`changelog` in `WO-006`) will extend `src/main.rs` (`296` lines) and `src/git/` while keeping every file under `500` lines.

## Related
- [[modules/main]] — thin CLI entrypoint implementation
- [[modules/semver]] — pure SemVer 2.0.0 domain module
- [[modules/git]] — read-only Git repository, tag discovery, and commit-range module
- [[modules/commits]] — Conventional Commits 1.0.0 parser and bump aggregator
- [[concepts/semver-2-0-0-core]] — SemVer 2.0.0 rules enforced behind the CLI
- [[concepts/git-tag-discovery]] — Git tag discovery and tie-breaking semantics
- [[concepts/conventional-commits]] — Conventional Commits parsing and `next` version calculation
- [[references/wo-001-semver-core-cli]] — WO-001 scope and initial CLI baseline
- [[references/wo-002-git-tag-discovery]] — WO-002 scope adding `current`
- [[references/wo-003-conventional-commits]] — WO-003 scope adding `next` and `src/commits.rs`
- [[references/wo-004-prerelease-and-build]] — WO-004 scope adding `--pre`/`--build` and splitting `src/semver/`

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `Cargo.toml`
- `Cargo.lock`
- `src/main.rs`
- `src/semver/mod.rs`
- `src/semver/tests.rs`
- `src/commits.rs`
- `src/git/mod.rs`
- `src/git/tests.rs`
- `tests/cli.rs`
- `tests/prerelease_cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `tests/acceptance/wo_003_conventional_commits.sh`
- `tests/acceptance/wo_004_prerelease_and_build.sh`
- `scripts/verify.sh`
