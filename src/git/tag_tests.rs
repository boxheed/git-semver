use super::*;
use crate::semver::{BumpOptions, SemVerError};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

static TAG_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TAG_TEST_COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "git-semver-tag-unit-{label}-{}-{id}",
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
        repo.git(&["config", "user.name", "Test"]);
        repo.git(&["config", "user.email", "test@example.com"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        repo.git(&["config", "tag.gpgsign", "false"]);
        repo
    }

    fn init_bare(label: &str) -> TempDir {
        let dir = TempDir::new(label);
        run_git_raw(dir.path(), &["init", "--bare", "--initial-branch=main"]);
        run_git_raw(dir.path(), &["config", "user.name", "Test"]);
        run_git_raw(dir.path(), &["config", "user.email", "test@example.com"]);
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
}

fn run_git_raw(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("failed to run git in tag unit test");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn default_opts(prefix: &str) -> TagOptions<'_> {
    TagOptions {
        bump: BumpOptions::default(),
        prefix,
        lightweight: false,
        allow_dirty: false,
        dry_run: false,
    }
}

#[test]
fn prefix_formatting_and_tag_name_validation() {
    let repo = TestRepo::init("prefixes");
    repo.commit("feat: initial");

    for bad_prefix in ["bad tag", "v..", "-rel-", "\0"] {
        let err = create_tag(repo.path(), &default_opts(bad_prefix)).unwrap_err();
        assert!(
            matches!(err, GitError::InvalidTagName(_)),
            "expected InvalidTagName for {bad_prefix:?}, got {err:?}"
        );
    }

    assert_eq!(
        create_tag(repo.path(), &default_opts("v")).unwrap().tag,
        "v0.1.0"
    );
    repo.commit("fix: patch");
    assert_eq!(
        create_tag(repo.path(), &default_opts("release-"))
            .unwrap()
            .tag,
        "release-0.1.1"
    );
    repo.commit("feat: next minor");
    assert_eq!(
        create_tag(repo.path(), &default_opts("release/"))
            .unwrap()
            .tag,
        "release/0.2.0"
    );
    // Custom-prefixed tags are non-SemVer for `current_version`, so `v0.1.0` + `feat` yields `0.2.0`.
    repo.commit("fix: bare tag");
    assert_eq!(
        create_tag(repo.path(), &default_opts("")).unwrap().tag,
        "0.2.0"
    );
    repo.commit("fix: increment after bare tag");
    let bare_res = create_tag(repo.path(), &default_opts("")).unwrap();
    assert_eq!(bare_res.tag, "0.2.1");
    assert_eq!(bare_res.version.to_string(), "0.2.1");
    assert!(!bare_res.dry_run);
    assert!(!bare_res.lightweight);
}

#[test]
fn annotated_and_lightweight_tags_ignore_gpgsign_config() {
    let repo = TestRepo::init("types-gpg");
    repo.git(&["config", "tag.gpgsign", "true"]);
    repo.git(&["config", "tag.forceSignAnnotated", "true"]);
    repo.git(&["config", "gpg.program", "/nonexistent/gpg"]);

    repo.commit("feat: initial feature");
    let tag1 = create_tag(repo.path(), &default_opts("v")).unwrap();
    assert_eq!(tag1.tag, "v0.1.0");
    assert!(!tag1.lightweight);
    assert!(!tag1.dry_run);
    assert_eq!(repo.git(&["cat-file", "-t", "refs/tags/v0.1.0"]), "tag");
    assert_eq!(
        repo.git(&[
            "for-each-ref",
            "--format=%(contents:subject)",
            "refs/tags/v0.1.0"
        ]),
        "Release v0.1.0"
    );
    assert_eq!(
        repo.git(&["rev-parse", "refs/tags/v0.1.0^{commit}"]),
        repo.git(&["rev-parse", "HEAD"])
    );

    repo.commit("fix: bugfix");
    let mut light = default_opts("v");
    light.lightweight = true;
    let tag2 = create_tag(repo.path(), &light).unwrap();
    assert_eq!(tag2.tag, "v0.1.1");
    assert!(tag2.lightweight);
    assert!(!tag2.dry_run);
    assert_eq!(repo.git(&["cat-file", "-t", "refs/tags/v0.1.1"]), "commit");
    assert_eq!(
        repo.git(&["rev-parse", "refs/tags/v0.1.1"]),
        repo.git(&["rev-parse", "HEAD"])
    );
}

#[test]
fn working_tree_cleanliness_gitignore_allow_dirty_and_bare_or_dot_git() {
    let repo = TestRepo::init("dirty-checks");
    fs::write(repo.path().join(".gitignore"), "*.log\n").unwrap();
    repo.git(&["add", ".gitignore"]);
    repo.commit("feat: add gitignore");

    // Ignored file does not block tagging.
    fs::write(repo.path().join("debug.log"), "ignored").unwrap();
    let dry = TagOptions {
        dry_run: true,
        ..default_opts("v")
    };
    let dry_res = create_tag(repo.path(), &dry).unwrap();
    assert_eq!(dry_res.tag, "v0.1.0");
    assert!(dry_res.dry_run);

    // Untracked file blocks tagging even with status.showUntrackedFiles=no.
    repo.git(&["config", "status.showUntrackedFiles", "no"]);
    let untracked = repo.path().join("untracked.txt");
    fs::write(&untracked, "new").unwrap();
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::DirtyWorkingTree(_))
    ));

    // Staged file blocks tagging.
    repo.git(&["add", "untracked.txt"]);
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::DirtyWorkingTree(_))
    ));

    // Tracked modification blocks tagging.
    repo.commit("feat: track file");
    fs::write(&untracked, "modified").unwrap();
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::DirtyWorkingTree(_))
    ));

    // --allow-dirty allows tagging on dirty tree.
    let allow = TagOptions {
        allow_dirty: true,
        ..default_opts("v")
    };
    assert_eq!(create_tag(repo.path(), &allow).unwrap().tag, "v0.1.0");

    // --repo <repo>/.git skips cleanliness check even when worktree is dirty.
    repo.commit("fix: another commit");
    assert_eq!(
        create_tag(&repo.path().join(".git"), &default_opts("v"))
            .unwrap()
            .tag,
        "v0.1.1"
    );

    // Bare repository skips cleanliness check.
    let bare = TestRepo::init_bare("bare-tag");
    let bare_str = bare.path().to_str().unwrap();
    repo.git(&["push", bare_str, "HEAD:refs/heads/main", "--tags"]);
    repo.commit("feat: push to bare");
    repo.git(&["push", bare_str, "HEAD:refs/heads/main"]);
    assert_eq!(
        create_tag(bare.path(), &default_opts("v")).unwrap().tag,
        "v0.2.0"
    );
    assert_eq!(
        run_git_raw(bare.path(), &["tag", "--list", "v0.2.0"]),
        "v0.2.0"
    );
}

#[test]
fn dry_run_and_preflight_failures_make_zero_mutations() {
    let repo = TestRepo::init("preflight");
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::UnbornHead(_))
    ));

    repo.commit("chore: non-bumping");
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::NoBumpRequired(_))
    ));

    repo.commit("feat: trigger minor");
    let dry = TagOptions {
        dry_run: true,
        ..default_opts("v")
    };
    assert_eq!(create_tag(repo.path(), &dry).unwrap().tag, "v0.1.0");
    assert!(repo.git(&["tag", "--list"]).is_empty());

    // Existing reachable tag rejected.
    repo.git(&["tag", "v0.1.0"]);
    repo.commit("feat: another");
    // Current is now v0.1.0, next is v0.2.0; create unreachable v0.2.0 on a side branch.
    let main_sha = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["checkout", "-b", "side"]);
    repo.commit("chore: side");
    repo.git(&["tag", "v0.2.0"]);
    repo.git(&["checkout", "main"]);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), main_sha);
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::TagAlreadyExists(ref name)) if name == "v0.2.0"
    ));
    assert!(matches!(
        create_tag(repo.path(), &dry),
        Err(GitError::TagAlreadyExists(ref name)) if name == "v0.2.0"
    ));

    // Reachable tag conflict when current version doesn't match prefix or existing tag collides.
    repo.git(&["tag", "rel-0.2.0"]);
    assert!(matches!(
        create_tag(repo.path(), &default_opts("rel-")),
        Err(GitError::TagAlreadyExists(ref name)) if name == "rel-0.2.0"
    ));

    // u64::MAX overflow propagated as GitError::SemVer.
    repo.git(&["tag", &format!("v{}.0.0", u64::MAX)]);
    repo.commit("feat!: breaking overflow");
    assert!(matches!(
        create_tag(repo.path(), &default_opts("v")),
        Err(GitError::SemVer(SemVerError::BumpOverflow("major")))
    ));
}
