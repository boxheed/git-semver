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
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
sources:
  - "repo:git-semver/src/main.rs"
  - "repo:git-semver/tests/cli.rs"
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
summary: >-
    Thin CLI entrypoint in src/main.rs (119 lines) handling argument collection, subcommand dispatch, flag validation, and stdout/stderr exit mapping.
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

# Module: src/main.rs

`src/main.rs` (`119` lines) is the thin CLI entrypoint implementing [[concepts/cli-architecture]] for [[references/wo-001-semver-core-cli]] and delegating SemVer parsing and bumping to [[modules/semver]].

## Key Ideas

### Entrypoint & Error Mapping
- Declares `mod semver;` and imports `semver::{BumpKind, Version}`.
- `collect_args()` reads `std::env::args_os().skip(1)` and converts each OS argument via `into_string()`, returning an explicit error (`"argument is not valid UTF-8"`) on non-UTF-8 inputs rather than silently performing lossy conversion.
- `main() -> ExitCode` chains `collect_args().and_then(|args| run(&args))`, printing `Ok(output)` to `stdout` (`ExitCode::SUCCESS`) or `error: {err}` to `stderr` (`ExitCode::FAILURE`).

### Dispatch & Strict Argument Validation (`run`)
- Pattern-matches the argument slice `args` across:
  - `[]`: fails with `"missing command; run 'git-semver --help' for usage"`.
  - `["--help" | "-h"]`: returns the `USAGE` constant listing `parse`, `bump`, `-h`/`--help`, and `-V`/`--version`.
  - `["--version" | "-V"]`: returns `git-semver <CARGO_PKG_VERSION>` (`git-semver 0.1.0` from `Cargo.toml`).
  - `parse`: requires exactly one `<version>` argument; rejects `--`-prefixed flag strings before calling `Version::parse`, and uses `find_unexpected_flag` on extra-argument slices so unexpected `--` flags surface before arity errors.
  - `bump`: requires `<major|minor|patch> <version>`; rejects `--`-prefixed flags in either slot (and `-`-prefixed single-argument forms like `bump -h`), parses `BumpKind` then `Version`, and runs `version.bump(kind)`.
  - Leading-`-` unknown flags (or extra arguments after `--help`/`-h`/`--version`/`-V`) and unknown subcommands emit explicit diagnostics referencing `--help`.
- Note: for `parse <arg>` with a single leading hyphen (e.g., `-1.2.3`), `run` delegates to `Version::parse`, which rejects it as an invalid core version rather than an unexpected flag; only `--` triggers the unexpected-flag check in the 2-arg `parse` arm. ^[inferred]

### Verification Coverage
- Exercised end-to-end as a compiled binary in `tests/cli.rs` (`166` lines) and `tests/acceptance/wo_001_semver_core_cli.sh` (`251` lines), verifying exit codes, `stdout` exactness, and empty-`stdout`/non-empty-`stderr` failure guarantees.

## Open Questions
- How `run()` dispatch should be structured once WO-002 and WO-003 add repository-aware commands and flags without exceeding the `500`-line file cap or making `run` deeply nested.

## Related
- [[concepts/cli-architecture]] — architectural constraints and I/O contract enforced here
- [[modules/semver]] — domain module invoked by `parse` and `bump`
- [[references/wo-001-semver-core-cli]] — work order specifying the minimal CLI surface

## Sources
- `src/main.rs` (commit `44b6b6063c35a3214a08b6a60632098d682f644a`)
- `tests/cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `docs/work-orders/WO-001-semver-core-cli.md`
