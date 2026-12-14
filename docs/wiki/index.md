# Wiki Index

## Project Summary

- **Project:** `git-semver` — a zero-dependency Rust (`2021` edition) CLI tool (`Cargo.toml` `0.1.0`, empty `[dependencies]`) that computes and manages Semantic Versioning (SemVer 2.0.0) versions from Git repository history (tags and Conventional Commits).
- **Entrypoint & Layout:** Crate/binary `git-semver` with `src/main.rs` (`497` lines) as a thin CLI entrypoint and core logic organized into modular files under `src/` (each under `500` lines: `src/semver/mod.rs` at `433` lines, `src/semver/tests.rs` at `229` lines, `src/commits.rs` at `369` lines, `src/changelog.rs` at `230` lines, `src/json.rs` at `302` lines, `src/git/mod.rs` at `350` lines, `src/git/tag.rs` at `139` lines, `src/git/changelog.rs` at `115` lines, `src/git/tests.rs` at `294` lines, `src/git/tag_tests.rs` at `310` lines, and `src/git/changelog_tests.rs` at `176` lines), plus self-hosting release orchestration in `tools/release.sh` (`474` lines) and operator/CI documentation in `docs/RELEASE.md` (`237` lines, with `dist/` ignored in `.gitignore`).
- **Error & I/O Conventions:** Idiomatic Rust (`std`-only) with explicit error handling, clean scriptable `stdout` (plain strings, Markdown, or compact `\n`-terminated RFC 8259 `--json`), empty `stdout` (`0` bytes) with `error: ...` `stderr` diagnostics, and non-zero exit codes on failure.
- **Testing & Verification:** Unit tests in `src/semver/tests.rs`, `src/commits.rs`, `src/changelog.rs`, `src/json.rs`, `src/git/tests.rs`, `src/git/tag_tests.rs`, and `src/git/changelog_tests.rs`; black-box integration tests in `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), `tests/tag_cli.rs` (`475` lines), `tests/changelog_cli.rs` (`468` lines), and `tests/release_script.rs` (`493` lines); and black-box acceptance scripts in `tests/acceptance/*.sh` using isolated `mktemp -d` Git repos; deterministic verification via `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Concepts

- Initial project scaffold & factory onboarding (`git-semver`)
- [[concepts/semver-2-0-0-core]] — Strict SemVer 2.0.0 parsing, build-metadata-ignoring precedence/equality, and checked `u64` graduate-or-increment and `--pre`/`--build` bumping rules ( #semver #parsing #ordering #bumping)
- [[concepts/cli-architecture]] — Zero-dependency Rust 2021 modular CLI layout, order-independent flag validation, `stdout`/`stderr` contract, and three-layer verification ( #rust #cli #architecture #zero-dependencies)
- [[concepts/git-tag-discovery]] — Read-only Git tag discovery, ambient env isolation, unborn `HEAD` handling, three-level tie-breaking, and `refs/tags/<tag>..HEAD` / `--to` traversal ( #git #semver #tag-discovery #cli)
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 `parse_commit` header/footer parsing, breaking-change detection, highest-bump aggregation, `next` calculation, and changelog grouping ( #conventional-commits #semver #versioning #cli)
- [[concepts/git-tag-creation]] — Five pre-flight safety guardrails, working-tree cleanliness checks, ref-format validation, `--dry-run` parity, `TagResult` output, and deterministic unsigned local tag creation for `git-semver tag` ( #git #tagging #semver #safety #cli)
- [[concepts/structured-json-and-changelog]] — Zero-dependency RFC 8259 `--json` schemas across all six subcommands plus `changelog` range resolution, single-bucket grouping, and Markdown/JSON output ( #json #changelog #rfc-8259 #conventional-commits #cli)
- [[concepts/release-automation]] — Rollback-safe self-hosting release orchestration in `tools/release.sh` using `git-semver` itself, an 8-target multi-OS matrix, and CI workflow templates ( #release #packaging #multi-os #ci #cli)

## Modules

- [[modules/main]] — Thin CLI entrypoint in `src/main.rs` (`497` lines) dispatching `current`, `next`, `tag`, `changelog`, `parse`, `bump` (with `FlagSpec`, `parse_ref_flag`, `parse_bool_flag`, `CliOutput`, and `--json`), `-h`/`--help`, and `-V`/`--version` ( #module #cli #rust #entrypoint)
- [[modules/semver]] — Core SemVer 2.0.0 types (`Version`, `PrereleaseId`, `BumpKind`, `BumpOptions`, `SemVerError`), parsers (`parse_prerelease`, `parse_build`), precedence traits, `eq_exact`, `bump`/`bump_with_options`, and unit tests in `src/semver/mod.rs` (`433` lines) and `src/semver/tests.rs` (`229` lines) ( #module #semver #rust #core)
- [[modules/git]] — Git repository inspection, `GitError` (14 variants), `current_version`, `release_context`, `changelog_context`, `create_tag`/`TagOptions`/`TagResult`, and unit tests across `src/git/mod.rs` (`350` lines), `src/git/tag.rs` (`139` lines), `src/git/changelog.rs` (`115` lines), `src/git/tests.rs` (`294` lines), `src/git/tag_tests.rs` (`310` lines), and `src/git/changelog_tests.rs` (`176` lines) ( #module #git #rust #tag-discovery)
- [[modules/commits]] — Pure `std`-only Conventional Commits 1.0.0 parser (`ParsedCommit`, `parse_commit`, `commit_bump`, `highest_bump`) and unit tests in `src/commits.rs` (`369` lines) ( #module #conventional-commits #rust #parser)
- [[modules/changelog]] — `Changelog` and `ChangelogEntry` grouping (`from_context`, `from_commits`) and deterministic Markdown formatting (`render_markdown`) plus unit tests in `src/changelog.rs` (`230` lines) ( #module #changelog #markdown #conventional-commits #rust)
- [[modules/json]] — Zero-dependency RFC 8259 JSON escaping and compact renderers (`render_parse`, `render_bump`, `render_current`, `render_next`, `render_tag`, `render_changelog`) plus unit tests in `src/json.rs` (`302` lines) ( #module #json #rfc-8259 #rust #formatting)
- [[modules/release]] — Self-hosting bash release script `tools/release.sh` (`474` lines), operator guide `docs/RELEASE.md` (`237` lines), and Rust/acceptance tests (`493` + `696` lines) ( #module #release #bash #packaging #testing)

## References

- [[references/wo-001-semver-core-cli]] — Work Order `WO-001` and merge commit `44b6b60` delivering the SemVer 2.0.0 core and minimal CLI (`6` files, `+1042` lines) ( #work-order #wo-001 #semver #cli)
- [[references/wo-002-git-tag-discovery]] — Work Order `WO-002` and merge commit `8dd3a7f` delivering `src/git.rs` and `git-semver current [--repo <path>]` (`4` files, `+1039/-4` lines) ( #work-order #wo-002 #git #cli)
- [[references/wo-003-conventional-commits]] — Work Order `WO-003` and merge commit `1e00af5` delivering `src/commits.rs`, modular `src/git/`, and `git-semver next [--repo <path>]` (`7` files, `+1581/-540` lines) ( #work-order #wo-003 #conventional-commits #git #cli)
- [[references/wo-004-prerelease-and-build]] — Work Order `WO-004` and merge commit `59c9949` delivering `--pre`/`--build` across `bump` and `next` and splitting `src/semver/` (`8` files, `+1362/-211` lines) ( #work-order #wo-004 #semver #prerelease #cli)
- [[references/wo-005-tag-command]] — Work Order `WO-005` and merge commit `723437d` delivering `git-semver tag`, `src/git/tag.rs`, `src/git/tag_tests.rs`, and `tests/tag_cli.rs` (`6` files, `+1716/-54` lines) ( #work-order #wo-005 #git #tagging #cli)
- [[references/wo-006-json-and-changelog]] — Work Order `WO-006` and merge commit `4661860` delivering RFC 8259 `--json` output across all six subcommands and the `changelog` subcommand (`19` files, `+2366/-151` lines) ( #work-order #wo-006 #json #changelog #cli)
- [[references/wo-007-release-automation]] — Work Order `WO-007` and merge commit `5be64b8` delivering self-hosting release script `tools/release.sh`, `docs/RELEASE.md`, `.gitignore` (`dist/`), and release tests (`5` files, `+1901` lines) ( #work-order #wo-007 #release #packaging #multi-os #ci)
