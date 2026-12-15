# WO-009: README & Apache-2.0 License

- **Status:** Done
- **Branch:** `feat/wo-009-docs-readme-license-install`

## Goal
Add a clear, direct `README.md` (with explicit direct-download + checksum verification steps, source build instructions, CLI usage, release flow, and Apache-2.0 license notice), a verbatim standard Apache License, Version 2.0 `LICENSE` file, and a zero-dependency Rust integration test (`tests/docs_and_readme.rs`) for `git-semver` (building on WO-001 through WO-008 and ADR-001), keeping `Cargo.toml` untouched/zero-dependency and every added file strictly under `500` lines.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, Rust `std` only, modular layout, files strictly under 500 lines)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md` through `docs/work-orders/WO-008-github-main-release-action.md`
- Factory Boundary Note: Do NOT modify protected paths during `/factory-build` (`AGENTS.md`, `scripts/`, `.github/`, `docs/work-orders/`, `docs/adrs/`, `tests/acceptance/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `.gitattributes`, `.gitmodules`, `metrics/`).

## Affected Boundaries
- `README.md` (new file, strictly `< 500` lines): concise, practical `README.md` for `git-semver` covering overview, installation via direct release archive download + `SHA256SUMS` verification (`<owner>/git-semver` placeholder URLs), installation from source via `cargo`, CLI subcommands (`parse`, `bump`, `current`, `next`, `tag`, `changelog`, `--json`, `-h`/`--help`, `-V`/`--version`), release workflow (`develop` -> `main`, `tools/release.sh`, GitHub Actions, `docs/RELEASE.md`), and Apache-2.0 license notice.
- `LICENSE` (new file, strictly `< 500` lines): verbatim standard Apache License, Version 2.0 (January 2004, `http://www.apache.org/licenses/`), including the standard appendix boilerplate.
- `tests/docs_and_readme.rs` (new Rust integration test file, strictly `< 500` lines, Rust `std` only): verifies `README.md`, `LICENSE`, and `tests/docs_and_readme.rs` exist and are under `500` lines, `install.sh` does not exist at the repository root, `LICENSE` contains the Apache-2.0 terms and appendix, `README.md` documents direct archive + `SHA256SUMS` verification (without `install.sh` or `curl | sh` pipes), `cargo` build, CLI subcommands, and Apache-2.0 licensing, and `Cargo.toml` keeps `[dependencies]` empty.
- `src/`, `Cargo.toml`, `Cargo.lock`, and `tools/release.sh` remain untouched.

## Non-Goals and Constraints
- **Zero external crate dependencies:** Keep `[dependencies]` in `Cargo.toml` strictly empty; `tests/docs_and_readme.rs` must use Rust `std` only.
- **No custom installer script:** Do not add an `install.sh` script; document direct release archive + `SHA256SUMS` commands and `cargo` build commands directly in `README.md`.
- **File size limit:** Keep `README.md`, `LICENSE`, and `tests/docs_and_readme.rs` strictly under `500` lines.
- **Protected & untouched paths:** Do NOT modify `AGENTS.md`, `scripts/`, `.github/`, `docs/work-orders/`, `docs/adrs/`, `tests/acceptance/`, `src/`, `Cargo.toml`, `Cargo.lock`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `.gitattributes`, `.gitmodules`, or `metrics/`.

## Design Specification

### 1. `README.md` (`< 500` lines)
- **Overview:** Concise summary of `git-semver`—a zero-dependency Rust `std` CLI that calculates Semantic Versioning 2.0.0 bumps, previews current and next versions, generates changelogs, and creates local Git tags from Git history and Conventional Commits.
- **Installation:**
  - **Direct Release Archive & Checksum Verification (no installer script):** Show explicit Linux/macOS shell commands for downloading a release archive (`git-semver-<tag>-<target>.tar.gz`) and `SHA256SUMS` from `https://github.com/<owner>/git-semver/releases/download/<tag>/...`, verifying the downloaded archive's checksum against the matching `SHA256SUMS` line (e.g., `grep "  ${ARCHIVE}$" SHA256SUMS | sha256sum -c -` on Linux / `grep "  ${ARCHIVE}$" SHA256SUMS | shasum -a 256 -c -` on macOS, or `sha256sum --ignore-missing -c SHA256SUMS`), extracting `git-semver-<tag>-<target>/git-semver`, and moving it into a directory on `PATH` (such as `/usr/local/bin` or `~/.local/bin`). Include a concise one-line Windows note for `.zip` archives (`Get-FileHash` / `git-semver.exe`) and link to `docs/RELEASE.md` for the full target matrix. Do not instruct users to run `install.sh` or pipe downloads into a shell (`curl | sh`).
  - **From Source (`cargo`):** Show building and installing from source (`cargo build --release --locked` and `cargo install --path .`), explicitly noting zero external crate dependencies (`[dependencies]` empty in `Cargo.toml`).
- **CLI Usage:** Concise, runnable examples for `parse`, `bump`, `current`, `next`, `tag`, and `changelog` (including `--json`, `-h`/`--help`, and `-V`/`--version`).
- **Releases:** Brief explanation of merging `develop` (or feature branches) into `main` to trigger `.github/workflows/release.yml`, previewing locally with `tools/release.sh --dry-run` (or `--allow-local-tag` for explicit local tags), and pointing to `docs/RELEASE.md` for full details.
- **License:** States that `git-semver` is licensed under the Apache License, Version 2.0 and points to `LICENSE`.

### 2. `LICENSE` (`< 500` lines)
- Verbatim standard Apache License, Version 2.0 text (January 2004), including Sections 1–9 and the standard appendix.

### 3. Integration Test (`tests/docs_and_readme.rs`, `< 500` lines)
- Uses Rust `std` only; verifies `README.md` and `LICENSE` exist and stay under `500` lines, `install.sh` does not exist at the repository root, `LICENSE` contains Apache License, Version 2.0 terms and appendix, `README.md` includes direct release archive + `SHA256SUMS` verification commands (and does not recommend `install.sh` or `curl | sh` pipes), `cargo` build instructions, all six CLI subcommands, and Apache-2.0 licensing, and `Cargo.toml` has empty `[dependencies]`.

## Acceptance Criteria
- [x] `README.md` exists at the repository root, is strictly under `500` lines, and provides a clear overview, direct Linux/macOS release archive + `SHA256SUMS` download and verification commands (`<owner>/git-semver`, matching-line checksum check, no `install.sh` or `curl | sh` pipes), a concise Windows `.zip`/`Get-FileHash` note with a link to `docs/RELEASE.md` for the full target matrix, `cargo` source build instructions, CLI subcommand examples (`parse`, `bump`, `current`, `next`, `tag`, `changelog`, `--json`, `-h`/`--help`, `-V`/`--version`), release workflow summary (`develop` -> `main`, `.github/workflows/release.yml`, and `tools/release.sh`), and Apache-2.0 license notice.
- [x] `LICENSE` exists at the repository root, is strictly under `500` lines, and contains the full verbatim Apache License, Version 2.0 text and appendix.
- [x] No `install.sh` script exists at the repository root.
- [x] `tests/docs_and_readme.rs` exists, is strictly under `500` lines, uses Rust `std` only, enforces the checks above (including absence of `install.sh` and `curl | sh`), and passes under `cargo test` and `./scripts/verify.sh`.
- [x] `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`, `Cargo.toml` `[dependencies]` stays empty, and no protected or untouched paths are modified.

## Verification
- **`./scripts/verify.sh`:** PASS (10s) (commit `2f7bc22`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
