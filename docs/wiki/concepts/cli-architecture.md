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
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
summary: >-
    Zero-dependency Rust 2021 modular layout separating a thin CLI entrypoint (src/main.rs) from SemVer and Git subprocess modules (src/semver.rs, src/git.rs) with strict stdout/stderr contracts.
provenance:
  extracted: 0.88
  inferred: 0.12
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-13
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T00:29:27Z
---

# Zero-Dependency Modular CLI Architecture

`git-semver` follows a zero-dependency, modular Rust 2021 architecture defined in ADR-001 and realized in [[references/wo-001-semver-core-cli]] and [[references/wo-002-git-tag-discovery]], isolating domain and subprocess modules ([[concepts/semver-2-0-0-core]], [[concepts/git-tag-discovery]]) from the thin CLI layer in [[modules/main]].

## Key Ideas

### Zero External Dependencies (`std`-Only)
- `Cargo.toml` defines package and binary `git-semver` (`0.1.0`, Rust edition `2021`) with `[dependencies]` strictly empty (`Cargo.lock` records only the single `git-semver` package).
- All CLI parsing, SemVer parsing/formatting, and Git subprocess invocations (`std::process::Command` in [[modules/git]], clearing ambient `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`) rely exclusively on Rust `std`, eliminating supply-chain bloat and keeping offline builds fast.

### Thin Entrypoint & `< 500` Line Module Boundary
- `src/main.rs` ([[modules/main]], `161` lines) owns only argument collection, subcommand dispatch, `stdout`/`stderr` output formatting, and `ExitCode` mapping.
- Core logic lives in focused sibling modules under `src/`—`src/semver.rs` ([[modules/semver]], `492` lines) and `src/git.rs` ([[modules/git]], `439` lines)—with every modified source file capped under `500` lines.
- Keeping black-box CLI integration tests in `tests/cli.rs` (`381` lines) keeps `src/main.rs` and `src/semver.rs` well below the size ceiling. ^[inferred]

### Scriptable I/O & Strict CLI Validation Contract
- **Supported commands:** `--help` / `-h`, `--version` / `-V` (`git-semver <CARGO_PKG_VERSION>`), `current [--repo <path>]` (or `--repo=<path>`), `parse <version>`, and `bump <major|minor|patch> <version>`.
- **Clean stream separation:** Valid invocations write canonical output (without leading `v`) to `stdout` with empty `stderr` and exit `0` (`ExitCode::SUCCESS`); invalid invocations write `error: <message>` to `stderr` with empty `stdout` and exit non-zero (`ExitCode::FAILURE`).
- **Fail-closed argument validation:** Missing commands, unknown subcommands, non-UTF-8 arguments, missing or extra positional arguments, duplicate/empty `--repo` flags, and unexpected flags (including `current --help` / `current -h` per top-level-only help handling, and unimplemented flags like `--unknown`, `--json`, `--all-tags`) all fail deterministically. Checking flag prefixes before parsing positional values prevents flag typos from emitting misleading SemVer parse errors. ^[inferred]

### Three-Layer Verification & Per-UID Builds
- **Unit tests** (`src/semver.rs`, `src/git.rs`): validate SemVer parsing/precedence/bumping and read-only Git discovery (unborn `HEAD`, bare repos, detached `HEAD`, non-UTF-8/non-SemVer tags, build-metadata tie-breaking) against isolated temporary directories.
- **Rust integration tests** (`tests/cli.rs`): execute the compiled `git-semver` binary via `env!("CARGO_BIN_EXE_git-semver")` across valid/invalid CLI matrices, working-directory defaults, and `GIT_DIR` environment pollution checks.
- **Black-box acceptance tests** (`tests/acceptance/wo_001_semver_core_cli.sh` at `251` lines; `tests/acceptance/wo_002_git_tag_discovery.sh` at `339` lines): run the built binary inside isolated `mktemp -d` Git repositories without mutating the workspace clone.
- `./scripts/verify.sh` enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Open Questions
- How future sibling modules (`conventional commits` in `WO-003`) will share `--repo <path>` parsing, Git error formatting, and optional flags (such as `--json`) without bloating `src/main.rs` or `src/git.rs`.

## Related
- [[modules/main]] — thin CLI entrypoint implementation
- [[modules/semver]] — pure SemVer 2.0.0 domain module
- [[modules/git]] — read-only Git repository and tag discovery module
- [[concepts/semver-2-0-0-core]] — SemVer 2.0.0 rules enforced behind the CLI
- [[concepts/git-tag-discovery]] — Git tag discovery and tie-breaking semantics
- [[references/wo-001-semver-core-cli]] — WO-001 scope and initial CLI baseline
- [[references/wo-002-git-tag-discovery]] — WO-002 scope adding `current`

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `Cargo.toml`
- `Cargo.lock`
- `src/main.rs`
- `src/git.rs`
- `tests/cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `scripts/verify.sh`
