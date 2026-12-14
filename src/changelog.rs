use std::fmt::Write;

use crate::commits;
use crate::git::{ChangelogContext, RawCommit};

/// A single categorized changelog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangelogEntry {
    pub hash: String,
    pub scope: Option<String>,
    pub description: String,
}

/// Grouped Conventional Commit changelog data for a resolved commit range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changelog {
    pub from: Option<String>,
    pub to: String,
    pub breaking: Vec<ChangelogEntry>,
    pub features: Vec<ChangelogEntry>,
    pub fixes: Vec<ChangelogEntry>,
}

impl Changelog {
    /// Classifies and groups commits from a resolved `ChangelogContext`.
    pub fn from_context(ctx: ChangelogContext) -> Self {
        Self::from_commits(ctx.from, ctx.to, &ctx.commits)
    }

    /// Classifies and groups raw `(hash, message)` commits in input order.
    pub fn from_commits(from: Option<String>, to: String, commits: &[RawCommit]) -> Self {
        let mut breaking = Vec::new();
        let mut features = Vec::new();
        let mut fixes = Vec::new();

        for raw in commits {
            let Some(parsed) = commits::parse_commit(&raw.message) else {
                continue;
            };
            let entry = ChangelogEntry {
                hash: raw.hash.clone(),
                scope: parsed.scope.map(str::to_owned),
                description: parsed.description.to_owned(),
            };
            if parsed.breaking {
                breaking.push(entry);
            } else if parsed.commit_type == "feat" {
                features.push(entry);
            } else if parsed.commit_type == "fix" {
                fixes.push(entry);
            }
        }

        Self {
            from,
            to,
            breaking,
            features,
            fixes,
        }
    }

    /// Renders grouped changelog entries as Markdown, or empty string if all sections are empty.
    pub fn render_markdown(&self) -> String {
        let sections = [
            ("## Breaking Changes", &self.breaking),
            ("## Features", &self.features),
            ("## Bug Fixes", &self.fixes),
        ];

        let mut out = String::new();
        for (heading, entries) in sections {
            if entries.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(heading);
            out.push('\n');
            for entry in entries {
                let short_hash: String = entry.hash.chars().take(7).collect();
                match entry.scope.as_deref() {
                    Some(scope) => {
                        let _ =
                            writeln!(out, "- **{scope}:** {} ({short_hash})", entry.description);
                    }
                    None => {
                        let _ = writeln!(out, "- {} ({short_hash})", entry.description);
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn raw(hash: &str, message: &str) -> RawCommit {
        RawCommit {
            hash: hash.to_owned(),
            message: message.to_owned(),
        }
    }

    #[test]
    fn groups_commits_without_duplicates_and_filters_ignored() {
        let commits = [
            raw(
                "aaaaaaa111111111111111111111111111111111",
                "feat(api)!: drop v1",
            ),
            raw(
                "bbbbbbb222222222222222222222222222222222",
                "feat(cli): redesign output\n\nDetails.\n\nBREAKING CHANGE: changed columns",
            ),
            raw(
                "ccccccc333333333333333333333333333333333",
                "fix: patch wire format\n\nBREAKING-CHANGE: incompatible header",
            ),
            raw(
                "ddddddd444444444444444444444444444444444",
                "chore: drop old rustc\n\nBREAKING CHANGE: rust 1.80+",
            ),
            raw(
                "eeeeeee555555555555555555555555555555555",
                "feat(json): add flag",
            ),
            raw(
                "fffffff666666666666666666666666666666666",
                "feat: second feature",
            ),
            raw(
                "1111111777777777777777777777777777777777",
                "fix(git): handle unborn",
            ),
            raw(
                "2222222888888888888888888888888888888888",
                "chore: tidy deps",
            ),
            raw(
                "3333333999999999999999999999999999999999",
                "docs: update guide",
            ),
            raw(
                "4444444000000000000000000000000000000000",
                "Merge branch 'main'\n\nBREAKING CHANGE: must be ignored",
            ),
            raw("5555555111111111111111111111111111111111", "WIP"),
        ];

        let cl = Changelog::from_commits(Some("v1.0.0".into()), "HEAD".into(), &commits);
        assert_eq!(cl.breaking.len(), 4);
        assert_eq!(cl.features.len(), 2);
        assert_eq!(cl.fixes.len(), 1);

        assert_eq!(cl.breaking[0].description, "drop v1");
        assert_eq!(cl.breaking[1].description, "redesign output");
        assert_eq!(cl.breaking[2].description, "patch wire format");
        assert_eq!(cl.breaking[3].description, "drop old rustc");
        assert_eq!(cl.features[0].description, "add flag");
        assert_eq!(cl.features[1].description, "second feature");

        let md = cl.render_markdown();
        let expected = "\
## Breaking Changes
- **api:** drop v1 (aaaaaaa)
- **cli:** redesign output (bbbbbbb)
- patch wire format (ccccccc)
- drop old rustc (ddddddd)

## Features
- **json:** add flag (eeeeeee)
- second feature (fffffff)

## Bug Fixes
- **git:** handle unborn (1111111)
";
        assert_eq!(md, expected);
    }

    #[test]
    fn empty_sections_are_omitted_and_all_empty_is_zero_bytes() {
        let empty = Changelog::from_commits(
            None,
            "HEAD".into(),
            &[
                raw("aaaaaaa111111111111111111111111111111111", "chore: no bump"),
                raw(
                    "bbbbbbb222222222222222222222222222222222",
                    "non-conventional",
                ),
            ],
        );
        assert_eq!(empty.render_markdown(), "");

        let feat_and_fix = Changelog::from_commits(
            Some("v0.1.0".into()),
            "v0.2.0".into(),
            &[
                raw("1234567890abcdef1234567890abcdef12345678", "feat: add item"),
                raw("abcdef1234567890abcdef1234567890abcdef12", "fix(core): bug"),
            ],
        );
        assert_eq!(
            feat_and_fix.render_markdown(),
            "## Features\n- add item (1234567)\n\n## Bug Fixes\n- **core:** bug (abcdef1)\n"
        );
    }

    #[test]
    fn json_rendering_escapes_special_characters_in_changelog() {
        let cl = Changelog::from_commits(
            Some("rel\"1\\a".into()),
            "HEAD".into(),
            &[raw(
                "0123456789abcdef0123456789abcdef01234567",
                "feat(a\"b\\c): support \"quotes\" & \\slashes\t!",
            )],
        );
        assert_eq!(
            json::render_changelog(&cl),
            r#"{"from":"rel\"1\\a","to":"HEAD","breaking":[],"features":[{"hash":"0123456789abcdef0123456789abcdef01234567","scope":"a\"b\\c","description":"support \"quotes\" & \\slashes\t!"}],"fixes":[]}"#
        );
    }
}
