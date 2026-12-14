use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "git-semver-wo006-cli-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("failed to create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .args(args)
        .output()
        .expect("failed to execute git-semver")
}

fn run_cli_in(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("failed to execute git-semver")
}

fn run_git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .expect("failed to execute git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn init_repo(label: &str) -> TempDir {
    let dir = TempDir::new(label);
    run_git(dir.path(), &["init", "--initial-branch=main"]);
    run_git(dir.path(), &["config", "user.name", "Tester"]);
    run_git(dir.path(), &["config", "user.email", "tester@example.com"]);
    run_git(dir.path(), &["config", "commit.gpgsign", "false"]);
    run_git(dir.path(), &["config", "tag.gpgsign", "false"]);
    dir
}

fn commit(repo: &Path, msg: &str) -> String {
    run_git(repo, &["commit", "--allow-empty", "-m", msg]);
    run_git(repo, &["rev-parse", "HEAD"])
}

fn assert_ok(out: Output, ctx: &str) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "expected success ({ctx}), code={:?}, stderr={stderr}",
        out.status.code()
    );
    assert!(stderr.is_empty(), "expected empty stderr ({ctx}): {stderr}");
    stdout
}

fn assert_err(out: Output, ctx: &str) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "expected failure ({ctx}), got stdout={stdout}"
    );
    assert!(
        stdout.is_empty(),
        "expected empty stdout ({ctx}), got {stdout}"
    );
    assert!(
        stderr.trim_start().starts_with("error:"),
        "expected 'error: ...' stderr ({ctx}), got {stderr}"
    );
}

fn assert_success(args: &[&str]) -> String {
    assert_ok(run_cli(args), &format!("{args:?}"))
}

fn assert_failure(args: &[&str]) {
    assert_err(run_cli(args), &format!("{args:?}"))
}

#[test]
fn help_documents_changelog_and_json_flag() {
    for flag in ["--help", "-h"] {
        let out = assert_success(&[flag]);
        for expected in [
            "current [--repo <path>] [--json]",
            "next [--repo <path>] [--pre <id>] [--build <meta>] [--json]",
            "tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] [--json]",
            "changelog [--repo <path>] [--from <ref>] [--to <ref>] [--json]",
            "parse <version> [--json]",
            "bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] [--json]",
        ] {
            assert!(out.contains(expected), "help missing {expected}: {out}");
        }
    }
}

#[test]
fn json_parse_and_bump_subcommands() {
    assert_eq!(
        assert_success(&["parse", "1.2.3", "--json"]),
        "{\"version\":\"1.2.3\",\"major\":1,\"minor\":2,\"patch\":3,\"prerelease\":null,\"build\":null}\n"
    );
    assert_eq!(
        assert_success(&["parse", "--json", "v1.2.3-alpha.1+build.42"]),
        "{\"version\":\"1.2.3-alpha.1+build.42\",\"major\":1,\"minor\":2,\"patch\":3,\"prerelease\":\"alpha.1\",\"build\":\"build.42\"}\n"
    );
    assert_eq!(
        assert_success(&["parse", "18446744073709551615.0.0", "--json"]),
        "{\"version\":\"18446744073709551615.0.0\",\"major\":18446744073709551615,\"minor\":0,\"patch\":0,\"prerelease\":null,\"build\":null}\n"
    );

    assert_eq!(
        assert_success(&["bump", "patch", "1.2.3", "--json"]),
        "{\"version\":\"1.2.4\",\"bump\":\"patch\",\"prerelease\":null,\"build\":null}\n"
    );
    assert_eq!(
        assert_success(&[
            "bump", "--json", "minor", "1.2.3", "--pre", "rc", "--build", "build.7"
        ]),
        "{\"version\":\"1.3.0-rc.1+build.7\",\"bump\":\"minor\",\"prerelease\":\"rc.1\",\"build\":\"build.7\"}\n"
    );
    assert_eq!(
        assert_success(&["bump", "major", "1.2.3", "--json"]),
        "{\"version\":\"2.0.0\",\"bump\":\"major\",\"prerelease\":null,\"build\":null}\n"
    );
}

#[test]
fn json_current_next_and_tag_subcommands() {
    let repo = init_repo("json-git");
    let r = repo.path().to_str().unwrap();

    // Unborn HEAD
    assert_eq!(
        assert_success(&["current", "--repo", r, "--json"]),
        "{\"version\":\"0.0.0\"}\n"
    );
    assert_eq!(
        assert_success(&["next", "--repo", r, "--pre", "rc", "--json"]),
        "{\"current\":\"0.0.0\",\"next\":\"0.0.0\",\"bump\":null}\n"
    );

    // Untagged with non-bumping commit
    commit(repo.path(), "chore: initial setup");
    assert_eq!(
        assert_success(&["current", "--json", "--repo", r]),
        "{\"version\":\"0.0.0\"}\n"
    );
    assert_eq!(
        assert_success(&["next", "--repo", r, "--build", "001", "--json"]),
        "{\"current\":\"0.0.0\",\"next\":\"0.0.0\",\"bump\":null}\n"
    );

    // Patch, minor, major bumps + tag dry-run/real/lightweight/custom prefix
    commit(repo.path(), "fix: bug");
    assert_eq!(
        assert_success(&["next", "--repo", r, "--json"]),
        "{\"current\":\"0.0.0\",\"next\":\"0.0.1\",\"bump\":\"patch\"}\n"
    );
    commit(repo.path(), "feat: feature");
    assert_eq!(
        assert_success(&["next", "--repo", r, "--pre", "rc", "--build", "42", "--json"]),
        "{\"current\":\"0.0.0\",\"next\":\"0.1.0-rc.1+42\",\"bump\":\"minor\"}\n"
    );
    assert_eq!(
        assert_success(&["tag", "--repo", r, "--dry-run", "--json"]),
        "{\"tag\":\"v0.1.0\",\"version\":\"0.1.0\",\"dry_run\":true,\"kind\":\"annotated\"}\n"
    );
    assert!(run_git(repo.path(), &["tag", "--list"]).is_empty());

    assert_eq!(
        assert_success(&["tag", "--repo", r, "--json"]),
        "{\"tag\":\"v0.1.0\",\"version\":\"0.1.0\",\"dry_run\":false,\"kind\":\"annotated\"}\n"
    );
    assert_eq!(
        assert_success(&["current", "--repo", r, "--json"]),
        "{\"version\":\"0.1.0\"}\n"
    );

    commit(repo.path(), "feat!: break");
    assert_eq!(
        assert_success(&["next", "--repo", r, "--json"]),
        "{\"current\":\"0.1.0\",\"next\":\"1.0.0\",\"bump\":\"major\"}\n"
    );
    assert_eq!(
        assert_success(&[
            "tag",
            "--repo",
            r,
            "--lightweight",
            "--prefix",
            "rel\"q-",
            "--json"
        ]),
        "{\"tag\":\"rel\\\"q-1.0.0\",\"version\":\"1.0.0\",\"dry_run\":false,\"kind\":\"lightweight\"}\n"
    );
    commit(repo.path(), "fix: bare tag");
    assert_eq!(
        assert_success(&["tag", "--repo", r, "--prefix", "", "--json"]),
        "{\"tag\":\"1.0.0\",\"version\":\"1.0.0\",\"dry_run\":false,\"kind\":\"annotated\"}\n"
    );
}

#[test]
fn changelog_markdown_and_json_cover_ranges_escaping_and_empty_outputs() {
    let repo = init_repo("changelog");
    let r = repo.path().to_str().unwrap();

    // Unborn HEAD: 0 bytes markdown, empty JSON arrays with from=null
    assert_eq!(assert_success(&["changelog", "--repo", r]), "");
    assert_eq!(
        assert_success(&["changelog", "--repo", r, "--json"]),
        "{\"from\":null,\"to\":\"HEAD\",\"breaking\":[],\"features\":[],\"fixes\":[]}\n"
    );

    // Untagged commits, including non-bumping and non-conventional commits
    let c1 = commit(repo.path(), "chore: init repo");
    let c2 = commit(repo.path(), "fix(core): initial fix");
    let c3 = commit(repo.path(), "feat: initial feature");
    let expected_untagged = format!(
        "## Features\n- initial feature ({})\n\n## Bug Fixes\n- **core:** initial fix ({})\n",
        &c3[..7],
        &c2[..7]
    );
    assert_eq!(
        assert_success(&["changelog", "--repo", r]),
        expected_untagged
    );

    // Tag v0.1.0 on c1 (for --to <older-ref> discovery later) and v1.0.0 on HEAD (c3)
    run_git(repo.path(), &["tag", "v0.1.0", &c1]);
    run_git(repo.path(), &["tag", "v1.0.0"]);
    assert_eq!(assert_success(&["changelog", "--repo", r]), "");
    assert_eq!(
        assert_success(&["changelog", "--repo", r, "--json"]),
        "{\"from\":\"v1.0.0\",\"to\":\"HEAD\",\"breaking\":[],\"features\":[],\"fixes\":[]}\n"
    );

    // Add commits across all three categories, footer-based breaking, ignored commits, and special chars
    commit(repo.path(), "docs: ignored docs commit");
    commit(
        repo.path(),
        "WIP\n\nBREAKING CHANGE: non-conventional ignored",
    );
    let c_fix = commit(repo.path(), "fix: handle\t\"quotes\" & \\slashes");
    let c_feat = commit(repo.path(), "feat(ui): render\x07panel");
    let c_break_footer = commit(
        repo.path(),
        "feat(api): redesign \"v2\" payload\n\nDetails.\n\nBREAKING CHANGE: removed v1",
    );
    let c_break_bang = commit(repo.path(), "refactor!: drop legacy engine");

    let expected_md = format!(
        "\
## Breaking Changes
- drop legacy engine ({})
- **api:** redesign \"v2\" payload ({})

## Features
- **ui:** render\x07panel ({})

## Bug Fixes
- handle\t\"quotes\" & \\slashes ({})
",
        &c_break_bang[..7],
        &c_break_footer[..7],
        &c_feat[..7],
        &c_fix[..7]
    );
    assert_eq!(assert_success(&["changelog", "--repo", r]), expected_md);

    // CWD without --repo and with polluted ambient Git env vars
    let polluted = Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .current_dir(repo.path())
        .env("GIT_DIR", "/nonexistent/git-dir")
        .env("GIT_WORK_TREE", "/nonexistent/work-tree")
        .env("GIT_INDEX_FILE", "/nonexistent/index")
        .arg("changelog")
        .output()
        .expect("failed to execute git-semver");
    assert_eq!(assert_ok(polluted, "cwd polluted"), expected_md);

    let expected_json = format!(
        "{{\"from\":\"v1.0.0\",\"to\":\"HEAD\",\"breaking\":[{{\"hash\":\"{c_break_bang}\",\"scope\":null,\"description\":\"drop legacy engine\"}},{{\"hash\":\"{c_break_footer}\",\"scope\":\"api\",\"description\":\"redesign \\\"v2\\\" payload\"}}],\"features\":[{{\"hash\":\"{c_feat}\",\"scope\":\"ui\",\"description\":\"render\\u0007panel\"}}],\"fixes\":[{{\"hash\":\"{c_fix}\",\"scope\":null,\"description\":\"handle\\t\\\"quotes\\\" & \\\\slashes\"}}]}}\n"
    );
    assert_eq!(
        assert_success(&["changelog", "--repo", r, "--json"]),
        expected_json
    );

    // Explicit --from / --to and --to <older-ref> tag discovery (v0.1.0 on c1, not v1.0.0 on c3)
    assert_eq!(
        assert_success(&["changelog", "--repo", r, "--from", &c1, "--to", &c3]),
        expected_untagged
    );
    assert_eq!(
        assert_success(&["changelog", "--repo", r, "--to", &c2, "--json"]),
        format!(
            "{{\"from\":\"v0.1.0\",\"to\":\"{c2}\",\"breaking\":[],\"features\":[],\"fixes\":[{{\"hash\":\"{c2}\",\"scope\":\"core\",\"description\":\"initial fix\"}}]}}\n"
        )
    );

    // Non-UTF-8 commit message decoded lossily without failing
    run_git(repo.path(), &["tag", "v2.0.0"]);
    let tree = run_git(repo.path(), &["rev-parse", "HEAD^{tree}"]);
    let parent = run_git(repo.path(), &["rev-parse", "HEAD"]);
    let mut raw_commit = format!(
        "tree {tree}\nparent {parent}\nauthor Tester <tester@example.com> 1700000000 +0000\ncommitter Tester <tester@example.com> 1700000000 +0000\nencoding UTF-8\n\nfeat: raw "
    )
    .into_bytes();
    raw_commit.extend_from_slice(&[0xff, 0xfe, b'\n']);
    let mut child = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(["-C", r, "hash-object", "-t", "commit", "-w", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("failed to spawn git hash-object");
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), &raw_commit).unwrap();
    let hash_out = child.wait_with_output().unwrap();
    assert!(hash_out.status.success());
    let non_utf8_sha = String::from_utf8(hash_out.stdout)
        .unwrap()
        .trim()
        .to_owned();
    run_git(repo.path(), &["update-ref", "HEAD", &non_utf8_sha]);
    let out = assert_success(&["changelog", "--repo", r]);
    assert_eq!(
        out,
        format!(
            "## Features\n- raw \u{fffd}\u{fffd} ({})\n",
            &non_utf8_sha[..7]
        )
    );

    // Verify run_cli_in works in repo cwd
    let cwd_json = assert_ok(
        run_cli_in(repo.path(), &["changelog", "--json"]),
        "cwd json",
    );
    assert!(cwd_json.starts_with("{\"from\":\"v2.0.0\",\"to\":\"HEAD\","));
}

#[test]
fn json_and_changelog_error_contract() {
    let non_git = TempDir::new("non-git");
    let non_git_str = non_git.path().to_str().unwrap();

    let unborn = init_repo("unborn-err");
    let unborn_str = unborn.path().to_str().unwrap();

    let dirty = init_repo("dirty-err");
    let dirty_str = dirty.path().to_str().unwrap();
    commit(dirty.path(), "feat: base");
    fs::write(dirty.path().join("dirty.txt"), "dirty").unwrap();

    let tagged = init_repo("tagged-err");
    let tagged_str = tagged.path().to_str().unwrap();
    commit(tagged.path(), "feat: init");
    run_git(tagged.path(), &["tag", "v0.1.0"]);

    #[rustfmt::skip]
    let cases: &[&[&str]] = &[
        &["parse", "1.2.3", "--json=true"],
        &["parse", "1.2.3", "--json=false"],
        &["parse", "1.2.3", "--json="],
        &["parse", "1.2.3", "--json", "--json"],
        &["parse", "bad", "--json"],
        &["parse", "--help"],
        &["parse", "-h"],
        &["bump", "patch", "1.2.3", "--json=true"],
        &["bump", "patch", "1.2.3", "--json", "--json"],
        &["bump", "patch", "bad", "--json"],
        &["current", "--repo", non_git_str, "--json"],
        &["current", "--json", "--json"],
        &["next", "--repo", non_git_str, "--json"],
        &["next", "--json=1"],
        &["tag", "--repo", unborn_str, "--json"],
        &["tag", "--repo", dirty_str, "--json"],
        &["tag", "--repo", tagged_str, "--json"],
        &["tag", "--repo", dirty_str, "--allow-dirty", "--prefix", "bad tag", "--json"],
        &["changelog", "--repo", non_git_str],
        &["changelog", "--repo", unborn_str, "--to", "HEAD"],
        &["changelog", "--repo", unborn_str, "--from", "v1.0.0"],
        &["changelog", "--repo", tagged_str, "--from", "missing-ref"],
        &["changelog", "--repo", tagged_str, "--to", "missing-ref"],
        &["changelog", "--repo", tagged_str, "--from", "-bad"],
        &["changelog", "--repo", tagged_str, "--from=-bad"],
        &["changelog", "--repo", tagged_str, "--to", "--all"],
        &["changelog", "--repo", tagged_str, "--to=--all"],
        &["changelog", "--from", "--json"],
        &["changelog", "--to", "--repo", "."],
        &["changelog", "--from"],
        &["changelog", "--from="],
        &["changelog", "--from", ""],
        &["changelog", "--to"],
        &["changelog", "--to="],
        &["changelog", "--to", ""],
        &["changelog", "--repo"],
        &["changelog", "--repo="],
        &["changelog", "--repo", ""],
        &["changelog", "--from", "a", "--from=b"],
        &["changelog", "--to", "a", "--to=b"],
        &["changelog", "--repo", ".", "--repo=."],
        &["changelog", "--json", "--json"],
        &["changelog", "--json=true"],
        &["changelog", "extra"],
        &["changelog", "--help"],
        &["changelog", "-h"],
    ];

    for args in cases {
        assert_failure(args);
    }

    // Existing unreachable tag rejection with --json
    commit(tagged.path(), "feat: bump to 0.2.0");
    run_git(tagged.path(), &["tag", "v0.2.0"]);
    commit(tagged.path(), "feat: trigger bump again");
    run_git(tagged.path(), &["checkout", "-b", "side"]);
    commit(tagged.path(), "chore: side");
    run_git(tagged.path(), &["tag", "v0.3.0"]);
    run_git(tagged.path(), &["checkout", "main"]);
    assert_failure(&["tag", "--repo", tagged_str, "--json"]);
}
