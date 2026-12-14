---
title: >-
    SemVer 2.0.0 Core Model
category: concepts
tags: [semver, parsing, ordering, bumping]
aliases: [SemVer 2.0.0, semver-core]
relationships:
  - target: "[[references/wo-001-semver-core-cli]]"
    type: derived_from
  - target: "[[references/wo-004-prerelease-and-build]]"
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
  - "repo:git-semver/docs/work-orders/WO-004-prerelease-and-build.md"
  - "repo:git-semver/commit/59c994967c357f58fdd13f6ea9ff54cf9acb4239"
summary: >-
    Strict SemVer 2.0.0 parsing, build-metadata-ignoring precedence ordering, and checked u64 graduate-or-increment and pre-release/build bumping rules for git-semver.
provenance:
  extracted: 0.91
  inferred: 0.09
  ambiguous: 0.0
base_confidence: 0.54
lifecycle: draft
lifecycle_changed: 2026-12-14
tier: supporting
valid_from: 2026-12-14
created: 2026-12-14T00:01:18Z
updated: 2026-12-14T19:53:00Z
---

# SemVer 2.0.0 Core Model

`git-semver` models Semantic Versioning 2.0.0 (`MAJOR.MINOR.PATCH[-PRERELEASE][+BUILD]`) as an immutable, strictly validated domain type implemented in [[modules/semver]] for [[references/wo-001-semver-core-cli]] and extended in [[references/wo-004-prerelease-and-build]], consumed by [[concepts/cli-architecture]].

## Key Ideas

### Strict Syntax, Prefix Handling, and Canonical Formatting
- **Optional lowercase `v` prefix:** Parsing accepts at most one leading lowercase `v` (e.g., `v1.2.3` -> `1.2.3`)—used directly for Git tag filtering in [[concepts/git-tag-discovery]] ([[modules/git]])—while rejecting uppercase `V`, repeated `v` (`vv1.2.3`), and leading or trailing whitespace.
- **Canonical formatting omits `v`:** `Display` always renders `MAJOR.MINOR.PATCH[-PRERELEASE][+BUILD]` without any leading `v`.
- **Core tuple bounds (`u64`):** `MAJOR`, `MINOR`, and `PATCH` must be non-empty ASCII digit sequences with no leading zeros on multi-digit numbers (`0.0.0` valid; `01.2.3`, `1.02.3`, `1.2.03` invalid) and must fit in `u64`.
- **Delimiter precedence (`+` before `-`):** Build metadata (`+...`) is split before pre-release (`-...`) so hyphens inside build metadata (such as `1.0.0+build-1`) are preserved in build metadata rather than misparsed as pre-release identifiers.
- **Pre-release vs. build identifier rules (shared with `--pre` / `--build`):**
  - Both sections require dot-separated non-empty tokens matching `[0-9A-Za-z-]+`; empty sections (`1.0.0-`, `1.0.0+`, `1.0.0-+build`) and empty tokens (`1.0.0-a..b`, `1.0.0-.a`, `1.0.0-a.`) are rejected.
  - Purely numeric pre-release identifiers forbid leading zeros (`1.0.0-0` valid; `1.0.0-01` invalid) and must fit in `u64`, whereas alphanumeric tokens containing non-digits (e.g., `1.0.0-01a`, `1.0.0-0-1`) may start with `0`.
  - Build metadata identifiers permit leading zeros (e.g., `1.0.0+001`, `20261214.001`).

### Precedence, Trait Consistency, and Exact Equality
- **`Eq`, `Hash`, and `Ord` ignore build metadata:** Both `PartialEq`/`Eq`, `Hash`, and `Ord`/`PartialOrd` follow SemVer 2.0.0 precedence by ignoring build metadata so Rust's `Eq`/`Ord`/`Hash` consistency invariants hold for sorting, deduplication, and collections (`BTreeMap`, `BTreeSet`, `HashMap`).
- **Pre-release ordering:** For identical core tuples, a normal release has higher precedence than a pre-release; pre-release lists compare left-to-right with numeric < alphanumeric, numeric compared numerically, alphanumeric compared lexically in ASCII order, and a longer list > a shorter prefix.
- **Explicit build comparison & tag tie-breaking:** `Version::eq_exact` compares build metadata alongside precedence fields for callers that need byte-for-byte identity checks. When [[modules/git]] selects among reachable tags of equal SemVer precedence (e.g., `1.2.0+a` vs. `1.2.0+b`), it breaks ties outside `Version::Ord` by comparing canonical `Version::Display` strings lexicographically.

### Graduate-or-Increment, Pre-Release (`--pre`), and Build Metadata (`--build`) Bumping
- Bumping (`major`, `minor`, `patch`) via `Version::bump_with_options` is used both by `git-semver bump` and by `git-semver next` ([[concepts/conventional-commits]]) whenever [[modules/commits]] produces `Some(BumpKind)` (whereas `None` leaves any pre-release/build metadata on the baseline tag intact without applying `--pre` or `--build`).
- **Build metadata handling:** Any existing build metadata on the input version is always stripped; `+<meta>` is attached to the resulting version if and only if `--build <meta>` is supplied.
- **Without `--pre` (graduate-or-increment):** Always clears pre-release identifiers (and attaches `+<meta>` if `--build` is given):
  - **Standard releases:** `major` -> `(M+1).0.0`, `minor` -> `M.(m+1).0`, `patch` -> `M.m.(p+1)`.
  - **Pre-release graduation vs. increment:** Matching `node-semver` release-automation conventions, a bump graduates to the target release when lower components are already zero, and otherwise increments:
    - `patch`: `X.Y.Z-pre` -> `X.Y.Z`
    - `minor`: `X.Y.0-pre` -> `X.Y.0`; `X.Y.Z-pre` (`Z > 0`) -> `X.(Y+1).0`
    - `major`: `X.0.0-pre` -> `X.0.0`; `X.Y.Z-pre` (`Y > 0` or `Z > 0`) -> `(X+1).0.0`
- **With `--pre <id>` (parsed into `id_tokens: Vec<PrereleaseId>`):**
  - Target-matching pre-release check: `patch` matches `X.Y.Z-pre` (`is_prerelease()`), `minor` matches `X.Y.0-pre` (`is_prerelease() && patch == 0`), and `major` matches `X.0.0-pre` (`is_prerelease() && minor == 0 && patch == 0`).
  - **Normal release or higher-bump with non-zero lower components:** Increment the target core component via checked `u64` arithmetic, zero lower core components, and initialize pre-release to `<id>.1` (e.g., `1.2.3` + `patch` + `--pre rc` -> `1.2.4-rc.1`; `1.2.3-rc.1` + `minor` + `--pre rc` -> `1.3.0-rc.1`).
  - **Target-matching pre-release:** Keep `(major, minor, patch)` unchanged; if `self.pre` matches `[...id_tokens, PrereleaseId::Numeric(n)]` (exact `<id>` prefix followed by one numeric counter, e.g., `1.2.4-rc.1` or `1.2.4-alpha.beta.1`), increment `n` via checked `u64` arithmetic (`1.2.4-rc.2`, `1.2.4-alpha.beta.2`); for bare `<id>` (`1.2.4-rc`), channel switches (`1.2.4-alpha.2` with `--pre rc`), deeper suffixes (`1.2.4-rc.1.2`), or non-numeric trailing identifiers (`1.2.4-rc.beta`), reset pre-release to `<id>.1`.
- **Overflow safety:** All core component and pre-release counter increments use checked `u64` arithmetic and return a structured `SemVerError::BumpOverflow` instead of wrapping or panicking.

### Design Trade-offs
- Rejecting numeric pre-release identifiers above `u64::MAX` rather than using arbitrary-precision integers trades theoretical spec unboundedness for zero-dependency simplicity and predictable memory bounds. ^[inferred]

## Open Questions
- None currently open on the SemVer 2.0.0 core model after `WO-004` integrated `--pre` and `--build` composition with graduate-or-increment semantics. ^[inferred]

## Related
- [[modules/semver]] — concrete Rust implementation (`src/semver/mod.rs` and `src/semver/tests.rs`) of this model
- [[modules/git]] — consumes `Version::parse`, `Ord`, and `Display` for tag discovery
- [[modules/commits]] — produces `BumpKind` from Conventional Commits messages
- [[concepts/git-tag-discovery]] — Git tag selection and build-metadata tie-breaking built on this model
- [[concepts/conventional-commits]] — maps commit history to `BumpKind` and `Version::bump_with_options`
- [[concepts/cli-architecture]] — how `current`, `next`, `parse`, and `bump` expose this model on the CLI
- [[references/wo-001-semver-core-cli]] — work order specification and verification summary
- [[references/wo-002-git-tag-discovery]] — work order wiring SemVer filtering to Git tags
- [[references/wo-003-conventional-commits]] — work order wiring `BumpKind` and `Version::bump` to `next`
- [[references/wo-004-prerelease-and-build]] — work order adding `--pre` / `--build` bumping and splitting `src/semver/`

## Sources
- `docs/work-orders/WO-001-semver-core-cli.md`
- `docs/work-orders/WO-002-git-tag-discovery.md`
- `docs/work-orders/WO-003-conventional-commits.md`
- `docs/work-orders/WO-004-prerelease-and-build.md`
- `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md`
- `src/semver/mod.rs` (commit `59c994967c357f58fdd13f6ea9ff54cf9acb4239`)
- `src/semver/tests.rs` (commit `59c994967c357f58fdd13f6ea9ff54cf9acb4239`)
- `src/git/mod.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
- `src/commits.rs` (commit `1e00af546cbebdc35266cfe034927e0b2667e5d0`)
