# Wiki Index

## Project Summary

- **Project:** `git-semver` — a Rust CLI tool that computes and manages Semantic Versioning (SemVer 2.0.0) versions from Git repository history (tags and Conventional Commits).
- **Entrypoint & Layout:** Crate/binary `git-semver` with `src/main.rs` as a thin CLI entrypoint and core logic organized into modular files under `src/` (each under 500 lines).
- **Error & I/O Conventions:** Idiomatic Rust with explicit error handling, clean scriptable `stdout`, clear `stderr` diagnostics, and non-zero exit codes on failure.
- **Testing & Verification:** Unit/integration tests in `src/` or `tests/`; black-box acceptance scripts in `tests/acceptance/*.sh` using isolated `mktemp -d` Git repos; deterministic verification via `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.

## Concepts

- Initial project scaffold & factory onboarding (`git-semver`)
