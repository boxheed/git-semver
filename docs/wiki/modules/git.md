---
title: >-
    Module: src/git/
category: modules
tags: [module, git, rust, tag-discovery]
aliases: [src/git/mod.rs, src/git.rs, git module]
relationships:
  - target: "[[concepts/git-tag-discovery]]"
    type: implements
  - target: "[[concepts/git-tag-creation]]"
    type: implements
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: uses
  - target: "[[modules/commits]]"
    type: uses
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[references/wo-005-tag-command]]"
    type: derived_from
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/src/git/mod.rs"
  - "repo:git-semver/src/git/tests.rs"
  - "repo:git-semver/src/git/tag.rs"
  - "repo:git-semver/src/git/tag_tests.rs"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
  - "repo:git-semver/docs/work-orders/WO-005-tag-command.md"
  - "repo:git-semver/commit/723437ddbb83ad8f181d2b18e9cc0a82b2d839a7"
summary: >-
    Git repository inspection, reachable SemVer tag discovery, commit-history traversal, and safe local tag creation across src/git/mod.rs (335 lines), src/git/tag.rs (123 lines), src/git/tests.rs (294 lines), and src/git/tag_tests.rs (291 lines).
provenance:
  extracted: 0.94
  inferred: 0.06
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:29:27Z
updated: 2026-12-14T20:42:53Z
---

# Module: src/git/

`src/git/mod.rs` (`335` lines), `src/git/tag.rs` (`123` lines), `src/git/tests.rs` (`294` lines), and `src/git/tag_tests.rs` (`291` lines) implement [[concepts/git-tag-discovery]], [[concepts/git-tag-creation]], and commit-history retrieval for [[references/wo-002-git-tag-discovery]], [[references/wo-003-conventional-commits]], and [[references/wo-005-tag-command]], using `std::process::Command`, [[modules/semver]] (`Version`, `BumpOptions`, `SemVerError`), and [[modules/commits]] (`highest_bump`) to serve `git-semver current`, `git-semver next`, and `git-semver tag` via [[modules/main]].

## Key Ideas

### Public API Surface
- **`current_version(repo: &Path) -> Result<Version, GitError>`**: inspects `repo` via `inspect_repo_head` and `discover_highest_tag`, returning the winning `Version` (or `0.0.0` for unborn `HEAD` or untagged repos).
- **`ReleaseContext`**: public struct `{ pub current_version: Version, pub commits: Vec<String> }`.
- **`release_context(repo: &Path) -> Result<ReleaseContext, GitError>`**: returns `0.0.0` with empty `commits` on unborn `HEAD`; otherwise delegates to `release_context_for_valid_head(repo)`, which resolves the winning reachable tag via `discover_highest_tag`, executes `git log -z --format=%B <rev_spec> --` (using `refs/tags/<tag_name>..HEAD` when tagged or `HEAD` when untagged), and parses NUL-delimited messages with `parse_nul_commit_messages`.
- **`TagOptions<'a>` & `create_tag(repo: &Path, options: &TagOptions<'_>) -> Result<String, GitError>`** (defined in `src/git/tag.rs`, re-exported from `src/git/mod.rs`): `TagOptions` carries `{ pub bump: BumpOptions, pub prefix: &'a str, pub lightweight: bool, pub allow_dirty: bool, pub dry_run: bool }`. `create_tag` enforces pre-flight checks, computes `<prefix><target_version>`, validates and checks non-existence of the tag ref, honors `--dry-run`, and executes `git tag` to return the tag name.
- **`GitError`**: 13-variant `Debug`/`Display`/`Error` enum (`PathNotFound`, `NotADirectory`, `MetadataFailed`, `NotAGitRepository`, `InvalidHead`, `UnbornHead`, `NoBumpRequired`, `DirtyWorkingTree`, `InvalidTagName`, `TagAlreadyExists`, `SemVer`, `SpawnFailed`, `CommandFailed`) implementing `Error::source` for `MetadataFailed`, `SpawnFailed`, and `SemVer(SemVerError)`.

### Repository & Subprocess Pipeline
- **`run_git(repo: &Path, args: &[&str])`**: spawns `git -C <repo> ...` after calling `.env_remove` on `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE` (preserving committer/author env vars for tag creation).
- **`inspect_repo_head(repo: &Path) -> Result<HeadState, GitError>`**:
  1. `fs::metadata(repo)` rejects non-existent paths (`PathNotFound`) and non-directories (`NotADirectory`).
  2. `git rev-parse --git-dir` confirms working-tree, subdirectory, or bare repository status (`NotAGitRepository` when stderr reports `"not a git repository"`, otherwise `CommandFailed`).
  3. `git rev-parse --verify --quiet HEAD^{commit}` tests whether `HEAD` resolves to a commit; on failure, `is_unborn_head` inspects `git symbolic-ref --quiet HEAD` plus `git for-each-ref --format=%(refname) -- <symref>` to distinguish `HeadState::Unborn` from `GitError::InvalidHead`.
- **Tag listing & selection (`discover_highest_tag`, `select_highest_tag_from_bytes`)**:
  - Runs `git tag --no-column --merged HEAD`, strips optional `\r`, skips empty or non-UTF-8 lines, and parses candidates with `Version::parse`.
  - Tracks `SelectedTag { version, canonical, tag_name }`, replacing the best candidate when `candidate.cmp(&current.version)` is `Greater`, or `Equal` with `canonical > current.canonical`, or `Equal` on both with `tag_name > current.tag_name.as_str()` (e.g., `v1.2.0` > `1.2.0`).
- **Commit-message parsing (`parse_nul_commit_messages`)**:
  - Strips a single trailing `\0` emitted by `git log -z --format=%B`, splits on `0`, and decodes each record via `String::from_utf8_lossy`.

### Tag Pre-Flight Safety & Execution (`src/git/tag.rs`)
- `create_tag` rejects `HeadState::Unborn` (`GitError::UnbornHead`), calls `release_context_for_valid_head(repo)`, and requires `commits::highest_bump(&ctx.commits)` to return `Some(kind)` (`GitError::NoBumpRequired` otherwise).
- When `!options.allow_dirty`, `is_inside_work_tree` (`git rev-parse --is-inside-work-tree`) gates `ensure_clean_work_tree` (`git status --porcelain --untracked-files=normal`), failing with `GitError::DirtyWorkingTree` on non-empty output while skipping bare and `--repo <repo>/.git` invocations (`false`).
- Computes `ctx.current_version.bump_with_options(kind, &options.bump).map_err(GitError::SemVer)`, formats `<prefix><target_version>`, enforces `validate_tag_name` (non-empty, no leading `'-'`, no `\0`, and `git check-ref-format refs/tags/<tag>` exiting `0`), and verifies `ensure_tag_does_not_exist` via `git show-ref --verify --quiet -- refs/tags/<tag>` (`0` -> `TagAlreadyExists`, `1` -> available).
- Returns `Ok(tag_name)` immediately when `options.dry_run` is `true`; otherwise executes `git tag --no-sign -- <tag> HEAD` (`--lightweight`) or `git tag -a --no-sign -m "Release <tag>" -- <tag> HEAD` (default annotated).

### Modular Split & Unit Tests (`src/git/tests.rs` & `src/git/tag_tests.rs`)
- In `WO-003`, `src/git.rs` (`439` lines) was split into `src/git/mod.rs` (`294` lines) and `src/git/tests.rs` (`294` lines); in `WO-005`, local tag creation and its unit tests were placed in sibling submodules `src/git/tag.rs` (`123` lines) and `src/git/tag_tests.rs` (`291` lines), keeping all four files well below the `500`-line limit.
- `src/git/tests.rs` uses a process-unique `TempDir`/`TestRepo` harness (invoking `git` with inline `-c` author/signing overrides and cleaning up via `Drop`) to test unborn `HEAD`, no-tag commits, non-SemVer filtering, non-UTF-8 tag lines, lightweight/annotated tags, unmerged branches, detached `HEAD`, pre-release/build-metadata tie-breaking under `tag.sort=-refname`, raw tag-name tie-breaking (`v1.2.0` vs `1.2.0`), `refs/tags/<tag>..HEAD` branch disambiguation, merged side-branch history, nested subdirectories, bare repos, NUL-delimited multi-commit/non-UTF-8 parsing, and error paths.
- `src/git/tag_tests.rs` uses a dedicated `TempDir`/`TestRepo` harness (`TAG_TEST_COUNTER`) to verify prefix formatting and ref-format validation, annotated vs. lightweight creation under `tag.gpgsign=true`, working-tree cleanliness (with `.gitignore`, `status.showUntrackedFiles=no`, `--allow-dirty`, bare repos, and `--repo <repo>/.git`), and `--dry-run` zero-mutation and pre-flight failure guarantees.

## History
- Prior to `WO-003` (`1e00af54`), the module lived in a single `src/git.rs` (`439` lines) with `select_highest_version_from_bytes` and embedded `#[cfg(test)] mod tests` (`223` lines), serving only `current_version` (valid `2026-12-14` at `8dd3a7f5`).
- Prior to `WO-005` (`723437dd`), `src/git/` contained only read-only discovery in `src/git/mod.rs` (`294` lines) and `src/git/tests.rs` (`294` lines) with a 7-variant `GitError` (valid `2026-12-14` at `1e00af54`).

## Open Questions
- None currently open after `WO-005` isolated tag creation into `src/git/tag.rs` (`123` lines) and `src/git/tag_tests.rs` (`291` lines), keeping `src/git/mod.rs` at `335` lines. ^[inferred]

## Related
- [[concepts/git-tag-discovery]] — read-only tag discovery semantics and invariants implemented here
- [[concepts/git-tag-creation]] — pre-flight safety guardrails and deterministic tagging model implemented in `src/git/tag.rs`
- [[concepts/conventional-commits]] — downstream consumer of `release_context` for `next` and `highest_bump` input to `create_tag`
- [[modules/semver]] — supplies `Version`, `BumpOptions`, and `SemVerError`
- [[modules/commits]] — supplies `highest_bump` for `create_tag`
- [[modules/main]] — invokes `git::current_version`, `git::release_context`, and `git::create_tag`
- [[references/wo-002-git-tag-discovery]] — work order introducing `src/git.rs` and `current`
- [[references/wo-003-conventional-commits]] — work order splitting `src/git/` and adding `release_context`
- [[references/wo-005-tag-command]] — work order adding `src/git/tag.rs`, `src/git/tag_tests.rs`, and `create_tag`

## Sources
- `src/git/mod.rs` (commit `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`)
- `src/git/tag.rs` (commit `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`)
- `src/git/tag_tests.rs` (commit `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`)
- `src/git/tests.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-005-tag-command.md`
