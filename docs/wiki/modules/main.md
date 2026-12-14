---
title: >-
    Module: src/main.rs
category: modules
tags: [module, cli, rust, entrypoint]
aliases: [src/main.rs, cli entrypoint]
relationships:
  - target: "[[concepts/cli-architecture]]"
    type: implements
  - target: "[[modules/semver]]"
    type: uses
  - target: "[[modules/git]]"
    type: uses
  - target: "[[modules/commits]]"
    type: uses
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
sources:
  - "repo:git-semver/src/main.rs"
  - "repo:git-semver/tests/cli.rs"
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
summary: >-
    Thin CLI entrypoint in src/main.rs (172 lines) dispatching current, next, parse, and bump with shared --repo validation and stdout/stderr exit mapping.
provenance:
  extracted: 0.90
  inferred: 0.10
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T17:39:00Z
---

# Module: src/main.rs

`src/main.rs` (`172` lines) is the thin CLI entrypoint implementing [[concepts/cli-architecture]] for [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], and [[references/wo-003-conventional-commits]], delegating SemVer operations to [[modules/semver]], Git inspection to [[modules/git]], and Conventional Commits analysis to [[modules/commits]].

## Key Ideas

### Entrypoint & Error Mapping
- Declares `mod commits;`, `mod git;`, and `mod semver;`, importing `semver::{BumpKind, Version}` and `std::path::Path`.
- `collect_args()` reads `std::env::args_os().skip(1)` and converts each OS argument via `into_string()`, returning an explicit error (`"argument is not valid UTF-8"`) on non-UTF-8 inputs rather than silently performing lossy conversion.
- `main() -> ExitCode` chains `collect_args().and_then(|args| run(&args))`, printing `Ok(output)` to `stdout` (`ExitCode::SUCCESS`) or `error: {err}` to `stderr` (`ExitCode::FAILURE`).

### Dispatch & Shared `--repo` Validation (`run` & `parse_repo_arg`)
- Pattern-matches the argument slice `args` across:
  - `[]`: fails with `"missing command; run 'git-semver --help' for usage"`.
  - `["--help" | "-h"]`: returns the `USAGE` constant listing `current [--repo <path>]`, `next [--repo <path>]`, `parse`, `bump`, `-h`/`--help`, and `-V`/`--version`.
  - `["--version" | "-V"]`: returns `git-semver <CARGO_PKG_VERSION>` (`git-semver 0.1.0` from `Cargo.toml`).
  - `current` and `next`: both delegate flag parsing to the shared `parse_repo_arg(cmd: &str, args: &[String])` helper (renamed from `parse_current_repo` in `WO-003`), which accepts optional `--repo <path>` or `--repo=<path>` (defaulting to `.`) and rejects duplicate `--repo` flags, missing or empty `--repo` values, any `-`-prefixed unexpected flags (including `--help`/`-h`), and extra positional arguments with command-scoped error messages.
  - `current` calls `git::current_version(repo)`.
  - `next` calls `git::release_context(repo)` and passes `&ctx.commits` to `commits::highest_bump`; if `Some(kind)` is returned, it calls `ctx.current_version.bump(kind)` (propagating overflow errors), otherwise it prints `ctx.current_version` unchanged.
  - `parse`: requires exactly one `<version>` argument; rejects `--`-prefixed flag strings before calling `Version::parse`, and uses `find_unexpected_flag` on extra-argument slices so unexpected `--` flags surface before arity errors.
  - `bump`: requires `<major|minor|patch> <version>`; rejects `--`-prefixed flags in either slot (and `-`-prefixed single-argument forms like `bump -h`), parses `BumpKind` then `Version`, and runs `version.bump(kind)`.
  - Leading-`-` unknown flags (or extra arguments after `--help`/`-h`/`--version`/`-V`) and unknown subcommands emit explicit diagnostics referencing `--help`.
- Note: for `parse <arg>` with a single leading hyphen (e.g., `-1.2.3`), `run` delegates to `Version::parse`, which rejects it as an invalid core version rather than an unexpected flag; only `--` triggers the unexpected-flag check in the 2-arg `parse` arm. ^[inferred]

### Verification Coverage
- Exercised end-to-end as a compiled binary in `tests/cli.rs` (`487` lines) and acceptance scripts `tests/acceptance/wo_001_semver_core_cli.sh` (`251` lines), `tests/acceptance/wo_002_git_tag_discovery.sh` (`339` lines), and `tests/acceptance/wo_003_conventional_commits.sh` (`509` lines), verifying exit codes, `stdout` exactness, and empty-`stdout`/`error: ...`-on-`stderr` failure guarantees.

## Open Questions
- How future flags (`--pre`/`--build` in `WO-004`, `--json` in `WO-006`) will extend `run()` dispatch without bloating `src/main.rs` past the `500`-line cap.

## Related
- [[concepts/cli-architecture]] — architectural constraints and I/O contract enforced here
- [[concepts/conventional-commits]] — Conventional Commits and `next` calculation semantics
- [[modules/semver]] — domain module invoked by `parse`, `bump`, and `next`
- [[modules/git]] — read-only Git tag and commit-range module invoked by `current` and `next`
- [[modules/commits]] — Conventional Commits parser and bump aggregator invoked by `next`
- [[references/wo-001-semver-core-cli]] — work order specifying the initial CLI surface
- [[references/wo-002-git-tag-discovery]] — work order adding the `current` subcommand
- [[references/wo-003-conventional-commits]] — work order adding the `next` subcommand

## Sources
- `src/main.rs` (commits `44b6b6063c35a3214a08b6a60632098d682f644a`, `8dd3a7f57cfe5c9b655b41e887dd5acad5749303`, `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `tests/cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `tests/acceptance/wo_003_conventional_commits.sh`
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
