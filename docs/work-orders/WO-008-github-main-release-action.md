# WO-008: Unified Self-Hosting Release Pipeline & GitHub Actions Main-Branch Release Workflow

- **Status:** Done
- **Branch:** `feat/wo-008-github-main-release-action`

## Goal
Unify local and GitHub Actions release automation for `git-semver` (building on WO-001 through WO-007 and ADR-001) around a single self-hosting release pipeline (`tools/release.sh` invoked by `workflows/release.yml`) triggered on merges/pushes to `main` (plus `workflow_dispatch`), with local guardrails in `tools/release.sh` that prevent accidental local Git tag creation from colliding with CI releases.

## Architectural References
- Accepted ADR: `docs/adrs/ADR-001-zero-dependency-modular-rust-cli.md` (zero external crate dependencies, Rust `std` only, modular layout, files strictly under 500 lines)
- Prerequisite Work Orders: `docs/work-orders/WO-001-semver-core-cli.md` through `docs/work-orders/WO-007-release-automation.md`
- Factory Boundary Note: Because `.github/` is a protected path during `/factory-build` (per `AGENTS.md`), the workflow YAML is authored at `workflows/release.yml` (unprotected), verified by `tests/github_workflow.rs`, and copied/moved to `.github/workflows/release.yml` on `main` by the human operator after `ship-wo.sh`.
- Intentional Contract Evolution from WO-007: `tools/release.sh` now requires `--allow-local-tag` (or `CI=true`) for non-dry-run local executions to prevent accidental local tag collisions with CI releases. `/factory-build` updates `tests/release_script.rs` accordingly; `/factory-qa` should update existing non-dry-run invocations in `tests/acceptance/wo_007_release_automation.sh` to pass `--allow-local-tag` (or `CI=true`) alongside adding `tests/acceptance/wo_008_*.sh`.

## Affected Boundaries
- `tools/release.sh` (updated executable `0755` bash script, strictly `< 500` lines; currently `474` lines): add `--allow-local-tag` flag, help text, duplicate-flag validation, and the local guardrail requiring `--allow-local-tag` whenever `CI != "true"` and `--dry-run` is not passed.
- `workflows/release.yml` (new file, strictly `< 500` lines): self-hosting GitHub Actions release workflow triggered on `push` to `main` and `workflow_dispatch`, delegating verification, changelog generation, staging, and local tag creation to `tools/release.sh`.
- `tests/release_script.rs` (updated Rust integration test file, strictly `< 500` lines; currently `493` lines): strip ambient `CI` in `run_release()` by default so tests behave deterministically both locally and inside GitHub Actions (`CI=true`), update non-dry-run tests to exercise `--allow-local-tag` / `CI=true`, and add coverage for the local guardrail (compact helpers as needed to stay strictly `< 500` lines).
- `tests/github_workflow.rs` (new Rust integration test file, strictly `< 500` lines, Rust `std` only): deterministic verification suite validating `workflows/release.yml` structure, triggers, permissions, concurrency, shell-injection hygiene, `tools/release.sh` delegation, `bump == null` skip logic, `dry_run` handling, 6-target multi-OS matrix, `SHA256SUMS` scoping/verification, `gh release` publishing, and `docs/RELEASE.md` activation instructions.
- `docs/RELEASE.md` (updated documentation file, strictly `< 500` lines): documents the unified `tools/release.sh` + `workflows/release.yml` pipeline, local `--allow-local-tag` / `--dry-run` guardrails, the 8-target local matrix & checksum verification, the `develop` -> `main` merge trigger, `bump == null` skipping, `workflow_dispatch` inputs, post-`ship-wo.sh` move to `.github/workflows/release.yml` on `main`, and `pull-outbox.sh` / `git push` interaction.

## Non-Goals and Constraints
- **Zero external crate dependencies:** Keep `[dependencies]` in `Cargo.toml` strictly empty; `tests/github_workflow.rs` and `tests/release_script.rs` must use Rust `std` only.
- **File size limit:** Keep every added or modified file (`tools/release.sh`, `workflows/release.yml`, `tests/release_script.rs`, `tests/github_workflow.rs`, `docs/RELEASE.md`) strictly under `500` lines.
- **Protected & untouched paths:** Do NOT modify `AGENTS.md`, `scripts/`, `.github/`, `docs/work-orders/`, `docs/adrs/`, `tests/acceptance/`, `src/`, `Cargo.toml`, `Cargo.lock`, `docs/wiki/`, `.devcontainer/`, `.gitattributes`, or `metrics/`.
- **No duplicate release logic:** `workflows/release.yml` must invoke `tools/release.sh` for verification (`fmt`/`clippy`/`test`), `RELEASE_NOTES.md` generation, staging, and local tag creation rather than re-implementing that orchestration inline.
- **No live GitHub API calls during tests:** Automated tests validate workflow configuration and local/CI script behavior deterministically without network access or GitHub credentials.
- **No tag-push trigger loop:** The workflow triggers on `push` to branch `main` and `workflow_dispatch` only; pushing `refs/tags/<tag>` does not re-trigger the workflow.

## Design Specification

### 1. Local Guardrail in `tools/release.sh` (`< 500` lines)
- **New CLI Flag:** `--allow-local-tag`
  - Documented in `-h` / `--help` usage output (alongside existing `--repo`, `--out-dir`, `--pre`, `--build`, `--prefix`, `--lightweight`, `--allow-dirty`, `--dry-run`, `--targets`).
  - Reject duplicate `--allow-local-tag` flags with `error: duplicate '--allow-local-tag' flag` and non-zero exit (matching existing boolean flags).
  - Accepted in any flag order and permitted alongside `--dry-run` (no-op in dry-run mode).
- **Guardrail Enforcement:**
  - Evaluated after CLI argument parsing and before verification, building, staging, or tagging.
  - When `$DRY_RUN` is `false`, `$ALLOW_LOCAL_TAG` is `false`, and `"${CI:-}" != "true"`:
    - Fail immediately with non-zero exit and a clear diagnostic on `stderr` starting with `error:`, explaining that releases are published via merges to `main` in GitHub Actions and instructing the operator to pass `--dry-run` to preview or `--allow-local-tag` to explicitly create a local tag.
    - Leave zero Git tags, zero `dist/` artifacts, and zero `cargo` invocations.
  - When `--dry-run` is passed locally (with `CI` unset or `!= "true"` and without `--allow-local-tag`):
    - Runs the existing fast read-only preview (`next --json`, `tag --dry-run --json`, target plan, `changelog` preview) and exits `0` with zero tags and zero `dist/` artifacts.
  - When `CI=true` (GitHub Actions) or `--allow-local-tag` is passed:
    - Runs the full release pipeline: pre-flight validation, `RELEASE_NOTES.md` generation, Cargo verification (`fmt`, `clippy`, `test`), isolated staging & `SHA256SUMS`, local tag creation via `git-semver tag`, and atomic move into `<out-dir>/<tag>/`.

### 2. GitHub Actions Workflow (`workflows/release.yml`, `< 500` lines)
- **Top-level Metadata:**
  - `name: Release`
  - `on:`
    - `push:` with `branches: [main]` (merging feature branches or `develop` into `main` triggers the workflow).
    - `workflow_dispatch:` with optional `inputs`:
      - `pre` (`type: string`, `required: false`, `default: ''`)
      - `build` (`type: string`, `required: false`, `default: ''`)
      - `prefix` (`type: string`, `required: false`, `default: 'v'`)
      - `dry_run` (`type: boolean`, `required: false`, `default: false`)
  - `permissions:` scoped minimally to `contents: write`.
  - `concurrency:` `group: release-main` and `cancel-in-progress: false`.
  - **Shell-Injection Hygiene:** All dynamic/input values (`inputs.pre`, `inputs.build`, `inputs.prefix`, `inputs.dry_run`, `needs.plan-and-tag.outputs.*`, `matrix.*`) are passed into `run:` scripts via `env:` variables and properly quoted—never interpolated directly via `${{ inputs.* }}` inside `run:` blocks.

- **Job 1 — `plan-and-tag` (`runs-on: ubuntu-latest`):**
  - **Outputs:** `should_release`, `tag`, `version`, `prerelease`.
  - **Steps:**
    1. `actions/checkout@v4` with `fetch-depth: 0` and `fetch-tags: true`.
    2. `dtolnay/rust-toolchain@stable` with `components: rustfmt, clippy`.
    3. Build release `git-semver` with per-UID `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`:
       - `cargo build --release --locked`
    4. Plan, verify, stage, and optionally tag & push (`id: plan`, `shell: bash`, passing `EVENT_NAME`, `INPUT_PRE`, `INPUT_BUILD`, `INPUT_PREFIX`, `INPUT_DRY_RUN` via `env:`):
       - Export `CARGO_TARGET_DIR="/tmp/cargo-target-$(id -u)"`, `GIT_SEMVER_BIN="${CARGO_TARGET_DIR}/release/git-semver"`, and `CI="true"`.
       - Build argument arrays for `next` (`--json`, plus `--pre "$INPUT_PRE"` when non-empty and `--build "$INPUT_BUILD"` when non-empty) and `tools/release.sh` (forwarding `--pre "$INPUT_PRE"` when non-empty, `--build "$INPUT_BUILD"` when non-empty, and on `workflow_dispatch` forwarding `--prefix="$INPUT_PREFIX"` so default `v` or explicit empty `""` works cleanly).
       - Run `"${GIT_SEMVER_BIN}" next "${NEXT_ARGS[@]}"` and parse `.bump` via `jq`.
       - **When `bump == null`:** write `should_release=false`, `tag=`, `version=`, `prerelease=false` to `$GITHUB_OUTPUT`, append a skip notice to `$GITHUB_STEP_SUMMARY`, and exit `0` cleanly without tagging, building matrix artifacts, or publishing a release.
       - **When `bump != null`:**
         - Configure local Git identity (`github-actions[bot]` / `41898282+github-actions[bot]@users.noreply.github.com`).
         - Run `tools/release.sh --dry-run "${RELEASE_ARGS[@]}"` (`CI=true`) to validate tag/repo pre-flight checks and inspect the planned `tag` and `version` (parsing `Tag:` and `Version:` deterministically, or cross-checking `tag`/`version`, and confirming `prerelease` is `'true'` if `version` contains `-` else `'false'`).
         - When `dry_run` is not `'true'` (i.e., `push` to `main`, or `workflow_dispatch` with `dry_run: false`):
           - Run `tools/release.sh "${RELEASE_ARGS[@]}"` (`CI=true`) to execute `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, stage `dist/<tag>/RELEASE_NOTES.md` and host archive, and create the local tag via `git-semver tag`.
           - Push the created tag: `git push origin "refs/tags/${TAG}"`.
         - Write `should_release=true`, `tag=${TAG}`, `version=${VERSION}`, `prerelease=${PRERELEASE}` to `$GITHUB_OUTPUT` and append a release summary to `$GITHUB_STEP_SUMMARY`.
    5. Upload `dist/<tag>/RELEASE_NOTES.md` as artifact `release-notes` via `actions/upload-artifact@v4` (gated on `if: steps.plan.outputs.should_release == 'true' && inputs.dry_run != true`, `name: release-notes`, `path: dist/${{ steps.plan.outputs.tag }}/RELEASE_NOTES.md`).

- **Job 2 — `build-matrix`:**
  - `needs: plan-and-tag`
  - `if: ${{ needs.plan-and-tag.outputs.should_release == 'true' && inputs.dry_run != true }}`
  - `strategy: fail-fast: false`
  - **6-Target Matrix:**
    | Target Triple | Runner (`os`) | Archive Extension | Extra Setup |
    | --- | --- | --- | --- |
    | `x86_64-unknown-linux-gnu` | `ubuntu-latest` | `tar.gz` | None |
    | `x86_64-unknown-linux-musl` | `ubuntu-latest` | `tar.gz` | `apt: musl-tools` |
    | `aarch64-unknown-linux-gnu` | `ubuntu-24.04-arm` | `tar.gz` | Native ARM64 runner |
    | `x86_64-apple-darwin` | `macos-latest` | `tar.gz` | Cross-compiled via Rust target on `macos-latest` |
    | `aarch64-apple-darwin` | `macos-latest` | `tar.gz` | Native ARM64 macOS runner |
    | `x86_64-pc-windows-msvc` | `windows-latest` | `zip` | Native Windows MSVC runner |
  - **Steps:**
    1. `actions/checkout@v4` with `ref: ${{ github.sha }}`.
    2. `dtolnay/rust-toolchain@stable` with `targets: ${{ matrix.target }}`.
    3. Install `musl-tools` on Linux when `matrix.apt != ''`.
    4. Download `release-notes` artifact (`actions/download-artifact@v4`).
    5. Run `cargo build --release --locked --target "${TARGET}"`, stage `git-semver-${TAG}-${TARGET}/` containing `git-semver` (or `git-semver.exe`) + `RELEASE_NOTES.md`, and archive as `git-semver-${TAG}-${TARGET}.tar.gz` (Unix via `tar -czf`) or `git-semver-${TAG}-${TARGET}.zip` (Windows via PowerShell `Compress-Archive`).
    6. Upload each archive as artifact `dist-${{ matrix.target }}` via `actions/upload-artifact@v4`.

- **Job 3 — `publish-release` (`runs-on: ubuntu-latest`):**
  - `needs: [plan-and-tag, build-matrix]`
  - `if: ${{ needs.plan-and-tag.outputs.should_release == 'true' && inputs.dry_run != true }}`
  - **Steps:**
    1. Download all `dist-*` archive artifacts (`actions/download-artifact@v4`, `pattern: dist-*`, `merge-multiple: true`) into an assets directory (e.g., `${RUNNER_TEMP}/release-assets`).
    2. Download `release-notes` artifact into a separate directory (e.g., `${RUNNER_TEMP}/release-notes`).
    3. Generate an `LC_ALL=C`-sorted `SHA256SUMS` file inside the assets directory covering **only the release archives** (`git-semver-*.tar.gz` and `git-semver-*.zip`), and verify with `sha256sum -c SHA256SUMS`.
    4. Create or update the GitHub Release via `gh release` (`GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}`, `GH_REPO: ${{ github.repository }}`):
       - Check `gh release view "${TAG}"`:
         - If present: `gh release edit "${TAG}" --title "${TAG}" --notes-file "${NOTES_FILE}"` (with `--prerelease` or `--prerelease=false`) and `gh release upload "${TAG}" "${ASSETS_DIR}"/* --clobber`.
         - If absent: `gh release create "${TAG}" "${ASSETS_DIR}"/* --title "${TAG}" --notes-file "${NOTES_FILE}"` (adding `--prerelease` when `PRERELEASE == "true"`).

### 3. Tests (`tests/release_script.rs` & `tests/github_workflow.rs`, each `< 500` lines)
- **`tests/release_script.rs` (`< 500` lines, `std` only):**
  - `run_release()` removes ambient `CI` (`cmd.env_remove("CI")`) by default before applying explicit test `envs`, ensuring deterministic test results even when `cargo test` executes inside GitHub Actions (`CI=true`).
  - Covers `--allow-local-tag` in `--help`/`-h` and duplicate-flag rejection (`--allow-local-tag --allow-local-tag`).
  - Verifies local non-dry-run invocation without `--allow-local-tag` and without `CI=true` fails with `error:` and leaves zero tags, zero `dist/` artifacts, and zero `cargo` calls.
  - Verifies local `--dry-run` succeeds without `--allow-local-tag` and without `CI=true`.
  - Verifies non-dry-run release succeeds both with explicit `--allow-local-tag` (locally) and with `CI=true` (without `--allow-local-tag`), while preserving all existing WO-007 coverage (no-bump, dirty tree, rollback safety, sysroot fallback, `--pre`/`--build`/`--prefix ""`/`--lightweight`, Windows `.zip`, and real host Cargo e2e build).
- **`tests/github_workflow.rs` (`< 500` lines, `std` only):**
  - Verifies `workflows/release.yml` exists, is non-empty, strictly `< 500` lines, has no tab indentation, and defines top-level `name`, `on`, `permissions`, `concurrency`, and `jobs`.
  - Verifies triggers (`push.branches` containing `main`, no tag-push trigger, `workflow_dispatch` inputs `pre`, `build`, `prefix` default `v`, `dry_run` boolean default `false`), `permissions: contents: write`, `concurrency` (`group: release-main`, `cancel-in-progress: false`), and no direct `${{ inputs.* }}` interpolation inside `run:` scripts.
  - Verifies `plan-and-tag` (`ubuntu-latest`, `fetch-depth: 0`, `fetch-tags: true`, per-UID `CARGO_TARGET_DIR`, `cargo build --release --locked`, `git-semver next --json`, `bump == null` clean skip, `github-actions[bot]`, `CI=true` + `tools/release.sh --dry-run` and `tools/release.sh`, `git push origin "refs/tags/..."`, `dist/<tag>/RELEASE_NOTES.md` artifact upload, `should_release`/`tag`/`version`/`prerelease` outputs).
  - Verifies `build-matrix` (`needs: plan-and-tag`, gated on `should_release == 'true' && inputs.dry_run != true`, `github.sha`, all 6 targets & runners, `cargo build --release --locked --target`, `.tar.gz`/`.zip` packaging with `RELEASE_NOTES.md`, `dist-${{ matrix.target }}` upload).
  - Verifies `publish-release` (`ubuntu-latest`, `needs: [plan-and-tag, build-matrix]`, gated on `should_release == 'true' && inputs.dry_run != true`, `LC_ALL=C`-sorted `SHA256SUMS` over archives only, `sha256sum -c SHA256SUMS`, `GH_TOKEN`, `GH_REPO`, `--prerelease`, idempotent `gh release view`/`create`/`edit`/`upload --clobber`).
  - Verifies `docs/RELEASE.md` exists, is strictly `< 500` lines, and covers `tools/release.sh`, `--allow-local-tag`, `CI=true`, `workflows/release.yml`, `.github/workflows/release.yml`, `develop` -> `main`, `bump == null`, `ship-wo.sh`, and `pull-outbox.sh`.

### 4. Documentation (`docs/RELEASE.md`, `< 500` lines)
- Update `tools/release.sh` usage and options table to include `--allow-local-tag` and explain the `CI=true` vs local guardrail behavior.
- Preserve the 8-target local matrix and `SHA256SUMS` verification (`sha256sum -c` / `shasum -a 256 -c`) documentation.
- Replace the older tag-triggered inline YAML template with documentation for the unified `tools/release.sh` + `workflows/release.yml` pipeline:
  - How merges/pushes from feature branches or `develop` into `main` trigger `Release`.
  - Why `bump == null` skips tagging, matrix builds, and release publishing cleanly on non-releasing merges.
  - Manual `workflow_dispatch` usage (`pre`, `build`, `prefix`, `dry_run`).
  - Exact post-`ship-wo.sh` steps on `main` to copy/move `workflows/release.yml` to `.github/workflows/release.yml`.
  - How `run-wo.sh`, `ship-wo.sh`, `pull-outbox.sh`, and `git push origin main` interact with CI releases.

## Acceptance Criteria
- [x] Running `tools/release.sh` locally (without `CI=true`, without `--dry-run`, and without `--allow-local-tag`) against a bumping temporary Git repository exits non-zero with an `error:` message on `stderr` explaining the CI release model and `--dry-run` / `--allow-local-tag` options, and leaves zero Git tags, zero `dist/` artifacts, and zero `cargo` invocations.
- [x] Running `tools/release.sh --dry-run` locally (without `CI=true` and without `--allow-local-tag`) succeeds (`0`), prints the release plan, target matrix, and changelog preview, and creates zero Git tags and zero `dist/` artifacts; running `tools/release.sh` with `--allow-local-tag` (locally) or with `CI=true` (without `--allow-local-tag`) runs verification, stages `dist/<tag>/` (`RELEASE_NOTES.md`, archive(s), verified `SHA256SUMS`), and creates the local Git tag.
- [x] `tools/release.sh --help` / `-h` documents `--allow-local-tag`, duplicate `--allow-local-tag` is rejected with `error:`, and `tools/release.sh` passes `bash -n` and remains strictly under 500 lines.
- [x] `workflows/release.yml` exists, is valid YAML, is strictly under 500 lines, declares `push` on branch `main`, `workflow_dispatch` with optional `pre`, `build`, `prefix` (default `'v'`), and `dry_run` (boolean, default `false`), sets `permissions: contents: write`, sets `concurrency` (`group: release-main`, `cancel-in-progress: false`), and avoids direct `${{ inputs.* }}` shell interpolation inside `run:` scripts.
- [x] In `workflows/release.yml`, `plan-and-tag` runs on `ubuntu-latest`, checks out `fetch-depth: 0` and `fetch-tags: true`, builds `git-semver` with `cargo build --release --locked` and per-UID `CARGO_TARGET_DIR` (`/tmp/cargo-target-$(id -u)`), checks `git-semver next --json` (exiting `0` with `should_release=false` when `bump == null`), configures `github-actions[bot]` Git identity, invokes `tools/release.sh --dry-run` and (when `dry_run != true`) `tools/release.sh` with `CI=true`, pushes `refs/tags/<tag>`, uploads `dist/<tag>/RELEASE_NOTES.md` as `release-notes`, and outputs `should_release`, `tag`, `version`, and `prerelease`.
- [x] In `workflows/release.yml`, `build-matrix` runs only when `should_release == 'true' && inputs.dry_run != true`, checks out `github.sha`, downloads `release-notes`, builds `cargo build --release --locked --target` across all 6 targets (`x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`) on `ubuntu-latest`, `ubuntu-24.04-arm`, `macos-latest`, and `windows-latest`, packages binary + `RELEASE_NOTES.md` into `git-semver-<tag>-<target>.tar.gz` (Unix) or `.zip` (Windows), and uploads `dist-${{ matrix.target }}`.
- [x] In `workflows/release.yml`, `publish-release` runs on `ubuntu-latest` only when `should_release == 'true' && inputs.dry_run != true`, downloads all matrix archives and `release-notes`, creates an `LC_ALL=C`-sorted `SHA256SUMS` covering only the release archives, verifies `sha256sum -c SHA256SUMS`, and idempotently creates or updates the GitHub Release via `gh release` (`GH_TOKEN`, `GH_REPO`, `--notes-file`, automatic `--prerelease` for `-` versions, and `--clobber` uploads).
- [x] `tests/release_script.rs` and `tests/github_workflow.rs` are each strictly under 500 lines, use zero external crate dependencies, and pass deterministically both with `CI` unset and with `CI=true` under `cargo test` and `./scripts/verify.sh`.
- [x] `docs/RELEASE.md` is strictly under 500 lines and documents the unified `tools/release.sh` + `workflows/release.yml` pipeline, local `--allow-local-tag` / `--dry-run` guardrails, the 8-target local matrix and checksum verification, `develop` -> `main` merge triggers, `bump == null` skipping, post-`ship-wo.sh` activation into `.github/workflows/release.yml`, and `pull-outbox.sh` / `git push` interaction.
- [x] `./scripts/verify.sh` exits `0` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`), `Cargo.toml` `[dependencies]` remains empty, and no protected or out-of-scope files (`AGENTS.md`, `scripts/`, `.github/`, `docs/work-orders/`, `docs/adrs/`, `tests/acceptance/`, `src/`, `Cargo.toml`, `Cargo.lock`, `docs/wiki/`, `.devcontainer/`, `.gitattributes`, `metrics/`) are modified during `/factory-build`.

## Verification
- **`./scripts/verify.sh`:** PASS (8s) (commit `096f151`)
- **`/factory-qa` Verdict:** PASS (model: `gemini-4-hydrogen-high`)
- **`/factory-review` Verdict:** APPROVE (model: `claude-sonnet-5-5-medium`)
