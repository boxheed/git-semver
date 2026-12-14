# Release Automation & Multi-OS Packaging Guide

`git-semver` uses a single self-hosting release pipeline (`tools/release.sh` invoked by `workflows/release.yml`) in which `git-semver` itself computes the next version, validates Git tag preconditions, generates Conventional Commits release notes, and creates the release tag only after verification and artifact staging succeed.

## Unified Architecture & Local Guardrail

Execution order in `tools/release.sh` is rollback-safe:

1. **CLI Parsing & Local Guardrail:** Parses flags in any order. When `--dry-run` is not set, `--allow-local-tag` is not set, and `CI != "true"`, `tools/release.sh` exits non-zero immediately with an `error:` message before running `cargo`, touching `dist/`, or creating Git tags. This prevents accidental local tag creation from colliding with CI releases published from `main`.
2. **Version & Tag Pre-flight (read-only):** Runs `git-semver next --json` (failing if `bump == null`) and `git-semver tag --dry-run --json` (enforcing clean working tree unless `--allow-dirty`, ref validation, existing-tag checks, and Git identity for annotated tags). Rejects unsafe tags containing `/`, `\`, or `..`, and verifies `<out-dir>/<tag>` does not already exist.
3. **Release Notes Generation:** Runs `git-semver changelog` before creating the new tag so the range covers `<previous-tag>..HEAD` (or repository start when untagged), producing `RELEASE_NOTES.md` with `# Release <tag>`.
4. **Dry-Run Short-Circuit (`--dry-run`):** Allowed locally without `--allow-local-tag` or `CI=true`. Prints the release plan, target matrix (`PLAN` vs `SKIP`), and release notes preview to `stdout` and exits `0` without running Cargo checks, building binaries, creating `dist/`, or tagging.
5. **Verification Gate:** Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
6. **Isolated Build & Packaging:** Compiles release binaries in `CARGO_TARGET_DIR`, stages archives and `RELEASE_NOTES.md` in an isolated `mktemp -d` directory, and writes deterministic `LC_ALL=C`-sorted `SHA256SUMS`.
7. **Tagging & Atomic Output Move:** Runs `git-semver tag` only after verification and packaging succeed, then moves staged artifacts into `<out-dir>/<tag>/`.

Key invariants:
- `Cargo.toml` version and `[dependencies]` are never modified during releases; Git tags remain the single source of truth.
- `tools/release.sh` never runs `git push` and never touches `/outbox` or `.worktrees/`.
- Required tools: `cargo`, `rustc`, `jq`, `tar`, and `sha256sum` (or `shasum -a 256` on macOS); `zip` is used for Windows `.zip` archives (falling back to `.tar.gz` with a notice on `stderr` if `zip` is unavailable); `rustup` is optional (falls back to `rustc --print sysroot`).

## `tools/release.sh` Usage & Options

```text
tools/release.sh [--repo <path>] [--out-dir <path>] [--pre <id>] [--build <meta>] \
                 [--prefix <str>] [--lightweight] [--allow-dirty] [--allow-local-tag] \
                 [--dry-run] [--targets <csv>] [-h|--help]
```

| Flag | Description |
| --- | --- |
| `--repo <path>` | Git repository root containing `Cargo.toml` (default: parent of `tools/release.sh`). |
| `--out-dir <path>` | Base output directory for staged artifacts (default: `<repo>/dist`). Final directory is `<out-dir>/<tag>/`. |
| `--pre <id>` | Pre-release identifier forwarded to `git-semver next` and `git-semver tag`. |
| `--build <meta>` | Build metadata forwarded to `git-semver next` and `git-semver tag`. |
| `--prefix <str>` | Tag prefix forwarded to `git-semver tag` (default: `v`; empty `--prefix ""` allowed). |
| `--lightweight` | Create a lightweight Git tag instead of an annotated tag. |
| `--allow-dirty` | Allow releasing when the working tree has uncommitted changes. |
| `--allow-local-tag` | Explicitly allow local tag creation outside CI (`CI != "true"`). |
| `--dry-run` | Print release plan, target matrix, and changelog preview without mutating anything. |
| `--targets <csv>` | Comma-separated Rust target triples to build (all must be installed). |
| `-h`, `--help` | Print usage documentation and exit `0`. |

Environment overrides:
- `CI`: when `CI=true` (such as in GitHub Actions), non-dry-run execution is permitted without `--allow-local-tag`.
- `CARGO_TARGET_DIR`: defaults to `/tmp/cargo-target-$(id -u)` (never shared `/tmp/cargo-target`).
- `GIT_SEMVER_BIN`: pre-built `git-semver` binary (built from `<repo>/Cargo.toml` when unset).
- `CARGO_BIN`, `RUSTC_BIN`, `RUSTUP_BIN`: override toolchain binaries (`RUSTUP_BIN=""` forces `rustc` sysroot discovery).

### Common Local Invocations

```bash
# Preview next release version, target matrix, and changelog safely without side effects
tools/release.sh --dry-run

# Explicit local release (requires --allow-local-tag outside CI)
tools/release.sh --allow-local-tag

# Explicit local pre-release with build metadata and custom prefix
tools/release.sh --allow-local-tag --pre rc --build 20261214 --prefix rel-

# Bare version tag (no prefix) and lightweight tag
tools/release.sh --allow-local-tag --prefix "" --lightweight

# Explicit target subset (all listed targets must be installed)
tools/release.sh --allow-local-tag --targets x86_64-unknown-linux-gnu,x86_64-unknown-linux-musl
```

## Multi-OS Target Matrix & Checksum Verification

Canonical 8-target local matrix in `tools/release.sh` (uninstalled targets are reported as `SKIP <target> (not installed)` unless requested explicitly via `--targets`):

| Target Triple | OS / Toolchain | Archive Format |
| --- | --- | --- |
| `x86_64-unknown-linux-gnu` | Linux x86_64 (glibc) | `git-semver-<tag>-x86_64-unknown-linux-gnu.tar.gz` |
| `x86_64-unknown-linux-musl` | Linux x86_64 (musl) | `git-semver-<tag>-x86_64-unknown-linux-musl.tar.gz` |
| `aarch64-unknown-linux-gnu` | Linux ARM64 (glibc) | `git-semver-<tag>-aarch64-unknown-linux-gnu.tar.gz` |
| `aarch64-unknown-linux-musl` | Linux ARM64 (musl) | `git-semver-<tag>-aarch64-unknown-linux-musl.tar.gz` |
| `x86_64-apple-darwin` | macOS Intel | `git-semver-<tag>-x86_64-apple-darwin.tar.gz` |
| `aarch64-apple-darwin` | macOS Apple Silicon | `git-semver-<tag>-aarch64-apple-darwin.tar.gz` |
| `x86_64-pc-windows-gnu` | Windows x86_64 (MinGW) | `git-semver-<tag>-x86_64-pc-windows-gnu.zip` |
| `x86_64-pc-windows-msvc` | Windows x86_64 (MSVC) | `git-semver-<tag>-x86_64-pc-windows-msvc.zip` |

Each archive unpacks a top-level directory `git-semver-<tag>-<target>/` containing `git-semver` (or `git-semver.exe` on Windows) and `RELEASE_NOTES.md`.

Verify downloaded or staged artifacts before publishing:

```bash
# Linux
(cd dist/v0.1.0 && sha256sum -c SHA256SUMS)

# macOS
(cd dist/v0.1.0 && shasum -a 256 -c SHA256SUMS)
```

## GitHub Actions Main-Branch Release Workflow (`workflows/release.yml`)

The canonical CI workflow lives at `workflows/release.yml` and delegates verification, changelog generation, staging, and tagging to `tools/release.sh` with `CI=true`:

- **Triggers (`push` on `main` + `workflow_dispatch`):**
  - Merging feature branches or `develop` into `main` triggers the `Release` workflow automatically.
  - There is **no** `push.tags` trigger, preventing tag-push trigger loops when CI pushes `refs/tags/<tag>`.
  - `concurrency` uses `group: release-main` with `cancel-in-progress: false` so concurrent merges to `main` serialize cleanly.
- **Clean Skip on Non-Releasing Merges (`bump == null`):**
  - `plan-and-tag` checks `git-semver next --json`. When `bump == null` (for example, `docs:` or `chore:` merges with no `feat`/`fix`/`BREAKING CHANGE` since the latest tag), it outputs `should_release=false`, records a summary notice, and exits `0` without tagging, running `build-matrix`, or creating a GitHub Release.
- **Pipeline Jobs:**
  1. `plan-and-tag` (`ubuntu-latest`): builds `git-semver --release --locked` in `/tmp/cargo-target-$(id -u)`, configures `github-actions[bot]`, runs `tools/release.sh --dry-run` and `tools/release.sh` with `CI=true`, pushes `refs/tags/<tag>`, and uploads `dist/<tag>/RELEASE_NOTES.md` as artifact `release-notes`.
  2. `build-matrix` (gated on `should_release == 'true' && inputs.dry_run != true`): builds `git-semver` at `github.sha` across the 6 native/supported CI targets (`x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl` with `musl-tools`, `aarch64-unknown-linux-gnu` on `ubuntu-24.04-arm`, `x86_64-apple-darwin` & `aarch64-apple-darwin` on `macos-latest`, and `x86_64-pc-windows-msvc` on `windows-latest`), packages each archive with `RELEASE_NOTES.md`, and uploads `dist-${{ matrix.target }}`.
  3. `publish-release` (`ubuntu-latest`): downloads all `dist-*` archives and `release-notes`, generates an `LC_ALL=C`-sorted `SHA256SUMS` covering only the release archives (`git-semver-*.tar.gz` and `git-semver-*.zip`), verifies `sha256sum -c SHA256SUMS`, and idempotently runs `gh release view`/`create`/`edit`/`upload --clobber` (setting `--prerelease` automatically when the SemVer version contains `-`).
- **Manual `workflow_dispatch` Inputs:**
  - `pre` (optional string), `build` (optional string), `prefix` (optional string, default `'v'`), and `dry_run` (boolean, default `false` — validates pre-flight and prints the plan without tagging, running `build-matrix`, or publishing).

### Activating the Workflow on `main` (Post-`ship-wo.sh`)

Because `.github/` is a protected path during automated factory builds, `workflows/release.yml` cannot be written directly under `.github/workflows/` by `/factory-build`. After landing WO-008 via `ship-wo.sh` / `pull-outbox.sh`, activate the workflow on `main`:

```bash
git checkout main
mkdir -p .github/workflows
cp workflows/release.yml .github/workflows/release.yml
git add .github/workflows/release.yml
git commit -m "ci(release): install main-branch release workflow"
git push origin main
```

(Alternatively, `git mv workflows/release.yml .github/workflows/release.yml` if you prefer not to keep the copy at `workflows/release.yml`; check whether `tests/github_workflow.rs` expects `workflows/release.yml` before removing it.)

## Factory Workflow Integration (`run-wo.sh`, `ship-wo.sh`, `pull-outbox.sh`)

1. **Automated WO Delivery:** Work Orders are implemented and verified in isolated clones via `run-wo.sh` and staged via `ship-wo.sh` without creating release tags or pushing to remotes.
2. **Landing onto `main`:** The operator runs `pull-outbox.sh` to merge approved Work Orders (or merges `develop` -> `main`).
3. **CI-Driven Release on `git push origin main`:** Pushing `main` triggers `.github/workflows/release.yml`, which runs `tools/release.sh` with `CI=true`, pushes `refs/tags/<tag>` if `bump != null`, builds all 6 CI targets, verifies `SHA256SUMS`, and publishes the GitHub Release automatically.
4. **Local Dry-Run & Override:** Use `tools/release.sh --dry-run` locally to inspect the next tag/changelog before pushing `main`; only pass `--allow-local-tag` if you intentionally want a local tag outside CI.
