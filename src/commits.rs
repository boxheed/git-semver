use crate::semver::BumpKind;

struct Header<'a> {
    commit_type: &'a str,
    breaking: bool,
}

fn is_type_rest_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn parse_header(line: &str) -> Option<Header<'_>> {
    let bytes = line.as_bytes();
    let first = *bytes.first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }

    let type_end = bytes
        .iter()
        .position(|&b| !is_type_rest_byte(b))
        .unwrap_or(bytes.len());
    let (commit_type, mut rest) = line.split_at(type_end);

    if let Some(after_open) = rest.strip_prefix('(') {
        let (scope, after_close) = after_open.split_once(')')?;
        if scope.is_empty() || scope.trim().is_empty() || scope.contains(['(', ')', '\n', '\r']) {
            return None;
        }
        rest = after_close;
    }

    let (breaking, rest) = match rest.strip_prefix('!') {
        Some(after_bang) => (true, after_bang),
        None => (false, rest),
    };

    let description = rest.strip_prefix(": ")?;
    if description.trim().is_empty() {
        return None;
    }

    Some(Header {
        commit_type,
        breaking,
    })
}

fn is_breaking_footer_line(line: &str) -> bool {
    let desc = line
        .strip_prefix("BREAKING CHANGE: ")
        .or_else(|| line.strip_prefix("BREAKING-CHANGE: "));
    matches!(desc, Some(d) if !d.trim().is_empty())
}

fn has_breaking_footer(lines: &[&str]) -> bool {
    let mut end = lines.len();
    while end > 0 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }

    let Some(last_blank) = lines[..end].iter().rposition(|line| line.trim().is_empty()) else {
        return false;
    };

    lines[last_blank + 1..end]
        .iter()
        .any(|line| is_breaking_footer_line(line))
}

/// Classifies a single commit message according to Conventional Commits 1.0.0.
pub fn commit_bump(message: &str) -> Option<BumpKind> {
    let lines: Vec<&str> = message
        .split('\n')
        .map(|line| line.trim_end_matches('\r'))
        .collect();
    let header = parse_header(lines.first().copied()?)?;

    if header.breaking || has_breaking_footer(&lines) {
        Some(BumpKind::Major)
    } else if header.commit_type == "feat" {
        Some(BumpKind::Minor)
    } else if header.commit_type == "fix" {
        Some(BumpKind::Patch)
    } else {
        None
    }
}

fn bump_rank(kind: BumpKind) -> u8 {
    match kind {
        BumpKind::Patch => 1,
        BumpKind::Minor => 2,
        BumpKind::Major => 3,
    }
}

/// Aggregates the highest required SemVer bump across a sequence of commit messages.
pub fn highest_bump<I, S>(messages: I) -> Option<BumpKind>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut best: Option<BumpKind> = None;
    for msg in messages {
        if let Some(bump) = commit_bump(msg.as_ref()) {
            match best {
                Some(current) if bump_rank(current) >= bump_rank(bump) => {}
                _ => best = Some(bump),
            }
            if best == Some(BumpKind::Major) {
                break;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_feat_fix_and_scoped_headers() {
        assert_eq!(
            commit_bump("feat: add next subcommand"),
            Some(BumpKind::Minor)
        );
        assert_eq!(
            commit_bump("feat(core/api): support scoped types"),
            Some(BumpKind::Minor)
        );
        assert_eq!(commit_bump("fix: handle empty body"), Some(BumpKind::Patch));
        assert_eq!(
            commit_bump("fix(my scope): preserve metadata"),
            Some(BumpKind::Patch)
        );
        assert_eq!(
            commit_bump("feat(a_b-1): single line\n\nbody details"),
            Some(BumpKind::Minor)
        );
        assert_eq!(commit_bump("feat_1-2: custom type"), None);
    }

    #[test]
    fn breaking_exclamation_headers() {
        for msg in [
            "feat!: drop legacy config",
            "fix(api)!: change error payload",
            "refactor!: restructure modules",
            "FEAT!: uppercase type with bang",
            "chore(deps)!: drop old rustc",
        ] {
            assert_eq!(commit_bump(msg), Some(BumpKind::Major), "msg={msg}");
        }
    }

    #[test]
    fn breaking_change_footers_and_crlf() {
        let trailing_footer = "feat(cli): redesign flags\n\nDetailed explanation.\n\nRefs: WO-003\nBREAKING CHANGE: removed --legacy\n";
        assert_eq!(commit_bump(trailing_footer), Some(BumpKind::Major));

        let hyphen_footer = "chore: update protocol\r\n\r\nSome body\r\n\r\nBREAKING-CHANGE: wire format changed\r\nReviewed-by: Alice\r\n   \r\n";
        assert_eq!(commit_bump(hyphen_footer), Some(BumpKind::Major));

        let multi_line_footer =
            "fix: change parser\n\nBREAKING CHANGE: first line\n  continuation line\n\n   \n";
        assert_eq!(commit_bump(multi_line_footer), Some(BumpKind::Major));

        let whitespace_sep = "docs: update api docs\n   \nBREAKING CHANGE: API signature updated";
        assert_eq!(commit_bump(whitespace_sep), Some(BumpKind::Major));
    }

    #[test]
    fn non_breaking_footer_and_body_edge_cases() {
        let earlier_paragraph =
            "docs: explain migration\n\nBREAKING CHANGE: only mentioned in body\n\nRefs: WO-003";
        assert_eq!(commit_bump(earlier_paragraph), None);

        let no_blank_line = "feat: add option\nBREAKING CHANGE: missing blank line separator";
        assert_eq!(commit_bump(no_blank_line), Some(BumpKind::Minor));

        let empty_value = "feat: add option\n\nBREAKING CHANGE:   ";
        assert_eq!(commit_bump(empty_value), Some(BumpKind::Minor));

        let no_space_after_colon = "feat: add option\n\nBREAKING CHANGE:missing space";
        assert_eq!(commit_bump(no_space_after_colon), Some(BumpKind::Minor));

        let tab_after_colon = "feat: add option\n\nBREAKING CHANGE:\ttab";
        assert_eq!(commit_bump(tab_after_colon), Some(BumpKind::Minor));

        let lowercase_footer = "fix: bug\n\nbreaking change: not uppercase";
        assert_eq!(commit_bump(lowercase_footer), Some(BumpKind::Patch));

        let leading_space_footer = "fix: bug\n\n BREAKING CHANGE: indented";
        assert_eq!(commit_bump(leading_space_footer), Some(BumpKind::Patch));

        let non_conventional_with_footer =
            "Merge branch 'main'\n\nBREAKING CHANGE: must not trigger bump";
        assert_eq!(commit_bump(non_conventional_with_footer), None);

        let wip_with_footer = "WIP\n\nBREAKING-CHANGE: ignored";
        assert_eq!(commit_bump(wip_with_footer), None);
    }

    #[test]
    fn non_bumping_and_malformed_headers() {
        for msg in [
            "chore: tidy up",
            "docs(readme): add examples",
            "refactor(git): extract helper",
            "perf: speed up parsing",
            "test: cover edge cases",
            "ci: cache target",
            "build: update script",
            "style: cargo fmt",
            "revert: undo commit",
            "FEAT: uppercase feat without bang",
            "FIX: uppercase fix without bang",
            "Merge branch 'main'",
            "WIP",
            "",
            "\nfeat: leading blank line",
            "feat:no-space",
            "feat:\ttab",
            ": missing type",
            "feat(): empty scope",
            "feat(   ): whitespace scope",
            "feat(a(b)): nested scope",
            "feat(a)b): stray paren",
            "feat:   ",
            "123: numeric type",
            "-feat: leading dash",
            "_feat: leading underscore",
            "feat!!: double bang",
            "feat : space before colon",
            " feat: leading space",
        ] {
            assert_eq!(commit_bump(msg), None, "expected None for {msg:?}");
        }
    }

    #[test]
    fn highest_bump_aggregation() {
        let empty: [&str; 0] = [];
        assert_eq!(highest_bump(empty), None);

        assert_eq!(highest_bump(["docs: update", "WIP", "chore: deps"]), None);
        assert_eq!(
            highest_bump(["docs: update", "fix: bug", "chore: deps"]),
            Some(BumpKind::Patch)
        );
        assert_eq!(
            highest_bump(["fix: bug", "feat: feature", "fix(cli): another"]),
            Some(BumpKind::Minor)
        );
        assert_eq!(
            highest_bump(["fix: a", "feat: b", "refactor!: c"]),
            Some(BumpKind::Major)
        );
        assert_eq!(
            highest_bump(["chore: a\n\nBREAKING-CHANGE: x", "feat: b", "fix: c"]),
            Some(BumpKind::Major)
        );
    }
}
