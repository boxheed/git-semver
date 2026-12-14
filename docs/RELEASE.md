# Release Automation & Multi-OS Packaging Guide

`git-semver` uses a self-hosting release pipeline (`tools/release.sh`) in which `git-semver` itself computes the next version, validates Git tag preconditions, generates Conventional Commits release notes, and creates the local release tag only after verification and artifact staging succeed.

## Self-Hosting Architecture & Prerequisites

Execution order in `tools/release.sh` is rollback-safe and strictly local:

1. **Version & Tag Pre-flight (read-only):** Runs `git-semver next --json` (failing if `bump == null`) and `git-semver tag --dry-run --json` (enforcing clean working tree unless `--allow-dirty`, ref validation, existing-tag checks, and Git identity for annotated tags). Rejects unsafe tags containing `/`, `\`, or `..`, and verifies `<out-dir>/<tag>` does not already exist.
2. **Release Notes Generation:** Runs `git-semver changelog` before creating the new tag so the range covers `<previous-tag>..HEAD` (or repository start when untagged), producing `RELEASE_NOTES.md` with `# Release <tag>`.
3. **Dry-Run Short-Circuit (`--dry-run`):** Prints the release plan, target matrix (`PLAN` vs `SKIP`), and release notes preview to `stdout` and exits `0` without running Cargo checks, building binaries, creating `dist/`, or tagging.
4. **Verification Gate:** Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` using per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
5. **Isolated Build & Packaging:** Compiles release binaries in `CARGO_TARGET_DIR`, stages archives and `RELEASE_NOTES.md` in an isolated `mktemp -d` directory, and writes deterministic `LC_ALL=C`-sorted `SHA256SUMS`.
6. **Local Tagging & Atomic Output Move:** Runs `git-semver tag` only after verification and packaging succeed, then moves staged artifacts into `<out-dir>/<tag>/`.

Key invariants:
- `Cargo.toml` version and `[dependencies]` are never modified during releases; Git tags remain the single source of truth.
- `tools/release.sh` never runs `git push` and never touches `/outbox` or `.worktrees/`.
- Required tools: `cargo`, `rustc`, `jq`, `tar`, and `sha256sum` (or `shasum -a 256` on macOS); `zip` is used for Windows `.zip` archives (falling back to `.tar.gz` with a notice on `stderr` if `zip` is unavailable); `rustup` is optional (falls back to `rustc --print sysroot`).

## `tools/release.sh` Usage & Options

```text
tools/release.sh [--repo <path>] [--out-dir <path>] [--pre <id>] [--build <meta>] \
                 [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] \
                 [--targets <csv>] [-h|--help]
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
| `--dry-run` | Print release plan, target matrix, and changelog preview without mutating anything. |
| `--targets <csv>` | Comma-separated Rust target triples to build (all must be installed). |
| `-h`, `--help` | Print usage documentation and exit `0`. |

Environment overrides:
- `CARGO_TARGET_DIR`: defaults to `/tmp/cargo-target-$(id -u)` (never shared `/tmp/cargo-target`).
- `GIT_SEMVER_BIN`: pre-built `git-semver` binary (built from `<repo>/Cargo.toml` when unset).
- `CARGO_BIN`, `RUSTC_BIN`, `RUSTUP_BIN`: override toolchain binaries (`RUSTUP_BIN=""` forces `rustc` sysroot discovery).

### Common Invocations

```bash
# Preview next release version, target matrix, and changelog without side effects
tools/release.sh --dry-run

# Standard local release (creates annotated tag vX.Y.Z and stages dist/vX.Y.Z/)
tools/release.sh

# Pre-release with build metadata and custom prefix
tools/release.sh --pre rc --build 20261214 --prefix rel-

# Bare version tag (no prefix) and lightweight tag
tools/release.sh --prefix "" --lightweight

# Explicit target subset (all listed targets must be installed)
tools/release.sh --targets x86_64-unknown-linux-gnu,x86_64-unknown-linux-musl
```

## Multi-OS Target Matrix & Checksum Verification

Canonical 8-target matrix (uninstalled targets are reported as `SKIP <target> (not installed)` unless requested explicitly via `--targets`):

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

## GitHub Actions Release Workflow Template

Because `.github/` is a protected path in this repository's factory configuration, copy the template below into `.github/workflows/release.yml` when configuring CI releases on GitHub:

```yaml
name: Release

on:
  push:
    tags:
      - 'v*'

permissions:
  contents: write

jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - run: cargo fmt --check
      - run: cargo clippy --all-targets -- -D warnings
      - run: cargo test

  build:
    needs: verify
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64-unknown-linux-gnu
            os: ubuntu-latest
            archive: tar.gz
          - target: x86_64-unknown-linux-musl
            os: ubuntu-latest
            archive: tar.gz
            apt: musl-tools
          - target: aarch64-unknown-linux-gnu
            os: ubuntu-latest
            archive: tar.gz
            apt: gcc-aarch64-linux-gnu
            linker: aarch64-linux-gnu-gcc
          - target: aarch64-unknown-linux-musl
            os: ubuntu-latest
            archive: tar.gz
            use_cross: true
          - target: x86_64-apple-darwin
            os: macos-latest
            archive: tar.gz
          - target: aarch64-apple-darwin
            os: macos-latest
            archive: tar.gz
          - target: x86_64-pc-windows-gnu
            os: windows-latest
            archive: zip
          - target: x86_64-pc-windows-msvc
            os: windows-latest
            archive: zip
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}
      - name: Install Linux cross packages
        if: matrix.apt != ''
        run: sudo apt-get update && sudo apt-get install -y ${{ matrix.apt }}
      - name: Install cross for aarch64-unknown-linux-musl
        if: matrix.use_cross
        run: cargo install cross --locked
      - name: Build release binary
        shell: bash
        env:
          CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER: ${{ matrix.linker }}
        run: |
          if [[ "${{ matrix.use_cross }}" == "true" ]]; then
            cross build --release --target "${{ matrix.target }}"
          else
            cargo build --release --target "${{ matrix.target }}"
          fi
      - name: Generate release notes and package archive
        shell: bash
        env:
          TAG: ${{ github.ref_name }}
          TARGET: ${{ matrix.target }}
          ARCHIVE: ${{ matrix.archive }}
        run: |
          cargo build --release --bin git-semver
          mkdir -p "release-stage/git-semver-${TAG}-${TARGET}"
          {
            printf '# Release %s\n\n' "$TAG"
            ./target/release/git-semver changelog --to "$TAG"
          } > "release-stage/git-semver-${TAG}-${TARGET}/RELEASE_NOTES.md"
          if [[ "$TARGET" == *-windows-* ]]; then
            cp "target/${TARGET}/release/git-semver.exe" "release-stage/git-semver-${TAG}-${TARGET}/git-semver.exe"
            powershell -Command "Compress-Archive -Path 'release-stage/git-semver-${TAG}-${TARGET}' -DestinationPath 'git-semver-${TAG}-${TARGET}.zip'"
          else
            cp "target/${TARGET}/release/git-semver" "release-stage/git-semver-${TAG}-${TARGET}/git-semver"
            tar -czf "git-semver-${TAG}-${TARGET}.tar.gz" -C release-stage "git-semver-${TAG}-${TARGET}"
          fi
      - uses: actions/upload-artifact@v4
        with:
          name: dist-${{ matrix.target }}
          path: git-semver-${{ github.ref_name }}-${{ matrix.target }}.${{ matrix.archive }}

  publish:
    needs: build
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: dtolnay/rust-toolchain@stable
      - uses: actions/download-artifact@v4
        with:
          path: artifacts
          merge-multiple: true
      - name: Generate release notes and SHA256SUMS
        shell: bash
        env:
          TAG: ${{ github.ref_name }}
        run: |
          cargo run --quiet -- changelog --to "$TAG" > changelog.md
          {
            printf '# Release %s\n\n' "$TAG"
            cat changelog.md
          } > artifacts/RELEASE_NOTES.md
          (cd artifacts && LC_ALL=C sha256sum $(ls -1 | LC_ALL=C sort) > SHA256SUMS)
      - uses: softprops/action-gh-release@v2
        with:
          body_path: artifacts/RELEASE_NOTES.md
          files: artifacts/*
```

## Factory Workflow Integration (`run-wo.sh`, `ship-wo.sh`, `pull-outbox.sh`)

1. **Automated WO Delivery:** Work Orders are implemented and verified in isolated factory clones via `run-wo.sh` and staged for review/integration via `ship-wo.sh`. Neither step creates release tags or pushes directly to remote remotes.
2. **Pull & Merge to Main:** The human operator runs `pull-outbox.sh` to inspect and land approved Work Orders onto the main branch.
3. **Human-Initiated Release Preparation:** On a clean main checkout, preview with `tools/release.sh --dry-run`, then run `tools/release.sh` to verify, stage `dist/<tag>/` (gitignored), and create the signed/annotated local Git tag.
4. **Manual Push & CI Publish:** After reviewing `dist/<tag>/RELEASE_NOTES.md` and verifying `SHA256SUMS`, the operator pushes the tag manually (`git push origin <tag>`) to trigger the GitHub Actions release workflow.
