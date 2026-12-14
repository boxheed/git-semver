# WO-007: Self-Hosting Release Automation & Multi-OS Packaging

- **Status:** Done
- **Branch:** `feat/wo-007-release-automation`

## Goal
Add a self-hosting release build, verification, and multi-OS binary packaging workflow for `git-semver` (building on WO-001 through WO-006 and ADR-001) that uses `git-semver` itself (`next`, `changelog`, `tag`) as the single source of truth for version calculation, release notes generation, local tag creation, and deterministic release artifact staging under `dist/<tag>/`.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, Rust `std` only, modular layout, files strictly under 500 lines)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md` through `docs/work-orders/WO-006-json-and-changelog.md`
- Factory Boundary Note: Because `scripts/` and `.github/` are protected paths during `/factory-build` (per `AGENTS.md`), the executable release pipeline lives at `tools/release.sh` (unprotected) and the GitHub Actions cross-OS release workflow template is documented in `docs/RELEASE.md`.

## Affected Boundaries
- `tools/release.sh` (new executable `0755` bash script, strictly `< 500` lines): self-hosting release orchestration script using `git-semver` (`next --json`, `tag --dry-run --json`, `changelog`, `tag --json`), Cargo verification, cross-OS target discovery, archive packaging, and `SHA256SUMS` generation.
- `.gitignore`: add `dist/` so staged release artifacts never pollute `git status` or trigger dirty-tree errors.
- `docs/RELEASE.md` (new documentation file, `< 500` lines): concise operator guide covering `tools/release.sh` usage, options, the multi-OS target matrix, `SHA256SUMS` verification, a ready-to-copy GitHub Actions multi-OS release workflow template (`.github/workflows/release.yml`), and how the factory workflow (`run-wo.sh` / `ship-wo.sh` / `pull-outbox.sh`) fits around human-initiated releases.
- `tests/release_script.rs` (new Rust integration test file, strictly `< 500` lines): automated black-box tests exercising `tools/release.sh` against isolated temporary Git repositories using `env!("CARGO_BIN_EXE_git-semver")` with both a fast stubbed `cargo` harness (for deterministic scenario/error/cross-target/packaging coverage) and a real host `cargo` build test (compiling, staging, verifying `SHA256SUMS`, and executing the extracted binary).
- `src/` and `Cargo.toml` remain untouched (zero new crate dependencies; zero regressions to existing `parse`, `bump`, `current`, `next`, `tag`, `changelog`, `--help`/`-h`, and `--version`/`-V` commands).

## Design Specification

### CLI Interface (`tools/release.sh`)
- Executable (`chmod 0755`), `#!/usr/bin/env bash`, `set -euo pipefail`, `bash -n`-clean, and written to `shellcheck` standards (quoted expansions, safe array handling, no unguarded word splitting).
- **Invocation:**
  `tools/release.sh [--repo <path>] [--out-dir <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] [--targets <csv>] [-h|--help]`
- **Options:**
  - `--repo <path>` / `--repo=<path>`: Git repository root containing `Cargo.toml` (defaults to the repository root resolved relative to `tools/release.sh`). Must exist as a directory containing `Cargo.toml`.
  - `--out-dir <path>` / `--out-dir=<path>`: Base output directory for staged releases (defaults to `<repo>/dist`). Final staged directory is `<out-dir>/<tag>/`.
  - `--pre <id>` / `--pre=<id>`: Forwarded to `git-semver next` and `git-semver tag`.
  - `--build <meta>` / `--build=<meta>`: Forwarded to `git-semver next` and `git-semver tag`.
  - `--prefix <str>` / `--prefix=<str>`: Forwarded to `git-semver tag` (defaults to `git-semver tag`'s `v` prefix when omitted; empty `--prefix ""` or `--prefix=` is allowed for bare version tags).
  - `--lightweight`: Forwarded to `git-semver tag` to create a lightweight tag instead of an annotated tag.
  - `--allow-dirty`: Forwarded to `git-semver tag` to permit releasing from a dirty working tree.
  - `--dry-run`: Fast plan-only pre-flight mode (see execution order below).
  - `--targets <csv>` / `--targets=<csv>`: Optional comma-separated list of Rust target triples to build. Reject empty values or empty comma-separated entries.
  - `-h`, `--help`: Print usage help to `stdout`, empty `stderr`, and exit `0`.
- **Argument Validation:**
  - Accept flags in any order.
  - Reject unknown flags, extra positional arguments, duplicate flags, missing flag values, or empty values for `--repo`, `--out-dir`, `--pre`, `--build`, and `--targets` with a clear `error: ...` message on `stderr` and non-zero exit (creating zero tags or artifacts).

### Environment Hygiene & Tool Discovery
- Unset ambient Git override variables at script startup (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`) so all `git` and `git-semver` operations target `--repo` exclusively.
- Use a per-UID Cargo target directory by default:
  `export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/cargo-target-$(id -u)}"`
  (Never default to shared `/tmp/cargo-target`.)
- Support optional environment overrides for deterministic/hermetic testing and CI customization:
  - `GIT_SEMVER_BIN`: Executable path to `git-semver`. When unset, build `git-semver` from `<repo>/Cargo.toml` using `"$CARGO_BIN" build --manifest-path "$REPO_ROOT/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" --quiet` and use `"$CARGO_TARGET_DIR/debug/git-semver"`.
  - `CARGO_BIN`: Path/command for `cargo` (default: `cargo`).
  - `RUSTC_BIN`: Path/command for `rustc` (default: `rustc`).
  - `RUSTUP_BIN`: Path/command for `rustup` (default: `rustup` if on `PATH`, else empty). Setting `RUSTUP_BIN=""` forces the `rustc` sysroot fallback discovery path.
- Require `jq` (for parsing `git-semver --json` output), `tar`, and a SHA-256 tool (`sha256sum` on Linux, falling back to `shasum -a 256` on macOS). Fail cleanly with `error: ...` on `stderr` if a required tool is missing.
- Never run `git push`, never modify `Cargo.toml` version, and never touch `/outbox` or `.worktrees/`.

### Multi-OS Target Matrix & Installed Target Discovery
- **Canonical Target Matrix (8 targets across Linux, macOS, Windows):**
  1. `x86_64-unknown-linux-gnu`
  2. `x86_64-unknown-linux-musl`
  3. `aarch64-unknown-linux-gnu`
  4. `aarch64-unknown-linux-musl`
  5. `x86_64-apple-darwin`
  6. `aarch64-apple-darwin`
  7. `x86_64-pc-windows-gnu`
  8. `x86_64-pc-windows-msvc`
- **Discovery Rules:**
  - Detect the host target triple from `"$RUSTC_BIN" -vV` (`host:` field).
  - Discover installed targets:
    - When `RUSTUP_BIN` is non-empty and executable: read targets from `"$RUSTUP_BIN" target list --installed`.
    - Otherwise (e.g., containers or distros without `rustup`): inspect subdirectories of `"$("$RUSTC_BIN" --print sysroot)/lib/rustlib"` (excluding non-target metadata directories such as `etc` and `src`) and always include the detected host triple.
  - **Default mode (no `--targets` flag):**
    - Ensure the host target is scheduled to build (even if the host triple is outside the 8 canonical targets) plus every canonical target that is installed on the host.
    - Mark every uninstalled canonical target as skipped and report it clearly on `stdout` (e.g., `SKIP <target> (not installed)`) without failing.
  - **Explicit `--targets <csv>` mode:**
    - Every explicitly requested target MUST be installed; if any requested target is not installed, fail cleanly (`error: requested target '<triple>' is not installed`) before verification, building, staging, or tagging.

### Self-Hosting Execution Order (Atomic / Rollback-Safe)
1. **Argument & tool validation** plus resolving/building `GIT_SEMVER_BIN` (into `CARGO_TARGET_DIR`, outside `<repo>`).
2. **Pre-flight version & tag validation (read-only, zero side effects):**
   - Query `"$GIT_SEMVER_BIN" next --repo "$REPO_ROOT" [--pre ...] [--build ...] --json`.
     - Parse `current`, `next`, and `bump` via `jq`.
     - If `bump` is `null`, fail cleanly (`error: no SemVer bump required ...`) on `stderr` and exit non-zero (zero tags or artifacts created).
   - Query `"$GIT_SEMVER_BIN" tag --repo "$REPO_ROOT" [--pre ...] [--build ...] [--prefix ...] [--lightweight] [--allow-dirty] --dry-run --json`.
     - Reuses all `git-semver tag` safety guardrails (dirty working tree rejection unless `--allow-dirty`, Git ref-format validation, existing-tag rejection, and Git identity validation for annotated tags).
     - Parse `tag`, `version`, and `kind` via `jq`.
   - Reject any computed `<tag>` containing `/`, `\`, or `..` so `<out-dir>/<tag>` and archive filenames remain strictly flat within `<out-dir>`.
   - Verify `<out-dir>/<tag>` does not already exist; if it exists, fail cleanly (`error: release directory already exists: ...`) with zero tags or modifications.
   - Resolve target plan (`BUILD` vs `SKIP` lists, enforcing explicit `--targets` availability).
3. **Generate deterministic release notes (before tagging):**
   - Run `"$GIT_SEMVER_BIN" changelog --repo "$REPO_ROOT"` so the range captures `<previous-winning-tag>..HEAD` (or start of history if untagged).
   - Format `RELEASE_NOTES.md` deterministically as `# Release <tag>` followed by a blank line and the `git-semver changelog` Markdown output (terminated by a single trailing newline).
4. **`--dry-run` short-circuit:**
   - Print a clear plan summary to `stdout` including:
     - Tag, version, current version, bump type, tag kind (`annotated` or `lightweight`), target output directory (`<out-dir>/<tag>`).
     - Target matrix status (`PLAN <target>` / `SKIP <target> (not installed)`).
     - Preview of the generated release notes.
   - Exit `0` without running `cargo fmt`/`clippy`/`test`, without building binaries, without creating `<out-dir>/<tag>`, and without creating any Git tag.
5. **Verification Gate (before release builds):**
   - Run in `<repo>` with per-UID `CARGO_TARGET_DIR`:
     - `"$CARGO_BIN" fmt --check`
     - `"$CARGO_BIN" clippy --all-targets -- -D warnings`
     - `"$CARGO_BIN" test`
   - If any check fails, exit non-zero immediately with zero tags and zero `dist/` artifacts created.
6. **Build & Package in Temporary Staging Directory (`mktemp -d` with `EXIT` cleanup trap):**
   - Create an isolated temporary staging directory cleaned up automatically on failure/exit.
   - Write `RELEASE_NOTES.md` into the staging directory.
   - For each target to build:
     - Run `(cd "$REPO_ROOT" && "$CARGO_BIN" build --release --target "$target")`.
     - Verify the built binary exists at `"$CARGO_TARGET_DIR/$target/release/git-semver"` (or `git-semver.exe` for `*-windows-*`).
     - Package the binary and `RELEASE_NOTES.md` under a top-level folder `git-semver-<tag>-<target>/`:
       - Unix targets: `git-semver-<tag>-<target>.tar.gz` (via `tar -czf`).
       - Windows targets (`*-windows-*`): `git-semver-<tag>-<target>.zip` when `zip` is available; if `zip` is unavailable on the host, fall back to `git-semver-<tag>-<target>.tar.gz` with a clear notice on `stderr`.
   - Compute deterministic `SHA256SUMS` inside the staging directory covering `RELEASE_NOTES.md` and every packaged archive, sorted in `LC_ALL=C` filename order, using relative filenames (`<64-hex-sha256>  <filename>`) so `(cd "<out-dir>/<tag>" && sha256sum -c SHA256SUMS)` succeeds.
7. **Create Local Release Tag (only after verification and staging succeed):**
   - Run `"$GIT_SEMVER_BIN" tag --repo "$REPO_ROOT" [--pre ...] [--build ...] [--prefix ...] [--lightweight] [--allow-dirty] --json`.
   - Because staging occurred outside `<repo>`, the working tree has not been dirtied by release artifacts even if `<out-dir>` is inside a repository without `.gitignore`.
   - If `git-semver tag` fails, exit non-zero and let the `EXIT` trap clean up the temporary staging directory (leaving zero `dist/<tag>/` artifacts).
8. **Finalize Release Output & Report:**
   - Create `<out-dir>` if needed and move the staged directory into `<out-dir>/<tag>` (supporting cross-filesystem moves safely if `/tmp` and `<out-dir>` reside on different filesystems).
   - Print a concise release summary to `stdout` reporting the created tag, version, built targets, skipped targets, artifact directory, and a reminder that pushing tags / publishing (`git push`, `pull-outbox.sh`) is performed manually by the human operator.

### Documentation (`docs/RELEASE.md`)
- Document:
  1. Prerequisites and self-hosting architecture (`git-semver next` -> `changelog` -> verify -> build/package -> `tag` -> `dist/<tag>/`).
  2. Common `tools/release.sh` invocations (`--dry-run`, standard release, pre-release `--pre rc.1`, custom `--prefix`, `--lightweight`, `--targets`).
  3. The 8-target cross-OS matrix, archive naming conventions, and `sha256sum -c SHA256SUMS` / `shasum -a 256 -c SHA256SUMS` verification commands.
  4. A complete, copy-ready GitHub Actions workflow template (`.github/workflows/release.yml`, intentionally documented rather than committed under protected `.github/`) that runs on tag push (`v*`), builds Linux (`gnu`/`musl`, `x86_64`/`aarch64`), macOS (`x86_64`/`aarch64`), and Windows (`x86_64`) binaries, runs tests, generates release notes via `git-semver changelog`, produces `SHA256SUMS`, and publishes GitHub Release assets.
  5. How the factory workflow (`run-wo.sh`, `ship-wo.sh`, `pull-outbox.sh`) fits around local release preparation and manual `git push` by the human operator.

### Automated Tests (`tests/release_script.rs`)
- Keep `tests/release_script.rs` strictly under 500 lines and isolated in temporary directories (never mutating `/workspace`).
- Test cases using `env!("CARGO_BIN_EXE_git-semver")` + stubbed `CARGO_BIN` (fast, deterministic):
  1. `--help` / `-h` exits `0` with usage text on `stdout` and empty `stderr`.
  2. `--dry-run` computes expected version/tag and changelog preview, reports host `PLAN` and missing cross-targets `SKIP`, exits `0`, and creates **no** Git tag, **no** `dist/` directory, and does not invoke `cargo fmt`/`clippy`/`test`/`build`.
  3. No-bump repository (only `chore:` commits or already tagged at `HEAD`) fails with non-zero exit, `error:` on `stderr`, and creates no tag or `dist/` directory.
  4. Dirty working tree fails cleanly without `--allow-dirty` (no tag, no `dist/`) and succeeds with `--allow-dirty`.
  5. Existing tag fails cleanly before verification/build (no `dist/` directory created).
  6. Verification failure (e.g., stubbed `cargo clippy` or `cargo test` returning non-zero) fails cleanly and creates **no** Git tag and **no** `dist/<tag>/` directory.
  7. Full release with stubbed `cargo` + `RUSTUP_BIN=""` (exercising `rustc` sysroot fallback) creates the local Git tag (both default annotated and `--lightweight`, plus `--pre`/`--build`/`--prefix` coverage), generates `RELEASE_NOTES.md` containing the pre-tag commits (not empty!), stages `git-semver-<tag>-<host>.tar.gz` and `SHA256SUMS`, verifies `sha256sum -c SHA256SUMS`, and cleanly reports missing cross-targets as skipped.
  8. Explicit `--targets` fails cleanly when requesting an uninstalled target (no tag, no `dist/`), and succeeds when requesting installed targets (including Windows `.zip` archive verification using a stubbed `RUSTUP_BIN` + `CARGO_BIN` emitting `git-semver.exe`).
  9. Rejects unsafe `--prefix` containing `/` (no tag, no `dist/`) and pre-existing `<out-dir>/<tag>` directory (no tag created).
- End-to-end host build test using real `cargo` + `rustc` on a minimal isolated temporary Cargo Git repo (with `package.name = "git-semver"` and a tiny `src/main.rs`): runs `tools/release.sh` end-to-end with real `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release --target <host>`, verifies the created Git tag, verifies `SHA256SUMS` via `sha256sum -c`, extracts the `.tar.gz` archive, and executes the packaged `git-semver` binary.

## Non-Goals and Constraints
- Zero external crate dependencies: `[dependencies]` in `Cargo.toml` MUST remain empty.
- No automatic `git push`, credential handling, remote API calls, or mutations to `/outbox` or `.worktrees/`.
- No mutation of `Cargo.toml` version during release (Git tags remain the single source of truth).
- Keep every source file under `src/`, every test file under `tests/`, and `tools/release.sh` strictly under 500 lines.
- Always use per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"` by default (never shared `/tmp/cargo-target`).
- Do NOT modify protected governance, script, workflow, or acceptance-test paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`) during `/factory-build`.
- Preserve all existing `git-semver` CLI subcommands (`parse`, `bump`, `current`, `next`, `tag`, `changelog`, `--help`/`-h`, `--version`/`-V`) without regression.

## Acceptance Criteria
- [x] `tools/release.sh` exists, is executable (`0755`), passes `bash -n`, is strictly under 500 lines, and running `tools/release.sh --help` (and `-h`) exits `0` with empty `stderr` and prints usage documentation covering `--repo`, `--out-dir`, `--pre`, `--build`, `--prefix`, `--lightweight`, `--allow-dirty`, `--dry-run`, and `--targets`.
- [x] Running `tools/release.sh --repo <tmp-repo> --dry-run` against a clean temporary Git repository with bumping Conventional Commits exits `0`, prints the computed tag/version, target plan (host planned, unavailable cross-targets skipped), and `git-semver changelog` preview to `stdout`, and leaves **zero** new Git tags and **zero** `dist/` artifacts.
- [x] Running `tools/release.sh --repo <tmp-repo>` against a repository with no bump required (`bump == null`), or where the computed tag already exists, or where `<out-dir>/<tag>` already exists, fails with non-zero exit, prints a clear `error: ...` message on `stderr`, and creates **zero** tags and **zero** release artifacts.
- [x] Running `tools/release.sh --repo <tmp-repo>` against a repository with uncommitted changes fails with non-zero exit and creates zero tags/artifacts without `--allow-dirty`, and succeeds when `--allow-dirty` is passed.
- [x] When verification (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, or `cargo test`) or `cargo build --release` fails, `tools/release.sh` exits non-zero and leaves **zero** newly created Git tags and **zero** `dist/<tag>/` artifacts (rollback-safe ordering).
- [x] Running `tools/release.sh --repo <tmp-repo>` end-to-end against a clean temporary Cargo Git repository (including when `rustup` is absent and `rustc` sysroot fallback is used) runs verification, builds the native host release binary using per-UID `CARGO_TARGET_DIR`, stages `dist/<tag>/RELEASE_NOTES.md` (containing the pre-tag changelog entries), `dist/<tag>/git-semver-<tag>-<host-triple>.tar.gz` (containing the executable binary and `RELEASE_NOTES.md`), and `dist/<tag>/SHA256SUMS` (passing `sha256sum -c SHA256SUMS`), creates the local Git tag via `git-semver tag`, cleanly reports missing cross-OS targets as skipped, and never executes `git push` or modifies `Cargo.toml`.
- [x] Forwarding `--pre <id>`, `--build <meta>`, `--prefix <str>` (including empty `--prefix ""`), and `--lightweight` produces the exact tag, version, tag kind, and staged `dist/<tag>/` artifacts matching `git-semver next` / `git-semver tag`, while unsafe `--prefix` values containing `/` or `..` are rejected cleanly before creating tags or artifacts.
- [x] Passing `--targets <triple>` with an uninstalled target fails cleanly before verification/build/tagging (zero side effects), while packaging a Windows target (`*-windows-*`) produces a `.zip` archive when `zip` is available (containing `git-semver.exe` and `RELEASE_NOTES.md`) with a valid entry in `SHA256SUMS`.
- [x] `.gitignore` ignores `dist/`, `docs/RELEASE.md` documents the self-hosting flow, 8-target cross-OS matrix, checksum verification, GitHub Actions release workflow template, and `run-wo.sh` / `ship-wo.sh` / `pull-outbox.sh` operator workflow, and no protected paths (`scripts/`, `.github/`, `AGENTS.md`, etc.) are modified.
- [x] `Cargo.toml` keeps `[dependencies]` empty, all existing `git-semver` subcommands continue working without regression, every file under `src/`, `tests/`, and `tools/release.sh` is strictly under 500 lines, and `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`.

## Verification
- **`./scripts/verify.sh`:** PASS (8s) (commit `e8c4882`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
