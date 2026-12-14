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
            "git-semver-tag-cli-{label}-{}-{id}",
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

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(dir)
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

fn init_repo(label: &str) -> TempDir {
    let repo = TempDir::new(label);
    git_out(repo.path(), &["init", "--initial-branch=main"]);
    git_out(repo.path(), &["config", "user.name", "Test"]);
    git_out(repo.path(), &["config", "user.email", "test@example.com"]);
    git_out(repo.path(), &["config", "commit.gpgsign", "false"]);
    git_out(repo.path(), &["config", "tag.gpgsign", "false"]);
    repo
}

fn commit(dir: &Path, msg: &str) {
    git_out(dir, &["commit", "--allow-empty", "-m", msg]);
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .args(args)
        .output()
        .expect("failed to execute git-semver")
}

fn assert_ok(out: Output, ctx: &str) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "expected success ({ctx}), got {:?}, stderr={stderr}",
        out.status.code()
    );
    assert!(
        stderr.is_empty(),
        "expected empty stderr ({ctx}), got {stderr}"
    );
    stdout
}

fn assert_err(out: Output, ctx: &str) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "expected failure ({ctx}), got success with stdout={stdout}"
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
fn help_documents_tag_and_options() {
    for flag in ["--help", "-h"] {
        let stdout = assert_success(&[flag]);
        for expected in [
            "current",
            "next",
            "parse",
            "bump",
            "tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run]",
        ] {
            assert!(stdout.contains(expected), "help missing {expected}: {stdout}");
        }
    }
}

#[test]
fn annotated_tag_cwd_detached_ambient_env_and_gpgsign_override() {
    let repo = init_repo("annotated");
    git_out(repo.path(), &["config", "tag.gpgsign", "true"]);
    git_out(repo.path(), &["config", "tag.forceSignAnnotated", "true"]);
    git_out(repo.path(), &["config", "gpg.program", "/nonexistent/gpg"]);
    commit(repo.path(), "feat: initial feature");

    let out = Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .current_dir(repo.path())
        .env("GIT_DIR", "/nonexistent/git-dir")
        .env("GIT_WORK_TREE", "/nonexistent/work-tree")
        .env("GIT_INDEX_FILE", "/nonexistent/index")
        .arg("tag")
        .output()
        .expect("failed to run git-semver");
    assert_eq!(assert_ok(out, "cwd tag"), "v0.1.0\n");
    assert_eq!(
        git_out(repo.path(), &["cat-file", "-t", "refs/tags/v0.1.0"]),
        "tag"
    );
    assert_eq!(
        git_out(
            repo.path(),
            &[
                "for-each-ref",
                "--format=%(contents:subject)",
                "refs/tags/v0.1.0"
            ]
        ),
        "Release v0.1.0"
    );
    assert_eq!(
        git_out(repo.path(), &["rev-parse", "refs/tags/v0.1.0^{commit}"]),
        git_out(repo.path(), &["rev-parse", "HEAD"])
    );

    commit(repo.path(), "fix: detached bugfix");
    let head = git_out(repo.path(), &["rev-parse", "HEAD"]);
    git_out(repo.path(), &["checkout", "--detach", &head]);
    let r = repo.path().to_str().unwrap();
    assert_eq!(assert_success(&["tag", "--repo", r]), "v0.1.1\n");
    assert_eq!(
        git_out(repo.path(), &["rev-parse", "refs/tags/v0.1.1^{commit}"]),
        head
    );
}

#[test]
fn lightweight_and_prefix_variants() {
    let repo = init_repo("light-prefix");
    git_out(repo.path(), &["config", "tag.gpgsign", "true"]);
    git_out(repo.path(), &["config", "gpg.program", "/nonexistent/gpg"]);
    let r = repo.path().to_str().unwrap();

    commit(repo.path(), "feat: first");
    assert_eq!(
        assert_success(&["tag", "--lightweight", "--repo", r]),
        "v0.1.0\n"
    );
    assert_eq!(
        git_out(repo.path(), &["cat-file", "-t", "refs/tags/v0.1.0"]),
        "commit"
    );
    assert_eq!(
        git_out(repo.path(), &["rev-parse", "refs/tags/v0.1.0"]),
        git_out(repo.path(), &["rev-parse", "HEAD"])
    );

    commit(repo.path(), "fix: custom space prefix");
    assert_eq!(
        assert_success(&["tag", "--repo", r, "--prefix", "release-"]),
        "release-0.1.1\n"
    );

    commit(repo.path(), "feat: custom eq prefix");
    assert_eq!(
        assert_success(&["tag", "--prefix=rel/", "--repo", r]),
        "rel/0.2.0\n"
    );

    commit(repo.path(), "fix: bare space prefix");
    assert_eq!(
        assert_success(&["tag", "--repo", r, "--prefix", ""]),
        "0.2.0\n"
    );

    commit(repo.path(), "fix: bare eq prefix");
    assert_eq!(
        assert_success(&["tag", "--prefix=", "--repo", r]),
        "0.2.1\n"
    );

    commit(repo.path(), "fix: invalid prefix checks");
    for bad in ["bad tag", "v..", "-rel-"] {
        let eq = format!("--prefix={bad}");
        assert_failure(&["tag", "--repo", r, &eq]);
        assert_failure(&["tag", "--repo", r, &eq, "--dry-run"]);
    }
    assert_failure(&["tag", "--repo", r, "--prefix", "bad tag"]);
    assert_failure(&["tag", "--repo", r, "--prefix", "v..", "--dry-run"]);
}

#[test]
fn prerelease_and_build_combinations_match_next() {
    let repo = init_repo("pre-build");
    let r = repo.path().to_str().unwrap();

    commit(repo.path(), "feat: untagged alpha");
    let expected = assert_success(&["next", "--repo", r, "--pre", "alpha"]);
    assert_eq!(expected, "0.1.0-alpha.1\n");
    assert_eq!(
        assert_success(&["tag", "--pre", "alpha", "--repo", r]),
        "v0.1.0-alpha.1\n"
    );

    commit(repo.path(), "fix: same channel");
    assert_eq!(
        assert_success(&["tag", "--repo", r, "--pre=alpha"]),
        "v0.1.0-alpha.2\n"
    );

    commit(repo.path(), "feat: switch channel");
    assert_eq!(
        assert_success(&["tag", "--pre", "beta", "--repo", r]),
        "v0.1.0-beta.1\n"
    );

    commit(repo.path(), "fix: graduate");
    assert_eq!(assert_success(&["tag", "--repo", r]), "v0.1.0\n");

    commit(repo.path(), "fix: normal to pre+build");
    let next_out = assert_success(&["next", "--build=build.1", "--pre", "rc", "--repo", r]);
    assert_eq!(next_out, "0.1.1-rc.1+build.1\n");
    assert_eq!(
        assert_success(&["tag", "--build=build.1", "--repo", r, "--pre", "rc"]),
        "v0.1.1-rc.1+build.1\n"
    );
}

#[test]
fn dry_run_and_missing_identity_handling() {
    let repo = init_repo("no-id");
    let empty_global = repo.path().join("empty.gitconfig");
    fs::write(&empty_global, "").unwrap();
    git_out(repo.path(), &["add", "empty.gitconfig"]);
    commit(repo.path(), "feat: initial");
    git_out(repo.path(), &["config", "--unset", "user.name"]);
    git_out(repo.path(), &["config", "--unset", "user.email"]);
    git_out(repo.path(), &["config", "user.useConfigOnly", "true"]);

    let run_no_id = |extra: &[&str]| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_git-semver"));
        cmd.arg("tag")
            .arg("--repo")
            .arg(repo.path())
            .args(extra)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", &empty_global);
        for k in [
            "GIT_COMMITTER_NAME",
            "GIT_COMMITTER_EMAIL",
            "GIT_AUTHOR_NAME",
            "GIT_AUTHOR_EMAIL",
            "EMAIL",
        ] {
            cmd.env_remove(k);
        }
        cmd.output().expect("failed to run git-semver")
    };

    assert_eq!(
        assert_ok(run_no_id(&["--dry-run"]), "dry-run no id"),
        "v0.1.0\n"
    );
    assert!(git_out(repo.path(), &["tag", "--list"]).is_empty());

    assert_err(run_no_id(&[]), "real tag without identity");
    assert!(git_out(repo.path(), &["tag", "--list"]).is_empty());
}

#[test]
fn dirty_working_tree_gitignore_allow_dirty_and_bare_or_dot_git() {
    let repo = init_repo("dirty-cli");
    let r = repo.path().to_str().unwrap();
    fs::write(repo.path().join(".gitignore"), "*.tmp\n").unwrap();
    git_out(repo.path(), &["add", ".gitignore"]);
    commit(repo.path(), "feat: init");

    fs::write(repo.path().join("scratch.tmp"), "ignored").unwrap();
    assert_eq!(
        assert_success(&["tag", "--dry-run", "--repo", r]),
        "v0.1.0\n"
    );

    git_out(repo.path(), &["config", "status.showUntrackedFiles", "no"]);
    let file = repo.path().join("work.txt");
    fs::write(&file, "untracked").unwrap();
    assert_failure(&["tag", "--repo", r]);
    assert_failure(&["tag", "--repo", r, "--dry-run"]);

    git_out(repo.path(), &["add", "work.txt"]);
    assert_failure(&["tag", "--repo", r]);

    commit(repo.path(), "feat: track work.txt");
    fs::write(&file, "modified").unwrap();
    assert_failure(&["tag", "--repo", r]);
    assert!(git_out(repo.path(), &["tag", "--list"]).is_empty());

    assert_eq!(
        assert_success(&["tag", "--allow-dirty", "--repo", r]),
        "v0.1.0\n"
    );

    commit(repo.path(), "fix: via dot-git");
    let dot_git = repo.path().join(".git");
    assert_eq!(
        assert_success(&["tag", "--repo", dot_git.to_str().unwrap()]),
        "v0.1.1\n"
    );

    let bare = TempDir::new("bare-cli");
    git_out(bare.path(), &["init", "--bare", "--initial-branch=main"]);
    git_out(bare.path(), &["config", "user.name", "Test"]);
    git_out(bare.path(), &["config", "user.email", "test@example.com"]);
    let b = bare.path().to_str().unwrap();
    git_out(repo.path(), &["push", b, "HEAD:refs/heads/main", "--tags"]);
    commit(repo.path(), "feat: push to bare");
    git_out(repo.path(), &["push", b, "HEAD:refs/heads/main"]);
    assert_eq!(assert_success(&["tag", "--repo", b]), "v0.2.0\n");
}

#[test]
fn failure_modes_and_zero_mutations() {
    let dir = TempDir::new("failures");
    let missing = dir.path().join("missing");
    let file = dir.path().join("plain.txt");
    fs::write(&file, "x").unwrap();
    assert_failure(&["tag", "--repo", missing.to_str().unwrap()]);
    assert_failure(&["tag", "--repo", file.to_str().unwrap()]);
    assert_failure(&["tag", "--repo", dir.path().to_str().unwrap()]);

    let repo = init_repo("repo-failures");
    let r = repo.path().to_str().unwrap();
    assert_failure(&["tag", "--repo", r]);
    assert_failure(&["tag", "--repo", r, "--dry-run"]);

    commit(repo.path(), "chore: non-bumping");
    assert_failure(&["tag", "--repo", r]);
    assert_failure(&["tag", "--repo", r, "--dry-run"]);

    // Existing reachable and unreachable tags are never overwritten.
    commit(repo.path(), "feat: release");
    assert_eq!(assert_success(&["tag", "--repo", r]), "v0.1.0\n");
    // Zero commits since v0.1.0.
    assert_failure(&["tag", "--repo", r]);

    commit(repo.path(), "feat: next release");
    let main_sha = git_out(repo.path(), &["rev-parse", "HEAD"]);
    git_out(repo.path(), &["checkout", "-b", "side"]);
    commit(repo.path(), "chore: side commit");
    let side_sha = git_out(repo.path(), &["rev-parse", "HEAD"]);
    git_out(repo.path(), &["tag", "-a", "v0.2.0", "-m", "existing"]);
    let existing_oid = git_out(repo.path(), &["rev-parse", "refs/tags/v0.2.0"]);
    git_out(repo.path(), &["checkout", "main"]);
    assert_eq!(git_out(repo.path(), &["rev-parse", "HEAD"]), main_sha);

    assert_failure(&["tag", "--repo", r]);
    assert_failure(&["tag", "--repo", r, "--dry-run"]);
    assert_eq!(
        git_out(repo.path(), &["rev-parse", "refs/tags/v0.2.0"]),
        existing_oid
    );
    assert_eq!(
        git_out(repo.path(), &["rev-parse", "refs/tags/v0.2.0^{commit}"]),
        side_sha
    );

    // Reachable collision via custom prefix.
    git_out(repo.path(), &["tag", "rel-0.2.0"]);
    assert_failure(&["tag", "--repo", r, "--prefix", "rel-"]);

    // u64::MAX core and pre-release overflow.
    git_out(repo.path(), &["tag", &format!("v{}.0.0", u64::MAX)]);
    commit(repo.path(), "feat!: core overflow");
    assert_failure(&["tag", "--repo", r]);

    git_out(
        repo.path(),
        &["tag", &format!("v{}.0.0-alpha.{}", u64::MAX, u64::MAX)],
    );
    commit(repo.path(), "fix: pre overflow");
    assert_failure(&["tag", "--repo", r, "--pre", "alpha"]);
}

#[test]
fn cli_flag_validation_and_upfront_checks() {
    let unborn = init_repo("cli-validation");
    let r = unborn.path().to_str().unwrap();

    // Invalid --pre / --build must fail up-front even on unborn HEAD.
    assert_failure(&["tag", "--repo", r, "--pre", "01"]);
    assert_failure(&["tag", "--repo", r, "--build", "bad!"]);

    #[rustfmt::skip]
    let invalid_invocations: &[&[&str]] = &[
        &["tag", "--repo"],
        &["tag", "--repo", ""],
        &["tag", "--repo="],
        &["tag", "--pre"],
        &["tag", "--pre", ""],
        &["tag", "--pre="],
        &["tag", "--build"],
        &["tag", "--build", ""],
        &["tag", "--build="],
        &["tag", "--prefix"],
        &["tag", "--prefix", "--dry-run"],
        &["tag", "--prefix", "-h"],
        &["tag", "--pre", "--dry-run"],
        &["tag", "--build", "--repo", "."],
        &["tag", "--repo", r, "--repo=."],
        &["tag", "--pre", "alpha", "--pre=beta"],
        &["tag", "--build", "1", "--build=2"],
        &["tag", "--prefix", "", "--prefix="],
        &["tag", "--dry-run", "--dry-run"],
        &["tag", "--lightweight", "--lightweight"],
        &["tag", "--allow-dirty", "--allow-dirty"],
        &["tag", "--dry-run=true"],
        &["tag", "--lightweight=false"],
        &["tag", "--allow-dirty=1"],
        &["tag", "extra"],
        &["tag", "--help"],
        &["tag", "-h"],
        &["tag", "--force"],
        &["tag", "-f"],
        &["tag", "--sign"],
        &["tag", "-s"],
        &["tag", "--message", "foo"],
        &["tag", "--json"],
        &["next", "--dry-run"],
        &["next", "--prefix", "v"],
        &["current", "--allow-dirty"],
    ];

    for args in invalid_invocations {
        assert_failure(args);
    }
}
