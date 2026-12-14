use std::path::Path;

use super::{
    command_failed, discover_highest_tag_from, inspect_repo_head, run_git, GitError, HeadState,
};

/// A raw commit hash and message read from `git log`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCommit {
    pub hash: String,
    pub message: String,
}

/// Resolved range endpoints and raw commits for changelog generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangelogContext {
    pub from: Option<String>,
    pub to: String,
    pub commits: Vec<RawCommit>,
}

fn validate_ref_arg(rev: &str) -> Result<(), GitError> {
    if rev.is_empty() || rev.starts_with('-') || rev.contains('\0') {
        return Err(GitError::InvalidRef(rev.to_owned()));
    }
    Ok(())
}

fn resolve_commit_oid(repo: &Path, rev: &str) -> Result<String, GitError> {
    validate_ref_arg(rev)?;
    let target = format!("{rev}^{{commit}}");
    let out = run_git(repo, &["rev-parse", "--verify", "--quiet", &target])?;
    if !out.status.success() {
        return Err(GitError::InvalidRef(rev.to_owned()));
    }
    let oid = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if oid.is_empty() {
        return Err(GitError::InvalidRef(rev.to_owned()));
    }
    Ok(oid)
}

/// Parses `git log --format=%H%x1f%B%x00` stdout bytes into `(hash, message)` records.
pub(super) fn parse_changelog_log_records(stdout: &[u8]) -> Vec<RawCommit> {
    stdout
        .split(|&b| b == 0)
        .filter_map(|segment| {
            // `git log --format=...%x00` appends `\n` after each NUL byte, so subsequent
            // records begin with `\n` (or `\r\n`) and the final trailing slice is just `\n`.
            let trimmed = segment
                .strip_prefix(b"\r\n")
                .or_else(|| segment.strip_prefix(b"\n"))
                .unwrap_or(segment);
            if trimmed.is_empty() {
                return None;
            }
            let sep = trimmed.iter().position(|&b| b == 0x1f)?;
            let hash = String::from_utf8_lossy(&trimmed[..sep]).into_owned();
            let message = String::from_utf8_lossy(&trimmed[sep + 1..]).into_owned();
            Some(RawCommit { hash, message })
        })
        .collect()
}

/// Resolves changelog refs (`--from` / `--to`) and reads commits in the range.
pub fn changelog_context(
    repo: &Path,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<ChangelogContext, GitError> {
    if let Some(from_ref) = from {
        validate_ref_arg(from_ref)?;
    }
    if let Some(to_ref) = to {
        validate_ref_arg(to_ref)?;
    }

    let head_state = inspect_repo_head(repo)?;
    if matches!(head_state, HeadState::Unborn) && from.is_none() && to.is_none() {
        return Ok(ChangelogContext {
            from: None,
            to: String::from("HEAD"),
            commits: Vec::new(),
        });
    }

    let to_ref = to.unwrap_or("HEAD");
    let to_oid = resolve_commit_oid(repo, to_ref)?;

    let (resolved_from, rev_spec) = match from {
        Some(from_ref) => {
            let from_oid = resolve_commit_oid(repo, from_ref)?;
            (Some(from_ref.to_owned()), format!("{from_oid}..{to_oid}"))
        }
        None => match discover_highest_tag_from(repo, &to_oid)? {
            Some(tag) => (
                Some(tag.tag_name.clone()),
                format!("refs/tags/{}..{to_oid}", tag.tag_name),
            ),
            None => (None, to_oid),
        },
    };

    let log_args = ["log", "--format=%H%x1f%B%x00", rev_spec.as_str(), "--"];
    let log = run_git(repo, &log_args)?;
    if !log.status.success() {
        return Err(command_failed(&log_args, &log));
    }

    Ok(ChangelogContext {
        from: resolved_from,
        to: to_ref.to_owned(),
        commits: parse_changelog_log_records(&log.stdout),
    })
}
