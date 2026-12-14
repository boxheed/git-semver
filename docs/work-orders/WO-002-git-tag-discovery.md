# WO-002: Read-Only Git Tag Discovery & `current` CLI Subcommand

- **Status:** Done
- **Branch:** `feat/wo-002-git-tag-discovery`

## Goal
Add read-only Git tag discovery to `git-semver` (building on WO-001 and ADR-001) by introducing a focused `src/git.rs` module and a `current` CLI subcommand that reports the highest SemVer 2.0.0 tag reachable from `HEAD` (or `0.0.0` when none exists).

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, `std::process::Command` for `git` invocations, thin `src/main.rs`, modular `src/` files under 500 lines)
- Prerequisite Work Order: `docs/work-orders/WO-001-semver-core-cli.md`

## Affected Boundaries
- `src/git.rs` (new module: repository/path validation, `git` subprocess execution via `std::process::Command`, unborn `HEAD` handling, reachable SemVer tag filtering, precedence selection, structured `GitError`, and isolated unit tests; `< 500` lines)
- `src/main.rs` (thin CLI entrypoint updated to wire `mod git;`, add `current [--repo <path>]` / `--repo=<path>`, and update `--help` / `-h` usage text; `< 500` lines)
- `tests/cli.rs` (CLI integration tests covering `current` subcommand scenarios and argument validation; do not touch `tests/acceptance/`)

## Design Specification

### Git Tag Discovery (`src/git.rs`)
- **Zero-Dependency Subprocess Execution:** Invoke `git` exclusively via `std::process::Command` using Rust `std` only (keep `[dependencies]` in `Cargo.toml` empty). Clear ambient repo-override environment variables (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`) on spawned `git` commands so `--repo <path>` is not polluted by external Git hook environments.
- **Target Path & Repository Validation:**
  - Verify that the target path exists and is a directory; return a structured `GitError` if the path does not exist or points to a regular file (non-directory).
  - Verify that the target directory is inside a valid Git repository via `git -C <path> rev-parse --git-dir`. This supports standard working trees, subdirectories within a working tree, and bare Git repositories (`git init --bare`), while returning a structured error for non-Git directories or `git` invocation failures.
- **Unborn `HEAD` Handling:**
  - Check whether `HEAD` resolves to an existing commit (e.g., `git -C <path> rev-parse --verify --quiet HEAD`).
  - If `HEAD` does not resolve to a commit and is a symbolic ref to an unborn branch (e.g., `git -C <path> symbolic-ref --quiet HEAD` succeeds, as in a newly initialized repo with zero commits), treat the repository as having no reachable tags and return `0.0.0` rather than failing.
  - If `HEAD` is broken/unresolvable for another reason (corrupt ref or `git` failure), return a structured error.
- **Reachable Tag Discovery:**
  - List tags reachable from `HEAD` via `git -C <path> tag --merged HEAD` (handles lightweight tags, annotated tags, detached `HEAD`, and bare repositories with a valid `HEAD`).
  - Silently ignore non-UTF-8 tag names (if present) rather than failing discovery.
- **SemVer Filtering & Precedence Selection:**
  - Parse each tag name with `Version::parse` from `src/semver.rs` (which accepts an optional single lowercase `v` prefix and rejects uppercase `V`, repeated `v`, and surrounding whitespace).
  - Silently ignore non-SemVer tags (e.g., `release-2026`, `v1.0`, `latest`, `V1.2.3`).
  - Select the highest reachable tag using SemVer 2.0.0 precedence (`Version::Ord`, including pre-release precedence such as `1.2.0-rc.1` > `1.1.0` and `1.2.0` > `1.2.0-rc.1`).
  - **Build Metadata & Deterministic Tie-Breaking:** Preserve build metadata on the winning tag per canonical `Version::Display` (without any leading `v`). When multiple reachable tags share the highest SemVer precedence (e.g., `1.2.0+a` vs `1.2.0+b`, or `1.2.0` vs `1.2.0+build.1`), break ties deterministically in Rust by comparing their canonical formatted strings lexicographically (picking the greatest, e.g., `1.2.0+b` > `1.2.0+a` > `1.2.0`), independent of any Git `tag.sort` configuration.
  - If no reachable SemVer tags exist, return `0.0.0`.

### CLI Behaviour (`src/main.rs`)
- **Subcommand:** `git-semver current [--repo <path>]`
  - `--repo <path>` (and `--repo=<path>`) is optional and defaults to the current working directory (`.`).
  - Reject missing `--repo` values (`git-semver current --repo`, `git-semver current --repo=`, `git-semver current --repo ""`), duplicate `--repo` flags (`git-semver current --repo a --repo b`, `git-semver current --repo=a --repo=b`), extra positional arguments, and unknown flags (including `git-semver current --help` and `git-semver current -h`, consistent with WO-001's top-level-only help handling).
  - On success, print the highest reachable canonical SemVer version (without leading `v`) followed by a newline to `stdout`, empty `stderr`, and exit `0`.
  - On error (non-existent path, regular file path, non-Git directory, `git` failure, or invalid CLI arguments), print a clear `error: ...` diagnostic message to `stderr`, empty `stdout`, and exit non-zero.
- **Usage Documentation:** Update `--help` / `-h` usage text to document `current [--repo <path>]` alongside `parse` and `bump`.
- **No Regressions:** Preserve existing `parse`, `bump`, `--help`/`-h`, and `--version`/`-V` CLI behavior.

### Testing
- Add unit tests in `src/git.rs` using isolated temporary directories (initialized with `git init`, cleaned up after tests, never mutating the project clone) covering:
  - Unborn `HEAD` (newly initialized repo with zero commits) -> `0.0.0`
  - Repo with commits and no tags -> `0.0.0`
  - Lightweight and annotated tags
  - Mixed `v`-prefixed and bare SemVer tags
  - Non-SemVer tags (`release-2026`, `v1.0`, `latest`, `V1.2.3`) silently ignored
  - Unreachable tags on another branch ignored
  - Detached `HEAD` (tags reachable from detached commit included; tags only on newer commits ignored)
  - Pre-release precedence (`1.2.0-rc.1` > `1.1.0`, `1.2.0` > `1.2.0-rc.1`)
  - Equal-precedence tags with build metadata (build metadata preserved, deterministic tie-breaking independent of `git config tag.sort`)
  - `--repo` pointing to a subdirectory inside a Git repository
  - Bare Git repository (`git init --bare`, both empty and populated)
  - Error handling for non-existent path, regular file path, and non-Git directory
- Add CLI integration tests in `tests/cli.rs` covering `current` argument parsing (`--repo <path>`, `--repo=<path>`, default CWD, missing/empty value, duplicate `--repo`, unknown flags, extra positional args) and updated `--help` output.

## Non-Goals and Constraints
- No Conventional Commits parsing or `next` subcommand (deferred to WO-003).
- No Git mutations or `tag` creation (deferred to WO-005).
- No `--json`, `--prefix`, or `--all-tags` flags yet.
- Zero external crate dependencies: `[dependencies]` in `Cargo.toml` must remain empty; use Rust `std` only and invoke `git` via `std::process::Command`.
- Keep `src/main.rs` as a thin CLI entrypoint and keep every modified/added source file under 500 lines.
- Always build and test with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
- Do not modify protected governance, script, or acceptance-test paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`).

## Acceptance Criteria
- [x] Running `git-semver --help` and `git-semver -h` exits `0` with empty `stderr` and prints usage text to `stdout` documenting `current`, `--repo`, `parse`, and `bump`.
- [x] Running `git-semver current` inside a valid Git repository (without `--repo`) defaults to the current working directory (`.`), prints the highest reachable canonical SemVer version (without leading `v`) to `stdout`, produces empty `stderr`, and exits `0`.
- [x] Running `git-semver current --repo <path>` and `git-semver current --repo=<path>` against an isolated Git repository prints the highest reachable canonical SemVer version to `stdout` with empty `stderr` and exits `0` across:
  - Newly initialized repository with zero commits (unborn `HEAD`) -> `0.0.0`.
  - Repository with commits and no tags, or only non-SemVer tags (`release-2026`, `v1.0`, `latest`, `V1.2.3`) -> `0.0.0`.
  - Lightweight tags, annotated tags, and mixed `v`-prefixed and bare tags (e.g., `v1.0.0`, `1.2.0`, annotated `v1.3.0`) -> highest canonical version (`1.3.0`) with non-SemVer tags silently ignored.
  - Pre-release precedence (`1.1.0` and `1.2.0-rc.1` -> `1.2.0-rc.1`; adding `1.2.0` -> `1.2.0`).
  - Equal-precedence tags with differing build metadata (e.g., `1.2.0+a` and `1.2.0+b`, even when `git config tag.sort -refname` is configured) -> preserves build metadata and returns the deterministic winner (`1.2.0+b`).
  - Unreachable tags on an unmerged branch -> ignored in favor of tags reachable from `HEAD`.
  - Detached `HEAD` at an older commit -> returns only the highest tag reachable from that detached commit, ignoring tags on newer commits.
  - `--repo` pointing to a nested subdirectory inside a Git repository -> resolves the enclosing repository and prints the highest reachable version.
  - `--repo` pointing to a bare Git repository (`git init --bare`) -> returns `0.0.0` when empty/unborn and returns the highest reachable SemVer tag when populated.
- [x] Running `git-semver current` fails with non-zero exit code, empty `stdout`, and a clear non-empty diagnostic message on `stderr` for:
  - Non-existent `--repo` path.
  - `--repo` pointing to a regular file rather than a directory.
  - `--repo` pointing to a non-Git directory (or running `git-semver current` with CWD in a non-Git directory).
  - Missing or empty `--repo` value (`git-semver current --repo`, `git-semver current --repo=`, `git-semver current --repo ""`).
  - Duplicate `--repo` flags (`git-semver current --repo /a --repo /b`, `git-semver current --repo=/a --repo=/b`).
  - Extra positional arguments (`git-semver current extra`, `git-semver current --repo . extra`).
  - Unknown or unsupported flags (`git-semver current --unknown`, `git-semver current --json`, `git-semver current --all-tags`, `git-semver current --help`, `git-semver current -h`).
- [x] Existing WO-001 commands (`parse`, `bump`, `--version` / `-V`, `--help` / `-h`) continue to behave without regression.
- [x] `Cargo.toml` keeps `[dependencies]` empty, `src/main.rs` and `src/git.rs` are each under 500 lines, and `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`.

## Verification
- **`./scripts/verify.sh`:** PASS (3s) (commit `4e0c41e`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
