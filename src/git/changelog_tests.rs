use super::changelog::parse_changelog_log_records;
use super::*;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

static CL_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = CL_TEST_COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "git-semver-changelog-unit-{label}-{}-{id}",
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

struct TestRepo(TempDir);

impl TestRepo {
    fn init(label: &str) -> Self {
        let repo = Self(TempDir::new(label));
        repo.git(&["init", "--initial-branch=main"]);
        repo.git(&["config", "user.name", "Test"]);
        repo.git(&["config", "user.email", "test@example.com"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        repo.git(&["config", "tag.gpgsign", "false"]);
        repo
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .arg("-C")
            .arg(self.path())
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

    fn commit(&self, msg: &str) -> String {
        self.git(&["commit", "--allow-empty", "-m", msg]);
        self.git(&["rev-parse", "HEAD"])
    }
}

#[test]
fn parse_changelog_records_handles_framing_multiline_and_non_utf8() {
    assert!(parse_changelog_log_records(b"").is_empty());
    assert!(parse_changelog_log_records(b"\0\n").is_empty());

    let mut raw = Vec::new();
    raw.extend_from_slice(b"1111111111111111111111111111111111111111\x1f");
    raw.extend_from_slice(b"feat: first\n\nbody\x1fwith sep\x00\n");
    raw.extend_from_slice(b"2222222222222222222222222222222222222222\x1f");
    raw.extend_from_slice(b"fix: bad bytes ");
    raw.extend_from_slice(&[0xff, 0xfe]);
    raw.extend_from_slice(b"\x00\r\n");

    let records = parse_changelog_log_records(&raw);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].hash, "1111111111111111111111111111111111111111");
    assert_eq!(records[0].message, "feat: first\n\nbody\x1fwith sep");
    assert_eq!(records[1].hash, "2222222222222222222222222222222222222222");
    assert_eq!(records[1].message, "fix: bad bytes \u{fffd}\u{fffd}");
}

#[test]
fn changelog_context_unborn_untagged_and_range_resolution() {
    let repo = TestRepo::init("ranges");

    // Unborn HEAD with defaults succeeds with empty commits.
    let unborn = changelog_context(repo.path(), None, None).unwrap();
    assert_eq!(unborn.from, None);
    assert_eq!(unborn.to, "HEAD");
    assert!(unborn.commits.is_empty());

    // Explicit --to HEAD or --from on unborn repo fails with InvalidRef.
    assert!(matches!(
        changelog_context(repo.path(), None, Some("HEAD")),
        Err(GitError::InvalidRef(ref r)) if r == "HEAD"
    ));
    assert!(matches!(
        changelog_context(repo.path(), Some("v1.0.0"), None),
        Err(GitError::InvalidRef(_))
    ));

    // Untagged commits resolve from start of history.
    let c1 = repo.commit("feat: first");
    let c2 = repo.commit("fix: second");
    let untagged = changelog_context(repo.path(), None, None).unwrap();
    assert_eq!(untagged.from, None);
    assert_eq!(untagged.to, "HEAD");
    assert_eq!(untagged.commits.len(), 2);
    assert_eq!(untagged.commits[0].hash, c2);
    assert_eq!(untagged.commits[1].hash, c1);

    // Tagged repo auto-discovers winning tag reachable from --to.
    repo.git(&["tag", "v1.0.0"]);
    let c3 = repo.commit("feat: post v1");
    repo.git(&["tag", "v1.1.0"]);
    let c4 = repo.commit("fix: post v1.1");

    let latest = changelog_context(repo.path(), None, None).unwrap();
    assert_eq!(latest.from.as_deref(), Some("v1.1.0"));
    assert_eq!(latest.to, "HEAD");
    assert_eq!(latest.commits.len(), 1);
    assert_eq!(latest.commits[0].hash, c4);

    // Passing --to v1.1.0 discovers v1.0.0 (the highest tag reachable from v1.1.0? wait: v1.1.0 itself is reachable from v1.1.0!).
    // With --to <c3>, v1.1.0 is on c3 so v1.1.0 is reachable; test --to <older commit before v1.1.0> or --to v1.0.0.
    let at_c2 = changelog_context(repo.path(), None, Some(&c2)).unwrap();
    assert_eq!(at_c2.from.as_deref(), Some("v1.0.0"));
    assert_eq!(at_c2.to, c2);
    assert!(at_c2.commits.is_empty());

    // Explicit --from and --to.
    let explicit = changelog_context(repo.path(), Some("v1.0.0"), Some(&c3)).unwrap();
    assert_eq!(explicit.from.as_deref(), Some("v1.0.0"));
    assert_eq!(explicit.to, c3);
    assert_eq!(explicit.commits.len(), 1);
    assert_eq!(explicit.commits[0].hash, c3);
}

#[test]
fn changelog_context_rejects_bad_refs_and_corrupt_head() {
    let repo = TestRepo::init("errors");
    repo.commit("feat: init");

    for bad in ["", "-bad", "--all", "nonexistent", "a\0b"] {
        assert!(matches!(
            changelog_context(repo.path(), Some(bad), None),
            Err(GitError::InvalidRef(_))
        ));
        assert!(matches!(
            changelog_context(repo.path(), None, Some(bad)),
            Err(GitError::InvalidRef(_))
        ));
    }

    fs::write(
        repo.path().join(".git/HEAD"),
        "1111111111111111111111111111111111111111\n",
    )
    .unwrap();
    assert!(matches!(
        changelog_context(repo.path(), None, None),
        Err(GitError::InvalidHead(_))
    ));
}
