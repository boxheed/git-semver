# Wiki Index

## Project Summary

- **Project:** `git-semver` — a zero-dependency Rust (`2021` edition) CLI tool (`Cargo.toml` `0.1.0`, empty `[dependencies]`) that computes and manages Semantic Versioning (SemVer 2.0.0) versions from Git repository history (tags and Conventional Commits).
- **Entrypoint & Layout:** Crate/binary `git-semver` with `src/main.rs` (`172` lines) as a thin CLI entrypoint and core logic organized into modular files under `src/` (each under `500` lines: `src/semver.rs` at `492` lines, `src/commits.rs` at `266` lines, `src/git/mod.rs` at `294` lines, and `src/git/tests.rs` at `294` lines).
- **Error & I/O Conventions:** Idiomatic Rust (`std`-only) with explicit error handling, clean scriptable `stdout`, clear `error: ...` `stderr` diagnostics, and non-zero exit codes on failure.
- **Testing & Verification:** Unit tests in `src/semver.rs`, `src/commits.rs`, and `src/git/tests.rs`, black-box CLI integration tests in `tests/cli.rs` (`487` lines), and black-box acceptance scripts in `tests/acceptance/*.sh` using isolated `mktemp -d` Git repos; deterministic verification via `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Concepts

- Initial project scaffold & factory onboarding (`git-semver`)
- [[concepts/semver-2-0-0-core]] — Strict SemVer 2.0.0 parsing, build-metadata-ignoring precedence/equality, and checked `u64` graduate-or-increment bumping rules ( #semver #parsing #ordering #bumping)
- [[concepts/cli-architecture]] — Zero-dependency Rust 2021 modular CLI layout, argument validation, `stdout`/`stderr` contract, and three-layer verification ( #rust #cli #architecture #zero-dependencies)
- [[concepts/git-tag-discovery]] — Read-only Git tag discovery, ambient env isolation, unborn `HEAD` handling, three-level tie-breaking, and `refs/tags/<tag>..HEAD` traversal ( #git #semver #tag-discovery #cli)
- [[concepts/conventional-commits]] — Conventional Commits 1.0.0 header/footer parsing, breaking-change detection, highest-bump aggregation, and `next` version calculation ( #conventional-commits #semver #versioning #cli)

## Modules

- [[modules/main]] — Thin CLI entrypoint in `src/main.rs` (`172` lines) dispatching `current`, `next`, `parse`, `bump`, `-h`/`--help`, and `-V`/`--version` ( #module #cli #rust #entrypoint)
- [[modules/semver]] — Core SemVer 2.0.0 types (`Version`, `PrereleaseId`, `BumpKind`, `SemVerError`), parser, precedence traits, `eq_exact`, `bump`, and unit tests in `src/semver.rs` (`492` lines) ( #module #semver #rust #core)
- [[modules/git]] — Read-only Git repository inspection, `GitError`, `current_version`, `release_context`, tag filtering, and unit tests in `src/git/mod.rs` (`294` lines) and `src/git/tests.rs` (`294` lines) ( #module #git #rust #tag-discovery)
- [[modules/commits]] — Pure `std`-only Conventional Commits 1.0.0 parser (`commit_bump`, `highest_bump`) and unit tests in `src/commits.rs` (`266` lines) ( #module #conventional-commits #rust #parser)

## References

- [[references/wo-001-semver-core-cli]] — Work Order `WO-001` and merge commit `44b6b60` delivering the SemVer 2.0.0 core and minimal CLI (`6` files, `+1042` lines) ( #work-order #wo-001 #semver #cli)
- [[references/wo-002-git-tag-discovery]] — Work Order `WO-002` and merge commit `8dd3a7f` delivering `src/git.rs` and `git-semver current [--repo <path>]` (`4` files, `+1039/-4` lines) ( #work-order #wo-002 #git #cli)
- [[references/wo-003-conventional-commits]] — Work Order `WO-003` and merge commit `1e00af5` delivering `src/commits.rs`, modular `src/git/`, and `git-semver next [--repo <path>]` (`7` files, `+1581/-540` lines) ( #work-order #wo-003 #conventional-commits #git #cli)
