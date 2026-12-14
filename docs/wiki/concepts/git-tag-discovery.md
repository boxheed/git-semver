---
title: >-
    Read-Only Git Tag Discovery
category: concepts
tags: [git, semver, tag-discovery, cli]
aliases: [Git Tag Discovery, current subcommand]
relationships:
  - target: "[[references/wo-002-git-tag-discovery]]"
    type: derived_from
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
summary: >-
    Read-only Git tag discovery model resolving the highest SemVer 2.0.0 tag reachable from HEAD with environment isolation, unborn HEAD fallback, and deterministic build-metadata tie-breaking.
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

# Read-Only Git Tag Discovery

`git-semver` discovers the active baseline version of a Git repository without mutating repository state by filtering tags reachable from `HEAD` through [[concepts/semver-2-0-0-core]] and selecting the highest version in [[modules/git]] for the `current` subcommand specified in [[references/wo-002-git-tag-discovery]].

## Key Ideas

### Subprocess Isolation & Repository Validation
- Invokes `git` strictly via `std::process::Command` with `-C <repo>` and explicitly strips ambient repository override variables (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`) so external hook or shell environments cannot hijack `--repo <path>`.
- Validates the target path with `fs::metadata` before running `git`, distinguishing missing paths, regular files (non-directories), and general metadata failures from non-Git directories (`rev-parse --git-dir`).
- Supports standard working trees, nested subdirectories inside a working tree, detached `HEAD`, and bare Git repositories (`git init --bare`).

### Unborn vs. Broken `HEAD` Handling
- Resolves `HEAD` to a commit object via `git rev-parse --verify --quiet HEAD^{commit}` rather than assuming every valid Git repository has commits.
- When `HEAD^{commit}` fails, checks whether `HEAD` is a symbolic ref (`git symbolic-ref --quiet HEAD`) whose target ref does not yet exist (`git for-each-ref --format=%(refname)`): an unborn branch yields `0.0.0` instead of an error, whereas a dangling or corrupt `HEAD` returns a structured error.

### Reachability, Filtering, and Deterministic Tie-Breaking
- Discovers reachable tags using `git tag --no-column --merged HEAD`, ensuring tags on unmerged branches or newer commits (when `HEAD` is detached) are excluded.
- Silently skips non-UTF-8 tag lines and tags rejected by `Version::parse` (such as `release-2026`, `v1.0`, `latest`, and uppercase `V1.2.3`), while accepting optional single lowercase `v` prefixes (`v1.2.3`).
- Compares valid candidates using SemVer 2.0.0 precedence (`Version::Ord`) and breaks equal-precedence ties (differing only in build metadata, e.g., `1.2.0+a` vs. `1.2.0+b` or `1.2.0`) by comparing canonical formatted strings (`Version::Display`) lexicographically—remaining deterministic regardless of Git's `tag.sort` config.
- Emits the winning canonical version without a leading `v` (preserving build metadata), or `0.0.0` when no reachable SemVer tags exist.

### Design Trade-offs
- Breaking build-metadata ties in Rust via canonical `Display` strings avoids altering `Version::Ord` (which must ignore build metadata per SemVer 2.0.0) while keeping selection independent of Git configuration. ^[inferred]

## Open Questions
- How `WO-003` (`next`) will reuse reachable tag discovery alongside Conventional Commits log traversal since the highest reachable tag commit (`tag..HEAD`) may differ from the tag name string alone.

## Related
- [[modules/git]] — Rust implementation of read-only tag discovery and `GitError`
- [[concepts/semver-2-0-0-core]] — `Version::parse`, `Version::Ord`, and canonical `Version::Display` used for tag selection
- [[concepts/cli-architecture]] — `current [--repo <path>]` CLI contract and validation
- [[references/wo-002-git-tag-discovery]] — Work Order `WO-002` specification and verification summary

## Sources
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `src/git.rs` (commit `8dd3a7f57cfe5c9b655b41e887dd5acad5749303`)
- `tests/cli.rs`
- `tests/acceptance/wo_002_git_tag_discovery.sh`
