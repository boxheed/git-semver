---
title: >-
    Module: src/git/
category: modules
tags: [module, git, rust, tag-discovery]
aliases: [src/git/mod.rs, src/git.rs, git module]
relationships:
  - target: "[[concepts/git-tag-discovery]]"
    type: implements
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: uses
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/src/git/mod.rs"
  - "repo:git-semver/src/git/tests.rs"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
summary: >-
    Read-only Git repository inspection, reachable SemVer tag selection, and NUL-delimited commit-history traversal split across src/git/mod.rs (294 lines) and src/git/tests.rs (294 lines).
provenance:
  extracted: 0.92
  inferred: 0.08
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:29:27Z
updated: 2026-12-14T17:39:00Z
---

# Module: src/git/

`src/git/mod.rs` (`294` lines) and `src/git/tests.rs` (`294` lines) implement [[concepts/git-tag-discovery]] and commit-history retrieval for [[references/wo-002-git-tag-discovery]] and [[references/wo-003-conventional-commits]], using `std::process::Command` and [[modules/semver]] (`Version`) to serve `git-semver current` and `git-semver next` via [[modules/main]].

## Key Ideas

### Public API Surface
- **`current_version(repo: &Path) -> Result<Version, GitError>`**: inspects `repo` via `inspect_repo_head` and `discover_highest_tag`, returning the winning `Version` (or `0.0.0` for unborn `HEAD` or untagged repos).
- **`ReleaseContext`**: public struct `{ pub current_version: Version, pub commits: Vec<String> }`.
- **`release_context(repo: &Path) -> Result<ReleaseContext, GitError>`**: returns `0.0.0` with empty `commits` on unborn `HEAD`; otherwise resolves the winning reachable tag via `discover_highest_tag`, executes `git log -z --format=%B <rev_spec> --` (using `refs/tags/<tag_name>..HEAD` when tagged or `HEAD` when untagged), and parses NUL-delimited messages with `parse_nul_commit_messages`.
- **`GitError`**: 7-variant `Debug`/`Display`/`Error` enum (`PathNotFound`, `NotADirectory`, `MetadataFailed`, `NotAGitRepository`, `InvalidHead`, `SpawnFailed`, `CommandFailed`) implementing `Error::source` for underlying `io::Error` variants (`MetadataFailed`, `SpawnFailed`).

### Repository & Subprocess Pipeline
- **`run_git(repo: &Path, args: &[&str])`**: spawns `git -C <repo> ...` after calling `.env_remove` on `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`.
- **`inspect_repo_head(repo: &Path) -> Result<HeadState, GitError>`**:
  1. `fs::metadata(repo)` rejects non-existent paths (`PathNotFound`) and non-directories (`NotADirectory`).
  2. `git rev-parse --git-dir` confirms working-tree, subdirectory, or bare repository status (`NotAGitRepository` when stderr reports `"not a git repository"`, otherwise `CommandFailed`).
  3. `git rev-parse --verify --quiet HEAD^{commit}` tests whether `HEAD` resolves to a commit; on failure, `is_unborn_head` inspects `git symbolic-ref --quiet HEAD` plus `git for-each-ref --format=%(refname) -- <symref>` to distinguish `HeadState::Unborn` from `GitError::InvalidHead`.
- **Tag listing & selection (`discover_highest_tag`, `select_highest_tag_from_bytes`)**:
  - Runs `git tag --no-column --merged HEAD`, strips optional `\r`, skips empty or non-UTF-8 lines, and parses candidates with `Version::parse`.
  - Tracks `SelectedTag { version, canonical, tag_name }`, replacing the best candidate when `candidate.cmp(&current.version)` is `Greater`, or `Equal` with `canonical > current.canonical`, or `Equal` on both with `tag_name > current.tag_name.as_str()` (e.g., `v1.2.0` > `1.2.0`).
- **Commit-message parsing (`parse_nul_commit_messages`)**:
  - Strips a single trailing `\0` emitted by `git log -z --format=%B`, splits on `0`, and decodes each record via `String::from_utf8_lossy`.

### Modular Split & Unit Tests (`src/git/tests.rs`)
- In `WO-003`, `src/git.rs` (`439` lines) was split into `src/git/mod.rs` (`294` lines) and `src/git/tests.rs` (`294` lines) so both files remain well below the `500`-line limit.
- `src/git/tests.rs` uses a process-unique `TempDir`/`TestRepo` harness (invoking `git` with inline `-c` author/signing overrides and cleaning up via `Drop`) to test unborn `HEAD`, no-tag commits, non-SemVer filtering, non-UTF-8 tag lines, lightweight/annotated tags, unmerged branches, detached `HEAD`, pre-release/build-metadata tie-breaking under `tag.sort=-refname`, raw tag-name tie-breaking (`v1.2.0` vs `1.2.0`), `refs/tags/<tag>..HEAD` branch disambiguation, merged side-branch history, nested subdirectories, bare repos, NUL-delimited multi-commit/non-UTF-8 parsing, and error paths.

## History
- Prior to `WO-003` (`1e00af54`), the module lived in a single `src/git.rs` (`439` lines) with `select_highest_version_from_bytes` and embedded `#[cfg(test)] mod tests` (`223` lines), serving only `current_version` (valid `2026-12-14` at `8dd3a7f5`).

## Open Questions
- Whether `WO-005` (tag creation) will add write operations to `src/git/mod.rs` or introduce a sibling submodule under `src/git/` to preserve the `< 500`-line boundary. ^[inferred]

## Related
- [[concepts/git-tag-discovery]] — tag discovery semantics and invariants implemented here
- [[concepts/conventional-commits]] — downstream consumer of `release_context` for `next`
- [[modules/semver]] — supplies `Version` and `Version::parse`
- [[modules/main]] — invokes `git::current_version` and `git::release_context`
- [[references/wo-002-git-tag-discovery]] — work order introducing `src/git.rs` and `current`
- [[references/wo-003-conventional-commits]] — work order splitting `src/git/` and adding `release_context`

## Sources
- `src/git/mod.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `src/git/tests.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
