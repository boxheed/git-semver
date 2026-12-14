use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "git-semver-cli-{label}-{}-{id}",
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

fn run_git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("failed to run git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn commit(dir: &Path, msg: &str) {
    run_git(dir, &["commit", "--allow-empty", "-m", msg]);
}

fn init_repo(label: &str) -> TempDir {
    let repo = TempDir::new(label);
    run_git(repo.path(), &["init", "--initial-branch=main"]);
    repo
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .args(args)
        .output()
        .expect("failed to execute git-semver binary")
}

fn run_cli_in(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("failed to execute git-semver binary")
}

fn assert_output_success(out: Output, args: &[&str]) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "expected success for {args:?}, got {:?}, stderr={stderr}",
        out.status.code()
    );
    assert!(
        stderr.is_empty(),
        "expected empty stderr for {args:?}, got {stderr}"
    );
    stdout
}

fn assert_output_failure(out: Output, args: &[&str]) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "expected failure for {args:?}, got success with stdout={stdout}"
    );
    assert!(
        stdout.is_empty(),
        "expected empty stdout on error for {args:?}, got {stdout}"
    );
    assert!(
        stderr.trim_start().starts_with("error:"),
        "expected 'error: ...' stderr for {args:?}, got {stderr}"
    );
}

fn assert_in_dir(cwd: &Path, args: &[&str], expected: &str) {
    assert_eq!(assert_output_success(run_cli_in(cwd, args), args), expected);
}

fn assert_repo_cmd(cmd: &str, repo: &Path, expected: &str) {
    let repo_str = repo.to_str().unwrap();
    assert_eq!(assert_success(&[cmd, "--repo", repo_str]), expected);
}
fn assert_success(args: &[&str]) -> String {
    assert_output_success(run_cli(args), args)
}

fn assert_failure(args: &[&str]) {
    assert_output_failure(run_cli(args), args);
}

#[test]
fn help_and_version_flags() {
    for flag in ["--help", "-h"] {
        let stdout = assert_success(&[flag]);
        assert!(stdout.contains("current"), "help missing current: {stdout}");
        assert!(stdout.contains("next"), "help missing next: {stdout}");
        assert!(stdout.contains("--repo"), "help missing --repo: {stdout}");
        assert!(stdout.contains("parse"), "help missing parse: {stdout}");
        assert!(stdout.contains("bump"), "help missing bump: {stdout}");
    }

    for flag in ["--version", "-V"] {
        let stdout = assert_success(&[flag]);
        assert_eq!(stdout, "git-semver 0.1.0\n");
    }
}

#[test]
fn parse_valid_inputs() {
    #[rustfmt::skip]
    let cases = [
        ("0.0.0", "0.0.0\n"), ("1.2.3", "1.2.3\n"), ("v1.2.3", "1.2.3\n"),
        ("v1.2.3-alpha.1+build.001", "1.2.3-alpha.1+build.001\n"),
        ("1.0.0-01a", "1.0.0-01a\n"), ("1.0.0-0-1", "1.0.0-0-1\n"), ("1.0.0-0", "1.0.0-0\n"),
        ("1.0.0+001", "1.0.0+001\n"), ("1.0.0+build-1", "1.0.0+build-1\n"),
    ];
    for (input, expected) in cases {
        assert_eq!(assert_success(&["parse", input]), expected, "input={input}");
    }
}

#[test]
fn parse_invalid_inputs() {
    #[rustfmt::skip]
    let invalid = [
        "01.2.3", "1.02.3", "1.2.03", "1.0.0-01", "1.2", "1.2.3.4", "V1.2.3", "vv1.2.3",
        " 1.2.3", "1.2.3 ", "1.0.0-", "1.0.0+", "1.0.0-a..b", "1.0.0+a..b", "1.0.0-alpha_1",
        "1.0.0+build$1", "+1.2.3", "-1.2.3", "18446744073709551616.0.0", "1.0.0-18446744073709551616",
    ];
    for input in invalid {
        assert_failure(&["parse", input]);
    }
}

#[test]
fn bump_valid_cases() {
    #[rustfmt::skip]
    let cases = [
        ("patch", "1.2.3", "1.2.4\n"), ("minor", "1.2.3", "1.3.0\n"), ("major", "1.2.3", "2.0.0\n"),
        ("patch", "v0.1.0+build.5", "0.1.1\n"), ("patch", "1.2.3-alpha.1+b1", "1.2.3\n"),
        ("patch", "1.2.0-rc.1", "1.2.0\n"), ("minor", "1.2.0-alpha.1", "1.2.0\n"),
        ("minor", "1.2.3-alpha.1", "1.3.0\n"), ("major", "2.0.0-rc.1", "2.0.0\n"),
        ("major", "1.2.3-alpha.1", "2.0.0\n"), ("major", "1.0.1-alpha.1", "2.0.0\n"),
    ];
    for (kind, version, expected) in cases {
        assert_eq!(assert_success(&["bump", kind, version]), expected);
    }
}

#[test]
fn bump_invalid_and_overflow_cases() {
    let cases: &[&[&str]] = &[
        &["bump", "premajor", "1.2.3"],
        &["bump", "PATCH", "1.2.3"],
        &["bump", "patch", "01.2.3"],
        &["bump", "major", "18446744073709551615.0.0"],
        &["bump", "minor", "1.18446744073709551615.0"],
        &["bump", "patch", "1.2.18446744073709551615"],
    ];

    for args in cases {
        assert_failure(args);
    }
}

#[test]
fn cli_argument_validation_errors() {
    #[rustfmt::skip]
    let bad_invocations: &[&[&str]] = &[
        &[], &["unknown"], &["parse"], &["bump"], &["bump", "patch"],
        &["parse", "1.2.3", "4.5.6"], &["bump", "patch", "1.2.3", "extra"],
        &["--help", "extra"], &["--version", "extra"], &["--unknown"],
        &["parse", "--json", "1.2.3"], &["bump", "patch", "1.2.3", "--pre", "rc"],
    ];
    for args in bad_invocations {
        assert_failure(args);
    }
}

#[test]
fn current_and_next_default_cwd_and_untagged_repos() {
    let non_git = TempDir::new("non-git-cwd");
    for cmd in ["current", "next"] {
        assert_output_failure(run_cli_in(non_git.path(), &[cmd]), &[cmd]);
    }

    let repo = init_repo("git-cwd");
    assert_in_dir(repo.path(), &["current"], "0.0.0\n");
    assert_in_dir(repo.path(), &["next"], "0.0.0\n");

    for msg in ["docs: init", "chore: setup", "Merge branch 'main'"] {
        commit(repo.path(), msg);
    }
    assert_in_dir(repo.path(), &["next"], "0.0.0\n");

    commit(repo.path(), "fix: untagged patch");
    assert_in_dir(repo.path(), &["next"], "0.0.1\n");

    commit(repo.path(), "feat: untagged minor");
    assert_in_dir(repo.path(), &["next"], "0.1.0\n");

    commit(repo.path(), "refactor!: untagged breaking");
    assert_in_dir(repo.path(), &["next"], "1.0.0\n");

    run_git(repo.path(), &["tag", "v1.4.2"]);
    assert_in_dir(repo.path(), &["current"], "1.4.2\n");
    assert_in_dir(repo.path(), &["next"], "1.4.2\n");
}

#[test]
fn current_repo_flag_and_git_scenarios() {
    let repo = TempDir::new("scenarios");
    let repo_str = repo.path().to_str().unwrap();
    let eq_arg = format!("--repo={repo_str}");

    run_git(repo.path(), &["init", "--initial-branch=main"]);
    assert_eq!(assert_success(&["current", "--repo", repo_str]), "0.0.0\n");
    assert_eq!(assert_success(&["current", &eq_arg]), "0.0.0\n");

    run_git(repo.path(), &["commit", "--allow-empty", "-m", "c1"]);
    for non_semver in ["release-2026", "v1.0", "latest", "V1.2.3"] {
        run_git(repo.path(), &["tag", non_semver]);
    }
    assert_eq!(assert_success(&["current", "--repo", repo_str]), "0.0.0\n");

    run_git(repo.path(), &["tag", "v1.0.0"]);
    let first_sha = run_git(repo.path(), &["rev-parse", "HEAD"]);
    run_git(repo.path(), &["commit", "--allow-empty", "-m", "c2"]);
    run_git(repo.path(), &["tag", "1.1.0"]);
    run_git(repo.path(), &["tag", "1.2.0-rc.1"]);
    assert_eq!(
        assert_success(&["current", "--repo", repo_str]),
        "1.2.0-rc.1\n"
    );

    run_git(repo.path(), &["tag", "-a", "v1.2.0", "-m", "release"]);
    assert_eq!(assert_success(&["current", &eq_arg]), "1.2.0\n");

    run_git(repo.path(), &["config", "tag.sort", "-refname"]);
    run_git(repo.path(), &["tag", "1.2.0+a"]);
    run_git(repo.path(), &["tag", "1.2.0+b"]);
    assert_eq!(
        assert_success(&["current", "--repo", repo_str]),
        "1.2.0+b\n"
    );

    run_git(repo.path(), &["checkout", "-b", "side"]);
    run_git(repo.path(), &["commit", "--allow-empty", "-m", "side"]);
    run_git(repo.path(), &["tag", "v9.0.0"]);
    run_git(repo.path(), &["checkout", "main"]);
    assert_eq!(
        assert_success(&["current", "--repo", repo_str]),
        "1.2.0+b\n"
    );

    let nested = repo.path().join("sub/dir");
    fs::create_dir_all(&nested).unwrap();
    assert_eq!(
        assert_success(&["current", "--repo", nested.to_str().unwrap()]),
        "1.2.0+b\n"
    );

    let bare = TempDir::new("bare-cli");
    let bare_str = bare.path().to_str().unwrap();
    run_git(bare.path(), &["init", "--bare", "--initial-branch=main"]);
    assert_eq!(assert_success(&["current", "--repo", bare_str]), "0.0.0\n");
    run_git(
        repo.path(),
        &["push", bare_str, "HEAD:refs/heads/main", "--tags"],
    );
    assert_eq!(
        assert_success(&["current", "--repo", bare_str]),
        "1.2.0+b\n"
    );

    // Ambient GIT_DIR must not override --repo <path>.
    let polluted = Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .env("GIT_DIR", bare.path())
        .args(["current", "--repo", repo_str])
        .output()
        .expect("failed to execute git-semver");
    assert_eq!(
        assert_output_success(polluted, &["current", "--repo", repo_str]),
        "1.2.0+b\n"
    );

    run_git(repo.path(), &["checkout", "--detach", &first_sha]);
    assert_eq!(assert_success(&["current", "--repo", repo_str]), "1.0.0\n");
}

#[test]
fn repo_validation_and_error_cases() {
    let dir = TempDir::new("invalid");
    let missing = dir.path().join("missing");
    let file = dir.path().join("regular.txt");
    fs::write(&file, "content").unwrap();

    let broken = init_repo("broken-head");
    fs::write(
        broken.path().join(".git/HEAD"),
        "1111111111111111111111111111111111111111\n",
    )
    .unwrap();

    let missing_str = missing.to_str().unwrap();
    let file_str = file.to_str().unwrap();
    let dir_str = dir.path().to_str().unwrap();
    let broken_str = broken.path().to_str().unwrap();
    let eq_missing = format!("--repo={missing_str}");

    for cmd in ["current", "next"] {
        #[rustfmt::skip]
        let bad_invocations: &[&[&str]] = &[
            &[cmd, "--repo", missing_str], &[cmd, &eq_missing], &[cmd, "--repo", file_str],
            &[cmd, "--repo", dir_str], &[cmd, "--repo", broken_str], &[cmd, "--repo"],
            &[cmd, "--repo="], &[cmd, "--repo", ""], &[cmd, "--repo", "/a", "--repo", "/b"],
            &[cmd, "--repo=/a", "--repo=/b"], &[cmd, "--repo", "/a", "--repo=/b"],
            &[cmd, "extra"], &[cmd, "--repo", ".", "extra"], &[cmd, "--unknown"],
            &[cmd, "--json"], &[cmd, "--help"], &[cmd, "-h"],
        ];
        for args in bad_invocations {
            assert_failure(args);
        }
    }
    assert_failure(&["current", "--all-tags"]);
    assert_failure(&["next", "--pre", "alpha"]);
}

#[test]
fn next_tagged_progression_and_edge_cases() {
    let repo = init_repo("next-tagged");
    let eq_arg = format!("--repo={}", repo.path().display());

    commit(repo.path(), "feat: base");
    run_git(repo.path(), &["tag", "v1.2.3"]);
    assert_repo_cmd("next", repo.path(), "1.2.3\n");
    assert_eq!(assert_success(&["next", &eq_arg]), "1.2.3\n");

    #[rustfmt::skip]
    let non_bumping = [
        "chore: bump", "docs: guide", "refactor: clean", "perf: fast", "test: unit",
        "ci: run", "build: cargo", "style: fmt", "revert: old", "WIP", "feat:no-space",
        ": missing type", "feat(): empty", "WIP\n\nBREAKING CHANGE: ignored",
        "docs: notes\n\nBREAKING CHANGE: body only\n\nRefs: WO-003",
        "docs: empty footer\n\nBREAKING CHANGE:   ",
    ];
    for msg in non_bumping {
        commit(repo.path(), msg);
    }
    assert_repo_cmd("next", repo.path(), "1.2.3\n");

    commit(repo.path(), "fix(parser): handle edge");
    assert_repo_cmd("next", repo.path(), "1.2.4\n");

    commit(repo.path(), "feat(cli): add next");
    assert_repo_cmd("next", repo.path(), "1.3.0\n");

    commit(repo.path(), "fix(api)!: change contract");
    assert_eq!(assert_success(&["next", &eq_arg]), "2.0.0\n");

    run_git(repo.path(), &["tag", "v2.0.0"]);
    commit(
        repo.path(),
        "chore: protocol\n\nDetails.\n\nBREAKING-CHANGE: dropped v1",
    );
    assert_repo_cmd("next", repo.path(), "3.0.0\n");

    run_git(repo.path(), &["tag", "v3.0.0"]);
    commit(
        repo.path(),
        "docs: api\n\nBREAKING CHANGE: removed endpoint",
    );
    assert_repo_cmd("next", repo.path(), "4.0.0\n");
}

#[test]
fn next_prerelease_branch_disambiguation_bare_and_overflow() {
    let pre = init_repo("next-pre");
    commit(pre.path(), "init");
    run_git(pre.path(), &["tag", "v1.2.0-rc.1"]);
    commit(pre.path(), "docs: update");
    assert_repo_cmd("next", pre.path(), "1.2.0-rc.1\n");
    commit(pre.path(), "fix: bug");
    assert_repo_cmd("next", pre.path(), "1.2.0\n");
    commit(pre.path(), "feat: feature");
    assert_repo_cmd("next", pre.path(), "1.2.0\n");
    commit(pre.path(), "feat!: break");
    assert_repo_cmd("next", pre.path(), "2.0.0\n");

    run_git(pre.path(), &["tag", "v1.2.3-rc.1"]);
    let rc_sha = run_git(pre.path(), &["rev-parse", "HEAD"]);
    commit(pre.path(), "fix: patch");
    assert_repo_cmd("next", pre.path(), "1.2.3\n");
    commit(pre.path(), "feat: minor");
    assert_repo_cmd("next", pre.path(), "1.3.0\n");

    run_git(pre.path(), &["branch", "v1.2.3-rc.1", &rc_sha]);
    run_git(pre.path(), &["checkout", "-b", "side"]);
    commit(pre.path(), "refactor!: side break");
    run_git(pre.path(), &["checkout", "main"]);
    run_git(
        pre.path(),
        &["merge", "--no-ff", "side", "-m", "Merge side"],
    );
    assert_repo_cmd("next", pre.path(), "2.0.0\n");

    let nested = pre.path().join("sub/dir");
    fs::create_dir_all(&nested).unwrap();
    assert_repo_cmd("next", &nested, "2.0.0\n");

    let bare = TempDir::new("next-bare");
    let bare_str = bare.path().to_str().unwrap();
    run_git(bare.path(), &["init", "--bare", "--initial-branch=main"]);
    assert_repo_cmd("next", bare.path(), "0.0.0\n");
    run_git(
        pre.path(),
        &["push", bare_str, "HEAD:refs/heads/main", "--tags"],
    );
    assert_repo_cmd("next", bare.path(), "2.0.0\n");

    let polluted = Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .env("GIT_DIR", bare.path())
        .args(["next", "--repo", pre.path().to_str().unwrap()])
        .output()
        .expect("failed to execute git-semver");
    assert_eq!(assert_output_success(polluted, &["next"]), "2.0.0\n");

    run_git(pre.path(), &["checkout", "--detach", &rc_sha]);
    assert_repo_cmd("next", pre.path(), "1.2.3-rc.1\n");

    let overflow = init_repo("next-overflow");
    let ov_str = overflow.path().to_str().unwrap();
    commit(overflow.path(), "init");
    run_git(overflow.path(), &["tag", "0.0.18446744073709551615"]);
    commit(overflow.path(), "fix: patch overflow");
    assert_failure(&["next", "--repo", ov_str]);

    run_git(overflow.path(), &["tag", "18446744073709551615.0.0"]);
    commit(overflow.path(), "feat!: major overflow");
    assert_failure(&["next", "--repo", ov_str]);
}
