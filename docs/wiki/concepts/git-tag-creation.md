---
title: >-
    Safe Local Git Tag Creation
category: concepts
tags: [git, tagging, semver, safety, cli]
aliases: [Git Tag Creation, tag subcommand]
relationships:
  - target: "[[references/wo-005-tag-command]]"
    type: derived_from
  - target: "[[references/wo-006-json-and-changelog]]"
    type: related_to
  - target: "[[references/wo-007-release-automation]]"
    type: related_to
  - target: "[[references/wo-008-github-main-release-action]]"
    type: related_to
  - target: "[[concepts/git-tag-discovery]]"
    type: uses
  - target: "[[concepts/conventional-commits]]"
    type: uses
  - target: "[[concepts/semver-2-0-0-core]]"
    type: uses
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/structured-json-and-changelog]]"
    type: related_to
  - target: "[[concepts/release-automation]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
  - target: "[[modules/json]]"
    type: related_to
  - target: "[[modules/release]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-005-tag-command.md"
  - "repo:git-semver/commit/723437ddbb83ad8f181d2b18e9cc0a82b2d839a7"
  - "repo:git-semver/docs/work-orders/WO-006-json-and-changelog.md"
  - "repo:git-semver/commit/4661860d0242a6c9482e1623061cad66b0fe4cbc"
  - "repo:git-semver/docs/work-orders/WO-007-release-automation.md"
  - "repo:git-semver/commit/5be64b82e99ea963875a8b63ca85b1ce43466666"
  - "repo:git-semver/docs/work-orders/WO-008-github-main-release-action.md"
  - "repo:git-semver/commit/763a93b75043c1051fbef707e5bba142f09243ed"
summary: >-
    Pre-flight safety guardrails, working-tree cleanliness checks, ref-format validation, --dry-run parity, TagResult output, and unsigned local tag creation.
provenance:
  extracted: 0.94
  inferred: 0.06
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T20:42:53Z
updated: 2026-12-14T23:02:07Z
---

# Safe Local Git Tag Creation

`git-semver tag` creates local annotated or lightweight Git tags for the next computed SemVer 2.0.0 release only after passing five pre-flight safety guardrails, combining [[concepts/git-tag-discovery]], [[concepts/conventional-commits]], and [[concepts/semver-2-0-0-core]] in [[modules/git]] (`src/git/tag.rs`) for [[references/wo-005-tag-command]].

## Key Ideas

### Five Pre-Flight Safety Guardrails
Every `create_tag` invocation (including `--dry-run`) enforces five checks before any `git tag` mutation:
1. **Valid repository & resolved `HEAD`:** Rejects missing paths, non-directories, non-Git directories, invalid/corrupt `HEAD`, and unborn `HEAD` (`GitError::UnbornHead`) while supporting detached `HEAD`, bare repositories, and `--repo <repo>/.git`.
2. **Required Conventional Commit bump:** Reuses `release_context_for_valid_head` and `commits::highest_bump(&ctx.commits)`; if no bump is triggered (`None` — zero commits since the winning tag or only non-bumping/non-conventional commits), fails with `GitError::NoBumpRequired` instead of re-tagging the current version.
3. **Working-tree cleanliness protection:** Runs `git rev-parse --is-inside-work-tree`; when `true` and `--allow-dirty` is unset, runs `git status --porcelain --untracked-files=normal` (preventing `status.showUntrackedFiles=no` from hiding untracked non-ignored files) and rejects any non-empty status with `GitError::DirtyWorkingTree`. Bare repositories and `--repo <repo>/.git` (`false`) skip this check automatically without requiring `--allow-dirty`, and `.gitignore`d files do not trigger dirty status.
4. **Tag name construction & validation:** Computes `target_version = ctx.current_version.bump_with_options(kind, &options.bump)` (propagating checked `u64` overflow as `GitError::SemVer`), formats `<prefix><canonical-version>` (default prefix `"v"`, or bare `<version>` for `--prefix ""` / `--prefix=""`), rejects empty strings, leading `'-'`, or NUL bytes, and validates `refs/tags/<tag>` with `git check-ref-format` (`GitError::InvalidTagName`).
5. **Non-overwrite guard:** Checks `git show-ref --verify --quiet -- refs/tags/<tag>`; exit `0` fails with `GitError::TagAlreadyExists` (catching both reachable and unreachable tags), exit `1` confirms availability, and other statuses fail as `CommandFailed`.

### Deterministic Tag Execution & `--dry-run` Parity
- **Dry-run mode (`--dry-run`):** Runs all CLI validations and all five pre-flight checks, returns `TagResult` (`tag`, `version`, `dry_run: true`, `lightweight`), emits `<tag>` (or JSON via `render_tag` when `--json` is passed) on `stdout` (`exit 0`), performs zero repository mutations, and does not require Git committer identity (`user.name` / `user.email`).
- **Structured `TagResult` (`WO-006`):** `create_tag` returns `TagResult { tag, version, dry_run, lightweight }` so `tag --json` in [[modules/json]] emits `{"tag","version","dry_run","kind"}` without duplicating version or prefix logic.
- **Annotated (default):** Executes `git tag -a --no-sign -m "Release <tag>" -- <tag> HEAD`, producing a tag object (`git cat-file -t` = `tag`) targeting `HEAD`.
- **Lightweight (`--lightweight`):** Executes `git tag --no-sign -- <tag> HEAD`, producing a lightweight ref (`git cat-file -t` = `commit`).
- **Config resilience & flag-injection defense:** Passing `--no-sign` ensures deterministic unsigned tags even when host/repo Git config sets `tag.gpgsign=true` or `tag.forceSignAnnotated=true`, while `--` guards positional tag names against flag interpretation. Subprocess calls inherit `run_git`'s removal of `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE` while preserving committer/author env vars (`GIT_COMMITTER_NAME` / `GIT_COMMITTER_EMAIL`).

### Design Trade-offs
- Enforcing `git check-ref-format` and leading-`-` rejection in Rust before checking `--dry-run` guarantees `--dry-run` cannot preview a tag name that real `git tag` would reject. ^[inferred]
- Isolating `create_tag` in `src/git/tag.rs` rather than adding write logic directly to `src/git/mod.rs` keeps read-only discovery (`current`, `next`, `changelog`) separated from tag mutation and keeps every source file well under `500` lines. ^[inferred]
- **Self-hosting release composition (`WO-007` & `WO-008`):** `tools/release.sh` ([[modules/release]], [[concepts/release-automation]]) enforces a `--allow-local-tag` / `CI=true` guardrail for non-dry-run invocations so accidental local runs do not collide with main-branch CI releases; once permitted, it relies on `tag --dry-run --json` during read-only pre-flight (reusing all five guardrails and enforcing an extra `/`, `\`, and `..` path-safety check on `.tag`), runs Cargo verification and isolated `mktemp -d` packaging first, and executes `git-semver tag --json` (forwarding `--pre`, `--build`, `--prefix`, `--lightweight`, and `--allow-dirty`) only after staging succeeds. In `workflows/release.yml`, `plan-and-tag` runs `tools/release.sh` with `CI=true` and pushes `refs/tags/<tag>`.

## Open Questions
- [[references/wo-007-release-automation]] and [[references/wo-008-github-main-release-action]] keep `tools/release.sh` itself strictly push-free (only `workflows/release.yml` pushes `refs/tags/<tag>` in CI); whether opt-in GPG/SSH signing flags will be introduced later remains open. ^[inferred]

## Related
- [[modules/git]] — `src/git/tag.rs` and `src/git/mod.rs` implementation
- [[modules/main]] — `git-semver tag` CLI flag parsing (`TagArgs`, `FlagSpec`) and dispatch
- [[modules/json]] — `render_tag(&TagResult)` serializer for `tag --json`
- [[modules/release]] — self-hosting `tools/release.sh` caller of `tag --dry-run --json` and `tag --json`
- [[concepts/git-tag-discovery]] — read-only repo inspection and reachable tag selection reused here
- [[concepts/conventional-commits]] — `highest_bump` logic governing whether a bump exists
- [[concepts/semver-2-0-0-core]] — `Version::bump_with_options` version computation
- [[concepts/cli-architecture]] — `--prefix`, boolean flag rules, and `stdout`/`stderr` error contract
- [[concepts/structured-json-and-changelog]] — `tag --json` schema and error guarantees
- [[concepts/release-automation]] — rollback-safe release orchestration wrapping `git-semver tag`
- [[references/wo-005-tag-command]] — Work Order `WO-005` specification and verification summary
- [[references/wo-006-json-and-changelog]] — Work Order `WO-006` introducing `TagResult` and `tag --json`
- [[references/wo-007-release-automation]] — Work Order `WO-007` composing `tag --dry-run` and `tag` in `tools/release.sh`
- [[references/wo-008-github-main-release-action]] — Work Order `WO-008` adding `--allow-local-tag` / `CI=true` guardrails and `refs/tags/<tag>` CI push

## Sources
- `docs/work-orders/WO-005-tag-command.md`
- `docs/work-orders/WO-006-json-and-changelog.md`
- `docs/work-orders/WO-007-release-automation.md`
- `docs/work-orders/WO-008-github-main-release-action.md`
- `src/git/tag.rs` (commits `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`, `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `src/git/mod.rs` (commits `723437ddbb83ad8f181d2b18e9cc0a82b2d839a7`, `4661860d0242a6c9482e1623061cad66b0fe4cbc`)
- `src/git/tag_tests.rs`
- `tools/release.sh`
- `workflows/release.yml`
- `tests/tag_cli.rs`
- `tests/changelog_cli.rs`
- `tests/acceptance/wo_005_tag_command.sh`
- `tests/acceptance/wo_006_json_and_changelog.sh`
