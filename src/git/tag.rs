use std::path::Path;

use crate::commits;
use crate::semver::{BumpOptions, Version};

use super::{
    command_failed, inspect_repo_head, release_context_for_valid_head, run_git, GitError, HeadState,
};

/// Options controlling local Git tag calculation, safety checks, and creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagOptions<'a> {
    pub bump: BumpOptions,
    pub prefix: &'a str,
    pub lightweight: bool,
    pub allow_dirty: bool,
    pub dry_run: bool,
}

/// Result of creating (or dry-running) a local Git tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagResult {
    pub tag: String,
    pub version: Version,
    pub dry_run: bool,
    pub lightweight: bool,
}

fn is_inside_work_tree(repo: &Path) -> Result<bool, GitError> {
    let args = ["rev-parse", "--is-inside-work-tree"];
    let out = run_git(repo, &args)?;
    if !out.status.success() {
        return Err(command_failed(&args, &out));
    }

    match String::from_utf8_lossy(&out.stdout).trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(command_failed(&args, &out)),
    }
}

fn ensure_clean_work_tree(repo: &Path) -> Result<(), GitError> {
    // `--untracked-files=normal` prevents `status.showUntrackedFiles=no` from hiding untracked files.
    let args = ["status", "--porcelain", "--untracked-files=normal"];
    let out = run_git(repo, &args)?;
    if !out.status.success() {
        return Err(command_failed(&args, &out));
    }
    if !out.stdout.is_empty() {
        return Err(GitError::DirtyWorkingTree(repo.to_path_buf()));
    }
    Ok(())
}

fn validate_tag_name(repo: &Path, tag_name: &str) -> Result<(), GitError> {
    if tag_name.is_empty() || tag_name.starts_with('-') || tag_name.contains('\0') {
        return Err(GitError::InvalidTagName(tag_name.to_owned()));
    }

    let full_ref = format!("refs/tags/{tag_name}");
    let out = run_git(repo, &["check-ref-format", full_ref.as_str()])?;
    if !out.status.success() {
        return Err(GitError::InvalidTagName(tag_name.to_owned()));
    }
    Ok(())
}

fn ensure_tag_does_not_exist(repo: &Path, tag_name: &str) -> Result<(), GitError> {
    let full_ref = format!("refs/tags/{tag_name}");
    let args = ["show-ref", "--verify", "--quiet", "--", full_ref.as_str()];
    let out = run_git(repo, &args)?;
    match out.status.code() {
        Some(0) => Err(GitError::TagAlreadyExists(tag_name.to_owned())),
        Some(1) => Ok(()),
        _ => Err(command_failed(&args, &out)),
    }
}

/// Computes the next SemVer tag, enforces pre-flight safety checks, and creates the local Git tag.
pub fn create_tag(repo: &Path, options: &TagOptions<'_>) -> Result<TagResult, GitError> {
    if matches!(inspect_repo_head(repo)?, HeadState::Unborn) {
        return Err(GitError::UnbornHead(repo.to_path_buf()));
    }

    let ctx = release_context_for_valid_head(repo)?;
    let Some(kind) = commits::highest_bump(&ctx.commits) else {
        return Err(GitError::NoBumpRequired(ctx.current_version));
    };

    if !options.allow_dirty && is_inside_work_tree(repo)? {
        ensure_clean_work_tree(repo)?;
    }

    let target_version = ctx
        .current_version
        .bump_with_options(kind, &options.bump)
        .map_err(GitError::SemVer)?;
    let tag_name = format!("{}{}", options.prefix, target_version);
    validate_tag_name(repo, &tag_name)?;
    ensure_tag_does_not_exist(repo, &tag_name)?;

    let result = TagResult {
        tag: tag_name,
        version: target_version,
        dry_run: options.dry_run,
        lightweight: options.lightweight,
    };

    if options.dry_run {
        return Ok(result);
    }

    if options.lightweight {
        let args = ["tag", "--no-sign", "--", result.tag.as_str(), "HEAD"];
        let out = run_git(repo, &args)?;
        if !out.status.success() {
            return Err(command_failed(&args, &out));
        }
    } else {
        let message = format!("Release {}", result.tag);
        let args = [
            "tag",
            "-a",
            "--no-sign",
            "-m",
            message.as_str(),
            "--",
            result.tag.as_str(),
            "HEAD",
        ];
        let out = run_git(repo, &args)?;
        if !out.status.success() {
            return Err(command_failed(&args, &out));
        }
    }

    Ok(result)
}
