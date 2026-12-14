# WO-006: Structured `--json` Output & `changelog` Subcommand

- **Status:** Done
- **Branch:** `feat/wo-006-json-and-changelog`

## Goal
Add structured `--json` output across all `git-semver` subcommands (`parse`, `bump`, `current`, `next`, `tag`, and `changelog`) and introduce the `changelog` subcommand (building on WO-001 through WO-005 and ADR-001) to complete the core `git-semver` CLI feature set using zero external crate dependencies.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, Rust `std` only, thin `src/main.rs`, modular `src/` files strictly under 500 lines, SemVer 2.0.0 canonical formatting and checked `u64` arithmetic)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md`, `docs/work-orders/WO-002-git-tag-discovery.md`, `docs/work-orders/WO-003-conventional-commits.md`, `docs/work-orders/WO-004-prerelease-and-build.md`, `docs/work-orders/WO-005-tag-command.md`

## Affected Boundaries
- `src/json.rs` (new focused module, `< 500` lines): deterministic, zero-dependency RFC 8259 JSON serialization and string escaping helpers plus JSON renderers for `parse`, `bump`, `current`, `next`, `tag`, and `changelog`, along with unit tests for escaping and formatting.
- `src/commits.rs` (`< 500` lines): expose a structured commit parser (e.g., `ParsedCommit` / `parse_commit`) returning commit type, optional scope, description, breaking flag, and bump classification so `next`, `tag`, and `changelog` share a single source of truth for Conventional Commits 1.0.0 parsing.
- `src/changelog.rs` (new focused module, `< 500` lines): changelog data structures (`Changelog`, `ChangelogEntry`), grouping of raw `(hash, message)` commits into `breaking`, `features`, and `fixes` using `src/commits.rs`, deterministic Markdown rendering, and unit tests.
- `src/git/` (`src/git/mod.rs`, `src/git/tag.rs`, and/or a small sibling submodule/test file so every file stays `< 500` lines):
  - Extend `create_tag` (e.g., returning a `TagResult` containing `tag`, `version`, `dry_run`, and `lightweight`) so `tag --json` emits structured fields without duplicating calculation logic.
  - Add changelog range resolution and commit-log reading (`git -C <path> log --format=%H%x1f%B%x00`, with `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE` cleared) supporting default and explicit `--from` / `--to` refs, winning reachable SemVer tag discovery relative to `--to`, unborn `HEAD` handling, and lossy non-UTF-8 decoding.
- `src/main.rs` (thin CLI entrypoint, `< 500` lines): add `--json` flag parsing across `parse`, `bump`, `current`, `next`, `tag`, and `changelog`, add `changelog` subcommand argument parsing and dispatch, support empty `stdout` (0 bytes, no spurious blank line) for empty Markdown changelogs, and update `--help` / `-h` usage text.
- `tests/changelog_cli.rs` (new CLI integration test file, `< 500` lines): black-box CLI integration tests covering `--json` across all subcommands (including `tag --dry-run`), `changelog` Markdown and `--json` output, `--from` / `--to` ranges, empty/untagged/unborn repos, special-character JSON escaping, error handling on `stdout`/`stderr`, and `--help` / `-h` output.
- `tests/cli.rs`, `tests/prerelease_cli.rs`, and `tests/tag_cli.rs` (keep each strictly `< 500` lines): update legacy negative test assertions that previously checked `--json` was rejected as an unknown flag (replacing `--json` with another unsupported flag such as `--xml` or `--yaml` so unknown-flag rejection coverage is preserved).
- *Note for `/factory-qa`:* Existing acceptance scripts in `tests/acceptance/wo_001_semver_core_cli.sh` through `tests/acceptance/wo_005_tag_command.sh` (which are protected during `/factory-build`) contain legacy assertions expecting `--json` to be rejected on `parse`, `bump`, `current`, `next`, and `tag`; `/factory-qa` should update those legacy assertions alongside authoring WO-006 acceptance tests.

## Design Specification

### Deterministic Zero-Dependency JSON Serialization (`src/json.rs`)
- Implement RFC 8259-compliant compact single-line JSON serialization directly in Rust `std` (zero external crates).
- Every `--json` invocation prints a single compact JSON object terminated by a single `\n` to `stdout`, empty `stderr`, and exits `0`.
- String escaping MUST handle:
  - `"` -> `\"`
  - `\` -> `\\`
  - `\u{0008}` (BS) -> `\b`
  - `\u{000C}` (FF) -> `\f`
  - `\n` (`\u{000A}`) -> `\n`
  - `\r` (`\u{000D}`) -> `\r`
  - `\t` (`\u{0009}`) -> `\t`
  - All other ASCII control characters (`U+0000..=U+001F`) -> lowercase `\u00xx`
  - Valid non-control UTF-8 characters preserved verbatim.
- Key ordering is deterministic across runs (fixed struct field order as specified below).
- **Error contract:** On any error (invalid arguments, invalid SemVer or `--pre`/`--build` identifiers, invalid/non-Git repo, unresolvable `--from`/`--to`, no bump on `tag`, dirty working tree, existing tag, missing Git identity, `u64` overflow), emit **nothing** (`0` bytes) to `stdout`, print `error: ...` to `stderr`, and exit non-zero. Never emit JSON error objects.

### `--json` Output Schemas Across Existing Subcommands (`src/main.rs` + `src/json.rs`)
- `--json` is a boolean flag accepted in any position among subcommand arguments/flags:
  - Reject `--json=...` (e.g., `--json=true`, `--json=false`, `--json=`) as an unexpected flag.
  - Reject duplicate `--json` flags (e.g., `--json --json`).
- **`parse <version> [--json]`** (also accepts `parse --json <version>`):
  - Emits:
    ```json
    {"version":"1.2.3-alpha.1+build.42","major":1,"minor":2,"patch":3,"prerelease":"alpha.1","build":"build.42"}
    ```
  - `"version"`: canonical SemVer string (without leading `v`).
  - `"major"`, `"minor"`, `"patch"`: JSON numbers (`u64`).
  - `"prerelease"`: dot-joined pre-release string without leading `-`, or `null` when absent.
  - `"build"`: dot-joined build metadata string without leading `+`, or `null` when absent.
- **`bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] [--json]`**:
  - Emits:
    ```json
    {"version":"1.3.0-rc.1+build.7","bump":"minor","prerelease":"rc.1","build":"build.7"}
    ```
  - `"version"`: resulting canonical SemVer string.
  - `"bump"`: `"major"`, `"minor"`, or `"patch"`.
  - `"prerelease"`: resulting pre-release string (without leading `-`) or `null`.
  - `"build"`: resulting build metadata string (without leading `+`) or `null`.
- **`current [--repo <path>] [--json]`**:
  - Emits:
    ```json
    {"version":"1.2.3"}
    ```
  - `"version"`: canonical highest reachable SemVer tag version, or `"0.0.0"` when untagged or unborn `HEAD`.
- **`next [--repo <path>] [--pre <id>] [--build <meta>] [--json]`**:
  - Emits:
    ```json
    {"current":"1.2.3","next":"1.3.0","bump":"minor"}
    ```
  - `"current"`: current reachable SemVer version (`"0.0.0"` when untagged/unborn).
  - `"next"`: computed next canonical SemVer version (equal to `"current"` when no bump applies, even if `--pre`/`--build` were passed, preserving WO-004 semantics).
  - `"bump"`: `"major"`, `"minor"`, `"patch"`, or `null` when no bump applies.
- **`tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] [--json]`**:
  - Preserves all WO-005 pre-flight checks, dirty-tree protection, no-bump rejection, ref-name validation, existing-tag protection, `--dry-run` zero-mutation semantics, and unsigned local tag creation.
  - Emits:
    ```json
    {"tag":"v1.3.0","version":"1.3.0","dry_run":false,"kind":"annotated"}
    ```
  - `"tag"`: full created (or dry-run target) tag name (`<prefix><canonical-version>`), properly JSON-escaped (e.g., for custom prefixes containing quotes or backslashes).
  - `"version"`: canonical SemVer version string without prefix.
  - `"dry_run"`: JSON boolean (`true` when `--dry-run` is set, else `false`).
  - `"kind"`: `"lightweight"` when `--lightweight` is set, else `"annotated"`.

### `changelog` Subcommand (`src/commits.rs`, `src/git/`, `src/changelog.rs`, `src/main.rs`)
- **CLI signature:**
  `git-semver changelog [--repo <path>] [--from <ref>] [--to <ref>] [--json]`
- **Flag syntax & validation:**
  - Accept all flags in any order after `changelog`.
  - Support both space-separated (`--flag <val>`) and `=` (`--flag=<val>`) forms for `--repo`, `--from`, and `--to`.
  - `--json` is a boolean flag; reject `--json=...` as an unexpected flag.
  - Reject duplicate flags across any combination of space and `=` forms (`--repo`, `--from`, `--to`, `--json`).
  - Reject missing or empty values for `--repo`, `--from`, and `--to` (`--from ""`, `--from=`, `--to ""`, `--to=`, `--repo ""`, `--repo=`).
  - Reject a space-separated value starting with `'-'` as a missing value for `--from` and `--to` (e.g., `changelog --from --json`, `changelog --to --repo .`, `changelog --from -h`).
  - Reject any `--from` or `--to` value starting with `'-'` (including via `--from=-bad` / `--to=--all`) or containing NUL as an invalid Git ref so option injection into `git` subprocesses is impossible.
  - Reject extra positional arguments and unknown/unsupported flags (including `changelog --help` and `changelog -h`, preserving top-level-only help).
- **Repository & Range Resolution (`src/git/`):**
  - Clear `GIT_DIR`, `GIT_WORK_TREE`, and `GIT_INDEX_FILE` on every spawned `git` subprocess.
  - Validate the repository path exists, is a directory, and is a valid Git repository (same checks as `current`/`next`/`tag`).
  - **Unborn `HEAD` handling:**
    - If `HEAD` is unborn and **neither** `--from` nor `--to` is explicitly provided: succeed with an empty commit list, `"from": null`, and `"to": "HEAD"`.
    - If `HEAD` is invalid/corrupt: fail with `error: ...` on `stderr` and non-zero exit.
  - **Target (`--to`) resolution:**
    - Defaults to `"HEAD"` when omitted.
    - Resolve to a commit OID via `git -C <path> rev-parse --verify --quiet <to>^{commit}` (if unresolvable — including explicit `--to HEAD` on an unborn repo or a nonexistent ref — fail with a clear `error: ...` on `stderr` and exit non-zero).
  - **Base (`--from`) resolution:**
    - When `--from <ref>` is explicitly provided: resolve to a commit OID via `git -C <path> rev-parse --verify --quiet <from>^{commit}` (failing cleanly on invalid/unresolvable refs), record `"from"` as the user-supplied `<ref>` string, and traverse `<from_oid>..<to_oid>`.
    - When `--from` is omitted: discover the winning SemVer 2.0.0 tag reachable from `<to_oid>` via `git -C <path> tag --no-column --merged <to_oid>` using the exact same SemVer precedence and tie-breaking rules as `current`/`next`.
      - If a winning tag `<tag>` exists: record `"from"` as `<tag>` (the raw tag name, e.g. `"v1.2.3"`), and traverse `refs/tags/<tag>..<to_oid>`.
      - If no reachable SemVer tag exists: record `"from"` as `null` (`None`), and traverse `<to_oid>` (from the start of history up to `--to`).
- **Commit Reading (`src/git/`):**
  - Read commits in the resolved range using:
    `git -C <path> log --format=%H%x1f%B%x00 <rev_spec> --`
  - Decode bytes lossily (`String::from_utf8_lossy`) so arbitrary non-UTF-8 commit messages never crash or fail the command.
  - Handle `git log --format=...` framing accurately: `git log` writes a `\n` terminator after each `\x00` record, so split on `0x00`, strip the leading `\n` (and optional `\r`) on subsequent records, ignore the empty trailing segment after the final `\x00\n`, and split each record on the first `0x1f` into `(hash, message)`.
  - Preserve `git log` order (reverse chronological / newest-first) within each section for deterministic output across runs.
- **Classification & Grouping (`src/commits.rs` + `src/changelog.rs`):**
  - Reuse `src/commits.rs` Conventional Commits 1.0.0 parsing (same strict header, scope, `!`, and trailing `BREAKING CHANGE: ` / `BREAKING-CHANGE: ` footer rules as `next` and `tag`):
    - **Breaking Changes (`breaking`):** any valid Conventional Commit where `header.breaking` (`<type>!:` or `<type>(<scope>)!:`) is true **or** a valid `BREAKING CHANGE: ` / `BREAKING-CHANGE: ` footer is present.
    - **Features (`features`):** valid Conventional Commit with `type == "feat"` and **not** breaking.
    - **Bug Fixes (`fixes`):** valid Conventional Commit with `type == "fix"` and **not** breaking.
    - **Ignored:** non-bumping Conventional Commits (`chore`, `docs`, `refactor`, `perf`, `test`, `ci`, `build`, `style`, `revert`, etc. without breaking) and non-conventional commits (even if they contain a `BREAKING CHANGE:` footer, matching `src/commits.rs`).
  - Each commit appears in **at most one** section (a breaking `feat!:` or `fix:` with a `BREAKING CHANGE:` footer appears only in Breaking Changes, not duplicated in Features/Bug Fixes).
  - Entry fields:
    - `hash`: full 40-character commit SHA from `%H`.
    - `scope`: `Option<String>` — the parsed Conventional Commit scope when present, else `None` (`null` in JSON).
    - `description`: the Conventional Commit header description (trimmed of trailing whitespace), used consistently for both `!:` and footer-triggered breaking commits.
- **Markdown Output (default without `--json`):**
  - Emit only non-empty sections in fixed order:
    1. `## Breaking Changes`
    2. `## Features`
    3. `## Bug Fixes`
  - No top-level `# Changelog` heading.
  - Separate consecutive non-empty sections by a single blank line (`\n\n`).
  - Format each bullet entry as:
    - Scoped: `- **<scope>:** <description> (<short-hash>)`
    - Unscoped: `- <description> (<short-hash>)`
    - Where `<short-hash>` is the first 7 characters of `hash`.
  - Terminate non-empty Markdown output with a single trailing `\n`.
  - When all three sections are empty (unborn `HEAD`, empty commit range, or only ignored commits), emit **0 bytes** to `stdout`, empty `stderr`, and exit `0`.
- **JSON Output (`changelog --json`):**
  - Emit a single compact `\n`-terminated JSON object:
    ```json
    {"from":"v1.2.0","to":"HEAD","breaking":[{"hash":"<40-char>","scope":"api","description":"drop legacy endpoint"}],"features":[{"hash":"<40-char>","scope":null,"description":"add json output"}],"fixes":[]}
    ```
  - `"from"`: string (explicit `--from` value or auto-discovered winning tag name) or `null` when untagged/unborn and `--from` omitted.
  - `"to"`: string (explicit `--to` value or `"HEAD"` when omitted).
  - `"breaking"`, `"features"`, `"fixes"`: JSON arrays (always present, `[]` when empty), each element an object `{"hash":"...","scope":<string|null>,"description":"..."}`.

### Help & Usage Text (`src/main.rs`)
- Update `USAGE` printed by `--help` / `-h` to document `changelog` and `--json` alongside `current`, `next`, `tag`, `parse`, and `bump`.
- Preserve `--version` / `-V` and all existing non-`--json` behaviors of `parse`, `bump`, `current`, `next`, and `tag`.

### Testing
- **Unit tests in `src/json.rs`:** JSON string escaping (quotes, backslashes, `\n`, `\r`, `\t`, `\b`, `\f`, `\u0000`–`\u001f`, Unicode passthrough) and compact serialization of all subcommand schemas.
- **Unit tests in `src/changelog.rs`:** grouping into Breaking Changes, Features, and Bug Fixes (including `!:` and `BREAKING CHANGE:` / `BREAKING-CHANGE:` footers without duplication in Features/Fixes), scoped and unscoped bullets with 7-char short hashes, empty-section omission, all-empty output (empty string), order preservation, non-conventional/non-bumping commit filtering, and JSON serialization with special characters in scopes/descriptions/refs.
- **Unit tests in `src/commits.rs` & `src/git/`:** `parse_commit` extraction of `scope` and `description`, `%H\x1f%B\x00` record parsing (including `git log`'s post-NUL `\n`, multi-line bodies, and invalid UTF-8 bytes), and range resolution (`--from`/`--to`, untagged, unborn `HEAD`, invalid refs).
- **CLI integration tests in `tests/changelog_cli.rs`:**
  - `--json` output for `parse` (plain, `v`-prefixed, pre-release, build metadata, both `parse <ver> --json` and `parse --json <ver>`), `bump` (major/minor/patch, with and without `--pre`/`--build`), `current` (unborn, untagged, tagged), `next` (no bump -> `bump: null`, patch/minor/major bumps, with `--pre`/`--build`), and `tag` (annotated, `--lightweight`, `--dry-run`, custom `--prefix` with quotes/backslashes, bare `--prefix ""`).
  - `changelog` Markdown output: all three sections, empty-section omission, scoped vs unscoped formatting with 7-char hash, breaking footer using header description without duplicating into Features/Fixes, untagged repo, unborn `HEAD` (0 bytes stdout), tagged `HEAD` with no new commits (0 bytes stdout), explicit `--from` / `--to` ranges (including `--to <older-ref>` discovering the winning tag reachable from `--to`), non-UTF-8 commit messages, and ambient `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` isolation.
  - `changelog --json` output: `from` (tag name, explicit ref, `null` when untagged/unborn), `to` (`"HEAD"` or explicit ref), full 40-char hashes, `scope` string vs `null`, JSON escaping of quotes/backslashes/control chars in commit descriptions and refs.
  - Error cases: empty `stdout` and `error: ...` on `stderr` with non-zero exit for invalid `--json=...`, duplicate `--json`, invalid SemVer with `--json`, `tag --json` on dirty tree / no bump / existing tag, `changelog` with invalid/non-existent `--from` or `--to`, leading-`-` `--from`/`--to`, missing/empty flag values, duplicate flags, extra positionals, `changelog --help` / `changelog -h`, `parse --help` / `parse -h`, non-Git repo.
  - Updated `--help` / `-h` output documenting `changelog` and `--json`.

## Non-Goals and Constraints
- No external JSON, Markdown, or CLI crates in `Cargo.toml` (`[dependencies]` must remain strictly empty; Rust `std` only).
- No remote Git operations (`git push`), tag deletion/force-overwrite, or GPG/SSH signing.
- No custom changelog templates, config files, commit links/URLs, or automatic `CHANGELOG.md` file writing (output goes to `stdout` only).
- Keep `src/main.rs` as a thin CLI entrypoint and keep every source file under `src/` and every test file under `tests/` strictly under 500 lines.
- Always build and test with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`.
- Do not modify protected governance, script, or acceptance-test paths (`AGENTS.md`, `docs/work-orders/`, `docs/adrs/`, `scripts/`, `tests/acceptance/`, `.github/`, `docs/wiki/`, `.githooks/`, `.agents/`, `.devcontainer/`, `metrics/`, `.gitattributes`, `.gitmodules`) during `/factory-build`.

## Acceptance Criteria
- [x] Running `git-semver --help` and `git-semver -h` exits `0` with empty `stderr` and prints usage text to `stdout` documenting `changelog` (with `--repo`, `--from`, `--to`, `--json`) and `--json` across `current`, `next`, `tag`, `parse`, and `bump`.
- [x] Running `git-semver parse <version> --json` and `git-semver parse --json <version>` exits `0` with empty `stderr` and prints a single compact `\n`-terminated valid JSON object with `"version"` (canonical, no `v`), numeric `"major"`, `"minor"`, `"patch"`, `"prerelease"` (string without `-` or `null`), and `"build"` (string without `+` or `null`).
- [x] Running `git-semver bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] --json` (flags in any order) exits `0` with empty `stderr` and prints a single compact `\n`-terminated valid JSON object with `"version"`, `"bump"` (`"major"`, `"minor"`, or `"patch"`), `"prerelease"` (string or `null`), and `"build"` (string or `null`).
- [x] Running `git-semver current [--repo <path>] --json` exits `0` with empty `stderr` and prints a single compact `\n`-terminated valid JSON object `{"version":"<ver>"}` (emitting `"0.0.0"` on untagged or unborn-`HEAD` repositories).
- [x] Running `git-semver next [--repo <path>] [--pre <id>] [--build <meta>] --json` exits `0` with empty `stderr` and prints a single compact `\n`-terminated valid JSON object with `"current"`, `"next"`, and `"bump"` (`"major"`, `"minor"`, `"patch"`, or `null` when no bump applies, in which case `"next"` equals `"current"`).
- [x] Running `git-semver tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] --json` preserves all WO-005 pre-flight checks, tag creation, and `--dry-run` zero-mutation semantics, exits `0` with empty `stderr`, and prints a single compact `\n`-terminated valid JSON object with `"tag"`, `"version"` (canonical without prefix), `"dry_run"` (boolean), and `"kind"` (`"annotated"` or `"lightweight"`), properly JSON-escaping special characters in `"tag"` when present.
- [x] Running `git-semver changelog [--repo <path>] [--from <ref>] [--to <ref>]` against a Git repository (including from CWD without `--repo` and with ambient `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` pointing elsewhere) exits `0` with empty `stderr` and prints deterministic Markdown to `stdout`:
  - Emits only non-empty sections in fixed order (`## Breaking Changes`, `## Features`, `## Bug Fixes`) separated by a single blank line, with no top `# Changelog` heading.
  - Formats each entry as `- **<scope>:** <description> (<7-char-hash>)` when scoped and `- <description> (<7-char-hash>)` when unscoped, using the commit header description for both `!:` and `BREAKING CHANGE:` / `BREAKING-CHANGE:` footer breaking commits, placing each breaking commit only in `## Breaking Changes`, and ignoring non-bumping/non-conventional commits.
  - Emits `0` bytes on `stdout` (exit `0`, empty `stderr`) when no changelog entries match (including unborn `HEAD` with default refs, an empty commit range, or only ignored commits).
  - Defaults `--to` to `HEAD` and defaults `--from` to the winning SemVer tag reachable from `--to` (or start of history when untagged), and respects explicit `--from <ref>` / `--to <ref>` ranges (including non-UTF-8 commit messages decoded lossily).
- [x] Running `git-semver changelog [--repo <path>] [--from <ref>] [--to <ref>] --json` exits `0` with empty `stderr` and prints a single compact `\n`-terminated valid JSON object containing `"from"` (explicit `--from`, auto-discovered winning tag name, or `null` when untagged/unborn), `"to"` (explicit `--to` or `"HEAD"`), and `"breaking"`, `"features"`, `"fixes"` arrays whose entries contain full 40-char `"hash"`, `"scope"` (string or `null`), and properly JSON-escaped `"description"` (including quotes, backslashes, and control characters).
- [x] On all error conditions — including `--json=...`, duplicate `--json` or other duplicate flags, invalid SemVer/identifiers with `--json`, `tag --json` pre-flight failures (dirty tree, no bump, unborn `HEAD`, existing tag, invalid tag name), `changelog` with non-existent/invalid `--from` or `--to`, explicit `--from`/`--to` starting with `-` (both space-separated and `=` forms), missing/empty `--repo`/`--from`/`--to` values, extra positional arguments, unknown flags (`changelog --help`, `changelog -h`, `parse --help`, `parse -h`), and invalid/non-Git repo paths — `git-semver` prints **nothing** (`0` bytes) to `stdout`, prints `error: ...` to `stderr`, and exits non-zero (never emitting JSON error objects).
- [x] Existing non-`--json` behavior of `parse`, `bump`, `current`, `next`, `tag`, `--help` / `-h`, and `--version` / `-V` continues to work without regression.
- [x] `Cargo.toml` keeps `[dependencies]` empty, every source file under `src/` and test file under `tests/` is strictly under 500 lines, and `./scripts/verify.sh` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) exits `0`.

## Verification
- **`./scripts/verify.sh`:** PASS (6s) (commit `fcf623d`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
