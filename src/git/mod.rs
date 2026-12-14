use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod changelog;
mod tag;

use crate::semver::{SemVerError, Version};

pub use changelog::{changelog_context, ChangelogContext, RawCommit};
pub use tag::{create_tag, TagOptions, TagResult};

/// Errors returned during Git repository inspection, tag discovery, and tag creation.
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
    UnbornHead(PathBuf),
    NoBumpRequired(Version),
    DirtyWorkingTree(PathBuf),
    InvalidTagName(String),
    TagAlreadyExists(String),
    InvalidRef(String),
    SemVer(SemVerError),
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
            Self::UnbornHead(path) => {
                write!(
                    f,
                    "repository '{}' has an unborn HEAD (no commits yet)",
                    path.display()
                )
            }
            Self::NoBumpRequired(version) => {
                write!(f, "no bumping commits found since version {version}")
            }
            Self::DirtyWorkingTree(path) => {
                write!(
                    f,
                    "working tree in '{}' is dirty; commit or stash changes or pass --allow-dirty",
                    path.display()
                )
            }
            Self::InvalidTagName(name) => {
                write!(f, "invalid Git tag name '{name}'")
            }
            Self::TagAlreadyExists(name) => {
                write!(f, "tag '{name}' already exists")
            }
            Self::InvalidRef(rev) => {
                write!(f, "invalid or unresolvable Git ref '{rev}'")
            }
            Self::SemVer(err) => write!(f, "{err}"),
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
            Self::SemVer(err) => Some(err),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SelectedTag {
    pub(super) version: Version,
    pub(super) canonical: String,
    pub(super) tag_name: String,
}

/// Current reachable SemVer version and commit messages since the winning tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseContext {
    pub current_version: Version,
    pub commits: Vec<String>,
}

enum HeadState {
    Unborn,
    Valid,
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

fn select_highest_tag_from_bytes(stdout: &[u8]) -> Option<SelectedTag> {
    let mut best: Option<SelectedTag> = None;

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
            Some(current) => match candidate.cmp(&current.version) {
                Ordering::Greater => true,
                Ordering::Equal => match canonical.cmp(&current.canonical) {
                    Ordering::Greater => true,
                    Ordering::Equal => tag_name > current.tag_name.as_str(),
                    Ordering::Less => false,
                },
                Ordering::Less => false,
            },
        };
        if replace {
            best = Some(SelectedTag {
                version: candidate,
                canonical,
                tag_name: tag_name.to_owned(),
            });
        }
    }

    best
}

fn parse_nul_commit_messages(stdout: &[u8]) -> Vec<String> {
    if stdout.is_empty() {
        return Vec::new();
    }
    let body = stdout.strip_suffix(b"\0").unwrap_or(stdout);
    body.split(|&b| b == 0)
        .map(|record| String::from_utf8_lossy(record).into_owned())
        .collect()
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

fn inspect_repo_head(repo: &Path) -> Result<HeadState, GitError> {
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
            return Ok(HeadState::Unborn);
        }
        return Err(GitError::InvalidHead(repo.to_path_buf()));
    }

    Ok(HeadState::Valid)
}

pub(super) fn discover_highest_tag_from(
    repo: &Path,
    rev: &str,
) -> Result<Option<SelectedTag>, GitError> {
    let tag_args = ["tag", "--no-column", "--merged", rev];
    let tags = run_git(repo, &tag_args)?;
    if !tags.status.success() {
        return Err(command_failed(&tag_args, &tags));
    }
    Ok(select_highest_tag_from_bytes(&tags.stdout))
}

fn discover_highest_tag(repo: &Path) -> Result<Option<SelectedTag>, GitError> {
    discover_highest_tag_from(repo, "HEAD")
}

/// Discovers the highest SemVer 2.0.0 tag reachable from `HEAD` in `repo` (or `0.0.0`).
pub fn current_version(repo: &Path) -> Result<Version, GitError> {
    match inspect_repo_head(repo)? {
        HeadState::Unborn => Ok(zero_version()),
        HeadState::Valid => {
            Ok(discover_highest_tag(repo)?.map_or_else(zero_version, |t| t.version))
        }
    }
}

fn release_context_for_valid_head(repo: &Path) -> Result<ReleaseContext, GitError> {
    let selected = discover_highest_tag(repo)?;
    let (current_version, rev_spec) = match selected {
        Some(tag) => (tag.version, format!("refs/tags/{}..HEAD", tag.tag_name)),
        None => (zero_version(), String::from("HEAD")),
    };

    // `-z --format=%B` terminates each commit message with a raw NUL byte without a trailing LF.
    let log_args = ["log", "-z", "--format=%B", rev_spec.as_str(), "--"];
    let log = run_git(repo, &log_args)?;
    if !log.status.success() {
        return Err(command_failed(&log_args, &log));
    }

    Ok(ReleaseContext {
        current_version,
        commits: parse_nul_commit_messages(&log.stdout),
    })
}

/// Reads the winning reachable SemVer tag (or `0.0.0`) and commit messages since that tag.
pub fn release_context(repo: &Path) -> Result<ReleaseContext, GitError> {
    if matches!(inspect_repo_head(repo)?, HeadState::Unborn) {
        return Ok(ReleaseContext {
            current_version: zero_version(),
            commits: Vec::new(),
        });
    }

    release_context_for_valid_head(repo)
}

#[cfg(test)]
mod changelog_tests;
#[cfg(test)]
mod tag_tests;
#[cfg(test)]
mod tests;
