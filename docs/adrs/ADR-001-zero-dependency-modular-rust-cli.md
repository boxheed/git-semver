# ADR-001: Zero-Dependency Modular Rust CLI & SemVer 2.0.0 Core Model

- **Status:** Accepted
- **Date:** 2026-12-13
- **Related Work Orders:** WO-001

## Context
`git-semver` is a standalone Rust CLI tool for computing and managing Semantic Versioning (SemVer 2.0.0) versions from Git repository history. As the initial crate scaffold (WO-001), we need foundational architectural decisions covering crate dependencies, module boundaries, SemVer 2.0.0 data modeling (specifically `Eq`/`Ord` semantics with build metadata and numeric overflow bounds), pre-release bumping semantics, and CLI I/O conventions so that subsequent Work Orders (Git tag discovery in WO-002, Conventional Commits analysis in WO-003) build on a stable, predictable core.

## Decision

1. **Zero External Crate Dependencies (Rust `std` Only):**
   - `Cargo.toml` targets Rust edition `2021`, defines binary `git-semver`, and keeps `[dependencies]` strictly empty.
   - All parsing, CLI argument handling, formatting, and (in future WOs) `git` subprocess invocations use Rust `std` only. This eliminates supply-chain bloat, keeps offline/hermetic builds fast, and enforces explicit, auditable error handling.

2. **Thin CLI Entrypoint & Focused Domain Modules:**
   - `src/main.rs` remains a thin CLI layer responsible only for parsing `std::env::args`, dispatching subcommands, writing clean scriptable output to `stdout`, printing concise diagnostic messages to `stderr`, and mapping errors to non-zero exit codes.
   - Core SemVer 2.0.0 domain logic lives in `src/semver.rs`. Future domains (Git integration, Conventional Commits) will live in sibling modules under `src/`, with every source file kept under 500 lines.

3. **SemVer 2.0.0 Precedence, Equality, and Bounds:**
   - Core components (`major`, `minor`, `patch`) and purely numeric pre-release identifiers are bounded to `u64`, rejecting overflow explicitly during both parsing and bumping (checked arithmetic).
   - Parsing accepts an optional single lowercase `v` prefix (for seamless compatibility with Git tags in WO-002) while rejecting uppercase `V`, multiple `v` prefixes, and surrounding whitespace; canonical formatting omits the `v` prefix.
   - Both `Ord`/`PartialOrd` and `Eq`/`PartialEq` follow SemVer 2.0.0 precedence (ignoring build metadata) so Rust's `Eq`/`Ord` consistency contract holds for sorting, deduplication, and ordered collections (`BTreeMap`/`BTreeSet`). A dedicated `eq_exact` method is provided when build metadata must also be compared.

4. **Pre-Release Bumping Semantics (Graduate or Increment):**
   - Bumping always strips pre-release and build metadata.
   - For pre-release versions, bumping graduates to the target release when the lower components are already zero (`patch` on `X.Y.Z-pre` -> `X.Y.Z`; `minor` on `X.Y.0-pre` -> `X.Y.0`; `major` on `X.0.0-pre` -> `X.0.0`), and otherwise increments the target component (`minor` on `X.Y.Z-pre` with `Z > 0` -> `X.(Y+1).0`; `major` on `X.Y.Z-pre` with `Y > 0 || Z > 0` -> `(X+1).0.0`). This matches standard `node-semver` / release-automation expectations.

## Consequences
- **Positive:** Fast, deterministic builds with zero dependency maintenance; strict adherence to Rust trait invariants (`Eq` consistent with `Ord`); clean separation between pure SemVer logic and CLI/Git I/O.
- **Trade-offs:** Hand-written CLI argument parsing and SemVer parsing require disciplined unit and black-box testing to cover edge cases (malformed flags, overflow, pre-release precedence rules). Numeric pre-release identifiers larger than `u64::MAX` are rejected rather than compared with arbitrary-precision integers, which is safe and predictable for real-world versioning.
