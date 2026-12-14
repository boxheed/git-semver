use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::semver::Version;

/// Errors returned during read-only Git repository inspection and tag discovery.
#[derive(Debug)]
pub enum GitError {
    PathNotFound(PathBuf),
    NotADirectory(PathBuf),
    MetadataFailed {
        path: PathBuf,
        source: io::Error,
    },
    NotAGitRepository(PathBuf),
    InvalidHead(PathBuf),
    SpawnFailed {
        source: io::Error,
    },
    CommandFailed {
        args: String,
        stderr: String,
        status: Option<i32>,
    },
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PathNotFound(path) => {
                write!(f, "repository path '{}' does not exist", path.display())
            }
            Self::NotADirectory(path) => {
                write!(f, "repository path '{}' is not a directory", path.display())
            }
            Self::MetadataFailed { path, source } => {
                write!(
                    f,
                    "failed to inspect repository path '{}': {source}",
                    path.display()
                )
            }
            Self::NotAGitRepository(path) => {
                write!(f, "'{}' is not a Git repository", path.display())
            }
            Self::InvalidHead(path) => {
                write!(
                    f,
                    "repository '{}' has an invalid or unresolvable HEAD",
                    path.display()
                )
            }
            Self::SpawnFailed { source } => write!(f, "failed to execute git: {source}"),
            Self::CommandFailed {
                args,
                stderr,
                status,
            } => {
                if stderr.is_empty() {
                    match status {
                        Some(code) => write!(f, "git {args} failed with exit code {code}"),
                        None => write!(f, "git {args} terminated by signal"),
                    }
                } else {
                    write!(f, "git {args} failed: {stderr}")
                }
            }
        }
    }
}

impl Error for GitError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::MetadataFailed { source, .. } | Self::SpawnFailed { source } => Some(source),
            _ => None,
        }
    }
}

fn run_git(repo: &Path, args: &[&str]) -> Result<Output, GitError> {
    Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|source| GitError::SpawnFailed { source })
}

fn command_failed(args: &[&str], output: &Output) -> GitError {
    GitError::CommandFailed {
        args: args.join(" "),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        status: output.status.code(),
    }
}

fn zero_version() -> Version {
    Version {
        major: 0,
        minor: 0,
        patch: 0,
        pre: Vec::new(),
        build: Vec::new(),
    }
}

fn select_highest_version_from_bytes(stdout: &[u8]) -> Version {
    let mut best: Option<(Version, String)> = None;

    for raw_line in stdout.split(|&b| b == b'\n') {
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.is_empty() {
            continue;
        }
        let Ok(tag_name) = std::str::from_utf8(line) else {
            continue;
        };
        let Ok(candidate) = Version::parse(tag_name) else {
            continue;
        };
        let canonical = candidate.to_string();

        let replace = match &best {
            None => true,
            Some((current, current_canonical)) => match candidate.cmp(current) {
                Ordering::Greater => true,
                Ordering::Equal => canonical > *current_canonical,
                Ordering::Less => false,
            },
        };
        if replace {
            best = Some((candidate, canonical));
        }
    }

    best.map_or_else(zero_version, |(version, _)| version)
}

fn is_unborn_head(repo: &Path) -> Result<bool, GitError> {
    let sym = run_git(repo, &["symbolic-ref", "--quiet", "HEAD"])?;
    if !sym.status.success() || !sym.stderr.is_empty() {
        return Ok(false);
    }
    let Ok(symref_raw) = std::str::from_utf8(&sym.stdout) else {
        return Ok(false);
    };
    let symref = symref_raw.trim();
    if symref.is_empty() {
        return Ok(false);
    }

    let for_each = run_git(repo, &["for-each-ref", "--format=%(refname)", "--", symref])?;
    if !for_each.status.success() {
        return Ok(false);
    }
    let ref_exists = for_each
        .stdout
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .any(|line| line == symref.as_bytes());
    Ok(!ref_exists)
}

/// Discovers the highest SemVer 2.0.0 tag reachable from `HEAD` in `repo` (or `0.0.0`).
pub fn current_version(repo: &Path) -> Result<Version, GitError> {
    match fs::metadata(repo) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(GitError::NotADirectory(repo.to_path_buf())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(GitError::PathNotFound(repo.to_path_buf()));
        }
        Err(source) => {
            return Err(GitError::MetadataFailed {
                path: repo.to_path_buf(),
                source,
            });
        }
    }

    let rev_parse_args = ["rev-parse", "--git-dir"];
    let git_dir = run_git(repo, &rev_parse_args)?;
    if !git_dir.status.success() {
        let stderr = String::from_utf8_lossy(&git_dir.stderr);
        if stderr.to_ascii_lowercase().contains("not a git repository") {
            return Err(GitError::NotAGitRepository(repo.to_path_buf()));
        }
        return Err(command_failed(&rev_parse_args, &git_dir));
    }

    let head = run_git(repo, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])?;
    if !head.status.success() {
        if is_unborn_head(repo)? {
            return Ok(zero_version());
        }
        return Err(GitError::InvalidHead(repo.to_path_buf()));
    }

    let tag_args = ["tag", "--no-column", "--merged", "HEAD"];
    let tags = run_git(repo, &tag_args)?;
    if !tags.status.success() {
        return Err(command_failed(&tag_args, &tags));
    }

    Ok(select_highest_version_from_bytes(&tags.stdout))
}

#[cfg(test)]
mod tests {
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

        repo.commit("initial commit");
        assert_eq!(current_version(repo.path()).unwrap().to_string(), "0.0.0");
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
        assert_eq!(
            select_highest_version_from_bytes(bytes).to_string(),
            "0.0.0-alpha"
        );
    }

    #[test]
    fn unmerged_branch_and_detached_head() {
        let repo = TestRepo::init("branches");
        repo.commit("base");
        repo.tag("v1.0.0");
        let base_sha = repo.git(&["rev-parse", "HEAD"]);

        repo.git(&["checkout", "-b", "feature"]);
        repo.commit("feature work");
        repo.tag("v9.9.9");

        repo.git(&["checkout", "main"]);
        repo.commit("main work");
        repo.tag("v1.1.0");
        assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.1.0");

        repo.git(&["checkout", "--detach", &base_sha]);
        assert_eq!(current_version(repo.path()).unwrap().to_string(), "1.0.0");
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
    fn subdirectory_and_bare_repository() {
        let repo = TestRepo::init("subdir-bare");
        repo.commit("c1");
        repo.tag("v2.1.0");
        let nested = repo.path().join("nested/deep");
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(current_version(&nested).unwrap().to_string(), "2.1.0");

        let bare = TestRepo::init_bare("bare");
        assert_eq!(current_version(bare.path()).unwrap().to_string(), "0.0.0");

        let bare_str = bare.path().to_str().unwrap();
        repo.git(&["push", bare_str, "HEAD:refs/heads/main", "--tags"]);
        assert_eq!(current_version(bare.path()).unwrap().to_string(), "2.1.0");
    }

    #[test]
    fn error_paths_are_rejected() {
        let dir = TempDir::new("errors");
        let missing = dir.path().join("does-not-exist");
        assert!(matches!(
            current_version(&missing),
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
    }
}
