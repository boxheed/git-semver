---
title: >-
    WO-001: SemVer 2.0.0 Core Library & Minimal CLI
category: references
tags: [work-order, wo-001, semver, cli]
aliases: [WO-001]
relationships:
  - target: "[[concepts/semver-2-0-0-core]]"
    type: related_to
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: related_to
  - target: "[[modules/main]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
summary: >-
    Work Order WO-001 and merge commit 44b6b60 implementing git-semver's zero-dependency SemVer 2.0.0 core and parse/bump CLI.
provenance:
  extracted: 0.95
  inferred: 0.05
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-13
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T00:01:18Z
---

# WO-001: SemVer 2.0.0 Core Library & Minimal CLI

Work Order `WO-001` (`feat/wo-001-semver-core-cli`, backed by `ADR-001`) scaffolded the zero-dependency Rust `2021` crate `git-semver` (`0.1.0`) and delivered the initial SemVer 2.0.0 domain model and `parse`/`bump` CLI.

## Key Ideas

### Merged Implementation (`44b6b606`)
- Merged to `main` in commit `44b6b6063c35a3214a08b6a60632098d682f644a` (`2026-12-14T00:00:59Z`, verified commit `414e08a`), adding `6` files (`+1042` lines):
  - `Cargo.toml` (`7` lines) and `Cargo.lock` (`7` lines) — `git-semver` `0.1.0`, Rust `2021`, empty `[dependencies]`.
  - `src/main.rs` (`119` lines) — documented in [[modules/main]] and [[concepts/cli-architecture]].
  - `src/semver.rs` (`492` lines) — documented in [[modules/semver]] and [[concepts/semver-2-0-0-core]].
  - `tests/cli.rs` (`166` lines) — Rust black-box integration tests for CLI flags, `parse`, `bump`, overflow, and argument errors.
  - `tests/acceptance/wo_001_semver_core_cli.sh` (`251` lines) — black-box acceptance script running inside an isolated `mktemp -d` Git repo.
- Factory pipeline gates recorded on the merge commit: `Verify-Sensor: PASS (2s)`, `QA-Verdict: PASS`, `Review-Verdict: APPROVE` (2 attempts).

### Explicit Non-Goals & Deferred Capabilities
- Git repository inspection, tag discovery/creation, and Conventional Commits parsing are explicitly deferred to `WO-002` and `WO-003`.
- `--json` output formatting and `--pre` / `--build` bump flags are excluded from `WO-001`.
- Acceptance criteria in `WO-001` established the strict validation baseline (leading-zero rejection, `u64` overflow checks, graduate-or-increment pre-release bumping, and zero `stdout` on error).

## Open Questions
- Exact command and flag design for Git tag discovery (`WO-002`) and Conventional Commits calculation (`WO-003`) building on [[modules/semver]] and [[modules/main]].

## Related
- [[concepts/semver-2-0-0-core]] — SemVer 2.0.0 parsing, precedence, and bumping rules
- [[concepts/cli-architecture]] — zero-dependency modular Rust CLI design
- [[modules/semver]] — `src/semver.rs` implementation details
- [[modules/main]] — `src/main.rs` CLI entrypoint details

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `git show --stat 44b6b6063c35a3214a08b6a60632098d682f644a`
- `git diff 6cad92f..44b6b60`
