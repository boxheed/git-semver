# WO-003: Conventional Commits 1.0.0 Parser & `next` CLI Subcommand

- **Status:** Done
- **Branch:** `feat/wo-003-conventional-commits`

## Goal
Add Conventional Commits 1.0.0 parsing and next-version calculation to `git-semver` (building on WO-001, WO-002, and ADR-001) by introducing a focused `src/commits.rs` module, extending Git inspection to read commit messages since the latest reachable SemVer tag, and adding the `next` CLI subcommand.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, `std::process::Command` for `git` invocations, thin `src/main.rs`, modular `src/` files under 500 lines, SemVer 2.0.0 pre-release graduate-or-increment bumping and checked `u64` arithmetic)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md`, `docs/work-orders/WO-002-git-tag-discovery.md`

## Affected Boundaries
- `src/commits.rs` (new module: Conventional Commits 1.0.0 parser, breaking-change detection, highest-bump aggregation, and unit tests; `< 500` lines)
- `src/git.rs` or `src/git/mod.rs` + `src/git/tests.rs` (extend reachable tag discovery to return both the winning `Version` and exact tag name with deterministic tie-breaking, read NUL-delimited commit messages since the winning tag or from `HEAD`, and add unit tests; may split `src/git.rs` into `src/git/mod.rs` + `src/git/tests.rs` so every file stays well under 500 lines)
- `src/main.rs` (thin CLI entrypoint updated to wire `mod commits;`, add `next [--repo <path>]` / `--repo=<path>` sharing the `--repo` flag validation rules with `current`, and update `--help` / `-h` usage text; `< 500` lines)
- `tests/cli.rs` (CLI integration tests covering `next` end-to-end scenarios, pre-release graduation, overflow, argument validation, and updated `--help` output; do not touch `tests/acceptance/`)

## Design Specification

### Conventional Commits 1.0.0 Parser (`src/commits.rs`)
- **Line Ending Normalization:** Normalize `\r\n` to `\n` (and strip any trailing `\r` on lines) before parsing header and footer blocks.
- **Header Syntax:** Parse the first line of a commit message against `<type>[(<scope>)][!]: <description>`:
  - `<type>`: non-empty ASCII token matching `[A-Za-z][A-Za-z0-9_-]*` (must begin with an ASCII letter; remaining characters may be ASCII letters, digits, `_`, or `-`).
  - Optional `(<scope>)`: immediately follows `<type>`, enclosed in `(` and `)`. Must be non-empty, must not be whitespace-only, and must not contain `(`, `)`, or newline characters.
  - Optional `!`: immediately precedes `: ` and marks the commit as a breaking change.
  - `: ` delimiter: literal colon followed by an ASCII space (`: `).
  - `<description>`: everything after `: ` on the header line; must be non-empty and not whitespace-only.
  - Malformed headers (e.g., `feat:no-space`, `: missing type`, `feat(): empty scope`, `feat(   ): whitespace scope`, `feat(a(b)): nested`, `feat:   `, `123: numeric type`, `Merge branch 'main'`, `WIP`) are treated as non-conventional commits.
- **Breaking Change Footer Detection:**
  - Only evaluated on commits that have a **valid conventional header**; a non-conventional commit never triggers a bump even if its body/footer contains `BREAKING CHANGE:`.
  - Trim trailing blank lines from the message, then split the message into paragraphs separated by one or more blank lines (lines containing only whitespace count as blank).
  - If there are at least two paragraphs, inspect the lines of the **trailing footer block** (the final paragraph). A breaking footer matches any line starting with the case-sensitive prefix `BREAKING CHANGE: ` or `BREAKING-CHANGE: ` followed by a non-empty, non-whitespace-only description.
  - `BREAKING CHANGE:` / `BREAKING-CHANGE:` lines without a blank line separating them from the header, with an empty/whitespace-only description, without a space after `:`, or appearing only in an earlier body paragraph (followed by a blank line and another non-breaking paragraph) do not trigger a breaking bump.
- **Per-Commit Bump Classification:**
  - `Major`: valid conventional header with `!` OR a valid conventional header with a matching breaking footer in the trailing footer block (applies to any valid `<type>`, e.g., `feat!: ...`, `fix(api)!: ...`, `refactor!: ...`, `chore: ...` with `BREAKING CHANGE: ...`, `FEAT!: ...`).
  - `Minor`: valid conventional header with case-sensitive lowercase type `feat` and no breaking indicator.
  - `Patch`: valid conventional header with case-sensitive lowercase type `fix` and no breaking indicator.
  - `None`: any other valid conventional type (`chore`, `docs`, `refactor`, `perf`, `test`, `ci`, `build`, `style`, `revert`, `FEAT`, `FIX`, etc.) without a breaking indicator, or any non-conventional commit.
- **Aggregation:**
  - Provide a pure aggregation function over a slice or iterator of commit messages returning `Option<BumpKind>` (reusing `BumpKind` from `src/semver.rs`), selecting the highest required bump level (`Major` > `Minor` > `Patch` > `None`).

### Git Commit History Range (`src/git.rs` or `src/git/`)
- **Winning Tag Discovery:**
  - Extend reachable tag selection (reusing `git -C <path> tag --no-column --merged HEAD` and `Version::parse`) so `next` receives both the winning `Version` and the exact raw Git tag name that produced it (or `None` when no reachable SemVer tag exists, defaulting the current version to `0.0.0`).
  - Preserve WO-002 precedence and tie-breaking: compare by `Version::Ord`, break ties by greatest canonical formatted string lexicographically (e.g., `1.2.0+b` > `1.2.0+a` > `1.2.0`), and if two reachable tags share both the same `Version` and canonical string (e.g., `v1.2.0` and `1.2.0` pointing to different commits), break the final tie deterministically by greatest raw tag name lexicographically (`v1.2.0` > `1.2.0`), independent of `git config tag.sort`.
- **Reading Commit Messages:**
  - Continue clearing `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE` on all spawned `git` commands, and preserve WO-002 path, repository, and `HEAD` validation.
  - If `HEAD` is unborn (newly initialized repository with zero commits), return current version `0.0.0` and an empty commit list (no bump).
  - If a winning reachable SemVer tag exists, execute `git -C <path> log --format=%B%x00 refs/tags/<winning-tag>..HEAD` (default `git log` traversal including all commits reachable from `HEAD` and not reachable from the winning tag; do not pass `--first-parent` or `--no-merges`).
  - If no reachable SemVer tag exists and `HEAD` resolves to a commit, execute `git -C <path> log --format=%B%x00 HEAD`.
  - Split `stdout` bytes on NUL (`\0`) so multi-line commit bodies and footers are preserved accurately (ignoring any trailing empty slice after the final NUL byte).
  - Decode each raw commit record lossily (`String::from_utf8_lossy`) so non-UTF-8 bytes in commit bodies/descriptions do not fail execution or drop valid ASCII headers/footers.

### CLI Behaviour (`src/main.rs`)
- **Subcommand:** `git-semver next [--repo <path>]`
  - Supports both `--repo <path>` and `--repo=<path>`, defaulting to `.` when omitted.
  - Apply the exact same `--repo` argument validation rules as `current`: reject missing or empty `--repo` values (`next --repo`, `next --repo=`, `next --repo ""`), duplicate `--repo` flags (`next --repo a --repo b`, `next --repo=a --repo=b`), extra positional arguments (`next extra`, `next --repo . extra`), and unknown/unsupported flags (including `next --help`, `next -h`, `next --pre`, `next --json`).
- **Version Calculation & Output:**
  - Read the current reachable version (or `0.0.0` when untagged/unborn) and commits in range from Git, then aggregate the highest required `Option<BumpKind>` via `src/commits.rs`.
  - If the aggregated bump is `Some(kind)` (`Major`, `Minor`, or `Patch`), compute the next version with `Version::bump(kind)` (reusing ADR-001 pre-release graduation and checked `u64` overflow rules, which also strip pre-release and build metadata) and print the canonical bumped version followed by a newline to `stdout`, empty `stderr`, exit `0`.
  - If the aggregated bump is `None` (no commits since winning tag, unborn `HEAD`, or only non-bumping/non-conventional commits), print the current canonical version unchanged (preserving any pre-release or build metadata on the winning tag, or `0.0.0` when untagged/unborn) followed by a newline to `stdout`, empty `stderr`, exit `0`.
  - On repository errors (non-existent path, regular file path, non-Git directory, broken `HEAD`, `git` failure), version overflow (`u64::MAX`), or invalid CLI arguments, print a clear `error: ...` diagnostic message to `stderr`, empty `stdout`, and exit non-zero.
- **Usage Documentation:** Update `--help` / `-h` usage text to document `next [--repo <path>]` alongside `current`, `parse`, and `bump`.
- **No Regressions:** Preserve existing `parse`, `bump`, `current`, `--help`/`-h`, and `--version`/`-V` CLI behavior.

### Testing
- **Unit tests in `src/commits.rs`:** Cover `feat`, `fix`, scoped headers (`feat(core/api): ...`), `type!:` breaking headers (including `feat!:`, `fix(api)!:`, `refactor!:`, `FEAT!:`), `BREAKING CHANGE:` and `BREAKING-CHANGE:` footers in the trailing footer block (including multi-paragraph bodies with additional trailers and CRLF line endings), non-breaking footers/body text (e.g., `BREAKING CHANGE:` in an earlier body paragraph, missing blank line, empty description, lowercase `breaking change:`, non-conventional header with breaking footer), non-bumping conventional types (`chore`, `docs`, `refactor`, `perf`, `test`, `ci`, `build`, `style`, `revert`, uppercase `FEAT`/`FIX` without `!`), non-conventional messages (`Merge branch ...`, `WIP`), malformed headers (`feat:no-space`, `: missing type`, `feat(): desc`, `feat(  ): desc`, `feat(a(b)): desc`, `feat:   `), and highest-bump aggregation (`Major` > `Minor` > `Patch` > `None`, empty slice -> `None`).
- **Unit tests in `src/git.rs` (or `src/git/tests.rs`):** Using isolated temporary repos (cleaned up on drop, never mutating the project clone), cover unborn `HEAD`, untagged repo with commits, commits after a lightweight or annotated tag, no commits since tag, identical canonical tag tie-breaking (`v1.2.0` vs `1.2.0` on different commits) and `refs/tags/<tag>..HEAD` disambiguation when a branch shares the tag's name, merged side-branch commits included in `<tag>..HEAD`, detached `HEAD`, bare repos, subdirectory `--repo`, and non-UTF-8 commit message decoding.
- **CLI integration tests in `tests/cli.rs`:** Using isolated temporary repos, cover `next` with unborn `HEAD`, untagged repo with commits (`fix` -> `0.0.1`, `feat` -> `0.1.0`, breaking -> `1.0.0`, non-bumping -> `0.0.0`), commits after a tag (`fix` -> patch, `feat` -> minor, `type!:` / `BREAKING CHANGE:` / `BREAKING-CHANGE:` -> major, highest bump wins across multiple commits), no commits since tag (returns current version unchanged), only `docs:`/`chore:`/non-conventional commits since tag (returns current version unchanged), pre-release tag graduation on `next` (e.g., `1.2.0-rc.1` + `fix:` -> `1.2.0`, `1.2.0-rc.1` + `feat!:` -> `2.0.0`, `1.2.0-rc.1` + `docs:` -> `1.2.0-rc.1`), `u64::MAX` overflow error, detached `HEAD`, bare repos, default CWD vs `--repo <path>` / `--repo=<path>`, all invalid `--repo` / CLI flag / repo error cases, and updated `--help` / `-h` output.

## Non-Goals and Constraints
- No `--pre`, `--build`, or pre-release increment flags (deferred to WO-004).
- No Git mutations or `tag` creation (deferred to WO-005).
- No `--json` output or `changelog` subcommand (deferred to WO-006).
- Zero external crate dependencies: `[dependencies]` in `Cargo.toml` must remain empty; use Rust `std` only and invoke `git` via `std::process::Command`.
- Keep `src/main.rs` as a thin CLI entrypoint and keep every modified/added source file strictly under 500 lines.
- Always build and test with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
- Do not modify protected governance, script, or acceptance-test paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`).

## Acceptance Criteria
- [x] Running `git-semver --help` and `git-semver -h` exits `0` with empty `stderr` and prints usage text to `stdout` documenting `next`, `current`, `--repo`, `parse`, and `bump`.
- [x] Running `git-semver next` inside a valid Git repository (without `--repo`) defaults to the current working directory (`.`), computes the next canonical SemVer version, prints it to `stdout` with empty `stderr`, and exits `0`.
- [x] Running `git-semver next --repo <path>` and `git-semver next --repo=<path>` against an isolated Git repository prints the expected canonical SemVer version to `stdout` with empty `stderr` and exits `0` across:
  - Newly initialized repository with zero commits (unborn `HEAD`) -> `0.0.0`.
  - Untagged repository with commits: only non-bumping/non-conventional commits (`docs:`, `chore:`, `Merge branch ...`) -> `0.0.0`; `fix:` -> `0.0.1`; `feat:` -> `0.1.0`; breaking change (`feat!:`, `refactor!:`, or `BREAKING CHANGE:` / `BREAKING-CHANGE:` footer on a valid conventional commit) -> `1.0.0`.
  - Tagged repository (e.g., `v1.2.3`) with no commits since the tag -> `1.2.3` (unchanged).
  - Tagged repository (e.g., `v1.2.3`) with only non-bumping commits (`chore:`, `docs:`, `refactor:`, `perf:`, `test:`, `ci:`, `build:`, `style:`, `revert:`, non-conventional messages, or malformed headers like `feat:no-space` / `: missing type` / `feat(): empty`) -> `1.2.3` (unchanged).
  - Tagged repository (e.g., `v1.2.3`) with commits since the tag: `fix(parser): ...` -> `1.2.4`; `feat(cli): ...` (even alongside `fix:`) -> `1.3.0`; breaking header (`feat!: ...`, `fix(api)!: ...`, `refactor!: ...`) or trailing footer (`BREAKING CHANGE: ...` or `BREAKING-CHANGE: ...` after a blank line on a valid conventional commit, even alongside `feat:` and `fix:`) -> `2.0.0`.
  - Non-breaking footer edge cases after a tag (e.g., `v1.2.3`): a non-conventional commit containing a `BREAKING CHANGE: ...` footer, or a `docs:` commit with `BREAKING CHANGE: ...` only in an earlier body paragraph followed by another non-breaking paragraph, or a `BREAKING CHANGE:` line with an empty value -> `1.2.3` (no bump).
  - Pre-release tag graduation: on `v1.2.0-rc.1`, no bumping commits -> `1.2.0-rc.1`; `fix:` or `feat:` -> `1.2.0`; breaking change -> `2.0.0`. On `v1.2.3-rc.1`, `fix:` -> `1.2.3`; `feat:` -> `1.3.0`; breaking change -> `2.0.0`.
  - Tagged repository where a branch shares the winning tag's name, or where commits arrived via a merged feature branch since the winning tag -> inspects `refs/tags/<winning-tag>..HEAD` accurately without ref ambiguity and bumps based on all commits in the range.
  - Detached `HEAD` at an older commit -> computes the next version solely from the highest tag and commits reachable from that detached `HEAD`, ignoring newer commits/tags.
  - `--repo` pointing to a nested subdirectory inside a Git repository or to a bare Git repository (`git init --bare`, both empty/unborn and populated with tags and commits) -> prints the expected next version.
- [x] Running `git-semver next` fails with non-zero exit code, empty `stdout`, and a clear `error: ...` message on `stderr` for:
  - Non-existent `--repo` path, regular file path, non-Git directory (including CWD in a non-Git directory), or corrupt/unresolvable `HEAD`.
  - Missing or empty `--repo` value (`git-semver next --repo`, `git-semver next --repo=`, `git-semver next --repo ""`).
  - Duplicate `--repo` flags (`git-semver next --repo /a --repo /b`, `git-semver next --repo=/a --repo=/b`).
  - Extra positional arguments (`git-semver next extra`, `git-semver next --repo . extra`).
  - Unknown or unsupported flags (`git-semver next --unknown`, `git-semver next --pre alpha`, `git-semver next --json`, `git-semver next --help`, `git-semver next -h`).
  - Version component overflow (e.g., bumping `patch` on a repo tagged `0.0.18446744073709551615`, or `major` on `18446744073709551615.0.0`).
- [x] Existing WO-001 and WO-002 commands (`parse`, `bump`, `current`, `--version` / `-V`, `--help` / `-h`) continue to behave without regression.
- [x] `Cargo.toml` keeps `[dependencies]` empty, every source file under `src/` is strictly under 500 lines, and `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`.

## Verification
- **`./scripts/verify.sh`:** PASS (4s) (commit `b75cc13`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
