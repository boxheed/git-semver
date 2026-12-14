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
        !stderr.trim().is_empty(),
        "expected non-empty stderr on error for {args:?}"
    );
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
    let cases = [
        ("0.0.0", "0.0.0\n"),
        ("1.2.3", "1.2.3\n"),
        ("v1.2.3", "1.2.3\n"),
        ("v1.2.3-alpha.1+build.001", "1.2.3-alpha.1+build.001\n"),
        ("1.0.0-01a", "1.0.0-01a\n"),
        ("1.0.0-0-1", "1.0.0-0-1\n"),
        ("1.0.0-0", "1.0.0-0\n"),
        ("1.0.0+001", "1.0.0+001\n"),
        ("1.0.0+build-1", "1.0.0+build-1\n"),
    ];

    for (input, expected) in cases {
        let stdout = assert_success(&["parse", input]);
        assert_eq!(stdout, expected, "input={input}");
    }
}

#[test]
fn parse_invalid_inputs() {
    let invalid = [
        "01.2.3",
        "1.02.3",
        "1.2.03",
        "1.0.0-01",
        "1.2",
        "1.2.3.4",
        "V1.2.3",
        "vv1.2.3",
        " 1.2.3",
        "1.2.3 ",
        "1.0.0-",
        "1.0.0+",
        "1.0.0-a..b",
        "1.0.0+a..b",
        "1.0.0-alpha_1",
        "1.0.0+build$1",
        "+1.2.3",
        "-1.2.3",
        "18446744073709551616.0.0",
        "1.0.0-18446744073709551616",
    ];

    for input in invalid {
        assert_failure(&["parse", input]);
    }
}

#[test]
fn bump_valid_cases() {
    let cases = [
        ("patch", "1.2.3", "1.2.4\n"),
        ("minor", "1.2.3", "1.3.0\n"),
        ("major", "1.2.3", "2.0.0\n"),
        ("patch", "v0.1.0+build.5", "0.1.1\n"),
        ("patch", "1.2.3-alpha.1+b1", "1.2.3\n"),
        ("patch", "1.2.0-rc.1", "1.2.0\n"),
        ("minor", "1.2.0-alpha.1", "1.2.0\n"),
        ("minor", "1.2.3-alpha.1", "1.3.0\n"),
        ("major", "2.0.0-rc.1", "2.0.0\n"),
        ("major", "1.2.3-alpha.1", "2.0.0\n"),
        ("major", "1.0.1-alpha.1", "2.0.0\n"),
    ];

    for (kind, version, expected) in cases {
        let stdout = assert_success(&["bump", kind, version]);
        assert_eq!(stdout, expected, "kind={kind}, version={version}");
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
    let bad_invocations: &[&[&str]] = &[
        &[],
        &["unknown"],
        &["parse"],
        &["bump"],
        &["bump", "patch"],
        &["parse", "1.2.3", "4.5.6"],
        &["bump", "patch", "1.2.3", "extra"],
        &["--help", "extra"],
        &["--version", "extra"],
        &["--unknown"],
        &["parse", "--json", "1.2.3"],
        &["bump", "patch", "1.2.3", "--pre", "rc"],
    ];

    for args in bad_invocations {
        assert_failure(args);
    }
}

#[test]
fn current_default_cwd_and_non_git_cwd() {
    let non_git = TempDir::new("non-git-cwd");
    assert_output_failure(run_cli_in(non_git.path(), &["current"]), &["current"]);

    let repo = TempDir::new("git-cwd");
    run_git(repo.path(), &["init", "--initial-branch=main"]);
    assert_eq!(
        assert_output_success(run_cli_in(repo.path(), &["current"]), &["current"]),
        "0.0.0\n"
    );

    run_git(repo.path(), &["commit", "--allow-empty", "-m", "init"]);
    run_git(repo.path(), &["tag", "v1.4.2"]);
    assert_eq!(
        assert_output_success(run_cli_in(repo.path(), &["current"]), &["current"]),
        "1.4.2\n"
    );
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
fn current_validation_and_error_cases() {
    let dir = TempDir::new("invalid");
    let missing = dir.path().join("missing");
    let file = dir.path().join("regular.txt");
    fs::write(&file, "content").unwrap();

    let missing_str = missing.to_str().unwrap();
    let file_str = file.to_str().unwrap();
    let dir_str = dir.path().to_str().unwrap();
    let eq_missing = format!("--repo={missing_str}");

    let bad_invocations: &[&[&str]] = &[
        &["current", "--repo", missing_str],
        &["current", &eq_missing],
        &["current", "--repo", file_str],
        &["current", "--repo", dir_str],
        &["current", "--repo"],
        &["current", "--repo="],
        &["current", "--repo", ""],
        &["current", "--repo", "/a", "--repo", "/b"],
        &["current", "--repo=/a", "--repo=/b"],
        &["current", "--repo", "/a", "--repo=/b"],
        &["current", "extra"],
        &["current", "--repo", ".", "extra"],
        &["current", "--unknown"],
        &["current", "--json"],
        &["current", "--all-tags"],
        &["current", "--help"],
        &["current", "-h"],
    ];

    for args in bad_invocations {
        assert_failure(args);
    }
}
