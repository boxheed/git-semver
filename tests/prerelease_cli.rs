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
            "git-semver-pre-cli-{label}-{}-{id}",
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

fn run_git(dir: &Path, args: &[&str]) {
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

fn assert_success(args: &[&str]) -> String {
    let out = run_cli(args);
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

fn assert_failure(args: &[&str]) {
    let out = run_cli(args);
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

#[test]
fn help_documents_pre_and_build_on_bump_and_next() {
    for flag in ["--help", "-h"] {
        let stdout = assert_success(&[flag]);
        assert!(
            stdout.contains("next [--repo <path>] [--pre <id>] [--build <meta>]"),
            "help missing next options: {stdout}"
        );
        assert!(
            stdout.contains("bump <major|minor|patch> <version> [--pre <id>] [--build <meta>]"),
            "help missing bump options: {stdout}"
        );
    }
}

#[test]
fn bump_prerelease_and_build_permutations() {
    let cases: &[(&[&str], &str)] = &[
        (&["bump", "patch", "1.2.3", "--pre", "rc"], "1.2.4-rc.1\n"),
        (&["bump", "minor", "1.2.3", "--pre=beta"], "1.3.0-beta.1\n"),
        (
            &["bump", "major", "v1.2.3+old", "--pre", "alpha.beta"],
            "2.0.0-alpha.beta.1\n",
        ),
        (&["bump", "--pre", "rc", "patch", "1.2.3"], "1.2.4-rc.1\n"),
        (&["bump", "patch", "--pre=rc", "1.2.3"], "1.2.4-rc.1\n"),
        (
            &["bump", "patch", "1.2.4-rc.1", "--pre", "rc"],
            "1.2.4-rc.2\n",
        ),
        (
            &["bump", "patch", "1.2.4-rc.0", "--pre", "rc"],
            "1.2.4-rc.1\n",
        ),
        (
            &["bump", "minor", "1.2.0-rc.1", "--pre", "rc"],
            "1.2.0-rc.2\n",
        ),
        (
            &["bump", "major", "2.0.0-rc.1", "--pre", "rc"],
            "2.0.0-rc.2\n",
        ),
        (
            &["bump", "patch", "1.2.4-alpha.beta.1", "--pre", "alpha.beta"],
            "1.2.4-alpha.beta.2\n",
        ),
        (
            &["bump", "patch", "1.2.4-rc", "--pre", "rc"],
            "1.2.4-rc.1\n",
        ),
        (
            &["bump", "patch", "1.2.4-alpha.beta", "--pre", "alpha.beta"],
            "1.2.4-alpha.beta.1\n",
        ),
        (
            &["bump", "patch", "1.2.4-alpha.2", "--pre", "rc"],
            "1.2.4-rc.1\n",
        ),
        (
            &["bump", "patch", "1.2.4-rc.1.2", "--pre", "rc"],
            "1.2.4-rc.1\n",
        ),
        (
            &["bump", "patch", "1.2.4-rc.beta", "--pre", "rc"],
            "1.2.4-rc.1\n",
        ),
        (
            &["bump", "minor", "1.2.3-rc.1", "--pre", "rc"],
            "1.3.0-rc.1\n",
        ),
        (
            &["bump", "major", "1.2.0-rc.1", "--pre", "rc"],
            "2.0.0-rc.1\n",
        ),
        (
            &["bump", "major", "1.0.1-rc.1", "--pre", "rc"],
            "2.0.0-rc.1\n",
        ),
        (
            &["bump", "patch", "1.2.3+old", "--build", "001"],
            "1.2.4+001\n",
        ),
        (
            &["bump", "patch", "1.2.3-rc.1+old", "--build=sha.001"],
            "1.2.3+sha.001\n",
        ),
        (
            &[
                "bump",
                "patch",
                "1.2.4-rc.1+old",
                "--pre",
                "rc",
                "--build",
                "sha.01",
            ],
            "1.2.4-rc.2+sha.01\n",
        ),
        (
            &["bump", "--build=20261214.001", "minor", "1.2.3", "--pre=rc"],
            "1.3.0-rc.1+20261214.001\n",
        ),
        (
            &["bump", "patch", "1.2.4-rc.1+old", "--pre", "rc"],
            "1.2.4-rc.2\n",
        ),
        (
            &["bump", "patch", "1.2.3", "--pre=-", "--build=-1"],
            "1.2.4--.1+-1\n",
        ),
    ];

    for (args, expected) in cases {
        assert_eq!(assert_success(args), *expected, "args={args:?}");
    }
}

#[test]
fn next_untagged_and_no_bump_behavior() {
    let repo = init_repo("next-untagged-pre");
    let repo_str = repo.path().to_str().unwrap();
    let eq_repo = format!("--repo={repo_str}");

    // Unborn HEAD with valid flags returns 0.0.0 unchanged.
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--pre", "rc", "--build", "001"]),
        "0.0.0\n"
    );

    // Invalid flags fail up-front even on unborn HEAD.
    assert_failure(&["next", "--repo", repo_str, "--pre", "01"]);
    assert_failure(&["next", "--repo", repo_str, "--build", "bad_1"]);

    commit(repo.path(), "docs: initial");
    assert_eq!(
        assert_success(&["next", "--pre=rc", &eq_repo, "--build=001"]),
        "0.0.0\n"
    );

    commit(repo.path(), "fix: initial bug");
    assert_eq!(
        assert_success(&["next", "--pre", "alpha", "--repo", repo_str]),
        "0.0.1-alpha.1\n"
    );

    commit(repo.path(), "feat: new feature");
    assert_eq!(
        assert_success(&["next", "--build", "001", "--repo", repo_str, "--pre", "rc"]),
        "0.1.0-rc.1+001\n"
    );

    commit(repo.path(), "feat!: breaking");
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--build=sha.1"]),
        "1.0.0+sha.1\n"
    );
}

#[test]
fn next_tagged_normal_and_prerelease_progression() {
    let repo = init_repo("next-tagged-pre");
    let repo_str = repo.path().to_str().unwrap();

    commit(repo.path(), "init");
    run_git(repo.path(), &["tag", "v1.2.3+old"]);

    // Zero commits since tag preserves tag completely unchanged.
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--pre", "rc", "--build", "sha.1"]),
        "1.2.3+old\n"
    );

    commit(repo.path(), "chore: non-bumping");
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--pre", "rc", "--build", "sha.1"]),
        "1.2.3+old\n"
    );
    // Up-front validation still rejects invalid flags when no bump occurs.
    assert_failure(&["next", "--repo", repo_str, "--pre", "rc.01"]);
    assert_failure(&["next", "--repo", repo_str, "--build", "a+b"]);

    commit(repo.path(), "fix: bug");
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--pre", "rc"]),
        "1.2.4-rc.1\n"
    );

    commit(repo.path(), "feat: feature");
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--pre", "beta", "--build", "001"]),
        "1.3.0-beta.1+001\n"
    );

    commit(repo.path(), "fix!: breaking");
    assert_eq!(
        assert_success(&["next", "--repo", repo_str, "--pre=rc"]),
        "2.0.0-rc.1\n"
    );

    // Tagged pre-release progression.
    let pre_repo = init_repo("next-pre-tag");
    let pre_str = pre_repo.path().to_str().unwrap();
    commit(pre_repo.path(), "init");
    run_git(pre_repo.path(), &["tag", "v1.2.0-rc.1+old"]);
    commit(pre_repo.path(), "docs: note");
    assert_eq!(
        assert_success(&["next", "--repo", pre_str, "--pre", "rc", "--build", "new.1"]),
        "1.2.0-rc.1+old\n"
    );

    commit(pre_repo.path(), "fix: bug");
    assert_eq!(
        assert_success(&["next", "--repo", pre_str, "--pre", "rc"]),
        "1.2.0-rc.2\n"
    );

    commit(pre_repo.path(), "feat: add");
    assert_eq!(
        assert_success(&["next", "--repo", pre_str, "--pre", "rc", "--build", "new.1"]),
        "1.2.0-rc.2+new.1\n"
    );
    assert_eq!(
        assert_success(&["next", "--repo", pre_str, "--pre", "beta"]),
        "1.2.0-beta.1\n"
    );
    assert_eq!(
        assert_success(&["next", "--repo", pre_str, "--build", "001"]),
        "1.2.0+001\n"
    );

    commit(pre_repo.path(), "feat!: break");
    assert_eq!(
        assert_success(&["next", "--repo", pre_str, "--pre", "rc"]),
        "2.0.0-rc.1\n"
    );
}

#[test]
fn overflow_and_argument_validation_errors() {
    let overflow_repo = init_repo("next-pre-overflow");
    let ov_str = overflow_repo.path().to_str().unwrap();
    commit(overflow_repo.path(), "init");
    run_git(
        overflow_repo.path(),
        &["tag", "v1.2.4-rc.18446744073709551615"],
    );
    commit(overflow_repo.path(), "fix: overflow");

    let failures: &[&[&str]] = &[
        // Overflow cases
        &[
            "bump",
            "patch",
            "1.2.4-rc.18446744073709551615",
            "--pre",
            "rc",
        ],
        &["bump", "major", "18446744073709551615.0.0", "--pre", "rc"],
        &["next", "--repo", ov_str, "--pre", "rc"],
        // Missing / empty flag values
        &["bump", "patch", "1.2.3", "--pre"],
        &["bump", "patch", "1.2.3", "--pre="],
        &["bump", "patch", "1.2.3", "--pre", ""],
        &["bump", "patch", "1.2.3", "--build"],
        &["bump", "patch", "1.2.3", "--build="],
        &["bump", "patch", "1.2.3", "--build", ""],
        &["next", "--pre"],
        &["next", "--pre="],
        &["next", "--pre", ""],
        &["next", "--build"],
        &["next", "--build="],
        &["next", "--build", ""],
        // Space-separated value starting with '-'
        &["bump", "patch", "1.2.3", "--pre", "--build"],
        &["bump", "patch", "1.2.3", "--pre", "-h"],
        &["next", "--build", "--repo", "."],
        // Duplicate flags
        &["bump", "patch", "1.2.3", "--pre", "a", "--pre", "b"],
        &["bump", "patch", "1.2.3", "--pre=a", "--pre=b"],
        &["bump", "patch", "1.2.3", "--pre", "a", "--pre=b"],
        &["bump", "patch", "1.2.3", "--build", "a", "--build=b"],
        &["next", "--pre", "a", "--pre=b"],
        &["next", "--build=a", "--build", "b"],
        &["next", "--repo", ".", "--repo=."],
        // Invalid --pre identifiers
        &["bump", "patch", "1.2.3", "--pre", "01"],
        &["bump", "patch", "1.2.3", "--pre", "rc.01"],
        &["bump", "patch", "1.2.3", "--pre", ".rc"],
        &["bump", "patch", "1.2.3", "--pre", "rc."],
        &["bump", "patch", "1.2.3", "--pre", "a..b"],
        &["bump", "patch", "1.2.3", "--pre", "rc_1"],
        &["bump", "patch", "1.2.3", "--pre", "rc+1"],
        &["bump", "patch", "1.2.3", "--pre", " rc"],
        &["bump", "patch", "1.2.3", "--pre", "18446744073709551616"],
        // Invalid --build identifiers
        &["bump", "patch", "1.2.3", "--build", ".1"],
        &["bump", "patch", "1.2.3", "--build", "1."],
        &["bump", "patch", "1.2.3", "--build", "a..b"],
        &["bump", "patch", "1.2.3", "--build", "build_1"],
        &["bump", "patch", "1.2.3", "--build", "a+b"],
        &["bump", "patch", "1.2.3", "--build", "build$1"],
        &["bump", "patch", "1.2.3", "--build", " 001"],
        // Missing/extra positionals and unsupported flags
        &["bump", "--pre", "rc", "patch"],
        &["bump", "patch", "1.2.3", "--pre", "rc", "extra"],
        &["next", "--pre", "rc", "extra"],
        &["bump", "--help"],
        &["bump", "-h"],
        &["bump", "--repo", ".", "patch", "1.2.3"],
        &["next", "--help"],
        &["next", "-h"],
        &["next", "--json"],
        &["current", "--pre", "rc"],
        &["current", "--build", "001"],
        &["parse", "--pre", "rc", "1.2.3"],
        &["parse", "--build", "001", "1.2.3"],
    ];

    for args in failures {
        assert_failure(args);
    }
}
