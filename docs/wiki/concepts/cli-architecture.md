---
title: >-
    Zero-Dependency Modular CLI Architecture
category: concepts
tags: [rust, cli, architecture, zero-dependencies]
aliases: [CLI Architecture, zero-dependency-rust-cli]
relationships:
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
summary: >-
    Zero-dependency Rust 2021 modular layout separating a thin CLI entrypoint (src/main.rs) from pure domain logic (src/semver.rs) with strict stdout/stderr contracts.
provenance:
  extracted: 0.85
  inferred: 0.15
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-13
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T00:01:18Z
---

# Zero-Dependency Modular CLI Architecture

`git-semver` follows a zero-dependency, modular Rust 2021 architecture defined in ADR-001 and realized in [[references/wo-001-semver-core-cli]], isolating pure domain modules such as [[concepts/semver-2-0-0-core]] from the thin CLI layer in [[modules/main]].

## Key Ideas

### Zero External Dependencies (`std`-Only)
- `Cargo.toml` defines package and binary `git-semver` (`0.1.0`, Rust edition `2021`) with `[dependencies]` strictly empty (`Cargo.lock` records only the single `git-semver` package).
- All CLI parsing, SemVer parsing/formatting, and planned Git subprocess calls (`std::process::Command` in WO-002/WO-003) rely exclusively on Rust `std`, eliminating supply-chain bloat and keeping offline builds fast.

### Thin Entrypoint & `< 500` Line Module Boundary
- `src/main.rs` ([[modules/main]], `119` lines) owns only argument collection, subcommand dispatch, `stdout`/`stderr` output formatting, and `ExitCode` mapping.
- Core logic lives in focused sibling modules under `src/`—starting with `src/semver.rs` ([[modules/semver]], `492` lines)—with every modified source file capped under `500` lines.
- Because `src/semver.rs` already sits at `492` lines with its unit tests included, keeping black-box CLI integration tests in `tests/cli.rs` (`166` lines) keeps source files well below the size ceiling. ^[inferred]

### Scriptable I/O & Strict CLI Validation Contract
- **Supported WO-001 commands:** `--help` / `-h`, `--version` / `-V` (`git-semver <CARGO_PKG_VERSION>`), `parse <version>`, and `bump <major|minor|patch> <version>`.
- **Clean stream separation:** Valid invocations write canonical output to `stdout` with empty `stderr` and exit `0` (`ExitCode::SUCCESS`); invalid invocations write `error: <message>` to `stderr` with empty `stdout` and exit non-zero (`ExitCode::FAILURE`).
- **Fail-closed argument validation:** Missing commands, unknown subcommands, non-UTF-8 arguments, missing or extra positional arguments, and unexpected flags (e.g., `--unknown`, `--json`, `--pre`) all fail deterministically. Checking flag prefixes before parsing positional values prevents flag typos from emitting misleading SemVer parse errors. ^[inferred]

### Three-Layer Verification & Per-UID Builds
- **Unit tests** (`src/semver.rs`): validate parsing edge cases, SemVer precedence/hashing invariants, `eq_exact`, bumping transitions, and `u64` overflow handling.
- **Rust integration tests** (`tests/cli.rs`): execute the compiled `git-semver` binary via `env!("CARGO_BIN_EXE_git-semver")` across valid/invalid CLI matrices.
- **Black-box acceptance tests** (`tests/acceptance/wo_001_semver_core_cli.sh`, `251` lines): run the built binary inside an isolated `mktemp -d` Git repository without mutating the workspace clone.
- `./scripts/verify.sh` enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Open Questions
- How future sibling modules (`git`, `conventional commits`) will share CLI error formatting and optional flags (such as `--json`) without bloating `src/main.rs`.

## Related
- [[modules/main]] — thin CLI entrypoint implementation
- [[modules/semver]] — pure SemVer 2.0.0 domain module
- [[concepts/semver-2-0-0-core]] — SemVer 2.0.0 rules enforced behind the CLI
- [[references/wo-001-semver-core-cli]] — WO-001 scope and deferred commands

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `Cargo.toml`
- `Cargo.lock`
- `src/main.rs`
- `tests/cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `scripts/verify.sh`
