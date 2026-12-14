---
title: >-
    SemVer 2.0.0 Core Model
category: concepts
tags: [semver, parsing, ordering, bumping]
aliases: [SemVer 2.0.0, semver-core]
relationships:
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[concepts/cli-architecture]]"
    type: related_to
  - target: "[[concepts/git-tag-discovery]]"
    type: related_to
  - target: "[[concepts/conventional-commits]]"
    type: related_to
  - target: "[[modules/semver]]"
    type: related_to
  - target: "[[modules/git]]"
    type: related_to
  - target: "[[modules/commits]]"
    type: related_to
sources:
  - "repo:git-semver/docs/work-orders/WO-001-semver-core-cli.md"
  - "repo:git-semver/docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md"
  - "repo:git-semver/commit/44b6b6063c35a3214a08b6a60632098d682f644a"
  - "repo:git-semver/docs/work-orders/WO-002-git-tag-discovery.md"
  - "repo:git-semver/commit/8dd3a7f57cfe5c9b655b41e887dd5acad5749303"
  - "repo:git-semver/docs/work-orders/WO-003-conventional-commits.md"
  - "repo:git-semver/commit/1e00af546cbebdc35266cfe034927e0b2667e5d0"
summary: >-
    Strict SemVer 2.0.0 parsing, build-metadata-ignoring precedence ordering, and checked u64 graduate-or-increment bumping rules for git-semver.
provenance:
  extracted: 0.89
  inferred: 0.11
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-13
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T17:39:00Z
---

# SemVer 2.0.0 Core Model

`git-semver` models Semantic Versioning 2.0.0 (`MAJOR.MINOR.PATCH[-PRERELEASE][+BUILD]`) as an immutable, strictly validated domain type implemented in [[modules/semver]] for [[references/wo-001-semver-core-cli]] and consumed by [[concepts/cli-architecture]].

## Key Ideas

### Strict Syntax, Prefix Handling, and Canonical Formatting
- **Optional lowercase `v` prefix:** Parsing accepts at most one leading lowercase `v` (e.g., `v1.2.3` -> `1.2.3`)—now used directly for Git tag filtering in [[concepts/git-tag-discovery]] ([[modules/git]])—while rejecting uppercase `V`, repeated `v` (`vv1.2.3`), and leading or trailing whitespace.
- **Canonical formatting omits `v`:** `Display` always renders `MAJOR.MINOR.PATCH[-PRERELEASE][+BUILD]` without any leading `v`.
- **Core tuple bounds (`u64`):** `MAJOR`, `MINOR`, and `PATCH` must be non-empty ASCII digit sequences with no leading zeros on multi-digit numbers (`0.0.0` valid; `01.2.3`, `1.02.3`, `1.2.03` invalid) and must fit in `u64`.
- **Delimiter precedence (`+` before `-`):** Build metadata (`+...`) is split before pre-release (`-...`) so hyphens inside build metadata (such as `1.0.0+build-1`) are preserved in build metadata rather than misparsed as pre-release identifiers.
- **Pre-release vs. build identifier rules:**
  - Both sections require dot-separated non-empty tokens matching `[0-9A-Za-z-]+`; empty sections (`1.0.0-`, `1.0.0+`, `1.0.0-+build`) and empty tokens (`1.0.0-a..b`, `1.0.0-.a`, `1.0.0-a.`) are rejected.
  - Purely numeric pre-release identifiers forbid leading zeros (`1.0.0-0` valid; `1.0.0-01` invalid) and must fit in `u64`, whereas alphanumeric tokens containing non-digits (e.g., `1.0.0-01a`, `1.0.0-0-1`) may start with `0`.
  - Build metadata identifiers permit leading zeros (e.g., `1.0.0+001`).

### Precedence, Trait Consistency, and Exact Equality
- **`Eq`, `Hash`, and `Ord` ignore build metadata:** Both `PartialEq`/`Eq`, `Hash`, and `Ord`/`PartialOrd` follow SemVer 2.0.0 precedence by ignoring build metadata so Rust's `Eq`/`Ord`/`Hash` consistency invariants hold for sorting, deduplication, and collections (`BTreeMap`, `BTreeSet`, `HashMap`).
- **Pre-release ordering:** For identical core tuples, a normal release has higher precedence than a pre-release; pre-release lists compare left-to-right with numeric < alphanumeric, numeric compared numerically, alphanumeric compared lexically in ASCII order, and a longer list > a shorter prefix.
- **Explicit build comparison & tag tie-breaking:** `Version::eq_exact` compares build metadata alongside precedence fields for callers that need byte-for-byte identity checks. When [[modules/git]] selects among reachable tags of equal SemVer precedence (e.g., `1.2.0+a` vs. `1.2.0+b`), it breaks ties outside `Version::Ord` by comparing canonical `Version::Display` strings lexicographically.

### Graduate-or-Increment Bumping
- Bumping (`major`, `minor`, `patch`) always clears pre-release and build metadata on the resulting version—used both by `git-semver bump` and by `git-semver next` ([[concepts/conventional-commits]]) whenever [[modules/commits]] produces `Some(BumpKind)` (whereas `None` leaves pre-release/build metadata on the baseline tag intact).
- **Standard releases:** `major` -> `(M+1).0.0`, `minor` -> `M.(m+1).0`, `patch` -> `M.m.(p+1)`.
- **Pre-release graduation vs. increment:** Matching `node-semver` release-automation conventions, a bump graduates to the target release when lower components are already zero, and otherwise increments:
  - `patch`: `X.Y.Z-pre` -> `X.Y.Z`
  - `minor`: `X.Y.0-pre` -> `X.Y.0`; `X.Y.Z-pre` (`Z > 0`) -> `X.(Y+1).0`
  - `major`: `X.0.0-pre` -> `X.0.0`; `X.Y.Z-pre` (`Y > 0` or `Z > 0`) -> `(X+1).0.0`
- **Overflow safety:** Bumping uses checked `u64` arithmetic and returns a structured overflow error instead of wrapping or panicking.

### Design Trade-offs
- Rejecting numeric pre-release identifiers above `u64::MAX` rather than using arbitrary-precision integers trades theoretical spec unboundedness for zero-dependency simplicity and predictable memory bounds. ^[inferred]

## Open Questions
- How pre-release bumping flags (`--pre` / `--build`) will compose with graduate-or-increment semantics in post-WO-001 work orders.

## Related
- [[modules/semver]] — concrete Rust implementation of this model
- [[modules/git]] — consumes `Version::parse`, `Ord`, and `Display` for tag discovery
- [[modules/commits]] — produces `BumpKind` from Conventional Commits messages
- [[concepts/git-tag-discovery]] — Git tag selection and build-metadata tie-breaking built on this model
- [[concepts/conventional-commits]] — maps commit history to `BumpKind` and `Version::bump`
- [[concepts/cli-architecture]] — how `current`, `next`, `parse`, and `bump` expose this model on the CLI
- [[references/wo-001-semver-core-cli]] — work order specification and verification summary
- [[references/wo-002-git-tag-discovery]] — work order wiring SemVer filtering to Git tags
- [[references/wo-003-conventional-commits]] — work order wiring `BumpKind` and `Version::bump` to `next`

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `src/semver.rs` (commit `44b6b6063c35a3214a08b6a60632098d682f644a`)
- `src/git/mod.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `src/commits.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
