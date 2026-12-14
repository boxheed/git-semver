# Wiki Index

## Project Summary

- **Project:** `git-semver` — a zero-dependency Rust (`2021` edition) CLI tool (`Cargo.toml` `0.1.0`, empty `[dependencies]`) that computes and manages Semantic Versioning (SemVer 2.0.0) versions from Git repository history (tags and Conventional Commits).
- **Entrypoint & Layout:** Crate/binary `git-semver` with `src/main.rs` (`374` lines) as a thin CLI entrypoint and core logic organized into modular files under `src/` (each under `500` lines: `src/semver/mod.rs` at `433` lines, `src/semver/tests.rs` at `229` lines, `src/commits.rs` at `266` lines, `src/git/mod.rs` at `335` lines, `src/git/tag.rs` at `123` lines, `src/git/tests.rs` at `294` lines, and `src/git/tag_tests.rs` at `291` lines).
- **Error & I/O Conventions:** Idiomatic Rust (`std`-only) with explicit error handling, clean scriptable `stdout`, clear `error: ...` `stderr` diagnostics, and non-zero exit codes on failure.
- **Testing & Verification:** Unit tests in `src/semver/tests.rs`, `src/commits.rs`, `src/git/tests.rs`, and `src/git/tag_tests.rs`, black-box CLI integration tests in `tests/cli.rs` (`487` lines), `tests/prerelease_cli.rs` (`432` lines), and `tests/tag_cli.rs` (`475` lines), and black-box acceptance scripts in `tests/acceptance/*.sh` using isolated `mktemp -d` Git repos; deterministic verification via `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Concepts

- Initial project scaffold & factory onboarding (`git-semver`)
- [[concepts/semver-2-0-0-core]] — Strict SemVer 2.0.0 parsing, build-metadata-ignoring precedence/equality, and checked `u64` graduate-or-increment and `--pre`/`--build` bumping rules ( #semver #parsing #ordering #bumping)
- [[concepts/cli-architecture]] — Zero-dependency Rust 2021 modular CLI layout, order-independent flag validation, `stdout`/`stderr` contract, and three-layer verification ( #rust #cli #architecture #zero-dependencies)
- [[concepts/git-tag-discovery]] — Read-only Git tag discovery, ambient env isolation, unborn `HEAD` handling, three-level tie-breaking, and `refs/tags/<tag>..HEAD` traversal ( #git #semver #tag-discovery #cli)
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 header/footer parsing, breaking-change detection, highest-bump aggregation, and `next` calculation with `--pre`/`--build` support ( #conventional-commits #semver #versioning #cli)
- [[concepts/git-tag-creation]] — Five pre-flight safety guardrails, working-tree cleanliness checks, ref-format validation, `--dry-run` parity, and deterministic unsigned local tag creation for `git-semver tag` ( #git #tagging #semver #safety #cli)

## Modules

- [[modules/main]] — Thin CLI entrypoint in `src/main.rs` (`374` lines) dispatching `current`, `next`, `tag`, `parse`, `bump` (with `FlagSpec`, `parse_bool_flag`, and `--pre` / `--build`), `-h`/`--help`, and `-V`/`--version` ( #module #cli #rust #entrypoint)
- [[modules/semver]] — Core SemVer 2.0.0 types (`Version`, `PrereleaseId`, `BumpKind`, `BumpOptions`, `SemVerError`), parsers (`parse_prerelease`, `parse_build`), precedence traits, `eq_exact`, `bump`/`bump_with_options`, and unit tests in `src/semver/mod.rs` (`433` lines) and `src/semver/tests.rs` (`229` lines) ( #module #semver #rust #core)
- [[modules/git]] — Git repository inspection, `GitError` (13 variants), `current_version`, `release_context`, `create_tag`/`TagOptions`, and unit tests across `src/git/mod.rs` (`335` lines), `src/git/tag.rs` (`123` lines), `src/git/tests.rs` (`294` lines), and `src/git/tag_tests.rs` (`291` lines) ( #module #git #rust #tag-discovery)
- [[modules/commits]] — Pure `std`-only Conventional Commits 1.0.0 parser (`commit_bump`, `highest_bump`) and unit tests in `src/commits.rs` (`266` lines) ( #module #conventional-commits #rust #parser)

## References

- [[references/wo-001-semver-core-cli]] — Work Order `WO-001` and merge commit `44b6b60` delivering the SemVer 2.0.0 core and minimal CLI (`6` files, `+1042` lines) ( #work-order #wo-001 #semver #cli)
- [[references/wo-002-git-tag-discovery]] — Work Order `WO-002` and merge commit `8dd3a7f` delivering `src/git.rs` and `git-semver current [--repo <path>]` (`4` files, `+1039/-4` lines) ( #work-order #wo-002 #git #cli)
- [[references/wo-003-conventional-commits]] — Work Order `WO-003` and merge commit `1e00af5` delivering `src/commits.rs`, modular `src/git/`, and `git-semver next [--repo <path>]` (`7` files, `+1581/-540` lines) ( #work-order #wo-003 #conventional-commits #git #cli)
- [[references/wo-004-prerelease-and-build]] — Work Order `WO-004` and merge commit `59c9949` delivering `--pre`/`--build` across `bump` and `next` and splitting `src/semver/` (`8` files, `+1362/-211` lines) ( #work-order #wo-004 #semver #prerelease #cli)
- [[references/wo-005-tag-command]] — Work Order `WO-005` and merge commit `723437d` delivering `git-semver tag`, `src/git/tag.rs`, `src/git/tag_tests.rs`, and `tests/tag_cli.rs` (`6` files, `+1716/-54` lines) ( #work-order #wo-005 #git #tagging #cli)
