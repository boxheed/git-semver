# Project Agent Guide

`git-semver` is a Rust CLI tool (crate and binary `git-semver`, primary entrypoint `src/main.rs`) that computes and manages Semantic Versioning (SemVer 2.0.0) versions from Git repository history (tags and Conventional Commits).

## Architecture & Context

- **Architecture Decision Records:** `docs/adrs/`
- **Project Knowledge Base (read-only during `/factory-build`):** `docs/wiki/index.md`
- **Work Orders:** `docs/work-orders/`

## Commands

- **Start / run the application** (required by `/factory-qa`):
  ```bash
  cargo run --target-dir "/tmp/cargo-target-$(id -u)" --quiet --
  ```
- **Deterministic verification sensor** (must be executable, non-interactive, and exit `0` on pass):
  ```bash
  ./scripts/verify.sh
  ```
- **Black-box acceptance tests** (executed by `/factory-qa`):
  ```bash
  for t in tests/acceptance/*.sh; do bash "$t"; done
  ```

## Boundaries & Conventions

- Keep modified source files focused and under **500 lines**; keep `src/main.rs` as a thin CLI entrypoint and split core logic into modular files under `src/`.
- Write idiomatic Rust with explicit error handling: emit clean, scriptable output on `stdout`, clear diagnostic messages on `stderr`, and non-zero exit codes on errors.
- Always use a per-UID Cargo target directory (`CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"` or `--target-dir "/tmp/cargo-target-$(id -u)"`), never a shared `/tmp/cargo-target`, because `vscode`, `factory-build`, and `factory-qa` run under separate Linux UIDs and will otherwise hit permission errors on `.cargo-lock`.
- During `/factory-build`, run `cargo fmt` before committing so changes pass the `cargo fmt --check` gate in `./scripts/verify.sh` (which also enforces `cargo clippy --all-targets -- -D warnings` and `cargo test`).
- Place unit/integration tests in `src/` or `tests/`. Black-box acceptance tests in `tests/acceptance/*.sh` must operate on isolated temporary Git repositories created with `mktemp -d` and never mutate the project clone.
- Use Conventional Commits (`<type>(<scope>): <imperative summary>`) with a concise bullet body explaining *why* and `Refs: WO-XXX` when working on a Work Order.
- During `/factory-build`, never edit protected paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`).
- Zero external crate dependencies: keep [dependencies] in `Cargo.toml` empty; use Rust `std` only and invoke `git` via `std::process::Command`
