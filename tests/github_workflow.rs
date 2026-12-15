use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn read_checked(rel: &str) -> String {
    let path = repo_path(rel);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    assert!(!text.trim().is_empty(), "{rel} must not be empty");
    let lines = text.lines().count();
    assert!(lines < 500, "{rel} has {lines} lines (must be < 500)");
    text
}

fn top_level_section<'a>(yaml: &'a str, key: &str) -> &'a str {
    let prefix = format!("{key}:");
    let mut start = None;
    let mut offset = 0usize;
    for line in yaml.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if !trimmed.is_empty() && !trimmed.starts_with(' ') && !trimmed.starts_with('#') {
            if let Some(s) = start {
                return &yaml[s..offset];
            }
            if trimmed == prefix || trimmed.starts_with(&format!("{prefix} ")) {
                start = Some(offset);
            }
        }
        offset += line.len();
    }
    let s = start.unwrap_or_else(|| panic!("missing top-level YAML key '{key}:'"));
    &yaml[s..]
}

fn job_section<'a>(jobs_yaml: &'a str, job: &str) -> &'a str {
    let prefix = format!("  {job}:");
    let mut start = None;
    let mut offset = 0usize;
    for line in jobs_yaml.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.starts_with("  ") && !trimmed.starts_with("   ") && !trimmed.trim().is_empty() {
            if let Some(s) = start {
                return &jobs_yaml[s..offset];
            }
            if trimmed == prefix || trimmed.starts_with(&format!("{prefix} ")) {
                start = Some(offset);
            }
        }
        offset += line.len();
    }
    let s = start.unwrap_or_else(|| panic!("missing job '{job}:'"));
    &jobs_yaml[s..]
}

fn extract_run_blocks(yaml: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = yaml.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let indent = line.len() - line.trim_start_matches(' ').len();
        let trimmed = line.trim_start();
        let after_key = trimmed
            .strip_prefix("run:")
            .or_else(|| trimmed.strip_prefix("- run:"));
        if let Some(rest) = after_key {
            let rest = rest.trim();
            if rest.starts_with('|') || rest.starts_with('>') {
                let mut block = String::new();
                i += 1;
                while i < lines.len() {
                    let cur = lines[i];
                    if cur.trim().is_empty() {
                        block.push('\n');
                        i += 1;
                        continue;
                    }
                    let cur_indent = cur.len() - cur.trim_start_matches(' ').len();
                    if cur_indent <= indent {
                        break;
                    }
                    block.push_str(cur);
                    block.push('\n');
                    i += 1;
                }
                blocks.push(block);
                continue;
            } else if !rest.is_empty() {
                blocks.push(rest.to_owned());
            }
        }
        i += 1;
    }
    blocks
}

fn assert_contains_all(haystack: &str, needles: &[&str], ctx: &str) {
    for needle in needles {
        assert!(
            haystack.contains(needle),
            "{ctx}: expected to find '{needle}'"
        );
    }
}

fn workflow_rel_path() -> &'static str {
    if repo_path(".github/workflows/release.yml").is_file() {
        ".github/workflows/release.yml"
    } else {
        "workflows/release.yml"
    }
}

#[test]
fn workflow_metadata_triggers_and_shell_hygiene() {
    let wf_rel = workflow_rel_path();
    let yml = read_checked(wf_rel);
    assert!(!yml.contains('\t'), "{wf_rel} contains tabs");

    let script_path = repo_path("tools/release.sh");
    let release_sh = read_checked("tools/release.sh");
    assert!(
        !release_sh.contains("| awk '/^host:[[:space:]]+/ { print $2; exit }'"),
        "tools/release.sh must not close rustc -vV pipe early under pipefail"
    );
    let bash_check = Command::new("bash")
        .arg("-n")
        .arg(&script_path)
        .output()
        .unwrap();
    assert!(
        bash_check.status.success(),
        "bash -n tools/release.sh failed: {}",
        String::from_utf8_lossy(&bash_check.stderr)
    );

    let top_keys: Vec<&str> = yml
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with(' ') && !l.starts_with('#'))
        .collect();
    for required in [
        "name: Release",
        "on:",
        "permissions:",
        "concurrency:",
        "jobs:",
    ] {
        assert_eq!(
            top_keys.iter().filter(|&&k| k == required).count(),
            1,
            "expected unique top-level key '{required}'"
        );
    }

    let on_sec = top_level_section(&yml, "on");
    assert_contains_all(
        on_sec,
        &[
            "push:",
            "branches:",
            "- main",
            "workflow_dispatch:",
            "pre:",
            "build:",
            "prefix:",
            "default: 'v'",
            "dry_run:",
            "type: boolean",
            "default: false",
        ],
        "on section",
    );
    assert!(
        !on_sec.contains("tags:"),
        "on section must not trigger on tag pushes"
    );

    let perms = top_level_section(&yml, "permissions");
    assert!(perms.contains("contents: write"));
    assert!(!perms.contains("write-all"));

    let conc = top_level_section(&yml, "concurrency");
    assert_contains_all(
        conc,
        &["group: release-main", "cancel-in-progress: false"],
        "concurrency",
    );

    let run_blocks = extract_run_blocks(&yml);
    assert!(!run_blocks.is_empty(), "expected run blocks in workflow");
    for block in &run_blocks {
        assert!(
            !block.contains("${{"),
            "unsafe expression interpolation inside run block:\n{block}"
        );
        assert!(
            !block.contains("| head -n 1") && !block.contains("; exit }'"),
            "early-closing pipe under pipefail risks SIGPIPE (exit 141):\n{block}"
        );
    }
}

#[test]
fn workflow_jobs_cover_plan_matrix_and_publish_contract() {
    let yml = read_checked(workflow_rel_path());
    let jobs = top_level_section(&yml, "jobs");

    let plan = job_section(jobs, "plan-and-tag");
    assert_contains_all(
        plan,
        &[
            "runs-on: ubuntu-latest",
            "should_release:",
            "tag:",
            "version:",
            "prerelease:",
            "actions/checkout@v4",
            "fetch-depth: 0",
            "fetch-tags: true",
            "dtolnay/rust-toolchain@stable",
            "components: rustfmt, clippy",
            "CARGO_TARGET_DIR=\"/tmp/cargo-target-$(id -u)\"",
            "cargo build --release --locked",
            "export CI=\"true\"",
            "next \"${NEXT_ARGS[@]}\"",
            "jq -r '.bump // \"null\"'",
            "should_release=false",
            "github-actions[bot]",
            "41898282+github-actions[bot]@users.noreply.github.com",
            "tools/release.sh --dry-run",
            "tools/release.sh \"${RELEASE_ARGS[@]}\"",
            "git push origin \"refs/tags/${TAG}\"",
            "actions/upload-artifact@v4",
            "name: release-notes",
            "dist/${{ steps.plan.outputs.tag }}/RELEASE_NOTES.md",
            "steps.plan.outputs.should_release == 'true' && inputs.dry_run != true",
        ],
        "plan-and-tag",
    );

    let matrix = job_section(jobs, "build-matrix");
    assert_contains_all(
        matrix,
        &[
            "needs: plan-and-tag",
            "needs.plan-and-tag.outputs.should_release == 'true' && inputs.dry_run != true",
            "fail-fast: false",
            "x86_64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
            "aarch64-unknown-linux-gnu",
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc",
            "ubuntu-latest",
            "ubuntu-24.04-arm",
            "macos-latest",
            "windows-latest",
            "musl-tools",
            "tar.gz",
            "zip",
            "ref: ${{ github.sha }}",
            "targets: ${{ matrix.target }}",
            "actions/download-artifact@v4",
            "cargo build --release --locked --target \"${TARGET}\"",
            "RELEASE_NOTES.md",
            "tar -czf",
            "Compress-Archive",
            "dist-${{ matrix.target }}",
        ],
        "build-matrix",
    );

    let publish = job_section(jobs, "publish-release");
    assert_contains_all(
        publish,
        &[
            "runs-on: ubuntu-latest",
            "needs: [plan-and-tag, build-matrix]",
            "needs.plan-and-tag.outputs.should_release == 'true' && inputs.dry_run != true",
            "pattern: dist-*",
            "merge-multiple: true",
            "name: release-notes",
            "git-semver-*.tar.gz git-semver-*.zip",
            "LC_ALL=C sort",
            "sha256sum \"${archives[@]}\" > SHA256SUMS",
            "sha256sum -c SHA256SUMS",
            "GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}",
            "GH_REPO: ${{ github.repository }}",
            "gh release view \"${TAG}\"",
            "gh release edit \"${TAG}\"",
            "gh release upload \"${TAG}\"",
            "--clobber",
            "gh release create \"${TAG}\"",
            "--notes-file",
            "--prerelease",
        ],
        "publish-release",
    );
}

#[test]
fn release_docs_cover_unified_pipeline_and_activation() {
    let docs = read_checked("docs/RELEASE.md");
    assert_contains_all(
        &docs,
        &[
            "tools/release.sh",
            "--allow-local-tag",
            "--dry-run",
            "CI=true",
            "workflows/release.yml",
            ".github/workflows/release.yml",
            "develop",
            "main",
            "bump == null",
            "workflow_dispatch",
            "ship-wo.sh",
            "pull-outbox.sh",
            "git push",
            "SHA256SUMS",
            "x86_64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
            "aarch64-unknown-linux-gnu",
            "aarch64-unknown-linux-musl",
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-gnu",
            "x86_64-pc-windows-msvc",
        ],
        "docs/RELEASE.md",
    );
}
