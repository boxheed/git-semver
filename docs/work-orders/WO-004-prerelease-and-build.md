# WO-004: Pre-Release (`--pre`) & Build Metadata (`--build`) Support

- **Status:** Done
- **Branch:** `feat/wo-004-prerelease-and-build`

## Goal
Add SemVer 2.0.0 pre-release (`--pre <id>`) and build metadata (`--build <meta>`) support to `git-semver` (building on WO-001, WO-002, WO-003, and ADR-001) across both `bump` and `next`, while preserving all existing CLI commands, strict argument validation, and zero-dependency modular Rust architecture.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, Rust `std` only, thin `src/main.rs`, modular `src/` files under 500 lines, SemVer 2.0.0 pre-release graduate-or-increment semantics, and checked `u64` arithmetic)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md`, `docs/work-orders/WO-002-git-tag-discovery.md`, `docs/work-orders/WO-003-conventional-commits.md`

## Affected Boundaries
- `src/semver/mod.rs` + `src/semver/tests.rs` (split from `src/semver.rs`, which is currently 492 lines, so every file stays strictly under 500 lines): add SemVer 2.0.0 `--pre` and `--build` validation/parsing helpers, pre-release/build-aware bumping (`bump_with_options` or equivalent), checked `u64` pre-release counter overflow handling, and comprehensive unit tests.
- `src/main.rs` (thin CLI entrypoint, `< 500` lines): extend `bump` and `next` argument parsing to accept `--pre` and `--build` (in both space-separated and `=` forms, in any order relative to positional arguments and `--repo`), validate `--pre` and `--build` up-front, wire `bump_with_options`, and update `--help` / `-h` usage text.
- `tests/cli.rs` (update the two pre-WO-004 negative assertions that previously treated `--pre` as an unsupported flag on `bump` and `next` to use an unsupported flag such as `--unknown` or `--json`; keep strictly under 500 lines).
- `tests/prerelease_cli.rs` (new CLI integration test file, `< 500` lines, covering `bump` and `next` with `--pre` / `--build`, no-bump `next` behavior, flag ordering/syntax, error cases, and updated `--help` / `-h` output).
- **Note for `/factory-qa` (out of bounds for `/factory-build`):** `tests/acceptance/wo_001_semver_core_cli.sh` (line 233) and `tests/acceptance/wo_003_conventional_commits.sh` (line 419) contain superseded negative assertions checking that `--pre` fails on `bump` and `next`. `/factory-build` must not edit `tests/acceptance/`; during `/factory-qa`, update those two superseded assertions to an unsupported flag and add black-box acceptance coverage for WO-004.

## Design Specification

### SemVer 2.0.0 Pre-Release & Build Metadata Validation (`src/semver/`)
- **Pre-release prefix validation (`--pre <id>`):**
  - Validate `<id>` using the exact SemVer 2.0.0 pre-release identifier grammar: dot-separated non-empty tokens composed solely of ASCII `[0-9A-Za-z-]+`.
  - Purely numeric tokens must have no leading zeros (except `"0"` itself) and must fit within `u64` (returning a structured `SemVerError` on overflow).
  - Reject empty strings, leading/trailing/consecutive dots (`.rc`, `rc.`, `a..b`), any whitespace (leading, trailing, or internal), and invalid characters (e.g., `_`, `+`, `/`, `$`, non-ASCII).
  - Multi-token prefixes (e.g., `alpha.beta`) and valid purely numeric tokens (e.g., `0`) are accepted as valid SemVer 2.0.0 pre-release tokens (`Vec<PrereleaseId>`).
- **Build metadata validation (`--build <meta>`):**
  - Validate `<meta>` using the exact SemVer 2.0.0 build metadata grammar: dot-separated non-empty tokens composed solely of ASCII `[0-9A-Za-z-]+`.
  - Leading zeros on numeric tokens are permitted (e.g., `001`, `20261214.001`).
  - Reject empty strings, leading/trailing/consecutive dots (`.1`, `1.`, `a..b`), any whitespace, and invalid characters (including `+`, `_`, `$`, non-ASCII).

### Pre-Release & Build Metadata Bumping (`src/semver/`)
- Preserve existing `Version::bump(&self, kind: BumpKind) -> Result<Self, SemVerError>` behavior without regression (equivalent to `bump_with_options` with no `--pre` and no `--build`).
- Add `bump_with_options` (or equivalent typed options API) implementing:
  - **Build Metadata Handling:**
    - Always strip any existing build metadata from the input `Version`.
    - If `--build <meta>` is provided, attach `+<meta>` to the resulting version.
  - **Without `--pre`:**
    - Apply WO-001/ADR-001's exact graduate-or-increment core rules (clearing pre-release), and attach `+<meta>` if `--build` is provided (e.g., `1.2.3-rc.1+old` with `patch` + `--build 001` -> `1.2.3+001`; `1.2.3+old` with `patch` + `--build sha.1` -> `1.2.4+sha.1`).
  - **With `--pre <id>` (parsed into `id_tokens: Vec<PrereleaseId>`):**
    - Determine whether the input version is a pre-release matching the target release:
      - `Patch`: `self.is_prerelease()` (`X.Y.Z-pre`)
      - `Minor`: `self.is_prerelease() && self.patch == 0` (`X.Y.0-pre`)
      - `Major`: `self.is_prerelease() && self.minor == 0 && self.patch == 0` (`X.0.0-pre`)
    - **From a normal release** (e.g., `1.2.3`): increment the target core component using checked `u64` arithmetic (`patch` -> `1.2.4`, `minor` -> `1.3.0`, `major` -> `2.0.0`), zero lower core components, and set pre-release to `<id>.1` (e.g., `1.2.4-rc.1`, `1.3.0-alpha.beta.1`).
    - **From a pre-release matching the target release:** keep the same `(major, minor, patch)` tuple (no core increment):
      - If `self.pre` matches `[...id_tokens, PrereleaseId::Numeric(n)]` (exact `<id>` token prefix followed by a single trailing numeric identifier, e.g., `1.2.4-rc.1` or `1.2.4-rc.0` with `--pre rc`, or `1.2.4-alpha.beta.1` with `--pre alpha.beta`), increment `n` using checked `u64` arithmetic (`1.2.4-rc.2`, `1.2.4-rc.1`, `1.2.4-alpha.beta.2`), returning a structured `SemVerError` on `u64::MAX` overflow instead of panicking or wrapping.
      - For all other same-core pre-releases — including bare `<id>` with no numeric suffix (`1.2.4-rc` with `--pre rc`), a different channel/prefix (`1.2.4-alpha.2` with `--pre rc`), deeper suffixes (`1.2.4-rc.1.2` with `--pre rc`), or non-numeric trailing identifiers (`1.2.4-rc.beta` with `--pre rc`) — keep the same core tuple and set pre-release to `<id>.1` (`1.2.4-rc.1`).
    - **From a pre-release where lower components are non-zero for a higher bump** (e.g., `minor` on `1.2.3-rc.1`, `major` on `1.2.0-rc.1`, or `major` on `1.0.1-rc.1`): increment the target core component using checked `u64` arithmetic, zero lower core components, and start pre-release at `<id>.1` (`1.3.0-rc.1`, `2.0.0-rc.1`).
  - Use checked `u64` arithmetic for all core and pre-release counter increments; return a structured `SemVerError` on any overflow.

### CLI Behaviour (`src/main.rs`)
- **Extend `bump`:** `git-semver bump <major|minor|patch> <version> [--pre <id>] [--build <meta>]`
  - Accept `--pre <id>`, `--pre=<id>`, `--build <meta>`, and `--build=<meta>` in any position/order after `bump` relative to `<major|minor|patch>` and `<version>` (e.g., `bump --pre rc patch 1.2.3`, `bump patch --build 001 1.2.3`, `bump patch 1.2.3 --pre=rc --build=001`).
  - Positional arguments remain ordered (`<major|minor|patch>` first, `<version>` second).
  - Accept an optional single leading lowercase `v` on `<version>` (matching WO-001) and print the canonical bumped version followed by a newline to `stdout`, empty `stderr`, exit `0`.
- **Extend `next`:** `git-semver next [--repo <path>] [--pre <id>] [--build <meta>]`
  - Accept `--repo <path>` / `--repo=<path>`, `--pre <id>` / `--pre=<id>`, and `--build <meta>` / `--build=<meta>` in any order after `next`.
  - Validate `--pre` and `--build` identifiers up-front during argument parsing so invalid values always fail with a non-zero exit code and `error: ...` on `stderr`, even when the repository has no bumping commits or an unborn `HEAD`.
  - When Conventional Commits since the latest reachable SemVer tag trigger `Major`, `Minor`, or `Patch`, compute the bumped version using the same `bump_with_options` rules and print the canonical result to `stdout`, empty `stderr`, exit `0`.
  - When Conventional Commits trigger no bump (`None` — including unborn `HEAD`, no commits since the winning tag, or only non-bumping/non-conventional commits), print the current canonical version completely unchanged (preserving any existing pre-release or build metadata on the winning tag, or `0.0.0` when untagged/unborn; do not apply `--pre` or `--build`) to `stdout`, empty `stderr`, exit `0`.
- **Strict Argument Validation (consistent with WO-001..003):**
  - Reject missing or empty flag values: `--pre`, `--pre=`, `--pre ""`, `--build`, `--build=`, `--build ""`, `--repo`, `--repo=`, `--repo ""`.
  - In space-separated form (`--pre <val>`, `--build <val>`), if the immediately following token starts with `-` (e.g., `bump patch 1.2.3 --pre --build`, `bump patch 1.2.3 --pre -h`, `next --build --repo .`), reject it as a missing flag value rather than consuming another flag as an identifier; leading-hyphen SemVer identifiers (such as `--pre=-` or `--build=-1`) remain expressible via the unambiguous `=` form (`--pre=<val>`, `--build=<val>`).
  - Reject duplicate `--pre`, `--build`, or `--repo` flags across any combination of space and `=` forms (`--pre a --pre b`, `--pre=a --pre=b`, `--pre a --pre=b`, etc.).
  - Reject invalid SemVer identifiers in `--pre` or `--build`.
  - Reject missing required positional arguments on `bump`, extra positional arguments on `bump` or `next`, and unknown/unsupported flags (including `bump --help`, `bump -h`, `bump --repo .`, `next --help`, `next -h`, `next --json`, `current --pre rc`, `current --build 001`, `parse --pre rc 1.2.3`, `parse --build 001 1.2.3`).
  - On any error, print a clear `error: ...` message to `stderr`, empty `stdout`, and exit non-zero.
- **Usage Documentation (`--help` / `-h`):**
  - Update usage text to document `[--pre <id>] [--build <meta>]` on both `bump` and `next`.
- **No Regressions:**
  - Preserve all existing `parse`, `bump`, `current`, `next`, `--help` / `-h`, and `--version` / `-V` behavior.

### Testing
- **Unit tests in `src/semver/tests.rs`:**
  - Normal release + `--pre` (`patch`, `minor`, `major`), including multi-token `--pre alpha.beta` and numeric `--pre 0`.
  - Same-channel pre-release increment (`1.2.4-rc.1` -> `1.2.4-rc.2`, `1.2.4-rc.0` -> `1.2.4-rc.1`, `1.2.0-rc.1` + `minor` -> `1.2.0-rc.2`, `2.0.0-rc.1` + `major` -> `2.0.0-rc.2`, `1.2.4-alpha.beta.1` + `--pre alpha.beta` -> `1.2.4-alpha.beta.2`, `0.0.0-alpha.1` across `patch`/`minor`/`major`).
  - Bare-channel advance (`1.2.4-rc` + `--pre rc` -> `1.2.4-rc.1`, `1.2.4-alpha.beta` + `--pre alpha.beta` -> `1.2.4-alpha.beta.1`).
  - Channel switch and non-matching suffix reset (`1.2.4-alpha.2` + `--pre rc` -> `1.2.4-rc.1`, `1.2.4-rc.1.2` + `--pre rc` -> `1.2.4-rc.1`, `1.2.4-rc.beta` + `--pre rc` -> `1.2.4-rc.1`).
  - Higher-bump reset (`1.2.3-rc.1` + `minor` + `--pre rc` -> `1.3.0-rc.1`, `1.2.0-rc.1` + `major` + `--pre rc` -> `2.0.0-rc.1`, `1.0.1-rc.1` + `major` + `--pre rc` -> `2.0.0-rc.1`).
  - `--build` alone (with graduation and normal bump, stripping prior build metadata) and combined with `--pre` (replacing/stripping prior build metadata).
  - Overflow handling: `u64::MAX` overflow on pre-release counter (`1.2.4-rc.18446744073709551615` + `patch` + `--pre rc`), `u64::MAX` core overflow with `--pre`, and non-overflowing same-core pre-release increment on `18446744073709551615.0.0-rc.1` + `major` + `--pre rc`.
  - Validation rejections for invalid `--pre` (empty, leading zeros like `01` / `rc.01`, leading/trailing/consecutive dots, whitespace, `_`, `+`, `u64` overflow) and invalid `--build` (empty, leading/trailing/consecutive dots, whitespace, `+`, `_`, `$`), plus valid leading zeros in `--build` (`001`).
- **CLI integration tests in `tests/prerelease_cli.rs` (and updated `tests/cli.rs`):**
  - `bump` with `--pre` and `--build` in both space and `=` forms, arbitrary flag positions relative to `<kind>` and `<version>`, `v`-prefixed input, pre-release increment, bare channel, channel switch, higher-bump reset, build-only graduation, `=`-form leading-hyphen identifiers (`--pre=-`, `--build=-1`), and `u64::MAX` pre-release overflow.
  - `next` with `--pre` and `--build` across untagged repos, tagged repos with `fix:` / `feat:` / breaking commits, pre-release tags (incrementing same channel, switching channel, resetting on higher bump, graduating with `--build` only), flag permutations with `--repo`, and no-bump repos (unborn `HEAD`, no commits since tag, non-bumping commits only) returning the current version completely unchanged (including preserving existing tag metadata when `--build` is passed).
  - Up-front `--pre` / `--build` validation failure on `next` even when there are no bumping commits or unborn `HEAD`.
  - Argument validation errors on `bump` and `next`: missing/empty flag values, space-separated value starting with `-` (`--pre --build`, `--pre -h`, `--build --repo`), duplicate flags across space and `=` forms, invalid `--pre` / `--build` identifiers, missing/extra positional arguments, unknown flags (`bump --help`, `next --help`, `bump --repo .`, `current --pre rc`, `parse --build 001 1.2.3`).
  - Updated `--help` / `-h` output documenting `--pre` and `--build` on `bump` and `next`.

## Non-Goals and Constraints
- No Git mutations or `tag` subcommand (deferred to WO-005).
- No `--json` output or `changelog` subcommand (deferred to WO-006).
- No separate `bump pre` sub-level beyond `--pre <id>` on `major`/`minor`/`patch`.
- Zero external crate dependencies: `[dependencies]` in `Cargo.toml` must remain empty; use Rust `std` only and invoke `git` via `std::process::Command`.
- Keep `src/main.rs` as a thin CLI entrypoint and keep every source file under `src/` and every test file under `tests/` strictly under 500 lines.
- Always build and test with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
- Do not modify protected governance, script, or acceptance-test paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`) during `/factory-build`.

## Acceptance Criteria
- [x] Running `git-semver --help` and `git-semver -h` exits `0` with empty `stderr` and prints usage text to `stdout` documenting `[--pre <id>]` and `[--build <meta>]` on both `bump` and `next`.
- [x] Running `git-semver bump <major|minor|patch> <version>` with `--pre` and/or `--build` (in both space-separated and `=` forms, and in any flag order relative to positional arguments) prints the expected canonical SemVer 2.0.0 version to `stdout` with empty `stderr` and exits `0`:
  - Normal release + `--pre`: `bump patch 1.2.3 --pre rc` -> `1.2.4-rc.1`; `bump minor 1.2.3 --pre=beta` -> `1.3.0-beta.1`; `bump major v1.2.3+old --pre alpha.beta` -> `2.0.0-alpha.beta.1`; `bump --pre rc patch 1.2.3` -> `1.2.4-rc.1`.
  - Same-channel pre-release increment: `bump patch 1.2.4-rc.1 --pre rc` -> `1.2.4-rc.2`; `bump patch 1.2.4-rc.0 --pre rc` -> `1.2.4-rc.1`; `bump minor 1.2.0-rc.1 --pre rc` -> `1.2.0-rc.2`; `bump major 2.0.0-rc.1 --pre rc` -> `2.0.0-rc.2`; `bump patch 1.2.4-alpha.beta.1 --pre alpha.beta` -> `1.2.4-alpha.beta.2`.
  - Bare-channel advance: `bump patch 1.2.4-rc --pre rc` -> `1.2.4-rc.1`; `bump patch 1.2.4-alpha.beta --pre alpha.beta` -> `1.2.4-alpha.beta.1`.
  - Channel switch and non-matching suffix reset: `bump patch 1.2.4-alpha.2 --pre rc` -> `1.2.4-rc.1`; `bump patch 1.2.4-rc.1.2 --pre rc` -> `1.2.4-rc.1`; `bump patch 1.2.4-rc.beta --pre rc` -> `1.2.4-rc.1`.
  - Higher-bump reset: `bump minor 1.2.3-rc.1 --pre rc` -> `1.3.0-rc.1`; `bump major 1.2.0-rc.1 --pre rc` -> `2.0.0-rc.1`; `bump major 1.0.1-rc.1 --pre rc` -> `2.0.0-rc.1`.
  - Build metadata only (preserving WO-001 graduation/increment and stripping prior build metadata): `bump patch 1.2.3+old --build 001` -> `1.2.4+001`; `bump patch 1.2.3-rc.1+old --build=sha.001` -> `1.2.3+sha.001`.
  - Combined `--pre` and `--build` (stripping/replacing prior build metadata): `bump patch 1.2.4-rc.1+old --pre rc --build sha.01` -> `1.2.4-rc.2+sha.01`; `bump --build=20261214.001 minor 1.2.3 --pre=rc` -> `1.3.0-rc.1+20261214.001`; `bump patch 1.2.4-rc.1+old --pre rc` -> `1.2.4-rc.2`.
  - Leading-hyphen identifiers passed via `=` form: `bump patch 1.2.3 --pre=- --build=-1` -> `1.2.4--.1+-1`.
- [x] Running `git-semver next [--repo <path>] [--pre <id>] [--build <meta>]` (with space-separated or `=` forms in any flag order) against isolated Git repositories prints the expected canonical SemVer 2.0.0 version to `stdout` with empty `stderr` and exits `0`:
  - Untagged repository with bumping commits: `fix:` + `--pre alpha` -> `0.0.1-alpha.1`; `feat:` + `--pre rc --build 001` -> `0.1.0-rc.1+001`; `feat!:` + `--build sha.1` -> `1.0.0+sha.1`.
  - Tagged normal release (`v1.2.3`) with commits since tag: `fix:` + `--pre rc` -> `1.2.4-rc.1`; `feat:` + `--pre beta --build 001` -> `1.3.0-beta.1+001`; breaking commit + `--pre rc` -> `2.0.0-rc.1`.
  - Tagged pre-release (`v1.2.0-rc.1+old`) with commits since tag: `fix:` + `--pre rc` -> `1.2.0-rc.2`; `feat:` + `--pre rc --build new.1` -> `1.2.0-rc.2+new.1`; `feat:` + `--pre beta` -> `1.2.0-beta.1`; `feat:` + `--build 001` (no `--pre`) -> `1.2.0+001`; breaking commit + `--pre rc` -> `2.0.0-rc.1`.
  - No-bump cases (`None`): unborn `HEAD`, tagged repo with zero commits since tag, or tagged repo with only non-bumping/non-conventional commits (e.g., `v1.2.3+old` or `v1.2.0-rc.1+old` followed only by `docs:`/`chore:`) with valid `--pre rc` and/or `--build sha.1` prints the current canonical version completely unchanged (`0.0.0`, `1.2.3+old`, or `1.2.0-rc.1+old`) without applying `--pre` or `--build`.
- [x] Running `git-semver bump` or `git-semver next` fails with a non-zero exit code, empty `stdout`, and a clear `error: ...` message on `stderr` for:
  - Missing or empty flag values (`--pre`, `--pre=`, `--pre ""`, `--build`, `--build=`, `--build ""`).
  - Space-separated `--pre` or `--build` followed by a token starting with `-` (e.g., `bump patch 1.2.3 --pre --build`, `bump patch 1.2.3 --pre -h`, `next --build --repo .`).
  - Duplicate flags across space and `=` forms (`--pre a --pre b`, `--pre=a --pre=b`, `--pre a --pre=b`, `--build a --build=b`, `--repo a --repo=b`).
  - Invalid SemVer identifiers in `--pre` (e.g., `01`, `rc.01`, `.rc`, `rc.`, `a..b`, `rc_1`, `rc+1`, ` rc`, `18446744073709551616`) or `--build` (e.g., `.1`, `1.`, `a..b`, `build_1`, `a+b`, `build$1`, ` 001`), including on `next` when the repository has no bumping commits or an unborn `HEAD`.
  - Pre-release counter `u64::MAX` overflow (`bump patch 1.2.4-rc.18446744073709551615 --pre rc`, and `next --pre rc` on a repo tagged `v1.2.4-rc.18446744073709551615` with a `fix:` commit) and core component `u64::MAX` overflow with `--pre`.
  - Missing or extra positional arguments on `bump`, extra positional arguments on `next`, and unknown/unsupported flags (including `bump --help`, `bump -h`, `bump --repo .`, `next --help`, `next -h`, `next --json`, `current --pre rc`, `current --build 001`, `parse --pre rc 1.2.3`, `parse --build 001 1.2.3`).
- [x] Existing WO-001, WO-002, and WO-003 commands (`parse`, `bump` without flags, `current`, `next` without flags, `--version` / `-V`, `--help` / `-h`) continue to behave without regression.
- [x] `Cargo.toml` keeps `[dependencies]` empty, every source file under `src/` and test file under `tests/` is strictly under 500 lines, and `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`.

## Verification
- **`./scripts/verify.sh`:** PASS (4s) (commit `c0f00a6`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
