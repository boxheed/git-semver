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
  - target: "[[modules/json]]"
    type: uses
  - target: "[[modules/changelog]]"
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
  - target: "[[references/wo-006-json-and-changelog]]"
    type: derived_from
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
  - target: "[[concepts/structured-json-and-changelog]]"
    type: related_to
sources:
  - "repo:git-semver/src/main.rs"
  - "repo:git-semver/tests/cli.rs"
  - "repo:git-semver/tests/prerelease_cli.rs"
  - "repo:git-semver/tests/tag_cli.rs"
  - "repo:git-semver/tests/changelog_cli.rs"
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
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
summary: >-
    Thin CLI entrypoint in src/main.rs (497 lines) dispatching current, next, tag, changelog, parse, and bump with FlagSpec validation and --json output.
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

# Module: src/main.rs

`src/main.rs` (`497` lines) is the thin CLI entrypoint implementing [[concepts/cli-architecture]] and [[concepts/structured-json-and-changelog]] for [[references/wo-001-semver-core-cli]], [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], [[references/wo-004-prerelease-and-build]], [[references/wo-005-tag-command]], and [[references/wo-006-json-and-changelog]], delegating SemVer operations to [[modules/semver]], Git inspection and tag creation to [[modules/git]], Conventional Commits analysis to [[modules/commits]], changelog grouping/Markdown formatting to [[modules/changelog]], and RFC 8259 JSON serialization to [[modules/json]].

## Key Ideas

### Entrypoint & Error Mapping
- Declares `mod changelog;`, `mod commits;`, `mod git;`, `mod json;`, and `mod semver;`, importing `changelog::Changelog`, `semver::{parse_build, parse_prerelease, BumpKind, BumpOptions, Version}`, `std::path::Path`, and `std::process::ExitCode`.
- `collect_args()` reads `std::env::args_os().skip(1)` and converts each OS argument via `into_string()`, returning an explicit error (`"argument is not valid UTF-8"`) on non-UTF-8 inputs rather than silently performing lossy conversion.
- `run(&[String]) -> Result<CliOutput, String>` returns `CliOutput::Line(String)` (printed with `println!`) or `CliOutput::Raw(String)` (printed with `print!`, allowing `changelog` to emit `0` bytes when empty or its own trailing `\n` when non-empty); `main() -> ExitCode` prints `error: {err}` to `stderr` (`ExitCode::FAILURE`) with `0` bytes on `stdout`.

### Dispatch & Shared Flag Validation
- Pattern-matches the argument slice `args` across:
  - `[]`: fails with `"missing command; run 'git-semver --help' for usage"`.
  - `["--help" | "-h"]`: returns the `USAGE` constant listing `current [--repo <path>] [--json]`, `next [--repo <path>] [--pre <id>] [--build <meta>] [--json]`, `tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] [--json]`, `changelog [--repo <path>] [--from <ref>] [--to <ref>] [--json]`, `parse <version> [--json]`, `bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] [--json]`, `-h`/`--help`, and `-V`/`--version`.
  - `["--version" | "-V"]`: returns `git-semver <CARGO_PKG_VERSION>` (`git-semver 0.1.0` from `Cargo.toml`).
  - `FlagSpec`, `parse_flag_value(...)`, `parse_opt_flag(...)`, & `parse_ref_flag(...)`: table-driven `FlagSpec` (`REPO_FLAG`, `PRE_FLAG`, `BUILD_FLAG`, `PREFIX_FLAG`, `FROM_FLAG`, `TO_FLAG`) supporting both `--flag <val>` and `--flag=<val>`, enforcing duplicate detection, missing-value detection, configurable `allow_empty` (`true` only for `PREFIX_FLAG`), and `reject_leading_dash_space`. `--pre`, `--build`, `--prefix`, `--from`, and `--to` enable `reject_leading_dash_space` so space-separated tokens starting with `-` fail as missing values; `parse_ref_flag` additionally rejects any `--from` or `--to` value starting with `-` (including `=` forms) or containing `\0` (`"invalid ref ..."`).
  - `parse_bool_flag(...)`: shared boolean flag helper (`--lightweight`, `--allow-dirty`, `--dry-run`, `--json`) matching exact flag names and rejecting duplicates while letting `=` forms (such as `--dry-run=true`, `--json=true`) fall through to `"unexpected flag"`.
  - `try_parse_bump_option(...)`: parses `--pre` (via `parse_prerelease`) and `--build` (via `parse_build`) eagerly into `BumpOptions` for `next`, `tag`, and `bump`.
  - `current`: uses `parse_current_args(rest)` (`--repo`, `--json`), calls `git::current_version(repo)`, and formats plain or `json::render_current`.
  - `next`: calls `parse_next_args(rest)` (`NextArgs { repo, options, json }`), runs `git::release_context(parsed.repo)` and `commits::highest_bump(&ctx.commits)`, computes `next` (leaving `ctx.current_version` unchanged when `bump` is `None`), and formats plain or `json::render_next`.
  - `tag`: calls `parse_tag_args(rest)` (`TagArgs { repo, options, prefix, lightweight, allow_dirty, dry_run, json }`), dispatches to `git::create_tag(parsed.repo, &options)` ([[concepts/git-tag-creation]]), and emits `res.tag` or `json::render_tag(&res)`.
  - `changelog`: calls `parse_changelog_args(rest)` (`ChangelogArgs { repo, from, to, json }`), resolves `git::changelog_context(parsed.repo, parsed.from, parsed.to)`, builds `Changelog::from_context(ctx)`, and emits `CliOutput::Line(json::render_changelog(&cl))` or `CliOutput::Raw(cl.render_markdown())`.
  - `parse`: calls `parse_parse_args(rest)` (accepting `--json` before or after `<version>`, rejecting `--`-prefixed unexpected flags and wrong arity via `unexpected_token`-style checks), parses `Version::parse`, and emits plain or `json::render_parse`.
  - `bump`: calls `parse_bump_args(rest)` (`BumpArgs { kind, version, options, json }`), accepting `--pre`, `--build`, and `--json` in any position relative to ordered `<major|minor|patch>` and `<version>` positionals, and emits plain or `json::render_bump`.
  - Leading-`-` unknown flags (or extra arguments after `--help`/`-h`/`--version`/`-V`) and unknown subcommands emit explicit diagnostics referencing `--help`.
- Note: for `parse <arg>`, a single leading hyphen (e.g., `-1.2.3`) is caught by `arg.starts_with('-')` in `parse_parse_args` (`"unexpected flag '-1.2.3'"`) and likewise in `parse_bump_args`. ^[inferred]

### Verification Coverage
- Exercised end-to-end as a compiled binary in `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), `tests/tag_cli.rs` (`475` lines), `tests/changelog_cli.rs` (`468` lines), and acceptance scripts `tests/acceptance/wo_001_semver_core_cli.sh` (`251` lines), `tests/acceptance/wo_002_git_tag_discovery.sh` (`339` lines), `tests/acceptance/wo_003_conventional_commits.sh` (`509` lines), `tests/acceptance/wo_004_prerelease_and_build.sh` (`425` lines), `tests/acceptance/wo_005_tag_command.sh` (`654` lines), and `tests/acceptance/wo_006_json_and_changelog.sh` (`648` lines).

## Open Questions
- `src/main.rs` sits at `497` lines (`3` lines below the `500`-line limit), so any future subcommand or flag expansion would require moving argument-parsing types/helpers into a submodule. ^[inferred]

## Related
- [[concepts/cli-architecture]] — architectural constraints and I/O contract enforced here
- [[concepts/structured-json-and-changelog]] — `--json` schemas and `changelog` CLI contract
- [[concepts/conventional-commits]] — Conventional Commits and `next` calculation semantics
- [[concepts/git-tag-creation]] — pre-flight safety guardrails and deterministic tagging invoked by `tag`
- [[modules/semver]] — domain module invoked by `parse`, `bump`, and `next`
- [[modules/git]] — Git tag discovery, commit-range, changelog context, and local tag-creation module
- [[modules/commits]] — Conventional Commits parser and bump aggregator invoked by `next`
- [[modules/changelog]] — changelog grouping and Markdown formatter invoked by `changelog`
- [[modules/json]] — RFC 8259 JSON formatters invoked when `--json` is set
- [[references/wo-001-semver-core-cli]] — work order specifying the initial CLI surface
- [[references/wo-002-git-tag-discovery]] — work order adding the `current` subcommand
- [[references/wo-003-conventional-commits]] — work order adding the `next` subcommand
- [[references/wo-004-prerelease-and-build]] — work order adding `--pre` and `--build` across `bump` and `next`
- [[references/wo-005-tag-command]] — work order adding the `tag` subcommand and `FlagSpec`/`parse_bool_flag` helpers
- [[references/wo-006-json-and-changelog]] — work order adding `changelog` and `--json` across all subcommands

## Sources
- `src/main.rs` (commits `44b6b6063c35a3214a08b6a60632098d682f644a`, `8dd3a7f57cfe5c9b655b41e887dd5acad5749303`, `1e00af546cbebdc35266cfe034927e0b2667e5d0`, `59c994967c357f58fdd13f6ea9ff54cf9acb4239`, `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`, `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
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
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/work-orders/WO-005-tag-command.md`
- `docs/work-orders/WO-006-json-and-changelog.md`
