---
title: >-
    Read-Only Git Tag Discovery
category: concepts
tags: [git, semver, tag-discovery, cli]
aliases: [Git Tag Discovery, current subcommand]
relationships:
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[references/wo-003-conventional-commits]]"
    type: derived_from
  - target: "[[references/wo-005-tag-command]]"
    type: related_to
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[concepts/git-tag-creation]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
  - "repo:git-semver/docs/work-orders/WO-005-tag-command.md"
  - "repo:git-semver/commit/723437ddbb83ad8f181d2b18e9cc0a82b2d839a7"
summary: >-
    Read-only Git tag discovery and commit-range model resolving the winning reachable SemVer tag, deterministic tie-breakers, and refs/tags/<tag>..HEAD history.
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
updated: 2026-12-14T20:42:53Z
---

# Read-Only Git Tag Discovery

`git-semver` discovers the active baseline version and release commit range of a Git repository without mutating repository state by filtering tags reachable from `HEAD` through [[concepts/semver-2-0-0-core]] and selecting the highest version in [[modules/git]] for `current` ([[references/wo-002-git-tag-discovery]]) and `next` ([[references/wo-003-conventional-commits]]).

## Key Ideas

### Subprocess Isolation & Repository Validation
- Invokes `git` strictly via `std::process::Command` with `-C <repo>` and explicitly strips ambient repository override variables (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`) so external hook or shell environments cannot hijack `--repo <path>`.
- Validates the target path with `fs::metadata` before running `git`, distinguishing missing paths, regular files (non-directories), and general metadata failures from non-Git directories (`rev-parse --git-dir`).
- Supports standard working trees, nested subdirectories inside a working tree, detached `HEAD`, and bare Git repositories (`git init --bare`).

### Unborn vs. Broken `HEAD` Handling
- Resolves `HEAD` to a commit object via `git rev-parse --verify --quiet HEAD^{commit}` rather than assuming every valid Git repository has commits.
- When `HEAD^{commit}` fails, checks whether `HEAD` is a symbolic ref (`git symbolic-ref --quiet HEAD`) whose target ref does not yet exist (`git for-each-ref --format=%(refname)`): an unborn branch yields `0.0.0` (and an empty commit list for `next`) instead of an error, whereas a dangling or corrupt `HEAD` returns a structured error.

### Reachability, Filtering, and Three-Level Tie-Breaking
- Discovers reachable tags using `git tag --no-column --merged HEAD`, ensuring tags on unmerged branches or newer commits (when `HEAD` is detached) are excluded.
- Silently skips non-UTF-8 tag lines and tags rejected by `Version::parse` (such as `release-2026`, `v1.0`, `latest`, and uppercase `V1.2.3`), while accepting optional single lowercase `v` prefixes (`v1.2.3`).
- Compares valid candidates using three deterministic tie-breaking levels—independent of Git's `tag.sort` configuration:
  1. SemVer 2.0.0 precedence (`Version::Ord`).
  2. Greatest canonical formatted string (`Version::Display`) lexicographically (breaking equal-precedence build-metadata ties, e.g., `1.2.0+b` > `1.2.0+a` > `1.2.0`).
  3. Greatest raw Git tag name lexicographically (extended in `WO-003` for tags sharing both `Version` and canonical string across different commits, e.g., `v1.2.0` > `1.2.0`).
- Emits the winning canonical version without a leading `v` (preserving build metadata), or `0.0.0` when no reachable SemVer tags exist.

### Commit-Range Retrieval (`release_context`)
- Because `WO-003` tracks the winning `SelectedTag` (`version`, `canonical`, `tag_name`), `release_context` inspects `refs/tags/<tag_name>..HEAD` when a winning tag exists (or `HEAD` when untagged) using `git log -z --format=%B <rev_spec> --`.
- Qualifying the lower bound as `refs/tags/<tag_name>..HEAD` avoids ambiguity if a Git branch shares the winning tag's name, while default `git log` traversal captures merged side-branch commits since the tag.
- In `WO-005`, `release_context` was refactored to extract `release_context_for_valid_head(repo)` so `create_tag` in `src/git/tag.rs` ([[concepts/git-tag-creation]]) reuses the exact same reachable-tag discovery and commit-range traversal after rejecting unborn `HEAD` (`GitError::UnbornHead`).

### Design Trade-offs
- Breaking build-metadata and raw tag-name ties in Rust via canonical `Display` strings and `tag_name` avoids altering `Version::Ord` (which must ignore build metadata per SemVer 2.0.0) while keeping both `current` and `<tag>..HEAD` commit selection independent of Git configuration. ^[inferred]

## Open Questions
- None currently open after `WO-005` placed tag write/safety logic in the sibling submodule `src/git/tag.rs` (`123` lines), leaving read-only discovery in `src/git/mod.rs` (`335` lines). ^[inferred]

## Related
- [[modules/git]] — Rust implementation of read-only tag discovery, `release_context`, and `GitError`
- [[concepts/git-tag-creation]] — downstream local tag creation reusing `inspect_repo_head` and `release_context_for_valid_head`
- [[concepts/conventional-commits]] — consumes `release_context` commits to compute `next`
- [[concepts/semver-2-0-0-core]] — `Version::parse`, `Version::Ord`, and canonical `Version::Display` used for tag selection
- [[concepts/cli-architecture]] — `current`, `next`, and `tag` CLI contract and validation
- [[references/wo-002-git-tag-discovery]] — Work Order `WO-002` specification and verification summary
- [[references/wo-003-conventional-commits]] — Work Order `WO-003` extending tag tie-breaking and commit-range reading
- [[references/wo-005-tag-command]] — Work Order `WO-005` refactoring `release_context_for_valid_head` for `tag`

## Sources
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-005-tag-command.md`
- `src/git/mod.rs` (commit `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`)
- `src/git/tests.rs`
- `tests/cli.rs`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
- `tests/acceptance/wo_003_conventional_commits.sh`
