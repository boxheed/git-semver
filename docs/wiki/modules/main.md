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
  - target: "[[references/wo-004-prerelease-and-build]]"
    type: derived_from
  - target: "[[references/wo-005-tag-command]]"
    type: derived_from
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
sources:
  - "repo:git-semver/src/main.rs"
  - "repo:git-semver/tests/cli.rs"
  - "repo:git-semver/tests/prerelease_cli.rs"
  - "repo:git-semver/tests/tag_cli.rs"
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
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
    Thin CLI entrypoint in src/main.rs (374 lines) dispatching current, next, tag, parse, and bump with FlagSpec validation and --pre/--build support.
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

# Module: src/main.rs

`src/main.rs` (`374` lines) is the thin CLI entrypoint implementing [[concepts/cli-architecture]] for [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], [[references/wo-004-prerelease-and-build]], and [[references/wo-005-tag-command]], delegating SemVer operations to [[modules/semver]], Git inspection and tag creation to [[modules/git]], and Conventional Commits analysis to [[modules/commits]].

## Key Ideas

### Entrypoint & Error Mapping
- Declares `mod commits;`, `mod git;`, and `mod semver;`, importing `semver::{parse_build, parse_prerelease, BumpKind, BumpOptions, Version}`, `std::path::Path`, and `std::process::ExitCode`.
- `collect_args()` reads `std::env::args_os().skip(1)` and converts each OS argument via `into_string()`, returning an explicit error (`"argument is not valid UTF-8"`) on non-UTF-8 inputs rather than silently performing lossy conversion.
- `main() -> ExitCode` chains `collect_args().and_then(|args| run(&args))`, printing `Ok(output)` to `stdout` (`ExitCode::SUCCESS`) or `error: {err}` to `stderr` (`ExitCode::FAILURE`).

### Dispatch & Shared Flag Validation
- Pattern-matches the argument slice `args` across:
  - `[]`: fails with `"missing command; run 'git-semver --help' for usage"`.
  - `["--help" | "-h"]`: returns the `USAGE` constant listing `current [--repo <path>]`, `next [--repo <path>] [--pre <id>] [--build <meta>]`, `tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run]`, `parse <version>`, `bump <major|minor|patch> <version> [--pre <id>] [--build <meta>]`, `-h`/`--help`, and `-V`/`--version`.
  - `["--version" | "-V"]`: returns `git-semver <CARGO_PKG_VERSION>` (`git-semver 0.1.0` from `Cargo.toml`).
  - `FlagSpec` & `parse_flag_value(...)`: refactored in `WO-005` into a table-driven `FlagSpec` (`REPO_FLAG`, `PRE_FLAG`, `BUILD_FLAG`, `PREFIX_FLAG`) supporting both `--flag <val>` and `--flag=<val>`, enforcing duplicate detection, missing-value detection, configurable `allow_empty` (`true` only for `PREFIX_FLAG` so `--prefix ""` and `--prefix=""` produce bare SemVer tags), and `reject_leading_dash_space`. `--pre`, `--build`, and `--prefix` enable `reject_leading_dash_space` so space-separated tokens starting with `-` (e.g., `--pre --build`, `--prefix --dry-run`, `--prefix -h`) fail as missing values while `=` forms (`--pre=-`, `--build=-1`, `--prefix=-rel-`) pass through (`--prefix=-rel-` is subsequently rejected by tag-name validation); `--repo` disables both guards.
  - `parse_bool_flag(...)`: shared boolean flag helper (`--lightweight`, `--allow-dirty`, `--dry-run`) matching exact flag names and rejecting duplicates while letting `=` forms (such as `--dry-run=true`) fall through to `"unexpected flag"`.
  - `try_parse_bump_option(...)`: parses `--pre` (via `parse_prerelease`) and `--build` (via `parse_build`) eagerly into `BumpOptions` for `next`, `tag`, and `bump`.
  - `current`: uses `parse_repo_arg("current", rest)` (accepting optional `--repo <path>` / `--repo=<path>`, defaulting to `.`, rejecting `--pre`, `--build`, and unexpected flags) and calls `git::current_version(repo)`.
  - `next`: calls `parse_next_args(rest)` (`NextArgs { repo, options }`, accepting `--repo`, `--pre`, `--build` in any order and validating identifiers up-front before touching Git), then runs `git::release_context(parsed.repo)` and `commits::highest_bump(&ctx.commits)`; if `Some(kind)` is returned, it calls `ctx.current_version.bump_with_options(kind, &parsed.options)` (propagating overflow errors), otherwise it returns `ctx.current_version` unchanged without applying `--pre` or `--build`.
  - `tag`: calls `parse_tag_args(rest)` (`TagArgs { repo, options, prefix, lightweight, allow_dirty, dry_run }`, defaulting `repo` to `.` and `prefix` to `"v"`, accepting all flags in any order and validating `--pre`/`--build` up-front), builds `git::TagOptions`, and dispatches to `git::create_tag(parsed.repo, &options)` ([[concepts/git-tag-creation]]).
  - `parse`: requires exactly one `<version>` argument; rejects `--`-prefixed flag strings before calling `Version::parse`, and uses `find_unexpected_flag` on extra-argument slices so unexpected `--` flags surface before arity errors.
  - `bump`: calls `parse_bump_args(rest)` (`BumpArgs { kind, version, options }`, accepting `--pre` / `--build` in any position relative to ordered `<major|minor|patch>` and `<version>` positionals while rejecting `-`-prefixed unexpected flags), parses `BumpKind` then `Version`, and runs `version.bump_with_options(kind, &parsed.options)`.
  - Leading-`-` unknown flags (or extra arguments after `--help`/`-h`/`--version`/`-V`) and unknown subcommands emit explicit diagnostics referencing `--help`.
- Note: for `parse <arg>` with a single leading hyphen (e.g., `-1.2.3`), `run` delegates to `Version::parse`, which rejects it as an invalid core version rather than an unexpected flag; only `--` triggers the unexpected-flag check in the 2-arg `parse` arm. ^[inferred]

### Verification Coverage
- Exercised end-to-end as a compiled binary in `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), `tests/tag_cli.rs` (`475` lines), and acceptance scripts `tests/acceptance/wo_001_semver_core_cli.sh` (`251` lines), `tests/acceptance/wo_002_git_tag_discovery.sh` (`339` lines), `tests/acceptance/wo_003_conventional_commits.sh` (`509` lines), `tests/acceptance/wo_004_prerelease_and_build.sh` (`425` lines), and `tests/acceptance/wo_005_tag_command.sh` (`654` lines), verifying exit codes, `stdout` exactness, and empty-`stdout`/`error: ...`-on-`stderr` failure guarantees.

## Open Questions
- How `WO-006` (`--json` output and `changelog` subcommand) will extend `src/main.rs` (`374` lines) while keeping it under the `500`-line cap. ^[inferred]

## Related
- [[concepts/cli-architecture]] — architectural constraints and I/O contract enforced here
- [[concepts/conventional-commits]] — Conventional Commits and `next` calculation semantics
- [[concepts/git-tag-creation]] — pre-flight safety guardrails and deterministic tagging invoked by `tag`
- [[modules/semver]] — domain module invoked by `parse`, `bump`, and `next`
- [[modules/git]] — Git tag discovery, commit-range, and local tag-creation module invoked by `current`, `next`, and `tag`
- [[modules/commits]] — Conventional Commits parser and bump aggregator invoked by `next`
- [[references/wo-001-semver-core-cli]] — work order specifying the initial CLI surface
- [[references/wo-002-git-tag-discovery]] — work order adding the `current` subcommand
- [[references/wo-003-conventional-commits]] — work order adding the `next` subcommand
- [[references/wo-004-prerelease-and-build]] — work order adding `--pre` and `--build` across `bump` and `next`
- [[references/wo-005-tag-command]] — work order adding the `tag` subcommand and `FlagSpec`/`parse_bool_flag` helpers

## Sources
- `src/main.rs` (commits `44b6b6063c35a3214a08b6a60632098d682f644a`, `8dd3a7f57cfe5c9b655b41e887dd5acad5749303`, `1e00af546cbebdc35266cfe034927e0b2667e5d0`, `59c994967c357f58fdd13f6ea9ff54cf9acb4239`, `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`)
- `tests/cli.rs`
- `tests/prerelease_cli.rs`
- `tests/tag_cli.rs`
- `tests/acceptance/wo_001_semver_core_cli.sh`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `tests/acceptance/wo_003_conventional_commits.sh`
- `tests/acceptance/wo_004_prerelease_and_build.sh`
- `tests/acceptance/wo_005_tag_command.sh`
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/work-orders/WO-005-tag-command.md`
