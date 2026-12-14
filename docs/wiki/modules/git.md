---
title: >-
    Module: src/git.rs
category: modules
tags: [module, git, rust, tag-discovery]
aliases: [src/git.rs, git module]
relationships:
  - target: "[[concepts/git-tag-discovery]]"
    type: implements
  - target: "[[modules/semver]]"
    type: uses
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/src/git.rs"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
summary: >-
    Read-only Git repository inspection, unborn HEAD detection, reachable SemVer tag filtering, and deterministic tie-breaking in src/git.rs (439 lines).
provenance:
  extracted: 0.90
  inferred: 0.10
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:29:27Z
updated: 2026-12-14T00:29:27Z
---

# Module: src/git.rs

`src/git.rs` (`439` lines) implements [[concepts/git-tag-discovery]] for [[references/wo-002-git-tag-discovery]], using `std::process::Command` and [[modules/semver]] (`Version`) to serve `git-semver current` via [[modules/main]].

## Key Ideas

### Public API Surface
- **`current_version(repo: &Path) -> Result<Version, GitError>`**: validates `repo`, verifies Git membership and `HEAD` state, queries reachable tags, and returns the winning `Version` (or `0.0.0`).
- **`GitError`**: 7-variant `Debug`/`Display`/`Error` enum (`PathNotFound`, `NotADirectory`, `MetadataFailed`, `NotAGitRepository`, `InvalidHead`, `SpawnFailed`, `CommandFailed`) implementing `Error::source` for underlying `io::Error` variants (`MetadataFailed`, `SpawnFailed`).

### Repository & Subprocess Pipeline
- **`run_git(repo: &Path, args: &[&str])`**: spawns `git -C <repo> ...` after calling `.env_remove` on `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE`.
- **Pre-flight checks in `current_version`**:
  1. `fs::metadata(repo)` rejects non-existent paths (`PathNotFound`) and non-directories (`NotADirectory`).
  2. `git rev-parse --git-dir` confirms working-tree, subdirectory, or bare repository status (`NotAGitRepository` when stderr reports `"not a git repository"`, otherwise `CommandFailed`).
  3. `git rev-parse --verify --quiet HEAD^{commit}` tests whether `HEAD` resolves to a commit; on failure, `is_unborn_head` inspects `git symbolic-ref --quiet HEAD` plus `git for-each-ref --format=%(refname) -- <symref>` to distinguish an unborn branch (`Ok(0.0.0)`) from a broken `HEAD` (`Err(GitError::InvalidHead)`).
- **Tag listing & selection (`select_highest_version_from_bytes`)**:
  - Runs `git tag --no-column --merged HEAD`, strips optional `\r`, skips empty or non-UTF-8 lines, and parses candidates with `Version::parse`.
  - Tracks `(Version, String)` where `String` is `candidate.to_string()`, replacing the best candidate when `candidate.cmp(current)` is `Ordering::Greater` or `Ordering::Equal` with `canonical > *current_canonical`.

### Embedded Unit Tests & Size Headroom
- `#[cfg(test)] mod tests` (`223` lines) uses a process-unique `TempDir`/`TestRepo` harness (invoking `git` with inline `-c` author/signing overrides and cleaning up via `Drop`) to test unborn `HEAD`, no-tag commits, non-SemVer filtering, non-UTF-8 lines, lightweight/annotated tags, unmerged branches, detached `HEAD`, pre-release/build-metadata tie-breaking under `tag.sort=-refname`, nested subdirectories, bare repos, and error paths.
- At `439` lines (`61` lines below the `500`-line limit), future Git operations (such as `WO-003` commit-range traversal) will likely need either a separate module (`src/commits.rs`) or moving `#[cfg(test)]` tests out of `src/git.rs`. ^[inferred]

## Open Questions
- Whether `run_git` and `GitError` should be shared across future Git modules (`WO-003` commit discovery, `WO-005` tagging) or kept encapsulated in `src/git.rs` alongside extracted helpers.

## Related
- [[concepts/git-tag-discovery]] — tag discovery semantics and invariants implemented here
- [[modules/semver]] — supplies `Version` and `Version::parse`
- [[modules/main]] — invokes `git::current_version` for the `current` subcommand
- [[references/wo-002-git-tag-discovery]] — work order introducing this module

## Sources
- `src/git.rs` (commit `8dd3a7f57cfe5c9b655b41e887dd5acad5749303`)
- `docs/work-orders/WO-002-git-tag-discovery.md`
