use super::*;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "git-semver-unit-{label}-{}-{id}",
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

struct TestRepo {
    dir: TempDir,
}

impl TestRepo {
    fn init(label: &str) -> Self {
        let dir = TempDir::new(label);
        let repo = Self { dir };
        repo.git(&["init", "--initial-branch=main"]);
        repo
    }

    fn init_bare(label: &str) -> TempDir {
        let dir = TempDir::new(label);
        run_git_raw(dir.path(), &["init", "--bare", "--initial-branch=main"]);
        dir
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn git(&self, args: &[&str]) -> String {
        run_git_raw(self.path(), args)
    }

    fn commit(&self, msg: &str) {
        self.git(&["commit", "--allow-empty", "-m", msg]);
    }

    fn tag(&self, name: &str) {
        self.git(&["tag", name]);
    }

    fn annotated_tag(&self, name: &str, msg: &str) {
        self.git(&["tag", "-a", name, "-m", msg]);
    }
}

fn run_git_raw(dir: &Path, args: &[&str]) -> String {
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
        .expect("failed to run git in test");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[test]
fn unborn_head_and_no_tags_return_zero() {
    let repo = TestRepo::init("unborn");
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "0.0.0");
    let ctx = release_context(repo.path()).unwrap();
    assert_eq!(ctx.current_version.to_string(), "0.0.0");
    assert!(ctx.commits.is_empty());

    repo.commit("initial commit");
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "0.0.0");
    let ctx = release_context(repo.path()).unwrap();
    assert_eq!(ctx.current_version.to_string(), "0.0.0");
    assert_eq!(ctx.commits, vec!["initial commit\n"]);
}

#[test]
fn tags_filtering_annotated_and_non_semver_ignored() {
    let repo = TestRepo::init("tags");
    repo.commit("c1");
    for non_semver in ["release-2026", "v1.0", "latest", "V1.2.3"] {
        repo.tag(non_semver);
    }
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "0.0.0");

    repo.tag("v1.0.0");
    repo.commit("c2");
    repo.tag("1.2.0");
    repo.annotated_tag("v1.3.0", "release 1.3.0");
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.3.0");
}

#[test]
fn non_utf8_lines_and_zero_prerelease_handling() {
    let bytes = b"release-2026\n\xff\xfe\n0.0.0-alpha\n";
    let selected = select_highest_tag_from_bytes(bytes).unwrap();
    assert_eq!(selected.version.to_string(), "0.0.0-alpha");
    assert_eq!(selected.tag_name, "0.0.0-alpha");
}

#[test]
fn unmerged_branch_and_detached_head() {
    let repo = TestRepo::init("branches");
    repo.commit("base");
    repo.tag("v1.0.0");
    let base_sha = repo.git(&["rev-parse", "HEAD"]);

    repo.git(&["checkout", "-b", "feature"]);
    repo.commit("feat: feature work");
    repo.tag("v9.9.9");

    repo.git(&["checkout", "main"]);
    repo.commit("fix: main work");
    repo.tag("v1.1.0");
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.1.0");
    let ctx = release_context(repo.path()).unwrap();
    assert_eq!(ctx.current_version.to_string(), "1.1.0");
    assert!(ctx.commits.is_empty());

    repo.git(&["checkout", "--detach", &base_sha]);
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.0.0");
    let ctx = release_context(repo.path()).unwrap();
    assert_eq!(ctx.current_version.to_string(), "1.0.0");
    assert!(ctx.commits.is_empty());
}

#[test]
fn prerelease_and_build_metadata_tie_breaking() {
    let repo = TestRepo::init("precedence");
    repo.commit("c1");
    repo.tag("1.1.0");
    repo.tag("1.2.0-rc.1");
    assert_eq!(
        current_version(repo.path()).unwrap().to_string(),
        "1.2.0-rc.1"
    );

    repo.commit("c2");
    repo.tag("1.2.0");
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.2.0");

    repo.git(&["config", "tag.sort", "-refname"]);
    repo.tag("1.2.0+a");
    repo.tag("1.2.0+b");
    assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.2.0+b");
}

#[test]
fn raw_tag_name_tie_breaking_branch_disambiguation_and_merged_history() {
    let repo = TestRepo::init("tie-and-merge");
    repo.git(&["config", "tag.sort", "-refname"]);
    repo.commit("feat: initial");
    repo.tag("1.2.0");

    repo.commit("fix: between identical tags");
    repo.tag("v1.2.0");

    // Branch sharing exact tag name points to a different commit.
    repo.git(&["branch", "v1.2.0", "HEAD~1"]);

    repo.git(&["checkout", "-b", "side"]);
    repo.commit("feat: side branch feature");
    repo.git(&["checkout", "main"]);
    repo.commit("fix: main patch");
    repo.git(&["merge", "--no-ff", "side", "-m", "Merge branch 'side'"]);

    let ctx = release_context(repo.path()).unwrap();
    assert_eq!(ctx.current_version.to_string(), "1.2.0");
    assert_eq!(ctx.commits.len(), 3);
    assert!(ctx
        .commits
        .iter()
        .any(|c| c == "feat: side branch feature\n"));
    assert!(ctx.commits.iter().any(|c| c == "fix: main patch\n"));
    assert!(!ctx
        .commits
        .iter()
        .any(|c| c == "fix: between identical tags\n"));
}

#[test]
fn subdirectory_and_bare_repository() {
    let repo = TestRepo::init("subdir-bare");
    repo.commit("c1");
    repo.annotated_tag("v2.1.0", "release 2.1.0");
    repo.commit("feat: post tag feature");
    let nested = repo.path().join("nested/deep");
    fs::create_dir_all(&nested).unwrap();
    assert_eq!(current_version(&nested).unwrap().to_string(), "2.1.0");
    let nested_ctx = release_context(&nested).unwrap();
    assert_eq!(nested_ctx.current_version.to_string(), "2.1.0");
    assert_eq!(nested_ctx.commits, vec!["feat: post tag feature\n"]);

    let bare = TestRepo::init_bare("bare");
    assert_eq!(current_version(bare.path()).unwrap().to_string(), "0.0.0");
    let empty_bare_ctx = release_context(bare.path()).unwrap();
    assert_eq!(empty_bare_ctx.current_version.to_string(), "0.0.0");
    assert!(empty_bare_ctx.commits.is_empty());

    let bare_str = bare.path().to_str().unwrap();
    repo.git(&["push", bare_str, "HEAD:refs/heads/main", "--tags"]);
    assert_eq!(current_version(bare.path()).unwrap().to_string(), "2.1.0");
    let bare_ctx = release_context(bare.path()).unwrap();
    assert_eq!(bare_ctx.current_version.to_string(), "2.1.0");
    assert_eq!(bare_ctx.commits, vec!["feat: post tag feature\n"]);
}

#[test]
fn nul_commit_parsing_handles_multicommit_and_non_utf8() {
    assert!(parse_nul_commit_messages(b"").is_empty());

    let raw = b"feat: ok \xff\xfe\n\nbody line\n\0fix: second\n\0";
    let msgs = parse_nul_commit_messages(raw);
    assert_eq!(msgs.len(), 2);
    assert!(msgs[0].starts_with("feat: ok \u{FFFD}\u{FFFD}\n"));
    assert_eq!(msgs[1], "fix: second\n");
}

#[test]
fn error_paths_are_rejected() {
    let dir = TempDir::new("errors");
    let missing = dir.path().join("does-not-exist");
    assert!(matches!(
        current_version(&missing),
        Err(GitError::PathNotFound(_))
    ));
    assert!(matches!(
        release_context(&missing),
        Err(GitError::PathNotFound(_))
    ));

    let file = dir.path().join("file.txt");
    fs::write(&file, "not a dir").unwrap();
    assert!(matches!(
        current_version(&file),
        Err(GitError::NotADirectory(_))
    ));

    assert!(matches!(
        current_version(dir.path()),
        Err(GitError::NotAGitRepository(_))
    ));

    let broken = TestRepo::init("broken-head");
    fs::write(
        broken.path().join(".git/HEAD"),
        "1111111111111111111111111111111111111111\n",
    )
    .unwrap();
    assert!(matches!(
        current_version(broken.path()),
        Err(GitError::InvalidHead(_))
    ));
    assert!(matches!(
        release_context(broken.path()),
        Err(GitError::InvalidHead(_))
    ));
}
