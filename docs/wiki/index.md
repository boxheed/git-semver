# Wiki Index

## Project Summary

- **Project:** `git-semver` — a zero-dependency Rust (`2021` edition) CLI tool (`Cargo.toml` `0.1.0`, empty `[dependencies]`) that computes and manages Semantic Versioning (SemVer 2.0.0) versions from Git repository history (tags and Conventional Commits).
- **Entrypoint & Layout:** Crate/binary `git-semver` with `src/main.rs` (`161` lines) as a thin CLI entrypoint and core logic organized into modular files under `src/` (each under `500` lines: `src/semver.rs` at `492` lines, `src/git.rs` at `439` lines).
- **Error & I/O Conventions:** Idiomatic Rust (`std`-only) with explicit error handling, clean scriptable `stdout`, clear `error: ...` `stderr` diagnostics, and non-zero exit codes on failure.
- **Testing & Verification:** Unit tests in `src/semver.rs` and `src/git.rs`, black-box CLI integration tests in `tests/cli.rs` (`381` lines), and black-box acceptance scripts in `tests/acceptance/*.sh` using isolated `mktemp -d` Git repos; deterministic verification via `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Concepts

- Initial project scaffold & factory onboarding (`git-semver`)
- [[concepts/semver-2-0-0-core]] — Strict SemVer 2.0.0 parsing, build-metadata-ignoring precedence/equality, and checked `u64` graduate-or-increment bumping rules ( #semver #parsing #ordering #bumping)
- [[concepts/cli-architecture]] — Zero-dependency Rust 2021 modular CLI layout, argument validation, `stdout`/`stderr` contract, and three-layer verification ( #rust #cli #architecture #zero-dependencies)
- [[concepts/git-tag-discovery]] — Read-only Git tag discovery, ambient env isolation, unborn `HEAD` handling, and deterministic build-metadata tie-breaking ( #git #semver #tag-discovery #cli)

## Modules

- [[modules/main]] — Thin CLI entrypoint in `src/main.rs` (`161` lines) dispatching `current`, `parse`, `bump`, `-h`/`--help`, and `-V`/`--version` ( #module #cli #rust #entrypoint)
- [[modules/semver]] — Core SemVer 2.0.0 types (`Version`, `PrereleaseId`, `BumpKind`, `SemVerError`), parser, precedence traits, `eq_exact`, `bump`, and unit tests in `src/semver.rs` (`492` lines) ( #module #semver #rust #core)
- [[modules/git]] — Read-only Git repository inspection, `GitError`, `current_version`, tag filtering, and unit tests in `src/git.rs` (`439` lines) ( #module #git #rust #tag-discovery)

## References

- [[references/wo-001-semver-core-cli]] — Work Order `WO-001` and merge commit `44b6b60` delivering the SemVer 2.0.0 core and minimal CLI (`6` files, `+1042` lines) ( #work-order #wo-001 #semver #cli)
- [[references/wo-002-git-tag-discovery]] — Work Order `WO-002` and merge commit `8dd3a7f` delivering `src/git.rs` and `git-semver current [--repo <path>]` (`4` files, `+1039/-4` lines) ( #work-order #wo-002 #git #cli)
