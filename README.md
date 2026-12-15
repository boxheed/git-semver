# git-semver

`git-semver` is a zero-dependency Rust (`std`-only) CLI tool that validates and bumps Semantic Versioning 2.0.0 (`SemVer 2.0.0`) versions, computes current and next versions from Git tags and Conventional Commits, generates Markdown or JSON changelogs, and creates local Git release tags.

- Emits clean, scriptable output on `stdout` (plain text, Markdown, or compact `--json`).
- Prints concise `error: ...` diagnostics on `stderr` and exits non-zero on failure.

## Installation

### Prebuilt Release Archives (Linux / macOS)

Download the archive for your target and `SHA256SUMS` from GitHub Releases, verify the matching checksum line, extract the binary, and place it on your `PATH`:

```bash
TAG="v0.1.0"
# Linux (x86_64 glibc); use "aarch64-apple-darwin" or "x86_64-apple-darwin" on macOS
TARGET="x86_64-unknown-linux-gnu"
ARCHIVE="git-semver-${TAG}-${TARGET}.tar.gz"

curl -fsSLO "https://github.com/<owner>/git-semver/releases/download/${TAG}/${ARCHIVE}"
curl -fsSLO "https://github.com/<owner>/git-semver/releases/download/${TAG}/SHA256SUMS"

# Linux: verify the downloaded archive against SHA256SUMS
grep "  ${ARCHIVE}$" SHA256SUMS | sha256sum -c -

# macOS: verify the downloaded archive against SHA256SUMS
# grep "  ${ARCHIVE}$" SHA256SUMS | shasum -a 256 -c -

tar -xzf "${ARCHIVE}"
mkdir -p ~/.local/bin
mv "git-semver-${TAG}-${TARGET}/git-semver" ~/.local/bin/git-semver
```

You can also install system-wide into `/usr/local/bin/git-semver` if preferred.

**Windows:** Download the matching `.zip` archive (`git-semver-<tag>-x86_64-pc-windows-msvc.zip`) and `SHA256SUMS`, verify the SHA-256 hash with `Get-FileHash`, and extract `git-semver.exe` onto your `PATH`. See [docs/RELEASE.md](docs/RELEASE.md) for the full multi-OS target matrix.

### From Source (`cargo`)

`git-semver` has zero external crate dependencies (`[dependencies]` in `Cargo.toml` is empty; Rust `std` only):

```bash
cargo build --release --locked
cargo install --path .
```

## CLI Usage

Conventional Commits since the latest reachable SemVer tag determine the automatic bump level: `fix:` triggers a `patch` bump, `feat:` triggers a `minor` bump, and `BREAKING CHANGE` footers or `!:` headers trigger a `major` bump.

```bash
# Validate and normalize a SemVer 2.0.0 string
git-semver parse v1.2.3-alpha.1+build.5
git-semver parse 1.2.3 --json

# Bump a version explicitly (supports --pre and --build)
git-semver bump minor 1.2.3
git-semver bump patch 1.2.3 --pre rc --build 20261215
git-semver bump major 1.2.3 --json

# Print highest reachable SemVer tag in a repository (or 0.0.0)
git-semver current
git-semver current --repo /path/to/repo --json

# Compute next version from Git history and Conventional Commits
git-semver next
git-semver next --pre rc.1 --build 42 --json

# Preview or create a local Git tag for the next version
git-semver tag --dry-run --json
git-semver tag --prefix v
git-semver tag --lightweight --allow-dirty

# Generate a Conventional Commits changelog (Markdown or JSON)
git-semver changelog
git-semver changelog --from v0.1.0 --to HEAD --json

# Help and CLI version
git-semver -h
git-semver --help
git-semver -V
git-semver --version
```

## Releases

Merging `develop` (or feature branches) into `main` triggers `.github/workflows/release.yml`, which runs `tools/release.sh` with `CI=true`:

- Skips cleanly when `git-semver next --json` reports `bump == null` (no releasable commits since the last tag).
- Otherwise runs verification, generates `RELEASE_NOTES.md`, creates and pushes the release tag, builds multi-OS archives, writes `SHA256SUMS`, and publishes the GitHub Release.

To preview a release locally without side effects, or to create a local release tag explicitly outside CI:

```bash
tools/release.sh --dry-run
tools/release.sh --allow-local-tag
```

See [docs/RELEASE.md](docs/RELEASE.md) for full details on release automation, options, and the target matrix.

## License

`git-semver` is licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) for the full license text.
