# WO-005: `tag` CLI Subcommand & Safe Local Git Tag Creation

- **Status:** Done
- **Branch:** `feat/wo-005-tag-command`

## Goal
Add the `tag` CLI subcommand and safe local Git tag creation to `git-semver` (building on WO-001 through WO-004 and ADR-001) so users can create annotated or lightweight local Git tags for the computed next SemVer 2.0.0 version with strict pre-flight safety guardrails and `--dry-run` support.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, Rust `std` only, thin `src/main.rs`, modular `src/` files under 500 lines, SemVer 2.0.0 canonical formatting and checked `u64` bumping)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md`, `docs/work-orders/WO-002-git-tag-discovery.md`, `docs/work-orders/WO-003-conventional-commits.md`, `docs/work-orders/WO-004-prerelease-and-build.md`

## Affected Boundaries
- `src/git/` (`src/git/mod.rs`, plus a focused submodule such as `src/git/tag.rs` and unit test module/file so every file stays strictly under 500 lines): add safe local Git tag planning, pre-flight validation, and tag creation (`annotated` default and `--lightweight`), reusing existing `run_git` (with `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE` cleared), repo/HEAD inspection, reachable-tag discovery, and commit traversal.
- `src/main.rs` (thin CLI entrypoint, `< 500` lines): add `tag` subcommand argument parsing, up-front flag validation, dispatch to `src/git` + `src/commits` + `src/semver`, and updated `--help` / `-h` usage text.
- `tests/tag_cli.rs` (new CLI integration test file, `< 500` lines): black-box CLI integration tests covering annotated/lightweight tag creation, `--prefix` (default, custom, empty, invalid), `--pre` / `--build` combinations, `--dry-run`, dirty working tree protection and `--allow-dirty`, bare repos and `--repo <repo>/.git`, detached `HEAD`, `tag.gpgsign=true` / `status.showUntrackedFiles=no` host-config resilience, failure modes, and `--help` / `-h` output. (Leave `tests/cli.rs` and `tests/prerelease_cli.rs` untouched and under 500 lines.)

## Design Specification

### Tag Computation & Pre-Flight Safety Invariants (`src/git/`)
- Reuse the exact same reachable-tag discovery (`src/git`), Conventional Commits bump aggregation (`src/commits.rs`), and `--pre` / `--build` bumping semantics (`src/semver`) as `next`.
- Clear ambient Git environment variables (`GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`) on every spawned `git` subprocess via `std::process::Command` (preserving committer/author env vars such as `GIT_COMMITTER_NAME` / `GIT_COMMITTER_EMAIL` when present).
- Enforce all safety checks **before** creating any tag (and during `--dry-run`):
  1. **Valid repository & resolved `HEAD`:** Reject missing paths, regular files, non-Git directories, invalid/corrupt `HEAD`, and unborn `HEAD` (zero commits) with a clear error on `stderr` and non-zero exit code. Detached `HEAD` at a valid commit is supported.
  2. **Bump required:** Compute `commits::highest_bump(&ctx.commits)` over commits since the winning reachable SemVer tag (or all commits from `HEAD` if untagged). If no bump is triggered (`None` — e.g., zero commits since the winning tag or only non-bumping/non-conventional commits), fail with a clear error on `stderr` and exit non-zero without creating a tag.
  3. **Working-tree cleanliness protection:** Check `git -C <path> rev-parse --is-inside-work-tree`:
     - When `true` and `--allow-dirty` is **not** passed, inspect `git -C <path> status --porcelain --untracked-files=normal` (so a host/repo `status.showUntrackedFiles=no` config cannot hide untracked files). If the output is non-empty (any modified tracked file, staged change, or untracked non-ignored file), fail with a clear error on `stderr` and exit non-zero without creating a tag.
     - When `false` (bare repositories and `--repo <repo>/.git`), skip the working-tree cleanliness check so tagging works without requiring `--allow-dirty`.
     - When `--allow-dirty` is passed, skip the working-tree cleanliness check.
  4. **Tag name construction & validation:**
     - Compute the target canonical SemVer 2.0.0 version using `Version::bump_with_options(kind, &options)` (propagating any checked `u64` overflow error cleanly).
     - Format the tag name as `<prefix><canonical-version>`, where `--prefix` defaults to `"v"` (e.g., `v1.2.3`) and an explicit empty prefix (`--prefix=""` or `--prefix ""`) produces a bare tag (`1.2.3`).
     - Validate that the tag name does **not** start with `'-'` (matching `git tag`'s own tag-name restriction so `--dry-run` and real tag creation agree) and that `git -C <path> check-ref-format refs/tags/<tag>` exits `0`. Reject invalid tag names cleanly with a clear error on `stderr` and non-zero exit code.
  5. **No overwrites:** Check whether `refs/tags/<tag>` already exists (e.g., via `git -C <path> rev-parse --verify --quiet refs/tags/<tag>` or `git -C <path> show-ref --verify --quiet refs/tags/<tag>`), catching both reachable and unreachable existing tags. If the ref already exists, fail with a clear error on `stderr` and exit non-zero (never force-overwrite).

### Dry-Run & Local Tag Creation (`src/git/`)
- **With `--dry-run`:**
  - Execute all CLI validations and all 5 pre-flight safety checks above, print the tag name that would be created (e.g., `v1.2.3`) followed by a newline to `stdout`, empty `stderr`, exit `0`, and make **zero** mutations to the repository.
  - Do **not** require Git committer identity (`user.name` / `user.email`) during `--dry-run`.
- **Default (annotated tag):**
  - Create an unsigned annotated tag at `HEAD` via `git -C <path> tag -a --no-sign -m "Release <tag>" -- <tag> HEAD`.
  - Passing `--no-sign` ensures annotated tags remain deterministic and unsigned even if host/repo Git config sets `tag.gpgsign=true` or `tag.forceSignAnnotated=true`; passing `--` guards against flag injection.
  - If `git tag` fails (e.g., missing Git committer identity `user.name`/`user.email`), surface a clean `error: ...` diagnostic on `stderr` (never panic) and exit non-zero without leaving a created tag.
- **With `--lightweight`:**
  - Create a lightweight tag at `HEAD` via `git -C <path> tag --no-sign -- <tag> HEAD` (passing `--no-sign` so host/repo `tag.gpgsign=true` cannot turn a lightweight tag into a signed annotated tag or invoke an editor).
- **Success output:** Print the created tag name (e.g., `v1.2.3`) followed by a newline to `stdout`, empty `stderr`, and exit `0`.

### CLI Behaviour (`src/main.rs`)
- Add subcommand:
  `git-semver tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run]`
- **Flag syntax & ordering:**
  - Accept all flags in any order after `tag`.
  - Support both space-separated (`--flag <val>`) and `=` (`--flag=<val>`) forms for value-taking flags (`--repo`, `--pre`, `--build`, `--prefix`).
  - Boolean flags (`--lightweight`, `--allow-dirty`, `--dry-run`) take no value; reject `=` forms such as `--dry-run=true` as unexpected flags.
  - Allow explicit empty `--prefix=""` or `--prefix ""` to produce bare SemVer tags (`1.2.3`), while continuing to reject empty `--repo`, `--pre`, and `--build` values (`--repo ""`, `--repo=`, `--pre ""`, `--pre=`, `--build ""`, `--build=`).
  - Reject a space-separated value starting with `'-'` as a missing value for `--pre`, `--build`, and `--prefix` (e.g., `tag --prefix --dry-run`, `tag --prefix -h`, `tag --pre --dry-run`, `tag --build --repo .`), so an omitted value cannot silently swallow a subsequent flag (especially `--dry-run`). Leading-hyphen values remain expressible via the unambiguous `=` form (`--pre=<val>`, `--build=<val>`, `--prefix=<val>` — noting that a leading-hyphen `--prefix=<val>` is subsequently rejected by tag-name validation since Git forbids tag names starting with `'-'`).
- **Up-front & strict validation:**
  - Validate `--pre` and `--build` SemVer identifiers up-front during argument parsing (matching WO-004), so invalid identifiers always fail with `error: ...` on `stderr` even on invalid repos, unborn `HEAD`, or no-bump repos.
  - Reject duplicate flags across any combination of space and `=` forms (including duplicate `--repo`, `--pre`, `--build`, `--prefix`, `--lightweight`, `--allow-dirty`, `--dry-run`).
  - Reject missing flag values, extra positional arguments, and unknown/unsupported flags (including `tag --help`, `tag -h`, `tag --force`, `tag -f`, `tag --sign`, `tag -s`, `tag --message foo`, `tag --json`, and `tag`-only flags passed to other subcommands such as `next --dry-run`, `next --prefix v`, `current --allow-dirty`).
  - On any error, print a clear `error: ...` message to `stderr`, empty `stdout`, and exit non-zero.
- **Usage documentation (`--help` / `-h`):**
  - Update usage text to document `tag` and its options (`[--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run]`) alongside `current`, `next`, `parse`, and `bump`.
- **No regressions:**
  - Preserve all existing `parse`, `bump`, `current`, `next`, `--help` / `-h`, and `--version` / `-V` behavior.

### Testing
- **Unit tests in `src/git/`** (in `src/git/tag.rs` or a dedicated sibling test file so every file stays under 500 lines):
  - Tag-name formatting and validation (default `v` prefix, custom prefix, hierarchical prefix like `release/`, empty bare prefix, invalid characters, leading `-`).
  - Annotated vs lightweight tag creation, message format (`Release <tag>`), target `HEAD`, and `tag.gpgsign=true` override.
  - Working-tree cleanliness detection (tracked modification, staged file, untracked file with `status.showUntrackedFiles=no`, ignored file allowed, `--allow-dirty`, bare repo, `--repo <repo>/.git`).
  - `--dry-run` zero-mutation guarantee and pre-flight failure checks (unborn `HEAD`, no bump, dirty tree, invalid tag name, existing reachable/unreachable tag).
- **CLI integration tests in `tests/tag_cli.rs`** (using isolated temporary Git repos configured with local `user.name`/`user.email`, except for the missing-identity test):
  - Default annotated tag creation (`v`-prefixed) verifying `git cat-file -t refs/tags/<tag>` is `tag`, tag message is `Release <tag>`, and `refs/tags/<tag>^{commit}` equals `HEAD`.
  - `--lightweight` tag creation verifying `git cat-file -t refs/tags/<tag>` is `commit` and target equals `HEAD`, including when `tag.gpgsign=true` is configured in the repo.
  - Annotated tag creation when `tag.gpgsign=true` / `tag.forceSignAnnotated=true` is configured (creates unsigned annotated tag without invoking GPG).
  - Custom `--prefix` (e.g., `--prefix release-`, `--prefix=rel/`), empty `--prefix ""` and `--prefix=""` (bare tag), and invalid prefixes rejected via tag validation (`--prefix "bad tag"`, `--prefix "v.."`, `--prefix=-rel-`).
  - `--pre` and `--build` combinations (untagged repo, normal release to pre-release, same-channel increment, channel switch, graduation to stable release, build metadata attachment).
  - `--dry-run` prints the tag name and creates no ref (including when Git committer identity is unset), while still failing on dirty tree, no bump, invalid prefix, or existing tag.
  - Dirty working tree (modified tracked file, staged file, untracked file — including with `status.showUntrackedFiles=no`) rejected by default and permitted with `--allow-dirty`; `.gitignore`d files do not mark the tree dirty.
  - Bare repository tagging and `--repo <repo>/.git` tagging succeed without `--allow-dirty`; detached `HEAD` and ambient `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` pollution work cleanly.
  - Failure cases: missing path, file path, non-Git dir, unborn `HEAD`, no bumping commits since last tag, tag already exists (both reachable and unreachable), missing Git identity on real annotated tag (clean error, no panic, no ref created), `u64::MAX` overflow, and CLI flag validation (duplicates, missing/empty values, space-separated leading `-` after `--prefix`/`--pre`/`--build`, extra positionals, unknown flags, `tag --help`, `tag -h`, `--dry-run=true`).
  - Updated `--help` / `-h` output documenting `tag` and all its options.

## Non-Goals and Constraints
- No `git push` or remote repository mutations (local tags only).
- No `--force` flag or overwriting existing tags.
- No GPG/SSH tag signing (`-s`) or custom `--message` templates (annotated tag messages are always deterministically `Release <tag>` and unsigned).
- No `--json` output or `changelog` subcommand (deferred to WO-006).
- Zero external crate dependencies: `[dependencies]` in `Cargo.toml` must remain empty; use Rust `std` only and invoke `git` exclusively via `std::process::Command`.
- Keep `src/main.rs` as a thin CLI entrypoint and keep every source file under `src/` and every test file under `tests/` strictly under 500 lines.
- Always build and test with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
- Do not modify protected governance, script, or acceptance-test paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`) during `/factory-build`.

## Acceptance Criteria
- [x] Running `git-semver --help` and `git-semver -h` exits `0` with empty `stderr` and prints usage text to `stdout` documenting `tag` and its options (`--repo`, `--pre`, `--build`, `--prefix`, `--lightweight`, `--allow-dirty`, `--dry-run`) alongside `current`, `next`, `parse`, and `bump`.
- [x] Running `git-semver tag [--repo <path>]` against a clean Git repository with bumping Conventional Commits since the latest reachable SemVer tag (or untagged with bumping commits) creates an unsigned annotated Git tag at `HEAD` with default `v` prefix (e.g., `v1.2.4` or `v0.1.0`), tag object type `tag`, tag message `Release <tag>`, and target commit matching `HEAD`, prints `<tag>\n` to `stdout` with empty `stderr`, and exits `0` (including from CWD without `--repo`, on detached `HEAD`, with ambient `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` pointing elsewhere, and even when repo/host Git config sets `tag.gpgsign=true` or `tag.forceSignAnnotated=true`).
- [x] Running `git-semver tag --lightweight [--repo <path>]` creates a lightweight Git tag at `HEAD` whose object type is `commit` (pointing directly to `HEAD`, even when `tag.gpgsign=true` is configured), prints `<tag>\n` to `stdout` with empty `stderr`, and exits `0`.
- [x] Running `git-semver tag` with custom or empty `--prefix` formats the created tag name as `<prefix><canonical-version>`: `--prefix release-` / `--prefix=rel/` creates `release-<ver>` / `rel/<ver>`, and `--prefix ""` or `--prefix=""` creates a bare SemVer tag `<ver>` (e.g., `1.2.4`), printing `<tag>\n` to `stdout`, empty `stderr`, and exiting `0`.
- [x] Running `git-semver tag` with `--pre` and/or `--build` (in both space-separated and `=` forms, in any flag order) computes and tags the exact same SemVer 2.0.0 version as `next` (covering normal-to-pre-release, same-channel pre-release increment, channel switch, graduation to stable release, and build metadata attachment), prints `<tag>\n` to `stdout`, empty `stderr`, and exits `0`.
- [x] Running `git-semver tag --dry-run` (with any valid combination of `--repo`, `--pre`, `--build`, `--prefix`, `--lightweight`, `--allow-dirty`) runs all pre-flight checks, prints `<tag>\n` to `stdout` with empty `stderr`, exits `0`, creates **no** tag/ref in the repository, and succeeds even when Git committer identity (`user.name`/`user.email`) is unset; it still fails non-zero with empty `stdout` and `error: ...` on `stderr` when any pre-flight check fails (dirty working tree without `--allow-dirty`, no bump, unborn `HEAD`, invalid tag name, or existing tag).
- [x] Dirty working tree protection blocks tagging on non-bare repositories whenever there is a modified tracked file, a staged change, or an untracked non-ignored file (including when `status.showUntrackedFiles=no` is configured in the repo), exiting non-zero with empty `stdout`, `error: ...` on `stderr`, and creating no tag; `.gitignore`d files alone do not block tagging; passing `--allow-dirty` allows tagging on a dirty working tree.
- [x] Running `git-semver tag` against a bare Git repository or `--repo <repo>/.git` (where `HEAD` is valid and commits trigger a bump) skips the working-tree cleanliness check and creates the tag cleanly without requiring `--allow-dirty`.
- [x] Running `git-semver tag` fails with a non-zero exit code, empty `stdout`, a clear `error: ...` diagnostic on `stderr`, and **zero** repository mutations for all failure conditions:
  - Missing path, file path, non-Git directory, or unborn `HEAD` (zero commits).
  - No bumping commits since the latest reachable SemVer tag (zero commits since tag or only non-bumping/non-conventional commits).
  - Target `refs/tags/<tag>` already exists (whether reachable or unreachable from `HEAD`) — existing tag object and target remain completely unchanged.
  - Invalid tag name produced by `--prefix` (e.g., `--prefix "v "`, `--prefix "v.."`, `--prefix=-rel-`), failing consistently in both real and `--dry-run` modes.
  - Missing Git committer identity (`user.name`/`user.email`) on a real annotated tag creation (clean `error: ...` on `stderr`, no panic, no tag created).
  - `u64::MAX` core or pre-release counter overflow.
  - Invalid CLI invocations: missing or empty values for `--repo`/`--pre`/`--build`, missing value for `--prefix`, space-separated value starting with `-` after `--prefix`/`--pre`/`--build` (e.g., `tag --prefix --dry-run`, `tag --pre --dry-run`, `tag --build --repo .`), invalid `--pre` or `--build` SemVer identifiers (even on no-bump or unborn-`HEAD` repos), duplicate flags across space and `=` forms (including duplicate boolean flags `--dry-run --dry-run`, `--lightweight --lightweight`, `--allow-dirty --allow-dirty`), boolean flags with `=` values (`--dry-run=true`), extra positional arguments, and unknown/unsupported flags (`tag --help`, `tag -h`, `tag --force`, `tag -f`, `tag --sign`, `tag --json`, `next --dry-run`, `next --prefix v`).
- [x] Existing WO-001 through WO-004 commands (`parse`, `bump`, `current`, `next`, `--version` / `-V`, `--help` / `-h`) continue to behave without regression.
- [x] `Cargo.toml` keeps `[dependencies]` empty, every source file under `src/` and test file under `tests/` is strictly under 500 lines, and `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`.

## Verification
- **`./scripts/verify.sh`:** PASS (5s) (commit `f2c0c40`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
